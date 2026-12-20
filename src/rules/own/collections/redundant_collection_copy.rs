//! Consecutive redundant collection copies:
//! - `toList().toMutableList()`, `toMutableList().toMutableList()`, `toMutableList().toList()`
//! - `toSet().toMutableSet()`, `toMutableSet().toMutableSet()`, `toMutableSet().toSet()`
//! - `toList().toSet()`, `toList().toMutableSet()`, `toMutableList().toSet()`, `toMutableList().toMutableSet()`
//!
//! Each builds a throwaway intermediate collection just to copy every element again into the
//! final collection. Safe fix deletes the inner copy call when the outer call binds only to
//! stdlib directly on the original receiver.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "RedundantCollectionCopy",
    origin: Origin::Greenlight,
    set: "collections",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Chained collection conversions (`toList().toMutableList()`, `toList().toSet()`, …) copy the elements twice.",
    rationale: "Converting a collection to a list or set and immediately converting it again allocates and populates a throwaway intermediate collection. Calling the final conversion directly does the same work in one allocation.",
    how_to_fix: "Delete the intermediate `.toList()`, `.toMutableList()`, `.toSet()`, or `.toMutableSet()` call.",
    before: "fun copyAsSet(xs: Iterable<String>): Set<String> = xs.toList().toSet()\n",
    after: "fun copyAsSet(xs: Iterable<String>): Set<String> = xs.toSet()\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const REDUNDANT_PAIRS: &[(&[u8], &[u8])] = &[
    (b"toList", b"toMutableList"),
    (b"toMutableList", b"toMutableList"),
    (b"toMutableList", b"toList"),
    (b"toSet", b"toMutableSet"),
    (b"toMutableSet", b"toMutableSet"),
    (b"toMutableSet", b"toSet"),
    (b"toList", b"toSet"),
    (b"toList", b"toMutableSet"),
    (b"toMutableList", b"toSet"),
    (b"toMutableList", b"toMutableSet"),
];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(outer_name) = callee_name(f, n) else { return };
        if !matches!(outer_name, b"toList" | b"toMutableList" | b"toSet" | b"toMutableSet") || pure::arg_count(f, n) != 0 {
            return;
        }
        let Some(outer_q) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let Some(inner_q) = tree.first_child(outer_q).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified)) else {
            return;
        };
        let safe = tree.k(outer_q) == K::SafeQualified;
        if (tree.k(inner_q) == K::SafeQualified) != safe {
            return;
        }
        let Some(inner_call) = tree.last_child(inner_q).filter(|&c| tree.k(c) == K::Call) else { return };
        let Some(inner_name) = callee_name(f, inner_call) else { return };
        if pure::arg_count(f, inner_call) != 0 || !REDUNDANT_PAIRS.contains(&(inner_name, outer_name)) {
            return;
        }
        let inner_str = std::str::from_utf8(inner_name).unwrap_or("");
        let outer_str = std::str::from_utf8(outer_name).unwrap_or("");
        // Require eager `kotlin.collections` (exclude `Sequence`, where dropping `toList()` before
        // `toSet()` changes evaluation order relative to lazy `yield` and `hashCode`).
        if ask::calls_fun_in(cx, inner_call, inner_str, &["kotlin.collections"]) != Some(true) {
            return;
        }
        if ask::calls_fun_in(cx, n, outer_str, &["kotlin.collections"]) != Some(true) {
            return;
        }
        let Some(orig_recv) = tree.first_child(inner_q) else { return };
        let Some(orig_ty) = ask::type_of(cx, orig_recv) else { return };
        if ask::is_subtype(cx, &orig_ty, "kotlin.sequences.Sequence") != Some(false) {
            return;
        }
        // Exclude `Map` (`Map.toList()` returns `List<Pair<K, V>>`, which is NOT directly convertible with `Map.toSet()`).
        if ask::is_subtype(cx, &orig_ty, "kotlin.collections.Map") != Some(false) {
            return;
        }
        // `outer_str` must bind only to stdlib on `orig_ty`.
        if ask::call_on_means(cx, n, &orig_ty, outer_str, |s| s.kind == SigKind::Fun && !s.member && &*s.owner == "kotlin.collections") != Some(true) {
            return;
        }
        let at = tree.first_child(inner_call).unwrap_or(inner_call);
        out.report(
            &META,
            inner_call,
            f.span(at).0,
            format!("`.{inner_str}().{outer_str}()` copies the collection twice; call `.{outer_str}()` directly"),
        );
        if tree.child(inner_call, K::TypeArgumentList).is_some() || tree.child(n, K::TypeArgumentList).is_some() {
            return;
        }
        // For set-to-set conversions (`toSet().toMutableSet()`, `toMutableSet().toSet()`,
        // `toMutableSet().toMutableSet()`), only offer a safe edit when the element type is a
        // built-in type with side-effect-free `hashCode`/`equals`.
        let set_to_set = matches!(inner_name, b"toSet" | b"toMutableSet") && matches!(outer_name, b"toSet" | b"toMutableSet");
        if set_to_set && !has_builtin_hash_elements(&orig_ty) {
            return;
        }
        if let Some(del) = edit::delete_chained_call(f, inner_call) {
            out.fix(del);
        }
    }
}

fn has_builtin_hash_elements(recv_ty: &Ty) -> bool {
    let Ty::Class { fq, args, .. } = recv_ty else { return false };
    if matches!(
        &**fq,
        "kotlin.BooleanArray"
            | "kotlin.ByteArray"
            | "kotlin.CharArray"
            | "kotlin.DoubleArray"
            | "kotlin.FloatArray"
            | "kotlin.IntArray"
            | "kotlin.LongArray"
            | "kotlin.ShortArray"
    ) {
        return true;
    }
    let Some(elem) = args.first() else { return false };
    matches!(
        ty::fq_of(&elem.ty),
        Some(
            "kotlin.Boolean"
                | "kotlin.Byte"
                | "kotlin.Char"
                | "kotlin.Double"
                | "kotlin.Float"
                | "kotlin.Int"
                | "kotlin.Long"
                | "kotlin.Short"
                | "kotlin.UByte"
                | "kotlin.UInt"
                | "kotlin.ULong"
                | "kotlin.UShort"
                | "kotlin.String"
        )
    )
}
