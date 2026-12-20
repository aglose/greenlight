//! A non-`@Composable` lambda passed to a restartable `@Composable` call inside composition that
//! captures a freshly allocated unstable local (such as `val items = listOf(…)` or
//! `val filtered = xs.filter { … }` not wrapped in `remember`), or captures any unstable value
//! when Strong Skipping Mode is disabled in `composeCompiler`.
//!
//! Under Strong Skipping Mode, the Compose compiler wraps capturing lambdas in
//! `remember(captures) { … }`, comparing unstable captures by reference identity (`===`).
//! Capturing a local allocated fresh on every recomposition guarantees the memoization key fails
//! every pass, reallocating the lambda and forcing the child composable to recompose.
//!
//! Heuristic (`info`, off unless named). Intentionally silent when capturing long-lived unstable
//! references like a `ViewModel` or `CoroutineScope` parameter under Strong Skipping (their
//! reference identity stays stable across recompositions).

use crate::classpath::param_flags as pf;
use crate::rules::lint::composable;
use crate::rules::own::prelude::*;
use crate::rules::own::stability::{self, Stability};
use crate::rules::psi;
use crate::sem::infer::Val;
use crate::sem::stub::flag;
use crate::sem::Local;

pub static META: RuleMeta = RuleMeta {
    id: "UnstableComposeLambdaCapture",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Lambda passed to a `@Composable` captures a freshly allocated unstable value, breaking auto-memoization on every recomposition.",
    rationale: "Compose's Strong Skipping auto-remembers capturing lambdas keyed by their captured values, using reference equality (`===`) for unstable types. If a captured local is allocated fresh on every recomposition (like `listOf(…)` or `xs.filter { … }` outside `remember`), the lambda key changes every pass and forces the child composable to recompose.",
    how_to_fix: "Wrap the captured unstable local in `remember(keys) { … }` (or use an immutable type / top-level `persistentListOf(…)`) so its identity stays stable across recompositions.",
    before: "import androidx.compose.runtime.Composable\n\n@Composable\nfun SubmitButton(onClick: () -> Unit) {}\n\n@Composable\nfun Form(raw: List<String>, submit: (List<String>) -> Unit) {\n    val valid = raw.filter { it.isNotBlank() }\n    SubmitButton(onClick = { submit(valid) })\n}\n",
    after: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.remember\n\n@Composable\nfun SubmitButton(onClick: () -> Unit) {}\n\n@Composable\nfun Form(raw: List<String>, submit: (List<String>) -> Unit) {\n    val valid = remember(raw) { raw.filter { it.isNotBlank() } }\n    SubmitButton(onClick = { submit(valid) })\n}\n",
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
        &[K::Lambda]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        // Skip test sources (UI tests routinely capture `mutableListOf` recorders in `setContent`).
        if cx.is_test_source() {
            return;
        }
        // Must be an argument to a call (either `ValueArgument` or `LambdaArgument`).
        let Some(call) = owning_call(f, n) else { return };
        if !composable::may_be_in_composition(f, call) {
            return;
        }
        // Fast pure-AST pre-filter: when Strong Skipping is enabled, this rule only flags
        // lambdas that reference a non-delegated, non-remembered local property declared in an
        // enclosing block of the same function. Skip resolving `in_composition` and `callees`
        // entirely when no such candidate local exists!
        let strong_skipping_off = cx.compose_stability_config().strong_skipping_disabled;
        let (ls, le) = (n, tree.end[n as usize]);
        if !strong_skipping_off && !may_capture_local_val(f, n, ls, le) {
            return;
        }
        if strong_skipping_off && !(ls..le).any(|x| tree.k(x) == K::NameRef) {
            return;
        }
        if ask::in_composition(cx, call) != Some(true) {
            return;
        }
        // The call must be a restartable/skippable `@Composable` function (non-inline, Unit return,
        // NOT `@NonRestartableComposable`/`@NonSkippableComposable`, NOT `LaunchedEffect`/etc.),
        // and this lambda must go to a NON-`@Composable` function parameter.
        let is_non_composable_event_param = ask::callees_where(
            cx,
            call,
            |cx, c| ask::argument_types_fit(cx, call, c),
            |cx, c| {
                if c.sig.kind != SigKind::Fun || (c.sig.flags & flag::INLINE) != 0 {
                    return Some(false);
                }
                if ty::fq_of(&c.sig.ret) != Some("kotlin.Unit") {
                    return Some(false);
                }
                if composable::callee_is_composable(cx, c) != Some(true) {
                    return Some(false);
                }
                if callee_is_non_skippable(cx, c) {
                    return Some(false);
                }
                let args = cx.arguments(call, c)?;
                let (_, pi) = args.iter().find(|&&(e, _)| pure::unparen(f, e) == n)?;
                let param = c.sig.params.get(*pi)?;
                Some((param.flags & pf::COMPOSABLE) == 0)
            },
        );
        if is_non_composable_event_param != Some(true) {
            return;
        }

        // Inspect free variables captured by this lambda.
        for x in ls..le {
            if tree.k(x) != K::NameRef {
                continue;
            }
            // Skip selector of `a.b` (only root names can be captures).
            if tree.parent_of(x).is_some_and(|p| matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(x)) {
                continue;
            }
            let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(x, f.text(x)) else { continue };
            // Must be declared OUTSIDE this lambda (a genuine capture!).
            if (ls..le).contains(&decl) {
                continue;
            }
            let Some(decl_ty) = decl_type(cx, decl) else { continue };
            let Stability::Unstable(reason) = stability::stability_of(cx, &decl_ty) else { continue };

            // Under Strong Skipping, only flag captures that are freshly allocated INSIDE
            // composition (not outside `setContent` / test setup, not wrapped in `remember`, and
            // not invoking `@Composable` calls like `animateFloatAsState` which cannot be wrapped
            // in `remember`).
            let is_fresh_local = tree.k(decl) == K::Property
                && tree.child(decl, K::PropertyDelegate).is_none()
                && ask::in_composition(cx, decl) == Some(true)
                && psi::initializer(f, decl).is_some_and(|init| {
                    is_fresh_unremembered_init(cx, init) && !contains_composable_call(cx, init)
                });

            if is_fresh_local || strong_skipping_off {
                let vname = String::from_utf8_lossy(f.name(decl).unwrap_or(b"_"));
                let msg = if is_fresh_local {
                    format!(
                        "Lambda captures freshly allocated unstable local `{vname}` ({}), defeating Strong Skipping auto-remember; wrap `{vname}` in `remember`",
                        reason.describe()
                    )
                } else {
                    format!(
                        "Lambda captures unstable `{vname}` ({}) with Strong Skipping disabled, preventing lambda memoization",
                        reason.describe()
                    )
                };
                out.report(&META, n, f.span(n).0, msg);
                return;
            }
        }
    }
}

fn may_capture_local_val(f: &KtFile, lam: u32, ls: u32, le: u32) -> bool {
    let tree = f.tree;
    // Collect names of non-delegated, non-remembered local properties declared in enclosing
    // blocks before `lam`.
    let mut locals: Vec<&[u8]> = Vec::new();
    let mut cur = lam;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Block => {
                for c in tree.children(p) {
                    if c >= cur {
                        break;
                    }
                    if tree.k(c) == K::Property && tree.child(c, K::PropertyDelegate).is_none() {
                        if let Some(init) = psi::initializer(f, c) {
                            let i = pure::unparen(f, init);
                            if tree.k(i) == K::Call && callee_name(f, i).is_some_and(|cn| cn.starts_with(b"remember")) {
                                continue;
                            }
                            if let Some(nm) = f.name(c).map(crate::sem::name_b) {
                                locals.push(nm);
                            }
                        }
                    }
                }
            }
            K::Fun if f.name(p).is_some() => break,
            K::Class | K::ObjectDeclaration | K::File => break,
            _ => {}
        }
        cur = p;
    }
    if locals.is_empty() {
        return false;
    }
    (ls..le).any(|x| {
        tree.k(x) == K::NameRef
            && !tree.parent_of(x).is_some_and(|p| matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(x))
            && locals.contains(&ident(f, x))
    })
}

fn owning_call(f: &KtFile, lam: u32) -> Option<u32> {
    let tree = f.tree;
    let mut cur = lam;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Parenthesized | K::Labeled => cur = p,
            K::LambdaArgument => return tree.parent_of(p).filter(|&c| tree.k(c) == K::Call),
            K::ValueArgument => return tree.parent_of(p).and_then(|l| tree.parent_of(l)).filter(|&c| tree.k(c) == K::Call),
            _ => return None,
        }
    }
    None
}

fn decl_type(cx: &mut Typed, decl: u32) -> Option<Ty> {
    let t = cx.sem.local_type(Local::Var(decl));
    match t {
        Ty::Unknown => None,
        other => Some(other),
    }
}

fn is_fresh_unremembered_init(cx: &mut Typed, init: u32) -> bool {
    let f = cx.f;
    let init = pure::unparen(f, init);
    // Explicitly skip `remember { ... }` or `rememberSaveable { ... }`.
    if f.tree.k(init) == K::Call {
        if let Some(cn) = callee_name(f, init) {
            if cn.starts_with(b"remember") {
                return false;
            }
        }
    }
    if pure::is_fresh_collection(cx, init) {
        // 0-arg `listOf()` / `setOf()` / `mapOf()` / `emptyList()` return singletons.
        if f.tree.k(init) == K::Call && pure::arg_count(f, init) == 0 {
            if matches!(callee_name(f, init), Some(b"listOf" | b"setOf" | b"mapOf" | b"emptyList" | b"emptySet" | b"emptyMap")) {
                return false;
            }
        }
        return true;
    }
    // Direct constructor of an unstable class.
    f.tree.k(init) == K::Call && ask::callees(cx, init, |_, c| Some(c.sig.kind == SigKind::Ctor)) == Some(true)
}

fn callee_is_non_skippable(cx: &mut Typed, c: &Callee) -> bool {
    if matches!(&*c.sig.owner, "androidx.compose.runtime")
        && matches!(&*c.sig.name, "LaunchedEffect" | "DisposableEffect" | "SideEffect" | "produceState" | "key")
    {
        return true;
    }
    if let Some(anns) = cx.own_method_anns(&c.sig) {
        if anns.iter().any(|a| {
            matches!(
                &*a.fq,
                "androidx.compose.runtime.NonRestartableComposable"
                    | "androidx.compose.runtime.NonSkippableComposable"
                    | "androidx.compose.runtime.ReadOnlyComposable"
            )
        }) {
            return true;
        }
    }
    false
}

/// Whether `expr` invokes any `@Composable` function (so wrapping `expr` in `remember { … }`
/// would not compile).
fn contains_composable_call(cx: &mut Typed, expr: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    for x in expr..tree.end[expr as usize] {
        if tree.k(x) == K::Call {
            let is_comp = ask::callees(cx, x, |cx, c| composable::callee_is_composable(cx, c));
            if is_comp == Some(true) {
                return true;
            }
        }
    }
    false
}
