//! `xs.map { … }` whose list is thrown away: the lambda runs for its side effects and the list it
//! fills is never read. `forEach` (`forEachIndexed` for `mapIndexed`) runs the same lambda on the
//! same elements in the same order without the list.
//!
//! Reports only where every declaration the call can mean is the standard library's eager `map`,
//! `mapIndexed` or `mapNotNull` (`kotlin.collections` on an `Iterable`, an array or a `Map`;
//! `kotlin.text` on a `CharSequence`): a `Sequence`'s (lazy: discarding it runs nothing), a
//! `Flow`'s, `kotlin.Result.map`, the project's own, an unresolved call are silent. The value is
//! thrown away as detekt's `IgnoredReturnValue` decides it (`ask::value_unused`), without its
//! `with`/`run`/`let` case: the last statement of a lambda counts only where every candidate of
//! the call it is given to expects a function returning `Unit` itself. An identity lambda
//! (`map { it }`) is `RedundantHigherOrderMapUsage`'s.
//!
//! The fix renames the call (`edit::rename_call`), only for a lambda literal (not labelled, not
//! naming `@map`), with no type arguments, where `forEach`/`forEachIndexed` at that call means
//! only the standard library's (`ask::renamed_call_means`).
//!
//! Deviations from the specification: a callable reference (`xs.map(::println)`) is reported
//! without an edit, where the specification has a `suggested` fix for it (an own rule has one
//! fix class for all its findings); a value held by parentheses, an annotation or a label
//! (`(xs.map { … })`) is not looked at (detekt's test does not see through them); the
//! specification's "skip what `IgnoredReturnValue` with `restrictToConfig: false` reports" is not
//! done (an own rule does not read detekt's configuration): both may report such a call.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "DiscardedEagerMap",
    origin: Origin::Greenlight,
    set: "collections",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "A `map` whose result is never used builds a list for nothing; use `forEach`.",
    rationale: "`map` calls the lambda for every element and stores each result in a new `ArrayList`; when that list is discarded, only the lambda's side effects matter, and `forEach` runs the same lambda on the same elements in the same order without the list (standard library `_Collections.kt`). It also tells the reader that the loop is run for its effects.",
    how_to_fix: "Rename `map` to `forEach` (and `mapIndexed` to `forEachIndexed`, `mapNotNull` to `forEach`), keeping the lambda. If the lambda uses `return@map`, rename the label to `return@forEach` and drop any returned value. If the list was meant to be used, assign or return it instead.",
    before: "fun logAll(lines: List<String>) {\n    lines.map { println(it) }\n    println(\"done\")\n}\n",
    after: "fun logAll(lines: List<String>) {\n    lines.forEach { println(it) }\n    println(\"done\")\n}\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// The packages of the standard library's eager `map`s and of their `forEach`.
const PACKAGES: &[&str] = &["kotlin.collections", "kotlin.text"];

/// The receivers of those `map`s that have the `forEach` (and, but for `Map`, `forEachIndexed`).
const RECEIVERS: &[&str] = &[
    "kotlin.collections.Iterable",
    "kotlin.collections.Map",
    "kotlin.CharSequence",
    "kotlin.Array",
    "kotlin.BooleanArray",
    "kotlin.ByteArray",
    "kotlin.CharArray",
    "kotlin.DoubleArray",
    "kotlin.FloatArray",
    "kotlin.IntArray",
    "kotlin.LongArray",
    "kotlin.ShortArray",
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
        let (name, new) = match callee_name(f, n) {
            Some(b"map") => ("map", "forEach"),
            Some(b"mapNotNull") => ("mapNotNull", "forEach"),
            Some(b"mapIndexed") => ("mapIndexed", "forEachIndexed"),
            _ => return,
        };
        let Some(arg) = only_argument(f, n) else { return };
        let lambda = match tree.k(arg) {
            K::Lambda => Some(arg),
            K::CallableRef | K::Labeled | K::Fun => None,
            _ => return,
        };
        if lambda.is_some_and(|l| returns_own_parameter(f, l)) {
            return;
        }
        if ask::value_unused(cx, n) != Some(true) {
            return;
        }
        let stdlib = |c: &Callee| ask::is_fun_in(c, name, PACKAGES) && ask::receiver_class(c).is_some_and(|r| RECEIVERS.contains(&r) && !(name == "mapIndexed" && r == "kotlin.collections.Map"));
        if ask::callees(cx, n, |_, c| Some(stdlib(c))) != Some(true) {
            return;
        }
        let at = tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, format!("The list built by `{name}` is never used: call `{new}` instead"));
        if lambda.is_none() || tree.child(n, K::TypeArgumentList).is_some() || names_label(f, n, name.as_bytes()) {
            return;
        }
        if ask::renamed_call_means(cx, n, new, |s| s.kind == SigKind::Fun && !s.member && &*s.name == new && PACKAGES.contains(&&*s.owner)) != Some(true) {
            return;
        }
        if let Some(rename) = edit::rename_call(f, n, new) {
            out.fix(rename);
        }
    }
}

/// The expression of a call's only argument (a trailing lambda, or one value argument), through
/// nothing: a labelled lambda is `K::Labeled`. `None` for any other number of arguments.
fn only_argument(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    let mut found = None;
    for c in tree.children(call) {
        let e = match tree.k(c) {
            K::ValueArgumentList => {
                let mut args = tree.children(c).filter(|&a| tree.k(a) == K::ValueArgument);
                match args.next() {
                    None => continue,
                    Some(a) if tree.child(a, K::ValueArgumentName).is_none() && f.own_token(a, T::Mul).is_none() => tree.last_child(a)?,
                    Some(_) => return None,
                }
            }
            K::LambdaArgument => tree.first_child(c)?,
            _ => continue,
        };
        if found.replace(e).is_some() {
            return None;
        }
    }
    found
}

/// Whether a lambda's last statement is a reference to one of its own parameters (`{ it }`,
/// `{ x -> log(x); x }`).
fn returns_own_parameter(f: &KtFile, lambda: u32) -> bool {
    let tree = f.tree;
    let Some(lit) = tree.child(lambda, K::FunctionLiteral) else { return false };
    let Some(last) = tree.child(lit, K::Block).and_then(|b| tree.last_child(b)) else { return false };
    if tree.k(last) != K::NameRef {
        return false;
    }
    let text = f.text(last);
    match tree.child(lit, K::ValueParameterList) {
        None => text == b"it",
        Some(ps) => tree.children(ps).filter(|&p| tree.k(p) == K::ValueParameter).any(|p| f.name(p) == Some(text)),
    }
}

/// Whether the code of a call names the label its name gives a lambda (`return@map`,
/// `this@map`), which renaming the call would break.
fn names_label(f: &KtFile, call: u32, name: &[u8]) -> bool {
    let (s, e) = f.span(call);
    let text = &f.src[s as usize..e as usize];
    let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    text.windows(name.len() + 1).enumerate().any(|(i, w)| w[0] == b'@' && &w[1..] == name && text.get(i + name.len() + 1).is_none_or(|&b| !ident(b)))
}
