//! `xs.map { f }.flatten()`: allocates an outer list of collections and then copies every
//! element into a second list where `xs.flatMap { f }` builds the result in one pass.
//!
//! Reports only where every declaration both calls can mean is the standard library's
//! (`kotlin.collections` / `kotlin.sequences`), on `Iterable`, `Sequence`, `Array` or `Map`,
//! where `flatMap` written at `map` binds only to the standard library, and where `map`'s
//! lambda returns a fresh collection or an effect-free projection (so flattening immediately
//! produces the same elements as collecting first, even if a reused buffer could otherwise be
//! mutated later). Safe fix renames `map` to `flatMap` and deletes `.flatten()`.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "FlatProjectionFusion",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`map { … }.flatten()` is one `flatMap { … }`.",
    rationale: "`map` builds an intermediate list holding every projected collection before `flatten` copies their elements into the final list. `flatMap` appends each projected collection directly in one pass without the intermediate list.",
    how_to_fix: "Rename `map` to `flatMap` and delete `.flatten()` after it.",
    before: "fun allTags(groups: List<List<String>>): List<String> = groups.map { it.map(String::trim) }.flatten()\n",
    after: "fun allTags(groups: List<List<String>>): List<String> = groups.flatMap { it.map(String::trim) }\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const MAP_RECEIVERS: &[&str] = &["kotlin.collections.Iterable", "kotlin.sequences.Sequence", "kotlin.Array", "kotlin.collections.Map"];
const FLATTEN_RECEIVERS: &[&str] = &["kotlin.collections.Iterable", "kotlin.sequences.Sequence", "kotlin.Array"];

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
        if callee_name(f, n) != Some(b"flatten") || pure::arg_count(f, n) != 0 {
            return;
        }
        let Some(outer) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let Some(recv) = tree.first_child(outer) else { return };
        let (map, inner) = match tree.k(recv) {
            K::Call => (recv, None),
            K::DotQualified | K::SafeQualified => match tree.last_child(recv).filter(|&c| tree.k(c) == K::Call) {
                Some(c) => (c, Some(recv)),
                None => return,
            },
            _ => return,
        };
        if callee_name(f, map) != Some(b"map") || pure::arg_count(f, map) != 1 {
            return;
        }
        // Keep `.` / `?.` uniform so the expression's nullability does not change.
        let safe = tree.k(outer) == K::SafeQualified;
        if inner.map_or(safe, |q| (tree.k(q) == K::SafeQualified) != safe) {
            return;
        }
        let stdlib = |c: &Callee, name: &str, receivers: &[&str]| {
            ask::is_fun_in(c, name, ask::STDLIB_COLLECTIONS) && ask::receiver_class(c).is_some_and(|r| receivers.contains(&r))
        };
        if ask::callees(cx, map, |_, c| Some(stdlib(c, "map", MAP_RECEIVERS))) != Some(true) {
            return;
        }
        if ask::callees(cx, n, |_, c| Some(stdlib(c, "flatten", FLATTEN_RECEIVERS))) != Some(true) {
            return;
        }
        // Only fuse when `map`'s projection produces a fresh collection or is effect-free, so
        // flattening eagerly cannot observe a reused buffer mutated by later iterations.
        let Some(arg) = pure::single_arg(f, map) else { return };
        if !safe_projection(cx, arg) {
            return;
        }
        let Some(recv_expr) = inner.and_then(|q| tree.first_child(q)) else { return };
        let Some(recv_ty) = ask::type_of(cx, recv_expr) else { return };
        if ask::binds_only_to(cx, map, &recv_ty, "flatMap", ask::STDLIB_COLLECTIONS) != Some(true) {
            return;
        }
        let at = tree.first_child(map).unwrap_or(map);
        out.report(&META, map, f.span(at).0, "`map { … }.flatten()` can be one `flatMap { … }` call");
        if tree.child(map, K::TypeArgumentList).is_some() || tree.child(n, K::TypeArgumentList).is_some() {
            return;
        }
        if let (Some(rename), Some(delete)) = (edit::rename_call(f, map, "flatMap"), edit::delete_chained_call(f, n)) {
            out.fix(rename);
            out.fix(delete);
        }
    }
}

/// Whether `arg` (a lambda or callable ref passed to `map`) returns a fresh collection or an
/// effect-free expression (never mutating a reused buffer across iterations).
fn safe_projection(cx: &mut Typed, arg: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let arg = pure::unparen(f, arg);
    if tree.k(arg) == K::CallableRef {
        return false;
    }
    if tree.k(arg) != K::Lambda {
        return false;
    }
    let Some(fl) = tree.child(arg, K::FunctionLiteral) else { return false };
    let Some(block) = tree.child(fl, K::Block) else { return false };
    // Avoid lambdas with labelled/non-local returns for simplicity and safety.
    if (block..tree.end[block as usize]).any(|x| tree.k(x) == K::Return) {
        return false;
    }
    // Single-expression lambda returning a fresh collection or effect-free projection.
    let stmts: Vec<u32> = tree.children(block).collect();
    let Some(&last) = stmts.last() else { return false };
    if stmts.len() > 1 {
        // Only allow if all preceding statements are pure local val bindings? Keep strict:
        return false;
    }
    // Skip identity `map { it }` (covered by RedundantHigherOrderMapUsage).
    if tree.k(last) == K::NameRef && ident(f, last) == b"it" {
        return false;
    }
    pure::is_fresh_collection(cx, last) || pure::is_effect_free_expr(cx, last)
}
