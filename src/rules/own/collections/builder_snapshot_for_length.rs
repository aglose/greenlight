//! `sb.toString().length`, `sb.toString().isEmpty()`, `sb.toString().isNotEmpty()`,
//! `sb.toString().isBlank()`, `sb.toString().isNotBlank()` on a `StringBuilder` or
//! `StringBuffer`: materializes a throwaway `String` copy just to check its length or emptiness,
//! when `StringBuilder` already implements `CharSequence` directly.
//!
//! Safe fix deletes `.toString()`.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "BuilderSnapshotForLength",
    origin: Origin::Greenlight,
    set: "collections",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`StringBuilder.toString().length` / `.isEmpty()` allocates a throwaway `String` just to check its size.",
    rationale: "`StringBuilder` and `StringBuffer` implement `CharSequence`, so `length`, `isEmpty()`, `isNotEmpty()`, `isBlank()` and `isNotBlank()` work directly on the builder without copying its buffer into a `String`.",
    how_to_fix: "Delete `.toString()` before `.length`, `.isEmpty()`, `.isNotEmpty()`, `.isBlank()`, or `.isNotBlank()`.",
    before: "fun hasContent(sb: StringBuilder): Boolean = sb.toString().isNotEmpty()\n",
    after: "fun hasContent(sb: StringBuilder): Boolean = sb.isNotEmpty()\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const BUILDERS: &[&str] = &["java.lang.StringBuilder", "kotlin.text.StringBuilder", "java.lang.StringBuffer"];
const TEXT_TERMINALS: &[&[u8]] = &[b"isEmpty", b"isNotEmpty", b"isBlank", b"isNotBlank"];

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
        if callee_name(f, n) != Some(b"toString") || pure::arg_count(f, n) != 0 {
            return;
        }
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
        let terminal = match tree.k(sel) {
            K::NameRef if ident(f, sel) == b"length" => "length",
            K::Call => {
                let Some(cn) = callee_name(f, sel) else { return };
                if !TEXT_TERMINALS.contains(&cn) || pure::arg_count(f, sel) != 0 {
                    return;
                }
                std::str::from_utf8(cn).unwrap_or("")
            }
            _ => return,
        };
        let Some(recv) = tree.first_child(inner) else { return };
        let Some(recv_ty) = ask::type_of(cx, recv) else { return };
        // Ordinary `.` call requires a strictly non-null receiver (`StringBuilder`, NOT `StringBuilder?`):
        // `b.toString().length` on `b: StringBuilder?` returns 4 ("null") and `b.length` won't compile!
        match (&recv_ty, safe) {
            (Ty::Class { null: ty::Null::NotNull, .. }, false) => {}
            (Ty::Class { null: ty::Null::Nullable | ty::Null::NotNull, .. }, true) => {}
            _ => return,
        }
        let Some(fq) = ty::fq_of(&recv_ty) else { return };
        if !BUILDERS.contains(&fq) {
            return;
        }
        // Verify `toString()` resolves to a standard `toString` (not a user override or nullable-only call).
        if ask::callees(cx, n, |_, c| {
            Some(c.sig.kind == SigKind::Fun && &*c.sig.name == "toString" && (c.sig.member || &*c.sig.owner == "kotlin"))
        }) != Some(true)
        {
            return;
        }
        // Verify terminal on String/CharSequence.
        if terminal == "length" {
            let Ok(props) = cx.sem.selector_props(inner, sel) else { return };
            if props.is_empty()
                || !props.iter().all(|s| {
                    s.kind == SigKind::Prop
                        && s.member
                        && matches!(&*s.owner, "kotlin.String" | "kotlin.CharSequence" | "java.lang.String" | "java.lang.CharSequence")
                })
            {
                return;
            }
        } else if ask::calls_fun_in(cx, sel, terminal, &["kotlin.text"]) != Some(true) {
            // Note: `java.lang.String.isEmpty()` / `isBlank()` can also resolve as member on JDK 11+.
            let member_ok = ask::callees(cx, sel, |_, c| {
                Some(c.sig.kind == SigKind::Fun && c.sig.member && &*c.sig.name == terminal && matches!(&*c.sig.owner, "kotlin.String" | "kotlin.CharSequence" | "java.lang.String"))
            });
            if member_ok != Some(true) {
                return;
            }
        }
        let at = tree.first_child(n).unwrap_or(n);
        out.report(
            &META,
            n,
            f.span(at).0,
            format!("`toString().{terminal}` allocates a throwaway `String`; call `.{terminal}` directly on the builder"),
        );
        // Verify that removing `.toString()` still resolves `terminal` cleanly on the builder.
        let can_drop = if terminal == "length" {
            true
        } else {
            let non_null = ty::with_null(recv_ty.clone(), ty::Null::NotNull);
            let (mems, complete) = cx.sem.members(&non_null, terminal);
            let member_charseq = complete && !mems.is_empty() && mems.iter().all(|m| matches!(&*m.sig.owner, "java.lang.CharSequence" | "kotlin.CharSequence" | "java.lang.StringBuilder" | "java.lang.StringBuffer" | "java.lang.AbstractStringBuilder"));
            member_charseq
                || ask::call_on_means(cx, sel, &recv_ty, terminal, |s| s.kind == SigKind::Fun && !s.member && &*s.owner == "kotlin.text") == Some(true)
        };
        if !can_drop {
            return;
        }
        if let Some(del) = edit::delete_chained_call(f, n) {
            out.fix(del);
        }
    }
}
