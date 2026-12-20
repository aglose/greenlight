//! `remember(state.value) { derivedStateOf { … } }` (or `remember(delegatedState) { derivedStateOf { … } }`):
//! keying `remember` on a Compose snapshot `State` read forces the enclosing composable to
//! subscribe to every tick of that state AND recreates the `derivedStateOf` object on every
//! change, defeating `derivedStateOf` completely.

use crate::rules::lint::composable;
use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::Local;

pub static META: RuleMeta = RuleMeta {
    id: "DerivedStateInputAsRememberKey",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Keying `remember` around `derivedStateOf` on a Compose `State` read defeats `derivedStateOf`.",
    rationale: "`derivedStateOf` already observes snapshot `State` reads inside its calculation block and only invalidates readers when the derived result changes. Passing `state.value` (or a delegated state variable) as a `remember` key reads the state in composition on every tick and allocates a new `derivedStateOf` each time.",
    how_to_fix: "Remove the snapshot `State` key from `remember(...)` (use `remember { derivedStateOf { … } }`, keeping only non-State parameters as keys if the calculation reads plain parameters).",
    before: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.State\nimport androidx.compose.runtime.derivedStateOf\nimport androidx.compose.runtime.remember\n\n@Composable\nfun Badge(count: State<Int>) {\n    val show = remember(count.value) { derivedStateOf { count.value > 0 } }\n    println(show.value)\n}\n",
    after: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.State\nimport androidx.compose.runtime.derivedStateOf\nimport androidx.compose.runtime.remember\n\n@Composable\nfun Badge(count: State<Int>) {\n    val show = remember { derivedStateOf { count.value > 0 } }\n    println(show.value)\n}\n",
    autofix: Autofix::None,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const STATE: &str = "androidx.compose.runtime.State";
const STATE_FACTORIES: &[&str] = &[
    "mutableStateOf",
    "mutableIntStateOf",
    "mutableLongStateOf",
    "mutableFloatStateOf",
    "mutableDoubleStateOf",
    "derivedStateOf",
    "collectAsState",
    "collectAsStateWithLifecycle",
    "rememberUpdatedState",
    "produceState",
    "animateDpAsState",
    "animateFloatAsState",
    "animateIntAsState",
    "animateColorAsState",
    "animateValueAsState",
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
        if callee_name(f, n) != Some(b"remember") {
            return;
        }
        // Must have at least one value argument (a key) AND a trailing lambda.
        let Some(val_args) = tree.child(n, K::ValueArgumentList) else { return };
        let keys: Vec<u32> = tree.children(val_args).filter(|&a| tree.k(a) == K::ValueArgument).filter_map(|a| arg_expression(f, a)).collect();
        if keys.is_empty() {
            return;
        }
        let Some(lam) = tree.child(n, K::LambdaArgument).and_then(|la| tree.first_child(la)) else { return };
        if !composable::may_be_in_composition(f, n) {
            return;
        }
        if ask::calls_fun_in(cx, n, "remember", &["androidx.compose.runtime"]) != Some(true) {
            return;
        }
        // The remembered calculation must return `derivedStateOf { … }`.
        let Some(derived_block) = lambda_derived_state_block(cx, lam) else {
            return;
        };
        // Check if any key reads a Compose `State` (`state.value`, `state.intValue`, or a
        // delegated state local) AND that exact state is read directly inside `derivedStateOf { … }`.
        // If `derivedStateOf` instead captures a plain intermediate object built from the key
        // (e.g. `val filter = Filter(query); remember(query) { derivedStateOf { items.filter(filter::matches) } }`),
        // removing `query` from `remember` would produce stale results!
        for key in keys {
            if let Some(state_key) = key_compose_state(cx, key) {
                if block_reads_state(cx, derived_block, &state_key) {
                    let key_text = String::from_utf8_lossy(f.text(key));
                    out.report(
                        &META,
                        key,
                        f.span(key).0,
                        format!("Keying `remember` around `derivedStateOf` on snapshot state `{key_text}` forces recomposition on every state tick; omit it from `remember` keys"),
                    );
                    return;
                }
            }
        }
    }
}

fn lambda_derived_state_block(cx: &mut Typed, lam: u32) -> Option<u32> {
    let f = cx.f;
    let tree = f.tree;
    let lam = pure::unparen(f, lam);
    if tree.k(lam) != K::Lambda {
        return None;
    }
    let fl = tree.child(lam, K::FunctionLiteral)?;
    let block = tree.child(fl, K::Block)?;
    let last = pure::unparen(f, tree.last_child(block)?);
    if tree.k(last) != K::Call || callee_name(f, last) != Some(b"derivedStateOf") {
        return None;
    }
    if ask::calls_fun_in(cx, last, "derivedStateOf", &["androidx.compose.runtime"]) != Some(true) {
        return None;
    }
    let inner_lam = pure::single_arg(f, last).map(|e| pure::unparen(f, e))?;
    if tree.k(inner_lam) != K::Lambda {
        return None;
    }
    let inner_fl = tree.child(inner_lam, K::FunctionLiteral)?;
    tree.child(inner_fl, K::Block)
}

enum StateKey {
    /// A delegated local `val x by mutableStateOf(...)`: read directly as `x`.
    DelegatedLocal(u32),
    /// A property read on a receiver `recv.prop` (`count.value`, `listState.firstVisibleItemIndex`).
    ReceiverProp { recv: pure::StableTarget, prop: Vec<u8> },
}

fn key_compose_state(cx: &mut Typed, expr: u32) -> Option<StateKey> {
    let f = cx.f;
    let tree = f.tree;
    let e = pure::unparen(f, expr);
    match tree.k(e) {
        K::DotQualified | K::SafeQualified => {
            let recv = tree.first_child(e)?;
            let sel = tree.last_child(e)?;
            if tree.k(sel) == K::NameRef {
                let sname = ident(f, sel);
                let is_state_prop = (matches!(sname, b"value" | b"intValue" | b"longValue" | b"floatValue" | b"doubleValue")
                    && ask::expr_is_subtype(cx, recv, STATE) == Some(true))
                    || (matches!(sname, b"firstVisibleItemIndex" | b"firstVisibleItemScrollOffset" | b"value")
                        && ask::type_of(cx, recv).and_then(|t| ty::fq_of(&t).map(str::to_string)).is_some_and(|fq| {
                            matches!(
                                fq.as_str(),
                                "androidx.compose.foundation.lazy.LazyListState"
                                    | "androidx.compose.foundation.lazy.grid.LazyGridState"
                                    | "androidx.compose.foundation.ScrollState"
                            )
                        }));
                if is_state_prop {
                    let target = pure::stable_target(cx, recv, None)?;
                    return Some(StateKey::ReceiverProp { recv: target, prop: sname.to_vec() });
                }
            }
            None
        }
        K::NameRef => {
            let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(e, f.text(e)) else { return None };
            if tree.k(decl) != K::Property {
                return None;
            }
            let del = tree.child(decl, K::PropertyDelegate)?;
            let del_expr = tree.first_child(del)?;
            delegate_is_compose_state(cx, del_expr).then_some(StateKey::DelegatedLocal(decl))
        }
        _ => None,
    }
}

fn block_reads_state(cx: &mut Typed, block: u32, key: &StateKey) -> bool {
    let f = cx.f;
    let tree = f.tree;
    match key {
        StateKey::DelegatedLocal(decl) => {
            let Some(name) = f.name(*decl).map(crate::sem::name_b) else { return false };
            for x in block..tree.end[block as usize] {
                if tree.k(x) == K::NameRef && ident(f, x) == name {
                    if matches!(cx.sem.resolve_value(x, f.text(x)), Val::Local(Local::Var(d)) if d == *decl) {
                        return true;
                    }
                }
            }
            false
        }
        StateKey::ReceiverProp { recv, prop } => {
            for x in block..tree.end[block as usize] {
                if matches!(tree.k(x), K::DotQualified | K::SafeQualified) {
                    let Some(r) = tree.first_child(x) else { continue };
                    let Some(s) = tree.last_child(x) else { continue };
                    if tree.k(s) == K::NameRef
                        && ident(f, s) == prop.as_slice()
                        && pure::stable_target(cx, r, None).as_ref() == Some(recv)
                    {
                        return true;
                    }
                }
            }
            false
        }
    }
}

fn delegate_is_compose_state(cx: &mut Typed, expr: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = pure::unparen(f, expr);
    if ask::expr_is_subtype(cx, e, STATE) == Some(true) {
        return true;
    }
    // Check `remember { mutableStateOf(...) }` or direct state factory calls.
    let call = match tree.k(e) {
        K::Call => e,
        K::DotQualified => match tree.last_child(e) {
            Some(c) if tree.k(c) == K::Call => c,
            _ => return false,
        },
        _ => return false,
    };
    let Some(cn) = callee_name(f, call) else { return false };
    let cn_str = std::str::from_utf8(cn).unwrap_or("");
    if cn == b"remember" {
        if let Some(lam) = tree.child(call, K::LambdaArgument).and_then(|la| tree.first_child(la)) {
            if let Some(fl) = tree.child(lam, K::FunctionLiteral) {
                if let Some(block) = tree.child(fl, K::Block) {
                    if let Some(last) = tree.last_child(block) {
                        return delegate_is_compose_state(cx, last);
                    }
                }
            }
        }
        return false;
    }
    STATE_FACTORIES.contains(&cn_str)
        && ask::callees(cx, call, |_, c| {
            Some(
                c.sig.owner.starts_with("androidx.compose.")
                    || c.sig.owner.starts_with("androidx.lifecycle.compose"),
            )
        }) == Some(true)
}
