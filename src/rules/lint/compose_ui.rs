//! Androidx compose ui lint, ui-graphics lint, ui-text lint and ui-test-manifest lint: the checks
//! that ship inside those libraries' AARs (`UiIssueRegistry`, `UiGraphicsIssueRegistry`,
//! `UiTextIssueRegistry`, `TestManifestIssueRegistry`), as shipped in compose ui 1.13.0.
//!
//! Source: https://github.com/androidx/androidx/tree/androidx-main/compose/ui/ui-lint/src/main/java/androidx/compose/ui/lint
//! (and `ui-graphics-lint`, `ui-text-lint`, `ui-test-manifest-lint`); checked against the 1.13.0
//! `lint.jar`s, which are the oracle of every fixture here (`lint-args` beside each).
//! Issues ported: ModifierParameter, ModifierFactoryExtensionFunction,
//! ModifierNodeInspectableProperties, LocalContextConfigurationRead, LocalContextResourcesRead,
//! LocalContextGetResourceValueCall, ReturnFromAwaitPointerEventScope,
//! SuspiciousCompositionLocalModifierRead, NonObservableLocale, MissingColorAlphaChannel,
//! InvalidColorHexValue, InvalidLanguageTagDelimiter, TestManifestGradleConfiguration.
//!
//! Kotlin only. lint resolves calls and types; greenlight goes by the names written and the file's
//! imports (`refers_to`), or fully qualified names. Where lint's answer depends on a type the
//! source does not spell out, greenlight reports nothing (a miss, never a guess); each issue's notes
//! say which branches those are.

use super::composable::{callee_is_composable, has_composable_annotation, in_composition, COMPOSABLE};
use super::compose_runtime::{shadowed, times};
use super::gradle_library::{self, LintJar};
use super::types::Typed;
use crate::classpath::{self as cp, CallableKind};
use crate::kotlin::{KtFile, KtWorkspace};
use crate::rules::lint::chrome_os_source::{resolve_local, type_name};
use crate::rules::prelude::*;
use crate::sem::infer::{Qual, Val};
use crate::sem::ty::{self, Null, Ty};
use crate::sem::{Sig, SigKind};
use crate::xml::XmlDoc;
use std::collections::HashSet;

pub const IMPLEMENTED: bool = true;

pub static MODIFIER_PARAMETER: RuleMeta = RuleMeta {
    id: "ModifierParameter",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static MODIFIER_FACTORY_EXTENSION_FUNCTION: RuleMeta = RuleMeta {
    id: "ModifierFactoryExtensionFunction",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static MODIFIER_FACTORY_RETURN_TYPE: RuleMeta = RuleMeta {
    id: "ModifierFactoryReturnType",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static MODIFIER_FACTORY_UNREFERENCED_RECEIVER: RuleMeta = RuleMeta {
    id: "ModifierFactoryUnreferencedReceiver",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static UNNECESSARY_COMPOSED_MODIFIER: RuleMeta = RuleMeta {
    id: "UnnecessaryComposedModifier",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static MULTIPLE_AWAIT_POINTER_EVENT_SCOPES: RuleMeta = RuleMeta {
    id: "MultipleAwaitPointerEventScopes",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static SUSPICIOUS_MODIFIER_THEN: RuleMeta = RuleMeta {
    id: "SuspiciousModifierThen",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static CONFIGURATION_SCREEN_WIDTH_HEIGHT: RuleMeta = RuleMeta {
    id: "ConfigurationScreenWidthHeight",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static MODIFIER_NODE_INSPECTABLE_PROPERTIES: RuleMeta = RuleMeta {
    id: "ModifierNodeInspectableProperties",
    origin: Origin::Lint,
    set: "Productivity",
    default_active: true,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static LOCAL_CONTEXT_CONFIGURATION_READ: RuleMeta = RuleMeta {
    id: "LocalContextConfigurationRead",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static LOCAL_CONTEXT_GET_RESOURCE_VALUE_CALL: RuleMeta = RuleMeta {
    id: "LocalContextGetResourceValueCall",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static LOCAL_CONTEXT_RESOURCES_READ: RuleMeta = RuleMeta {
    id: "LocalContextResourcesRead",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static RETURN_FROM_AWAIT_POINTER_EVENT_SCOPE: RuleMeta = RuleMeta {
    id: "ReturnFromAwaitPointerEventScope",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static SUSPICIOUS_COMPOSITION_LOCAL_MODIFIER_READ: RuleMeta = RuleMeta {
    id: "SuspiciousCompositionLocalModifierRead",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

/// `UiGraphicsIssueRegistry`.
pub static MISSING_COLOR_ALPHA_CHANNEL: RuleMeta = RuleMeta {
    id: "MissingColorAlphaChannel",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static INVALID_COLOR_HEX_VALUE: RuleMeta = RuleMeta {
    id: "InvalidColorHexValue",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

/// `UiTextIssueRegistry`.
pub static INVALID_LANGUAGE_TAG_DELIMITER: RuleMeta = RuleMeta {
    id: "InvalidLanguageTagDelimiter",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static TEST_MANIFEST_GRADLE_CONFIGURATION: RuleMeta = RuleMeta {
    id: "TestManifestGradleConfiguration",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static NON_OBSERVABLE_LOCALE: RuleMeta = RuleMeta {
    id: "NonObservableLocale",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &MODIFIER_PARAMETER,
    &MODIFIER_FACTORY_EXTENSION_FUNCTION,
    &MODIFIER_FACTORY_RETURN_TYPE,
    &MODIFIER_FACTORY_UNREFERENCED_RECEIVER,
    &UNNECESSARY_COMPOSED_MODIFIER,
    &MULTIPLE_AWAIT_POINTER_EVENT_SCOPES,
    &SUSPICIOUS_MODIFIER_THEN,
    &CONFIGURATION_SCREEN_WIDTH_HEIGHT,
    &MODIFIER_NODE_INSPECTABLE_PROPERTIES,
    &LOCAL_CONTEXT_CONFIGURATION_READ,
    &LOCAL_CONTEXT_GET_RESOURCE_VALUE_CALL,
    &LOCAL_CONTEXT_RESOURCES_READ,
    &RETURN_FROM_AWAIT_POINTER_EVENT_SCOPE,
    &SUSPICIOUS_COMPOSITION_LOCAL_MODIFIER_READ,
    &NON_OBSERVABLE_LOCALE,
    &MISSING_COLOR_ALPHA_CHANNEL,
    &INVALID_COLOR_HEX_VALUE,
    &INVALID_LANGUAGE_TAG_DELIMITER,
    &TEST_MANIFEST_GRADLE_CONFIGURATION,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const MODIFIER: &str = "androidx.compose.ui.Modifier";
const PARENT_DATA_MODIFIER: &str = "androidx.compose.ui.layout.ParentDataModifier";
const MODIFIER_NODE_ELEMENT: &str = "androidx.compose.ui.node.ModifierNodeElement";
const INSPECTOR_INFO: &str = "androidx.compose.ui.platform.InspectorInfo";
const CONFIGURATION: &str = "android.content.res.Configuration";
const POINTER_PKG: &str = "androidx.compose.ui.input.pointer";

/// Facts for `ConfigurationScreenWidthHeight` (filtered by merged Wear manifest in `finish`).
const FACT_CONFIG_SCREEN_DIM: u16 = 1;
const FACT_WEAR_MANIFEST: u16 = 2;
/// A build script's statement with ui-test-manifest in a configuration other than a debug one.
const FACT_TEST_MANIFEST: u16 = 3;
/// `gradle_library::record_declarations`, in a script with such a statement.
const FACT_DECLARATION: u16 = 4;

static TEST_MANIFEST_JAR: LintJar = LintJar { artifacts: &["androidx.compose.ui:ui-test-manifest"], since: (1, 2, 0), by_platform: true, through: None };

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Fun, K::Property, K::Class, K::ObjectDeclaration, K::Call]
    }

    fn wants_kt_file(&self) -> bool {
        true
    }

    fn kt_file(&self, f: &KtFile, out: &mut Sink) {
        local_context_reads(f, out);
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        match f.tree.k(n) {
            K::Fun => {
                // lint visits `UMethod`s: local and anonymous functions are lambdas in UAST.
                if is_local(f, n) || f.name_node(n).is_none() {
                    return;
                }
                modifier_parameter(f, n, out);
                modifier_factory_function(f, n, out);
            }
            K::Property => modifier_factory_property(f, n, out),
            K::Call => match callee_name(f, n) {
                Some(b"awaitPointerEventScope") => return_from_await(f, n, out),
                Some(b"currentValueOf") => composition_local_read(f, n, out),
                Some(b"Color") => color(f, n, out),
                Some(b"Locale" | b"LocaleList") => language_tag(f, n, out),
                Some(b"getDefault" | b"getAdjustedDefault") => non_observable_locale(f, n, out),
                _ => {}
            },
            _ => inspectable_properties(f, n, out),
        }
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Fun, K::Property, K::Call, K::DotQualified, K::SafeQualified]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        match cx.f.tree.k(n) {
            K::Fun => {
                if !is_local(cx.f, n) && cx.f.name_node(n).is_some() {
                    modifier_declaration_fun_sem(cx, n, out);
                }
            }
            K::Property => modifier_declaration_prop_sem(cx, n, out),
            K::Call => match callee_name(cx.f, n) {
                Some(b"composed") if out.is_enabled(&UNNECESSARY_COMPOSED_MODIFIER) => {
                    unnecessary_composed(cx, n, out);
                }
                Some(b"awaitPointerEventScope") if out.is_enabled(&MULTIPLE_AWAIT_POINTER_EVENT_SCOPES) => {
                    multiple_await_pointer_event_scopes(cx, n, out);
                }
                Some(b"then") if out.is_enabled(&SUSPICIOUS_MODIFIER_THEN) => {
                    suspicious_modifier_then(cx, n, out);
                }
                _ => {}
            },
            K::DotQualified | K::SafeQualified if out.is_enabled(&CONFIGURATION_SCREEN_WIDTH_HEIGHT) => {
                configuration_screen_width_height(cx, n, out);
            }
            _ => {}
        }
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        if f.kind == XmlKind::Manifest && manifest_has_wear_feature(f) {
            out.fact(FACT_WEAR_MANIFEST, u32::MAX, 0, b"", b"", b"", 0);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        finish_configuration_screen_width_height(p, out);
        finish_test_manifest_dependencies(p, out);
    }

    fn gradle_kinds(&self) -> &'static [K] {
        &[K::File]
    }

    fn gradle_node(&self, f: &KtFile, _n: u32, out: &mut Sink) {
        if out.is_enabled(&TEST_MANIFEST_GRADLE_CONFIGURATION) {
            test_manifest_dependencies(f, out);
        }
    }
}

// --- TestManifestGradleConfiguration ------------------------------------------------------------

/// ui-test-manifest's `GradleDebugConfigurationDetector` (`checkDslPropertyAssignment`), over a
/// build script. It reports where lint has loaded the library's `lint.jar` (`gradle_library`).
fn test_manifest_dependencies(f: &KtFile, out: &mut Sink) {
    let mut any = false;
    for (n, property) in gradle_library::properties_starting_with(f, b"androidx.compose.ui:ui-test-manifest") {
        if needs_debug_implementation(&property.names.name) {
            out.fact(FACT_TEST_MANIFEST, n, f.span(n).0, b"", b"", b"", 0);
            any = true;
        }
    }
    if any {
        gradle_library::record_declarations(f, FACT_DECLARATION, out);
    }
}

/// Whether a configuration of this name is one the check knows and not a `debugImplementation`:
/// `releaseImplementation` and other build types' are none it knows.
fn needs_debug_implementation(configuration: &[u8]) -> bool {
    const SUPPORTED: &[&str] = &["implementation", "api", "compileonly", "runtimeonly", "annotationprocessor", "lintchecks", "lintpublish"];
    let name = String::from_utf8_lossy(configuration).to_lowercase();
    SUPPORTED.iter().any(|s| name.contains(s))
        && !name.contains("debugimplementation")
        && (["android", "test"].iter().chain(SUPPORTED).any(|s| name.starts_with(s)))
}

fn finish_test_manifest_dependencies(p: &Project, out: &mut ProjectSink) {
    for of_script in p.own(FACT_TEST_MANIFEST).chunk_by(|a, b| a.file == b.file) {
        let script = of_script[0].file;
        if gradle_library::analysed(p, script) && gradle_library::loaded(p, script, &TEST_MANIFEST_JAR, FACT_DECLARATION) {
            for d in of_script {
                out.report(&TEST_MANIFEST_GRADLE_CONFIGURATION, d, "Please use debugImplementation.");
            }
        }
    }
}

// --- types as written --------------------------------------------------------------------------

/// Whether a written type (a `TypeReference`, nullable or not) names this class: fully qualified,
/// or by a simple name the file's imports (or package) make that class.
fn type_is(f: &KtFile, typeref: u32, fq: &str) -> bool {
    let Some(name) = type_name(f, typeref) else { return false };
    name_is_type(f, name, fq)
}

fn name_is_type(f: &KtFile, name: &[u8], fq: &str) -> bool {
    if name.contains(&b'.') {
        name == fq.as_bytes()
    } else {
        refers_to_type(f, name, fq)
    }
}

/// `PsiMethod.isComposable`: annotated `@androidx.compose.runtime.Composable`.
fn is_composable(f: &KtFile, decl: u32) -> bool {
    f.annotations(decl).any(|a| {
        let Some(t) = f.tree.child(a, K::TypeReference) else { return false };
        // An annotation's type arguments, if any, are not part of its name.
        type_is(f, t, COMPOSABLE)
    })
}

// --- ModifierParameterDetector -----------------------------------------------------------------

/// `ModifierParameterDetector`: the first parameter of a `@Composable` function returning `Unit`
/// whose type is a `Modifier`.
///
/// lint takes the first parameter whose type *inherits from* `Modifier`; greenlight knows a
/// parameter's type is a `Modifier` when it is written `Modifier` (or `Modifier?`). A parameter
/// before it whose type could be a subtype (`Modifier.Element`, `LayoutModifier`, an alias or a
/// class of this file that could be one, a bounded type parameter: see `may_be_modifier`) would
/// be the one lint looks at, so then nothing is reported (a miss, where lint reports about that
/// parameter). The return type is `Unit` when declared so or when the body is a block without a
/// declared type; an expression body without a declared type needs inference (left out).
fn modifier_parameter(f: &KtFile, fun: u32, out: &mut Sink) {
    if !returns_unit(f, fun) || !is_composable(f, fun) || is_absent_expect(f, fun) {
        return;
    }
    let params = uast_params(f, fun);
    // A `vararg` parameter's type is an array.
    let Some((index, param)) = params
        .iter()
        .copied()
        .enumerate()
        .find(|&(_, p)| !f.has_modifier(p, Soft::Vararg) && declared_type(f, p).is_some_and(|t| type_is(f, t, MODIFIER)))
    else {
        return;
    };
    let Some(name_node) = f.name_node(param) else { return };
    // "should have a type of Modifier": never, as only a parameter written `Modifier` is taken
    // (`Modifier?` is the same class to lint).
    let [name, default, order] = modifier_parameter_faults(f, &params, index, b"Modifier");
    let messages = [
        name.then_some("Modifier parameter should be named modifier"),
        default.then_some("Optional Modifier parameter should have a default value of `Modifier`"),
        order.then_some("Modifier parameter should be the first optional parameter"),
    ];
    if messages.iter().all(Option::is_none) {
        return;
    }
    if params[..index].iter().any(|&p| !f.has_modifier(p, Soft::Vararg) && declared_type(f, p).is_some_and(|t| may_be_modifier(f, fun, t))) {
        return;
    }
    let at = f.span(name_node).0;
    // A `@JvmStatic` member of a companion is two methods to lint, and each is reported.
    let times = f.tree.child(fun, K::ModifierList).map_or(1, |l| times(f, fun, l));
    for msg in messages.into_iter().flatten() {
        for _ in 0..times {
            out.report(&MODIFIER_PARAMETER, param, at, msg);
        }
    }
}

/// Whether a declaration is an `expect` one that UAST does not have: what an `expect` class or
/// object declares, a property, and a function of a file without a facade class.
pub(super) fn is_absent_expect(f: &KtFile, decl: u32) -> bool {
    let tree = f.tree;
    let mut class = tree.ancestor(decl, &[K::Class, K::ObjectDeclaration]);
    while let Some(c) = class {
        if f.has_modifier(c, Soft::Expect) {
            return true;
        }
        class = tree.ancestor(c, &[K::Class, K::ObjectDeclaration]);
    }
    f.has_modifier(decl, Soft::Expect) && (tree.k(decl) == K::Property || !has_facade(f))
}

/// Whether a file has a facade class (`FileKt`): for a property, a function or a type alias that is not
/// `expect`.
pub(super) fn has_facade(f: &KtFile) -> bool {
    f.tree.children(0).any(|d| matches!(f.tree.k(d), K::Fun | K::Property | K::TypeAlias) && !f.has_modifier(d, Soft::Expect))
}

/// What the `context(…)` of a declaration lists: context parameters, or the types of context
/// receivers.
pub(super) fn contexts<'a>(f: &'a KtFile, decl: u32) -> impl Iterator<Item = u32> + 'a {
    let list = f.tree.child(decl, K::ModifierList).and_then(|m| f.tree.child(m, K::ContextReceiverList));
    list.into_iter().flat_map(|l| f.tree.children(l))
}

/// The `KtParameter`s of a function in the order of `UMethod.uastParameters`: its context
/// parameters come first.
pub(super) fn uast_params(f: &KtFile, fun: u32) -> Vec<u32> {
    contexts(f, fun).filter(|&c| f.tree.k(c) == K::ValueParameter).chain(value_params(f, fun)).collect()
}

/// What `ModifierParameterDetector` holds against the parameter at `index` of a function's
/// `params`, a `class`, whatever its type (`RemoteModifierParameterDetector` is a copy of it for
/// `RemoteModifier`): its name is not `modifier`; its default value is not `class`; it is optional
/// and not the first that is.
pub(super) fn modifier_parameter_faults(f: &KtFile, params: &[u32], index: usize, class: &[u8]) -> [bool; 3] {
    let param = params[index];
    let name = f.name(param) != Some(b"modifier");
    let Some(default) = default_value(f, param) else { return [name, false, false] };
    // `defaultValue as? KtNameReferenceExpression` whose `getReferencedName()` is the class's
    // (backticks are not part of the name): not parenthesized, not qualified.
    let is_class = f.tree.k(default) == K::NameRef && strip_backticks(f.text(default)) == class;
    let first_optional = params.iter().position(|&p| default_value(f, p).is_some());
    [name, !is_class, first_optional != Some(index)]
}

/// Whether a parameter's written type could be a subtype of `Modifier` (`inheritsFrom`), as far
/// as the name and this file tell: a function type cannot; a name that says `Modifier` anywhere
/// (`Modifier.Element`, `LayoutModifier`, an import from inside `Modifier`), a type alias or a
/// class with supertypes declared in this file, or a type parameter with a bound can. Any other
/// name is taken not to be one: a class of another file implementing `Modifier`, or a library
/// subtype whose name does not say so, is the gap.
fn may_be_modifier(f: &KtFile, fun: u32, typeref: u32) -> bool {
    let Some(name) = type_name(f, typeref) else { return false };
    if name.windows(8).any(|w| w == b"Modifier") {
        return true;
    }
    if name.contains(&b'.') {
        return false;
    }
    if imported(f, name).is_some_and(|path| path.windows(8).any(|w| w == b"Modifier")) {
        return true;
    }
    let type_parameter = f.tree.child(fun, K::TypeParameterList).and_then(|l| f.tree.children(l).find(|&tp| f.name(tp) == Some(name)));
    if let Some(tp) = type_parameter {
        return f.tree.child(tp, K::TypeReference).is_some() || f.tree.child(fun, K::TypeConstraintList).is_some();
    }
    f.tree.descendants(0).any(|d| match f.tree.k(d) {
        K::TypeAlias => f.name(d) == Some(name),
        K::Class | K::ObjectDeclaration => f.name(d) == Some(name) && f.tree.child(d, K::SuperTypeList).is_some(),
        _ => false,
    })
}

/// A parameter's default value: the expression after its `=`.
fn default_value(f: &KtFile, param: u32) -> Option<u32> {
    initializer(f, param)
}

/// `PsiMethod.returnsUnit`, where the source decides it: a declared `Unit`, or a block body (or
/// no body) without a declared type.
fn returns_unit(f: &KtFile, fun: u32) -> bool {
    match return_type(f, fun) {
        Some(t) => {
            matches!(f.tree.first_child(t).map(|c| f.tree.k(c)), Some(K::UserType)) && type_is(f, t, "kotlin.Unit")
        }
        None => f.own_token(fun, T::Eq).is_none(),
    }
}

// --- ModifierDeclarationDetector ---------------------------------------------------------------

/// `ModifierDeclarationDetector` for a function (`ModifierFactoryExtensionFunction`): a function
/// whose return type is a `Modifier` and whose receiver is not one.
///
/// lint takes every function whose return type inherits from `Modifier`, declared or inferred;
/// greenlight takes the ones declared `Modifier` (or `Modifier?`). A `suspend` function's return type
/// is `Object` to lint.
fn modifier_factory_function(f: &KtFile, fun: u32, out: &mut Sink) {
    if f.has_modifier(fun, Soft::Suspend) {
        return;
    }
    let Some(ret) = return_type(f, fun) else { return };
    if !type_is(f, ret, MODIFIER) {
        return;
    }
    check_receiver(f, fun, fun, out);
}

/// The same for a property's getter: lint visits it as a method when the property is a top-level
/// `val` with a getter; its return type is the property's declared type, else the getter's.
fn modifier_factory_property(f: &KtFile, prop: u32, out: &mut Sink) {
    if !is_top_level(f, prop) || f.own_token(prop, T::Val).is_none() {
        return;
    }
    let Some(getter) = f.tree.children(prop).find(|&c| f.tree.k(c) == K::PropertyAccessor && is_getter(f, c)) else { return };
    let ty = declared_type(f, prop).or_else(|| return_type(f, getter));
    if !ty.is_some_and(|t| type_is(f, t, MODIFIER)) {
        return;
    }
    check_receiver(f, prop, prop, out);
}

fn is_getter(f: &KtFile, accessor: u32) -> bool {
    f.tok_range(accessor).take(8).any(|i| f.tok_text(i) == b"get")
}

/// `checkReceiver`: no receiver, or a receiver that is not `Modifier`, is reported at the name.
fn check_receiver(f: &KtFile, decl: u32, report_on: u32, out: &mut Sink) {
    let Some(name_node) = f.name_node(decl) else { return };
    let report = match receiver_type(f, decl) {
        None => true,
        Some(r) => {
            let mut te = f.tree.first_child(r);
            if te.is_some_and(|t| f.tree.k(t) == K::NullableType) {
                te = te.and_then(|t| f.tree.first_child(t));
            }
            match te {
                // A function type or anything else as the receiver: lint returns.
                Some(ut) if f.tree.k(ut) == K::UserType => !receiver_is_modifier(f, r),
                _ => false,
            }
        }
    };
    if report {
        // A `@JvmStatic` function of a companion is two methods to lint, and each is reported.
        let times = if f.tree.k(decl) == K::Fun { f.tree.child(decl, K::ModifierList).map_or(1, |l| times(f, decl, l)) } else { 1 };
        for _ in 0..times {
            out.report(&MODIFIER_FACTORY_EXTENSION_FUNCTION, report_on, f.span(name_node).0, "Modifier factory functions should be extensions on Modifier");
        }
    }
}

/// lint resolves the receiver's class and compares its qualified name with `Modifier`'s; when it
/// cannot resolve it, it compares the simple name. So `Modifier` is accepted unless an import
/// makes it another class; a qualified `x.Modifier` that is not compose's is left out (whether
/// `x.Modifier` exists decides it).
fn receiver_is_modifier(f: &KtFile, typeref: u32) -> bool {
    let Some(name) = type_name(f, typeref) else { return true };
    if name.contains(&b'.') {
        return name == MODIFIER.as_bytes() || name.ends_with(b".Modifier");
    }
    if name != b"Modifier" {
        return false;
    }
    match imported(f, name) {
        Some(path) => path == MODIFIER.as_bytes(),
        None => true,
    }
}

// --- ModifierNodeInspectablePropertiesDetector -------------------------------------------------

/// `ModifierNodeInspectablePropertiesDetector`: a class extending `ModifierNodeElement` that
/// declares no `fun InspectorInfo.inspectableProperties()`.
///
/// lint visits every subclass, direct or not, and looks for the override up the superclasses;
/// greenlight sees direct subclasses (whose superclass is `ModifierNodeElement` itself, so only the
/// class's own members count). A class extending it through another class is a miss.
fn inspectable_properties(f: &KtFile, class: u32, out: &mut Sink) {
    let Some(list) = f.tree.child(class, K::SuperTypeList) else { return };
    let direct = f.tree.children(list).any(|e| {
        f.tree.k(e) == K::SuperTypeCallEntry && f.tree.child(e, K::TypeReference).is_some_and(|t| type_is(f, t, MODIFIER_NODE_ELEMENT))
    });
    if !direct {
        return;
    }
    let overrides = f.tree.child(class, K::ClassBody).is_some_and(|body| {
        f.tree.children(body).any(|m| {
            f.tree.k(m) == K::Fun
                && f.name(m) == Some(b"inspectableProperties")
                && value_params(f, m).next().is_none()
                && receiver_type(f, m).is_some_and(|r| type_is(f, r, INSPECTOR_INFO))
        })
    });
    if overrides {
        return;
    }
    // `context.getNameLocation(declaration)`: the name, or `object` for an object literal (whose
    // name is null, and so is the message's).
    let (at, name) = match f.name_node(class) {
        Some(nn) => (f.span(nn).0, f.text_str(nn).trim_matches('`').to_string()),
        None => match f.own_token(class, T::Object) {
            Some(t) => (f.tok(t).start, "null".to_string()),
            None => return,
        },
    };
    out.report(
        &MODIFIER_NODE_INSPECTABLE_PROPERTIES,
        class,
        at,
        format!(
            "{name} does not override inspectableProperties(). The layout inspector will use the default implementation of this function, which will attempt to read {name}'s properties reflectively. Override inspectableProperties() if you'd like to customize this modifier's presentation in the layout inspector."
        ),
    );
}

// --- LocalContextResourcesConfigurationReadDetector -------------------------------------------

const PLATFORM: &[&[u8]] = &[b"androidx", b"compose", b"ui", b"platform"];
const CONFIG_READ_MSG: &str = "Reading Configuration using LocalContext.current.resources.configuration is not configuration-aware and may return stale values if the Configuration changes";
const RESOURCES_READ_MSG: &str = "Reading Resources using LocalContext.current.resources is not configuration-aware and may return stale values if the Configuration changes";
const GET_VALUE_MSG: &str = "Querying resource values using LocalContext.current is not configuration-aware and may return stale values if the Configuration changes";

#[derive(Clone, Copy, PartialEq)]
enum Selector {
    Configuration,
    Resources,
    GetValue,
}

/// What a qualified expression's selector reads: `configuration` / `getConfiguration()`,
/// `resources` / `getResources()`, or one of `Context`'s resource value getters. Which class the
/// member belongs to (lint resolves it) follows from where the receiver comes from, which every
/// report below requires to be `LocalContext.current`: a `Context`, whose `resources` is a
/// `Resources`.
fn selector_kind(f: &KtFile, sel: u32) -> Option<Selector> {
    match f.tree.k(sel) {
        K::NameRef => match f.text(sel) {
            b"configuration" => Some(Selector::Configuration),
            b"resources" => Some(Selector::Resources),
            _ => None,
        },
        K::Call => {
            let name = callee_name(f, sel)?;
            let no_args = || value_args(f, sel).next().is_none() && f.tree.child(sel, K::LambdaArgument).is_none();
            match name {
                b"getConfiguration" if no_args() => Some(Selector::Configuration),
                b"getResources" if no_args() => Some(Selector::Resources),
                b"getText" | b"getString" | b"getColor" | b"getDrawable" | b"getColorStateList" => Some(Selector::GetValue),
                _ => None,
            }
        }
        _ => None,
    }
}

fn is_qualified(f: &KtFile, n: u32) -> bool {
    matches!(f.tree.k(n), K::DotQualified | K::SafeQualified)
}

/// UAST's `matchesQualified(path)` with the detector's `matchesQualifiedCallInPackageName`: the
/// expression is a chain of simple names spelling `path`, either preceded by
/// `androidx.compose.ui.platform` or with its first name resolving into that package.
fn matches_platform_path(f: &KtFile, n: u32, path: &[&[u8]]) -> bool {
    // The names of the chain, last first; `None` if some part is not a simple name.
    let mut names: Vec<u32> = Vec::with_capacity(8);
    let mut cur = n;
    loop {
        if is_qualified(f, cur) {
            let Some((recv, sel)) = qualified_parts(f, cur) else { return false };
            if f.tree.k(sel) != K::NameRef {
                return false;
            }
            names.push(sel);
            cur = deparenthesize(f, recv);
        } else if f.tree.k(cur) == K::NameRef {
            names.push(cur);
            break;
        } else {
            return false;
        }
        if names.len() > PLATFORM.len() + path.len() {
            return false;
        }
    }
    names.reverse();
    let texts: Vec<&[u8]> = names.iter().map(|&x| f.text(x)).collect();
    if texts.len() == path.len() {
        texts.iter().zip(path).all(|(a, b)| a == b) && refers_to(f, path[0], "androidx.compose.ui.platform.LocalContext")
    } else if texts.len() == PLATFORM.len() + path.len() {
        texts.iter().zip(PLATFORM.iter().chain(path)).all(|(a, b)| a == b)
    } else {
        false
    }
}

/// `tryResolveUDeclaration() as? UVariable` then its `uastInitializer`, for a simple name: a
/// variable or parameter declared around it in this file (a parameter's initializer is its
/// default value).
fn variable_initializer(f: &KtFile, name_ref: u32) -> Option<u32> {
    let decl = resolve_local_exact(f, name_ref, f.text(name_ref))?;
    match f.tree.k(decl) {
        K::Property | K::ValueParameter => initializer(f, decl),
        _ => None,
    }
}

/// `findContextExpressionFromResourcesConfigurationExpression`: for `X.resources.configuration`
/// (or `val r = X.resources; r.configuration`), `X`.
fn context_of_resources(f: &KtFile, resources: u32) -> Option<u32> {
    let q = match f.tree.k(resources) {
        K::DotQualified | K::SafeQualified => resources,
        K::NameRef => {
            let init = variable_initializer(f, resources)?;
            if !is_qualified(f, init) {
                return None;
            }
            init
        }
        _ => return None,
    };
    let (recv, sel) = qualified_parts(f, q)?;
    if selector_kind(f, sel) != Some(Selector::Resources) {
        return None;
    }
    Some(deparenthesize(f, recv))
}

/// Whether `inner` is `outer` or inside it (`isUastChildOf`, not strict).
fn within(f: &KtFile, inner: u32, outer: u32) -> bool {
    inner >= outer && inner < f.tree.end[outer as usize]
}

/// `LocalContextResourcesConfigurationReadDetector`: every qualified expression of the file, then
/// the resources reads that no configuration read accounts for (lint's `afterCheckFile`).
///
/// A name (`context`, `resources`) is followed to its initializer when it is a variable or a
/// parameter declared around it in this file, as `tryResolveUDeclaration` does; lint's
/// `matchesQualified` reads parenthesized receivers through.
fn local_context_reads(f: &KtFile, out: &mut Sink) {
    let mut fq_resources: Vec<u32> = Vec::new();
    let mut fq_configuration: Vec<u32> = Vec::new();
    let mut context_resources: Vec<u32> = Vec::new();
    let mut contexts_for_configuration: Vec<u32> = Vec::new();
    for q in 0..f.tree.len() {
        if !is_qualified(f, q) {
            continue;
        }
        let Some((recv, sel)) = qualified_parts(f, q) else { continue };
        let Some(kind) = selector_kind(f, sel) else { continue };
        let at = f.span(q).0;
        match kind {
            Selector::Configuration if matches_platform_path(f, q, &[b"LocalContext", b"current", b"resources", b"configuration"]) => {
                fq_configuration.push(q);
                out.report(&LOCAL_CONTEXT_CONFIGURATION_READ, q, at, CONFIG_READ_MSG);
                continue;
            }
            Selector::Resources if matches_platform_path(f, q, &[b"LocalContext", b"current", b"resources"]) => {
                fq_resources.push(q);
                continue;
            }
            _ => {}
        }
        let parent = deparenthesize(f, recv);
        let context = if kind == Selector::Configuration {
            match context_of_resources(f, parent) {
                Some(c) => c,
                None => continue,
            }
        } else {
            parent
        };
        let source = match f.tree.k(context) {
            K::DotQualified | K::SafeQualified => context,
            K::NameRef => match variable_initializer(f, context) {
                Some(init) if is_qualified(f, init) => init,
                _ => continue,
            },
            _ => continue,
        };
        if !matches_platform_path(f, source, &[b"LocalContext", b"current"]) {
            continue;
        }
        match kind {
            Selector::Configuration => {
                contexts_for_configuration.push(context);
                out.report(&LOCAL_CONTEXT_CONFIGURATION_READ, q, at, CONFIG_READ_MSG);
            }
            Selector::Resources => context_resources.push(q),
            Selector::GetValue => out.report(&LOCAL_CONTEXT_GET_RESOURCE_VALUE_CALL, q, at, GET_VALUE_MSG),
        }
    }
    for &r in &fq_resources {
        let inside_configuration = fq_configuration.iter().any(|&c| within(f, r, c));
        let holds_context = contexts_for_configuration.iter().any(|&c| within(f, c, r));
        if !inside_configuration && !holds_context {
            out.report(&LOCAL_CONTEXT_RESOURCES_READ, r, f.span(r).0, RESOURCES_READ_MSG);
        }
    }
    for &r in &context_resources {
        if !contexts_for_configuration.iter().any(|&c| within(f, c, r)) {
            out.report(&LOCAL_CONTEXT_RESOURCES_READ, r, f.span(r).0, RESOURCES_READ_MSG);
        }
    }
}

/// `resolve_local`, except where it finds a declaration that a closer one hides from the name:
/// the subject variable of a `when` around it (`when (val c = …) { else -> c }`), which
/// `resolve_local` does not see, and a primary-constructor parameter (not a property) seen from
/// inside a function or accessor of the class, where it is not in scope. `None` then: what the
/// name is, greenlight does not know.
pub(super) fn resolve_local_exact(f: &KtFile, at: u32, name: &[u8]) -> Option<u32> {
    let decl = resolve_local(f, at, name)?;
    let decl_end = f.tree.end[decl as usize];
    let mut child = at;
    while let Some(p) = f.tree.parent_of(child) {
        // Past the scope the declaration was found in: nothing closer hid it.
        if p <= decl && decl_end <= f.tree.end[p as usize] {
            break;
        }
        match f.tree.k(p) {
            K::When => {
                let subject = f.tree.children(p).find(|&c| f.tree.k(c) == K::Property);
                if subject.is_some_and(|s| s != child && f.name(s) == Some(name)) {
                    return None;
                }
            }
            K::Fun | K::PropertyAccessor if f.tree.k(decl) == K::ValueParameter => {
                // A member function or accessor of the class whose constructor declares it.
                let ctor = f.tree.parent_of(decl).and_then(|l| f.tree.parent_of(l)).filter(|&c| f.tree.k(c) == K::PrimaryConstructor);
                let member_of = if f.tree.k(p) == K::Fun { f.tree.parent_of(p) } else { f.tree.parent_of(p).and_then(|prop| f.tree.parent_of(prop)) };
                let class_body = ctor.and_then(|c| f.tree.parent_of(c)).and_then(|class| f.tree.child(class, K::ClassBody));
                if class_body.is_some() && member_of == class_body && f.own_token(decl, T::Val).is_none() && f.own_token(decl, T::Var).is_none() {
                    return None;
                }
            }
            _ => {}
        }
        child = p;
    }
    Some(decl)
}

// --- calls -------------------------------------------------------------------------------------

/// Whether a call of `name` is a call of the top-level function (or constructor) `package.name`:
/// written with the package in front, or resolved by the file's imports (an extension function
/// called on a receiver too).
fn is_call_to(f: &KtFile, call: u32, name: &[u8], package: &str, extension: bool) -> bool {
    match f.tree.parent_of(call) {
        Some(p) if is_qualified(f, p) && f.tree.last_child(p) == Some(call) => {
            if qualified_parts(f, p).is_some_and(|(r, _)| f.text(r) == package.as_bytes()) {
                return true;
            }
            // An extension called on a receiver is resolved by the imports; for anything else the
            // qualifier is another package or class.
            extension && refers_to(f, name, &format!("{package}.{}", String::from_utf8_lossy(name))) && !shadowed(f, call, name)
        }
        _ => {
            let fq = format!("{package}.{}", String::from_utf8_lossy(name));
            refers_to(f, name, &fq) && !shadowed(f, call, name)
        }
    }
}

/// Where lint's `getLocation` of a call starts: at the qualified expression it is the selector
/// of (`this.f()` starts at `this`), else at the call.
fn call_start(f: &KtFile, call: u32) -> u32 {
    match f.tree.parent_of(call) {
        Some(p) if is_qualified(f, p) && f.tree.last_child(p) == Some(call) => f.span(p).0,
        _ => f.span(call).0,
    }
}

// --- ReturnFromAwaitPointerEventScopeDetector --------------------------------------------------

/// `ReturnFromAwaitPointerEventScopeDetector`: `awaitPointerEventScope { … }` whose value is kept
/// in a local variable, or returned (outside `pointerInput`, `PointerInputEventHandler`,
/// `coroutineScope` and a variable typed `suspend PointerInputScope.() -> …`).
///
/// `awaitPointerEventScope` is a member of compose's `PointerInputScope`, called on an implicit
/// receiver: greenlight goes by the name (an explicit import of another `awaitPointerEventScope` rules
/// it out). Where UAST puts the call, measured with lint:
/// - its `uastParent` (through parentheses) must be the variable or the return itself, so
///   `this.awaitPointerEventScope { }` (parent: the qualified expression) never reports;
/// - a local variable: `val x = …`, a destructuring declaration, and the left side of `?:` (UAST
///   keeps it in a temporary variable: quirk);
/// - a return: `return …`, a function's expression body, and the last statement of *any* lambda
///   (UAST wraps it in an implicit return whatever the lambda's type, even `Unit`).
fn return_from_await(f: &KtFile, call: u32, out: &mut Sink) {
    if imported(f, b"awaitPointerEventScope").is_some() {
        return;
    }
    // `skipParenthesizedExprUp(node.uastParent)`.
    let mut child = call;
    let mut parent = match f.tree.parent_of(call) {
        Some(p) => p,
        None => return,
    };
    // UAST drops an expression's annotations: `val x = @A awaitPointerEventScope { }` is the
    // variable's initializer (measured).
    while matches!(f.tree.k(parent), K::Parenthesized | K::Annotated) {
        child = parent;
        parent = match f.tree.parent_of(parent) {
            Some(p) => p,
            None => return,
        };
    }
    let assigned = match f.tree.k(parent) {
        K::Property => is_local(f, parent) && initializer(f, parent) == Some(child),
        K::DestructuringDeclaration => f.tree.last_child(parent) == Some(child),
        K::Binary => f.op_kind(parent) == T::Elvis && f.tree.first_child(parent) == Some(child),
        _ => false,
    };
    let returned = !assigned
        && match f.tree.k(parent) {
            K::Return => f.tree.last_child(parent) == Some(child),
            K::Fun => f.own_token(parent, T::Eq).is_some() && f.tree.last_child(parent) == Some(child),
            K::Block => {
                f.tree.parent_of(parent).is_some_and(|l| f.tree.k(l) == K::FunctionLiteral) && f.tree.last_child(parent) == Some(child)
            }
            _ => false,
        };
    if !assigned && !returned {
        return;
    }
    if returned {
        // Inside an anonymous function lint reported nothing (measured); left out.
        let mut up = Some(parent);
        while let Some(n) = up {
            if f.tree.k(n) == K::Fun && f.name_node(n).is_none() {
                return;
            }
            up = f.tree.parent_of(n);
        }
        match valid_return(f, parent) {
            Some(false) => {}
            // Valid, or it depends on a type greenlight cannot read.
            _ => return,
        }
    }
    // A declaration of this file by that name is what the call is (lint resolves it to
    // `PointerInputScope`'s member, or reports nothing).
    if shadowed(f, call, b"awaitPointerEventScope") {
        return;
    }
    out.report(&RETURN_FROM_AWAIT_POINTER_EVENT_SCOPE, call, f.span(call).0, "Returning from awaitPointerEventScope may cause some input events to be dropped");
}

/// `validUseOfAwaitPointerEventScopeWithReturn`: some enclosing call is named `pointerInput`,
/// `PointerInputEventHandler` or `coroutineScope`, or some enclosing variable's initializer is a
/// lambda whose expected type is `suspend PointerInputScope.(…) -> …`. `None` when a variable's
/// declared type is not written as a function type (a type alias): lint expands it.
fn valid_return(f: &KtFile, from: u32) -> Option<bool> {
    let mut cur = Some(from);
    while let Some(n) = cur {
        match f.tree.k(n) {
            K::Call => {
                if matches!(callee_name(f, n), Some(b"pointerInput" | b"PointerInputEventHandler" | b"coroutineScope")) {
                    return Some(true);
                }
            }
            K::Property | K::ValueParameter => {
                if let Some(init) = initializer(f, n).filter(|&i| f.tree.k(i) == K::Lambda) {
                    match declared_type(f, n) {
                        None => {}
                        Some(t) => match suspend_pointer_input_type(f, t) {
                            Some(true) => return Some(true),
                            Some(false) => {}
                            None => return None,
                        },
                    }
                    let _ = init;
                }
            }
            _ => {}
        }
        cur = f.tree.parent_of(n);
    }
    Some(false)
}

/// Whether a written type is `suspend PointerInputScope.(…) -> …` (parenthesized or nullable);
/// `None` when it is not written as a function type.
fn suspend_pointer_input_type(f: &KtFile, typeref: u32) -> Option<bool> {
    let mut holder = typeref;
    if let Some(n) = f.tree.child(holder, K::NullableType) {
        holder = n;
    }
    let Some(ft) = f.tree.child(holder, K::FunctionType) else {
        return None;
    };
    let suspend = f.tree.child(holder, K::ModifierList).is_some_and(|m| f.modifier_list_has(m, Soft::Suspend));
    let receiver = f.tree.child(ft, K::FunctionTypeReceiver).and_then(|r| f.tree.child(r, K::TypeReference));
    Some(suspend && receiver.is_some_and(|r| type_is(f, r, "androidx.compose.ui.input.pointer.PointerInputScope")))
}

// --- SuspiciousCompositionLocalModifierReadDetector --------------------------------------------

/// `SuspiciousCompositionLocalModifierReadDetector`: `currentValueOf(local)` in `onAttach` /
/// `onDetach` or a constructor (an `init` block) of a class that lists
/// `CompositionLocalConsumerModifierNode` among its direct supertypes, or anywhere inside a
/// `lazy { }` call.
fn composition_local_read(f: &KtFile, call: u32, out: &mut Sink) {
    if !is_call_to(f, call, b"currentValueOf", "androidx.compose.ui.node", true) {
        return;
    }
    let local = || {
        // `getArgumentForParameter(1)` (0 is the receiver): `local`, by name or first.
        let args: Vec<u32> = value_args(f, call).collect();
        let arg = args.iter().copied().find(|&a| f.tree.child(a, K::ValueArgumentName).is_some_and(|n| f.text(n) == b"local")).or_else(|| {
            args.first().copied().filter(|&a| !is_named_arg(f, a))
        });
        match arg.and_then(|a| arg_expression(f, a)) {
            Some(e) => f.text_str(e).to_string(),
            None => "a composition local".to_string(),
        }
    };
    let at = call_start(f, call);
    // `reportIfInNodeLifecycleCallback`: up to the nearest method, stopping at a lambda's body.
    let mut cur = f.tree.parent_of(call);
    while let Some(n) = cur {
        match f.tree.k(n) {
            K::Block if f.tree.parent_of(n).is_some_and(|l| f.tree.k(l) == K::FunctionLiteral) => break,
            K::Fun if is_local(f, n) || f.name_node(n).is_none() => break,
            K::Fun => {
                if is_consumer_node(f, n) {
                    if let Some(name @ (b"onAttach" | b"onDetach")) = f.name(n) {
                        let name = String::from_utf8_lossy(name);
                        let action = if name == "onAttach" { "attach" } else { "detach" };
                        out.report(
                            &SUSPICIOUS_COMPOSITION_LOCAL_MODIFIER_READ,
                            call,
                            at,
                            format!(
                                "Reading {} in {name} will only access the CompositionLocal's value when the modifier is {action}ed. To be notified of the latest value of the CompositionLocal, read the value in one of the modifier's other callbacks.",
                                local()
                            ),
                        );
                    }
                }
                break;
            }
            K::PropertyAccessor => break,
            K::ClassInitializer | K::SecondaryConstructor | K::PrimaryConstructor => {
                if is_consumer_node(f, n) {
                    out.report(&SUSPICIOUS_COMPOSITION_LOCAL_MODIFIER_READ, call, at, "CompositionLocals cannot be read in modifiers before the node is attached.");
                }
                break;
            }
            _ => {}
        }
        cur = f.tree.parent_of(n);
    }
    // `reportIfInLazyBlock`: any enclosing call of `kotlin.lazy`.
    let mut cur = f.tree.parent_of(call);
    while let Some(n) = cur {
        if f.tree.k(n) == K::Call && callee_name(f, n) == Some(b"lazy") && is_call_to(f, n, b"lazy", "kotlin", false) {
            out.report(
                &SUSPICIOUS_COMPOSITION_LOCAL_MODIFIER_READ,
                call,
                at,
                format!(
                    "Reading {} lazily will only access the CompositionLocal's value once. To be notified of the latest value of the CompositionLocal, read the value in one of the modifier's callbacks.",
                    local()
                ),
            );
            break;
        }
        cur = f.tree.parent_of(n);
    }
}

/// Whether the class a member is declared in implements `CompositionLocalConsumerModifierNode`
/// directly (`implementsListTypes`).
fn is_consumer_node(f: &KtFile, member: u32) -> bool {
    let class = match f.tree.k(member) {
        K::PrimaryConstructor => f.tree.parent_of(member),
        _ => f.tree.parent_of(member).filter(|&b| f.tree.k(b) == K::ClassBody).and_then(|b| f.tree.parent_of(b)),
    };
    let Some(class) = class.filter(|&c| matches!(f.tree.k(c), K::Class | K::ObjectDeclaration)) else { return false };
    let Some(list) = f.tree.child(class, K::SuperTypeList) else { return false };
    f.tree.children(list).any(|e| {
        f.tree.k(e) == K::SuperTypeEntry
            && f.tree.child(e, K::TypeReference).is_some_and(|t| type_is(f, t, "androidx.compose.ui.node.CompositionLocalConsumerModifierNode"))
    })
}

// --- ColorDetector (ui-graphics) ---------------------------------------------------------------

/// `ColorDetector`: `Color(0x…)` with one argument, an integer literal written in hex, whose
/// digits (without `_` and `L`) are not eight.
fn color(f: &KtFile, call: u32, out: &mut Sink) {
    let mut args = value_args(f, call);
    let (Some(arg), None) = (args.next(), args.next()) else { return };
    if f.tree.child(call, K::LambdaArgument).is_some() {
        return;
    }
    let Some(lit) = arg_expression(f, arg).filter(|&e| f.tree.k(e) == K::IntConst) else { return };
    let text = f.text(lit);
    if text.len() < 2 || !text[..2].eq_ignore_ascii_case(b"0x") {
        return;
    }
    // An unsigned literal (`0xFF0000u`) is not reported (measured).
    if text.iter().any(|&b| b == b'u' || b == b'U') {
        return;
    }
    if !is_call_to(f, call, b"Color", "androidx.compose.ui.graphics", false) {
        return;
    }
    let hex = &text[2..];
    let len = hex.iter().filter(|&&b| b != b'_' && b != b'L').count();
    let at = f.span(lit).0;
    match len {
        8 => {}
        6 => out.report(&MISSING_COLOR_ALPHA_CHANNEL, call, at, "Missing Color alpha channel"),
        _ => out.report(&INVALID_COLOR_HEX_VALUE, call, at, "Invalid Color hex value"),
    }
}

// --- LocaleInvalidLanguageTagDetector (ui-text) ------------------------------------------------

/// `LocaleInvalidLanguageTagDetector`: the constructors `Locale(languageTag: String)` and
/// `LocaleList(languageTags: String)` of `androidx.compose.ui.text.intl`, with a tag that
/// evaluates to a string holding `_`. greenlight evaluates string literals and templates of constant
/// parts, `+` and parentheses of them, and `const val`s of this file; lint's evaluator follows
/// more (a constant elsewhere): those are misses.
fn language_tag(f: &KtFile, call: u32, out: &mut Sink) {
    let name = callee_name(f, call).unwrap_or(b"");
    let param: &[u8] = if name == b"Locale" { b"languageTag" } else { b"languageTags" };
    let args: Vec<u32> = value_args(f, call).collect();
    let arg = match args.iter().copied().find(|&a| is_named_arg(f, a)) {
        Some(_) => args.iter().copied().find(|&a| f.tree.child(a, K::ValueArgumentName).is_some_and(|n| f.text(n) == param)),
        None if args.len() == 1 => Some(args[0]),
        None => None,
    };
    let Some(expr) = arg.and_then(|a| arg_expression(f, a)) else { return };
    let expr = deparenthesize_only(f, expr);
    let Some(value) = eval_string(f, expr, 0) else { return };
    if !value.contains('_') {
        return;
    }
    if !is_call_to(f, call, name, "androidx.compose.ui.text.intl", false) {
        return;
    }
    out.report(&INVALID_LANGUAGE_TAG_DELIMITER, call, f.span(expr).0, "A hyphen (-), not an underscore (_) delimiter should be used in a language tag");
}

/// `skipParenthesizedExprDown`: parentheses only.
fn deparenthesize_only(f: &KtFile, mut e: u32) -> u32 {
    while f.tree.k(e) == K::Parenthesized {
        match f.tree.first_child(e) {
            Some(c) => e = c,
            None => break,
        }
    }
    e
}

/// UAST's `evaluate()` for a string, as far as this file says.
fn eval_string(f: &KtFile, e: u32, depth: u32) -> Option<String> {
    if depth > 16 {
        return None;
    }
    let e = deparenthesize_only(f, e);
    match f.tree.k(e) {
        K::StringTemplate => {
            let mut s = String::new();
            for c in f.tree.children(e) {
                match f.tree.k(c) {
                    K::LiteralStringEntry => s.push_str(std::str::from_utf8(f.text(c)).ok()?),
                    K::EscapeStringEntry => s.push(unescape(f.text(c))?),
                    K::LongTemplateEntry => s.push_str(&eval_string(f, f.tree.first_child(c)?, depth + 1)?),
                    _ => return None,
                }
            }
            Some(s)
        }
        K::Binary if f.op_kind(e) == T::Plus => {
            let mut s = eval_string(f, f.tree.first_child(e)?, depth + 1)?;
            s.push_str(&eval_string(f, f.tree.last_child(e)?, depth + 1)?);
            Some(s)
        }
        K::NameRef => {
            // A top-level `const val` of this file that nothing closer or imported hides.
            let name = f.text(e);
            if resolve_local(f, e, name).is_some() || imported(f, name).is_some() {
                return None;
            }
            let d = f.tree.children(0).find(|&d| f.tree.k(d) == K::Property && f.name(d) == Some(name))?;
            if !f.has_modifier(d, Soft::Const) {
                return None;
            }
            eval_string(f, initializer(f, d)?, depth + 1)
        }
        _ => None,
    }
}

fn unescape(t: &[u8]) -> Option<char> {
    match t {
        b"\\t" => Some('\t'),
        b"\\b" => Some('\u{8}'),
        b"\\n" => Some('\n'),
        b"\\r" => Some('\r'),
        b"\\'" => Some('\''),
        b"\\\"" => Some('"'),
        b"\\\\" => Some('\\'),
        b"\\$" => Some('$'),
        _ if t.len() == 6 && t.starts_with(b"\\u") => char::from_u32(u32::from_str_radix(std::str::from_utf8(&t[2..]).ok()?, 16).ok()?),
        _ => None,
    }
}

// --- NonObservableLocaleDetector ---------------------------------------------------------------

/// `isInvokedWithinComposable`, where the source decides it: the expression is in the body of a
/// `@Composable` function (or getter) with no lambda in between. lint goes up to the nearest
/// lambda or method, passing local variables and object literals; a lambda passed to an inline
/// function is passed too, and a lambda's own composability is its parameter's type: both need
/// the call resolved, so any lambda (or local function, a lambda to UAST) gives `None`.
fn in_composable_body(f: &KtFile, e: u32) -> Option<bool> {
    let mut cur = f.tree.parent_of(e);
    while let Some(n) = cur {
        match f.tree.k(n) {
            K::FunctionLiteral => return None,
            K::Fun => {
                if is_local(f, n) || f.name_node(n).is_none() {
                    return None;
                }
                return Some(is_composable(f, n));
            }
            K::PropertyAccessor => {
                if is_composable(f, n) {
                    return Some(true);
                }
                // An annotation on the property could target its getter (`@get:Composable`).
                let prop = f.tree.parent_of(n)?;
                return if f.annotations(prop).next().is_some() { None } else { Some(false) };
            }
            // A property of an object literal: lint looks past the anonymous class.
            K::Property if !is_local(f, n) && !in_object_literal(f, n) => return Some(false),
            // A default value: the parameter is the declaration lint stops at.
            K::ValueParameter | K::ClassInitializer | K::SecondaryConstructor | K::PrimaryConstructor | K::File => return Some(false),
            K::Class => return Some(false),
            K::ObjectDeclaration if !f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::ObjectLiteral) => return Some(false),
            _ => {}
        }
        cur = f.tree.parent_of(n);
    }
    Some(false)
}

fn in_object_literal(f: &KtFile, member: u32) -> bool {
    f.tree
        .parent_of(member)
        .filter(|&b| f.tree.k(b) == K::ClassBody)
        .and_then(|b| f.tree.parent_of(b))
        .and_then(|o| f.tree.parent_of(o))
        .is_some_and(|l| f.tree.k(l) == K::ObjectLiteral)
}

/// `NonObservableLocaleDetector`: `java.util.Locale.getDefault(…)`,
/// `android.os.LocaleList.getAdjustedDefault()` or `androidx.core.os.LocaleListCompat
/// .getAdjustedDefault()` invoked within a composable (see `in_composable_body`).
fn non_observable_locale(f: &KtFile, call: u32, out: &mut Sink) {
    let name = callee_name(f, call).unwrap_or(b"");
    let classes: &[&str] = if name == b"getDefault" { &["java.util.Locale"] } else { &["android.os.LocaleList", "androidx.core.os.LocaleListCompat"] };
    let static_of = |class: &str| {
        let simple = class.rsplit('.').next().unwrap_or(class).as_bytes();
        match f.tree.parent_of(call).filter(|&p| is_qualified(f, p) && f.tree.last_child(p) == Some(call)) {
            Some(p) => match qualified_parts(f, p) {
                Some((r, _)) => {
                    let r = f.text(r);
                    r == class.as_bytes() || (r == simple && refers_to(f, simple, class))
                }
                None => false,
            },
            // A statically imported `getDefault`.
            None => imported(f, name).is_some_and(|path| path.len() == class.len() + 1 + name.len() && path.starts_with(class.as_bytes())),
        }
    };
    if !classes.iter().any(|c| static_of(c)) {
        return;
    }
    if in_composable_body(f, call) != Some(true) {
        return;
    }
    out.report(&NON_OBSERVABLE_LOCALE, call, call_start(f, call), "Reading locale in a non-observable way in a composable function");
}

// --- Shared semantic helpers -------------------------------------------------------------------

fn callee_ident_offset(f: &KtFile, call: u32) -> u32 {
    f.tree
        .first_child(call)
        .filter(|&c| f.tree.k(c) == K::NameRef)
        .map_or_else(|| f.span(call).0, |c| f.span(c).0)
}

pub(super) fn strip_backticks(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(b"`").and_then(|b| b.strip_suffix(b"`")).unwrap_or(bytes)
}

fn owner_package(cx: &mut Typed, sig: &Sig) -> String {
    if !sig.member {
        return sig.owner.to_string();
    }
    let owner = &*sig.owner;
    if let Some(crate::sem::Cls::Proj(id)) = cx.sem.class(owner) {
        return cx.sem.w.files[id.0 as usize].package.to_string();
    }
    // Library class: walk outer classes until top-level class, then drop simple name.
    let mut cur = owner;
    while let Some((before, last)) = cur.rsplit_once('.') {
        if cx.sem.w.cp.class(before).is_some_and(|outer| outer.nested.iter().any(|n| &**n == last)) {
            cur = before;
        } else {
            return before.to_string();
        }
    }
    String::new()
}

/// Whether `recv_ty` (at lexical receiver node `recv_node`) satisfies candidate `c` as an implicit
/// receiver (either as a member of `c.sig.owner` or as an applicable extension receiver).
/// `None` if unknown (conservative).
fn implicit_recv_matches_cand(cx: &mut Typed, recv_node: u32, recv_ty: &Ty, sig: &Sig) -> Option<bool> {
    if let Some(ext_recv) = &sig.recv {
        match ext_recv {
            Ty::Param { name, .. } if sig.tparams.iter().any(|t| **t == **name) => {
                for (_, bound) in sig.bounds.iter().filter(|(n, _)| **n == **name) {
                    if let Ty::Class { fq, .. } = bound {
                        if &**fq == "kotlin.Any" {
                            continue;
                        }
                        match recv_ty {
                            Ty::Class { fq: rfq, .. } => {
                                if !cx.is_subclass_of(rfq, fq) {
                                    return Some(false);
                                }
                            }
                            Ty::Unknown => {
                                if matches!(cx.f.tree.k(recv_node), K::Class | K::ObjectDeclaration | K::EnumEntry) {
                                    let (supers, complete) = cx.sem.node_supers(recv_node);
                                    if supers.iter().any(|s| ty::fq_of(s).is_some_and(|sfq| cx.is_subclass_of(sfq, fq))) {
                                        continue;
                                    }
                                    return if complete { Some(false) } else { None };
                                }
                                return None;
                            }
                            _ => return None,
                        }
                    }
                }
                return Some(true);
            }
            Ty::Class { fq, null, .. } => {
                if &**fq == "kotlin.Any" {
                    return Some(true);
                }
                match recv_ty {
                    Ty::Class { fq: rfq, null: rnull, .. } => {
                        if *null == Null::NotNull && *rnull == Null::Nullable {
                            return Some(false);
                        }
                        return Some(cx.is_subclass_of(rfq, fq));
                    }
                    Ty::Unknown => {
                        if matches!(cx.f.tree.k(recv_node), K::Class | K::ObjectDeclaration | K::EnumEntry) {
                            let (supers, complete) = cx.sem.node_supers(recv_node);
                            if supers.iter().any(|s| ty::fq_of(s).is_some_and(|sfq| cx.is_subclass_of(sfq, fq))) {
                                return Some(true);
                            }
                            return if complete { Some(false) } else { None };
                        }
                        return None;
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    if !sig.member {
        return Some(false);
    }
    match recv_ty {
        Ty::Class { fq: rfq, .. } => Some(cx.is_subclass_of(rfq, &sig.owner)),
        Ty::Unknown => {
            if matches!(cx.f.tree.k(recv_node), K::Class | K::ObjectDeclaration | K::EnumEntry) {
                let (supers, complete) = cx.sem.node_supers(recv_node);
                if supers.iter().any(|s| ty::fq_of(s).is_some_and(|sfq| cx.is_subclass_of(sfq, &sig.owner))) {
                    return Some(true);
                }
                return if complete { Some(false) } else { None };
            }
            None
        }
        _ => None,
    }
}

/// For an unqualified `call`, find the enclosing AST node (`K::Fun`, `K::Property`, `K::Lambda`,
/// `K::Class`, `K::ObjectDeclaration`, `K::EnumEntry`) that supplies its implicit receiver.
///
/// Returns:
/// - `Some(Some(owner_node))` if all candidates agree on that implicit receiver node;
/// - `Some(None)` if the call has no implicit receiver (top-level non-extension, constructor, local);
/// - `None` if unknown or ambiguous.
fn implicit_receiver_owner_node(cx: &mut Typed, call: u32) -> Option<Option<u32>> {
    if cx.sem.call_receiver(call).is_some() {
        return Some(None);
    }
    let cands = cx.sem.call_cands(call).ok()?;
    if cands.is_empty() {
        return None;
    }
    if cands.iter().all(|c| c.recv.is_none()) {
        return Some(None);
    }
    if cands.iter().any(|c| c.recv.is_none()) {
        return None;
    }

    // Collect lexical implicit receivers from innermost to outermost.
    let f = cx.f;
    let tree = f.tree;
    let mut receivers: Vec<(u32, Ty)> = Vec::new();
    let mut child = call;
    let mut cur = tree.parent_of(call);
    while let Some(n) = cur {
        match tree.k(n) {
            K::Lambda => {
                let sig = cx.sem.lambda_sig(n);
                if !sig.known {
                    return None;
                }
                if let Some(rty) = &sig.recv {
                    receivers.push((n, rty.clone()));
                }
            }
            K::Fun => {
                if let Some(rt) = receiver_type(f, n) {
                    let rty = cx.sem.type_of_ref(rt);
                    if matches!(rty, Ty::Unknown) {
                        return None;
                    }
                    receivers.push((n, rty));
                }
            }
            K::Property => {
                // Only inside the property's accessor/initializer (not outside it).
                if let Some(rt) = receiver_type(f, n) {
                    let rty = cx.sem.type_of_ref(rt);
                    if matches!(rty, Ty::Unknown) {
                        return None;
                    }
                    receivers.push((n, rty));
                }
            }
            K::Class | K::ObjectDeclaration | K::EnumEntry => {
                // Only if `call` is inside the body / init / constructor, not a supertype call.
                let in_super = tree.child(n, K::SuperTypeList).is_some_and(|sl| within(f, child, sl));
                if !in_super {
                    let rty = cx.sem.class_recv(n).ty;
                    receivers.push((n, rty));
                }
                // Non-inner nested class does not capture outer class's `this`.
                if tree.k(n) == K::Class && !f.has_modifier(n, Soft::Inner) {
                    break;
                }
                if tree.k(n) == K::ObjectDeclaration && !tree.parent_of(n).is_some_and(|p| tree.k(p) == K::ObjectLiteral) {
                    break;
                }
            }
            _ => {}
        }
        child = n;
        cur = tree.parent_of(n);
    }

    let mut chosen: Option<u32> = None;
    for c in &cands {
        let mut found: Option<u32> = None;
        for &(rnode, ref rty) in &receivers {
            match implicit_recv_matches_cand(cx, rnode, rty, &c.sig)? {
                true => {
                    found = Some(rnode);
                    break;
                }
                false => {}
            }
        }
        let owner = found?;
        match chosen {
            None => chosen = Some(owner),
            Some(prev) if prev == owner => {}
            Some(_) => return None,
        }
    }
    Some(chosen)
}

// --- ModifierDeclarationDetector (semantic: ReturnType, UnreferencedReceiver, inferred ExtFn) ---

fn fun_expr_body(f: &KtFile, decl: u32) -> Option<u32> {
    let eq = f.own_token(decl, T::Eq)?;
    let eq_end = f.tok(eq).end;
    f.tree.children(decl).find(|&c| f.span(c).0 >= eq_end)
}

fn has_body(f: &KtFile, decl: u32) -> bool {
    f.tree.child(decl, K::Block).is_some() || f.own_token(decl, T::Eq).is_some()
}

fn receiver_kind_sem(cx: &mut Typed, decl: u32) -> Option<bool> {
    let f = cx.f;
    let Some(r) = receiver_type(f, decl) else {
        return Some(false);
    };
    let mut te = f.tree.first_child(r);
    if te.is_some_and(|t| f.tree.k(t) == K::NullableType) {
        te = te.and_then(|t| f.tree.first_child(t));
    }
    if !te.is_some_and(|ut| f.tree.k(ut) == K::UserType) {
        // Function type or non-user-type receiver: lint returns without reporting.
        return None;
    }
    let rty = cx.sem.type_of_ref(r);
    let is_mod = match ty::fq_of(&rty) {
        Some(fq) => fq == MODIFIER,
        None => type_name(f, r).is_some_and(|n| n.rsplit(|&b| b == b'.').next() == Some(b"Modifier")),
    };
    Some(is_mod)
}

fn modifier_declaration_fun_sem(cx: &mut Typed, fun: u32, out: &mut Sink) {
    let f = cx.f;
    if f.has_modifier(fun, Soft::Suspend) {
        return;
    }
    let Some(name_node) = f.name_node(fun) else { return };
    let explicit_ret = return_type(f, fun);
    let ret_ty = match explicit_ret {
        Some(t) => cx.sem.type_of_ref(t),
        None => match fun_expr_body(f, fun) {
            Some(body) => cx.sem.type_of(body),
            None => return,
        },
    };
    let Some(ret_fq) = ty::fq_of(&ret_ty) else { return };
    if !cx.is_subclass_of(ret_fq, MODIFIER) || cx.is_subclass_of(ret_fq, PARENT_DATA_MODIFIER) {
        return;
    }
    let at = f.span(name_node).0;
    let rep = f.tree.child(fun, K::ModifierList).map_or(1, |l| times(f, fun, l));

    // 1. ModifierFactoryReturnType
    if out.is_enabled(&MODIFIER_FACTORY_RETURN_TYPE) && ret_fq != MODIFIER {
        if explicit_ret.is_some() || f.own_token(fun, T::Eq).is_some() {
            for _ in 0..rep {
                out.report(
                    &MODIFIER_FACTORY_RETURN_TYPE,
                    fun,
                    at,
                    "Modifier factory functions should have a return type of Modifier",
                );
            }
        }
    }

    // 2. ModifierFactoryExtensionFunction (semantic pass for inferred/subtype return types)
    //    and ModifierFactoryUnreferencedReceiver.
    let Some(recv_is_mod) = receiver_kind_sem(cx, fun) else { return };
    if !recv_is_mod {
        let already_reported_syntactically = explicit_ret.is_some_and(|t| type_is(f, t, MODIFIER));
        if !already_reported_syntactically && out.is_enabled(&MODIFIER_FACTORY_EXTENSION_FUNCTION) {
            for _ in 0..rep {
                out.report(
                    &MODIFIER_FACTORY_EXTENSION_FUNCTION,
                    fun,
                    at,
                    "Modifier factory functions should be extensions on Modifier",
                );
            }
        }
        return;
    }

    if out.is_enabled(&MODIFIER_FACTORY_UNREFERENCED_RECEIVER) && has_body(f, fun) {
        if receiver_referenced_in_fun(cx, fun) == Some(false) {
            for _ in 0..rep {
                out.report(
                    &MODIFIER_FACTORY_UNREFERENCED_RECEIVER,
                    fun,
                    at,
                    "Modifier factory functions must use the receiver Modifier instance",
                );
            }
        }
    }
}

fn modifier_declaration_prop_sem(cx: &mut Typed, prop: u32, out: &mut Sink) {
    let f = cx.f;
    if !is_top_level(f, prop) || f.own_token(prop, T::Val).is_none() {
        return;
    }
    let Some(getter) = f.tree.children(prop).find(|&c| f.tree.k(c) == K::PropertyAccessor && is_getter(f, c)) else {
        return;
    };
    let Some(name_node) = f.name_node(prop) else { return };
    let decl_ty = declared_type(f, prop).or_else(|| return_type(f, getter));
    let ret_ty = match decl_ty {
        Some(t) => cx.sem.type_of_ref(t),
        None => match fun_expr_body(f, getter) {
            Some(body) => cx.sem.type_of(body),
            None => return,
        },
    };
    let Some(ret_fq) = ty::fq_of(&ret_ty) else { return };
    if !cx.is_subclass_of(ret_fq, MODIFIER) || cx.is_subclass_of(ret_fq, PARENT_DATA_MODIFIER) {
        return;
    }
    let at = f.span(name_node).0;

    // 1. ModifierFactoryReturnType
    if out.is_enabled(&MODIFIER_FACTORY_RETURN_TYPE) && ret_fq != MODIFIER {
        if decl_ty.is_some() || f.own_token(getter, T::Eq).is_some() {
            out.report(
                &MODIFIER_FACTORY_RETURN_TYPE,
                prop,
                at,
                "Modifier factory functions should have a return type of Modifier",
            );
        }
    }

    // 2. Receiver check
    let Some(recv_is_mod) = receiver_kind_sem(cx, prop) else { return };
    if !recv_is_mod {
        let already_reported_syntactically = decl_ty.is_some_and(|t| type_is(f, t, MODIFIER));
        if !already_reported_syntactically && out.is_enabled(&MODIFIER_FACTORY_EXTENSION_FUNCTION) {
            out.report(
                &MODIFIER_FACTORY_EXTENSION_FUNCTION,
                prop,
                at,
                "Modifier factory functions should be extensions on Modifier",
            );
        }
        return;
    }

    // Per `ModifierDeclarationDetectorKt$ensureReceiverIsReferenced$1`: lint casts the method's
    // KaDeclarationSymbol `as? KaNamedFunctionSymbol`, which is always `null` for a
    // `KtPropertyAccessor`, so top-level `val Modifier.x get() = ...` always reports.
    if out.is_enabled(&MODIFIER_FACTORY_UNREFERENCED_RECEIVER) && has_body(f, getter) {
        out.report(
            &MODIFIER_FACTORY_UNREFERENCED_RECEIVER,
            prop,
            at,
            "Modifier factory functions must use the receiver Modifier instance",
        );
    }
}

/// Whether `this` expression `this_node` resolves to `factory_fun`'s extension receiver.
fn this_resolves_to_fun(cx: &mut Typed, this_node: u32, factory_fun: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    if let Some(q) = tree.child(this_node, K::LabelQualifier) {
        let label = strip_backticks(f.text(q).strip_prefix(b"@").unwrap_or(f.text(q)));
        let mut cur = tree.parent_of(this_node);
        let mut prev_lambda: Option<u32> = None;
        while let Some(a) = cur {
            if a == factory_fun {
                return Some(f.name(factory_fun).map(strip_backticks) == Some(label));
            }
            match tree.k(a) {
                K::Class | K::ObjectDeclaration | K::EnumEntry | K::Fun => {
                    if f.name(a).map(strip_backticks) == Some(label) {
                        return Some(false);
                    }
                }
                K::Lambda => prev_lambda = Some(a),
                K::Labeled => {
                    let t = f.text(a);
                    if t.len() > label.len() && t.starts_with(label) && t[label.len()] == b'@' {
                        if tree.last_child(a) == prev_lambda {
                            return Some(false);
                        }
                    }
                }
                K::Call => {
                    if let Some(c) = tree.first_child(a).filter(|&c| tree.k(c) == K::NameRef) {
                        if strip_backticks(f.text(c)) == label && prev_lambda.is_some() {
                            return Some(false);
                        }
                    }
                }
                _ => {}
            }
            cur = tree.parent_of(a);
        }
        return Some(false);
    }
    // Unlabeled `this`: resolves to the innermost enclosing receiver.
    let mut cur = tree.parent_of(this_node);
    while let Some(a) = cur {
        if a == factory_fun {
            return Some(true);
        }
        match tree.k(a) {
            K::Class | K::ObjectDeclaration | K::EnumEntry => return Some(false),
            K::Fun => {
                if receiver_type(f, a).is_some() {
                    return Some(false);
                }
            }
            K::Lambda => {
                let sig = cx.sem.lambda_sig(a);
                if !sig.known {
                    return None;
                }
                if sig.recv.is_some() {
                    return Some(false);
                }
            }
            _ => {}
        }
        cur = tree.parent_of(a);
    }
    Some(false)
}

/// Whether `factory_fun`'s own `Modifier` receiver is referenced via `this` or an unqualified call.
fn receiver_referenced_in_fun(cx: &mut Typed, factory_fun: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    let mut uncertain = false;
    for d in tree.descendants(factory_fun) {
        match tree.k(d) {
            K::This => match this_resolves_to_fun(cx, d, factory_fun) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => uncertain = true,
            },
            K::Call => {
                if cx.sem.call_receiver(d).is_none() {
                    match implicit_receiver_owner_node(cx, d) {
                        Some(Some(owner)) if owner == factory_fun => return Some(true),
                        Some(_) => {}
                        None => uncertain = true,
                    }
                }
            }
            _ => {}
        }
    }
    if uncertain { None } else { Some(false) }
}

// --- ComposedModifierDetector (UnnecessaryComposedModifier) ------------------------------------

fn lib_callable_matches_sig(m: &cp::Callable, sig: &Sig) -> bool {
    let kind = match m.kind {
        CallableKind::Fun => SigKind::Fun,
        CallableKind::Ctor => SigKind::Ctor,
        CallableKind::Prop | CallableKind::JavaField => SigKind::Prop,
    };
    kind == sig.kind
        && (kind == SigKind::Ctor || (m.name == sig.name && m.ret == sig.ret))
        && m.receiver == sig.recv
        && m.params.len() == sig.params.len()
        && m.params.iter().zip(&sig.params).all(|(p, s)| p.ty == s.ty && p.vararg == s.vararg)
}

fn prop_node_has_composable_getter(f: &KtFile, prop: u32) -> bool {
    // `@Composable get() = ...` on the getter accessor itself
    if let Some(getter) = f.tree.children(prop).find(|&c| f.tree.k(c) == K::PropertyAccessor && is_getter(f, c)) {
        if has_composable_annotation(f, getter) {
            return true;
        }
    }
    // `@get:Composable` or `@get:[Composable ...]` on the property declaration
    for a in f.annotations(prop) {
        let holder = match f.tree.parent_of(a) {
            Some(p) if f.tree.k(p) == K::Annotation => p,
            _ => a,
        };
        let text = f.text_str(holder);
        let is_get_target = text.strip_prefix('@').is_some_and(|t| {
            t.strip_prefix("get").is_some_and(|rest| rest.trim_start().starts_with(':'))
        });
        if is_get_target {
            if let Some(tr) = f.tree.child(a, K::TypeReference) {
                let t = f.text(tr);
                if t == COMPOSABLE.as_bytes() || (t == b"Composable" && has_import(f, COMPOSABLE)) {
                    return true;
                }
            }
        }
    }
    false
}

/// Whether a resolved property signature has a `@Composable` getter.
fn prop_sig_is_composable(cx: &mut Typed, sig: &Sig) -> Option<bool> {
    if sig.kind != SigKind::Prop {
        return Some(false);
    }
    if let Some(id) = sig.decl {
        let cur_fi = cx.sem.w.file_index(cx.sem.fs.file);
        if cur_fi == Some(id.0) {
            let prop_node = cx.sem.w.decl(id).node;
            return Some(prop_node_has_composable_getter(cx.f, prop_node));
        }
        let fs = &cx.sem.w.files[id.0 as usize];
        if !cp::contains(&fs.src, b"Composable") {
            return Some(false);
        }
        let mut ws = KtWorkspace::default();
        ws.parse(&fs.src);
        let other = KtFile::new("", &fs.src, &ws.lexed, &ws.tree);
        let prop_node = fs.decls[id.1 as usize].node;
        if prop_node >= other.tree.len() {
            return None;
        }
        return Some(prop_node_has_composable_getter(&other, prop_node));
    }
    let cp = &cx.sem.w.cp;
    if sig.member {
        let class = cp.class(&sig.owner)?;
        if class.origin == cp::Origin::Builtin {
            return Some(false);
        }
        let idx = class.members.iter().position(|m| lib_callable_matches_sig(m, sig))?;
        let Some(anns) = cp.class_anns(&sig.owner) else { return Some(false) };
        let has = anns
            .members
            .get(idx)
            .and_then(|m| m.as_ref())
            .is_some_and(|m| m.anns.iter().any(|a| &*a.fq == COMPOSABLE));
        return Some(has);
    }
    let callables = cp.callables(&sig.owner, &sig.name);
    let idx = callables.iter().position(|m| lib_callable_matches_sig(m, sig))?;
    let tops = cp.callable_anns(&sig.owner, &sig.name);
    let has = tops
        .get(idx)
        .and_then(|m| m.as_ref())
        .is_some_and(|m| m.member.anns.iter().any(|a| &*a.fq == COMPOSABLE));
    Some(has)
}

fn name_ref_is_composable_prop(cx: &mut Typed, n: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    if let Some(p) = tree.parent_of(n).filter(|&p| matches!(tree.k(p), K::DotQualified | K::SafeQualified)) {
        if let Some((recv, sel)) = qualified_parts(f, p) {
            if sel == n {
                let name = std::str::from_utf8(strip_backticks(f.text(n))).unwrap_or("");
                return match cx.sem.qualifier(recv) {
                    Qual::Package(pkg) => {
                        let sc = cx.sem.scan_scopes(cx.sem.fs, name);
                        let mut any_prop = false;
                        for s in sc.levels.iter().flat_map(|l| l.iter()) {
                            if s.kind == SigKind::Prop && &*s.owner == pkg && s.recv.is_none() {
                                any_prop = true;
                                if prop_sig_is_composable(cx, s)? {
                                    return Some(true);
                                }
                            }
                        }
                        if !any_prop {
                            for m in cx.sem.w.cp.callables(&pkg, name).iter() {
                                if m.kind == CallableKind::Prop && m.receiver.is_none() {
                                    let tops = cx.sem.w.cp.callable_anns(&pkg, name);
                                    if tops.iter().flatten().any(|a| a.member.anns.iter().any(|ann| &*ann.fq == COMPOSABLE)) {
                                        return Some(true);
                                    }
                                }
                            }
                        }
                        Some(false)
                    }
                    Qual::Class(cls_fq) => {
                        let t = ty::cls(&cls_fq);
                        let (mems, complete) = cx.sem.members(&t, name);
                        for m in &mems {
                            if m.sig.kind == SigKind::Prop && prop_sig_is_composable(cx, &m.sig)? {
                                return Some(true);
                            }
                        }
                        if !complete {
                            return None;
                        }
                        Some(false)
                    }
                    Qual::Value => {
                        let rty = cx.sem.type_of(recv);
                        if matches!(rty, Ty::Unknown) {
                            return None;
                        }
                        let (mems, complete) = cx.sem.members(&rty, name);
                        for m in &mems {
                            if m.sig.kind == SigKind::Prop && prop_sig_is_composable(cx, &m.sig)? {
                                return Some(true);
                            }
                        }
                        if !complete {
                            return None;
                        }
                        // Check extension properties in scope.
                        let sc = cx.sem.scan_scopes(cx.sem.fs, name);
                        for s in sc.levels.iter().flat_map(|l| l.iter()) {
                            if s.kind == SigKind::Prop && s.recv.is_some() {
                                if prop_sig_is_composable(cx, s)? {
                                    return Some(true);
                                }
                            }
                        }
                        if sc.unknown_explicit || sc.unknown_star {
                            return None;
                        }
                        Some(false)
                    }
                    Qual::Unknown(_) => None,
                };
            }
        }
    }
    match cx.sem.resolve_value(n, f.text(n)) {
        Val::Local(_) | Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) | Val::NodeMember(_) => Some(false),
        Val::Member(m) => prop_sig_is_composable(cx, &m.sig),
        Val::Top(sigs) => {
            for s in &sigs {
                if s.kind == SigKind::Prop && prop_sig_is_composable(cx, s)? {
                    return Some(true);
                }
            }
            Some(false)
        }
        Val::Unknown(_) => None,
    }
}

fn is_builtin_function_invoke(sig: &Sig) -> bool {
    if !sig.member || &*sig.name != "invoke" {
        return false;
    }
    let rest = sig
        .owner
        .strip_prefix("kotlin.Function")
        .or_else(|| sig.owner.strip_prefix("kotlin.coroutines.SuspendFunction"))
        .or_else(|| sig.owner.strip_prefix("kotlin.jvm.functions.Function"));
    rest.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn synthetic_local_call_is_composable(cx: &mut Typed, call: u32) -> Option<bool> {
    let f = cx.f;
    let callee = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?;
    match cx.sem.resolve_value(callee, f.text(callee)) {
        Val::Local(crate::sem::Local::Fun(fun_node)) => Some(has_composable_annotation(f, fun_node)),
        // Invoking a function-typed local variable or parameter (`block()`) resolves to
        // `FunctionN.invoke` in UAST, whose PsiMethod never has `@Composable`.
        Val::Local(_) => Some(false),
        _ => None,
    }
}

/// `ComposedModifierDetector`: `androidx.compose.ui.composed` whose `factory` argument contains no
/// call or reference resolving to a `@Composable` method/property getter.
fn unnecessary_composed(cx: &mut Typed, call: u32, out: &mut Sink) {
    let Ok(callees) = cx.callees(call) else { return };
    if callees.is_empty()
        || !callees.iter().all(|c| !c.sig.member && &*c.sig.owner == "androidx.compose.ui" && &*c.sig.name == "composed")
    {
        return;
    }
    let mut factory_arg: Option<u32> = None;
    for c in &callees {
        let Some(args) = cx.arguments(call, c) else { continue };
        let Some(&(expr, _)) = args.iter().find(|&&(_, idx)| c.sig.params.get(idx).is_some_and(|p| &*p.name == "factory")) else {
            continue;
        };
        match factory_arg {
            None => factory_arg = Some(expr),
            Some(prev) if prev == expr => {}
            Some(_) => return,
        }
    }
    let Some(factory) = factory_arg else { return };

    let f = cx.f;
    let tree = f.tree;
    let mut uncertain = false;
    for n in std::iter::once(factory).chain(tree.descendants(factory)) {
        match tree.k(n) {
            K::Call => match cx.callees(n) {
                Ok(cs) if !cs.is_empty() => {
                    for c in &cs {
                        if is_builtin_function_invoke(&c.sig) {
                            continue;
                        }
                        if c.sig.owner.is_empty() && c.sig.decl.is_none() {
                            match synthetic_local_call_is_composable(cx, n) {
                                Some(true) => return,
                                Some(false) => continue,
                                None => {
                                    uncertain = true;
                                    continue;
                                }
                            }
                        }
                        match callee_is_composable(cx, c) {
                            Some(true) => return,
                            Some(false) => {}
                            None => uncertain = true,
                        }
                    }
                }
                _ => uncertain = true,
            },
            K::NameRef => {
                let skip = tree.parent_of(n).is_none_or(|p| match tree.k(p) {
                    K::Call if tree.first_child(p) == Some(n) => true,
                    K::UserType | K::ValueArgumentName | K::LabelQualifier => true,
                    _ => false,
                });
                if skip {
                    continue;
                }
                match name_ref_is_composable_prop(cx, n) {
                    Some(true) => return,
                    Some(false) => {}
                    None => uncertain = true,
                }
            }
            _ => {}
        }
    }
    if uncertain {
        return;
    }
    out.report(&UNNECESSARY_COMPOSED_MODIFIER, call, callee_ident_offset(f, call), "Unnecessary use of Modifier.composed");
}

// --- MultipleAwaitPointerEventScopesDetector ---------------------------------------------------

/// Whether `call` is lexically inside a lambda whose enclosing resolved call provides a
/// `PointerInputScope` receiver (`pointerInput`, `SuspendingPointerInputModifierNode`, or
/// `PointerInputEventHandler` in `androidx.compose.ui.input.pointer`). Needed because
/// `Modifier.pointerInput` has both a `Function2` and a `PointerInputEventHandler` SAM overload,
/// so `Sem::lambda_sig` leaves the trailing lambda's receiver unknown.
fn in_resolved_pointer_input_lambda(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = tree.parent_of(call);
    while let Some(n) = cur {
        match tree.k(n) {
            K::Lambda => {
                // Check if this lambda is an argument to a call in `androidx.compose.ui.input.pointer`.
                let mut top = n;
                while let Some(p) = tree.parent_of(top) {
                    if matches!(tree.k(p), K::Labeled | K::Parenthesized | K::Annotated) {
                        top = p;
                    } else {
                        break;
                    }
                }
                let outer_call = match tree.parent_of(top) {
                    Some(p) if tree.k(p) == K::LambdaArgument => tree.parent_of(p),
                    Some(p) if tree.k(p) == K::ValueArgument => tree.parent_of(p).and_then(|l| tree.parent_of(l)),
                    _ => None,
                };
                if let Some(oc) = outer_call.filter(|&c| tree.k(c) == K::Call) {
                    if let Ok(ocs) = cx.callees(oc) {
                        if !ocs.is_empty()
                            && ocs.iter().all(|c| {
                                matches!(
                                    &*c.sig.name,
                                    "pointerInput" | "SuspendingPointerInputModifierNode" | "PointerInputEventHandler"
                                ) && owner_package(cx, &c.sig) == POINTER_PKG
                            })
                        {
                            return true;
                        }
                    }
                }
                // If an intervening lambda has a known receiver that declares `awaitPointerEventScope`,
                // it could shadow `PointerInputScope.awaitPointerEventScope`.
                let sig = cx.sem.lambda_sig(n);
                if let Some(ref rty) = sig.recv {
                    let (mems, complete) = cx.sem.members(rty, "awaitPointerEventScope");
                    if !complete || !mems.is_empty() {
                        return false;
                    }
                }
            }
            K::Fun => {
                if f.name_node(n).is_some() {
                    return false;
                }
            }
            K::Class | K::ObjectDeclaration | K::EnumEntry | K::File => return false,
            _ => {}
        }
        cur = tree.parent_of(n);
    }
    false
}

/// Whether an unresolved call inside a `pointerInput` lambda is a known `kotlinx.coroutines`
/// builder/scope call (`launch`, `async`, `coroutineScope`, `supervisorScope`, `withContext`,
/// `withTimeout`, `withTimeoutOrNull`) that does not return a `Modifier`.
fn is_non_modifier_coroutine_call(f: &KtFile, call: u32) -> bool {
    let Some(name) = callee_name(f, call) else { return false };
    if matches!(name, b"launch" | b"async") {
        return is_call_to(f, call, name, "kotlinx.coroutines", true);
    }
    if matches!(name, b"coroutineScope" | b"supervisorScope" | b"withContext" | b"withTimeout" | b"withTimeoutOrNull") {
        // Only safe to treat as non-Modifier when its value is not directly used as a Modifier
        // (i.e. it is a statement inside a lambda block whose return value is Unit or non-Modifier).
        return is_call_to(f, call, name, "kotlinx.coroutines", false)
            && f.tree.parent_of(call).is_some_and(|p| f.tree.k(p) == K::Block);
    }
    false
}

fn is_pointer_await_call(cx: &mut Typed, call: u32) -> bool {
    if callee_name(cx.f, call) != Some(b"awaitPointerEventScope") {
        return false;
    }
    if let Ok(callees) = cx.callees(call) {
        return !callees.is_empty()
            && callees
                .iter()
                .all(|c| &*c.sig.name == "awaitPointerEventScope" && owner_package(cx, &c.sig) == POINTER_PKG);
    }
    cx.sem.call_receiver(call).is_none()
        && imported(cx.f, b"awaitPointerEventScope").is_none()
        && !shadowed(cx.f, call, b"awaitPointerEventScope")
        && in_resolved_pointer_input_lambda(cx, call)
}

fn is_uast_declaration(f: &KtFile, n: u32) -> bool {
    match f.tree.k(n) {
        K::Fun => f.name_node(n).is_some(),
        K::Property
        | K::PropertyAccessor
        | K::ValueParameter
        | K::Class
        | K::ObjectDeclaration
        | K::SecondaryConstructor
        | K::ClassInitializer
        | K::EnumEntry => true,
        _ => false,
    }
}

/// `MultipleAwaitPointerEventScopesDetector`: multiple `awaitPointerEventScope` calls inside the
/// nearest enclosing `Modifier`-typed expression or declaration.
fn multiple_await_pointer_event_scopes(cx: &mut Typed, call: u32, out: &mut Sink) {
    if !is_pointer_await_call(cx, call) {
        return;
    }
    let f = cx.f;
    let tree = f.tree;
    let mut scope = call;
    let mut cur = tree.parent_of(call);
    while let Some(n) = cur {
        if is_uast_declaration(f, n) {
            scope = n;
            break;
        }
        let expr_ty = match tree.k(n) {
            K::Call => Some(cx.sem.call_type(n)),
            K::DotQualified | K::SafeQualified | K::If | K::When | K::Try | K::Binary | K::Parenthesized => Some(cx.sem.type_of(n)),
            _ => None,
        };
        if let Some(ty) = expr_ty {
            match ty::fq_of(&ty) {
                Some(fq) if cx.is_subclass_of(fq, MODIFIER) => {
                    scope = n;
                    break;
                }
                None if matches!(tree.k(n), K::Call) && !is_non_modifier_coroutine_call(f, n) => {
                    // Conservative: an unknown call might return `Modifier`, so stop here.
                    scope = n;
                    break;
                }
                _ => {}
            }
        }
        cur = tree.parent_of(n);
    }

    let mut count = 0u32;
    for d in std::iter::once(scope).chain(tree.descendants(scope)) {
        if tree.k(d) == K::Call && is_pointer_await_call(cx, d) {
            count += 1;
            if count > 1 {
                break;
            }
        }
    }
    if count > 1 {
        out.report(
            &MULTIPLE_AWAIT_POINTER_EVENT_SCOPES,
            call,
            callee_ident_offset(f, call),
            "Suspicious use of multiple awaitPointerEventScope blocks. Using multiple awaitPointerEventScope blocks may cause some input events to be dropped.",
        );
    }
}

// --- SuspiciousModifierThenDetector ------------------------------------------------------------

/// `SuspiciousModifierThenDetector`: inside the argument of `Modifier.then(...)`, an unqualified
/// call whose receiver type inherits from `Modifier` and whose implicit receiver comes from
/// outside the `then(...)` argument.
fn suspicious_modifier_then(cx: &mut Typed, call: u32, out: &mut Sink) {
    let Ok(callees) = cx.callees(call) else { return };
    if callees.is_empty()
        || !callees.iter().all(|c| &*c.sig.name == "then" && owner_package(cx, &c.sig) == "androidx.compose.ui")
    {
        return;
    }
    let f = cx.f;
    let Some(arg) = value_args(f, call).next().and_then(|a| arg_expression(f, a)) else { return };

    for inner in std::iter::once(arg).chain(f.tree.descendants(arg)) {
        if f.tree.k(inner) != K::Call || cx.sem.call_receiver(inner).is_some() {
            continue;
        }
        let Ok(cands) = cx.sem.call_cands(inner) else { continue };
        if cands.is_empty() {
            continue;
        }
        let all_mod_recv = cands.iter().all(|c| {
            c.recv
                .as_ref()
                .and_then(ty::fq_of)
                .is_some_and(|fq| cx.is_subclass_of(fq, MODIFIER))
        });
        if !all_mod_recv {
            continue;
        }
        let Some(Some(owner_node)) = implicit_receiver_owner_node(cx, inner) else { continue };
        if within(f, owner_node, arg) {
            continue;
        }
        out.report(
            &SUSPICIOUS_MODIFIER_THEN,
            inner,
            callee_ident_offset(f, inner),
            "Using Modifier.then with a Modifier factory function with an implicit receiver",
        );
    }
}

// --- ConfigurationScreenWidthHeightDetector ----------------------------------------------------

fn file_has_wear_import(f: &KtFile) -> bool {
    let Some(list) = f.tree.child(0, K::ImportList) else { return false };
    f.tree.children(list).any(|imp| f.tree.k(imp) == K::ImportDirective && f.text_str(imp).contains("androidx.wear"))
}

fn matches_local_configuration_current(f: &KtFile, expr: u32) -> bool {
    let mut names: Vec<&[u8]> = Vec::with_capacity(8);
    let mut cur = deparenthesize_only(f, expr);
    loop {
        if is_qualified(f, cur) {
            let Some((recv, sel)) = qualified_parts(f, cur) else { return false };
            if f.tree.k(sel) != K::NameRef {
                return false;
            }
            names.push(f.text(sel));
            cur = deparenthesize_only(f, recv);
        } else if f.tree.k(cur) == K::NameRef {
            names.push(f.text(cur));
            break;
        } else {
            return false;
        }
        if names.len() > 8 {
            return false;
        }
    }
    names.reverse();
    names.as_slice() == [b"LocalConfiguration".as_slice(), b"current"]
        || names.as_slice() == [b"androidx".as_slice(), b"compose", b"ui", b"platform", b"LocalConfiguration", b"current"]
}

fn configuration_screen_width_height(cx: &mut Typed, q: u32, out: &mut Sink) {
    let f = cx.f;
    let Some((recv, sel)) = qualified_parts(f, q) else { return };
    if f.tree.k(sel) != K::NameRef {
        return;
    }
    let name = f.text(sel);
    if !matches!(name, b"screenWidthDp" | b"screenHeightDp") {
        return;
    }
    if file_has_wear_import(f) {
        return;
    }
    if !matches!(cx.sem.qualifier(recv), Qual::Value) {
        return;
    }
    let rty = cx.sem.type_of(recv);
    let Some(rfq) = ty::fq_of(&rty) else { return };
    if !cx.is_subclass_of(rfq, CONFIGURATION) {
        return;
    }
    let in_comp = in_composition(cx, q) == Some(true);
    let from_local_config = if in_comp {
        true
    } else {
        let r = deparenthesize_only(f, recv);
        f.tree.k(r) == K::NameRef
            && variable_initializer(f, r).is_some_and(|init| matches_local_configuration_current(f, init))
    };
    if !from_local_config {
        return;
    }
    out.fact(FACT_CONFIG_SCREEN_DIM, q, f.span(q).0, name, b"", b"", 0);
}

fn manifest_has_wear_feature(f: &XmlFile) -> bool {
    if f.doc.elems.is_empty() {
        return false;
    }
    // `DomExtensions.iterator(documentElement)` iterates direct children of `<manifest>`.
    for e in 1..f.doc.elems.len() as u32 {
        if f.doc.elems[e as usize].parent == 0
            && f.name(e) == b"uses-feature"
            && f.attr_uri(e, ANDROID_URI, b"name")
                .is_some_and(|a| f.value(a).as_ref() == b"android.hardware.type.watch")
        {
            return true;
        }
    }
    false
}

fn manifest_bytes_has_wear_feature(src: &[u8]) -> bool {
    let mut doc = XmlDoc::default();
    doc.parse(src);
    let f = XmlFile { path: "", src, doc: &doc, kind: XmlKind::Manifest };
    manifest_has_wear_feature(&f)
}

fn module_is_wear_project(p: &Project, module: u32, wear_mods: &HashSet<u32>, any_wear_cli: bool) -> bool {
    if p.modules.is_empty() {
        return any_wear_cli;
    }
    if wear_mods.contains(&module) {
        return true;
    }
    let Some(model) = p.model.as_deref() else { return false };
    let Some(dir) = p.modules.get(module as usize) else { return false };
    let Some(mains) = model.main_modules_for(dir) else { return false };
    for main in mains {
        if let Some(midx) = p.modules.iter().position(|d| d == &main.dir) {
            if wear_mods.contains(&(midx as u32)) {
                return true;
            }
        }
        for dep in model.transitive_project_deps(main) {
            if let Some(didx) = p.modules.iter().position(|d| d == &dep.dir) {
                if wear_mods.contains(&(didx as u32)) {
                    return true;
                }
            }
        }
        if let Some(lib_manifests) = model.module_manifests(&main.dir) {
            for path in lib_manifests {
                if let Ok(bytes) = std::fs::read(path) {
                    if manifest_bytes_has_wear_feature(&bytes) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn finish_configuration_screen_width_height(p: &Project, out: &mut ProjectSink) {
    if !out.is_enabled(&CONFIGURATION_SCREEN_WIDTH_HEIGHT) {
        return;
    }
    let dims = p.own(FACT_CONFIG_SCREEN_DIM);
    if dims.is_empty() {
        return;
    }
    let mut wear_mods: HashSet<u32> = HashSet::new();
    let mut any_wear_cli = false;
    for wf in p.own(FACT_WEAR_MANIFEST) {
        any_wear_cli = true;
        wear_mods.insert(p.module(wf.file));
    }
    for fact in dims {
        let m = p.module(fact.file);
        if module_is_wear_project(p, m, &wear_mods, any_wear_cli) {
            continue;
        }
        let field = p.str(fact.a);
        out.report(
            &CONFIGURATION_SCREEN_WIDTH_HEIGHT,
            fact,
            format!("Using Configuration.{field} instead of LocalWindowInfo.current.containerSize"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_detects_wear_watch_feature() {
        let wear = br#"<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="test.wear">
            <uses-feature android:name="android.hardware.type.watch" />
            <application />
        </manifest>"#;
        assert!(manifest_bytes_has_wear_feature(wear));

        let wear_optional = br#"<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="test.wear">
            <uses-feature android:name="android.hardware.type.watch" android:required="false" />
        </manifest>"#;
        assert!(manifest_bytes_has_wear_feature(wear_optional));

        let phone = br#"<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="test.phone">
            <uses-feature android:name="android.hardware.camera" />
            <application />
        </manifest>"#;
        assert!(!manifest_bytes_has_wear_feature(phone));

        // Nested under `<application>` (not a direct child of `<manifest>`) does not count.
        let nested = br#"<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="test.nested">
            <application>
                <uses-feature android:name="android.hardware.type.watch" />
            </application>
        </manifest>"#;
        assert!(!manifest_bytes_has_wear_feature(nested));
    }

    #[test]
    fn configuration_screen_width_height_wear_model_manifest() {
        use crate::config::Config;
        use crate::engine::Engine;
        use crate::model::{key, Artifact, Model, Module};
        use std::sync::Arc;

        let dir = std::env::temp_dir().join(format!("greenlight-compose-ui-wear-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let write = |rel: &str, text: &str| {
            let p = dir.join(rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&p, text).unwrap();
            p
        };

        write("settings.gradle.kts", "include(\":phone\", \":wear_aar\", \":wear_direct\")\n");
        let stubs = r#"
package android.content.res
class Configuration { val screenWidthDp: Int = 0; val screenHeightDp: Int = 0 }
"#;
        let comp_stub = r#"
package androidx.compose.runtime
annotation class Composable
"#;
        let kt = r#"
package test.pkg
import android.content.res.Configuration
import androidx.compose.runtime.Composable

@Composable
fun Screen(c: Configuration) {
    val w = c.screenWidthDp
}
"#;
        let plain_manifest = r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="test.pkg"><application/></manifest>"#;
        let wear_manifest = r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="test.pkg"><uses-feature android:name="android.hardware.type.watch"/><application/></manifest>"#;

        write("phone/src/main/java/android/content/res/Configuration.kt", stubs);
        write("phone/src/main/java/androidx/compose/runtime/Composable.kt", comp_stub);
        for m in ["phone", "wear_aar", "wear_direct"] {
            write(&format!("{m}/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n");
            write(&format!("{m}/src/main/java/test/pkg/Screen.kt"), kt);
        }
        write("phone/src/main/AndroidManifest.xml", plain_manifest);
        write("wear_aar/src/main/AndroidManifest.xml", plain_manifest);
        write("wear_direct/src/main/AndroidManifest.xml", wear_manifest);

        let phone_aar_manifest = write("aar_manifests/phone_lib.xml", plain_manifest);
        let wear_aar_manifest = write("aar_manifests/wear_lib.xml", wear_manifest);

        let model = Model {
            key: key::staleness_key(&dir),
            lib_manifests: vec![
                Artifact { coordinates: "com.example:phone-lib:1.0".into(), path: phone_aar_manifest },
                Artifact { coordinates: "com.example:wear-lib:1.0".into(), path: wear_aar_manifest },
            ],
            modules: vec![
                Module {
                    path: ":phone".into(),
                    dir: "phone".into(),
                    kind: Some("app".into()),
                    manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
                    ..Module::default()
                },
                Module {
                    path: ":wear_aar".into(),
                    dir: "wear_aar".into(),
                    kind: Some("app".into()),
                    manifests: vec![("debugRuntimeClasspath".into(), vec![1])],
                    ..Module::default()
                },
                Module {
                    path: ":wear_direct".into(),
                    dir: "wear_direct".into(),
                    kind: Some("app".into()),
                    manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
                    ..Module::default()
                },
            ],
            ..Model::default()
        };

        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["ConfigurationScreenWidthHeight".into()];
        cfg.model = Some(Arc::new(model));
        let run = Engine::new(cfg).run();
        let files: Vec<&str> = run.findings.iter().map(|f| run.files[f.file as usize].rel.as_str()).collect();
        assert_eq!(files, vec!["phone/src/main/java/test/pkg/Screen.kt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
