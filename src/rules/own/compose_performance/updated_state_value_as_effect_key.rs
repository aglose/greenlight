//! `val current by rememberUpdatedState(x); LaunchedEffect(current) { … }` (or `DisposableEffect`
//! / `produceState` with `current` or `currentState.value` as a key): defeats `rememberUpdatedState`
//! by restarting the effect whenever the value changes.

use crate::rules::lint::composable;
use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::Local;

pub static META: RuleMeta = RuleMeta {
    id: "UpdatedStateValueAsEffectKey",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Passing a `rememberUpdatedState` value as an effect key restarts the effect on every update.",
    rationale: "`rememberUpdatedState` exists specifically so a long-lived effect (`LaunchedEffect`, `DisposableEffect`, `produceState`) can read the latest value without restarting. Passing that value (or `.value`) as an effect key cancels and restarts the effect on every change, defeating `rememberUpdatedState`.",
    how_to_fix: "If the effect should not restart when the value changes (e.g. a callback), remove the `rememberUpdatedState` variable from the effect's key arguments (use `Unit` or the real lifecycle key) and read it inside the effect body. If the effect genuinely needs to restart on changes (e.g. re-registering on a new `LifecycleOwner`), remove the redundant `rememberUpdatedState` wrapper and pass the value directly as the effect key.",
    before: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.LaunchedEffect\nimport androidx.compose.runtime.getValue\nimport androidx.compose.runtime.rememberUpdatedState\n\n@Composable\nfun Timer(onTimeout: () -> Unit) {\n    val latestOnTimeout by rememberUpdatedState(onTimeout)\n    LaunchedEffect(latestOnTimeout) {\n        latestOnTimeout()\n    }\n}\n",
    after: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.LaunchedEffect\nimport androidx.compose.runtime.getValue\nimport androidx.compose.runtime.rememberUpdatedState\n\n@Composable\nfun Timer(onTimeout: () -> Unit) {\n    val latestOnTimeout by rememberUpdatedState(onTimeout)\n    LaunchedEffect(Unit) {\n        latestOnTimeout()\n    }\n}\n",
    autofix: Autofix::None,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const EFFECT_NAMES: &[&[u8]] = &[b"LaunchedEffect", b"DisposableEffect", b"produceState"];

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
        if !EFFECT_NAMES.contains(&cn) {
            return;
        }
        if tree.child(n, K::ValueArgumentList).is_none() {
            return;
        }
        if !composable::may_be_in_composition(f, n) {
            return;
        }
        let cn_str = std::str::from_utf8(cn).unwrap_or("");
        if ask::calls_fun_in(cx, n, cn_str, &["androidx.compose.runtime"]) != Some(true) {
            return;
        }
        // Map arguments to their resolved formal parameter names and inspect ONLY key parameters
        // (`key1`, `key2`, `key3`, `keys`), never the effect body (`block`, `effect`, `producer`)
        // or `initialValue`!
        let Some(key_exprs) = ask::callees_where(
            cx,
            n,
            |cx, c| ask::argument_types_fit(cx, n, c),
            |cx, c| {
                let args = cx.arguments(n, c)?;
                let mut keys = Vec::new();
                for (expr, pi) in args {
                    let pname = c.sig.params.get(pi).map(|p| &*p.name).unwrap_or("");
                    if matches!(pname, "key1" | "key2" | "key3" | "keys") {
                        keys.push(expr);
                    }
                }
                Some(keys)
            },
        ) else {
            return;
        };
        for expr in key_exprs {
            if let Some(decl) = reads_remember_updated_state(cx, expr) {
                // If the `rememberUpdatedState` local is ALSO read outside this effect (for
                // example in a remembered callback/confirmValueChange), wrapping it in
                // `rememberUpdatedState` was needed for that other reader while this effect may
                // legitimately want to restart on changes. Stay silent then.
                if is_read_outside_node(cx, decl, n) {
                    continue;
                }
                let text = String::from_utf8_lossy(f.text(expr));
                out.report(
                    &META,
                    expr,
                    f.span(expr).0,
                    format!("`{text}` comes from `rememberUpdatedState`; passing it as a `{cn_str}` key restarts the effect on every change"),
                );
                return;
            }
        }
    }
}

fn reads_remember_updated_state(cx: &mut Typed, expr: u32) -> Option<u32> {
    let f = cx.f;
    let tree = f.tree;
    let e = pure::unparen(f, expr);
    match tree.k(e) {
        // `val current by rememberUpdatedState(x)` -> `current`
        K::NameRef => {
            let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(e, f.text(e)) else { return None };
            if tree.k(decl) != K::Property {
                return None;
            }
            let del = tree.child(decl, K::PropertyDelegate).and_then(|d| tree.first_child(d))?;
            is_remember_updated_state_call(cx, del).then_some(decl)
        }
        // `val current = rememberUpdatedState(x)` -> `current.value`
        K::DotQualified => {
            let recv = tree.first_child(e)?;
            let sel = tree.last_child(e)?;
            if tree.k(sel) != K::NameRef || ident(f, sel) != b"value" {
                return None;
            }
            let recv = pure::unparen(f, recv);
            if tree.k(recv) != K::NameRef {
                return None;
            }
            let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(recv, f.text(recv)) else { return None };
            if tree.k(decl) != K::Property {
                return None;
            }
            let init = crate::rules::psi::initializer(f, decl)?;
            is_remember_updated_state_call(cx, init).then_some(decl)
        }
        _ => None,
    }
}

/// Whether `decl` (a local `val` in the enclosing function) is referenced anywhere in its
/// enclosing block outside `effect_call` (excluding `decl` itself).
fn is_read_outside_node(cx: &mut Typed, decl: u32, effect_call: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(name) = f.name(decl).map(crate::sem::name_b) else { return true };
    let Some(scope) = tree.parent_of(decl) else { return true };
    let (ds, de) = (decl, tree.end[decl as usize]);
    let (es, ee) = (effect_call, tree.end[effect_call as usize]);
    for x in scope..tree.end[scope as usize] {
        if (ds..de).contains(&x) || (es..ee).contains(&x) {
            continue;
        }
        if tree.k(x) != K::NameRef || ident(f, x) != name {
            continue;
        }
        if matches!(cx.sem.resolve_value(x, f.text(x)), Val::Local(Local::Var(d)) if d == decl) {
            return true;
        }
    }
    false
}

fn is_remember_updated_state_call(cx: &mut Typed, expr: u32) -> bool {
    let f = cx.f;
    let e = pure::unparen(f, expr);
    if f.tree.k(e) != K::Call || callee_name(f, e) != Some(b"rememberUpdatedState") {
        return false;
    }
    ask::calls_fun_in(cx, e, "rememberUpdatedState", &["androidx.compose.runtime"]) == Some(true)
}
