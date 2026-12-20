//! `items(list, key = { UUID.randomUUID() })` (or `Random.nextInt()`, `System.nanoTime()`,
//! `System.currentTimeMillis()`, `Clock.System.now()`): generates a brand-new key on every
//! recomposition, destroying item identity, `remember` state, scroll anchor and `animateItem()`.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "RandomLazyItemKey",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Generating a random or clock-based value in a lazy layout's `key` destroys item identity on every recomposition.",
    rationale: "Lazy layouts invoke the `key` lambda on every recomposition to match items across passes. Returning a fresh `UUID.randomUUID()`, `Random`, or current timestamp makes every item appear brand new, discarding `remember` state, breaking `animateItem()`, and forcing full recomposition of every visible row.",
    how_to_fix: "Return a stable, unique identifier stored on the item itself (such as `key = { it.id }`). If items have no natural id, assign a stable id once when creating the model object rather than inside the `key` lambda.",
    before: "import androidx.compose.foundation.lazy.LazyColumn\nimport androidx.compose.foundation.lazy.items\nimport androidx.compose.runtime.Composable\nimport java.util.UUID\n\n@Composable\nfun Feed(names: List<String>) {\n    LazyColumn {\n        items(names, key = { UUID.randomUUID() }) {}\n    }\n}\n",
    after: "import androidx.compose.foundation.lazy.LazyColumn\nimport androidx.compose.foundation.lazy.items\nimport androidx.compose.runtime.Composable\n\ndata class RowItem(val id: String, val name: String)\n\n@Composable\nfun Feed(rows: List<RowItem>) {\n    LazyColumn {\n        items(rows, key = { it.id }) {}\n    }\n}\n",
    autofix: Autofix::None,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const LAZY_ITEM_CALLS: &[&[u8]] = &[b"items", b"itemsIndexed", b"item", b"stickyHeader"];
const LAZY_SCOPES: &[&str] = &[
    "androidx.compose.foundation.lazy.LazyListScope",
    "androidx.compose.foundation.lazy.grid.LazyGridScope",
    "androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridScope",
];
const LAZY_PKGS: &[&str] = &[
    "androidx.compose.foundation.lazy",
    "androidx.compose.foundation.lazy.grid",
    "androidx.compose.foundation.lazy.staggeredgrid",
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
        let Some(cn) = callee_name(f, n) else { return };
        if !LAZY_ITEM_CALLS.contains(&cn) {
            return;
        }
        // Quick syntax gate: must have a `key` argument or multiple value arguments.
        let Some(val_args) = tree.child(n, K::ValueArgumentList) else { return };
        if !tree.children(val_args).any(|a| tree.k(a) == K::ValueArgument) {
            return;
        }
        // Check if this call is a LazyListScope/LazyGridScope/LazyStaggeredGridScope item/items call.
        let is_lazy = ask::callees_where(
            cx,
            n,
            |cx, c| ask::argument_types_fit(cx, n, c),
            |_, c| {
                let member = c.sig.member && LAZY_SCOPES.contains(&&*c.sig.owner);
                let ext = !c.sig.member && LAZY_PKGS.contains(&&*c.sig.owner);
                Some(member || ext)
            },
        );
        if is_lazy != Some(true) {
            return;
        }
        let Some(Some(key_expr)) = ask::callees_where(
            cx,
            n,
            |cx, c| ask::argument_types_fit(cx, n, c),
            |cx, c| ask::argument(cx, n, c, "key"),
        ) else {
            return;
        };
        // Find any non-deterministic call inside `key_expr` (either directly for `item(key = UUID.randomUUID())`
        // or inside the `key = { ... }` lambda for `items`).
        if let Some((bad_call, desc)) = find_nondeterministic_call(cx, key_expr) {
            let at = tree.first_child(bad_call).unwrap_or(bad_call);
            out.report(
                &META,
                bad_call,
                f.span(at).0,
                format!("`{desc}` produces a new lazy item key on every recomposition, breaking item state and reuse"),
            );
        }
    }
}

/// Follow only expressions that flow into the returned key value (not discarded side effects
/// inside `.also { println(UUID.randomUUID()) }`) and exclude deterministic seeded `Random(42)`.
fn find_nondeterministic_call(cx: &mut Typed, root: u32) -> Option<(u32, &'static str)> {
    let f = cx.f;
    let tree = f.tree;
    let e = pure::unparen(f, root);
    match tree.k(e) {
        K::Lambda => {
            let fl = tree.child(e, K::FunctionLiteral)?;
            let block = tree.child(fl, K::Block)?;
            let last = tree.last_child(block)?;
            find_nondeterministic_call(cx, last)
        }
        K::StringTemplate => {
            for c in tree.children(e) {
                if matches!(tree.k(c), K::ShortTemplateEntry | K::LongTemplateEntry) {
                    for sub in tree.children(c) {
                        if let Some(hit) = find_nondeterministic_call(cx, sub) {
                            return Some(hit);
                        }
                    }
                }
            }
            None
        }
        K::DotQualified | K::SafeQualified => {
            let recv = tree.first_child(e)?;
            let sel = tree.last_child(e)?;
            if tree.k(sel) == K::Call {
                if let Some(hit) = check_nondet_call(cx, sel, Some(recv)) {
                    return Some(hit);
                }
                // `UUID.randomUUID().toString()` / `Random.nextInt().toString()`
                if callee_name(f, sel) == Some(b"toString") && pure::arg_count(f, sel) == 0 {
                    return find_nondeterministic_call(cx, recv);
                }
            }
            None
        }
        K::Call => check_nondet_call(cx, e, None),
        K::Binary => {
            for c in tree.children(e) {
                if tree.k(c) != K::OperationRef {
                    if let Some(hit) = find_nondeterministic_call(cx, c) {
                        return Some(hit);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn check_nondet_call(cx: &mut Typed, x: u32, dot_recv: Option<u32>) -> Option<(u32, &'static str)> {
    let f = cx.f;
    let cn = callee_name(f, x)?;
    match cn {
        b"randomUUID" => {
            if ask::callees(cx, x, |_, c| Some(&*c.sig.owner == "java.util.UUID" && &*c.sig.name == "randomUUID")) == Some(true) {
                return Some((x, "UUID.randomUUID()"));
            }
        }
        b"nanoTime" => {
            if ask::callees(cx, x, |_, c| Some(&*c.sig.owner == "java.lang.System" && &*c.sig.name == "nanoTime")) == Some(true) {
                return Some((x, "System.nanoTime()"));
            }
        }
        b"currentTimeMillis" => {
            if ask::callees(cx, x, |_, c| Some(&*c.sig.owner == "java.lang.System" && &*c.sig.name == "currentTimeMillis")) == Some(true) {
                return Some((x, "System.currentTimeMillis()"));
            }
        }
        b"nextInt" | b"nextLong" | b"nextDouble" | b"nextFloat" | b"nextBits" => {
            // Exclude deterministic seeded generators like `java.util.Random(42).nextInt()` or `Random(42).nextInt()`!
            if let Some(r) = dot_recv {
                let r = pure::unparen(f, r);
                if f.tree.k(r) == K::Call && pure::arg_count(f, r) > 0 {
                    return None;
                }
                // Check receiver of qualified `Random(42).nextInt()` when imported as `java.util.Random(42)`
                if f.tree.k(r) == K::DotQualified {
                    if let Some(sel) = f.tree.last_child(r) {
                        if f.tree.k(sel) == K::Call && pure::arg_count(f, sel) > 0 {
                            return None;
                        }
                    }
                }
            }
            let is_rand = ask::callees(cx, x, |_, c| {
                Some(matches!(
                    &*c.sig.owner,
                    "kotlin.random.Random" | "kotlin.random.Random.Default" | "java.util.Random" | "java.security.SecureRandom"
                ))
            });
            if is_rand == Some(true) {
                return Some((x, "Random.next*()"));
            }
        }
        b"random" => {
            if ask::callees(cx, x, |_, c| Some(&*c.sig.owner == "java.lang.Math" && &*c.sig.name == "random")) == Some(true) {
                return Some((x, "Math.random()"));
            }
        }
        _ => {}
    }
    None
}
