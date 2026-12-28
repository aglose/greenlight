//! lint's `InteroperabilityDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/InteroperabilityDetector.kt`.
//! Issues:
//! - UnknownNullness: Unknown nullness (kotlin-semantic, opt-in)
//!
//! On Kotlin files, `InteroperabilityDetector.createUastHandler` returns its `KotlinVisitor`
//! (only when `UnknownNullness` is enabled) and skips the Java-only checks (`NoHardKeywords`,
//! `LambdaLast`, `KotlinPropertyAccess`).
//!
//! `UnknownNullness` on Kotlin reports public or protected functions and properties (inside a
//! public non-anonymous, non-local class or at file top level) that omit an explicit declared
//! type, carry no nullness annotation, are not `suspend`, and whose inferred expression type is
//! a non-primitive platform (flexible) type (including Java APIs annotated only with
//! warning-level `@RecentlyNonNull` / `@RecentlyNullable`).

use super::types::{Callee, Typed};
use crate::classpath::Origin as LibOrigin;
use crate::rules::prelude::*;
use crate::sem::stub::flag;
use crate::sem::ty::{self, Null, Ty};
use crate::sem::{Cls, SigKind};

pub const IMPLEMENTED: bool = true;

pub static UNKNOWN_NULLNESS: RuleMeta = RuleMeta {
    id: "UnknownNullness",
    origin: Origin::Lint,
    set: "Interoperability:Kotlin Interoperability",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&UNKNOWN_NULLNESS];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[
];

const MSG: &str = "Should explicitly declare type here since implicit type does not specify nullness";

/// Strict nullness annotations (NOT `@RecentlyNullable` / `@RecentlyNonNull`, which Kotlin
/// still treats as flexible platform types).
const STRICT_NULLNESS_ANNS: &[&str] = &[
    "androidx.annotation.Nullable",
    "androidx.annotation.NonNull",
    "android.annotation.Nullable",
    "android.annotation.NonNull",
    "android.support.annotation.Nullable",
    "android.support.annotation.NonNull",
    "org.jetbrains.annotations.Nullable",
    "org.jetbrains.annotations.NotNull",
    "javax.annotation.Nullable",
    "javax.annotation.Nonnull",
    "javax.annotation.CheckForNull",
    "org.jspecify.annotations.Nullable",
    "org.jspecify.annotations.NonNull",
];

#[derive(Default)]
pub struct Check;

fn is_primitive_or_unit(fq: &str) -> bool {
    matches!(
        fq,
        "kotlin.Boolean"
            | "kotlin.Byte"
            | "kotlin.Short"
            | "kotlin.Int"
            | "kotlin.Long"
            | "kotlin.Char"
            | "kotlin.Float"
            | "kotlin.Double"
            | "kotlin.Unit"
            | "kotlin.Nothing"
    )
}

fn is_nullness_ann_name(name: &str) -> bool {
    let simple = name.rsplit('.').next().unwrap_or(name);
    simple.ends_with("Nullable")
        || simple.ends_with("NonNull")
        || simple.ends_with("NotNull")
        || simple.ends_with("Nonnull")
}

fn has_nullness_or_jvm_field_ann(f: &KtFile, decl: u32, check_jvm_field: bool) -> bool {
    let tree = f.tree;
    for a in f.annotations(decl) {
        let Some(ty) = tree.child(a, K::TypeReference) else { continue };
        let name = f.text_str(ty).split('<').next().unwrap_or("").trim();
        if is_nullness_ann_name(name) {
            return true;
        }
        if check_jvm_field && name.rsplit('.').next() == Some("JvmField") {
            return true;
        }
    }
    false
}

/// Mirror `InteroperabilityDetector.Issues.isApi(context, node)` for a Kotlin `fun` or property:
/// - Declaration itself must be public or protected (not `private`, not `internal`).
/// - If enclosed in a class/object, that containing class must be public, non-local, and
///   non-anonymous (`!is UAnonymousClass`).
fn is_kotlin_api(f: &KtFile, decl: u32) -> bool {
    let tree = f.tree;
    if f.has_modifier(decl, Soft::Private) || f.has_modifier(decl, Soft::Internal) {
        return false;
    }
    let Some(parent) = tree.parent_of(decl) else { return false };
    match tree.k(parent) {
        K::File => true,
        K::ClassBody => {
            let Some(cls) = tree.parent_of(parent) else { return false };
            if !matches!(tree.k(cls), K::Class | K::ObjectDeclaration) {
                return false;
            }
            // Anonymous object (`object : ...`).
            if tree.k(cls) == K::ObjectDeclaration && tree.parent_of(cls).is_some_and(|p| tree.k(p) == K::ObjectLiteral) {
                return false;
            }
            // Local class (`containingClassOrObject?.isLocal == true`).
            let Some(cls_parent) = tree.parent_of(cls) else { return false };
            if !matches!(tree.k(cls_parent), K::File | K::ClassBody) {
                return false;
            }
            // Containing class must be public (`evaluator.isPublic(containingClass)`).
            !f.has_modifier(cls, Soft::Private)
                && !f.has_modifier(cls, Soft::Internal)
                && !f.has_modifier(cls, Soft::Protected)
        }
        _ => false,
    }
}

/// Unwrap parens and extract a non-safe-qualified direct call `foo(...)` or `recv.foo(...)`.
/// Safe calls (`recv?.foo(...)`) always produce a definite nullable type, never a platform type.
fn direct_non_safe_call(f: &KtFile, mut expr: u32) -> Option<u32> {
    let tree = f.tree;
    while tree.k(expr) == K::Parenthesized {
        expr = tree.first_child(expr)?;
    }
    match tree.k(expr) {
        K::Call => Some(expr),
        K::DotQualified => tree.last_child(expr).filter(|&c| tree.k(c) == K::Call),
        _ => None,
    }
}

/// Check if a callee has a strict nullness annotation (including external SDK `annotations.zip`).
fn callee_has_strict_nullness(cx: &mut Typed, callee: &Callee) -> Option<bool> {
    if callee.sig.flags & flag::NULL_EXACT != 0 {
        return Some(true);
    }
    let ctx = cx.context(callee)?;
    let anns = cx.relevant(&ctx, STRICT_NULLNESS_ANNS)?;
    Some(anns.iter().any(|info| info.origin == super::types::Origin::Method))
}

fn callee_returns_flexible_java_type(cx: &mut Typed, callee: &Callee) -> Option<bool> {
    if callee.sig.decl.is_some() || callee.sig.kind != SigKind::Fun {
        return Some(false);
    }
    let is_java = matches!(cx.sem.class(&callee.sig.owner), Some(Cls::Lib(l)) if l.origin == LibOrigin::Java);
    if !is_java {
        return Some(false);
    }
    if callee_has_strict_nullness(cx, callee)? {
        return Some(false);
    }
    Some(true)
}

fn is_platform_expr(cx: &mut Typed, expr: u32) -> bool {
    let ty = cx.sem.type_of(expr);
    if matches!(ty, Ty::Unknown) || ty::fq_of(&ty).is_some_and(is_primitive_or_unit) {
        return false;
    }

    // Direct non-safe call: handles both unannotated Java methods (`Null::Platform`) and
    // Android SDK `@RecentlyNonNull` / `@RecentlyNullable` methods (`NULL_EXACT == 0`), while
    // also verifying against external `annotations.zip` strict nullness annotations.
    if let Some(call) = direct_non_safe_call(cx.f, expr) {
        if let Ok(callees) = cx.callees(call) {
            if !callees.is_empty() {
                let mut all_flexible = true;
                for callee in &callees {
                    if callee_returns_flexible_java_type(cx, callee) != Some(true) {
                        all_flexible = false;
                        break;
                    }
                }
                if all_flexible {
                    return true;
                }
                // For a direct call whose callees are known and NOT all flexible Java methods,
                // don't fall through (e.g. strict external `@Nullable` or Kotlin function).
                return false;
            }
        }
    }

    // Direct non-safe Java synthetic getter (`obj.foo` -> `obj.getFoo()`) or Java field (`Locale.US`).
    let inner = deparenthesize(cx.f, expr);
    if cx.f.tree.k(inner) == K::DotQualified {
        if let Some(sel) = cx.f.tree.last_child(inner).filter(|&s| cx.f.tree.k(s) == K::NameRef) {
            if let Some(callee) = cx.getter(sel) {
                return callee_returns_flexible_java_type(cx, &callee) == Some(true);
            }
            if let Some(recv) = cx.f.tree.first_child(inner).filter(|&r| r != sel) {
                let field_name = cx.f.text_str(sel).trim_matches('`');
                let recv_text = cx.f.text_str(recv).trim();
                let owner_fq = if cx.sem.class(recv_text).is_some() {
                    Some(recv_text.to_string())
                } else if cx.f.tree.k(recv) == K::NameRef {
                    match cx.sem.resolve_value(recv, recv_text.as_bytes()) {
                        crate::sem::infer::Val::Classifier(fq) => Some(fq.to_string()),
                        _ => ty::fq_of(&cx.sem.type_of(recv)).map(str::to_string),
                    }
                } else {
                    ty::fq_of(&cx.sem.type_of(recv)).map(str::to_string)
                };
                if let Some(fq) = owner_fq {
                    if let Some(Cls::Lib(lib)) = cx.sem.class(&fq) {
                        if lib.origin == LibOrigin::Java {
                            if let Some((idx, m)) = lib.members.iter().enumerate().find(|(_, m)| {
                                matches!(m.kind, crate::classpath::CallableKind::JavaField | crate::classpath::CallableKind::Prop)
                                    && &*m.name == field_name
                            }) {
                                if m.flags & crate::classpath::callable_flags::NULL_EXACT != 0 {
                                    return false;
                                }
                                let has_strict_ext = cx
                                    .sem
                                    .w
                                    .cp
                                    .class_anns(&fq)
                                    .is_some_and(|ca| {
                                        ca.members
                                            .get(idx)
                                            .and_then(|o| o.as_ref())
                                            .is_some_and(|ma| ma.anns.iter().any(|a| STRICT_NULLNESS_ANNS.contains(&&*a.fq)))
                                    });
                                return !has_strict_ext;
                            }
                        }
                    }
                }
            }
        }
    }

    matches!(&ty, Ty::Class { null: Null::Platform, .. } | Ty::Param { null: Null::Platform, .. })
}

fn check_body_expr(cx: &mut Typed, decl: u32, name_node: u32, expr: u32, out: &mut Sink) {
    if is_platform_expr(cx, expr) {
        out.report(&UNKNOWN_NULLNESS, decl, cx.f.span(name_node).0, MSG);
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Fun, K::Property]
    }

    fn sem_node(&self, cx: &mut Typed, node: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        match tree.k(node) {
            K::Fun => {
                if !is_kotlin_api(f, node) {
                    return;
                }
                if f.has_modifier(node, Soft::Suspend) {
                    return;
                }
                // Must omit explicit return type and have an `=` expression body (block bodies
                // without a declared return type return `Unit`, which is `void`).
                if return_type(f, node).is_some() {
                    return;
                }
                let Some(eq) = f.own_token(node, T::Eq) else { return };
                let Some(body) = tree.children(node).find(|&c| f.tree.tok_start[c as usize] > eq && is_expression(tree.k(c))) else {
                    return;
                };
                if has_nullness_or_jvm_field_ann(f, node, false) {
                    return;
                }
                let Some(name_node) = f.name_node(node) else { return };
                check_body_expr(cx, node, name_node, body, out);
            }
            K::Property => {
                if !is_kotlin_api(f, node) {
                    return;
                }
                if declared_type(f, node).is_some() {
                    return;
                }
                if f.has_modifier(node, Soft::Const) || f.has_modifier(node, Soft::Lateinit) {
                    return;
                }
                // Check if getter is explicitly private.
                for acc in tree.children(node).filter(|&c| tree.k(c) == K::PropertyAccessor) {
                    if f.has_modifier(acc, Soft::Private) {
                        let first_kw = f
                            .tok_range(acc)
                            .find(|&t| matches!(f.tok(t).soft(), Soft::Get | Soft::Set));
                        if first_kw.is_some_and(|t| f.tok(t).soft() == Soft::Get) {
                            return;
                        }
                    }
                }
                if has_nullness_or_jvm_field_ann(f, node, true) {
                    return;
                }
                let Some(init) = initializer(f, node) else { return };
                let Some(name_node) = f.name_node(node) else { return };
                check_body_expr(cx, node, name_node, init, out);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_nullness_is_opt_in() {
        assert!(!UNKNOWN_NULLNESS.default_active);
    }
}
