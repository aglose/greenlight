//! `flow.collectAsState()` in Android UI: the collector, and the upstream it keeps alive, run
//! while the screen is stopped, where `collectAsStateWithLifecycle()` stops below `STARTED`.
//! Heuristic: what that saves depends on the upstream (a `WhileSubscribed` chain or a cold flow
//! stops working; a plain `MutableStateFlow` only stops writing state).
//!
//! Reports where:
//! - every declaration the call can mean is `androidx.compose.runtime`'s `collectAsState` on a
//!   `Flow` or `StateFlow`, with no `context` argument, and the call runs in composition;
//! - `androidx.lifecycle.compose.collectAsStateWithLifecycle` is on the file's classpath;
//! - the file is Android code: with the model, a module of the Android plugin and a source set
//!   that is not another Kotlin Multiplatform target's (`commonMain`, `jvmMain`, `desktopMain`, …);
//!   without it, `android.jar` on the classpath and a path whose `src/<set>/` (if any) is such a
//!   set. Never in test sources;
//! - the nearest named function is UI: a `@Composable` function returning `Unit` (a declared
//!   `: Unit`, or none with a block body), or a function that is not composable (`onCreate`) around
//!   the composable lambda the call is in. A composable returning a value (a Molecule presenter's
//!   `present()`, a `rememberX()`) may run with no `LifecycleOwner`: silent. So is a `*Preview`
//!   (an import alias resolved: `import …Preview as Demo`);
//! - the flow is not owned by the composition: an explicit receiver (none, or `this`: silent)
//!   whose chain does not start with `snapshotFlow`, `flowOf`, `emptyFlow`, `flow` or
//!   `MutableStateFlow` (inside `remember { }` or not), is not a `remember…` call's result kept in a
//!   local, and is not a member of a lambda's implicit receiver (Coil's
//!   `SubcomposeAsyncImage { painter.state.collectAsState() }`).
//!
//! The fix is `suggested`, not safe (collection now stops below `STARTED`, which changes when the
//! upstream runs): rename the call, rename a named `initial =` to `initialValue =`, import
//! `collectAsStateWithLifecycle`, and drop `androidx.compose.runtime.collectAsState`'s import when
//! the file names `collectAsState` nowhere else.
//!
//! Deviations from the specification: without the model (`--classpath`), the module is taken to
//! be Android when `android.jar` is on the classpath, and a path with no `src/<set>/` directory
//! counts as Android code; `snapshotFlow` is `androidx.compose.runtime`'s (the
//! specification puts it in `kotlinx.coroutines.flow`); a composition-owned chain root is matched
//! by name only, which can only make the rule silent; a receiver resolving to a member is silent
//! when any lambda between the call and its function has a receiver, or one that is not known.

use crate::rules::lint::composable;
use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::Local;

pub static META: RuleMeta = RuleMeta {
    id: "CollectAsStateWithoutLifecycle",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Collect flows in UI with `collectAsStateWithLifecycle()`.",
    rationale: "`collectAsState()` keeps the collector and its upstream (polling, database queries, `WhileSubscribed` sharing) running while the app is in the background. `collectAsStateWithLifecycle()` stops below `Lifecycle.State.STARTED` and resumes when the screen is visible again (skill `collecting-flows-safely`, \"Pattern: replace `collectAsState` with `collectAsStateWithLifecycle`\").",
    how_to_fix: "Replace `.collectAsState(` with `.collectAsStateWithLifecycle(` at this call, renaming a named `initial =` argument to `initialValue =`. Add `import androidx.lifecycle.compose.collectAsStateWithLifecycle` (artifact `androidx.lifecycle:lifecycle-runtime-compose`) and drop the now unused `androidx.compose.runtime.collectAsState` import. Keep the default `minActiveState` (use `Lifecycle.State.RESUMED` only for focus-bound widgets, never `CREATED`). If the flow must keep running in the background, keep the call and suppress the finding with a comment that says why.",
    before: "import androidx.compose.material3.Text\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.collectAsState\nimport androidx.compose.runtime.getValue\nimport kotlinx.coroutines.flow.StateFlow\n\n@Composable\nfun Home(title: StateFlow<String>) {\n    val text by title.collectAsState()\n    Text(text)\n}\n",
    after: "import androidx.compose.material3.Text\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.getValue\nimport androidx.lifecycle.compose.collectAsStateWithLifecycle\nimport kotlinx.coroutines.flow.StateFlow\n\n@Composable\nfun Home(title: StateFlow<String>) {\n    val text by title.collectAsStateWithLifecycle()\n    Text(text)\n}\n",
    autofix: Autofix::Suggested,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const RUNTIME: &str = "androidx.compose.runtime";
const FLOWS: &[&str] = &["kotlinx.coroutines.flow.Flow", "kotlinx.coroutines.flow.StateFlow"];
const LIFECYCLE_COMPOSE: &str = "androidx.lifecycle.compose";
const WITH_LIFECYCLE: &str = "androidx.lifecycle.compose.collectAsStateWithLifecycle";
/// Calls that make a flow the composition owns, when a receiver chain starts with one.
const OWNED_FLOWS: &[&[u8]] = &[b"emptyFlow", b"flow", b"flowOf", b"MutableStateFlow", b"snapshotFlow"];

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
        if callee_name(f, n) != Some(b"collectAsState") || !composable::may_be_in_composition(f, n) {
            return;
        }
        // An explicit receiver, not `this`.
        let Some(recv) = f.tree.parent_of(n).filter(|&q| matches!(f.tree.k(q), K::DotQualified | K::SafeQualified) && f.tree.last_child(q) == Some(n)).and_then(|q| f.tree.first_child(q)) else {
            return;
        };
        let Some(fun) = named_function(f, n) else { return };
        if !ui_function(f, fun) || owned_by_composition(cx, recv) {
            return;
        }
        let is_it = ask::callees(cx, n, |_, c| {
            Some(ask::is_fun_in(c, "collectAsState", &[RUNTIME]) && c.sig.recv.is_some() && ask::receiver_class(c).is_some_and(|r| FLOWS.contains(&r)))
        });
        if is_it != Some(true) || ask::argument_for(cx, n, "context") != Some(None) {
            return;
        }
        if !android_ui_file(cx) || cx.sem.w.cp.callables(LIFECYCLE_COMPOSE, "collectAsStateWithLifecycle").is_empty() {
            return;
        }
        if ask::in_composition(cx, n) != Some(true) || member_of_lambda_receiver(cx, recv, n, fun) {
            return;
        }
        let at = f.tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, "`collectAsState()` keeps collecting while the screen is stopped; use `collectAsStateWithLifecycle()`");
        if let Some(edits) = fix(f, n) {
            for e in edits {
                out.fix(e);
            }
        }
    }
}

/// The nearest named function around a node.
fn named_function(f: &KtFile, n: u32) -> Option<u32> {
    let mut cur = f.tree.parent_of(n);
    while let Some(p) = cur {
        match f.tree.k(p) {
            K::Fun if f.name(p).is_some() => return Some(p),
            K::PropertyAccessor | K::Class | K::ObjectDeclaration | K::File => return None,
            _ => {}
        }
        cur = f.tree.parent_of(p);
    }
    None
}

/// Whether a named function is UI: not a preview, and a `@Composable` one returns `Unit` (`: Unit`
/// written, or nothing written with a block body). One that is not composable holds the
/// composable lambda the call is in (`setContent { }`).
fn ui_function(f: &KtFile, fun: u32) -> bool {
    let preview = f.annotations(fun).any(|a| {
        let name = f.tree.child(a, K::TypeReference).map(|t| f.text(t)).unwrap_or_default();
        // Through an import's alias (`import …Preview as Demo`) to the name it stands for.
        let name = imported(f, name).unwrap_or(name);
        name.rsplit(|&b| b == b'.').next().unwrap_or_default().windows(7).any(|w| w == b"Preview")
    });
    if preview {
        return false;
    }
    if !composable::has_composable_annotation(f, fun) {
        return true;
    }
    match return_type(f, fun) {
        Some(t) => matches!(ident(f, t), b"Unit" | b"kotlin.Unit"),
        None => body_block(f, fun).is_some(),
    }
}

/// Whether a receiver chain is a flow the composition makes: it starts with `snapshotFlow`,
/// `flowOf`, `emptyFlow`, `flow` or `MutableStateFlow` (directly or as `remember { … }`'s value),
/// or with a local that holds a `remember…` call's result.
fn owned_by_composition(cx: &mut Typed, recv: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut root = deparenthesize(f, recv);
    loop {
        match tree.k(root) {
            K::DotQualified | K::SafeQualified => root = tree.first_child(root).map(|r| deparenthesize(f, r)).unwrap_or(root),
            K::Call if callee_name(f, root) == Some(b"remember") => {
                let value = tree
                    .child(root, K::LambdaArgument)
                    .and_then(|a| tree.first_child(a))
                    .map(|l| deparenthesize(f, l))
                    .filter(|&l| tree.k(l) == K::Lambda)
                    .and_then(|l| tree.child(l, K::FunctionLiteral))
                    .and_then(|fl| tree.child(fl, K::Block))
                    .and_then(|b| tree.last_child(b));
                match value {
                    Some(v) => root = deparenthesize(f, v),
                    // `remember(…)` of something else: its value is the composition's.
                    None => return true,
                }
            }
            _ => break,
        }
    }
    match tree.k(root) {
        K::Call => callee_name(f, root).is_some_and(|name| OWNED_FLOWS.contains(&name)),
        K::NameRef => match cx.sem.resolve_value(root, f.text(root)) {
            Val::Local(Local::Var(decl)) if tree.k(decl) == K::Property => {
                let init = initializer(f, decl).or_else(|| tree.child(decl, K::PropertyDelegate).and_then(|d| tree.first_child(d)));
                init.is_some_and(|e| {
                    let mut e = deparenthesize(f, e);
                    while matches!(tree.k(e), K::DotQualified | K::SafeQualified) {
                        e = tree.first_child(e).unwrap_or(e);
                        if tree.k(e) == K::Call {
                            break;
                        }
                    }
                    tree.k(e) == K::Call && callee_name(f, e).is_some_and(|name| name.starts_with(b"remember") || OWNED_FLOWS.contains(&name))
                })
            }
            _ => false,
        },
        K::This => true,
        _ => false,
    }
}

/// Whether the chain's root name is a member of a lambda's implicit receiver (or may be): a
/// member, with a lambda between the call and its function whose receiver is there or unknown.
fn member_of_lambda_receiver(cx: &mut Typed, recv: u32, call: u32, fun: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut root = deparenthesize(f, recv);
    while matches!(tree.k(root), K::DotQualified | K::SafeQualified | K::Call) {
        root = match tree.first_child(root) {
            Some(r) => deparenthesize(f, r),
            None => break,
        };
    }
    if tree.k(root) != K::NameRef {
        return false;
    }
    if !matches!(cx.sem.resolve_value(root, f.text(root)), Val::Member(_) | Val::NodeMember(_) | Val::Unknown(_)) {
        return false;
    }
    let mut cur = tree.parent_of(call);
    while let Some(p) = cur.filter(|&p| p != fun) {
        if tree.k(p) == K::Lambda {
            let sig = cx.sem.lambda_sig(p);
            if !sig.known || sig.recv.is_some() {
                return true;
            }
        }
        cur = tree.parent_of(p);
    }
    false
}

/// Whether the file is Android code, not a test's and not another multiplatform target's.
fn android_ui_file(cx: &mut Typed) -> bool {
    if cx.is_test_source() {
        return false;
    }
    let path = cx.f.path;
    if let Some(model) = cx.model() {
        let Some(module) = model.module_for_file(path) else { return false };
        if module.kind.is_none() {
            return false;
        }
        if let Some((_, sd)) = model.source_dir_for_file(path) {
            return android_set(&sd.set);
        }
    } else if cx.sem.class("android.content.Context").is_none() {
        return false;
    }
    // By the path: no source set directory, or an Android one.
    let p = format!("/{path}");
    let Some(i) = p.find("/src/") else { return true };
    match p[i + 5..].split_once('/') {
        Some((set, _)) => android_set(set),
        None => true,
    }
}

/// Whether a source set is Android code: `main`, `androidMain`, or a variant's (`debug`,
/// `gplayRelease`); not a test's, and not another Kotlin Multiplatform target's (`commonMain`,
/// `jvmMain`, `desktopMain`, `iosMain`, …).
fn android_set(set: &str) -> bool {
    if set == "main" || set == "androidMain" {
        return true;
    }
    !(set.ends_with("Main") || set.ends_with("Test") || set.starts_with("test") || set.starts_with("androidTest"))
}

/// The edits of the suggested fix.
fn fix(f: &KtFile, call: u32) -> Option<Vec<Edit>> {
    let mut edits = vec![edit::rename_call(f, call, "collectAsStateWithLifecycle")?];
    for a in value_args(f, call) {
        if let Some(name) = f.tree.child(a, K::ValueArgumentName).filter(|&m| ident(f, m) == b"initial") {
            let (start, end) = f.span(name);
            edits.push(Edit { start, end, text: "initialValue".to_string() });
        }
    }
    let import = edit::add_import(f, WITH_LIFECYCLE)?;
    // The old import goes when nothing else in the file names `collectAsState`.
    let uses = (0..f.tree.len()).filter(|&n| f.tree.k(n) == K::NameRef && ident(f, n) == b"collectAsState").count();
    let old = f
        .tree
        .child(0, K::ImportList)
        .and_then(|l| f.tree.children(l).find(|&d| f.tree.k(d) == K::ImportDirective && ident(f, d) == b"import androidx.compose.runtime.collectAsState"));
    if let (1, Some(old)) = (uses, old) {
        let (start, end) = f.span(old);
        let end = if f.src.get(end as usize) == Some(&b'\n') { end + 1 } else { end };
        if import.as_ref().is_none_or(|i| i.start < start || i.start > end) {
            edits.push(Edit { start, end, text: String::new() });
        }
    }
    edits.extend(import);
    Some(edits)
}
