//! lint's `KotlinNullnessAnnotationDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/KotlinNullnessAnnotationDetector.kt`.
//! Issues:
//! - KotlinNullnessAnnotation: Kotlin nullability annotation (kotlin-syntactic)
//!
//! An annotation `@Nullable`, `@NonNull`, `@NotNull` or `@Nonnull` (any package; the name lint
//! prints is the last segment of the qualified name, so an import alias prints the original name)
//! on a Kotlin declaration, compared with the nullness UAST gives the declaration's type. lint
//! reports a contradiction as an error and a redundant non-`javax.annotation` annotation as a
//! warning (`Incident.overrideSeverity(Severity.WARNING)`). greenlight reports both with matching
//! per-finding severity (`out.report_with`).
//!
//! What greenlight decides from the written type (nullable when the type reference ends with `?`):
//! - a property (member or top-level; target none or `@get:`) without a custom getter, with a
//!   written type (`lateinit` included);
//! - a function (member or top-level) with a written return type other than `Unit`/`Nothing`
//!   (with a block body and no written type it returns `Unit`, which has no nullness: nothing);
//! - a parameter of such a function, of a constructor, or of a property setter (whose nullness is
//!   the property's type). lint measured: an annotation on a *function's* parameter is reported a
//!   second time against the function's own return type (UAST also hands the annotation to the
//!   method), located at the parameter and naming the return type; that second finding is
//!   reported the same way (only when it is a contradiction, and only for a written return type).
//! Left out: inferred types, a type that is a type parameter or a type alias declared in the
//! file (lint resolves them), other use-site targets, an element that also carries an explicit
//! `org.jetbrains.annotations` nullness annotation (UAST's own one may not be the one it finds),
//! local declarations and lambda parameters (lint reports none).

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static KOTLIN_NULLNESS_ANNOTATION: RuleMeta = RuleMeta {
    id: "KotlinNullnessAnnotation",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&KOTLIN_NULLNESS_ANNOTATION];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const NAMES: &[&[u8]] = &[b"Nullable", b"NonNull", b"NotNull", b"Nonnull"];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::AnnotationEntry]
    }

    fn node(&self, f: &KtFile, entry: u32, out: &mut Sink) {
        let simple = f.annotation_name(entry);
        let Some((name, is_javax)) = annotation_name(f, entry, simple) else { return };
        let Some(list) = f.tree.parent_of(entry).filter(|&l| f.tree.k(l) == K::ModifierList) else { return };
        let Some(decl) = f.tree.parent_of(list) else { return };
        let target = use_site_target(f, entry);
        if has_explicit_jetbrains_nullness(f, list, entry) {
            return;
        }
        let declared_nullable = name.ends_with(b"Nullable");
        match f.tree.k(decl) {
            K::Property => {
                if is_local(f, decl) || !matches!(target, None | Some(b"get") | Some(b"field")) || has_getter(f, decl) {
                    return;
                }
                let Some(t) = declared_type(f, decl) else { return };
                if let Some(nullable) = nullness(f, t, decl) {
                    report(f, out, entry, f.span(entry).0, name, is_javax, declared_nullable, nullable, Some(t));
                }
            }
            K::Fun => {
                if target.is_some() || !is_member_or_top_level(f, decl) {
                    return;
                }
                let Some(t) = return_type(f, decl) else { return };
                if let Some(nullable) = function_nullness(f, t, decl) {
                    report(f, out, entry, f.span(entry).0, name, is_javax, declared_nullable, nullable, Some(t));
                }
            }
            K::ValueParameter => {
                if target.is_some() {
                    return;
                }
                let Some(owner) = f.tree.parent_of(decl).and_then(|l| f.tree.parent_of(l)) else { return };
                match f.tree.k(owner) {
                    K::Fun => {
                        let Some(t) = declared_type(f, decl) else { return };
                        if let Some(nullable) = nullness(f, t, decl) {
                            report(f, out, entry, f.span(entry).0, name, is_javax, declared_nullable, nullable, Some(t));
                        }
                        // The second visit, against the method's return type, at the parameter
                        // (a local function is no UAST method: no second visit).
                        if !is_member_or_top_level(f, owner) {
                            return;
                        }
                        if let Some(rt) = return_type(f, owner) {
                            if let Some(nullable) = function_nullness(f, rt, owner) {
                                report(f, out, entry, f.span(decl).0, name, is_javax, declared_nullable, nullable, Some(rt));
                            }
                        }
                    }
                    K::PrimaryConstructor | K::SecondaryConstructor => {
                        let Some(t) = declared_type(f, decl) else { return };
                        if let Some(nullable) = nullness(f, t, decl) {
                            report(f, out, entry, f.span(entry).0, name, is_javax, declared_nullable, nullable, Some(t));
                        }
                    }
                    K::PropertyAccessor => {
                        // A setter's parameter has the property's nullness.
                        let Some(prop) = f.tree.parent_of(owner).filter(|&p| f.tree.k(p) == K::Property) else { return };
                        if is_local(f, prop) {
                            return;
                        }
                        let Some(pt) = declared_type(f, prop) else { return };
                        let own = declared_type(f, decl);
                        if let Some(nullable) = nullness(f, pt, prop) {
                            report(f, out, entry, f.span(entry).0, name, is_javax, declared_nullable, nullable, own);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// The annotation's simple name as lint prints it (the qualified name's last segment) and whether
/// it belongs to (or may come from) `javax.annotation`, if it is one of the four.
fn annotation_name<'a>(f: &KtFile<'a>, entry: u32, simple: &'a [u8]) -> Option<(&'a [u8], bool)> {
    let ty = f.tree.child(entry, K::TypeReference)?;
    let text = f.text(ty);
    let (name, qualified) = if text.contains(&b'.') {
        (simple, Some(text))
    } else {
        match imported(f, text) {
            Some(path) => (&path[path.iter().rposition(|&b| b == b'.').map_or(0, |i| i + 1)..], Some(path)),
            None => (text, None),
        }
    };
    if !NAMES.contains(&name) {
        return None;
    }
    let is_javax = match qualified {
        Some(q) => q.starts_with(b"javax.annotation."),
        None => imports(f).any(|i| i.star && i.path == b"javax.annotation") || package_name(f) == b"javax.annotation",
    };
    // A JetBrains annotation is also what UAST uses to express the Kotlin type's nullness, and
    // lint may find the annotation itself (a function's) as that: left out, as is one whose
    // package greenlight cannot see (`NotNull`/`Nullable` not imported by name).
    match qualified {
        Some(q) if q.starts_with(b"org.jetbrains.annotations.") => None,
        None if name == b"NotNull" || name == b"Nullable" => {
            if imports(f).any(|i| i.star && i.path == b"org.jetbrains.annotations") || package_name(f) == b"org.jetbrains.annotations" {
                None
            } else {
                Some((name, is_javax))
            }
        }
        _ => Some((name, is_javax)),
    }
}

/// `get` of `@get:Nullable`.
fn use_site_target<'a>(f: &KtFile<'a>, entry: u32) -> Option<&'a [u8]> {
    let ty = f.tree.child(entry, K::TypeReference)?;
    let (start, _) = f.span(entry);
    let (ty_start, _) = f.span(ty);
    let between = &f.src[start as usize + 1..ty_start as usize];
    let colon = between.iter().position(|&b| b == b':')?;
    Some(between[..colon].trim_ascii())
}

/// Whether another annotation of the element is an explicit JetBrains nullness annotation.
fn has_explicit_jetbrains_nullness(f: &KtFile, list: u32, entry: u32) -> bool {
    f.tree.children(list).any(|e| {
        if e == entry || f.tree.k(e) != K::AnnotationEntry {
            return false;
        }
        let Some(ty) = f.tree.child(e, K::TypeReference) else { return false };
        let text = f.text(ty);
        let fq = if text.contains(&b'.') { Some(text) } else { imported(f, text) };
        match fq {
            Some(q) => q == b"org.jetbrains.annotations.NotNull" || q == b"org.jetbrains.annotations.Nullable",
            // Not imported by name: it may be one (a star import or the same package).
            None => text == b"NotNull" || text == b"Nullable",
        }
    })
}

fn is_member_or_top_level(f: &KtFile, d: u32) -> bool {
    matches!(f.tree.parent_of(d).map(|p| f.tree.k(p)), Some(K::ClassBody) | Some(K::File))
}

fn has_getter(f: &KtFile, prop: u32) -> bool {
    f.tree.children(prop).any(|c| {
        if f.tree.k(c) != K::PropertyAccessor {
            return false;
        }
        // The `get`/`set` keyword follows the accessor's modifiers.
        let skip = f.tree.child(c, K::ModifierList).map_or(0, |l| f.tree.tok_end[l as usize] - f.tree.tok_start[c as usize]);
        f.tok(f.tree.tok_start[c as usize] + skip).soft() == Soft::Get
    })
}

/// The nullness of a function's written return type; `None` for `Unit`/`Nothing` (no nullness
/// in UAST) and where greenlight cannot tell.
fn function_nullness(f: &KtFile, t: u32, fun: u32) -> Option<bool> {
    let text = f.text(t).trim_ascii();
    if text == b"Unit" || text == b"Nothing" || text == b"kotlin.Unit" || text == b"kotlin.Nothing" {
        return None;
    }
    nullness(f, t, fun)
}

/// Whether a written type is nullable, where the text decides: `None` for a type parameter or a
/// type alias of this file (lint resolves them), or a parenthesized type.
fn nullness(f: &KtFile, t: u32, at: u32) -> Option<bool> {
    nullness_at_depth(f, t, at, 0)
}

fn nullness_at_depth(f: &KtFile, t: u32, at: u32, depth: u32) -> Option<bool> {
    let text = f.text(t).trim_ascii();
    if text.ends_with(b"?") {
        return Some(true);
    }
    if text.starts_with(b"(") && text.ends_with(b")") {
        return None;
    }
    if let Some(name) = crate::rules::lint::chrome_os_source::type_name(f, t) {
        if !name.contains(&b'.') {
            if is_type_parameter(f, at, name) {
                return None;
            }
            // A type alias of this file: its own type's nullness (lint resolves it).
            if let Some(alias) = f.tree.descendants(0).find(|&d| f.tree.k(d) == K::TypeAlias && f.name(d) == Some(name)) {
                if f.tree.child(alias, K::TypeParameterList).is_some() || depth > 8 {
                    return None;
                }
                let target = f.tree.children(alias).find(|&c| f.tree.k(c) == K::TypeReference)?;
                return nullness_at_depth(f, target, alias, depth + 1);
            }
        }
    }
    Some(false)
}

/// Whether a name is a type parameter of a declaration around `at`.
fn is_type_parameter(f: &KtFile, at: u32, name: &[u8]) -> bool {
    let mut cur = Some(at);
    while let Some(d) = cur {
        if let Some(list) = f.tree.child(d, K::TypeParameterList) {
            if f.tree.children(list).any(|p| f.tree.k(p) == K::TypeParameter && f.name(p) == Some(name)) {
                return true;
            }
        }
        cur = f.tree.parent_of(d);
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn report(f: &KtFile, out: &mut Sink, entry: u32, off: u32, name: &[u8], is_javax: bool, declared_nullable: bool, nullable: bool, type_ref: Option<u32>) {
    let contradiction = declared_nullable != nullable;
    if !contradiction && is_javax {
        return;
    }
    let name = String::from_utf8_lossy(name);
    let mut msg = if contradiction {
        format!("Do not use `@{name}` in Kotlin; the nullability is determined by the Kotlin type ")
    } else {
        format!("Do not use `@{name}` in Kotlin; the nullability is already implied by the Kotlin type ")
    };
    if let Some(t) = type_ref {
        msg.push('`');
        msg.push_str(&String::from_utf8_lossy(f.text(t).trim_ascii()));
        msg.push_str("` ");
    }
    if contradiction {
        if nullable {
            msg.push_str("ending with `?` which declares it nullable, contradicting the annotation");
        } else {
            msg.push_str("**not** ending with `?` which declares it not nullable, contradicting the annotation");
        }
        out.report(&KOTLIN_NULLNESS_ANNOTATION, entry, off, msg);
    } else {
        if nullable {
            msg.push_str("ending with `?`");
        } else {
            msg.push_str("**not** ending with `?`");
        }
        out.report_with(&KOTLIN_NULLNESS_ANNOTATION, entry, off, Some(Severity::Warning), msg);
    }
}
