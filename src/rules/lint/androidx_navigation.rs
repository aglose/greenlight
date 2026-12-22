//! Androidx navigation lint: the checks that ship inside navigation-common's, navigation-runtime's
//! (2.9.6) and navigation3-ui's (1.2.0) AARs (`NavigationCommonIssueRegistry`,
//! `NavigationRuntimeIssueRegistry`, `Navigation3UiIssueRegistry`).
//!
//! Source: androidx `navigation/navigation-common-lint` (`EmptyNavDeepLinkDetector`,
//! `WrongStartDestinationTypeDetector`, `TypeSafeDestinationMissingAnnotationDetector`),
//! `navigation/navigation-runtime-lint` (`DeepLinkInActivityDestinationDetector`,
//! `WrongStartDestinationTypeDetector`, `WrongNavigateRouteDetector`,
//! `TypeSafeDestinationMissingAnnotationDetector`), `navigation/lint/common` (their bases),
//! `navigation3/navigation3-ui-lint` (`SceneEqualsHashCodeDetector`).
//! Issues: DeepLinkInActivityDestination, EmptyNavDeepLink, SceneEqualsHashCode,
//! WrongStartDestinationType, WrongNavigateRouteType, MissingSerializableAnnotation,
//! MissingKeepAnnotation.
//!
//! lint runs a library's checks only in modules that depend on it. These go by what only the
//! library gives: a `res/navigation` graph (read by the navigation runtime), a call of
//! `androidx.navigation.navDeepLink`, a class implementing `androidx.navigation3.scene.Scene`,
//! and resolved type-safe navigation calls in the semantic pass (`sem_file` + `finish`).

use super::types::Typed;
use crate::classpath as cp;
use crate::rules::prelude::*;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::DeclKind;
use crate::sem::ty::{self, Ty};
use crate::sem::{Cls, SigKind};
use std::collections::HashMap;

pub const IMPLEMENTED: bool = true;

pub static DEEP_LINK_IN_ACTIVITY: RuleMeta = RuleMeta {
    id: "DeepLinkInActivityDestination",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static EMPTY_NAV_DEEP_LINK: RuleMeta = RuleMeta {
    id: "EmptyNavDeepLink",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static SCENE_EQUALS_HASH_CODE: RuleMeta = RuleMeta {
    id: "SceneEqualsHashCode",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static WRONG_START_DESTINATION_TYPE: RuleMeta = RuleMeta {
    id: "WrongStartDestinationType",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static WRONG_NAVIGATE_ROUTE_TYPE: RuleMeta = RuleMeta {
    id: "WrongNavigateRouteType",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static MISSING_SERIALIZABLE_ANNOTATION: RuleMeta = RuleMeta {
    id: "MissingSerializableAnnotation",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static MISSING_KEEP_ANNOTATION: RuleMeta = RuleMeta {
    id: "MissingKeepAnnotation",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &DEEP_LINK_IN_ACTIVITY,
    &EMPTY_NAV_DEEP_LINK,
    &SCENE_EQUALS_HASH_CODE,
    &WRONG_START_DESTINATION_TYPE,
    &WRONG_NAVIGATE_ROUTE_TYPE,
    &MISSING_SERIALIZABLE_ANNOTATION,
    &MISSING_KEEP_ANNOTATION,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    // --- DeepLinkInActivityDestination --------------------------------------------------------

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Navigation]
    }

    fn elements(&self) -> &'static [&'static str] {
        &["deepLink"]
    }

    /// `DeepLinkInActivityDestinationDetector.visitElement`: a `<deepLink>` whose parent is an
    /// `<activity>`, at the element.
    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        if f.parent(e).map_or(false, |p| f.name(p) == b"activity") {
            out.report_elem(
                &DEEP_LINK_IN_ACTIVITY,
                f,
                e,
                "Do not attach a <deeplink> to an <activity> destination. Attach the deeplink directly to the second activity or the start destination of a nav host in the second activity instead.",
            );
        }
    }

    // --- EmptyNavDeepLink and SceneEqualsHashCode ---------------------------------------------

    fn kinds(&self) -> &'static [K] {
        &[K::Call, K::Class]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        match f.tree.k(n) {
            K::Call => empty_nav_deep_link(f, n, out),
            _ => scene_class(f, n, out),
        }
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        nav_sem_file(cx, out);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        scene_finish(p, out);
        nav_finish(p, out);
    }
}

// --- EmptyNavDeepLink -------------------------------------------------------------------------

/// What `EmptyNavDeepLinkDetector.visitMethodCall` does with a `navDeepLink` call.
#[derive(PartialEq, Eq)]
enum DeepLinkCall {
    /// Not visited (another function, or nothing lint resolves), or typed, or without arguments.
    Skip,
    /// The first argument is a lambda: empty or not.
    Lambda(bool),
    /// The first argument is not a lambda expression: the detector's cast throws, and lint stops
    /// analysing the rest of the file.
    Throws,
}

/// `navDeepLink { }`: the detector takes any resolved method of that name; greenlight takes
/// navigation's own `androidx.navigation.navDeepLink`, by the file's imports or written in full
/// (a project function of that name is not followed).
fn deep_link_call(f: &KtFile, call: u32) -> DeepLinkCall {
    const NAME: &[u8] = b"navDeepLink";
    if callee_name(f, call) != Some(NAME) {
        return DeepLinkCall::Skip;
    }
    let resolves = match f.tree.parent_of(call) {
        Some(p) if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.first_child(p) != Some(call) => {
            f.tree.k(p) == K::DotQualified && f.tree.first_child(p).map_or(false, |r| f.text(r) == b"androidx.navigation")
        }
        _ => refers_to(f, NAME, "androidx.navigation.navDeepLink"),
    };
    // `node.typeArgumentCount == 0`: the reified overload is always called with `<T>`.
    if !resolves || f.tree.child(call, K::TypeArgumentList).is_some() {
        return DeepLinkCall::Skip;
    }
    // `node.valueArguments[0]`: the first argument in parentheses, else the trailing lambda.
    let first = match value_args(f, call).next() {
        Some(a) => arg_expression(f, a),
        None => match f.tree.child(call, K::LambdaArgument) {
            Some(l) => f.tree.first_child(l),
            None => return DeepLinkCall::Skip,
        },
    };
    let Some(e) = first else { return DeepLinkCall::Skip };
    if f.tree.k(e) != K::Lambda {
        // A labeled, parenthesized or annotated lambda, a reference: not a `ULambdaExpression`.
        return DeepLinkCall::Throws;
    }
    let empty = f
        .tree
        .child(e, K::FunctionLiteral)
        .and_then(|fl| f.tree.child(fl, K::Block))
        .map_or(true, |b| f.tree.children(b).next().is_none());
    DeepLinkCall::Lambda(empty)
}

fn empty_nav_deep_link(f: &KtFile, call: u32, out: &mut Sink) {
    if deep_link_call(f, call) != DeepLinkCall::Lambda(true) {
        return;
    }
    // Quirk: a `navDeepLink(builder)` earlier in the file (lint visits calls in tree order, as
    // nodes are numbered) makes the detector throw, and lint analyses nothing after it.
    if (0..call).any(|n| f.tree.k(n) == K::Call && deep_link_call(f, n) == DeepLinkCall::Throws) {
        return;
    }
    let Some(name) = f.tree.first_child(call) else { return };
    out.report(&EMPTY_NAV_DEEP_LINK, call, f.span(name).0, "Creation of empty NavDeepLink");
}

// --- SceneEqualsHashCode ----------------------------------------------------------------------

/// A class declaration, for `finish`: `a` its fully qualified name (empty for a local class),
/// `b` its supertypes, `c` the names its enclosing classes give it access to; `n` the flags below.
///
/// `b`: one entry per supertype, comma-separated, each the candidate fully qualified names its
/// name may resolve to, `|`-separated in the compiler's order (explicit import alone; else
/// nested in an enclosing class, the file's package, the star imports); `!` for
/// `androidx.navigation3.scene.Scene` / `OverlayScene` themselves.
const CLASS: u16 = 1;
/// The class is an interface (also an annotation class: `PsiClass.isInterface`).
const INTERFACE: u64 = 1;
const DATA: u64 = 2;
/// It declares a JVM method `equals` with one parameter / `hashCode` with none.
const EQUALS: u64 = 4;
const HASH_CODE: u64 = 8;

const SCENE: &str = "androidx.navigation3.scene.Scene";
const OVERLAY_SCENE: &str = "androidx.navigation3.scene.OverlayScene";

fn scene_class(f: &KtFile, c: u32, out: &mut Sink) {
    let Some(list) = f.tree.child(c, K::SuperTypeList) else { return };
    let Some(name) = f.name_node(c) else { return };
    let pkg = package_name(f);
    let (fq, scopes) = class_scopes(f, c, pkg);
    let mut supers: Vec<u8> = Vec::new();
    for entry in f.tree.children(list) {
        let Some(ut) = f.tree.child(entry, K::TypeReference).and_then(|t| f.tree.child(t, K::UserType)) else { continue };
        let mut segs: Vec<&[u8]> = Vec::new();
        if !user_type_segments(f, ut, &mut segs) || segs.is_empty() {
            continue;
        }
        if !supers.is_empty() {
            supers.push(b',');
        }
        candidates(f, &segs, &scopes, pkg, &mut supers);
    }
    if supers.is_empty() {
        return;
    }
    let mut flags = 0;
    if is_interface(f, c) || f.has_modifier(c, Soft::Annotation) {
        flags |= INTERFACE;
    }
    if f.has_modifier(c, Soft::Data) {
        flags |= DATA;
    }
    for m in members(f, c) {
        if f.tree.k(m) != K::Fun {
            continue;
        }
        let want = match f.name(m) {
            Some(b"equals") => (EQUALS, 1),
            Some(b"hashCode") => (HASH_CODE, 0),
            _ => continue,
        };
        // `findMethodsByName(name, false)` on the light class: an internal function's JVM name
        // is mangled; the receiver and a suspend function's continuation are parameters.
        if f.has_modifier(m, Soft::Internal) {
            continue;
        }
        let params = value_params(f, m).count() + receiver_type(f, m).is_some() as usize + f.has_modifier(m, Soft::Suspend) as usize;
        if params == want.1 {
            flags |= want.0;
        }
    }
    let mut scope_bytes = Vec::new();
    for s in &scopes {
        if !scope_bytes.is_empty() {
            scope_bytes.push(b',');
        }
        scope_bytes.extend_from_slice(s);
    }
    out.fact(CLASS, c, f.span(name).0, &fq, &supers, &scope_bytes, flags);
}

/// The class's fully qualified name (empty for a local class) and the fully qualified names of
/// the classes it is nested in, innermost first.
fn class_scopes(f: &KtFile, c: u32, pkg: &[u8]) -> (Vec<u8>, Vec<Vec<u8>>) {
    let mut chain: Vec<&[u8]> = Vec::new();
    let mut local = false;
    let mut n = c;
    loop {
        match f.tree.k(n) {
            K::Class | K::ObjectDeclaration => chain.push(f.name(n).unwrap_or(b"Companion")),
            K::ClassBody => {}
            K::File => break,
            _ => {
                local = true;
                break;
            }
        }
        let Some(p) = f.tree.parent_of(n) else { break };
        n = p;
    }
    if local {
        return (Vec::new(), Vec::new());
    }
    chain.reverse();
    let mut names: Vec<Vec<u8>> = Vec::new();
    let mut cur = pkg.to_vec();
    for seg in chain {
        if !cur.is_empty() {
            cur.push(b'.');
        }
        cur.extend_from_slice(unquote(seg));
        names.push(cur.clone());
    }
    let fq = names.pop().unwrap_or_default();
    names.reverse();
    (fq, names)
}

/// The names of a user type (`a.b.C<T>` → a, b, C), outermost first; false if it is not plain.
fn user_type_segments<'a>(f: &KtFile<'a>, ut: u32, segs: &mut Vec<&'a [u8]>) -> bool {
    for c in f.tree.children(ut) {
        match f.tree.k(c) {
            K::UserType => {
                if !user_type_segments(f, c, segs) {
                    return false;
                }
            }
            K::NameRef => segs.push(unquote(f.text(c))),
            K::TypeArgumentList => {}
            _ => return false,
        }
    }
    true
}

/// The candidate fully qualified names of a supertype, in resolution order, into `out`.
fn candidates(f: &KtFile, segs: &[&[u8]], scopes: &[Vec<u8>], pkg: &[u8], out: &mut Vec<u8>) {
    let first = segs[0];
    let rest = &segs[1..];
    let mut written = Vec::new();
    for (i, s) in segs.iter().enumerate() {
        if i > 0 {
            written.push(b'.');
        }
        written.extend_from_slice(s);
    }
    if written == SCENE.as_bytes() || written == OVERLAY_SCENE.as_bytes() || (rest.is_empty() && (refers_to_type(f, first, SCENE) || refers_to_type(f, first, OVERLAY_SCENE))) {
        out.push(b'!');
        return;
    }
    let mut cands: Vec<Vec<u8>> = Vec::new();
    let qualify = |base: &[u8]| {
        let mut c = base.to_vec();
        for r in rest {
            c.push(b'.');
            c.extend_from_slice(r);
        }
        c
    };
    if let Some(path) = imported(f, first) {
        // An explicit import (or alias) decides alone.
        cands.push(qualify(path));
    } else {
        for s in scopes {
            let mut base = s.clone();
            base.push(b'.');
            base.extend_from_slice(first);
            cands.push(qualify(&base));
        }
        let mut base = pkg.to_vec();
        if !base.is_empty() {
            base.push(b'.');
        }
        base.extend_from_slice(first);
        cands.push(qualify(&base));
        for i in imports(f) {
            if i.star {
                let mut base = i.path.to_vec();
                base.push(b'.');
                base.extend_from_slice(first);
                cands.push(qualify(&base));
            }
        }
        if !rest.is_empty() {
            // Written in full, `a.b.C` is package `a.b`'s class.
            cands.push(written);
        }
    }
    for (i, c) in cands.iter().enumerate() {
        if i > 0 {
            out.push(b'|');
        }
        out.extend_from_slice(c);
    }
}

/// `SceneEqualsHashCodeDetector.visitClass` for every class that has `Scene` or `OverlayScene`
/// among its supertypes, through the project's classes and interfaces. A supertype from a
/// library other than navigation3 is not followed (navigation3's own scene classes are final).
fn scene_finish(p: &Project, out: &mut ProjectSink) {
    let facts = p.own(CLASS);
    if facts.is_empty() {
        return;
    }
    let mut by_name: std::collections::HashMap<&[u8], usize> = std::collections::HashMap::new();
    for (i, fact) in facts.iter().enumerate() {
        let fq = p.s(fact.a);
        if !fq.is_empty() {
            by_name.entry(fq).or_insert(i);
        }
    }
    // 0 unknown, 1 in progress, 2 no, 3 yes.
    let mut state = vec![0u8; facts.len()];
    for i in 0..facts.len() {
        if is_scene(p, facts, &by_name, &mut state, i) {
            let fact = &facts[i];
            let fq = p.s(fact.a);
            if fq == SCENE.as_bytes() || fq == OVERLAY_SCENE.as_bytes() {
                continue;
            }
            if fact.n & (INTERFACE | DATA) != 0 || fact.n & (EQUALS | HASH_CODE) == EQUALS | HASH_CODE {
                continue;
            }
            out.report(
                &SCENE_EQUALS_HASH_CODE,
                fact,
                "Classes implementing `Scene` must either be a `data class` or explicitly override both `equals()` and `hashCode()`.",
            );
        }
    }
}

fn is_scene(p: &Project, facts: &[Fact], by_name: &std::collections::HashMap<&[u8], usize>, state: &mut [u8], i: usize) -> bool {
    match state[i] {
        1 | 2 => return false,
        3 => return true,
        _ => {}
    }
    state[i] = 1;
    let mut yes = false;
    for sup in p.s(facts[i].b).split(|&b| b == b',') {
        if sup == b"!" {
            yes = true;
            break;
        }
        // The first candidate that is a project class is what the name resolves to.
        if let Some(j) = sup.split(|&b| b == b'|').find_map(|c| by_name.get(c).copied()) {
            if is_scene(p, facts, by_name, state, j) {
                yes = true;
                break;
            }
        }
    }
    state[i] = if yes { 3 } else { 2 };
    yes
}

fn unquote(t: &[u8]) -> &[u8] {
    if t.len() >= 2 && t[0] == b'`' {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

// --- Type-safe Navigation checks --------------------------------------------------------------
//
// `WrongStartDestinationType` (`navigation`, `createGraph`),
// `WrongNavigateRouteType` (`navigate`),
// `MissingSerializableAnnotation` & `MissingKeepAnnotation`
// (`navigation`, `deepLink`, `setUriPattern`, `navDeepLink`, `activity`, and constructors of
// `NavDestinationBuilder`, `NavGraphBuilder`, `ActivityNavigatorDestinationBuilder`).

/// Fact recorded for every non-local class/object/enum in a file:
/// `a` = FQ name, `n` = `NAV_IS_INTERFACE | NAV_HAS_SERIALIZABLE | NAV_HAS_KEEP`.
const NAV_DECL_LOC: u16 = 2;
/// Fact recorded for every backing-field property whose type is an enum class:
/// `a` = owner class FQ, `b` = enum class FQ.
const NAV_ENUM_FIELD: u16 = 3;
/// Fact recorded at each type-safe navigation builder call/constructor:
/// `a` = route class FQ.
const NAV_DEST_USE: u16 = 4;

const NAV_IS_INTERFACE: u64 = 1;
const NAV_HAS_SERIALIZABLE: u64 = 2;
const NAV_HAS_KEEP: u64 = 4;

const SERIALIZABLE_FQ: &str = "kotlinx.serialization.Serializable";
const KEEP_FQ: &str = "androidx.annotation.Keep";
const NAV_PKG: &str = "androidx.navigation";
const NAV_COMPOSE_PKG: &str = "androidx.navigation.compose";
const NAVIGATOR_PROVIDER_FQ: &str = "androidx.navigation.NavigatorProvider";
const NAV_BUILDER_CTORS: &[&str] = &[
    "androidx.navigation.NavDestinationBuilder",
    "androidx.navigation.NavGraphBuilder",
    "androidx.navigation.ActivityNavigatorDestinationBuilder",
];

fn nav_sem_file(cx: &mut Typed, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;

    // 1. Record declaration locations + enum fields for all non-local classes/objects/enums in
    // this file so `MissingSerializableAnnotation` and `MissingKeepAnnotation` work across files
    // and respect `@Suppress`/`@SuppressLint` on the target class/enum declarations.
    record_file_decls_and_enum_fields(cx, out);

    // 2. Scan calls in this file.
    for n in 0..tree.len() {
        if tree.k(n) != K::Call {
            continue;
        }
        let Some(name_bytes) = callee_name(f, n) else { continue };
        let name = unquote(name_bytes);
        match name {
            // lint 9.6 (K2 UAST) reports nothing on `NavGraph.setStartDestination(Companion)`,
            // named argument or not; lint 8.9 did.
            b"navigation" => {
                check_wrong_start_destination(cx, n, &["startDestination", "startDestRoute"], out);
            }
            b"createGraph" => {
                check_wrong_start_destination(cx, n, &["startDestination"], out);
            }
            b"navigate" => {
                check_wrong_navigate_route(cx, n, out);
            }
            _ => {}
        }
        if matches!(
            name,
            b"navigation"
                | b"deepLink"
                | b"setUriPattern"
                | b"navDeepLink"
                | b"activity"
                | b"NavDestinationBuilder"
                | b"NavGraphBuilder"
                | b"ActivityNavigatorDestinationBuilder"
        ) {
            record_type_safe_destination_use(cx, n, name, out);
        }
    }
}

fn record_file_decls_and_enum_fields(cx: &mut Typed, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    for n in 0..tree.len() {
        let k = tree.k(n);
        if !matches!(k, K::Class | K::ObjectDeclaration) {
            continue;
        }
        if k == K::ObjectDeclaration && is_companion(f, n) {
            continue;
        }
        let Some(name_node) = f.name_node(n) else { continue };
        let Some(fq) = cx.sem.class_fq_of_node(n) else { continue };
        if cx.sem.w.classifier(&fq).is_none() {
            continue;
        }
        let mut flags = 0u64;
        if k == K::Class && (is_interface(f, n) || f.has_modifier(n, Soft::Annotation)) {
            flags |= NAV_IS_INTERFACE;
        }
        for entry in f.annotations(n) {
            let Some(tr) = tree.child(entry, K::TypeReference) else { continue };
            let t = cx.sem.type_of_ref(tr);
            match ty::fq_of(&t) {
                Some(SERIALIZABLE_FQ) => flags |= NAV_HAS_SERIALIZABLE,
                Some(KEEP_FQ) => flags |= NAV_HAS_KEEP,
                _ => {}
            }
        }
        out.fact(NAV_DECL_LOC, n, f.span(name_node).0, fq.as_bytes(), b"", b"", flags);

        // Collect backing-field properties of this class/object (primary constructor `val`/`var`
        // properties and body properties that have a backing field).
        if let Some(ctor) = tree.child(n, K::PrimaryConstructor) {
            for p in value_params(f, ctor) {
                if f.own_token(p, T::Val).is_some() || f.own_token(p, T::Var).is_some() {
                    if let Some(tr) = declared_type(f, p) {
                        let t = cx.sem.type_of_ref(tr);
                        if let Some(enum_fq) = enum_fq_of_type(cx, &t) {
                            out.fact(NAV_ENUM_FIELD, p, f.span(p).0, fq.as_bytes(), enum_fq.as_bytes(), b"", 0);
                        }
                    }
                }
            }
        }
        for m in members(f, n) {
            if tree.k(m) != K::Property {
                continue;
            }
            if tree.child(m, K::PropertyDelegate).is_some() {
                continue;
            }
            // A property with custom getter and no initializer has no backing field.
            let has_init = initializer(f, m).is_some();
            let has_accessor = tree.child(m, K::PropertyAccessor).is_some();
            if has_accessor && !has_init {
                continue;
            }
            let prop_ty = if let Some(tr) = declared_type(f, m) {
                cx.sem.type_of_ref(tr)
            } else if let Some(init) = initializer(f, m) {
                cx.sem.type_of(init)
            } else {
                continue;
            };
            if let Some(enum_fq) = enum_fq_of_type(cx, &prop_ty) {
                out.fact(NAV_ENUM_FIELD, m, f.span(m).0, fq.as_bytes(), enum_fq.as_bytes(), b"", 0);
            }
        }
    }
}

fn enum_fq_of_type(cx: &mut Typed, t: &Ty) -> Option<String> {
    let fq = ty::fq_of(t)?;
    let is_enum = match cx.sem.class(fq)? {
        Cls::Proj(id) => cx.sem.w.decl(id).kind == DeclKind::EnumClass,
        Cls::Lib(l) => l.kind == cp::ClassKind::EnumClass,
    };
    is_enum.then(|| fq.to_string())
}

/// Finds the argument expression passed for any parameter whose name is in `param_names` across
/// all compatible resolved callees of `call`.
fn find_param_arg(cx: &mut Typed, call: u32, param_names: &[&str]) -> Option<u32> {
    let callees = cx.callees(call).ok()?;
    if callees.is_empty() {
        return None;
    }
    // Keep only overloads that accept the call's argument shape & names.
    let mut matching: Vec<(usize, Vec<(u32, usize)>)> = Vec::new();
    for (i, c) in callees.iter().enumerate() {
        if let Some(args) = cx.arguments(call, c) {
            matching.push((i, args));
        }
    }
    if matching.is_empty() {
        return None;
    }
    // When multiple overloads still match (e.g. `NavController.navigate(Int)` vs `navigate(T)`
    // or `NavGraph.setStartDestination(String)` vs `setStartDestination(T)`), narrow to those
    // whose parameter types are compatible with the actual argument types.
    if matching.len() > 1 {
        let mut arg_fqs: Vec<(u32, Option<String>)> = Vec::new();
        for (_, args) in &matching {
            for &(e, _) in args {
                if !arg_fqs.iter().any(|(x, _)| *x == e) {
                    let t = cx.sem.type_of(e);
                    let fq = ty::fq_of(&t).map(str::to_string).or_else(|| {
                        if cx.f.tree.k(e) == K::DotQualified {
                            if let Qual::Class(fq) = cx.sem.qualifier(e) {
                                return Some(fq.to_string());
                            }
                        }
                        None
                    });
                    arg_fqs.push((e, fq));
                }
            }
        }
        let filtered: Vec<(usize, Vec<(u32, usize)>)> = matching
            .iter()
            .filter(|(ci, args)| {
                let c = &callees[*ci];
                args.iter().all(|&(e, idx)| {
                    let Some(p) = c.sig.params.get(idx) else { return false };
                    let pt = ty::subst(&p.ty, &c.env);
                    let Some(pfq) = ty::fq_of(&pt) else { return true };
                    if pfq == "kotlin.Any" || pfq == "java.lang.Object" {
                        return true;
                    }
                    let Some(Some(afq)) = arg_fqs.iter().find(|(x, _)| *x == e).map(|(_, f)| f) else {
                        return true;
                    };
                    cx.is_subclass_of(afq, pfq)
                })
            })
            .cloned()
            .collect();
        if !filtered.is_empty() {
            matching = filtered;
        }
    }
    let mut found: Option<u32> = None;
    for (ci, args) in &matching {
        let c = &callees[*ci];
        let arg = args.iter().find_map(|&(expr, idx)| {
            let p = c.sig.params.get(idx)?;
            param_names.contains(&&*p.name).then_some(expr)
        })?;
        match found {
            None => found = Some(arg),
            Some(prev) if prev == arg => {}
            Some(_) => return None,
        }
    }
    found
}

/// Mirrors `androidx.navigation.lint.UtilKt.isClassReference(checkClass=true, checkInterface=true,
/// checkCompanion=true)`: returns `Some(simple_name)` when `expr` is a simple or qualified name
/// reference resolving to a class, interface, or companion object (NOT a plain `object`, variable,
/// constructor call, or `::class` literal).
fn is_class_reference(cx: &mut Typed, expr: u32) -> Option<String> {
    let f = cx.f;
    let tree = f.tree;
    let fq: String = match tree.k(expr) {
        K::NameRef => match cx.sem.resolve_value(expr, f.text(expr)) {
            Val::Classifier(fq) => fq.to_string(),
            _ => return None,
        },
        K::DotQualified => match cx.sem.qualifier(expr) {
            Qual::Class(fq) => fq.to_string(),
            _ => return None,
        },
        _ => return None,
    };
    class_ref_simple_name(cx, &fq)
}

fn class_ref_simple_name(cx: &mut Typed, fq: &str) -> Option<String> {
    match cx.sem.class(fq)? {
        Cls::Proj(id) => {
            let fs = &cx.sem.w.files[id.0 as usize];
            let d = &fs.decls[id.1 as usize];
            match d.kind {
                DeclKind::Object => None, // plain `object Route` is a valid route instance!
                DeclKind::Companion => Some(d.name.to_string()),
                DeclKind::Class | DeclKind::Interface | DeclKind::AnnotationClass | DeclKind::EnumClass => {
                    // When a class with a companion object is referenced as an expression
                    // (`RouteWithCompanion`), Kotlin resolves the expression to its companion
                    // object, whose `KaClassSymbol.name` is the companion's name (`Companion` or
                    // its explicit name).
                    if let Some(comp) = d
                        .children
                        .iter()
                        .map(|&c| &fs.decls[c as usize])
                        .find(|c| c.kind == DeclKind::Companion)
                    {
                        Some(comp.name.to_string())
                    } else {
                        Some(d.name.to_string())
                    }
                }
                _ => None,
            }
        }
        Cls::Lib(l) => match l.kind {
            cp::ClassKind::Object | cp::ClassKind::EnumEntry => None,
            cp::ClassKind::CompanionObject => Some(fq.rsplit('.').next().unwrap_or("Companion").to_string()),
            cp::ClassKind::Class | cp::ClassKind::Interface | cp::ClassKind::AnnotationClass | cp::ClassKind::EnumClass => {
                if let Some(comp_fq) = l.companion.as_deref() {
                    Some(comp_fq.rsplit('.').next().unwrap_or("Companion").to_string())
                } else {
                    Some(fq.rsplit('.').next().unwrap_or(fq).to_string())
                }
            }
        },
    }
}

fn name_location_start(f: &KtFile, expr: u32) -> u32 {
    f.span(expr).0
}

fn check_wrong_start_destination(cx: &mut Typed, call: u32, param_names: &[&str], out: &mut Sink) {
    let Some(arg) = find_param_arg(cx, call, param_names) else { return };
    let Some(class_name) = is_class_reference(cx, arg) else { return };
    let msg = format!(
        "StartDestination should not be a simple class name reference.\n\
         Did you mean to call its constructor {class_name}(...)?\n\
         If the class {class_name} does not contain arguments,\n\
         you can also pass in its KClass reference {class_name}::class"
    );
    out.report(&WRONG_START_DESTINATION_TYPE, arg, name_location_start(cx.f, arg), msg);
}

fn check_wrong_navigate_route(cx: &mut Typed, call: u32, out: &mut Sink) {
    let Some(arg) = find_param_arg(cx, call, &["route"]) else { return };
    let is_class_literal = cx.f.tree.k(arg) == K::ClassLiteral;
    let is_class_ref = is_class_reference(cx, arg).is_some();
    if is_class_literal || is_class_ref {
        out.report(
            &WRONG_NAVIGATE_ROUTE_TYPE,
            arg,
            name_location_start(cx.f, arg),
            "The route should be a destination class instance or destination object.",
        );
    }
}

fn record_type_safe_destination_use(cx: &mut Typed, call: u32, name: &[u8], out: &mut Sink) {
    let Ok(callees) = cx.callees(call) else { return };
    if callees.is_empty() {
        return;
    }
    let Some(first) = callees.first() else { return };
    let dest_fq: Option<String> = if first.sig.kind == SigKind::Ctor {
        if !callees.iter().all(|c| c.sig.kind == SigKind::Ctor && NAV_BUILDER_CTORS.contains(&&*c.sig.owner)) {
            return;
        }
        route_kclass_type(cx, call)
    } else {
        // Method call: package must be `androidx.navigation` or `androidx.navigation.compose`
        // (walking outer classes for nested classes such as `NavDeepLink.Builder`).
        let in_nav_pkg = callees.iter().all(|c| {
            let pkg = if c.sig.member {
                package_of_owner(cx, &c.sig.owner)
            } else {
                c.sig.owner.to_string()
            };
            pkg == NAV_PKG || pkg == NAV_COMPOSE_PKG
        });
        if !in_nav_pkg {
            return;
        }
        let is_provider_navigation = name == b"navigation" && call_receiver_is_exact(cx, call, NAVIGATOR_PROVIDER_FQ);
        if is_provider_navigation {
            route_kclass_type(cx, call)
        } else {
            first_type_arg_fq(cx, call)
        }
    };
    if let Some(fq) = dest_fq {
        out.fact(NAV_DEST_USE, call, cx.f.span(call).0, fq.as_bytes(), b"", b"", 0);
    }
}

/// The package of the class `owner_fq`.
pub(super) fn package_of_owner(cx: &mut Typed, owner_fq: &str) -> String {
    let mut cur = owner_fq.to_string();
    for _ in 0..8 {
        match cx.sem.class(&cur) {
            Some(Cls::Proj(id)) => {
                return cx.sem.w.files[id.0 as usize].package.to_string();
            }
            Some(Cls::Lib(_)) => {
                let Some((before, last)) = cur.rsplit_once('.') else { return String::new() };
                if cx.sem.w.cp.class(before).is_some_and(|outer| outer.nested.iter().any(|n| &**n == last)) {
                    cur = before.to_string();
                } else {
                    return before.to_string();
                }
            }
            None => return cur.rsplit_once('.').map_or("", |(p, _)| p).to_string(),
        }
    }
    cur.rsplit_once('.').map_or("", |(p, _)| p).to_string()
}

fn call_receiver_is_exact(cx: &mut Typed, call: u32, expected_fq: &str) -> bool {
    if let Some(recv) = cx.sem.call_receiver(call) {
        let t = cx.sem.type_of(recv);
        return ty::fq_of(&t) == Some(expected_fq);
    }
    let Ok(cands) = cx.sem.call_cands(call) else { return false };
    !cands.is_empty() && cands.iter().all(|c| c.recv.as_ref().and_then(ty::fq_of) == Some(expected_fq))
}

fn first_type_arg_fq(cx: &mut Typed, call: u32) -> Option<String> {
    let f = cx.f;
    let list = f.tree.child(call, K::TypeArgumentList)?;
    let first_proj = f.tree.children(list).find(|&c| f.tree.k(c) == K::TypeProjection)?;
    let tr = f.tree.child(first_proj, K::TypeReference)?;
    let t = cx.sem.type_of_ref(tr);
    ty::fq_of(&t).map(str::to_string)
}

fn route_kclass_type(cx: &mut Typed, call: u32) -> Option<String> {
    let arg = find_param_arg(cx, call, &["route"])?;
    let f = cx.f;
    if f.tree.k(arg) != K::ClassLiteral {
        return None;
    }
    let lhs = f.tree.first_child(arg)?;
    let text = f.text_str(lhs).trim();
    let ctx = cx.sem.node_ctx(arg);
    let t = cx.sem.resolve_text(text, &ctx);
    ty::fq_of(&t).map(str::to_string)
}

fn nav_finish(p: &Project, out: &mut ProjectSink) {
    let uses = p.own(NAV_DEST_USE);
    if uses.is_empty() {
        return;
    }
    let decls: HashMap<&[u8], &Fact> = p
        .own(NAV_DECL_LOC)
        .iter()
        .map(|f| (p.s(f.a), f))
        .collect();
    let mut enum_fields: HashMap<&[u8], Vec<&[u8]>> = HashMap::new();
    for ef in p.own(NAV_ENUM_FIELD) {
        enum_fields.entry(p.s(ef.a)).or_default().push(p.s(ef.b));
    }
    for u in uses {
        let dest_fq = p.s(u.a);
        let Some(&decl) = decls.get(dest_fq) else { continue };
        if decl.n & NAV_IS_INTERFACE == 0 && decl.n & NAV_HAS_SERIALIZABLE == 0 {
            out.report(
                &MISSING_SERIALIZABLE_ANNOTATION,
                decl,
                "To use this class or object as a type-safe destination, annotate it with @Serializable",
            );
        }
        if let Some(enums) = enum_fields.get(dest_fq) {
            for &enum_fq in enums {
                let Some(&enum_decl) = decls.get(enum_fq) else {
                    // Matches `BaseTypeSafeDestinationMissingAnnotationDetector.checkMissingKeepAnnotation`:
                    // `toUElement(enumPsiClass) ?: return` stops checking remaining enums when one
                    // is a compiled library enum.
                    break;
                };
                if enum_decl.n & NAV_HAS_KEEP == 0 {
                    out.report(
                        &MISSING_KEEP_ANNOTATION,
                        enum_decl,
                        "To prevent this Enum's serializer from being obfuscated in minified builds, annotate it with @androidx.annotation.Keep",
                    );
                }
            }
        }
    }
}
