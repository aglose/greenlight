//! lint's `ProviderPermissionDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ProviderPermissionDetector.kt`.
//! Issues:
//! - ProviderReadPermissionOnly: Provider with readPermission only and implemented write APIs (xml-cross)
//!
//! lint notes, for every subclass of `ContentProvider`, the write methods it implements, and then
//! walks the providers of the merged manifest. greenlight notes the same for every class (it cannot
//! tell a provider by its supertypes) and joins by the class the manifest names: see `node` and
//! `finish`. Java providers are not seen: greenlight does not parse Java.
//!
//! The providers are those of the main project's merged manifest, read from the project's own
//! manifests. Not decided as the merger would: a provider declared in more than one manifest of
//! a Gradle build (greenlight reports each), and a command-line manifest with more than one
//! `<application>` (the merger joins them when it accepts the manifest; greenlight reads the first).

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static PROVIDER_READ_PERMISSION_ONLY: RuleMeta = RuleMeta {
    id: "ProviderReadPermissionOnly",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&PROVIDER_READ_PERMISSION_ONLY];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

use super::foreground_service_permission::{mains, CLI};
use super::relative_class_attribute::{module_namespace, note_namespace};
use super::unsafe_broadcast_receiver::{class_fq_name, resolve_manifest_name};

/// A `<provider>` with a read permission and no other: `a` its `android:name`, `b` the manifest's
/// `package`, `c` the line and column of the element's name; `n` 1 when lint's command line fails
/// to merge the manifest, losing the records that trace merged nodes to the source
/// (`manifest_merger::merge_state`).
const PROVIDER: u16 = 1;
/// A write method a class implements: `a` the class's fully qualified name, `b` the method; `c`
/// the name of the function its body only calls, when that is all it does (see `NEVER`).
const WRITE_METHOD: u16 = 2;
/// A function of the project lint may find never returns (`callNeverReturns`): `a` its name. One
/// declared to return `Nothing`, or with an expression body (and no declared type) that only
/// throws or calls `TODO`/`error`; or one named `fail` that returns `Unit` (lint's `void`).
const NEVER: u16 = 3;

/// An element's DOM local name: its tag after the prefix.
fn local_name(tag: &[u8]) -> &[u8] {
    tag.iter().rposition(|&b| b == b':').map_or(tag, |i| &tag[i + 1..])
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

    fn elements(&self) -> &'static [&'static str] {
        &["provider"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        // lint walks the `<provider>`s (by local name) of the merged manifest's first
        // `<application>`, and asks for the attributes by namespace.
        let Some(application) = f.parent(e) else { return };
        if local_name(f.name(e)) != b"provider" || f.parent(application) != f.root() {
            return;
        }
        if f.root().and_then(|r| f.children(r).find(|&c| local_name(f.name(c)) == b"application")) != Some(application) {
            return;
        }
        let Some(read) = f.attr_uri(e, ANDROID_URI, b"readPermission") else { return };
        if f.attr_uri(e, ANDROID_URI, b"writePermission").is_some() || f.attr_uri(e, ANDROID_URI, b"permission").is_some() {
            return;
        }
        let name = f.attr_uri(e, ANDROID_URI, b"name").map(|a| f.value(a)).unwrap_or_default();
        // lint reports on the merged manifest and finds its way back to the source by the
        // element's key, the class name in full. The merger completes a name that starts with a
        // dot and one that has no dot at all, but the key of the source element is completed
        // only in the first case: for `android:name="Provider"` the attribute is not found and
        // the finding lands on the element's name instead.
        let at = if name.contains(&b'.') { read.name_start } else { f.elem(e).name_start };
        let package = f.root().and_then(|r| f.attr(r, b"package")).map(|a| f.value(a)).unwrap_or_default();
        let lost = f.root().and_then(|r| super::manifest_merger::merge_state(f, r)) == Some(false);
        let (line, col) = f.line_col(f.elem(e).name_start);
        out.fact(PROVIDER, e, at, &name, &package, format!("{line}:{col}").as_bytes(), lost as u64);
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Fun]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        let Some(name) = f.name(n) else { return };
        if may_never_return(f, n, name) {
            out.fact(NEVER, n, f.span(n).0, name, b"", b"", 0);
        }
        // The abstract write methods of `ContentProvider`, by name and number of parameters.
        let wanted = match name {
            b"insert" => 2,
            b"delete" => 3,
            b"update" => 4,
            _ => return,
        };
        // lint is called for the subclasses of `ContentProvider`, which takes resolving
        // supertypes; but what it notes is only used for the classes the manifest names as a
        // `<provider>`, and a class named there is one. So the methods of any class are noted.
        let Some(class) = f.tree.parent_of(n).filter(|&b| f.tree.k(b) == K::ClassBody).and_then(|b| f.tree.parent_of(b)) else { return };
        // An extension receiver is a parameter to lint.
        if value_params(f, n).count() + receiver_type(f, n).is_some() as usize != wanted {
            return;
        }
        let Some(callee) = is_implemented(f, n) else { return };
        let Some(fq) = class_fq_name(f, class) else { return };
        out.fact(WRITE_METHOD, n, f.span(n).0, &fq, name, callee.unwrap_or_default(), 0);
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
        // A method whose body only calls a function that lint may resolve to one that never
        // returns is not counted: which function the call resolves to is not decided here.
        let never = p.own(NEVER);
        let methods: Vec<&Fact> = p.own(WRITE_METHOD).iter().filter(|m| p.s(m.c).is_empty() || !never.iter().any(|n| p.s(n.a) == p.s(m.c))).collect();
        if methods.is_empty() {
            return;
        }
        // lint walks the app's merged manifest, with what every module noted about its classes
        // at hand: the provider may be declared in one module and implemented in another. The
        // manifests of test source sets are not merged.
        let providers = p.own(PROVIDER);
        let class_of = |fact: &Fact| {
            let package = Some(p.s(fact.b)).filter(|b| !b.is_empty()).or_else(|| module_namespace(p, p.module(fact.file)));
            resolve_manifest_name(p.s(fact.a), package)
        };
        for fact in providers {
            // The merged manifest of an app (`mainProject`): lint's command line reads the root
            // manifest, and reports nothing for a library (`project.properties`); in a Gradle
            // build, a module an application module depends on (or is). A module of a kind
            // greenlight cannot tell is left out.
            let mut cli = false;
            let in_app = mains(p, fact.file).into_iter().any(|main| match main {
                CLI => {
                    cli = true;
                    p.path(fact.file) == "AndroidManifest.xml" && !p.android_library
                }
                m => p.module_info.get(m as usize).is_some_and(|i| i.kind == ModuleKind::Application),
            });
            if !in_app || p.in_test_sources(fact.file) {
                continue;
            }
            // Outside Gradle lint merges the manifest itself. When that merge fails the records
            // that trace a merged node back to the source are lost: lint walks the providers of
            // the manifest as written, and each finding lands on its element's name. (A manifest
            // whose merge was not measured is taken as merged cleanly: two `<application>`s,
            // for one, keep the records.)
            let lost = cli && fact.n == 1;
            let class = class_of(fact);
            // Finding the source of a merged element by its key finds the first element with
            // that key: a provider declared twice is reported twice, at the first declaration.
            let at = if !lost && p.s(fact.a).contains(&b'.') {
                providers.iter().find(|q| q.file == fact.file && p.s(q.a).contains(&b'.') && class_of(q) == class).unwrap_or(fact)
            } else {
                fact
            };
            // The class's write methods, in source order. lint keeps one entry per class name:
            // the methods of one declaration (one file).
            let Some(first) = methods.iter().find(|m| p.s(m.a) == class.as_slice()) else { continue };
            let mut names = String::new();
            for m in methods.iter().filter(|m| m.file == first.file && p.s(m.a) == class.as_slice()) {
                if !names.is_empty() {
                    names.push_str(", ");
                }
                names.push('`');
                names.push_str(p.str(m.b));
                names.push('`');
            }
            let msg = format!(
                "{} implements {{{names}}} write APIs but does not protect them with a permission. Update the <provider> tag to use android:permission or android:writePermission",
                String::from_utf8_lossy(&class)
            );
            match p.str(at.c).split_once(':').and_then(|(l, c)| Some((l.parse().ok()?, c.parse().ok()?))).filter(|_| lost) {
                Some((line, col)) => {
                    if !out.suppressed_at(&PROVIDER_READ_PERMISSION_ONLY, at) {
                        out.report_at(&PROVIDER_READ_PERMISSION_ONLY, at.file, line, col, msg);
                    }
                }
                None => out.report(&PROVIDER_READ_PERMISSION_ONLY, at, msg),
            }
        }
    }
}

/// lint's `isImplemented`: a method does something unless its body is one statement that only
/// throws, returns a literal, or calls something that never returns. An expression body `= x`
/// is `return x`.
///
/// The literal must be bare: `return (null)` and `return -1` count as implementations, as they do
/// for lint, where the first is a parenthesized expression and the second a prefix expression.
///
/// "Never returns" is, for lint, a call whose resolved return type is `Nothing` (or a `fail`
/// returning `void`); here it is a call of the standard library's `TODO` or `error` by name.
/// For a body that only calls another function, its name comes back with the answer: whether
/// that one never returns is decided in `finish` (`NEVER`). `None` when not implemented.
fn is_implemented<'a>(f: &KtFile<'a>, fun: u32) -> Option<Option<&'a [u8]>> {
    let tree = f.tree;
    let Some(body) = body_expression(f, fun) else { return None };
    // The one statement, and what it returns if it is a `return`.
    let (first, returned) = if tree.k(body) == K::Block {
        let mut statements = tree.children(body);
        let (Some(only), None) = (statements.next(), statements.next()) else { return Some(None) };
        let only = deparenthesize(f, only);
        if tree.k(only) == K::Return {
            (only, tree.children(only).find(|&c| tree.k(c) != K::LabelQualifier))
        } else {
            (only, None)
        }
    } else {
        (body, Some(body))
    };
    let is_return = returned.is_some() || tree.k(first) == K::Return;
    if is_return && returned.is_some_and(|r| is_literal(f, r)) {
        return None;
    }
    let inside = returned.map(|r| deparenthesize(f, r)).unwrap_or(first);
    if tree.k(inside) == K::Throw {
        return None;
    }
    // The selector of a qualified expression, as lint's `findSelector` finds it.
    let mut call = inside;
    let mut qualified = false;
    while matches!(tree.k(call), K::DotQualified | K::SafeQualified) {
        let Some(selector) = tree.last_child(call) else { break };
        qualified = true;
        call = selector;
    }
    if tree.k(call) == K::Call {
        let callee = callee_name(f, call);
        let never = matches!(callee, Some(b"TODO") | Some(b"error"));
        if never && (!qualified || f.text(inside).starts_with(b"kotlin.")) {
            return None;
        }
        return Some(callee);
    }
    Some(None)
}

/// Whether a call of this function may be one lint finds never returns (see `NEVER`).
fn may_never_return(f: &KtFile, fun: u32, name: &[u8]) -> bool {
    let tree = f.tree;
    match return_type(f, fun) {
        Some(t) => {
            let t = f.text(t);
            t == b"Nothing" || t == b"kotlin.Nothing" || (name == b"fail" && (t == b"Unit" || t == b"kotlin.Unit"))
        }
        None => match body_block(f, fun) {
            // A block body without a declared type returns `Unit`.
            Some(_) => name == b"fail",
            None => {
                let Some(body) = body_expression(f, fun) else { return name == b"fail" };
                let body = deparenthesize(f, body);
                // The type inferred from `throw …` or a call of `TODO`/`error` (also as
                // `kotlin.TODO(…)`) is `Nothing`. Other inferred types are not followed.
                let call = match tree.k(body) {
                    K::Throw => return true,
                    K::DotQualified if f.text(body).starts_with(b"kotlin.") => tree.last_child(body).unwrap_or(body),
                    _ => body,
                };
                tree.k(call) == K::Call && matches!(callee_name(f, call), Some(b"TODO") | Some(b"error"))
            }
        },
    }
}

/// What lint has as a `ULiteralExpression`: a constant, `null`, or a string without templates.
fn is_literal(f: &KtFile, n: u32) -> bool {
    match f.tree.k(n) {
        K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null => true,
        K::StringTemplate => {
            let mut entries = f.tree.children(n);
            match (entries.next(), entries.next()) {
                (None, _) => true,
                (Some(only), None) => matches!(f.tree.k(only), K::LiteralStringEntry | K::EscapeStringEntry),
                _ => false,
            }
        }
        _ => false,
    }
}
