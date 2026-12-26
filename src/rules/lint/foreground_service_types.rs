//! lint's `ForegroundServiceTypesDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ForegroundServiceTypesDetector.kt`.
//! Issues:
//! - ForegroundServiceType: Missing foregroundServiceType attribute in manifest (xml-cross)
//!
//! lint reports a call of `startForeground` that resolves to a member of a subclass of
//! `android.app.Service` (or of `androidx.core.app.ServiceCompat`) when the project's merged
//! manifest has services and none of them has a `foregroundServiceType`. Without types, greenlight
//! takes a call to resolve so where the source says it:
//!
//! - `ServiceCompat.startForeground(…)`, `ServiceCompat` imported (or written in full);
//! - `startForeground(…)`, `this.startForeground(…)`, `this@C.startForeground(…)` or
//!   `super.startForeground(…)` in a class whose supertype list names `android.app.Service` or
//!   one of the platform's or AndroidX's own subclasses of it (`KNOWN_SERVICES`): a member of a
//!   subclass of `Service` (whether `Service`'s own or the class's) is what such a call resolves
//!   to, which is all lint asks. An implicit receiver is looked for outwards through `inner`
//!   classes and anonymous objects that cannot have the member themselves.
//!
//! A call on any other receiver, and a class that extends a service class of the project's own
//! or of another library, need types: greenlight says nothing there. Java is not parsed.

use crate::rules::prelude::*;

use super::fine_location::merged_groups;
use super::foreground_service_permission::{depends_on, mains, target_of, CLI};

pub const IMPLEMENTED: bool = true;

pub static FOREGROUND_SERVICE_TYPE: RuleMeta = RuleMeta {
    id: "ForegroundServiceType",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&FOREGROUND_SERVICE_TYPE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A call of `startForeground` that resolves to a service's, at its name.
const CALL: u16 = 1;
/// An `<application>` child of a manifest's root: `n` has `HAS_SERVICE` if it has a `<service>`, `HAS_TYPE`
/// if one of them has a `foregroundServiceType`, `EDITED` if one of them (or the application)
/// carries `tools:` attributes, instructions to the manifest merger.
const APPLICATION: u16 = 2;

const HAS_SERVICE: u64 = 1;
const HAS_TYPE: u64 = 2;
const EDITED: u64 = 4;

/// `android.app.Service` and the subclasses of it that the platform and AndroidX define.
const KNOWN_SERVICES: &[&str] = &[
    "android.app.Service",
    "android.app.IntentService",
    "android.app.job.JobService",
    "android.accessibilityservice.AccessibilityService",
    "android.inputmethodservice.InputMethodService",
    "android.service.notification.NotificationListenerService",
    "android.service.wallpaper.WallpaperService",
    "android.service.dreams.DreamService",
    "android.service.media.MediaBrowserService",
    "android.telecom.InCallService",
    "androidx.core.app.JobIntentService",
    "androidx.lifecycle.LifecycleService",
    "androidx.media.MediaBrowserServiceCompat",
    "androidx.media3.session.MediaSessionService",
    "androidx.media3.session.MediaLibraryService",
];

/// An element's DOM local name: its tag after the prefix.
fn local_name(tag: &[u8]) -> &[u8] {
    tag.iter().rposition(|&b| b == b':').map_or(tag, |i| &tag[i + 1..])
}

/// Whether a type reference written in a supertype list names this class: by its simple name and
/// the file's imports, or written out in full.
fn names_class(f: &KtFile, user_type: u32, fq: &str) -> bool {
    let text = f.text(user_type);
    if text.contains(&b'.') {
        return text == fq.as_bytes();
    }
    refers_to_type(f, text, fq)
}

/// Whether a class's supertype list names `Service` or a known subclass of it.
fn extends_service(f: &KtFile, class: u32) -> bool {
    let tree = f.tree;
    let Some(list) = tree.child(class, K::SuperTypeList) else { return false };
    tree.children(list).any(|entry| {
        let Some(user_type) = tree.child(entry, K::TypeReference).and_then(|t| tree.child(t, K::UserType)) else { return false };
        // Type arguments are not part of the name.
        if tree.child(user_type, K::TypeArgumentList).is_some() {
            return false;
        }
        KNOWN_SERVICES.iter().any(|fq| names_class(f, user_type, fq))
    })
}

/// The class or object a node is in, innermost first.
fn enclosing_classes<'a>(f: &'a KtFile, n: u32) -> impl Iterator<Item = u32> + 'a {
    let tree = f.tree;
    std::iter::successors(tree.parent_of(n), move |&p| tree.parent_of(p)).filter(move |&p| matches!(tree.k(p), K::Class | K::ObjectDeclaration))
}

/// Whether `startForeground(…)` with an implicit receiver, at `n`, is a member of a service: the
/// innermost class's, if it extends one; else, if that class can have no such member (no
/// supertypes, none declared) and sees its outer class's members (an `inner` class, an anonymous
/// object), the outer class's, and so on.
fn implicit_service_member(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    for c in enclosing_classes(f, n) {
        if extends_service(f, c) {
            return true;
        }
        let anonymous = tree.parent_of(c).is_some_and(|p| tree.k(p) == K::ObjectLiteral);
        let inner = tree.k(c) == K::Class && f.has_modifier(c, Soft::Inner);
        let declares = tree.child(c, K::ClassBody).is_some_and(|b| tree.children(b).any(|m| tree.k(m) == K::Fun && f.name(m) == Some(b"startForeground")));
        if tree.child(c, K::SuperTypeList).is_some() || declares || !(anonymous || inner) {
            return false;
        }
    }
    false
}

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"startForeground")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let tree = f.tree;
        let Some(name) = tree.first_child(n) else { return };
        let parent = tree.parent_of(n);
        let receiver = parent.filter(|&p| tree.k(p) == K::DotQualified && tree.last_child(p) == Some(n)).and_then(|p| tree.first_child(p));
        let resolves = match receiver.map(|r| (r, tree.k(r))) {
            // `ServiceCompat.startForeground(…)`.
            Some((r, K::NameRef)) => refers_to(f, f.text(r), "androidx.core.app.ServiceCompat"),
            Some((r, K::DotQualified)) => f.text(r) == b"androidx.core.app.ServiceCompat",
            // `this.`, `this@C.` and `super.`: the class (the labelled one, for a label).
            Some((r, K::This | K::Super)) => match tree.child(r, K::LabelQualifier) {
                None => enclosing_classes(f, n).next().is_some_and(|c| extends_service(f, c)),
                Some(label) => {
                    let label = &f.text(label)[1..];
                    tree.k(r) == K::This && enclosing_classes(f, n).find(|&c| f.name(c) == Some(label)).is_some_and(|c| extends_service(f, c))
                }
            },
            Some(_) => false,
            // An implicit receiver: the innermost class's member, if it is a service.
            None => parent.is_none_or(|p| tree.k(p) != K::SafeQualified || tree.first_child(p) == Some(n)) && implicit_service_member(f, n),
        };
        if resolves {
            // `getNameLocation(call)`: the method's name.
            out.fact(CALL, n, f.span(name).0, b"", b"", b"", 0);
        }
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest]
    }

    fn elements(&self) -> &'static [&'static str] {
        &["application"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        // `documentElement.subtag("application")` of the merged manifest, and its `<service>`
        // children (by local name). Every `<application>` child of the root is noted: the merger
        // makes one of several.
        if f.parent(e).is_none() || f.parent(e) != f.root() || local_name(f.name(e)) != b"application" {
            return;
        }
        let edited = |e: u32| f.attrs(e).iter().any(|a| f.attr_ns_uri(e, a) == Some(TOOLS_URI));
        let mut n = if edited(e) { EDITED } else { 0 };
        for service in f.children(e).filter(|&c| local_name(f.name(c)) == b"service") {
            n |= HAS_SERVICE;
            if f.attr_uri(service, ANDROID_URI, b"foregroundServiceType").is_some_and(|a| !f.value(a).is_empty()) {
                n |= HAS_TYPE;
            }
            if edited(service) {
                n |= EDITED;
            }
        }
        out.fact(APPLICATION, e, f.elem(e).start, b"", b"", b"", n);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let calls = p.own(CALL);
        if calls.is_empty() {
            return;
        }
        let applications = p.own(APPLICATION);
        // The manifests of each main project's merged manifest; a module's own is used below.
        let groups = merged_groups(p, applications);
        for call in calls {
            // lint asks the merged manifest of the call's own project (`context.project`): in
            // lint's command line the root manifest; an app's merges its own manifests with
            // those of the modules it depends on; a library's has its own manifests only.
            let module = p.module(call.file);
            let in_merge: Vec<&Fact> = match p.module_info(call.file) {
                None => groups.iter().find(|g| g.0 == CLI).map(|g| g.1.clone()).unwrap_or_default(),
                Some(info) => applications
                    .iter()
                    .filter(|a| !p.in_test_sources(a.file))
                    .filter(|a| {
                        let m = p.module(a.file);
                        m == module || (info.kind == ModuleKind::Application && depends_on(p, module, m))
                    })
                    .collect(),
            };
            // The merged manifest is the merger's output: greenlight decides only where merger
            // instructions cannot change which services there are. In lint's command line, a
            // manifest with two `<application>`s has them merged into one if the merger accepts
            // the manifest, and only the first is read if it does not: that is not decided here.
            match p.module_info(call.file) {
                None if in_merge.len() > 1 => continue,
                Some(_) if in_merge.iter().any(|a| a.n & EDITED != 0) => continue,
                _ => {}
            }
            let has_service = in_merge.iter().any(|a| a.n & HAS_SERVICE != 0);
            let has_type = in_merge.iter().any(|a| a.n & HAS_TYPE != 0);
            if !has_service || has_type {
                continue;
            }
            // `targetSdkAtLeast(34)`, on the main project's level.
            if target_of(p, mains(p, call.file)[0]).is_some_and(|t| t >= 34) {
                out.report(
                    &FOREGROUND_SERVICE_TYPE,
                    call,
                    "To call `Service.startForeground()`, the `<service>` element of manifest file must have the `foregroundServiceType` attribute specified",
                );
            }
        }
    }
}
