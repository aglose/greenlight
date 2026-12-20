//! `MyEnum.values().size`, `for (x in MyEnum.values())`, `MyEnum.values().forEach/map/filter/…`:
//! `Enum.values()` allocates and clones a fresh array on every call. Kotlin 1.9+ enums provide
//! `MyEnum.entries`, an unmodifiable `EnumEntries` list backed by a single preallocated array.
//!
//! Reports only when:
//! - `kotlin.enums.EnumEntries` is on the classpath (Kotlin 1.9+),
//! - the enum class is a Kotlin enum (not a Java enum, unless `entries` exists — Kotlin generates
//!   synthetic `.entries` for Java enums too in 1.9+, so checking `EnumEntries` on classpath and
//!   verifying it is an enum class covers Kotlin enums reliably; we restrict to Kotlin enums to
//!   avoid older bytecode edge cases),
//! - `values()` is used in a position where `entries` (`List<E>`) is a drop-in replacement:
//!   `.size`, a `for (x in E.values())` loop range, or a chained stdlib collection call that binds
//!   to stdlib on `EnumEntries`.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "EnumValuesAllocation",
    origin: Origin::Greenlight,
    set: "collections",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`Enum.values()` allocates a fresh array copy on every call; use `Enum.entries`.",
    rationale: "Every call to `MyEnum.values()` clones the enum's backing array on the JVM. Since Kotlin 1.9, `MyEnum.entries` returns a pre-allocated, unmodifiable `EnumEntries` list with zero per-call allocation.",
    how_to_fix: "Replace `MyEnum.values()` with `MyEnum.entries` when reading `.size`, iterating in a `for` loop, or calling standard collection operations.",
    before: "enum class Color { RED, GREEN, BLUE }\n\nfun colorCount(): Int = Color.values().size\n",
    after: "enum class Color { RED, GREEN, BLUE }\n\nfun colorCount(): Int = Color.entries.size\n",
    autofix: Autofix::Suggested,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const SAFE_CHAIN_OPS: &[&[u8]] = &[
    b"all",
    b"any",
    b"associate",
    b"associateBy",
    b"associateWith",
    b"count",
    b"filter",
    b"filterNot",
    b"find",
    b"first",
    b"firstNotNullOf",
    b"firstNotNullOfOrNull",
    b"firstOrNull",
    b"flatMap",
    b"fold",
    b"forEach",
    b"forEachIndexed",
    b"groupBy",
    b"joinToString",
    b"last",
    b"lastOrNull",
    b"map",
    b"mapIndexed",
    b"mapNotNull",
    b"none",
    b"single",
    b"singleOrNull",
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
        if callee_name(f, n) != Some(b"values") || pure::arg_count(f, n) != 0 {
            return;
        }
        // Must be `SomeEnum.values()`.
        let Some(dot) = tree.parent_of(n).filter(|&q| tree.k(q) == K::DotQualified && tree.last_child(q) == Some(n)) else {
            return;
        };
        // Check Kotlin 1.9+ stdlib (`kotlin.enums.EnumEntries` must exist on the classpath).
        if cx.sem.class("kotlin.enums.EnumEntries").is_none() {
            return;
        }
        // Resolve receiver as a Kotlin enum class (`Color.values()`).
        let Some(recv) = tree.first_child(dot) else { return };
        let crate::sem::infer::Qual::Class(enum_fq) = cx.sem.qualifier(recv) else { return };
        if !is_kotlin_enum(cx, &enum_fq) {
            return;
        }
        // Make sure no companion object shadows `values()` with a user method.
        if let Ok(cands) = cx.callees_rc(n) {
            if !cands.is_empty() && !cands.iter().all(|c| &*c.sig.owner == &*enum_fq && c.sig.params.is_empty()) {
                return;
            }
        }
        // Verify usage context: `Enum.entries` is a `List<E>` (`EnumEntries<E>`), not `Array<E>`.
        // Only report where `entries` is a drop-in replacement.
        if !safe_usage_for_entries(cx, dot, &enum_fq) {
            return;
        }
        let at = tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, "`values()` allocates a new array on every call; use `entries` instead");
        if no_comments_in_call(f, n) {
            let (s, e) = f.span(n);
            out.fix(Edit { start: s, end: e, text: "entries".to_string() });
        }
    }
}

fn is_kotlin_enum(cx: &mut Typed, fq: &str) -> bool {
    match cx.sem.class(fq) {
        Some(crate::sem::Cls::Proj(id)) => cx.sem.w.files[id.0 as usize].decls[id.1 as usize].kind == crate::sem::stub::DeclKind::EnumClass,
        Some(crate::sem::Cls::Lib(c)) => c.kind == crate::classpath::ClassKind::EnumClass && c.origin == crate::classpath::Origin::Kotlin,
        None => false,
    }
}

fn safe_usage_for_entries(cx: &mut Typed, dot: u32, enum_fq: &str) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(p) = tree.parent_of(dot) else { return false };
    match tree.k(p) {
        K::LoopRange => true,
        K::DotQualified if tree.first_child(p) == Some(dot) => {
            let Some(sel) = tree.last_child(p) else { return false };
            match tree.k(sel) {
                K::NameRef => ident(f, sel) == b"size",
                K::Call => {
                    let Some(cn) = callee_name(f, sel) else { return false };
                    if !SAFE_CHAIN_OPS.contains(&cn) {
                        return false;
                    }
                    let cn_str = std::str::from_utf8(cn).unwrap_or("");
                    let elem_ty = Ty::Class {
                        fq: enum_fq.into(),
                        args: Vec::new(),
                        null: ty::Null::NotNull,
                        ext_fn: false,
                        suspend_fn: false,
                        flex_mut: false,
                    };
                    let array_ty = Ty::Class {
                        fq: "kotlin.Array".into(),
                        args: vec![crate::classpath::TyArg {
                            variance: crate::classpath::Variance::Inv,
                            ty: elem_ty.clone(),
                        }],
                        null: ty::Null::NotNull,
                        ext_fn: false,
                        suspend_fn: false,
                        flex_mut: false,
                    };
                    let entries_ty = Ty::Class {
                        fq: "kotlin.enums.EnumEntries".into(),
                        args: vec![crate::classpath::TyArg {
                            variance: crate::classpath::Variance::Inv,
                            ty: elem_ty,
                        }],
                        null: ty::Null::NotNull,
                        ext_fn: false,
                        suspend_fn: false,
                        flex_mut: false,
                    };
                    // BOTH the original `Array<E>.<op>` call AND the replacement `EnumEntries<E>.<op>`
                    // call must resolve exclusively to `kotlin.collections` (so custom `Array<E>.map`
                    // extensions are never silently hijacked).
                    let is_stdlib = |s: &Sig| s.kind == SigKind::Fun && !s.member && &*s.owner == "kotlin.collections";
                    ask::call_on_means(cx, sel, &array_ty, cn_str, is_stdlib) == Some(true)
                        && ask::call_on_means(cx, sel, &entries_ty, cn_str, is_stdlib) == Some(true)
                }
                _ => false,
            }
        }
        _ => false,
    }
}

fn no_comments_in_call(f: &KtFile, call: u32) -> bool {
    let (s, e) = f.span(call);
    let slice = &f.src[s as usize..e as usize];
    !slice.windows(2).any(|w| w == b"//" || w == b"/*")
}
