//! A class annotated with `@androidx.compose.runtime.Immutable` that declares a mutable `var`
//! backing property or a provably mutable collection/builder field (`MutableList`, `MutableSet`,
//! `MutableMap`, `ArrayList`, `HashMap`, `StringBuilder`, …).
//!
//! `@Immutable` promises the Compose compiler that no publicly visible property will EVER
//! change after construction, allowing the compiler to promote property reads to static
//! expressions and skip equality checks. Violating that contract causes silent missed
//! recompositions.
//!
//! Intentionally allows read-only `List`/`Set`/`Map` and packed primitive arrays (`ByteArray`,
//! `IntArray`, `FloatArray`, `LongArray`, …) on `@Immutable` classes, since Kotlin has no
//! stdlib immutable list or immutable primitive array and wrapping them in an `@Immutable` class
//! is the standard idiomatic pattern when the author guarantees they are never mutated.

use crate::rules::own::prelude::*;
use crate::rules::own::stability::IMMUTABLE_ANN;
use crate::rules::psi;

pub static META: RuleMeta = RuleMeta {
    id: "MisleadingComposeStabilityAnnotation",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "A class annotated `@Immutable` contains a mutable `var` or mutable collection/builder property.",
    rationale: "Compose's `@Immutable` contract promises that no property will ever change after construction. Declaring a `var` or a `MutableList`/`MutableMap`/`HashMap`/`StringBuilder` field inside an `@Immutable` class breaks that contract and can cause Compose to silently skip recompositions when data mutates.",
    how_to_fix: "Change `var` properties to `val` and replace mutable collections (`MutableList`, `MutableSet`, `MutableMap`, `ArrayList`, `HashMap`) with immutable ones (`ImmutableList`/`PersistentList`), or remove `@Immutable` (use `@Stable` only if mutations go through Compose snapshot `State`).",
    before: "import androidx.compose.runtime.Immutable\n\n@Immutable\ndata class CounterState(var count: Int)\n",
    after: "import androidx.compose.runtime.Immutable\n\n@Immutable\ndata class CounterState(val count: Int)\n",
    autofix: Autofix::None,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const PROVABLY_MUTABLE_TYPES: &[&str] = &[
    "java.lang.StringBuffer",
    "java.lang.StringBuilder",
    "java.util.ArrayDeque",
    "java.util.ArrayList",
    "java.util.HashMap",
    "java.util.HashSet",
    "java.util.LinkedHashMap",
    "java.util.LinkedHashSet",
    "java.util.LinkedList",
    "java.util.TreeMap",
    "java.util.TreeSet",
    "kotlin.collections.ArrayDeque",
    "kotlin.collections.ArrayList",
    "kotlin.collections.HashMap",
    "kotlin.collections.HashSet",
    "kotlin.collections.LinkedHashMap",
    "kotlin.collections.LinkedHashSet",
    "kotlin.collections.MutableCollection",
    "kotlin.collections.MutableIterable",
    "kotlin.collections.MutableList",
    "kotlin.collections.MutableMap",
    "kotlin.collections.MutableSet",
    "kotlin.text.StringBuilder",
];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Class]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        if psi::is_interface(f, n) || psi::is_enum(f, n) || f.has_modifier(n, Soft::Annotation) {
            return;
        }
        // Fast pure-syntax gate: class must have at least one annotation mentioning `Immutable`.
        if !f.annotations(n).any(|a| f.text(a).windows(9).any(|w| w == b"Immutable")) {
            return;
        }
        // Resolve the annotation to `androidx.compose.runtime.Immutable`.
        let mut ctx = None;
        let has_imm = f.annotations(n).any(|e| cx.annotation_fq_in(e, &mut ctx).as_deref() == Some(IMMUTABLE_ANN));
        if !has_imm {
            return;
        }
        let cname = String::from_utf8_lossy(f.name(n).unwrap_or(b"Class")).into_owned();

        // Check primary constructor `val`/`var` properties (skip `private` internal caches:
        // Compose's `@Immutable` contract applies to publicly observable properties).
        if let Some(pc) = tree.child(n, K::PrimaryConstructor) {
            for p in psi::value_params(f, pc) {
                if f.has_modifier(p, Soft::Private) {
                    continue;
                }
                let is_var = f.own_token(p, T::Var).is_some();
                let is_val = f.own_token(p, T::Val).is_some();
                if !is_var && !is_val {
                    continue;
                }
                check_prop(cx, p, &cname, is_var, out);
            }
        }

        // Check body properties with backing fields (skip `private` internal caches).
        for m in psi::members(f, n).filter(|&m| tree.k(m) == K::Property) {
            if f.has_modifier(m, Soft::Private)
                || psi::receiver_type(f, m).is_some()
                || tree.child(m, K::PropertyDelegate).is_some()
                || f.has_modifier(m, Soft::Abstract)
                || f.has_modifier(m, Soft::Expect)
                || f.has_modifier(m, Soft::Const)
            {
                continue;
            }
            // Skip computed properties without backing fields.
            let has_field = psi::initializer(f, m).is_some()
                || f.has_modifier(m, Soft::Lateinit)
                || !tree.children(m).any(|c| tree.k(c) == K::PropertyAccessor);
            if !has_field {
                continue;
            }
            let is_var = f.own_token(m, T::Var).is_some();
            check_prop(cx, m, &cname, is_var, out);
        }
    }
}

fn check_prop(cx: &mut Typed, prop: u32, cname: &str, is_var: bool, out: &mut Sink) {
    let f = cx.f;
    let pname = String::from_utf8_lossy(f.name(prop).unwrap_or(b"_")).into_owned();
    if is_var {
        out.report(
            &META,
            prop,
            f.span(prop).0,
            format!("`@Immutable` class `{cname}` has mutable `var {pname}`; change it to `val` or remove `@Immutable`"),
        );
        return;
    }
    let prop_ty = if let Some(tr) = psi::declared_type(f, prop) {
        cx.sem.type_of_ref(tr)
    } else if f.tree.k(prop) == K::Property {
        psi::initializer(f, prop).map_or(Ty::Unknown, |init| cx.sem.type_of(init))
    } else {
        Ty::Unknown
    };
    let Some(fq) = ty::fq_of(&prop_ty) else { return };
    if PROVABLY_MUTABLE_TYPES.binary_search(&fq).is_ok() {
        let short = fq.rsplit('.').next().unwrap_or(fq);
        out.report(
            &META,
            prop,
            f.span(prop).0,
            format!("`@Immutable` class `{cname}` holds mutable type `{short}` in `{pname}`; use an immutable collection or remove `@Immutable`"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::PROVABLY_MUTABLE_TYPES;

    #[test]
    fn provably_mutable_types_is_sorted() {
        assert!(PROVABLY_MUTABLE_TYPES.windows(2).all(|w| w[0] < w[1]));
    }
}
