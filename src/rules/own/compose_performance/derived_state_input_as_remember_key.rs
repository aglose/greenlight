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
        if !lambda_returns_derived_state(cx, lam) {
            return;
        }
        // Check if any key reads a Compose `State` (`state.value`, `state.intValue`, or a delegated state local).
        for key in keys {
            if key_reads_compose_state(cx, key) {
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

fn lambda_returns_derived_state(cx: &mut Typed, lam: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let lam = pure::unparen(f, lam);
    if tree.k(lam) != K::Lambda {
        return false;
    }
    let Some(fl) = tree.child(lam, K::FunctionLiteral) else { return false };
    let Some(block) = tree.child(fl, K::Block) else { return false };
    let Some(last) = tree.last_child(block) else { return false };
    let last = pure::unparen(f, last);
    if tree.k(last) != K::Call || callee_name(f, last) != Some(b"derivedStateOf") {
        return false;
    }
    ask::calls_fun_in(cx, last, "derivedStateOf", &["androidx.compose.runtime"]) == Some(true)
}

fn key_reads_compose_state(cx: &mut Typed, expr: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = pure::unparen(f, expr);
    match tree.k(e) {
        K::DotQualified | K::SafeQualified => {
            let Some(recv) = tree.first_child(e) else { return false };
            let Some(sel) = tree.last_child(e) else { return false };
            if tree.k(sel) == K::NameRef {
                let sname = ident(f, sel);
                if matches!(sname, b"value" | b"intValue" | b"longValue" | b"floatValue" | b"doubleValue") {
                    if ask::expr_is_subtype(cx, recv, STATE) == Some(true) {
                        return true;
                    }
                }
                // `LazyListState.firstVisibleItemIndex` / `firstVisibleItemScrollOffset` / `ScrollState.value`
                if matches!(sname, b"firstVisibleItemIndex" | b"firstVisibleItemScrollOffset" | b"value") {
                    if let Some(t) = ask::type_of(cx, recv) {
                        if let Some(fq) = ty::fq_of(&t) {
                            if matches!(
                                fq,
                                "androidx.compose.foundation.lazy.LazyListState"
                                    | "androidx.compose.foundation.lazy.grid.LazyGridState"
                                    | "androidx.compose.foundation.ScrollState"
                            ) {
                                return true;
                            }
                        }
                    }
                }
            }
            false
        }
        K::NameRef => {
            let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(e, f.text(e)) else { return false };
            if tree.k(decl) != K::Property {
                return false;
            }
            let Some(del) = tree.child(decl, K::PropertyDelegate) else { return false };
            let Some(del_expr) = tree.first_child(del) else { return false };
            delegate_is_compose_state(cx, del_expr)
        }
        _ => false,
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
