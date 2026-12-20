//! A key of `remember`, `rememberSaveable`, `LaunchedEffect`, `DisposableEffect`, `produceState`
//! or `key` that is a new object with identity equality on every composition (`Any()`,
//! `Regex("…")`, `arrayOf(…)`, `object : T { }`): Compose compares keys with `equals`, so the key
//! never equals the previous one and the effect restarts (the value is recomputed, the content
//! recreated) on every recomposition.
//!
//! Reports where:
//! - every declaration the call can mean (left out: those it cannot call so, as `OpaqueUnitKey`
//!   narrows them: a name they lack, a spread for a parameter that is not `vararg`, a required
//!   parameter without an argument, an argument whose known type rules it out; of the rest, those
//!   needing no `vararg` win) is the function of
//!   that name of `androidx.compose.runtime` (`rememberSaveable`: of `…runtime.saveable`), and
//!   they agree on which arguments are keys (passed for an `Any?` parameter or an `Any?`
//!   `vararg`, not spread, and not passed by name to the `vararg`, which spreads an array):
//!   `produceState`'s `initialValue` and `rememberSaveable`'s `saver` and `key` are not;
//! - a key is a constructor call of a class whose equality is identity: not `data`, `value`,
//!   `enum` or an annotation, every supertype known, and no `equals` declared by it or a
//!   supertype other than `Any`/`Object`; an array (`arrayOf`, `intArrayOf`, …, `Array(n) { }`,
//!   `IntArray(n)`); an object expression whose body declares no `equals` over such supertypes; or
//!   a local `val` of the same function initialized with one of those in composition (not inside
//!   `remember { }`);
//! - the call runs in composition.
//!
//! Lambdas (memoized under strong skipping), function references, strings, collections and
//! data classes (structural equality) are never fresh. No fix: the right key depends on intent.
//!
//! Deviations from the specification: the message names the callee as written
//! (`rememberSaveable` recomputes, not `remember`).

use crate::classpath::class_flags;
use crate::classpath::ClassKind;
use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::stub::{flag, DeclKind};
use crate::sem::{Cls, Local};

pub static META: RuleMeta = RuleMeta {
    id: "FreshObjectEffectKey",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Use effect and `remember` keys that are equal across recompositions.",
    rationale: "Compose compares keys with `equals`. A freshly constructed object with identity equality is never equal to the previous one, so the effect is cancelled and relaunched, or the `remember` block rerun, on every recomposition (skill `using-efficient-effects`: key effects on the values that should restart them; Android's \"Side-effects in Compose\", restarting effects).",
    how_to_fix: "Decide what should restart this effect or recompute this value. If it is an input (a parameter, an id, a flow), pass that input as the key. If it should run once per entry into composition, use `Unit` (or the stable object created once with `remember { … }`). If it is a cache for a constant such as `Regex(\"…\")`, move the object into the `remember` block and remove it from the keys. Do not leave a constructor call, `arrayOf(…)` or `object : …` in the key position.",
    before: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.LaunchedEffect\nimport kotlinx.coroutines.flow.Flow\n\n@Composable\nfun Ticker(events: Flow<Int>, log: (Int) -> Unit) {\n    LaunchedEffect(Any()) { events.collect { log(it) } }\n}\n",
    after: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.LaunchedEffect\nimport kotlinx.coroutines.flow.Flow\n\n@Composable\nfun Ticker(events: Flow<Int>, log: (Int) -> Unit) {\n    LaunchedEffect(events) { events.collect { log(it) } }\n}\n",
    autofix: Autofix::None,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const RUNTIME: &str = "androidx.compose.runtime";
const SAVEABLE: &str = "androidx.compose.runtime.saveable";
const ARRAY_FUNS: &[&str] = &[
    "arrayOf", "arrayOfNulls", "booleanArrayOf", "byteArrayOf", "charArrayOf", "doubleArrayOf", "emptyArray", "floatArrayOf", "intArrayOf", "longArrayOf", "shortArrayOf",
];
const ARRAY_CLASSES: &[&str] = &[
    "kotlin.Array", "kotlin.BooleanArray", "kotlin.ByteArray", "kotlin.CharArray", "kotlin.DoubleArray", "kotlin.FloatArray", "kotlin.IntArray", "kotlin.LongArray", "kotlin.ShortArray",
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
        let Some(name) = callee_name(f, n) else { return };
        let package = match name {
            b"remember" | b"LaunchedEffect" | b"DisposableEffect" | b"produceState" | b"key" => RUNTIME,
            b"rememberSaveable" => SAVEABLE,
            _ => return,
        };
        if f.tree.child(n, K::ValueArgumentList).is_none() || !crate::rules::lint::composable::may_be_in_composition(f, n) {
            return;
        }
        let name = String::from_utf8_lossy(name).into_owned();
        let Some(keys) = key_arguments(cx, n, &name, package) else { return };
        let fresh: Vec<u32> = keys.into_iter().filter(|&k| fresh_with_identity(cx, k, true)).collect();
        if fresh.is_empty() || ask::in_composition(cx, n) != Some(true) {
            return;
        }
        let what = match name.as_str() {
            "remember" | "rememberSaveable" => format!("`{name}` recomputes"),
            "key" => "`key` recreates its content".to_string(),
            _ => format!("`{name}` restarts"),
        };
        for k in fresh {
            let text = String::from_utf8_lossy(f.text(k)).into_owned();
            let text = if text.chars().count() > 40 { format!("{}…", text.chars().take(40).collect::<String>()) } else { text };
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            out.report(&META, k, f.span(k).0, &format!("`{text}` is a new object with identity equality on every composition, so {what} on every recomposition"));
        }
    }
}

/// The key arguments of a call of the runtime's `name`, the same for every declaration it can
/// mean; `None`: not that function, or not decided.
fn key_arguments(cx: &mut Typed, call: u32, name: &str, package: &str) -> Option<Vec<u32>> {
    let f = cx.f;
    let tree = f.tree;
    let callees = cx.callees(call).ok()?;
    if callees.is_empty() || !callees.iter().all(|c| ask::is_fun_in(c, name, &[package])) {
        return None;
    }
    let named: Vec<&[u8]> = value_args(f, call).filter_map(|a| tree.child(a, K::ValueArgumentName)).map(|m| f.text(m)).collect();
    // An array passed by name to a `vararg` (`inputs = emptyArray()`) is spread: its elements
    // are the keys.
    let named_exprs: Vec<u32> = value_args(f, call).filter(|&a| is_named_arg(f, a)).filter_map(|a| arg_expression(f, a)).collect();
    let spread: Vec<u32> = value_args(f, call)
        .filter(|&a| f.tok(tree.tok_start[a as usize]).kind == T::Mul || (is_named_arg(f, a) && f.own_token(a, T::Mul).is_some()))
        .filter_map(|a| arg_expression(f, a))
        .collect();
    // (uses the vararg, the key expressions) for each declaration the call can mean.
    let mut each: Vec<(bool, Vec<u32>)> = Vec::new();
    'callees: for c in &callees {
        let sig = &c.sig;
        if named.iter().any(|m| !sig.params.iter().any(|p| p.name.as_bytes() == *m)) {
            continue;
        }
        // An argument whose known type is not of its parameter's class (`produceState(0, arr)`
        // cannot mean `produceState(0, policy) { }`).
        if !ask::argument_types_fit(cx, call, c) {
            continue;
        }
        let Some(args) = cx.arguments(call, c) else { continue };
        let mut given = vec![0usize; sig.params.len()];
        let mut keys = Vec::new();
        let mut uses_vararg = false;
        for &(e, i) in &args {
            let p = sig.params.get(i)?;
            if !p.vararg && spread.contains(&e) {
                continue 'callees;
            }
            given[i] += 1;
            uses_vararg |= p.vararg;
            let any = matches!(&p.ty, Ty::Class { fq, null, .. } if &**fq == "kotlin.Any" && (p.vararg || *null == ty::Null::Nullable));
            if any && !spread.contains(&e) && !(p.vararg && named_exprs.contains(&e)) {
                keys.push(e);
            }
        }
        if sig.params.iter().zip(&given).any(|(p, &n)| !p.vararg && (n > 1 || (n == 0 && !p.has_default))) {
            continue;
        }
        keys.sort_unstable();
        each.push((uses_vararg, keys));
    }
    if each.iter().any(|(v, _)| !v) {
        each.retain(|(v, _)| !v);
    }
    let (_, keys) = each.first().cloned()?;
    each.iter().all(|(_, k)| *k == keys).then_some(keys)
}

/// Whether an expression makes a new object with identity equality each time it runs;
/// `follow`: a local `val` initialized so in composition counts (once).
fn fresh_with_identity(cx: &mut Typed, e: u32, follow: bool) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, e);
    match tree.k(e) {
        K::Call => {
            let what = ask::callees(cx, e, |_, c| {
                Some(match c.sig.kind {
                    SigKind::Ctor => Some(c.sig.owner.to_string()),
                    SigKind::Fun if !c.sig.member && &*c.sig.owner == "kotlin" && ARRAY_FUNS.contains(&&*c.sig.name) => Some("kotlin.Array".to_string()),
                    _ => None,
                })
            });
            match what {
                Some(Some(fq)) => ARRAY_CLASSES.contains(&fq.as_str()) || identity_class(cx, &fq),
                _ => false,
            }
        }
        K::ObjectLiteral => object_with_identity(cx, e),
        K::NameRef if follow => {
            let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(e, f.text(e)) else { return false };
            if tree.k(decl) != K::Property || !is_local(f, decl) || f.own_token(decl, T::Val).is_none() || tree.child(decl, K::PropertyDelegate).is_some() {
                return false;
            }
            let Some(init) = initializer(f, decl) else { return false };
            // Declared in the same function as the key.
            let fun_of = |n: u32| tree.ancestor(n, &[K::Fun]);
            if fun_of(decl) != fun_of(e) || ask::in_composition(cx, init) != Some(true) {
                return false;
            }
            fresh_with_identity(cx, init, false)
        }
        _ => false,
    }
}

/// Whether a class's instances compare by identity: a class (not `data`, `value`, an enum, an
/// annotation, an interface or an object), every supertype known, and no `equals` but `Any`'s or
/// `Object`'s.
fn identity_class(cx: &mut Typed, fq: &str) -> bool {
    let plain = match cx.sem.class(fq) {
        Some(Cls::Proj(id)) => {
            let d = cx.sem.w.decl(id);
            d.kind == DeclKind::Class && d.flags & (flag::DATA | flag::VALUE) == 0
        }
        Some(Cls::Lib(c)) => c.kind == ClassKind::Class && c.flags & (class_flags::DATA | class_flags::VALUE) == 0,
        None => false,
    };
    plain && no_equals_but_any(cx, fq)
}

/// Whether every supertype of `fq` is known and none declares `equals` but `Any` and `Object`.
fn no_equals_but_any(cx: &mut Typed, fq: &str) -> bool {
    if !cx.sem.lin(fq).complete {
        return false;
    }
    let (members, complete) = cx.sem.members(&ty::cls(fq), "equals");
    complete && members.iter().all(|m| matches!(&*m.sig.owner, "kotlin.Any" | "java.lang.Object"))
}

/// An object expression whose body declares no `equals`, every supertype of which compares by
/// identity.
fn object_with_identity(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(decl) = tree.child(e, K::ObjectDeclaration) else { return false };
    let body_equals = tree.child(decl, K::ClassBody).is_some_and(|b| tree.children(b).any(|m| tree.k(m) == K::Fun && f.name(m) == Some(b"equals")));
    if body_equals {
        return false;
    }
    let Some(list) = tree.child(decl, K::SuperTypeList) else { return true };
    for entry in tree.children(list) {
        let Some(t) = tree.child(entry, K::TypeReference) else { return false };
        let ty = cx.sem.type_of_ref(t);
        let Some(fq) = ty::fq_of(&ty).map(str::to_string) else { return false };
        if !no_equals_but_any(cx, &fq) {
            return false;
        }
    }
    true
}
