//! `if (m.containsKey(k)) … m[k] …` / `k in m && m[k] …`: searches the map twice for the same
//! key when the value type is non-null. Reading `m[k]` once and testing it for `null` halves the
//! lookups.
//!
//! Heuristic (`info`, off unless named). Requires a stable map reference, a stable pure key,
//! a known non-null value type `VT` (not nullable, not platform, not a type parameter), a
//! non-concurrent map, and `pure::no_effect_before` between the probe and the read.

use crate::rules::own::prelude::*;
use crate::rules::own::pure::StableTarget;

pub static META: RuleMeta = RuleMeta {
    id: "DuplicateMapProbe",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`containsKey(k)` followed by `m[k]` searches the map twice for the same key.",
    rationale: "For a map whose values are never null, `m[k] != null` answers the same question as `m.containsKey(k)`, and the value read once can be used directly. Reading once halves the lookups and removes the `!!` that the second read usually needs.",
    how_to_fix: "Read the value once into a local (`val v = m[k]`) and branch on `v != null`, then use `v` where the code read `m[k]` or `m.getValue(k)`. For `m.containsKey(k) && cond(m[k])` use `m[k]?.let { cond(it) } == true`. Only do this when the map's value type is non-nullable.",
    before: "fun price(prices: Map<String, Int>, sku: String): Int =\n    if (prices.containsKey(sku)) prices.getValue(sku) else 0\n",
    after: "fun price(prices: Map<String, Int>, sku: String): Int = prices[sku] ?: 0\n",
    autofix: Autofix::None,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::If, K::Binary]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let (probe_expr, negated, target_branch) = match tree.k(n) {
            K::If => {
                let Some(cond) = tree.child(n, K::Condition).and_then(|c| tree.first_child(c)) else { return };
                let (inner, neg) = strip_not(f, cond);
                let branch = if neg { tree.child(n, K::Else) } else { tree.child(n, K::Then) };
                let Some(branch) = branch else { return };
                (inner, neg, branch)
            }
            K::Binary => {
                let Some(op) = f.op(n).map(|o| o.kind) else { return };
                let mut kids = tree.children(n).filter(|&c| tree.k(c) != K::OperationRef);
                let (Some(lhs), Some(rhs)) = (kids.next(), kids.next()) else { return };
                let (inner, neg) = strip_not(f, lhs);
                match (op, neg) {
                    (T::AndAnd, false) | (T::OrOr, true) => (inner, neg, rhs),
                    _ => return,
                }
            }
            _ => return,
        };
        let _ = negated;
        let Some(probe) = extract_probe(cx, probe_expr) else { return };
        // Check map type: non-platform, non-concurrent `Map<KT, VT>` with known `VT` (`Null::NotNull`).
        let Some(map_ty) = ask::type_of(cx, probe.map_expr) else { return };
        if matches!(&map_ty, Ty::Class { null: ty::Null::Platform, .. } | Ty::Class { flex_mut: true, .. }) {
            return;
        }
        if ask::is_subtype(cx, &map_ty, "java.util.concurrent.ConcurrentMap") != Some(false) {
            return;
        }
        let Ok(Some(super_map)) = cx.sem.as_super(&map_ty, "kotlin.collections.Map") else { return };
        let Ty::Class { args, .. } = super_map else { return };
        let Some(val_arg) = args.get(1) else { return };
        let val_ty = &val_arg.ty;
        // `VT` must be a known concrete class type with `Null::NotNull` (not nullable, not platform, not type param).
        if !matches!(val_ty, Ty::Class { null: ty::Null::NotNull, .. }) {
            return;
        }

        let Some(map_target) = pure::stable_target(cx, probe.map_expr, Some(target_branch)) else { return };
        let Some(key_target) = pure::stable_target(cx, probe.key_expr, Some(target_branch)) else { return };

        // Look for a matching read `R` in `target_branch` that is evaluated before any side effect.
        let Some(read_node) = find_first_read(cx, target_branch, &map_ty, &map_target, &key_target) else { return };
        if !pure::no_effect_before(cx, target_branch, read_node) {
            return;
        }
        // Overlap guard with detekt `MapGetWithNotNullAssertionOperator`: skip when `R` is the
        // operand of `!!` on the same line as the probe.
        if is_bang_bang_on_same_line(f, read_node, probe.anchor) {
            return;
        }
        let m_text = String::from_utf8_lossy(f.text(probe.map_expr));
        let k_text = String::from_utf8_lossy(f.text(probe.key_expr));
        out.report(
            &META,
            probe.anchor,
            f.span(probe.anchor).0,
            format!("`{m_text}` is searched twice for `{k_text}`: read `{m_text}[{k_text}]` once and test it for null"),
        );
    }
}

struct Probe {
    map_expr: u32,
    key_expr: u32,
    anchor: u32,
}

fn strip_not(f: &KtFile, expr: u32) -> (u32, bool) {
    let e = pure::unparen(f, expr);
    if f.tree.k(e) == K::Prefix && f.op(e).is_some_and(|o| o.kind == T::Excl) {
        if let Some(inner) = f.tree.children(e).find(|&c| f.tree.k(c) != K::OperationRef) {
            return (pure::unparen(f, inner), true);
        }
    }
    (e, false)
}

fn extract_probe(cx: &mut Typed, expr: u32) -> Option<Probe> {
    let f = cx.f;
    let tree = f.tree;
    let e = pure::unparen(f, expr);
    match tree.k(e) {
        K::DotQualified => {
            let map_expr = tree.first_child(e)?;
            let call = tree.last_child(e).filter(|&c| tree.k(c) == K::Call)?;
            let cn = callee_name(f, call)?;
            if !matches!(cn, b"containsKey" | b"contains") || pure::arg_count(f, call) != 1 {
                return None;
            }
            let key_expr = pure::single_arg(f, call)?;
            let ok = if cn == b"containsKey" {
                ask::callees(cx, call, |cx, c| {
                    let mem = c.sig.kind == SigKind::Fun
                        && c.sig.member
                        && &*c.sig.name == "containsKey"
                        && (matches!(&*c.sig.owner, "kotlin.collections.Map" | "java.util.Map")
                            || ask::supertypes(cx, &c.sig.owner).is_some_and(|st| st.iter().any(|x| x == "kotlin.collections.Map")));
                    let ext = ask::is_fun_in(c, "containsKey", &["kotlin.collections"]) && ask::receiver_class(c) == Some("kotlin.collections.Map");
                    Some(mem || ext)
                })
            } else {
                ask::callees(cx, call, |_, c| {
                    Some(ask::is_fun_in(c, "contains", &["kotlin.collections"]) && ask::receiver_class(c) == Some("kotlin.collections.Map"))
                })
            };
            if ok != Some(true) {
                return None;
            }
            let anchor = tree.first_child(call).unwrap_or(call);
            Some(Probe { map_expr, key_expr, anchor })
        }
        K::Binary => {
            let op_tok = f.op(e)?;
            if op_tok.kind != T::In {
                return None;
            }
            let mut kids = tree.children(e).filter(|&c| tree.k(c) != K::OperationRef);
            let key_expr = kids.next()?;
            let map_expr = kids.next()?;
            let map_ty = ask::type_of(cx, map_expr)?;
            if ask::is_subtype(cx, &map_ty, "kotlin.collections.Map") != Some(true) {
                return None;
            }
            // Reject subclasses with a custom member `operator fun contains(...)` that shadows stdlib `Map.contains`.
            let non_null = ty::with_null(map_ty.clone(), ty::Null::NotNull);
            let (mems, complete) = cx.sem.members(&non_null, "contains");
            if !complete || !mems.is_empty() {
                return None;
            }
            let exts = cx.sem.receiver_exts(e, b"contains", &non_null).ok()?;
            if exts.is_empty() || !exts.iter().all(|c| c.sig.kind == SigKind::Fun && !c.sig.member && &*c.sig.owner == "kotlin.collections") {
                return None;
            }
            let anchor = tree.child(e, K::OperationRef).unwrap_or(e);
            Some(Probe { map_expr, key_expr, anchor })
        }
        _ => None,
    }
}

fn find_first_read(cx: &mut Typed, branch: u32, map_ty: &Ty, map_target: &StableTarget, key_target: &StableTarget) -> Option<u32> {
    let f = cx.f;
    let tree = f.tree;
    for x in branch..tree.end[branch as usize] {
        match tree.k(x) {
            K::ArrayAccess if !pure::is_assignment_target(f, x) => {
                let Some(recv) = tree.first_child(x) else { continue };
                if pure::stable_target(cx, recv, Some(branch)).as_ref() != Some(map_target) {
                    continue;
                }
                let Some(indices) = tree.child(x, K::Indices) else { continue };
                let mut kids = tree.children(indices);
                let Some(idx) = kids.next() else { continue };
                if kids.next().is_some() {
                    continue;
                }
                if pure::stable_target(cx, idx, Some(branch)).as_ref() != Some(key_target) {
                    continue;
                }
                let non_null = ty::with_null(map_ty.clone(), ty::Null::NotNull);
                let (mems, complete) = cx.sem.members(&non_null, "get");
                let single_arg_gets: Vec<_> = mems
                    .iter()
                    .filter(|m| m.sig.kind == SigKind::Fun && m.sig.member && m.sig.params.len() == 1)
                    .collect();
                // Every 1-arg `get` member must belong to a standard Map class/interface (no custom
                // user subclass `operator fun get(...)` overload).
                let is_get = complete
                    && !single_arg_gets.is_empty()
                    && single_arg_gets.iter().all(|m| {
                        matches!(
                            &*m.sig.owner,
                            "kotlin.collections.Map"
                                | "kotlin.collections.MutableMap"
                                | "java.util.Map"
                                | "java.util.AbstractMap"
                                | "java.util.HashMap"
                                | "java.util.LinkedHashMap"
                                | "java.util.TreeMap"
                        )
                    });
                if is_get {
                    return Some(x);
                }
            }
            K::DotQualified => {
                let Some(recv) = tree.first_child(x) else { continue };
                let Some(call) = tree.last_child(x).filter(|&c| tree.k(c) == K::Call) else { continue };
                let Some(cn) = callee_name(f, call) else { continue };
                if !matches!(cn, b"get" | b"getValue") || pure::arg_count(f, call) != 1 {
                    continue;
                }
                if pure::stable_target(cx, recv, Some(branch)).as_ref() != Some(map_target) {
                    continue;
                }
                let Some(arg) = pure::single_arg(f, call) else { continue };
                if pure::stable_target(cx, arg, Some(branch)).as_ref() != Some(key_target) {
                    continue;
                }
                let is_get = if cn == b"get" {
                    ask::callees(cx, call, |cx, c| {
                        let mem = c.sig.kind == SigKind::Fun
                            && c.sig.member
                            && &*c.sig.name == "get"
                            && (matches!(&*c.sig.owner, "kotlin.collections.Map" | "java.util.Map")
                                || ask::supertypes(cx, &c.sig.owner).is_some_and(|st| st.iter().any(|y| y == "kotlin.collections.Map")));
                        let ext = ask::is_fun_in(c, "get", &["kotlin.collections"]) && ask::receiver_class(c) == Some("kotlin.collections.Map");
                        Some(mem || ext)
                    })
                } else {
                    ask::calls_fun_in(cx, call, "getValue", &["kotlin.collections"])
                };
                if is_get == Some(true) {
                    return Some(x);
                }
            }
            _ => {}
        }
    }
    None
}

fn is_bang_bang_on_same_line(f: &KtFile, read: u32, probe_anchor: u32) -> bool {
    let Some(p) = f.tree.parent_of(read) else { return false };
    if f.tree.k(p) != K::Postfix || !f.op(p).is_some_and(|o| o.kind == T::ExclExcl) {
        return false;
    }
    f.lexed.line_col(f.src, f.span(read).0).0 == f.lexed.line_col(f.src, f.span(probe_anchor).0).0
}
