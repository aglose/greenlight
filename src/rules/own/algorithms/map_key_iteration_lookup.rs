//! `for (k in m.keys) { … m[k] … }` / `m.keys.forEach { k -> … m[k] … }`: hashes every key a
//! second time where iterating the map's entries directly (`for ((k, v) in m)`) already holds
//! each entry's value.
//!
//! Heuristic (`info`, off unless named). Excludes maps whose entry iterators allocate or are
//! concurrent (`EnumMap`, `IdentityHashMap`, `WeakHashMap`, `ConcurrentMap`, Android `ArrayMap`),
//! maps written or escaped inside the body, and bodies where an unknown call executes before the
//! lookup.

use crate::rules::own::prelude::*;
use crate::rules::own::pure::StableTarget;
use crate::sem::infer::Val;
use crate::sem::Local;

pub static META: RuleMeta = RuleMeta {
    id: "MapKeyIterationLookup",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Looking up each key of `map.keys` in the same map repeats a hash lookup the entry iteration already did.",
    rationale: "Iterating `m.keys` and calling `m[k]` searches the map once per key on top of the iteration itself; iterating `m` (its entries) gives the value directly. The saving matters only in hot code, and maps whose entry iterators allocate (`EnumMap`, `IdentityHashMap`, Android `ArrayMap`) are excluded.",
    how_to_fix: "Change `for (k in m.keys)` to `for ((k, v) in m)` (or `m.keys.forEach { k -> … }` to `m.forEach { (k, v) -> … }`), replace each `m[k]`, `m.get(k)` or `m.getValue(k)` in the body with `v`, and drop any `!!` or `?: default` left redundant by the non-null entry value. Use `_` for the key if unused.",
    before: "fun total(stock: Map<String, Int>): Int {\n    var n = 0\n    for (k in stock.keys) n += stock[k] ?: 0\n    return n\n}\n",
    after: "fun total(stock: Map<String, Int>): Int {\n    var n = 0\n    for ((_, v) in stock) n += v\n    return n\n}\n",
    autofix: Autofix::None,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const EXCLUDED_MAPS: &[&str] = &[
    "java.util.concurrent.ConcurrentMap",
    "java.util.EnumMap",
    "java.util.IdentityHashMap",
    "java.util.WeakHashMap",
    "android.util.ArrayMap",
    "androidx.collection.ArrayMap",
];

const READ_ONLY_MAP_MEMBERS: &[&[u8]] = &[b"get", b"getValue", b"containsKey", b"contains", b"size", b"isEmpty", b"keys", b"values", b"entries"];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::For, K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        match f.tree.k(n) {
            K::For => check_for(cx, n, out),
            K::Call => check_foreach(cx, n, out),
            _ => {}
        }
    }
}

fn check_for(cx: &mut Typed, n: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    // Simple loop variable (not destructuring).
    if tree.child(n, K::DestructuringDeclaration).is_some() {
        return;
    }
    let Some(param) = tree.child(n, K::ValueParameter) else { return };
    let Some(range) = tree.child(n, K::LoopRange).and_then(|r| tree.first_child(r)) else { return };
    let Some(body) = tree.child(n, K::Body) else { return };
    let Some((map_expr, keys_sel)) = map_keys_dot(f, range) else { return };
    let key_target = StableTarget::Local(param);
    // Wait: in `for (k in ...)`, `resolve_value` resolves `k` to `Local::Var(param)` or `Local::Var(n)`?
    // Let's check both `param` and `n`!
    check_loop(cx, map_expr, keys_sel, range, body, Some(param), n, out);
    let _ = key_target;
}

fn check_foreach(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    if callee_name(f, call) != Some(b"forEach") || pure::arg_count(f, call) != 1 {
        return;
    }
    let Some(outer) = tree.parent_of(call).filter(|&q| tree.k(q) == K::DotQualified && tree.last_child(q) == Some(call)) else {
        return;
    };
    let Some(recv) = tree.first_child(outer) else { return };
    let Some((map_expr, keys_sel)) = map_keys_dot(f, recv) else { return };
    let Some(arg) = pure::single_arg(f, call) else { return };
    let lam = pure::unparen(f, arg);
    if tree.k(lam) != K::Lambda {
        return;
    }
    let Some(fl) = tree.child(lam, K::FunctionLiteral) else { return };
    let Some(body) = tree.child(fl, K::Block) else { return };
    // Verify `forEach` is stdlib or `java.lang.Iterable.forEach`.
    let is_foreach = ask::callees(cx, call, |_, c| {
        let std = ask::is_fun_in(c, "forEach", &["kotlin.collections"]) && ask::receiver_class(c) == Some("kotlin.collections.Iterable");
        let java = c.sig.kind == SigKind::Fun && c.sig.member && &*c.sig.name == "forEach" && &*c.sig.owner == "java.lang.Iterable";
        Some(std || java)
    });
    if is_foreach != Some(true) {
        return;
    }
    let param = tree.child(fl, K::ValueParameterList).and_then(|pl| {
        let mut ps = tree.children(pl).filter(|&c| tree.k(c) == K::ValueParameter);
        let first = ps.next()?;
        if ps.next().is_some() || tree.child(first, K::DestructuringDeclaration).is_some() {
            return None;
        }
        Some(first)
    });
    if tree.child(fl, K::ValueParameterList).is_some() && param.is_none() {
        return;
    }
    check_loop(cx, map_expr, keys_sel, recv, body, param, lam, out);
}

fn map_keys_dot(f: &KtFile, e: u32) -> Option<(u32, u32)> {
    let e = pure::unparen(f, e);
    if f.tree.k(e) != K::DotQualified {
        return None;
    }
    let map_expr = f.tree.first_child(e)?;
    let sel = f.tree.last_child(e)?;
    if f.tree.k(sel) == K::NameRef && ident(f, sel) == b"keys" {
        Some((map_expr, sel))
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn check_loop(cx: &mut Typed, map_expr: u32, keys_sel: u32, keys_dot: u32, body: u32, key_param: Option<u32>, loop_owner: u32, out: &mut Sink) {
    // `keys` must resolve to `Map.keys`.
    let Ok(props) = cx.sem.selector_props(map_expr, keys_sel) else { return };
    if props.is_empty()
        || !props.iter().all(|s| {
            s.kind == SigKind::Prop && s.member && &*s.name == "keys" && ask::supertypes(cx, &s.owner).is_some_and(|st| st.iter().any(|x| x == "kotlin.collections.Map"))
        })
    {
        return;
    }
    let _ = keys_dot;
    let Some(map_ty) = ask::type_of(cx, map_expr) else { return };
    // Reject Java platform / flexible types and excluded map implementations.
    if matches!(&map_ty, Ty::Class { null: ty::Null::Platform, .. } | Ty::Class { flex_mut: true, .. }) {
        return;
    }
    if ask::is_subtype(cx, &map_ty, "kotlin.collections.Map") != Some(true) {
        return;
    }
    for &excl in EXCLUDED_MAPS {
        if ask::is_subtype(cx, &map_ty, excl) != Some(false) {
            return;
        }
    }
    let Some(map_target) = pure::stable_target(cx, map_expr, Some(body)) else { return };

    // Scan `body`: find all lookups `M[K]` / `M.get(K)` / `M.getValue(K)`, and verify `M` is
    // never mutated or escaped anywhere in `body`.
    let f = cx.f;
    let tree = f.tree;
    let mut lookups = Vec::new();
    for x in body..tree.end[body as usize] {
        match tree.k(x) {
            K::ArrayAccess => {
                if let Some(recv) = tree.first_child(x) {
                    if pure::stable_target(cx, recv, Some(body)).as_ref() == Some(&map_target) {
                        // Assignment `M[i] = ...` is a write!
                        if pure::is_assignment_target(f, x) {
                            return;
                        }
                        if is_lookup_at_key(cx, x, &map_ty, key_param, loop_owner) {
                            lookups.push(x);
                        }
                    }
                }
            }
            K::Call => {
                if let Some(q) = tree.parent_of(x).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(x)) {
                    if let Some(recv) = tree.first_child(q) {
                        if pure::stable_target(cx, recv, Some(body)).as_ref() == Some(&map_target) {
                            let Some(cn) = callee_name(f, x) else { return };
                            if !READ_ONLY_MAP_MEMBERS.contains(&cn) {
                                return;
                            }
                            if matches!(cn, b"get" | b"getValue") && pure::arg_count(f, x) == 1 {
                                if let Some(arg) = pure::single_arg(f, x) {
                                    if matches_key(cx, arg, key_param, loop_owner) && is_map_get_call(cx, x, cn) {
                                        lookups.push(q);
                                    }
                                }
                            }
                        }
                    }
                }
                // If `M` is passed as an argument to any call, it could be mutated through that call.
                if let Some(al) = tree.child(x, K::ValueArgumentList) {
                    for a in tree.children(al).filter(|&a| tree.k(a) == K::ValueArgument) {
                        if let Some(expr) = arg_expression(f, a) {
                            if pure::stable_target(cx, expr, Some(body)).as_ref() == Some(&map_target) {
                                return;
                            }
                        }
                    }
                }
            }
            K::Lambda => {
                // If `M` is captured inside a nested lambda (whose execution order/mutation is unknown), stay silent.
                if (x..tree.end[x as usize]).any(|sub| tree.k(sub) == K::NameRef && pure::stable_target(cx, sub, Some(body)).as_ref() == Some(&map_target)) {
                    return;
                }
            }
            _ => {}
        }
    }
    if lookups.is_empty() {
        return;
    }
    // Every lookup must be reached without any prior side-effecting call in `body`.
    if !lookups.iter().all(|&r| pure::no_effect_before(cx, body, r)) {
        return;
    }
    let m_text = String::from_utf8_lossy(f.text(map_expr));
    out.report(
        &META,
        keys_sel,
        f.span(keys_sel).0,
        format!("Iterate the entries of `{m_text}` (`for ((k, v) in {m_text})`) instead of looking up every key again"),
    );
}

fn is_lookup_at_key(cx: &mut Typed, access: u32, map_ty: &Ty, key_param: Option<u32>, loop_owner: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(indices) = tree.child(access, K::Indices) else { return false };
    let mut kids = tree.children(indices);
    let Some(idx) = kids.next() else { return false };
    if kids.next().is_some() {
        return false;
    }
    if !matches_key(cx, idx, key_param, loop_owner) {
        return false;
    }
    let (mems, complete) = cx.sem.members(&ty::with_null(map_ty.clone(), ty::Null::NotNull), "get");
    let single_arg_gets: Vec<_> = mems
        .iter()
        .filter(|m| m.sig.kind == SigKind::Fun && m.sig.member && m.sig.params.len() == 1)
        .collect();
    // Every 1-arg `get` member must belong to a standard Map class/interface (no custom user
    // subclass `operator fun get(...)` overload).
    complete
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
        })
}

fn is_map_get_call(cx: &mut Typed, call: u32, name: &[u8]) -> bool {
    if name == b"get" {
        ask::callees(cx, call, |cx, c| {
            let mem = c.sig.kind == SigKind::Fun
                && c.sig.member
                && &*c.sig.name == "get"
                && (matches!(&*c.sig.owner, "kotlin.collections.Map" | "java.util.Map")
                    || ask::supertypes(cx, &c.sig.owner).is_some_and(|st| st.iter().any(|x| x == "kotlin.collections.Map")));
            let ext = ask::is_fun_in(c, "get", &["kotlin.collections"]) && ask::receiver_class(c) == Some("kotlin.collections.Map");
            Some(mem || ext)
        }) == Some(true)
    } else {
        ask::calls_fun_in(cx, call, "getValue", &["kotlin.collections"]) == Some(true)
    }
}

fn matches_key(cx: &mut Typed, expr: u32, key_param: Option<u32>, loop_owner: u32) -> bool {
    let f = cx.f;
    let e = pure::unparen(f, expr);
    if f.tree.k(e) != K::NameRef {
        return false;
    }
    match cx.sem.resolve_value(e, f.text(e)) {
        Val::Local(Local::Var(d)) => key_param.is_some_and(|p| d == p) || d == loop_owner,
        Val::Local(Local::It(lam)) => key_param.is_none() && lam == loop_owner,
        _ => false,
    }
}
