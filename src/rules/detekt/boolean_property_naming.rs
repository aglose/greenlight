//! detekt `BooleanPropertyNaming` (naming).
//!
//! detekt source: detekt-rules-naming/src/main/kotlin/dev/detekt/rules/naming/BooleanPropertyNaming.kt
//! Default options: {"allowedPattern": "^(is|has|are)"}; off by default.
//!
//! A rule of the second pass. detekt visits every property and every constructor parameter that
//! is a `val` or `var`, and reports the ones whose type is `kotlin.Boolean` or `java.lang.Boolean`
//! (nullable or not: only the class is compared, type aliases are expanded) when the name has no
//! match of `allowedPattern` anywhere in it (`Regex.contains`), and the declaration is neither
//! `const` nor `override`. The report is at the name.
//!
//! The type is the declared type, else (a property) the type of the initializer, of the getter's
//! expression, or of the delegate's value (see [`property_type`]). The resolver says it only when
//! it knows the class for certain; so these stay silent, and are misses where detekt reports
//! them: a delegate other than the ones `property_type` reads, an initializer whose type the
//! resolver does not infer, and a platform type (a Java method's result), whose class detekt's
//! `isClassType` may not see.

use crate::classpath::Null;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::ty::Ty;
use crate::sem::{Local, Sem};

mod inference;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "BooleanPropertyNaming",
    origin: Origin::Detekt,
    set: "naming",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub struct Rule {
    text: String,
    pattern: Option<Regex>,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { text: String::new(), pattern: None };
        r.configure(&RuleConfig::empty());
        r
    }
}

fn unquote(n: &[u8]) -> &[u8] {
    if n.len() >= 2 && n[0] == b'`' && n[n.len() - 1] == b'`' {
        &n[1..n.len() - 1]
    } else {
        n
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.text = cfg.str("allowedPattern", "^(is|has|are)");
        self.pattern = match Regex::new(&self.text) {
            Ok(re) => Some(re),
            Err(e) => {
                cfg.invalid("allowedPattern", e);
                None
            }
        };
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Property, K::ValueParameter]
    }

    fn sem_node(&self, cx: &mut Sem, decl: u32, out: &mut Sink) {
        let Some(pattern) = &self.pattern else { return };
        let f = cx.f;
        if f.tree.k(decl) == K::ValueParameter && f.own_token(decl, T::Val).is_none() && f.own_token(decl, T::Var).is_none() {
            return;
        }
        let Some(name) = f.name(decl) else { return };
        let name = String::from_utf8_lossy(unquote(name)).into_owned();
        // Cheapest first: the type is only asked for a name the pattern does not allow.
        if f.has_modifier(decl, Soft::Const) || f.has_modifier(decl, Soft::Override) || pattern.contains_match(&name) {
            return;
        }
        let resolve = |s: &mut Sem| match property_type(s, decl) {
            Ty::Unknown if inference::inferred_boolean(s, decl) => crate::sem::ty::cls("kotlin.Boolean"),
            t => t,
        };
        let ty = match resolve(cx) {
            Ty::Unknown if has_unresolved_enclosing_super(cx, decl) => cx.with_unresolved_supers_ignored(resolve),
            t => t,
        };
        match ty {
            Ty::Class { fq, null: Null::NotNull | Null::Nullable, .. } if &*fq == "kotlin.Boolean" || &*fq == "java.lang.Boolean" => {}
            _ => return,
        }
        out.name(f, decl, format!("Boolean property name should match a {} pattern. Actual name is {}", self.text, name));
    }
}

fn has_unresolved_enclosing_super(cx: &mut Sem, decl: u32) -> bool {
    let ctx = cx.node_ctx(decl);
    ctx.classes.iter().any(|c| !cx.lin(c).complete)
}

/// A property's or constructor parameter's type, as far as it can be told for certain.
///
/// The resolver gives the declared type and the type of an initializer. Three more places where
/// the compiler finds a type are read here, only where the answer is the class of a value the
/// resolver already knows:
///
/// - the expression of a getter (`val x get() = a > b`);
/// - a delegate that is `lazy { … }` (the last expression of the lambda), or a Compose state
///   (`mutableStateOf(v)`, `derivedStateOf { v }`, each alone or inside `remember { … }` /
///   `rememberSaveable { … }`), whose value is the argument's type or the explicit type argument.
///   The call must resolve, every candidate, to the library function of that name;
/// - an initializer that is such a Compose state itself, whose class is `MutableState` or `State`
///   (see [`state_class`]), when the resolver could not tell.
pub(crate) fn property_type(cx: &mut Sem, decl: u32) -> Ty {
    let t = cx.local_type(Local::Var(decl));
    if !matches!(t, Ty::Unknown) {
        return t;
    }
    let f = cx.f;
    if f.tree.k(decl) != K::Property || psi::declared_type(f, decl).is_some() {
        return Ty::Unknown;
    }
    if let Some(delegate) = f.tree.child(decl, K::PropertyDelegate) {
        let Some(e) = f.tree.first_child(delegate) else { return Ty::Unknown };
        return delegate_value(cx, psi::deparenthesize(f, e));
    }
    if let Some(init) = psi::initializer(f, decl) {
        return match state_class(cx, psi::deparenthesize(f, init)) {
            Some(fq) => crate::sem::ty::cls(fq),
            None => Ty::Unknown,
        };
    }
    getter_expression(f, decl).map_or(Ty::Unknown, |e| cx.type_of(e))
}

fn getter_expression(f: &KtFile, decl: u32) -> Option<u32> {
    let getter = f.tree.children(decl).find(|&a| {
        if f.tree.k(a) != K::PropertyAccessor {
            return false;
        }
        let kw = match f.tree.child(a, K::ModifierList) {
            Some(list) => f.tree.tok_end[list as usize],
            None => f.tree.tok_start[a as usize],
        };
        f.tok(kw).soft() == Soft::Get && f.own_token(a, T::Eq).is_some()
    });
    getter.and_then(|a| psi::body_expression(f, a))
}

const COMPOSE: &str = "androidx.compose.runtime";
const COMPOSE_SAVEABLE: &str = "androidx.compose.runtime.saveable";

/// Whether `call` is `name(…)` and every function it can mean is the top-level `name` of one
/// of these packages.
fn is_library_call(cx: &mut Sem, call: u32, name: &str, packages: &[&str]) -> bool {
    let f = cx.f;
    if f.tree.k(call) != K::Call || psi::callee_name(f, call) != Some(name.as_bytes()) {
        return false;
    }
    match cx.call_cands(call) {
        Ok(cands) => !cands.is_empty() && cands.iter().all(|c| &*c.sig.name == name && !c.sig.member && c.sig.recv.is_none() && packages.contains(&&*c.sig.owner)),
        Err(_) => false,
    }
}

/// The last expression of a call's trailing lambda, when the lambda has no parameters and no
/// `return`.
fn lambda_result(f: &KtFile, call: u32) -> Option<u32> {
    let arg = f.tree.child(call, K::LambdaArgument)?;
    let lambda = f.tree.child(arg, K::Lambda)?;
    let lit = f.tree.child(lambda, K::FunctionLiteral)?;
    if f.tree.child(lit, K::ValueParameterList).is_some() {
        return None;
    }
    let block = f.tree.child(lit, K::Block)?;
    let last = psi::deparenthesize(f, f.tree.last_child(block)?);
    if !psi::is_expression(f.tree.k(last)) || matches!(f.tree.k(last), K::Return | K::Throw | K::Break | K::Continue | K::Try) {
        return None;
    }
    if f.tree.k(last) == K::When && !crate::sem::solve::when_has_else(f, last) {
        return None;
    }
    if f.tree.descendants(block).any(|d| f.tree.k(d) == K::Return) {
        return None;
    }
    Some(last)
}

/// The type of the value `by e` hands out, for the delegates read here.
fn delegate_value(cx: &mut Sem, e: u32) -> Ty {
    let f = cx.f;
    if is_library_call(cx, e, "lazy", &["kotlin"]) {
        return match lambda_result(f, e) {
            Some(r) => cx.type_of(r),
            None => Ty::Unknown,
        };
    }
    state_value(cx, e)
}

/// The `T` of a single-value Compose state call (`mutableStateOf(v)` or `rememberUpdatedState(v)`),
/// from its explicit type argument or its value argument (`param_name`).
fn state_value_arg(cx: &mut Sem, e: u32, param_name: &[u8]) -> Ty {
    let f = cx.f;
    if let Some(targs) = f.tree.child(e, K::TypeArgumentList) {
        let mut it = f.tree.children(targs);
        return match (it.next(), it.next()) {
            (Some(p), None) => match f.tree.child(p, K::TypeReference) {
                Some(t) if f.own_token(p, T::Mul).is_none() => cx.type_of_ref(t),
                _ => Ty::Unknown,
            },
            _ => Ty::Unknown,
        };
    }
    let Some(first) = psi::value_args(f, e).next() else { return Ty::Unknown };
    if f.own_token(first, T::Mul).is_some() || (psi::is_named_arg(f, first) && f.tree.child(first, K::ValueArgumentName).map(|n| f.text(n)) != Some(param_name)) {
        return Ty::Unknown;
    }
    match psi::arg_expression(f, first) {
        Some(a) => cx.type_of(a),
        None => Ty::Unknown,
    }
}

/// The `T` of an expression that is a Compose `State<T>`.
fn state_value(cx: &mut Sem, e: u32) -> Ty {
    let f = cx.f;
    let e = psi::deparenthesize(f, e);
    if is_library_call(cx, e, "mutableStateOf", &[COMPOSE]) {
        return state_value_arg(cx, e, b"value");
    }
    if is_library_call(cx, e, "rememberUpdatedState", &[COMPOSE]) {
        return state_value_arg(cx, e, b"newValue");
    }
    if is_library_call(cx, e, "derivedStateOf", &[COMPOSE]) && f.tree.child(e, K::TypeArgumentList).is_none() {
        return match lambda_result(f, e) {
            Some(r) => cx.type_of(r),
            None => Ty::Unknown,
        };
    }
    if is_library_call(cx, e, "remember", &[COMPOSE]) || is_library_call(cx, e, "rememberSaveable", &[COMPOSE_SAVEABLE]) {
        if f.tree.child(e, K::TypeArgumentList).is_some() {
            return Ty::Unknown;
        }
        return match lambda_result(f, e) {
            Some(r) => state_value(cx, r),
            None => Ty::Unknown,
        };
    }
    Ty::Unknown
}

/// The class of an expression that is a Compose state (`mutableStateOf(v)` is a `MutableState`,
/// `derivedStateOf { v }` a `State`), alone or inside `remember { … }` / `rememberSaveable { … }`.
pub(super) fn state_class(cx: &mut Sem, e: u32) -> Option<&'static str> {
    let f = cx.f;
    let e = psi::deparenthesize(f, e);
    if is_library_call(cx, e, "mutableStateOf", &[COMPOSE]) {
        return Some("androidx.compose.runtime.MutableState");
    }
    if is_library_call(cx, e, "derivedStateOf", &[COMPOSE]) || is_library_call(cx, e, "rememberUpdatedState", &[COMPOSE]) {
        return Some("androidx.compose.runtime.State");
    }
    if is_library_call(cx, e, "remember", &[COMPOSE]) || is_library_call(cx, e, "rememberSaveable", &[COMPOSE_SAVEABLE]) {
        if f.tree.child(e, K::TypeArgumentList).is_some() {
            return None;
        }
        let r = lambda_result(f, e)?;
        return state_class(cx, r);
    }
    None
}

#[cfg(test)]
mod tests {
    use crate::config::Config;
    use crate::engine::Engine;
    use std::path::Path;

    /// `allowedPattern` other than the default, over the rule's fixture: `config-need.yml` beside
    /// the real tool's `expected-need.xml`. (The fixture test of every type rule runs the default
    /// options.) Needs `GREENLIGHT_TEST_CLASSPATH`, as that test does.
    #[test]
    fn allowed_pattern_never_over_reports() {
        let Some(classpath) = crate::test_support::classpath_file("boolean_property_naming::allowed_pattern_never_over_reports") else { return };
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/types/BooleanPropertyNaming");
        let mut cfg = Config::new(dir.clone());
        cfg.only = vec!["BooleanPropertyNaming".to_string()];
        cfg.lint_enabled = false;
        cfg.detekt = crate::yaml::parse(&std::fs::read_to_string(dir.join("config-need.yml")).unwrap());
        cfg.detekt_defaults = false;
        cfg.read_classpath_file(Path::new(&classpath));
        let expected = crate::oracle::read_detekt(&dir.join("expected-need.xml"), &dir).unwrap();
        let engine = Engine::new(cfg);
        let run = engine.run();
        let table = crate::oracle::compare(&run, &expected, &|_| true, false);
        let p = &table["BooleanPropertyNaming"];
        assert!(p.both > 0 && p.extra == 0 && p.same_col == p.both && p.same_msg == p.both && p.missed <= 1, "both {} missed {} extra {} {:?}", p.both, p.missed, p.extra, p.extra_examples);
    }

    fn run_on_files(test_name: &str, files: &[(&str, &str)]) -> Option<Vec<(String, u32, u32, String)>> {
        let classpath = crate::test_support::classpath_file(test_name)?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("greenlight-bpn-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (rel, body) in files {
            let p = dir.join(rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&p, body).unwrap();
        }
        let mut cfg = Config::new(dir.clone());
        cfg.only = vec!["BooleanPropertyNaming".to_string()];
        cfg.lint_enabled = false;
        cfg.detekt = crate::yaml::parse("naming:\n  BooleanPropertyNaming:\n    active: true\n");
        cfg.detekt_defaults = false;
        cfg.read_classpath_file(Path::new(&classpath));
        let run = Engine::new(cfg).run();
        let _ = std::fs::remove_dir_all(&dir);
        let files = run.files;
        let mut out: Vec<(String, u32, u32, String)> = run
            .findings
            .into_iter()
            .map(|f| (files[f.file as usize].rel.clone(), f.line, f.col, f.msg))
            .collect();
        out.sort();
        Some(out)
    }

    fn msg(name: &str) -> String {
        format!("Boolean property name should match a ^(is|has|are) pattern. Actual name is {name}")
    }

    #[test]
    fn explicit_booleans_with_unresolved_supertype_and_lazy_conditionals() {
        let example = "\
package sample

class Child(val visible: Boolean) : Base() {
    val finished: Boolean = false
    val complete: kotlin.Boolean = false
    var running: Boolean? = null
    val changed = true
}

class Plain(val isReady: Boolean) {
    val cached by lazy { true }
    val loaded by lazy { if (isReady) true else false }
    val selected by lazy { when { isReady -> false; else -> true } }
    val label by lazy { if (isReady) \"one\" else \"two\" }
}
";
        let expected = vec![
            ("src/main/kotlin/Example.kt".to_string(), 3, 17, msg("visible")),
            ("src/main/kotlin/Example.kt".to_string(), 4, 9, msg("finished")),
            ("src/main/kotlin/Example.kt".to_string(), 5, 9, msg("complete")),
            ("src/main/kotlin/Example.kt".to_string(), 6, 9, msg("running")),
            ("src/main/kotlin/Example.kt".to_string(), 7, 9, msg("changed")),
            ("src/main/kotlin/Example.kt".to_string(), 11, 9, msg("cached")),
            ("src/main/kotlin/Example.kt".to_string(), 12, 9, msg("loaded")),
            ("src/main/kotlin/Example.kt".to_string(), 13, 9, msg("selected")),
        ];

        let Some(without_base) = run_on_files(
            "boolean_property_naming::explicit_booleans_with_unresolved_supertype_and_lazy_conditionals::absent",
            &[("src/main/kotlin/Example.kt", example)],
        ) else {
            return;
        };
        assert_eq!(without_base, expected);

        let Some(with_base) = run_on_files(
            "boolean_property_naming::explicit_booleans_with_unresolved_supertype_and_lazy_conditionals::present",
            &[
                ("src/main/kotlin/Example.kt", example),
                ("src/main/kotlin/Base.kt", "package sample\nopen class Base\n"),
            ],
        ) else {
            return;
        };
        assert_eq!(with_base, expected);
    }

    #[test]
    fn explicit_booleans_with_unresolved_supertype_respect_shadows() {
        let src = "\
package sample

class OwnShadow(val ctorShadow: Boolean) : MissingBase() {
    class Boolean
    val bodyShadow: Boolean = Boolean()
    val fqOk: kotlin.Boolean = false
    val javaOk: java.lang.Boolean? = null
}

class CompanionShadow(val ctorShadow: Boolean) : MissingBase() {
    companion object {
        class Boolean
    }
    val bodyShadow: Boolean = Boolean()
}

class OuterShadow {
    class Boolean
    inner class Inner(val ctorShadow: Boolean) : MissingBase() {
        val bodyShadow: Boolean = Boolean()
    }
}

open class KnownBase {
    class Boolean
}

class MixedSuper(val ctorShadow: Boolean) : KnownBase(), MissingInterface {
    val bodyShadow: Boolean = Boolean()
}

class TypeParamShadow<Boolean>(val ctorShadow: Boolean) : MissingBase() {
    val bodyShadow: Boolean? = null
}

class KotlinPkgShadow : MissingBase() {
    class kotlin {
        class Boolean
    }
    val fqShadow: kotlin.Boolean = kotlin.Boolean()
}

class VarargCtor(vararg val many: Boolean) : MissingBase()

fun localShadow() {
    class Boolean
    class Local(val ctorShadow: Boolean) : MissingBase() {
        val bodyShadow: Boolean = Boolean()
    }
}
";
        let same_pkg_shadow = "\
package shadowed

class Boolean

class Child(val ctorShadow: Boolean) : MissingBase() {
    val bodyShadow: Boolean = Boolean()
    val fqOk: kotlin.Boolean = false
}
";
        let typealias_shadow = "\
package aliased

typealias Boolean = Int

class Child(val ctorShadow: Boolean) : MissingBase() {
    val bodyShadow: Boolean = 0
    val fqOk: kotlin.Boolean = false
}
";
        let import_shadow = "\
package imported

import other.Boolean

class Child(val ctorShadow: Boolean) : MissingBase() {
    val bodyShadow: Boolean = Boolean()
    val fqOk: kotlin.Boolean = false
}
";
        let import_alias_shadow = "\
package importaliased

import other.Flag as Boolean

class Child(val ctorShadow: Boolean) : MissingBase() {
    val bodyShadow: Boolean = Boolean()
    val fqOk: kotlin.Boolean = false
}
";
        let Some(got) = run_on_files(
            "boolean_property_naming::explicit_booleans_with_unresolved_supertype_respect_shadows",
            &[
                ("Sample.kt", src),
                ("Shadowed.kt", same_pkg_shadow),
                ("Aliased.kt", typealias_shadow),
                ("Imported.kt", import_shadow),
                ("ImportAliased.kt", import_alias_shadow),
            ],
        ) else {
            return;
        };
        assert_eq!(
            got,
            vec![
                ("Aliased.kt".to_string(), 7, 9, msg("fqOk")),
                ("ImportAliased.kt".to_string(), 7, 9, msg("fqOk")),
                ("Imported.kt".to_string(), 7, 9, msg("fqOk")),
                ("Sample.kt".to_string(), 6, 9, msg("fqOk")),
                ("Sample.kt".to_string(), 7, 9, msg("javaOk")),
                ("Shadowed.kt".to_string(), 7, 9, msg("fqOk")),
            ]
        );
    }

    #[test]
    fn lazy_conditional_controls() {
        let src = "\
package sample

class Controls(val isReady: Boolean, val count: Int) {
    val nullableIf by lazy { if (isReady) true else null }
    val nullableWhen by lazy { when (count) { 1 -> true; else -> null } }
    val parensIf by lazy { (if (isReady) true else false) }
    val modeLazy by lazy(LazyThreadSafetyMode.NONE) { if (isReady) true else false }
    val mixedIf by lazy { if (isReady) true else \"two\" }
    val mixedWhen by lazy { when { isReady -> true; else -> 1 } }
    val ifNoElse by lazy { if (isReady) true }
    val whenNoElse by lazy { when (count) { 1 -> true } }
    val earlyReturn by lazy { if (isReady) return@lazy \"no\"; true }
}
";
        let Some(got) = run_on_files(
            "boolean_property_naming::lazy_conditional_controls",
            &[("Controls.kt", src)],
        ) else {
            return;
        };
        assert_eq!(
            got,
            vec![
                ("Controls.kt".to_string(), 4, 9, msg("nullableIf")),
                ("Controls.kt".to_string(), 5, 9, msg("nullableWhen")),
                ("Controls.kt".to_string(), 6, 9, msg("parensIf")),
                ("Controls.kt".to_string(), 7, 9, msg("modeLazy")),
            ]
        );
    }

    #[test]
    fn remember_updated_state_and_inferred_booleans_with_unresolved_base() {
        let compose_stub = "\
package androidx.compose.runtime

annotation class Composable
interface State<out T> { val value: T }
interface MutableState<T> : State<T> { override var value: T }
fun <T> mutableStateOf(value: T): MutableState<T> = TODO()
@Composable fun <T> rememberUpdatedState(newValue: T): State<T> = TODO()
operator fun <T> State<T>.getValue(thisObj: Any?, property: Any?): T = value
operator fun <T> MutableState<T>.setValue(thisObj: Any?, property: Any?, value: T) {}
";
        let example = "\
package sample

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue

@Composable
fun draw(isActive: Boolean) {
    val recent by rememberUpdatedState(isActive)
    val isValid by rememberUpdatedState(isActive)
    val label by rememberUpdatedState(\"ok\")
    val holder = rememberUpdatedState(isActive)
}

interface Source {
    fun query(): Boolean
}

enum class Mode { ON, OFF }

class Item(val source: Source, val mode: Mode, val hint: Boolean?) : Base() {
    var toggled by mutableStateOf(false)
    val direct = source.query()
    val inverted = source.query().not()
    val deferred by lazy { source.query() }
    val fallback = hint ?: source.query()
    val optional = hint ?: false
    val choice = when (mode) {
        Mode.ON -> true
        Mode.OFF -> source.query()
    }
    val conditional = if (hint == null) source.query() else false
    val selected = when (mode) {
        Mode.ON -> true
        else -> false
    }
    val isFine = true
    val title = \"name\"
}
";
        let expected = vec![
            ("src/main/kotlin/Example.kt".to_string(), 11, 9, msg("recent")),
            ("src/main/kotlin/Example.kt".to_string(), 23, 52, msg("hint")),
            ("src/main/kotlin/Example.kt".to_string(), 24, 9, msg("toggled")),
            ("src/main/kotlin/Example.kt".to_string(), 25, 9, msg("direct")),
            ("src/main/kotlin/Example.kt".to_string(), 26, 9, msg("inverted")),
            ("src/main/kotlin/Example.kt".to_string(), 27, 9, msg("deferred")),
            ("src/main/kotlin/Example.kt".to_string(), 28, 9, msg("fallback")),
            ("src/main/kotlin/Example.kt".to_string(), 29, 9, msg("optional")),
            ("src/main/kotlin/Example.kt".to_string(), 30, 9, msg("choice")),
            ("src/main/kotlin/Example.kt".to_string(), 34, 9, msg("conditional")),
            ("src/main/kotlin/Example.kt".to_string(), 35, 9, msg("selected")),
        ];

        let Some(without_base) = run_on_files(
            "boolean_property_naming::remember_updated_state_and_inferred_booleans_with_unresolved_base::absent",
            &[
                ("src/main/kotlin/ComposeStub.kt", compose_stub),
                ("src/main/kotlin/Example.kt", example),
            ],
        ) else {
            return;
        };
        assert_eq!(without_base, expected);

        let Some(with_base) = run_on_files(
            "boolean_property_naming::remember_updated_state_and_inferred_booleans_with_unresolved_base::present",
            &[
                ("src/main/kotlin/ComposeStub.kt", compose_stub),
                ("src/main/kotlin/Example.kt", example),
                ("src/main/kotlin/Base.kt", "package sample\nopen class Base\n"),
            ],
        ) else {
            return;
        };
        assert_eq!(with_base, expected);
    }

    #[test]
    fn remember_updated_state_and_unresolved_base_controls() {
        let compose_stub = "\
package androidx.compose.runtime

annotation class Composable
interface State<out T> { val value: T }
interface MutableState<T> : State<T> { override var value: T }
fun <T> mutableStateOf(value: T): MutableState<T> = TODO()
@Composable fun <T> rememberUpdatedState(newValue: T): State<T> = TODO()
operator fun <T> State<T>.getValue(thisObj: Any?, property: Any?): T = value
operator fun <T> MutableState<T>.setValue(thisObj: Any?, property: Any?, value: T) {}
";
        let custom_pkg = "\
package custom

class Box(val v: String)
operator fun Box.getValue(thisObj: Any?, property: Any?): String = v
fun rememberUpdatedState(newValue: Boolean): Box = Box(\"no\")
";
        let controls = "\
package sample

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberUpdatedState

@Composable
fun composeControls(isActive: Boolean) {
    val named by rememberUpdatedState(newValue = isActive)
    val explicit by rememberUpdatedState<Boolean?>(null)
    val wrongNamed by rememberUpdatedState(other = isActive)
}

fun unrelatedControl(isActive: Boolean) {
    val fake by custom.rememberUpdatedState(isActive)
}

interface Source {
    fun query(): Boolean
}

class MyDelegate {
    operator fun getValue(thisObj: Any?, property: Any?): String = \"x\"
}

class ShadowedMembers(val source: Source) : MissingBase() {
    interface Source {
        fun query(): Int
    }
    fun mutableStateOf(value: Boolean): MyDelegate = MyDelegate()
    fun lazy(block: () -> Boolean): MyDelegate = MyDelegate()
    val ownMutable by mutableStateOf(true)
    val ownLazy by lazy { true }
    val ownSource = source.query()
    val missingCall = unknownBaseMethod()
    val missingProp = unknownBaseProp
}
";
        let Some(got) = run_on_files(
            "boolean_property_naming::remember_updated_state_and_unresolved_base_controls",
            &[
                ("ComposeStub.kt", compose_stub),
                ("Custom.kt", custom_pkg),
                ("Controls.kt", controls),
            ],
        ) else {
            return;
        };
        assert_eq!(
            got,
            vec![
                ("Controls.kt".to_string(), 10, 9, msg("named")),
                ("Controls.kt".to_string(), 11, 9, msg("explicit")),
            ]
        );
    }

    // Expected locations and messages from detekt full analysis with the absent imports unresolved.
    #[test]
    fn missing_imports_in_branches_and_inferred_calls() {
        let example = r#"package sample

import absent.lib.decide
import absent.lib.Choice
import absent.lib.Unknown

class Test(val obj: Unknown, val isSet: Boolean?, val text: String?) {
    val missing = obj.call()
    val fallback = obj.call() ?: false
    val fallback2 = isSet ?: obj.call()
    val mixed = text ?: false
    val definite = if (true) true else obj.call()
    val common = when (1) { 0 -> true; 1 -> false; else -> obj.decide() }
    val other = when(1) { 0 -> obj?.field?.decide() ?: false; else -> null }
    val selected = if (true) obj.call() else { val result = obj.call(); result }
    val neg = if (true) "text" else obj.call()
}

class Api : Unknown() {
    fun check(v: Choice) = when (v) {
        is Foo -> evaluate(v)
        is Bar -> evaluate(v)
        else -> false
    }
    private fun evaluate(v: Foo): Boolean = false
    private fun evaluate(v: Bar): Boolean = true
}

class Other(val api: Api) : Unknown() {
    val ready = api.check(Choice.FIRST)
    val loaded by lazy { api.check(Choice.SECOND) }
}
"#;
        let Some(got) = run_on_files(
            "boolean_property_naming::missing_imports_in_branches_and_inferred_calls",
            &[("Example.kt", example)],
        ) else {
            return;
        };
        assert_eq!(
            got,
            vec![
                ("Example.kt".to_string(), 9, 9, msg("fallback")),
                ("Example.kt".to_string(), 10, 9, msg("fallback2")),
                ("Example.kt".to_string(), 12, 9, msg("definite")),
                ("Example.kt".to_string(), 13, 9, msg("common")),
                ("Example.kt".to_string(), 14, 9, msg("other")),
                ("Example.kt".to_string(), 30, 9, msg("ready")),
                ("Example.kt".to_string(), 31, 9, msg("loaded")),
            ]
        );
    }

    #[test]
    fn generic_conversion_and_local_branch_result() {
        let store = r#"package sample

import unknown.Key
import unknown.Parent
import unknown.Remote

class Cache : Parent {
    override fun read(key: Key) = decode(key.defaultValue) { it.toBoolean() }
    private fun <T> decode(default: T, convert: (String) -> T): T = default
}

class Container<out T>(val content: T?)

class Client(private val cache: Cache, private val remote: Remote?) {
    fun consume(value: Any?) = Unit
    fun fetch(key: Key): Container<Boolean> {
        val store = this.remote
        val answer = if (store == null) {
            cache.read(key)
        } else {
            val result = store.read(key)
            consume(result)
            result
        }
        return Container(answer)
    }
}
"#;
        let Some(got) = run_on_files(
            "boolean_property_naming::generic_conversion_and_local_branch_result",
            &[("Store.kt", store)],
        ) else {
            return;
        };
        assert_eq!(
            got,
            vec![
                ("Store.kt".to_string(), 18, 13, msg("answer")),
            ]
        );
    }

    #[test]
    fn inferred_map_values_across_files() {
        let catalog = r#"package sample

class Catalog(csv: String) {
    val flags = csv.split(",").map { entry -> Pair(entry, true) }.toMap()
    val labels = csv.split(",").map { entry -> Pair(entry, "x") }.toMap()
}
"#;
        let selection = r#"package sample

class Selection(catalog: Catalog) {
    val picked = catalog.flags["first"]
    val label = catalog.labels["first"]
    val mixed = catalog.labels["first"] ?: false
}
"#;
        let Some(got) = run_on_files(
            "boolean_property_naming::inferred_map_values_across_files",
            &[("Catalog.kt", catalog), ("Selection.kt", selection)],
        ) else {
            return;
        };
        assert_eq!(
            got,
            vec![
                ("Selection.kt".to_string(), 4, 9, msg("picked")),
            ]
        );
    }

    #[test]
    fn imported_extensions_and_composition_locals() {
        let runtime = r#"package androidx.compose.runtime

class ProvidableCompositionLocal<T>(val current: T)
"#;
        let library = r#"package library

import androidx.compose.runtime.ProvidableCompositionLocal
import absent.lib.Item

val LocalFlag: ProvidableCompositionLocal<Boolean?> = ProvidableCompositionLocal(null)
val LocalText: ProvidableCompositionLocal<String?> = ProvidableCompositionLocal(null)
val Item.marked: Boolean? get() = false
"#;
        let screen = r#"package sample

import library.LocalFlag
import library.LocalText
import library.marked
import absent.lib.Item

fun render(item: Item) {
    missingScope {
        val chosen = LocalFlag.current ?: true
        val caption = LocalText.current ?: false
    }
    val selected = item.marked ?: return
}

class Text(val current: String)
fun renderText(LocalFlag: Text) {
    val title = LocalFlag.current
}

class Different(val marked: String?)
fun other(a: Different, b: String, c: OtherType) {
    val different = a.marked
    val wrong = b.marked
    val unresolved = c.marked
    val other = nonexistent.marked
}

class Conflicting {
    fun read(s: String): String = s
    fun read(n: Int): Boolean = true
}
fun conflict(c: Conflicting) {
    val ambiguous = c.read(missing)
}
"#;
        let Some(got) = run_on_files(
            "boolean_property_naming::imported_extensions_and_composition_locals",
            &[("Runtime.kt", runtime), ("Library.kt", library), ("Screen.kt", screen)],
        ) else {
            return;
        };
        assert_eq!(
            got,
            vec![
                ("Library.kt".to_string(), 8, 10, msg("marked")),
                ("Screen.kt".to_string(), 10, 13, msg("chosen")),
                ("Screen.kt".to_string(), 13, 9, msg("selected")),
                ("Screen.kt".to_string(), 24, 9, msg("wrong")),
                ("Screen.kt".to_string(), 25, 9, msg("unresolved")),
                ("Screen.kt".to_string(), 26, 9, msg("other")),
            ]
        );
    }
}
