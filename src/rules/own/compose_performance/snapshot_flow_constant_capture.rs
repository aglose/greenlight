//! `snapshotFlow { plainValue }`: a `snapshotFlow` block that reads only plain parameters,
//! literals, or non-state locals and never reads any Compose `State`, delegated property, or
//! helper function emits once and never observes subsequent changes.

use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::Local;

pub static META: RuleMeta = RuleMeta {
    id: "SnapshotFlowConstantCapture",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`snapshotFlow { … }` only observes Compose snapshot `State` reads; a plain value never emits updates.",
    rationale: "`snapshotFlow` tracks Compose snapshot state reads executed inside its block. Capturing a plain parameter, literal, or non-state local variable reads no snapshot state, so the flow emits only the initial value and misses later updates.",
    how_to_fix: "Read a Compose `State` (`state.value` or a `by` delegated state property) inside `snapshotFlow { … }` — for a plain composable parameter, wrap it in `val latest by rememberUpdatedState(param)` first and read `latest` inside `snapshotFlow`.",
    before: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.LaunchedEffect\nimport androidx.compose.runtime.snapshotFlow\n\n@Composable\nfun Tracker(query: String) {\n    LaunchedEffect(Unit) {\n        snapshotFlow { query }.collect {}\n    }\n}\n",
    after: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.LaunchedEffect\nimport androidx.compose.runtime.getValue\nimport androidx.compose.runtime.rememberUpdatedState\nimport androidx.compose.runtime.snapshotFlow\n\n@Composable\nfun Tracker(query: String) {\n    val currentQuery by rememberUpdatedState(query)\n    LaunchedEffect(Unit) {\n        snapshotFlow { currentQuery }.collect {}\n    }\n}\n",
    autofix: Autofix::None,
    heuristic: false,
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
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        if callee_name(f, n) != Some(b"snapshotFlow") || pure::arg_count(f, n) != 1 {
            return;
        }
        if ask::calls_fun_in(cx, n, "snapshotFlow", &["androidx.compose.runtime"]) != Some(true) {
            return;
        }
        let Some(arg) = pure::single_arg(f, n) else { return };
        let lam = pure::unparen(f, arg);
        if tree.k(lam) != K::Lambda {
            return;
        }
        let Some(fl) = tree.child(lam, K::FunctionLiteral) else { return };
        let Some(block) = tree.child(fl, K::Block) else { return };
        // Single-expression block (or pure expressions) containing NO state reads, NO delegated
        // locals, NO property accesses on external/unknown types, and NO calls except pure stdlib.
        let stmts: Vec<u32> = tree.children(block).collect();
        if stmts.is_empty() {
            return;
        }
        if !stmts.iter().all(|&s| reads_no_snapshot_state(cx, s)) {
            return;
        }
        let at = tree.first_child(n).unwrap_or(n);
        out.report(
            &META,
            n,
            f.span(at).0,
            "`snapshotFlow` block reads no Compose `State`; it emits only once and never observes changes",
        );
    }
}

/// Conservatively true only when `expr` is provably free of any Compose snapshot state read
/// (no delegated local, no property read on a class that might hold snapshot state, no unknown
/// call, no array/index access on a SnapshotStateList/Map).
fn reads_no_snapshot_state(cx: &mut Typed, expr: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = pure::unparen(f, expr);
    match tree.k(e) {
        K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null => true,
        K::StringTemplate => tree.children(e).all(|c| match tree.k(c) {
            K::LiteralStringEntry | K::EscapeStringEntry => true,
            K::ShortTemplateEntry | K::LongTemplateEntry => tree.children(c).all(|sub| {
                // Only allow interpolating primitives and `String`: an arbitrary class's
                // overridden `toString()` can read Compose snapshot `State`!
                reads_no_snapshot_state(cx, sub) && is_builtin_to_string_type(cx, sub)
            }),
            _ => false,
        }),
        K::NameRef => match cx.sem.resolve_value(e, f.text(e)) {
            Val::Local(Local::Var(decl)) => match tree.k(decl) {
                K::ValueParameter | K::For | K::DestructuringEntry => {
                    // A value parameter of type `State<T>` wouldn't be read by bare name (reading
                    // `.value` is a DotQualified), and reading a plain parameter never subscribes
                    // to snapshot state!
                    true
                }
                K::Property => {
                    // Reject delegated properties (`val x by mutableStateOf(...)` or `by rememberUpdatedState(...)`!).
                    if tree.child(decl, K::PropertyDelegate).is_some() {
                        return false;
                    }
                    // Plain non-delegated local `val`/`var` cannot be a Compose snapshot state read.
                    true
                }
                _ => false,
            },
            Val::EnumEntry(_) => true,
            _ => false,
        },
        K::Binary => {
            let op = f.op(e).map(|o| o.kind);
            if op.is_some_and(pure::is_assign_op) {
                return false;
            }
            let mut kids = tree.children(e).filter(|&c| tree.k(c) != K::OperationRef);
            let (Some(l), Some(r)) = (kids.next(), kids.next()) else { return false };
            reads_no_snapshot_state(cx, l) && reads_no_snapshot_state(cx, r) && pure::is_effect_free_expr(cx, e)
        }
        K::Prefix => tree
            .children(e)
            .find(|&c| tree.k(c) != K::OperationRef)
            .is_some_and(|c| reads_no_snapshot_state(cx, c) && pure::is_effect_free_expr(cx, e)),
        K::Call => {
            // Only allow pure `Pair(a, b)` / `Triple(...)` / `listOf(...)` whose args read no snapshot state.
            let ok = ask::callees(cx, e, |_, c| {
                let ctor = c.sig.kind == SigKind::Ctor && matches!(&*c.sig.owner, "kotlin.Pair" | "kotlin.Triple");
                let fun = ask::is_fun_in(c, &c.sig.name, &["kotlin.collections"]) && matches!(&*c.sig.name, "listOf" | "setOf" | "mapOf");
                Some(ctor || fun)
            }) == Some(true);
            if !ok {
                return false;
            }
            if let Some(al) = tree.child(e, K::ValueArgumentList) {
                for a in tree.children(al).filter(|&a| tree.k(a) == K::ValueArgument) {
                    let Some(ae) = arg_expression(f, a) else { return false };
                    if !reads_no_snapshot_state(cx, ae) {
                        return false;
                    }
                }
            }
            true
        }
        _ => false,
    }
}

fn is_builtin_to_string_type(cx: &mut Typed, e: u32) -> bool {
    let Some(t) = ask::type_of(cx, e) else { return false };
    matches!(
        ty::fq_of(&t),
        Some(
            "kotlin.Boolean"
                | "kotlin.Byte"
                | "kotlin.Short"
                | "kotlin.Int"
                | "kotlin.Long"
                | "kotlin.Float"
                | "kotlin.Double"
                | "kotlin.Char"
                | "kotlin.UByte"
                | "kotlin.UShort"
                | "kotlin.UInt"
                | "kotlin.ULong"
                | "kotlin.String"
        )
    )
}
