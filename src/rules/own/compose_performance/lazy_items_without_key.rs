//! A lazy `items(list)` / `itemsIndexed(list)` with no `key` whose item content keeps state bound
//! to the position: on insert, remove or reorder that state (or the `animateItem()` animation)
//! stays with the index, not the item. Heuristic: it is a defect only if the list changes that
//! way, which greenlight cannot see.
//!
//! Reports where:
//! - every declaration the call can mean (left out: those its arguments do not fit, by number,
//!   name or known type, as `items(count: Int)` for a list) is androidx's extension `items` /
//!   `itemsIndexed` of `LazyListScope`, `LazyGridScope` or `LazyStaggeredGridScope` over a `List`
//!   or an `Array`, and none is given a `key` (or each is given the literal `null`);
//! - the item content is a lambda in which something runs in composition that keeps state per
//!   position: `remember { mutableStateOf(…) }` (or another snapshot state factory, or
//!   `Animatable`) with no key, `rememberSaveable { }` with no inputs, `rememberLazyListState()`,
//!   `rememberLazyGridState()`, `rememberScrollState()`, `rememberTextFieldState()`, or
//!   `Modifier.animateItem()` / `animateItemPlacement()`; or a call of a `@Composable` function of
//!   the same file whose body has one of those (one level). The content of a lazy scope nested in
//!   the item (`items`, `item`, `stickyHeader` inside it) is left to that scope's own call;
//! - the list is not fixed: `listOf`/`arrayOf`/`listOfNotNull` of literals or enum entries, and
//!   `E.entries`/`E.values()`, written there or held by a local `val`, are silent; so are a
//!   `*Preview` function (an import alias resolved) and test sources.
//!
//! The fix is `suggested`: `key = { it.id }` (`{ _, item -> item.id }` for `itemsIndexed`) when
//! the element type has exactly one property `id`, a non-null `String`, `Int` or `Long`, that the
//! call site can read (not `private` or `protected`; `internal` only from its own file); the edit
//! is left out otherwise (the key needs domain knowledge) and where a positional argument follows
//! the list.
//!
//! Deviations from the specification: `items(items = list, …) { … }` (the list passed by name) is
//! silent: `ask::in_composition` cannot tell whether its content lambda is composable, since the
//! member `items(count: Int, …)` the resolver also offers does not take that name (the fixture has
//! it among the negatives). `rememberSaveable` counts as
//! having no inputs when it passes no value argument but a named `saver`/`stateSaver`.

use crate::rules::lint::composable;
use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "LazyItemsWithoutKey",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Give lazy items a stable key when the item content holds state.",
    rationale: "Without `key`, lazy layouts identify items by index, so `remember`/`rememberSaveable` state and `Modifier.animateItem()` stay bound to the position when the list inserts, removes or reorders: the state shows on the wrong item and the animation does not follow it (skill `optimizing-lazy-layouts`, \"Pattern: missing `key`\" and \"`Modifier.animateItem()` without a stable key\"). Android's Compose performance best practices ask for unique keys that a `Bundle` can save, never the index or `hashCode()`.",
    how_to_fix: "Find the element type's domain identifier (server id, primary key, stable name) that is unique within the list and a `String`, `Int` or `Long`, and add `key = { it.<id> }` to this call (for `itemsIndexed`: `key = { _, item -> item.<id> }`). Do not use the index, `hashCode()` or a random UUID. If the list mixes several kinds of rows, also add `contentType = { it::class }`. If no unique id exists, add one to the model.",
    before: "import androidx.compose.foundation.lazy.LazyColumn\nimport androidx.compose.foundation.lazy.items\nimport androidx.compose.material3.Text\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.getValue\nimport androidx.compose.runtime.mutableStateOf\nimport androidx.compose.runtime.saveable.rememberSaveable\nimport androidx.compose.runtime.setValue\n\nclass Note(val id: Long, val title: String)\n\n@Composable\nfun Notes(notes: List<Note>) {\n    LazyColumn {\n        items(notes) { note ->\n            var expanded by rememberSaveable { mutableStateOf(false) }\n            Text(if (expanded) note.title else \"…\")\n        }\n    }\n}\n",
    after: "import androidx.compose.foundation.lazy.LazyColumn\nimport androidx.compose.foundation.lazy.items\nimport androidx.compose.material3.Text\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.getValue\nimport androidx.compose.runtime.mutableStateOf\nimport androidx.compose.runtime.saveable.rememberSaveable\nimport androidx.compose.runtime.setValue\n\nclass Note(val id: Long, val title: String)\n\n@Composable\nfun Notes(notes: List<Note>) {\n    LazyColumn {\n        items(notes, key = { it.id }) { note ->\n            var expanded by rememberSaveable { mutableStateOf(false) }\n            Text(if (expanded) note.title else \"…\")\n        }\n    }\n}\n",
    autofix: Autofix::Suggested,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const LAZY_PACKAGES: &[&str] = &["androidx.compose.foundation.lazy", "androidx.compose.foundation.lazy.grid", "androidx.compose.foundation.lazy.staggeredgrid"];
const RUNTIME: &str = "androidx.compose.runtime";
const STATE_FACTORIES: &[&str] = &[
    "mutableDoubleStateOf", "mutableFloatStateOf", "mutableIntStateOf", "mutableLongStateOf", "mutableStateListOf", "mutableStateMapOf", "mutableStateOf",
];
/// `rememberSaveable`-backed holders: (package, function).
const SAVED_HOLDERS: &[(&str, &str)] = &[
    ("androidx.compose.foundation.lazy", "rememberLazyListState"),
    ("androidx.compose.foundation.lazy.grid", "rememberLazyGridState"),
    ("androidx.compose.foundation", "rememberScrollState"),
    ("androidx.compose.foundation.text.input", "rememberTextFieldState"),
];
const ITEM_SCOPES: &[&str] = &[
    "androidx.compose.foundation.lazy.LazyItemScope",
    "androidx.compose.foundation.lazy.grid.LazyGridItemScope",
    "androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridItemScope",
];
/// Calls of a lazy scope whose content belongs to their own items.
const NESTED_SCOPES: &[&[u8]] = &[b"item", b"items", b"itemsIndexed", b"stickyHeader"];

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
        let indexed = match callee_name(f, n) {
            Some(b"items") => false,
            Some(b"itemsIndexed") => true,
            _ => return,
        };
        // The call itself runs in a lazy scope's DSL (not composition), often in a helper
        // `fun LazyListScope.rows(…)`: only its content is composable.
        if in_preview(f, n) {
            return;
        }
        // The list: the first value argument, positional.
        let Some(list_arg) = value_args(f, n).next().filter(|&a| !is_named_arg(f, a) || f.tree.child(a, K::ValueArgumentName).is_some_and(|m| ident(f, m) == b"items")) else {
            return;
        };
        let Some(list) = arg_expression(f, list_arg) else { return };
        if !is_lazy_items(cx, n) || cx.is_test_source() {
            return;
        }
        // No key, and the content a lambda: the same for every declaration.
        let shape = ask::callees_where(cx, n, |cx, c| ask::argument_types_fit(cx, n, c), |cx, c| {
            let key = ask::argument(cx, n, c, "key")?;
            let unkeyed = key.is_none_or(|k| f.tree.k(deparenthesize(f, k)) == K::Null);
            let content = ask::argument(cx, n, c, "itemContent")?.map(|e| deparenthesize(f, e)).filter(|&e| f.tree.k(e) == K::Lambda);
            Some((unkeyed, content, key))
        });
        let Some((true, Some(content), key)) = shape else { return };
        if fixed_list(cx, list) {
            return;
        }
        if !holds_position_state(cx, content, true) {
            return;
        }
        let name = if indexed { "itemsIndexed" } else { "items" };
        let at = f.tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, &format!("`{name}` has no `key` but its content keeps per-item state; on insert, remove or reorder that state stays with the position, not the item"));
        if let Some(e) = fix(cx, n, list_arg, list, key, indexed) {
            out.fix(e);
        }
    }
}

/// Whether every declaration the call can mean is androidx's lazy `items`/`itemsIndexed` over a
/// `List` or an `Array`.
fn is_lazy_items(cx: &mut Typed, call: u32) -> bool {
    ask::callees_where(cx, call, |cx, c| ask::argument_types_fit(cx, call, c), |_, c| {
        let first = c.sig.params.first().and_then(|p| ty::fq_of(&p.ty));
        Some(
            c.sig.kind == SigKind::Fun
                && !c.sig.member
                && c.sig.recv.is_some()
                && matches!(&*c.sig.name, "items" | "itemsIndexed")
                && LAZY_PACKAGES.contains(&&*c.sig.owner)
                && matches!(first, Some("kotlin.collections.List" | "kotlin.Array")),
        )
    }) == Some(true)
}

/// Whether the named function around a node is a preview: an annotation whose simple name (or,
/// for an import alias, the imported name's) has `Preview` in it (`@Preview`, `@PreviewLightDark`, `@PreviewsDayNight`).
fn in_preview(f: &KtFile, n: u32) -> bool {
    let mut cur = f.tree.parent_of(n);
    while let Some(p) = cur {
        if f.tree.k(p) == K::Fun && f.name(p).is_some() && !is_local(f, p) {
            return f.annotations(p).any(|a| {
                let name = f.tree.child(a, K::TypeReference).map(|t| f.text(t)).unwrap_or_default();
                // Through an import's alias (`import …Preview as Demo`) to the name it stands for.
                let name = imported(f, name).unwrap_or(name);
                let simple = name.rsplit(|&b| b == b'.').next().unwrap_or_default();
                simple.windows(7).any(|w| w == b"Preview")
            });
        }
        cur = f.tree.parent_of(p);
    }
    false
}

/// A list that never changes order: `listOf(…)`/`arrayOf(…)`/`listOfNotNull(…)` of literals or
/// enum entries, `E.entries`, `E.values()`.
fn fixed_list(cx: &mut Typed, list: u32) -> bool {
    fixed_list_at(cx, list, true)
}

/// `fixed_list`; `follow`: a local non-delegated `val` is followed to its initializer (once).
fn fixed_list_at(cx: &mut Typed, list: u32, follow: bool) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, list);
    if follow && tree.k(e) == K::NameRef {
        let crate::sem::infer::Val::Local(crate::sem::Local::Var(decl)) = cx.sem.resolve_value(e, f.text(e)) else { return false };
        if tree.k(decl) != K::Property || !is_local(f, decl) || f.own_token(decl, T::Val).is_none() || tree.child(decl, K::PropertyDelegate).is_some() {
            return false;
        }
        return initializer(f, decl).is_some_and(|init| fixed_list_at(cx, init, false));
    }
    match tree.k(e) {
        K::Call => {
            let Some(name @ (b"listOf" | b"arrayOf" | b"listOfNotNull")) = callee_name(f, e) else { return false };
            let name = String::from_utf8_lossy(name).into_owned();
            if tree.child(e, K::LambdaArgument).is_some() || ask::calls_fun_in(cx, e, &name, &["kotlin.collections", "kotlin"]) != Some(true) {
                return false;
            }
            let args: Vec<u32> = value_args(f, e).filter_map(|a| arg_expression(f, a)).collect();
            args.into_iter().all(|a| constant(cx, a))
        }
        K::DotQualified => {
            let Some((recv, sel)) = qualified_parts(f, e) else { return false };
            let selector = match tree.k(sel) {
                K::NameRef => f.text(sel),
                K::Call if f.tree.child(sel, K::ValueArgumentList).is_none_or(|l| tree.children(l).next().is_none()) => callee_name(f, sel).unwrap_or_default(),
                _ => return false,
            };
            matches!(selector, b"entries" | b"values") && is_enum_class(cx, recv)
        }
        _ => false,
    }
}

/// A literal, or an enum entry (`Tab.Home`).
fn constant(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let e = deparenthesize(f, e);
    match f.tree.k(e) {
        K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null => true,
        K::StringTemplate => f.tree.descendants(e).all(|d| !matches!(f.tree.k(d), K::ShortTemplateEntry | K::LongTemplateEntry)),
        K::DotQualified => qualified_parts(f, e).is_some_and(|(r, s)| f.tree.k(s) == K::NameRef && is_enum_class(cx, r) && ask::expr_is_subtype(cx, e, "kotlin.Enum") == Some(true)),
        _ => false,
    }
}

/// Whether an expression names an enum class (`Tab` in `Tab.entries`).
fn is_enum_class(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    if f.tree.k(e) != K::NameRef && f.tree.k(e) != K::DotQualified {
        return false;
    }
    let crate::sem::infer::Qual::Class(fq) = cx.sem.qualifier(e) else { return false };
    let fq = fq.to_string();
    ask::supertypes(cx, &fq).is_some_and(|s| s.iter().any(|t| t == "kotlin.Enum"))
}

/// Whether something in `root` that runs in composition keeps state per position; `follow`: a
/// call of a `@Composable` function of this file is looked into (once).
fn holds_position_state(cx: &mut Typed, root: u32, follow: bool) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut n = root + 1;
    let end = tree.end[root as usize];
    while n < end {
        if tree.k(n) != K::Call {
            n += 1;
            continue;
        }
        let Some(name) = callee_name(f, n) else {
            n += 1;
            continue;
        };
        // A nested lazy scope's items are its own.
        if NESTED_SCOPES.contains(&name) && tree.child(n, K::LambdaArgument).is_some() {
            n = tree.end[n as usize];
            continue;
        }
        if position_state(cx, n, name) || (follow && same_file_composable_holds(cx, n)) {
            return true;
        }
        n += 1;
    }
    false
}

/// Whether a call keeps state per position, in composition.
fn position_state(cx: &mut Typed, call: u32, name: &[u8]) -> bool {
    let f = cx.f;
    let holds = match name {
        b"remember" => {
            if value_args(f, call).next().is_some() {
                return false;
            }
            let Some(value) = remembered(f, call) else { return false };
            if ask::calls_fun_in(cx, call, "remember", &[RUNTIME]) != Some(true) {
                return false;
            }
            state_factory(cx, value)
        }
        b"rememberSaveable" => {
            let only_savers = value_args(f, call).all(|a| f.tree.child(a, K::ValueArgumentName).is_some_and(|m| matches!(ident(f, m), b"saver" | b"stateSaver")));
            only_savers && ask::calls_fun_in(cx, call, "rememberSaveable", &["androidx.compose.runtime.saveable"]) == Some(true)
        }
        b"animateItem" | b"animateItemPlacement" => {
            let wanted = String::from_utf8_lossy(name).into_owned();
            ask::callees(cx, call, |_, c| Some(c.sig.kind == SigKind::Fun && c.sig.member && *c.sig.name == *wanted && ITEM_SCOPES.contains(&&*c.sig.owner))) == Some(true)
        }
        _ => {
            let Some(&(package, function)) = SAVED_HOLDERS.iter().find(|(_, n)| n.as_bytes() == name) else { return false };
            ask::calls_fun_in(cx, call, function, &[package]) == Some(true)
        }
    };
    holds && ask::in_composition(cx, call) == Some(true)
}

/// The last expression of `remember { … }`'s lambda.
fn remembered(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    let lambda = tree.child(call, K::LambdaArgument).and_then(|a| tree.first_child(a)).map(|l| deparenthesize(f, l)).filter(|&l| tree.k(l) == K::Lambda)?;
    let block = tree.child(tree.child(lambda, K::FunctionLiteral)?, K::Block)?;
    tree.last_child(block)
}

/// Whether an expression is a call of a snapshot state factory or `Animatable`.
fn state_factory(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let e = deparenthesize(f, e);
    if f.tree.k(e) != K::Call {
        return false;
    }
    ask::callees(cx, e, |_, c| {
        Some(match c.sig.kind {
            SigKind::Ctor => &*c.sig.owner == "androidx.compose.animation.core.Animatable",
            SigKind::Fun if !c.sig.member => {
                (&*c.sig.owner == RUNTIME && STATE_FACTORIES.contains(&&*c.sig.name)) || (&*c.sig.owner == "androidx.compose.animation.core" && &*c.sig.name == "Animatable")
            }
            _ => false,
        })
    }) == Some(true)
}

/// Whether a call means one `@Composable` function of this file whose body keeps state per
/// position.
fn same_file_composable_holds(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let Ok(callees) = cx.callees(call) else { return false };
    let [c] = callees.as_slice() else { return false };
    let Some(fun) = cx.sem.node_of_sig(&c.sig) else { return false };
    if f.tree.k(fun) != K::Fun || !composable::has_composable_annotation(f, fun) {
        return false;
    }
    let Some(body) = body_block(f, fun) else { return false };
    if ask::in_composition(cx, call) != Some(true) {
        return false;
    }
    holds_position_state(cx, body, false)
}

/// Whether the call site can read a property: not `private` or `protected`, and `internal` only
/// when it is declared in this file (so in this module).
fn accessible(cx: &mut Typed, sig: &Sig) -> bool {
    use crate::sem::stub::flag;
    if sig.flags & (flag::PRIVATE | flag::PROTECTED) != 0 {
        return false;
    }
    sig.flags & flag::INTERNAL == 0 || cx.sem.node_of_sig(sig).is_some()
}

/// The edit adding `key = { it.id }` when the element type has one `id` of a key type.
fn fix(cx: &mut Typed, call: u32, list_arg: u32, list: u32, key: Option<u32>, indexed: bool) -> Option<Edit> {
    let f = cx.f;
    let element = match ask::type_of(cx, list)? {
        Ty::Class { args, .. } => args.first()?.ty.clone(),
        _ => return None,
    };
    let (members, complete) = cx.sem.members(&element, "id");
    let [id] = members.as_slice() else { return None };
    let fits = complete
        && id.sig.kind == SigKind::Prop
        && matches!(&id.sig.ret, Ty::Class { fq, null: ty::Null::NotNull, .. } if matches!(&**fq, "kotlin.String" | "kotlin.Int" | "kotlin.Long"));
    if !fits || !accessible(cx, &id.sig) {
        return None;
    }
    let lambda = if indexed { "{ _, item -> item.id }" } else { "{ it.id }" };
    if let Some(k) = key {
        let (start, end) = f.span(k);
        return Some(Edit { start, end, text: lambda.to_string() });
    }
    // A positional argument after the list would move to `key`'s place.
    let later_positional = value_args(f, call).skip(1).any(|a| !is_named_arg(f, a));
    if later_positional {
        return None;
    }
    let end = f.span(list_arg).1;
    Some(Edit { start: end, end, text: format!(", key = {lambda}") })
}
