//! `xs.sorted().size` / `.count()` / `.isEmpty()` / `.isNotEmpty()` / `.any()` / `.none()`:
//! sorting copies and orders every element in O(n log n) only to inspect its cardinality, which
//! sorting never changes.
//!
//! Reports for stdlib `sorted()`, `sortedDescending()`, `sortedBy { … }`, `sortedByDescending { … }`,
//! and `sortedWith(…)` on `Iterable`, `Array`, and primitive arrays (plus `Sequence` for
//! `count`/`any`/`none`). The safe fix deletes `.sorted()` / `.sortedDescending()` when the
//! terminal binds to stdlib directly on the unsorted receiver; for `sortedBy`/`sortedWith` the
//! edit is withheld (the selector/comparator may have side effects).

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "SortedCardinality",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Sorting a collection only to check its size or emptiness wastes O(n log n) work and a copy.",
    rationale: "`sorted()` and its variants copy the collection and sort every element, which cannot change how many elements it contains. Dropping the sort avoids both the copy and the comparisons.",
    how_to_fix: "Remove the `.sorted()` (or `.sortedDescending()` / `.sortedBy { … }` / `.sortedWith(…)`) call before `.size`, `.count()`, `.isEmpty()`, `.isNotEmpty()`, `.any()`, or `.none()`.",
    before: "fun countUsers(names: List<String>): Int = names.sorted().size\n",
    after: "fun countUsers(names: List<String>): Int = names.size\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const SORT_FUNS: &[&[u8]] = &[b"sorted", b"sortedDescending", b"sortedBy", b"sortedByDescending", b"sortedWith"];
const TERMINAL_CALLS: &[&[u8]] = &[b"count", b"isEmpty", b"isNotEmpty", b"any", b"none"];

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
        let Some(sort_name) = callee_name(f, n) else { return };
        if !SORT_FUNS.contains(&sort_name) {
            return;
        }
        let sort_name_str = std::str::from_utf8(sort_name).unwrap_or("");
        let is_natural = matches!(sort_name, b"sorted" | b"sortedDescending");
        if is_natural && pure::arg_count(f, n) != 0 {
            return;
        }
        if !is_natural && pure::arg_count(f, n) != 1 {
            return;
        }
        // `recv.sorted()` (or `?.`), itself the receiver of `.size` / `.count()` / ...
        let Some(inner) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let Some(outer) = tree.parent_of(inner).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.first_child(q) == Some(inner)) else {
            return;
        };
        let Some(sel) = tree.last_child(outer).filter(|&s| s != inner) else { return };
        let safe = tree.k(outer) == K::SafeQualified;
        if (tree.k(inner) == K::SafeQualified) != safe {
            return;
        }

        // Check terminal shape (must be 0-arg call or `.size`).
        let terminal_name = match tree.k(sel) {
            K::NameRef if ident(f, sel) == b"size" => "size",
            K::Call => {
                let Some(cn) = callee_name(f, sel) else { return };
                if !TERMINAL_CALLS.contains(&cn) || pure::arg_count(f, sel) != 0 {
                    return;
                }
                std::str::from_utf8(cn).unwrap_or("")
            }
            _ => return,
        };

        // Verify sort is stdlib on eager collections/arrays (exclude `Sequence`: sorting a
        // Sequence forces full upstream traversal whereas `any()`/`none()` short-circuits).
        if ask::calls_fun_in(cx, n, sort_name_str, &["kotlin.collections"]) != Some(true) {
            return;
        }
        let Some(recv) = tree.first_child(inner) else { return };
        let Some(recv_ty) = ask::type_of(cx, recv) else { return };
        if ask::is_subtype(cx, &recv_ty, "kotlin.sequences.Sequence") != Some(false) {
            return;
        }

        // Verify terminal is stdlib / Collection.size / Collection.isEmpty.
        if terminal_name == "size" {
            let Ok(props) = cx.sem.selector_props(inner, sel) else { return };
            if props.is_empty()
                || !props.iter().all(|s| s.kind == SigKind::Prop && s.member && matches!(&*s.owner, "kotlin.collections.Collection" | "kotlin.collections.List"))
            {
                return;
            }
        } else {
            let ok = ask::callees(cx, sel, |_, c| {
                let is_stdlib = ask::is_fun_in(c, terminal_name, ask::STDLIB_COLLECTIONS);
                let is_col_member = c.sig.kind == SigKind::Fun
                    && c.sig.member
                    && &*c.sig.name == terminal_name
                    && matches!(&*c.sig.owner, "kotlin.collections.Collection" | "kotlin.collections.List");
                Some(is_stdlib || is_col_member)
            });
            if ok != Some(true) {
                return;
            }
        }

        let can_drop_direct = if terminal_name == "size" {
            // `recv_ty` must itself have `.size` (Collection or Array, not plain Iterable).
            ask::is_subtype(cx, &recv_ty, "kotlin.collections.Collection") == Some(true)
                || matches!(
                    ty::fq_of(&recv_ty),
                    Some(
                        "kotlin.Array"
                            | "kotlin.BooleanArray"
                            | "kotlin.ByteArray"
                            | "kotlin.CharArray"
                            | "kotlin.DoubleArray"
                            | "kotlin.FloatArray"
                            | "kotlin.IntArray"
                            | "kotlin.LongArray"
                            | "kotlin.ShortArray"
                    )
                )
        } else if terminal_name == "isEmpty" {
            ask::is_subtype(cx, &recv_ty, "kotlin.collections.Collection") == Some(true)
                || ask::call_on_means(cx, sel, &recv_ty, "isEmpty", |s| {
                    s.kind == SigKind::Fun && !s.member && &*s.owner == "kotlin.collections"
                }) == Some(true)
        } else {
            ask::call_on_means(cx, sel, &recv_ty, terminal_name, |s| {
                s.kind == SigKind::Fun && !s.member && &*s.owner == "kotlin.collections"
            }) == Some(true)
        };

        let at = tree.first_child(n).unwrap_or(n);
        let msg = if can_drop_direct {
            format!("Sorting with `{sort_name_str}` does not change `{terminal_name}`; remove the sort")
        } else if terminal_name == "size" {
            format!("Sorting with `{sort_name_str}` does not change `{terminal_name}`; use `count()` instead")
        } else {
            format!("Sorting with `{sort_name_str}` does not change `{terminal_name}`; use `none()` instead")
        };
        out.report(&META, n, f.span(at).0, msg);

        // Safe edit only for natural `sorted()`/`sortedDescending()` with built-in Comparable
        // element types (so a custom `compareTo` with side effects is never skipped), no type
        // arguments on either call (`IntArray.count<Int>()` won't compile!), and when the
        // terminal binds directly on `recv_ty`.
        if !can_drop_direct
            || !is_natural
            || tree.child(n, K::TypeArgumentList).is_some()
            || tree.child(sel, K::TypeArgumentList).is_some()
            || !has_builtin_comparable_elements(&recv_ty)
        {
            return;
        }
        if let Some(del) = edit::delete_chained_call(f, n) {
            out.fix(del);
        }
    }
}

/// Whether `recv_ty`'s elements are guaranteed to use built-in side-effect-free `compareTo`.
fn has_builtin_comparable_elements(recv_ty: &Ty) -> bool {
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
