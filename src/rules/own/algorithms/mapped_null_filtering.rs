//! `xs.map { … }.filterNotNull()`: two passes and a list of nulls where `xs.mapNotNull { … }`
//! makes one. The rule to copy for a typed own rule with a safe fix.
//!
//! Reports only where every declaration both calls can mean is the standard library's, on an
//! `Iterable`, a `Sequence`, an `Array` or a `Map` (each has `mapNotNull`, with the same
//! parameter): a function of the project's or a library's of the same name, a `Flow`, or a call
//! the resolver cannot pin down is silent. `xs?.map { … }?.filterNotNull()` is reported too and
//! becomes `xs?.mapNotNull { … }`, of the same type; a chain that mixes `.` and `?.` is not (the
//! fix would change the expression's type). The edit is left out, and the finding kept, where it
//! would lose a comment, where the lambda names its label (`return@map`), and where `map` is
//! given type arguments (`mapNotNull`'s are bounded).

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "MappedNullFiltering",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`map { … }.filterNotNull()` is one `mapNotNull { … }`.",
    rationale: "`map` builds a whole list (or adds a sequence step) holding the nulls, and `filterNotNull` copies it again without them. `mapNotNull` drops each null as it goes: one pass, one list, the same result.",
    how_to_fix: "Rename `map` to `mapNotNull` and delete the `.filterNotNull()` after it.",
    before: "fun f(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()\n",
    after: "fun f(xs: List<String>): List<Int> = xs.mapNotNull { it.toIntOrNull() }\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// The receivers whose `map` has a `mapNotNull` of the same parameter.
const MAP_RECEIVERS: &[&str] = &["kotlin.collections.Iterable", "kotlin.sequences.Sequence", "kotlin.Array", "kotlin.collections.Map"];
/// The receivers of the standard library's `filterNotNull`.
const FILTER_RECEIVERS: &[&str] = &["kotlin.collections.Iterable", "kotlin.sequences.Sequence", "kotlin.Array"];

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
        // `<recv>.filterNotNull()`, no arguments.
        if callee_name(f, n) != Some(b"filterNotNull") || arg_count(f, n) != 0 {
            return;
        }
        let Some(outer) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let Some(recv) = tree.first_child(outer) else { return };
        // The receiver is `map(…)`, qualified (`xs.map(…)`, `xs?.map(…)`) or not (`map(…)` on
        // an implicit receiver).
        let (map, inner) = match tree.k(recv) {
            K::Call => (recv, None),
            K::DotQualified | K::SafeQualified => match tree.last_child(recv).filter(|&c| tree.k(c) == K::Call) {
                Some(c) => (c, Some(recv)),
                None => return,
            },
            _ => return,
        };
        if callee_name(f, map) != Some(b"map") || arg_count(f, map) != 1 {
            return;
        }
        // `.` then `.`, or `?.` then `?.`: the fixed expression has the type the chain had.
        let safe = tree.k(outer) == K::SafeQualified;
        if inner.map_or(safe, |q| (tree.k(q) == K::SafeQualified) != safe) {
            return;
        }
        let stdlib = |c: &Callee, name: &str, receivers: &[&str]| ask::is_fun_in(c, name, ask::STDLIB_COLLECTIONS) && ask::receiver_class(c).is_some_and(|r| receivers.contains(&r));
        if ask::callees(cx, map, |_, c| Some(stdlib(c, "map", MAP_RECEIVERS))) != Some(true) {
            return;
        }
        if ask::callees(cx, n, |_, c| Some(stdlib(c, "filterNotNull", FILTER_RECEIVERS))) != Some(true) {
            return;
        }
        let at = tree.first_child(map).unwrap_or(map);
        out.report(&META, map, f.span(at).0, "`map { … }.filterNotNull()` can be one `mapNotNull { … }` call");
        if tree.child(map, K::TypeArgumentList).is_some() || names_label(f, map, b"map") {
            return;
        }
        if let (Some(rename), Some(delete)) = (edit::rename_call(f, map, "mapNotNull"), edit::delete_chained_call(f, n)) {
            out.fix(rename);
            out.fix(delete);
        }
    }
}

/// How many arguments a call passes: value arguments and a trailing lambda.
fn arg_count(f: &KtFile, call: u32) -> usize {
    f.tree
        .children(call)
        .map(|c| match f.tree.k(c) {
            K::ValueArgumentList => f.tree.children(c).filter(|&a| f.tree.k(a) == K::ValueArgument).count(),
            K::LambdaArgument => 1,
            _ => 0,
        })
        .sum()
}

/// Whether the code of a call names the label its name gives a lambda (`return@map`,
/// `this@map`), which renaming the call would break.
fn names_label(f: &KtFile, call: u32, name: &[u8]) -> bool {
    let (s, e) = f.span(call);
    let text = &f.src[s as usize..e as usize];
    let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    text.windows(name.len() + 1).enumerate().any(|(i, w)| w[0] == b'@' && &w[1..] == name && text.get(i + name.len() + 1).is_none_or(|&b| !ident(b)))
}
