//! `xs.map { f }.toSet()`: builds an intermediate `ArrayList` only to copy its elements into a
//! `LinkedHashSet`, where `xs.mapTo(LinkedHashSet()) { f }` writes directly into the set in one
//! pass.
//!
//! Heuristic (`info`, off unless named) because `toSet()` returns compact empty/singleton sets
//! for 0 or 1 elements while `LinkedHashSet()` always allocates a hash table, and because
//! `mapTo` returns `LinkedHashSet<R>` (`MutableSet<R>`) rather than `Set<R>`.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "MappedToSet",
    origin: Origin::Greenlight,
    set: "collections",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`map { … }.toSet()` allocates an intermediate list before building the set.",
    rationale: "`map` creates an `ArrayList` of every transformed element, and `toSet()` immediately copies that list into a `LinkedHashSet`. For non-trivial collections, `mapTo(LinkedHashSet()) { … }` (or `buildSet { … }`) populates the set in a single pass without the intermediate list.",
    how_to_fix: "Replace `xs.map { … }.toSet()` with `xs.mapTo(LinkedHashSet()) { … }` (or `buildSet(xs.size) { xs.forEach { add(…) } }`) when the collection is typically non-empty.",
    before: "fun uniqueNames(users: List<Pair<Int, String>>): Set<String> = users.map { it.second }.toSet()\n",
    after: "fun uniqueNames(users: List<Pair<Int, String>>): Set<String> = users.mapTo(LinkedHashSet()) { it.second }\n",
    autofix: Autofix::Suggested,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const COLLECTIONS: &[&str] = &["kotlin.collections"];
const MAP_RECEIVERS: &[&str] = &["kotlin.collections.Iterable", "kotlin.Array", "kotlin.collections.Map"];
const TO_SET_RECEIVERS: &[&str] = &["kotlin.collections.Iterable", "kotlin.Array"];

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
        if callee_name(f, n) != Some(b"toSet") || pure::arg_count(f, n) != 0 {
            return;
        }
        let Some(outer) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let Some(recv) = tree.first_child(outer) else { return };
        let (map, inner) = match tree.k(recv) {
            K::DotQualified | K::SafeQualified => match tree.last_child(recv).filter(|&c| tree.k(c) == K::Call) {
                Some(c) => (c, recv),
                None => return,
            },
            _ => return,
        };
        if callee_name(f, map) != Some(b"map") || pure::arg_count(f, map) != 1 {
            return;
        }
        let safe = tree.k(outer) == K::SafeQualified;
        if (tree.k(inner) == K::SafeQualified) != safe {
            return;
        }
        // Skip identity `map { it }` (covered by RedundantHigherOrderMapUsage).
        if is_identity_lambda(f, map) {
            return;
        }
        let stdlib = |c: &Callee, name: &str, receivers: &[&str]| {
            ask::is_fun_in(c, name, COLLECTIONS) && ask::receiver_class(c).is_some_and(|r| receivers.contains(&r))
        };
        if ask::callees(cx, map, |_, c| Some(stdlib(c, "map", MAP_RECEIVERS))) != Some(true) {
            return;
        }
        if ask::callees(cx, n, |_, c| Some(stdlib(c, "toSet", TO_SET_RECEIVERS))) != Some(true) {
            return;
        }
        let Some(recv_expr) = tree.first_child(inner) else { return };
        let Some(recv_ty) = ask::type_of(cx, recv_expr) else { return };
        if ask::binds_only_to(cx, map, &recv_ty, "mapTo", COLLECTIONS) != Some(true) {
            return;
        }
        let at = tree.first_child(map).unwrap_or(map);
        out.report(&META, map, f.span(at).0, "`map { … }.toSet()` allocates an intermediate list; use `mapTo(LinkedHashSet()) { … }` to populate the set directly");
        // Offer suggested edit only for trailing-lambda `map { … }.toSet()` with no type args,
        // no `map`/`mapTo` label collision, and when `LinkedHashSet` is not shadowed locally.
        if tree.child(map, K::TypeArgumentList).is_some()
            || tree.child(n, K::TypeArgumentList).is_some()
            || tree.child(map, K::ValueArgumentList).is_some()
            || tree.child(map, K::LambdaArgument).is_none()
            || edit::names_label(f, map, &["map", "mapTo"])
        {
            return;
        }
        // Check that `LinkedHashSet` is not shadowed in this file/package.
        let linked_hash_set_ok = matches!(
            cx.sem.resolve_value(map, b"LinkedHashSet"),
            crate::sem::infer::Val::Classifier(fq) if matches!(&*fq, "java.util.LinkedHashSet" | "kotlin.collections.LinkedHashSet")
        );
        if !linked_hash_set_ok {
            return;
        }
        if let (Some(rename), Some(delete)) = (edit::rename_call(f, map, "mapTo(LinkedHashSet())"), edit::delete_chained_call(f, n)) {
            out.fix(rename);
            out.fix(delete);
        }
    }
}

fn is_identity_lambda(f: &KtFile, call: u32) -> bool {
    let Some(arg) = pure::single_arg(f, call) else { return false };
    let arg = pure::unparen(f, arg);
    if f.tree.k(arg) != K::Lambda {
        return false;
    }
    let Some(fl) = f.tree.child(arg, K::FunctionLiteral) else { return false };
    if f.tree.child(fl, K::ValueParameterList).is_some() {
        return false;
    }
    let Some(block) = f.tree.child(fl, K::Block) else { return false };
    let mut kids = f.tree.children(block);
    let Some(only) = kids.next() else { return false };
    kids.next().is_none() && f.tree.k(only) == K::NameRef && ident(f, only) == b"it"
}
