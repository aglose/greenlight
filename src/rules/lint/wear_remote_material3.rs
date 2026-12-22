//! Wear's Remote Compose Material 3 lint: the checks that ship inside
//! `androidx.wear.compose.remote:remote-material3`'s AAR (`WearRemoteIssueRegistry`), as shipped
//! in 1.0.0-alpha18.
//!
//! Source: https://github.com/androidx/androidx/tree/androidx-main/wear/compose/remote/remote-lint/src/main/java/androidx/wear/compose/remote/lint
//! Issues ported: LocalContentColorUsage, LocalTextStyleUsage.
//!
//! Both are for Wear Material's `LocalContentColor` and `LocalTextStyle` in a `@RemoteComposable`
//! function, where they have no effect. They ask whether what the name resolves to is *called*
//! `LocalContentColor`, and to lint 9.6 a top-level property is its getter, `getLocalContentColor`: so
//! they report an object of that name (which the detectors' own tests declare), and never the
//! property the libraries declare. A run on the real library is in the fixtures (`library`): it is
//! silent, and so is greenlight.
//!
//! lint does report a private property, a member, a local variable or a parameter called so in a
//! file of one of those two packages, and the construction of a class called so in them. That is
//! code only the libraries themselves could have, and is left out.

use super::compose_ui::strip_backticks;
use super::remote_compose::{annotated, has_callable, has_clashing_imports, is_class, is_reference, may_be_nearer, met, receiver_of, REMOTE_COMPOSABLE};
use super::types::Typed;
use crate::classpath::{contains, ClassKind};
use crate::rules::prelude::*;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::DeclKind;
use crate::sem::Cls;

pub const IMPLEMENTED: bool = true;

pub static LOCAL_CONTENT_COLOR_USAGE: RuleMeta = RuleMeta {
    id: "LocalContentColorUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static LOCAL_TEXT_STYLE_USAGE: RuleMeta = RuleMeta {
    id: "LocalTextStyleUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&LOCAL_CONTENT_COLOR_USAGE, &LOCAL_TEXT_STYLE_USAGE];

pub static UNPORTED: &[(&str, &str)] = &[];

const LOCALS: &[(&str, &RuleMeta)] = &[("LocalContentColor", &LOCAL_CONTENT_COLOR_USAGE), ("LocalTextStyle", &LOCAL_TEXT_STYLE_USAGE)];
const PACKAGES: &[&str] = &["androidx.wear.compose.material", "androidx.wear.compose.material3"];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        let f = cx.f;
        let named = LOCALS.iter().any(|(name, issue)| out.is_enabled(issue) && contains(f.src, name.as_bytes()));
        if !named || !contains(f.src, b"RemoteComposable") || f.tree.kind.contains(&K::Error) || has_clashing_imports(cx) {
            return;
        }
        for n in f.tree.descendants(0).filter(|&n| f.tree.k(n) == K::NameRef) {
            // An alias hides the name from the detectors, unless it is one lint's own tests make.
            let written = strip_backticks(f.text(n));
            if (LOCALS.iter().any(|(name, _)| name.as_bytes() == written) || written.starts_with(b"IMPORT_ALIAS")) && is_reference(f, n) {
                usage(cx, n, out);
            }
        }
    }
}

/// `LocalContentColorDetector` and `LocalTextStyleDetector`, the same but for the name: the nearest
/// method around the name is a `@RemoteComposable` one, and what it means is one of `LOCALS`.
fn usage(cx: &mut Typed, n: u32, out: &mut Sink) {
    let f = cx.f;
    let met = met(cx, n);
    if met.nearest == 0 || !met.methods.first().is_some_and(|&m| annotated(cx, m, REMOTE_COMPOSABLE)) {
        return;
    }
    let Some(fq) = object(cx, n) else { return };
    let Some((package, name)) = fq.rsplit_once('.').filter(|(package, _)| PACKAGES.contains(package)) else { return };
    let Some(&(_, issue)) = LOCALS.iter().find(|(local, _)| *local == name) else { return };
    for _ in 0..met.nearest {
        out.report(issue, n, f.span(n).0, format!("Using {package}.{name} inside a @RemoteComposable function has no effect."));
    }
}

/// The object a name means. A class's name where a value is wanted is its companion's, which has
/// a name of its own.
fn object(cx: &mut Typed, n: u32) -> Option<String> {
    let f = cx.f;
    let name = std::str::from_utf8(strip_backticks(f.text(n))).ok()?;
    let fq = match receiver_of(f, n) {
        Some(receiver) => match cx.sem.qualifier(receiver) {
            // The property comes before the object.
            Qual::Package(package) if !has_callable(cx, &package, name) => format!("{package}.{name}"),
            _ => return None,
        },
        None => match cx.sem.resolve_value(n, name.as_bytes()) {
            Val::Classifier(fq) if !may_be_nearer(cx, n, name) && !is_imported_twice(cx, name) => fq.into(),
            _ => return None,
        },
    };
    let is_object = match cx.sem.class(&fq)? {
        Cls::Proj(id) => cx.sem.w.decl(id).kind == DeclKind::Object,
        Cls::Lib(class) => class.kind == ClassKind::Object,
    };
    is_object.then_some(fq)
}

/// Whether two star imports bring in a class of a name that no import names: it means neither.
fn is_imported_twice(cx: &mut Typed, name: &str) -> bool {
    let imports = &cx.sem.fs.imports;
    !imports.iter().any(|i| !i.star && &*i.name == name) && imports.iter().filter(|i| i.star && is_class(cx, &format!("{}.{name}", i.path))).count() > 1
}
