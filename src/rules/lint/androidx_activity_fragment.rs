//! Androidx activity, activity-compose and fragment lint: the checks that ship inside the library's AAR.
//!
//! Source: https://github.com/androidx/androidx/tree/androidx-main/activity (`activity-lint`,
//! `activity-compose-lint`) and `…/fragment` (`fragment-lint`, `fragment-testing-lint`,
//! `fragment-testing-manifest-lint`); measured against the jars HomeSafe and Element X load:
//! activity 1.13.0, activity-compose 1.13.0, fragment 1.9.1, fragment-testing(-manifest) 1.8.9.
//! Registries: ActivityIssueRegistry, ActivityComposeIssueRegistry, FragmentIssueRegistry,
//! FragmentTestingIssueRegistry, FragmentTestingManifestIssueRegistry.
//! Issues:
//! - FragmentTagUsage (FragmentTagDetector): every `<fragment>` element of a layout, at its name.
//! - DialogFragmentCallbacksDetector (OnCreateDialogIncorrectCallbackDetector): a call named
//!   `setOnCancelListener` / `setOnDismissListener` anywhere in the body of a method named
//!   `onCreateDialog` of a class or object whose first supertype, as written, has the simple name
//!   `DialogFragment` (`KtClassOrObject.getSuperNames().firstOrNull()`: names, not resolution). The
//!   names of the calls are not resolved either. At the call, its receiver included.
//! - UseGetLayoutInflater: `android.view.LayoutInflater.from(x)` in a class whose superclass's
//!   simple name is `DialogFragment` (`superClassType.presentableText`), at the call (receiver
//!   included). Kotlin message.
//! - InvalidUseOfOnBackPressed (OnBackPressedDetector): a call of any method named `onBackPressed`
//!   whose nearest enclosing UAST method is named `handledOnBackPressed` (sic: the callback's method
//!   is `handleOnBackPressed`, so only code that names a method so is reported). Local functions and
//!   lambdas are not methods in UAST; constructors, `init` blocks and accessors are.
//! - NoCollectCallFound (CollectProgressDetector): `androidx.activity.compose.PredictiveBackHandler`'s
//!   `onBack` lambda that never names its parameter, or names it but never names
//!   `collect`/`collectIndexed`/`collectLatest`.
//! - UnsafeRepeatOnLifecycleDetector: a call named `repeatOnLifecycle` in `onCreateView`,
//!   `onViewCreated`, `onActivityCreated` or `onViewStateRestored` of a class that inherits from
//!   `androidx.fragment.app.Fragment` but not through `DialogFragment`, unless the call's enclosing
//!   call has a receiver and the text of its outermost enclosing expression says
//!   `viewLifecycleOwner` (any case).
//! - FragmentLiveDataObserve / FragmentBackPressedCallback / FragmentAddMenuProvider
//!   (UnsafeFragmentLifecycleObserverDetector): `LiveData.observe`, `LiveDataKt.observe`,
//!   `OnBackPressedDispatcher.addCallback`, `MenuHost.addMenuProvider`, and
//!   `MenuHostHelper.addMenuProvider` reached from a `Fragment` subclass's `onCreateView`,
//!   `onViewCreated`, `onActivityCreated`, or `onViewStateRestored` (recursing up to depth 20
//!   across project methods while skipping `setContent` and `@Composable` callees) when a
//!   `Fragment` (not `DialogFragment`) is passed for a `LifecycleOwner` parameter.
//! - UseRequireInsteadOfGet: `!!`, single-arg `checkNotNull`, or single-arg `requireNonNull`
//!   wrapping `Fragment`'s `getArguments`/`getContext`/`getActivity`/`getFragmentManager`/
//!   `getHost`/`getParentFragment`/`getView` calls or synthetic property references.
//! - DetachAndAttachSameFragment (AttachAndDetachInSameTransactionDetector): `detach(f)` and
//!   `attach(f)` on the same resolved `Fragment` in the same `androidx.fragment.app.FragmentManager`
//!   `beginTransaction()` flow (via `dataflow`).
//! - InvalidFragmentVersionForActivityResult (ActivityResultFragmentVersionDetector):
//!   `registerForActivityResult` calls in a module whose resolved `androidx.fragment:fragment`
//!   dependency (`.greenlight/model`) or Gradle `api("androidx.fragment:fragment:...")` is `< 1.3.0`.
//! - FragmentGradleConfiguration (fragment-testing's and fragment-testing-manifest's
//!   GradleConfigurationDetector): in a build script, a one-argument call (a statement of a lambda)
//!   or an assignment whose value is a string that starts with `androidx.fragment:fragment-testing`,
//!   by any other name than `debugImplementation`. Both libraries define the issue, the second for
//!   `…:fragment-testing-manifest` only, so lint reports such a coordinate once for each of the two
//!   `lint.jar`s it has loaded (`gradle_library`), and nothing when it has loaded none.
//! - LaunchDuringComposition (ActivityResultLaunchDetector): calls to `launch` declared in
//!   package `androidx.activity.compose` (e.g., `ManagedActivityResultLauncher.launch(input, options)`)
//!   invoked during composition (`composable::in_composition`), including test sources.
//!
//! Kotlin only (greenlight does not parse Java). Calls are taken to resolve (the code compiles): lint
//! drops calls it cannot resolve, and a call of a variable of function type is an `invoke`, which
//! greenlight recognises when the variable is declared in scope in the file. Not decided (lint
//! reports, greenlight does not): an `onBack` lambda whose `it` is named only inside nested lambdas
//! without declared parameters (whether those have an implicit `it` depends on their callee's
//! type), and superclass chains through library classes outside `supers::LIBRARY`. greenlight reports
//! where lint does not only for code that does not compile, and for `x.onBackPressed()` inside a
//! `handledOnBackPressed` when `onBackPressed` is a property of function type of `x`'s type.
//! NoCollectCallFound's scope includes `Scope.TEST_SOURCES` (lint runs it on test sources too).
//!
//! Class hierarchies (UnsafeRepeatOnLifecycleDetector, and RepeatOnLifecycleWrongUsage in
//! `androidx_lifecycle.rs`) are followed through the project's own Kotlin classes and typealiases
//! (resolved as the compiler does from the source: enclosing classes, explicit import, package,
//! `*` imports) and through the library classes in `supers::LIBRARY` (their superclasses read from
//! the AARs' classes with javap). A chain that reaches another library class is not decided and
//! nothing is reported for it.

use super::dataflow::{self, DataFlowHandler, FlowState, ResolvedRef};
use super::gradle_library::{self, LintJar};
use super::types::Typed;
use crate::kotlin::T;
use crate::rules::lint::bidirectional_text::uast_visits;
use crate::rules::lint::hardware_id::{call_start, names_class, receiver, resolve, selector_parent};
use crate::rules::prelude::*;
use crate::sem::infer::Val;
use crate::sem::stub::{DeclId, DeclKind, NONE};
use crate::sem::ty::{self, subst, Ty};
use crate::sem::{Local, SigKind};
use std::collections::{HashMap, HashSet};

pub const IMPLEMENTED: bool = true;

pub static FRAGMENT_TAG_USAGE: RuleMeta = RuleMeta {
    id: "FragmentTagUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static DIALOG_FRAGMENT_CALLBACKS_DETECTOR: RuleMeta = RuleMeta {
    id: "DialogFragmentCallbacksDetector",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static USE_GET_LAYOUT_INFLATER: RuleMeta = RuleMeta {
    id: "UseGetLayoutInflater",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static INVALID_USE_OF_ON_BACK_PRESSED: RuleMeta = RuleMeta {
    id: "InvalidUseOfOnBackPressed",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static NO_COLLECT_CALL_FOUND: RuleMeta = RuleMeta {
    id: "NoCollectCallFound",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static UNSAFE_REPEAT_ON_LIFECYCLE_DETECTOR: RuleMeta = RuleMeta {
    id: "UnsafeRepeatOnLifecycleDetector",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static FRAGMENT_LIVE_DATA_OBSERVE: RuleMeta = RuleMeta {
    id: "FragmentLiveDataObserve",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static FRAGMENT_BACK_PRESSED_CALLBACK: RuleMeta = RuleMeta {
    id: "FragmentBackPressedCallback",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static FRAGMENT_ADD_MENU_PROVIDER: RuleMeta = RuleMeta {
    id: "FragmentAddMenuProvider",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static USE_REQUIRE_INSTEAD_OF_GET: RuleMeta = RuleMeta {
    id: "UseRequireInsteadOfGet",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static DETACH_AND_ATTACH_SAME_FRAGMENT: RuleMeta = RuleMeta {
    id: "DetachAndAttachSameFragment",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static INVALID_FRAGMENT_VERSION_FOR_ACTIVITY_RESULT: RuleMeta = RuleMeta {
    id: "InvalidFragmentVersionForActivityResult",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static FRAGMENT_GRADLE_CONFIGURATION: RuleMeta = RuleMeta {
    id: "FragmentGradleConfiguration",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static CONTEXT_CAST_TO_ACTIVITY: RuleMeta = RuleMeta {
    id: "ContextCastToActivity",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static LAUNCH_DURING_COMPOSITION: RuleMeta = RuleMeta {
    id: "LaunchDuringComposition",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &FRAGMENT_TAG_USAGE,
    &DIALOG_FRAGMENT_CALLBACKS_DETECTOR,
    &USE_GET_LAYOUT_INFLATER,
    &INVALID_USE_OF_ON_BACK_PRESSED,
    &NO_COLLECT_CALL_FOUND,
    &UNSAFE_REPEAT_ON_LIFECYCLE_DETECTOR,
    &FRAGMENT_LIVE_DATA_OBSERVE,
    &FRAGMENT_BACK_PRESSED_CALLBACK,
    &FRAGMENT_ADD_MENU_PROVIDER,
    &USE_REQUIRE_INSTEAD_OF_GET,
    &DETACH_AND_ATTACH_SAME_FRAGMENT,
    &INVALID_FRAGMENT_VERSION_FOR_ACTIVITY_RESULT,
    &FRAGMENT_GRADLE_CONFIGURATION,
    &CONTEXT_CAST_TO_ACTIVITY,
    &LAUNCH_DURING_COMPOSITION,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const DIALOG_FRAGMENT: &[u8] = b"DialogFragment";
const PREDICTIVE_BACK_HANDLER: &str = "androidx.activity.compose.PredictiveBackHandler";
const LAYOUT_INFLATER: &str = "android.view.LayoutInflater";

const FRAGMENT_FQCN: &str = "androidx.fragment.app.Fragment";
const DIALOG_FRAGMENT_FQCN: &str = "androidx.fragment.app.DialogFragment";
const LIFECYCLE_OWNER_FQCN: &str = "androidx.lifecycle.LifecycleOwner";
const LIVE_DATA_FQCN: &str = "androidx.lifecycle.LiveData";
const LIVE_DATA_KT_FQCN: &str = "androidx.lifecycle.LiveDataKt";
const ON_BACK_PRESSED_DISPATCHER_FQCN: &str = "androidx.activity.OnBackPressedDispatcher";
const MENU_HOST_FQCN: &str = "androidx.core.view.MenuHost";
const MENU_HOST_HELPER_FQCN: &str = "androidx.core.view.MenuHostHelper";
const FRAGMENT_MANAGER_FQCN: &str = "androidx.fragment.app.FragmentManager";
const FRAGMENT_TRANSACTION_FQCN: &str = "androidx.fragment.app.FragmentTransaction";
const COMPOSABLE_ANN_FQCN: &str = "androidx.compose.runtime.Composable";

/// Facts: a candidate `repeatOnLifecycle` call (`a` = the enclosing class's superclass, encoded by
/// `supers::encode_superclass`; `n` = how many times UAST visits it, and `supers::AMBIGUOUS`).
const UNSAFE_REPEAT: u16 = 2;
/// `UnsafeFragmentLifecycleObserverDetector`: Fragment lifecycle entry method (`a` = method key,
/// `b` = origin Fragment simple name, `c` = lifecycle method name).
const OBS_ROOT: u16 = 10;
/// `UnsafeFragmentLifecycleObserverDetector`: interesting call edge between project methods
/// (`a` = caller key, `b` = callee key, `n` = call AST node id).
const OBS_CALL_EDGE: u16 = 11;
/// `UnsafeFragmentLifecycleObserverDetector`: unsafe observer registration call inside a project
/// method (`a` = enclosing method key, `b` = called method name, `n` = `(issue_kind << 1) | same_class`).
const OBS_UNSAFE: u16 = 12;
/// `InvalidFragmentVersionForActivityResult`: a `registerForActivityResult(...)` call (`n` = uast_visits).
const ACT_RESULT_CALL: u16 = 13;
/// `InvalidFragmentVersionForActivityResult`: a Gradle `api("androidx.fragment:fragment:<ver>")`
/// call with version < 1.3.0.
const GRADLE_API_FRAG: u16 = 14;
/// A build script's statement with a fragment-testing coordinate, outside `debugImplementation`
/// (`n` 1 for fragment-testing-manifest).
const TESTING_DEPENDENCY: u16 = 15;
/// `gradle_library::record_declarations`, in a script with such a statement.
const TESTING_DECLARATION: u16 = 16;

static FRAGMENT_TESTING_JAR: LintJar = LintJar { artifacts: &["androidx.fragment:fragment-testing"], since: (1, 2, 2), by_platform: false, through: None };
static FRAGMENT_TESTING_MANIFEST_JAR: LintJar = LintJar {
    artifacts: &["androidx.fragment:fragment-testing-manifest"],
    since: (1, 6, 0),
    by_platform: false,
    through: Some(("androidx.fragment:fragment-testing", (1, 6, 0))),
};

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Layout]
    }

    fn elements(&self) -> &'static [&'static str] {
        &["fragment"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        // `context.getNameLocation(element)`: the tag name, after the `<`.
        out.report(&FRAGMENT_TAG_USAGE, e, f.elem(e).name_start, "Replace the <fragment> tag with FragmentContainerView.");
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call, K::Class, K::ObjectDeclaration, K::TypeAlias]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if f.tree.k(n) != K::Call {
            if out.is_enabled(&UNSAFE_REPEAT_ON_LIFECYCLE_DETECTOR) {
                supers::record(f, n, out);
            }
            return;
        }
        let Some(name) = callee_name(f, n) else { return };
        match name {
            b"setOnCancelListener" | b"setOnDismissListener" => dialog_callbacks(f, n, name, out),
            b"from" => layout_inflater(f, n, out),
            b"onBackPressed" => on_back_pressed(f, n, out),
            b"repeatOnLifecycle" => unsafe_repeat(f, n, out),
            b"PredictiveBackHandler" => no_collect(f, n, name, out),
            b"registerForActivityResult" => record_register_for_activity_result(f, n, out),
            _ => {}
        }
    }

    /// `PredictiveBackHandler` called through an import alias.
    fn wants_kt_file(&self) -> bool {
        true
    }

    fn kt_file(&self, f: &KtFile, out: &mut Sink) {
        for i in imports(f) {
            let Some(alias) = i.alias else { continue };
            if i.path != PREDICTIVE_BACK_HANDLER.as_bytes() || alias == b"PredictiveBackHandler" {
                continue;
            }
            for n in 0..f.tree.len() as u32 {
                if f.tree.k(n) == K::Call && callee_name(f, n) == Some(alias) && receiver(f, n).is_none() {
                    no_collect(f, n, alias, out);
                }
            }
        }
    }

    fn gradle_kinds(&self) -> &'static [K] {
        &[K::File, K::Call]
    }

    fn gradle_node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if f.tree.k(n) == K::File {
            if out.is_enabled(&FRAGMENT_GRADLE_CONFIGURATION) {
                fragment_testing_dependencies(f, out);
            }
            return;
        }
        if !out.is_enabled(&INVALID_FRAGMENT_VERSION_FOR_ACTIVITY_RESULT) {
            return;
        }
        if callee_name(f, n) != Some(b"api") || receiver(f, n).is_some() {
            return;
        }
        let Some(arg) = value_args(f, n).next().and_then(|a| arg_expression(f, a)) else { return };
        let Some(raw) = plain_string(f, arg) else { return };
        if let Ok(coords) = std::str::from_utf8(raw) {
            if is_fragment_version_below_1_3_0(coords) {
                out.fact(GRADLE_API_FRAG, n, f.span(n).0, b"", b"", b"", 0);
            }
        }
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        collect_unsafe_fragment_observers(cx, out);
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::NameRef, K::BinaryWithType]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let is_test = cx.is_test_source();
        match cx.f.tree.k(n) {
            K::BinaryWithType if out.is_enabled(&CONTEXT_CAST_TO_ACTIVITY) => check_context_cast(cx, n, out),
            K::Call => {
                if out.is_enabled(&LAUNCH_DURING_COMPOSITION) {
                    check_launch_during_composition(cx, n, out);
                }
                if !is_test {
                    if out.is_enabled(&USE_REQUIRE_INSTEAD_OF_GET) {
                        check_use_require_call(cx, n, out);
                    }
                    if out.is_enabled(&DETACH_AND_ATTACH_SAME_FRAGMENT) {
                        check_detach_attach(cx, n, out);
                    }
                }
            }
            K::NameRef => {
                if !is_test && out.is_enabled(&USE_REQUIRE_INSTEAD_OF_GET) {
                    check_use_require_ref(cx, n, out);
                }
            }
            _ => {}
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        finish_unsafe_repeat(p, out);
        finish_unsafe_fragment_observers(p, out);
        finish_invalid_fragment_version(p, out);
        finish_fragment_testing_dependencies(p, out);
    }
}

fn finish_unsafe_repeat(p: &Project, out: &mut ProjectSink) {
    let calls = p.own(UNSAFE_REPEAT);
    if calls.is_empty() {
        return;
    }
    let h = supers::Hierarchy::new(p);
    for c in calls {
        // `hasFragmentAsSuperType`: `DialogFragment` before `Fragment`, along the superclasses.
        let verdict = h.walk(p.s(c.a), c.n & supers::AMBIGUOUS != 0, |fq| match fq {
            b"androidx.fragment.app.DialogFragment" => Some(false),
            b"androidx.fragment.app.Fragment" => Some(true),
            _ => None,
        });
        if verdict == Some(true) {
            for _ in 0..(c.n >> 8) {
                out.report(&UNSAFE_REPEAT_ON_LIFECYCLE_DETECTOR, c, "The repeatOnLifecycle API should be used with viewLifecycleOwner");
            }
        }
    }
}

// --- DialogFragmentCallbacksDetector ---------------------------------------------------------

/// `OnCreateDialogIncorrectCallbackDetector`: lint visits each class whose first super name is
/// `DialogFragment` and walks the bodies of its methods named `onCreateDialog`, everything inside
/// included (lambdas, local functions, object literals). A call inside two such bodies (an object
/// literal that is itself such a class) is reported once for each.
fn dialog_callbacks(f: &KtFile, call: u32, name: &[u8], out: &mut Sink) {
    let msg = if name == b"setOnCancelListener" {
        "Use onCancel() instead of calling setOnCancelListener() from onCreateDialog()"
    } else {
        "Use onDismiss() instead of calling setOnDismissListener() from onCreateDialog()"
    };
    let mut child = call;
    let mut p = f.tree.parent_of(call);
    while let Some(a) = p {
        if f.tree.k(a) == K::Fun && f.name(a) == Some(b"onCreateDialog") && in_body(f, a, child) {
            if let Some(class) = f.tree.parent_of(a).filter(|&b| f.tree.k(b) == K::ClassBody).and_then(|b| f.tree.parent_of(b)) {
                if matches!(f.tree.k(class), K::Class | K::ObjectDeclaration) && first_super_name(f, class) == Some(DIALOG_FRAGMENT) {
                    for _ in 0..uast_visits(f, class) {
                        out.report(&DIALOG_FRAGMENT_CALLBACKS_DETECTOR, call, call_start(f, call), msg);
                    }
                }
            }
        }
        child = a;
        p = f.tree.parent_of(a);
    }
}

/// Whether `child` (a direct child of the function `fun`) is its body (`uastBody`).
fn in_body(f: &KtFile, fun: u32, child: u32) -> bool {
    body_block(f, fun) == Some(child) || body_expression(f, fun) == Some(child)
}

/// `KtClassOrObject.getSuperNames().firstOrNull()`: the referenced name of the first supertype
/// entry whose type is a user type (`a.b.C<T>` gives `C`), as written.
fn first_super_name<'a>(f: &KtFile<'a>, class: u32) -> Option<&'a [u8]> {
    let list = f.tree.child(class, K::SuperTypeList)?;
    for e in f.tree.children(list) {
        let Some(t) = f.tree.child(e, K::TypeReference) else { continue };
        let Some(ut) = f.tree.child(t, K::UserType) else { continue };
        if let Some(name) = f.tree.children(ut).filter(|&c| f.tree.k(c) == K::NameRef).last() {
            return Some(unquote(f.text(name)));
        }
    }
    None
}

fn unquote(t: &[u8]) -> &[u8] {
    if t.len() >= 2 && t[0] == b'`' && t[t.len() - 1] == b'`' {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

// --- UseGetLayoutInflater ----------------------------------------------------------------------

fn layout_inflater(f: &KtFile, call: u32, out: &mut Sink) {
    // `LayoutInflater.from(Context)`: the method of `android.view.LayoutInflater` with one parameter.
    let is_from = match receiver(f, call) {
        Some(r) => names_class(f, r, LAYOUT_INFLATER),
        None => refers_to(f, b"from", "android.view.LayoutInflater.from"),
    };
    if !is_from || f.tree.child(call, K::LambdaArgument).is_some() || value_args(f, call).count() != 1 {
        return;
    }
    // `node.getContainingUClass()?.superClassType?.presentableText == "DialogFragment"`.
    let Some(class) = f.tree.ancestor(call, &[K::Class, K::ObjectDeclaration, K::EnumEntry]) else { return };
    let sup = match f.tree.k(class) {
        // An enum constant's body is a class whose superclass is the enum.
        K::EnumEntry => {
            if f.tree.child(class, K::ClassBody).is_none() {
                return;
            }
            f.tree.ancestor(class, &[K::Class]).and_then(|e| f.name(e))
        }
        _ => superclass_simple_name(f, class),
    };
    if sup != Some(DIALOG_FRAGMENT) {
        return;
    }
    for _ in 0..uast_visits(f, call) {
        out.report(&USE_GET_LAYOUT_INFLATER, call, call_start(f, call), "Use of LayoutInflater.from(Context) detected. Consider using layoutInflater instead");
    }
}

/// The simple name of a class's superclass as written: the supertype called with arguments, or,
/// in a class with only secondary constructors, a supertype entry (only a class can be named
/// `DialogFragment` there).
fn superclass_simple_name<'a>(f: &KtFile<'a>, class: u32) -> Option<&'a [u8]> {
    let list = f.tree.child(class, K::SuperTypeList)?;
    let simple = |e: u32| -> Option<&'a [u8]> {
        let t = f.tree.child(e, K::TypeReference)?;
        let ut = f.tree.child(t, K::UserType)?;
        f.tree.children(ut).filter(|&c| f.tree.k(c) == K::NameRef).last().map(|n| unquote(f.text(n)))
    };
    if let Some(e) = f.tree.children(list).find(|&e| f.tree.k(e) == K::SuperTypeCallEntry) {
        return simple(e);
    }
    if f.tree.k(class) == K::Class && f.tree.child(class, K::PrimaryConstructor).is_none() && members(f, class).any(|m| f.tree.k(m) == K::SecondaryConstructor) {
        return f.tree.children(list).filter(|&e| f.tree.k(e) == K::SuperTypeEntry).filter_map(simple).find(|&s| s == DIALOG_FRAGMENT);
    }
    None
}

// --- InvalidUseOfOnBackPressed -----------------------------------------------------------------

fn on_back_pressed(f: &KtFile, call: u32, out: &mut Sink) {
    if is_variable_invoke(f, call) {
        return;
    }
    if nearest_uast_method(f, call).and_then(|m| f.name(m)) != Some(b"handledOnBackPressed") {
        return;
    }
    for _ in 0..uast_visits(f, call) {
        out.report(&INVALID_USE_OF_ON_BACK_PRESSED, call, call_start(f, call), "Should not call onBackPressed inside of OnBackPressedCallback.handledOnBackPressed");
    }
}

/// Whether an unqualified call invokes a variable of function type declared in scope in this file
/// (UAST's method name is then `invoke`, and lint's method-name dispatch does not see it).
pub(super) fn is_variable_invoke(f: &KtFile, call: u32) -> bool {
    if selector_parent(f, call).is_some() {
        return false;
    }
    let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return false };
    resolve(f, callee).is_some()
}

/// `getParentOfType<UMethod>()`: the nearest enclosing function UAST makes a method of. A local
/// or anonymous function is a lambda there; an accessor, a constructor (with its parameters'
/// defaults) and an `init` block are methods (`Some` of a node that is not a named function).
pub(super) fn nearest_uast_method(f: &KtFile, n: u32) -> Option<u32> {
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Fun if !is_local(f, a) && f.name(a).is_some() => return Some(a),
            K::PropertyAccessor | K::ClassInitializer | K::SecondaryConstructor | K::PrimaryConstructor => return Some(a),
            _ => {}
        }
        p = f.tree.parent_of(a);
    }
    None
}

// --- NoCollectCallFound ------------------------------------------------------------------------

fn no_collect(f: &KtFile, call: u32, name: &[u8], out: &mut Sink) {
    let is_pbh = match receiver(f, call) {
        None => refers_to(f, name, PREDICTIVE_BACK_HANDLER),
        Some(r) => name == b"PredictiveBackHandler" && f.tree.k(r) == K::DotQualified && f.text(r) == b"androidx.activity.compose",
    };
    if !is_pbh || is_variable_invoke(f, call) {
        return;
    }
    // `computeKotlinArgumentMapping`: `PredictiveBackHandler(enabled: Boolean = true, onBack: …)`.
    let mut back = None;
    let mut position = 0;
    for arg in value_args(f, call) {
        let Some(e) = arg_expression(f, arg) else { continue };
        let is_on_back = match f.tree.child(arg, K::ValueArgumentName) {
            Some(nm) => f.text(nm) == b"onBack",
            None => {
                position += 1;
                position == 2
            }
        };
        if is_on_back {
            back = Some(e);
        }
    }
    if let Some(l) = f.tree.child(call, K::LambdaArgument) {
        back = f.tree.first_child(l);
    }
    let Some(mut back) = back else { return };
    // UAST hands an annotated expression as the expression itself.
    while f.tree.k(back) == K::Annotated {
        match f.tree.children(back).find(|&c| f.tree.k(c) != K::AnnotationEntry && f.tree.k(c) != K::Annotation) {
            Some(e) => back = e,
            None => return,
        }
    }
    let report =|out: &mut Sink, at: u32, what: &str| {
        let msg = format!("You must call collect() on Flow {what}");
        for _ in 0..uast_visits(f, call) {
            out.report(&NO_COLLECT_CALL_FOUND, call, at, msg.clone());
        }
    };
    match f.tree.k(back) {
        // An anonymous function is a lambda in UAST, but not a `KtLambdaExpression`: no parameter
        // is found unreferenced, no reference is found, and the lambda's `name` is null.
        K::Fun if f.name(back).is_none() => report(out, f.span(back).0, "null"),
        K::Lambda => {
            let Some(lit) = f.tree.child(back, K::FunctionLiteral) else { return };
            match unreferenced_parameter(f, lit) {
                Unref::Unknown => {}
                Unref::Param(name, at) => report(out, at.unwrap_or(f.span(back).0), &String::from_utf8_lossy(name)),
                Unref::None => {
                    let refs = || f.tree.descendants(lit).filter(|&d| simple_name(f, d).is_some());
                    if refs().any(|d| matches!(simple_name(f, d), Some(b"collect" | b"collectIndexed" | b"collectLatest"))) {
                        return;
                    }
                    let at = refs().next().map_or(f.span(back).0, |d| f.span(d).0);
                    // `KtLambdaExpression.name` is null.
                    report(out, at, "null");
                }
            }
        }
        _ => {}
    }
}

/// `KtSimpleNameExpression.getReferencedName()` of a node that is one in PSI: a name reference,
/// an operation reference, a label, and the `this` / `super` reference.
fn simple_name<'a>(f: &KtFile<'a>, n: u32) -> Option<&'a [u8]> {
    match f.tree.k(n) {
        K::NameRef => Some(unquote(f.text(n))),
        K::OperationRef => Some(f.text(n)),
        K::LabelQualifier => {
            let t = f.text(n);
            Some(if t.first() == Some(&b'@') { &t[1..] } else { &t[..t.len().saturating_sub(1)] })
        }
        K::This => Some(b"this"),
        K::Super => Some(b"super"),
        _ => None,
    }
}

enum Unref<'a> {
    /// Every parameter is referenced (or there is none to look at).
    None,
    /// The first unreferenced parameter: its name and where it is declared (none for `it`).
    Param(&'a [u8], Option<u32>),
    /// Depends on how many parameters a nested lambda takes (its callee's type).
    Unknown,
}

/// `findUnreferencedParameters().firstOrNull()` for the `onBack` lambda (one parameter). A name
/// counts as referenced anywhere in the lambda, except inside a nested lambda that declares a
/// parameter of that name, or, for `it`, a nested lambda with an implicit `it`. Whether a nested
/// lambda without declared parameters has an implicit `it` depends on the function it is passed
/// to: when that decides the answer, greenlight does not report.
fn unreferenced_parameter<'a>(f: &KtFile<'a>, lit: u32) -> Unref<'a> {
    let Some(list) = f.tree.child(lit, K::ValueParameterList) else {
        return match referenced(f, lit, b"it") {
            Some(true) => Unref::None,
            Some(false) => Unref::Param(b"it", None),
            None => Unref::Unknown,
        };
    };
    for p in f.tree.children(list) {
        if f.tree.k(p) != K::ValueParameter || f.tree.child(p, K::DestructuringDeclaration).is_some() {
            continue;
        }
        let Some(name) = f.name(p) else { continue };
        match referenced(f, lit, name) {
            Some(true) => {}
            Some(false) => return Unref::Param(name, Some(f.span(p).0)),
            None => return Unref::Unknown,
        }
    }
    Unref::None
}

/// `isParameterReferenced(name)`; `None` when only lambdas of unknown arity stand between.
fn referenced(f: &KtFile, lit: u32, name: &[u8]) -> Option<bool> {
    let mut unknown = false;
    for d in f.tree.descendants(lit) {
        if simple_name(f, d) != Some(name) {
            continue;
        }
        let mut shadow = Some(false);
        let mut p = f.tree.parent_of(d);
        while let Some(a) = p {
            if a == lit {
                break;
            }
            if f.tree.k(a) == K::FunctionLiteral {
                match f.tree.child(a, K::ValueParameterList) {
                    Some(l) => {
                        let declares = f.tree.children(l).any(|q| f.tree.k(q) == K::ValueParameter && f.tree.child(q, K::DestructuringDeclaration).is_none() && f.name(q) == Some(name));
                        if declares {
                            shadow = Some(true);
                            break;
                        }
                    }
                    None if name == b"it" => shadow = shadow.and(None),
                    None => {}
                }
            }
            p = f.tree.parent_of(a);
        }
        match shadow {
            Some(false) => return Some(true),
            Some(true) => {}
            None => unknown = true,
        }
    }
    if unknown {
        None
    } else {
        Some(false)
    }
}

// --- UnsafeRepeatOnLifecycleDetector -----------------------------------------------------------

fn unsafe_repeat(f: &KtFile, call: u32, out: &mut Sink) {
    if !out.is_enabled(&UNSAFE_REPEAT_ON_LIFECYCLE_DETECTOR) || is_variable_invoke(f, call) {
        return;
    }
    // In a lifecycle function that has the view.
    let Some(method) = nearest_uast_method(f, call) else { return };
    if f.tree.k(method) != K::Fun || !matches!(f.name(method), Some(b"onCreateView" | b"onViewCreated" | b"onActivityCreated" | b"onViewStateRestored")) {
        return;
    }
    // `node.getParentOfType<UCallExpression>()?.receiver`, then the enclosing expressions' text.
    let Some(outer) = f.tree.ancestor(call, &[K::Call]) else { return };
    if receiver(f, outer).is_some() && mentions_view_lifecycle_owner(top_expression_text(f, outer)) {
        return;
    }
    let Some(class) = f.tree.ancestor(call, &[K::Class, K::ObjectDeclaration]) else { return };
    if f.tree.k(class) == K::Class && is_interface(f, class) {
        return;
    }
    let mut enc = Vec::new();
    let ambiguous = supers::encode_superclass(f, class, &mut enc);
    let times = uast_visits(f, call) as u64;
    out.fact(UNSAFE_REPEAT, call, call_start(f, call), &enc, b"", b"", (times << 8) | if ambiguous { supers::AMBIGUOUS } else { 0 });
}

/// The text of the outermost UAST expression around `n` (the walk up through
/// `getParentOfType<UExpression>()` stops at the first that mentions `viewLifecycleOwner`, and each
/// expression's text contains its children's, so the outermost one decides).
fn top_expression_text<'a>(f: &KtFile<'a>, n: u32) -> &'a [u8] {
    let mut top = n;
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        let k = f.tree.k(a);
        let expr = match k {
            // A named member function, a class and its body are declarations, not expressions; a
            // local function or property is a `UDeclarationsExpression` (without text: skipped
            // too, its block holds it).
            K::Fun => f.name(a).is_none(),
            _ => is_expression(k),
        };
        if expr {
            top = a;
        }
        p = f.tree.parent_of(a);
    }
    f.text(top)
}

/// `contains("viewLifecycleOwner", ignoreCase = true) || contains("getViewLifecycleOwner", …)`
/// (the second is in the first). Kotlin's `Char.equals(ignoreCase)`: equal upper cases, or equal
/// lower cases of the upper cases, so `İ` and `ı` match `i`.
fn mentions_view_lifecycle_owner(text: &[u8]) -> bool {
    const NEEDLE: &[u8] = b"viewlifecycleowner";
    'start: for i in 0..text.len() {
        let mut at = i;
        for &n in NEEDLE {
            let Some(&b) = text.get(at) else { return false };
            if b.to_ascii_lowercase() == n {
                at += 1;
            } else if n == b'i' && b == 0xC4 && matches!(text.get(at + 1), Some(0xB0 | 0xB1)) {
                // `İ` (U+0130) and `ı` (U+0131), in UTF-8.
                at += 2;
            } else {
                continue 'start;
            }
        }
        return true;
    }
    false
}

// --- class hierarchy across the project ----------------------------------------------------------

/// Superclass chains through the project's Kotlin classes and known library classes.
pub(super) mod supers {
    use super::*;
    use std::collections::HashMap;

    /// A named class or object (`a` = fully qualified name, `b` = its superclass as
    /// `encode_superclass` writes it, `n` = `INTERFACE` / `AMBIGUOUS`).
    pub const CLASS: u16 = 0;
    /// A typealias (`a` = fully qualified name, `b` = its target, encoded the same way).
    pub const ALIAS: u16 = 1;
    pub const INTERFACE: u64 = 1;
    /// The superclass is one of several supertype entries written without a constructor call (a
    /// class with only secondary constructors): `b` lists them, separated by line ends.
    pub const AMBIGUOUS: u64 = 2;

    /// Library classes and their superclasses (javap on fragment 1.9.1, activity 1.13.0, core
    /// 1.19.1, appcompat 1.7.1, material 1.12.0, preference 1.2.1, navigation-fragment 2.9.6);
    /// `None`: a root as far as these checks go (no Fragment or ComponentActivity above).
    pub const LIBRARY: &[(&str, Option<&str>)] = &[
        ("androidx.fragment.app.Fragment", None),
        ("androidx.fragment.app.DialogFragment", Some("androidx.fragment.app.Fragment")),
        ("androidx.fragment.app.ListFragment", Some("androidx.fragment.app.Fragment")),
        ("androidx.appcompat.app.AppCompatDialogFragment", Some("androidx.fragment.app.DialogFragment")),
        ("com.google.android.material.bottomsheet.BottomSheetDialogFragment", Some("androidx.appcompat.app.AppCompatDialogFragment")),
        ("androidx.preference.PreferenceFragmentCompat", Some("androidx.fragment.app.Fragment")),
        ("androidx.preference.PreferenceDialogFragmentCompat", Some("androidx.fragment.app.DialogFragment")),
        ("androidx.navigation.fragment.NavHostFragment", Some("androidx.fragment.app.Fragment")),
        ("android.app.Activity", None),
        ("androidx.core.app.ComponentActivity", Some("android.app.Activity")),
        ("androidx.activity.ComponentActivity", Some("androidx.core.app.ComponentActivity")),
        ("androidx.fragment.app.FragmentActivity", Some("androidx.activity.ComponentActivity")),
        ("androidx.appcompat.app.AppCompatActivity", Some("androidx.fragment.app.FragmentActivity")),
        ("kotlin.Any", None),
        ("java.lang.Object", None),
    ];

    /// Record a named class, object or typealias for `Hierarchy`. Every one is recorded, those
    /// without supertypes too: a name the project declares hides one a `*` import would bring.
    pub fn record(f: &KtFile, n: u32, out: &mut Sink) {
        if f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::ObjectLiteral) {
            return;
        }
        let mut fq = Vec::new();
        if !qualified_name(f, n, &mut fq) {
            return;
        }
        let mut b = Vec::new();
        let at = f.name_node(n).map_or(f.span(n).0, |nm| f.span(nm).0);
        if f.tree.k(n) == K::TypeAlias {
            if let Some(ut) = f.tree.child(n, K::TypeReference).and_then(|t| f.tree.child(t, K::UserType)) {
                encode(f, n, ut, &mut b);
            }
            out.fact(ALIAS, n, at, &fq, &b, b"", 0);
            return;
        }
        let interface = f.tree.k(n) == K::Class && is_interface(f, n);
        let ambiguous = !interface && encode_superclass(f, n, &mut b);
        let flags = if interface { INTERFACE } else { 0 } | if ambiguous { AMBIGUOUS } else { 0 };
        out.fact(CLASS, n, at, &fq, &b, b"", flags);
    }

    /// The superclass of a class or object, as candidate names (see `encode`). True when it is
    /// one of several entries written without a call (a class with only secondary
    /// constructors), each listed on its own line. Empty: no superclass but `Any`.
    pub fn encode_superclass(f: &KtFile, class: u32, out: &mut Vec<u8>) -> bool {
        let Some(list) = f.tree.child(class, K::SuperTypeList) else { return false };
        let user_type = |e: u32| f.tree.child(e, K::TypeReference).and_then(|t| f.tree.child(t, K::UserType));
        if let Some(e) = f.tree.children(list).find(|&e| f.tree.k(e) == K::SuperTypeCallEntry) {
            if let Some(ut) = user_type(e) {
                encode(f, class, ut, out);
            }
            return false;
        }
        let secondary_only = f.tree.k(class) == K::Class && f.tree.child(class, K::PrimaryConstructor).is_none() && members(f, class).any(|m| f.tree.k(m) == K::SecondaryConstructor);
        if !secondary_only {
            return false;
        }
        for e in f.tree.children(list).filter(|&e| f.tree.k(e) == K::SuperTypeEntry) {
            if let Some(ut) = user_type(e) {
                if !out.is_empty() {
                    out.push(b'\n');
                }
                encode(f, class, ut, out);
            }
        }
        true
    }

    /// The fully qualified name of a class, object or typealias; false for one declared inside a
    /// function or an object literal.
    fn qualified_name(f: &KtFile, n: u32, out: &mut Vec<u8>) -> bool {
        let mut parts: Vec<&[u8]> = Vec::new();
        let mut cur = Some(n);
        while let Some(c) = cur {
            match f.tree.k(c) {
                K::Class | K::ObjectDeclaration | K::TypeAlias => match f.name(c) {
                    Some(name) => parts.push(name),
                    None if f.tree.k(c) == K::ObjectDeclaration && is_companion(f, c) => parts.push(b"Companion"),
                    None => return false,
                },
                K::Fun | K::Lambda | K::PropertyAccessor | K::ObjectLiteral | K::Block => return false,
                _ => {}
            }
            cur = f.tree.parent_of(c);
        }
        out.extend_from_slice(package_name(f));
        for p in parts.iter().rev() {
            if !out.is_empty() {
                out.push(b'.');
            }
            out.extend_from_slice(p);
        }
        true
    }

    /// A user type as its candidate fully qualified names, best first, separated by spaces, each
    /// led by `D` (an explicit import: that or nothing) or `C` (taken if the project declares it
    /// or it is a known library class): enclosing classes' nested classes, the import, the name
    /// as written if qualified, the file's package, `*` imports.
    fn encode(f: &KtFile, at: u32, ut: u32, out: &mut Vec<u8>) {
        let mut path = Vec::new();
        user_type_path(f, ut, &mut path);
        if path.is_empty() {
            return;
        }
        let first_end = path.iter().position(|&b| b == b'.').unwrap_or(path.len());
        let put = |kind: u8, prefix: &[u8], name: &[u8], out: &mut Vec<u8>| {
            if out.last().is_some_and(|&b| b != b'\n') {
                out.push(b' ');
            }
            out.push(kind);
            out.extend_from_slice(prefix);
            if !prefix.is_empty() {
                out.push(b'.');
            }
            out.extend_from_slice(name);
        };
        let mut c = f.tree.parent_of(at);
        while let Some(o) = c {
            if matches!(f.tree.k(o), K::Class | K::ObjectDeclaration) {
                let mut fq = Vec::new();
                if qualified_name(f, o, &mut fq) {
                    put(b'C', &fq, &path, out);
                }
            }
            c = f.tree.parent_of(o);
        }
        let (first, rest) = path.split_at(first_end);
        if let Some(i) = imports(f).find(|i| !i.star && i.local_name() == first) {
            let mut full = i.path.to_vec();
            full.extend_from_slice(rest);
            put(b'D', b"", &full, out);
            return;
        }
        if first_end < path.len() {
            put(b'C', b"", &path, out);
        }
        put(b'C', package_name(f), &path, out);
        for i in imports(f).filter(|i| i.star) {
            put(b'C', i.path, &path, out);
        }
    }

    /// `a.b.C` of the user type `a.b.C<Int>`.
    fn user_type_path(f: &KtFile, ut: u32, out: &mut Vec<u8>) {
        for c in f.tree.children(ut) {
            match f.tree.k(c) {
                K::UserType => user_type_path(f, c, out),
                K::NameRef => {
                    if !out.is_empty() {
                        out.push(b'.');
                    }
                    out.extend_from_slice(unquote(f.text(c)));
                }
                _ => {}
            }
        }
    }

    pub struct Hierarchy<'p> {
        p: &'p Project<'p>,
        classes: HashMap<&'p [u8], &'p Fact>,
        aliases: HashMap<&'p [u8], &'p Fact>,
    }

    enum Step<'p> {
        Class(&'p [u8]),
        Unknown,
    }

    impl<'p> Hierarchy<'p> {
        pub fn new(p: &'p Project<'p>) -> Self {
            let mut classes = HashMap::new();
            for c in p.own(CLASS) {
                classes.entry(p.s(c.a)).or_insert(c);
            }
            let mut aliases = HashMap::new();
            for a in p.own(ALIAS) {
                aliases.entry(p.s(a.a)).or_insert(a);
            }
            Hierarchy { p, classes, aliases }
        }

        /// Walk the superclass chain from an encoded superclass, asking `stop` about each class
        /// met; its first answer is the result. `None` when the chain ends (`Any`) without an
        /// answer or leaves what greenlight knows.
        pub fn walk(&self, enc: &'p [u8], ambiguous: bool, stop: impl Fn(&[u8]) -> Option<bool>) -> Option<bool> {
            let mut enc = enc;
            let mut ambiguous = ambiguous;
            for _ in 0..64 {
                let fq = if ambiguous {
                    // A class has one superclass: an entry known to be a class is it (the others
                    // are interfaces, whether greenlight knows them or not).
                    let mut found = None;
                    for entry in enc.split(|&b| b == b'\n') {
                        if let Step::Class(fq) = self.resolve(entry, 0) {
                            if self.classes.get(fq).is_some_and(|c| c.n & INTERFACE != 0) {
                                continue;
                            }
                            found = Some(fq);
                            break;
                        }
                    }
                    match found {
                        Some(fq) => fq,
                        None => return None,
                    }
                } else {
                    if enc.is_empty() {
                        return None;
                    }
                    match self.resolve(enc, 0) {
                        Step::Class(fq) => fq,
                        Step::Unknown => return None,
                    }
                };
                if let Some(v) = stop(fq) {
                    return Some(v);
                }
                if let Some(c) = self.classes.get(fq) {
                    if c.n & INTERFACE != 0 {
                        return None;
                    }
                    enc = self.p.s(c.b);
                    ambiguous = c.n & AMBIGUOUS != 0;
                    continue;
                }
                // A library class: on along the table (it never leads back into the project).
                let mut lib = fq;
                loop {
                    match LIBRARY.iter().find(|(name, _)| name.as_bytes() == lib) {
                        Some((_, Some(sup))) => lib = sup.as_bytes(),
                        _ => return None,
                    }
                    if let Some(v) = stop(lib) {
                        return Some(v);
                    }
                }
            }
            None
        }

        /// The class an encoded type names, following typealiases.
        fn resolve(&self, enc: &'p [u8], depth: u32) -> Step<'p> {
            if depth > 16 {
                return Step::Unknown;
            }
            for cand in enc.split(|&b| b == b' ') {
                let Some((&kind, fq)) = cand.split_first() else { continue };
                if let Some(a) = self.aliases.get(fq) {
                    return self.resolve(self.p.s(a.b), depth + 1);
                }
                let known = self.classes.contains_key(fq) || LIBRARY.iter().any(|(n, _)| n.as_bytes() == fq);
                if known {
                    return Step::Class(fq);
                }
                if kind == b'D' {
                    return Step::Unknown;
                }
            }
            Step::Unknown
        }
    }
}

// --- UnsafeFragmentLifecycleObserverDetector ---------------------------------------------------

const OBS_LIFECYCLE_METHODS: &[&str] = &[
    "onCreateView",
    "onViewCreated",
    "onActivityCreated",
    "onViewStateRestored",
];

const OBS_MAX_RECURSION_DEPTH: usize = 20;

fn obs_method_key(file: u32, decl_idx: u32) -> String {
    format!("M:{file}:{decl_idx}")
}

fn obs_enclosing_named_class_fq<'a>(cx: &Typed<'_, 'a>, node: u32) -> Option<&'a str> {
    let f = cx.f;
    let mut cur = f.tree.parent_of(node);
    while let Some(p) = cur {
        match f.tree.k(p) {
            K::ObjectLiteral => return None,
            K::Class | K::ObjectDeclaration => {
                return cx.sem.fs.decls.iter().find(|d| d.node == p).map(|d| d.fq.as_ref());
            }
            K::EnumEntry => return None,
            _ => {}
        }
        cur = f.tree.parent_of(p);
    }
    None
}

fn is_composable_sig(cx: &mut Typed, sig: &crate::sem::Sig) -> bool {
    if let Some(anns) = cx.own_method_anns(sig) {
        return anns.iter().any(|a| a.fq.as_ref() == COMPOSABLE_ANN_FQCN);
    }
    if let Some(id) = sig.decl {
        return cx.written_annotations(id).iter().any(|a| a.as_ref() == "Composable" || a.as_ref() == COMPOSABLE_ANN_FQCN);
    }
    false
}

fn find_unsafe_observer_issue(cx: &mut Typed, sig: &crate::sem::Sig) -> Option<u64> {
    match sig.name.as_ref() {
        "observe" => {
            if sig.member && cx.is_subclass_of(&sig.owner, LIVE_DATA_FQCN) {
                return Some(0);
            }
            if sig.owner.as_ref() == LIVE_DATA_KT_FQCN {
                return Some(0);
            }
            if !sig.member
                && sig.owner.as_ref() == "androidx.lifecycle"
                && sig.recv.as_ref().and_then(ty::fq_of).is_some_and(|r| cx.is_subclass_of(r, LIVE_DATA_FQCN))
            {
                return Some(0);
            }
            None
        }
        "addCallback" => {
            if sig.member && cx.is_subclass_of(&sig.owner, ON_BACK_PRESSED_DISPATCHER_FQCN) {
                Some(1)
            } else {
                None
            }
        }
        "addMenuProvider" => {
            if sig.member && (cx.is_subclass_of(&sig.owner, MENU_HOST_FQCN) || cx.is_subclass_of(&sig.owner, MENU_HOST_HELPER_FQCN)) {
                Some(2)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn is_interesting_observer_call(cx: &mut Typed, call: u32, callee: &super::types::Callee, enclosing_fq: Option<&str>) -> bool {
    let f = cx.f;
    if let Some(cls_fq) = enclosing_fq {
        let same_recv = match receiver(f, call) {
            Some(r) => {
                let rty = cx.sem.type_of(r);
                ty::fq_of(&rty) == Some(cls_fq)
            }
            None => {
                if callee.sig.member {
                    cx.is_subclass_of(cls_fq, &callee.sig.owner)
                } else if let Some(recv_ty) = callee.sig.recv.as_ref() {
                    ty::fq_of(recv_ty).is_some_and(|rfq| cx.is_subclass_of(cls_fq, rfq))
                } else {
                    false
                }
            }
        };
        if same_recv {
            return true;
        }
    }
    for arg in value_args(f, call) {
        if let Some(expr) = arg_expression(f, arg) {
            let aty = cx.sem.type_of(expr);
            if ty::fq_of(&aty).is_some_and(|fq| cx.is_subclass_of(fq, FRAGMENT_FQCN)) {
                return true;
            }
        }
    }
    false
}

fn collect_unsafe_fragment_observers(cx: &mut Typed, out: &mut Sink) {
    if cx.is_test_source() {
        return;
    }
    if !(out.is_enabled(&FRAGMENT_LIVE_DATA_OBSERVE)
        || out.is_enabled(&FRAGMENT_BACK_PRESSED_CALLBACK)
        || out.is_enabled(&FRAGMENT_ADD_MENU_PROVIDER))
    {
        return;
    }

    // `finish_unsafe_fragment_observers` returns immediately if no project class has a `Fragment`
    // lifecycle root (`OBS_ROOT`), so compute project-wide root presence once and skip all files
    // when none exist.
    let has_roots = match cx.shared().has_fragment_obs_roots.get() {
        Some(&b) => b,
        None => {
            let mut candidates: Vec<Box<str>> = Vec::new();
            for fs in &cx.sem.w.files {
                for d in &fs.decls {
                    if d.kind == DeclKind::Fun && d.parent != NONE && OBS_LIFECYCLE_METHODS.contains(&d.name.as_ref()) {
                        let owner = &fs.decls[d.parent as usize];
                        if matches!(owner.kind, DeclKind::Class | DeclKind::Object) {
                            candidates.push(owner.fq.clone());
                        }
                    }
                }
            }
            let found = candidates.iter().any(|fq| cx.is_subclass_of(fq, FRAGMENT_FQCN));
            let _ = cx.shared().has_fragment_obs_roots.set(found);
            found
        }
    };
    if !has_roots {
        return;
    }

    let fs = cx.sem.fs;
    let engine_file = fs.file;
    let f = cx.f;

    // Collect (decl_idx, node, body_node) for every function declaration in this file.
    let mut funs: Vec<(u32, u32, u32)> = Vec::new();
    for (idx, d) in fs.decls.iter().enumerate() {
        if d.kind != DeclKind::Fun || d.node >= f.tree.len() {
            continue;
        }
        let body = body_block(f, d.node).or_else(|| body_expression(f, d.node));
        if let Some(b) = body {
            funs.push((idx as u32, d.node, b));
        }
        // Record Fragment lifecycle roots (`applicableSuperClasses = [Fragment]`).
        if d.parent != NONE && OBS_LIFECYCLE_METHODS.contains(&d.name.as_ref()) {
            let owner = &fs.decls[d.parent as usize];
            if matches!(owner.kind, DeclKind::Class | DeclKind::Object)
                && cx.is_subclass_of(&owner.fq, FRAGMENT_FQCN)
            {
                let key = obs_method_key(engine_file, idx as u32);
                out.fact(OBS_ROOT, d.node, f.span(d.node).0, key.as_bytes(), owner.name.as_bytes(), d.name.as_bytes(), 0);
            }
        }
    }

    for (decl_idx, _fun_node, body) in funs {
        let caller_key = obs_method_key(engine_file, decl_idx);
        for node in f.tree.descendants(body) {
            if f.tree.k(node) != K::Call {
                continue;
            }
            if callee_name(f, node) == Some(b"setContent") {
                continue;
            }
            let Ok(callees) = cx.callees(node) else { continue };
            if callees.is_empty() {
                continue;
            }
            if callees.iter().any(|c| is_composable_sig(cx, &c.sig)) {
                continue;
            }

            // Check if this call is one of the 5 UNSAFE_METHODS.
            let mut unsafe_kind: Option<u64> = None;
            let mut all_same_unsafe = true;
            for c in &callees {
                match find_unsafe_observer_issue(cx, &c.sig) {
                    Some(k) => match unsafe_kind {
                        None => unsafe_kind = Some(k),
                        Some(prev) if prev == k => {}
                        Some(_) => {
                            all_same_unsafe = false;
                            break;
                        }
                    },
                    None => {
                        all_same_unsafe = false;
                        break;
                    }
                }
            }

            let enclosing_fq = obs_enclosing_named_class_fq(cx, node).map(str::to_string);

            if let Some(issue_kind) = unsafe_kind.filter(|_| all_same_unsafe) {
                // Only consider overloads whose parameters match the call's arguments (e.g. a
                // Kotlin extension overload with named args vs a Java member overload).
                let mut matched_arg: Option<(u32, bool)> = None;
                let mut applicable = 0usize;
                let mut consistent = true;
                for c in &callees {
                    let Some(mapped) = cx.arguments(node, c) else {
                        continue;
                    };
                    applicable += 1;
                    let mut found: Option<(u32, bool)> = None;
                    for (arg_expr, pidx) in mapped {
                        let Some(param) = c.sig.params.get(pidx) else { continue };
                        let pty = subst(&param.ty, &c.env);
                        if !ty::fq_of(&pty).is_some_and(|fq| cx.is_subclass_of(fq, LIFECYCLE_OWNER_FQCN)) {
                            continue;
                        }
                        let aty = cx.sem.type_of(arg_expr);
                        let Some(arg_fq) = ty::fq_of(&aty) else { continue };
                        if cx.is_subclass_of(arg_fq, FRAGMENT_FQCN) && !cx.is_subclass_of(arg_fq, DIALOG_FRAGMENT_FQCN) {
                            let same_class = enclosing_fq.as_deref() == Some(arg_fq);
                            found = Some((arg_expr, same_class));
                            break;
                        }
                    }
                    match (matched_arg, found) {
                        (None, Some(x)) if applicable == 1 => matched_arg = Some(x),
                        (Some(a), Some(b)) if a == b => {}
                        _ => {
                            consistent = false;
                            break;
                        }
                    }
                }
                if consistent && applicable > 0 {
                    if let Some((arg_expr, same_class)) = matched_arg {
                        let method_name = callees[0].sig.name.as_bytes();
                        let (rep_node, rep_off) = if same_class {
                            (arg_expr, f.span(arg_expr).0)
                        } else {
                            (node, call_start(f, node))
                        };
                        let packed = (issue_kind << 1) | u64::from(same_class);
                        out.fact(OBS_UNSAFE, rep_node, rep_off, caller_key.as_bytes(), method_name, b"", packed);
                        continue;
                    }
                }
            }

            // Otherwise, if interesting and resolves to a single project function, emit call edge.
            if callees.len() == 1 {
                let c = &callees[0];
                if let Some((cfi, cdi)) = c.sig.decl {
                    if is_interesting_observer_call(cx, node, c, enclosing_fq.as_deref()) {
                        let callee_file = cx.sem.w.files[cfi as usize].file;
                        let callee_key = obs_method_key(callee_file, cdi);
                        out.fact(OBS_CALL_EDGE, node, f.span(node).0, caller_key.as_bytes(), callee_key.as_bytes(), b"", node as u64);
                    }
                }
            }
        }
    }
}

enum ObsEvent<'p> {
    Call(&'p Fact),
    Unsafe(&'p Fact),
}

impl<'p> ObsEvent<'p> {
    fn off(&self) -> u32 {
        match self {
            ObsEvent::Call(f) | ObsEvent::Unsafe(f) => f.off,
        }
    }
}

fn finish_unsafe_fragment_observers(p: &Project, out: &mut ProjectSink) {
    let roots = p.own(OBS_ROOT);
    if roots.is_empty() {
        return;
    }
    let edges = p.own(OBS_CALL_EDGE);
    let unsafes = p.own(OBS_UNSAFE);
    if unsafes.is_empty() {
        return;
    }

    let mut events: HashMap<&[u8], Vec<ObsEvent<'_>>> = HashMap::new();
    for e in edges {
        events.entry(p.s(e.a)).or_default().push(ObsEvent::Call(e));
    }
    for u in unsafes {
        events.entry(p.s(u.a)).or_default().push(ObsEvent::Unsafe(u));
    }
    for list in events.values_mut() {
        list.sort_by_key(|ev| ev.off());
    }

    // Group roots by file (matching `afterCheckFile` clearing `reportedLocation`).
    let mut by_file: HashMap<u32, Vec<&Fact>> = HashMap::new();
    for r in roots {
        by_file.entry(r.file).or_default().push(r);
    }
    let mut file_ids: Vec<u32> = by_file.keys().copied().collect();
    file_ids.sort_unstable();

    for fid in file_ids {
        let mut file_roots = by_file.remove(&fid).unwrap();
        file_roots.sort_by_key(|r| r.off);
        let mut reported_location: HashSet<(u32, u32)> = HashSet::new();
        for root in file_roots {
            let origin_cls = std::str::from_utf8(p.s(root.b)).unwrap_or("");
            let origin_method = std::str::from_utf8(p.s(root.c)).unwrap_or("");
            let mut visited_calls: HashSet<(u32, u64)> = HashSet::new();
            dfs_unsafe_observers(
                p,
                p.s(root.a),
                origin_cls,
                origin_method,
                &events,
                &mut visited_calls,
                &mut reported_location,
                out,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn dfs_unsafe_observers<'p>(
    p: &'p Project<'p>,
    method_key: &'p [u8],
    origin_cls: &str,
    origin_method: &str,
    events: &HashMap<&'p [u8], Vec<ObsEvent<'p>>>,
    visited_calls: &mut HashSet<(u32, u64)>,
    reported_location: &mut HashSet<(u32, u32)>,
    out: &mut ProjectSink,
) {
    let Some(list) = events.get(method_key) else { return };
    for ev in list {
        match ev {
            ObsEvent::Unsafe(u) => {
                if !reported_location.insert((u.file, u.off)) {
                    continue;
                }
                let issue = match u.n >> 1 {
                    0 => &FRAGMENT_LIVE_DATA_OBSERVE,
                    1 => &FRAGMENT_BACK_PRESSED_CALLBACK,
                    _ => &FRAGMENT_ADD_MENU_PROVIDER,
                };
                if !out.is_enabled(issue) {
                    continue;
                }
                let same_class = (u.n & 1) != 0;
                if same_class {
                    out.report(issue, u, "Use viewLifecycleOwner as the LifecycleOwner.");
                } else {
                    let call_name = std::str::from_utf8(p.s(u.b)).unwrap_or("");
                    out.report(
                        issue,
                        u,
                        format!("Unsafe call to {call_name} with Fragment instance as LifecycleOwner from {origin_cls}.{origin_method}."),
                    );
                }
            }
            ObsEvent::Call(edge) => {
                let call_id = (edge.file, edge.n);
                if visited_calls.contains(&call_id) || visited_calls.len() > OBS_MAX_RECURSION_DEPTH {
                    continue;
                }
                visited_calls.insert(call_id);
                dfs_unsafe_observers(
                    p,
                    p.s(edge.b),
                    origin_cls,
                    origin_method,
                    events,
                    visited_calls,
                    reported_location,
                    out,
                );
                visited_calls.remove(&call_id);
            }
        }
    }
}

// --- UseRequireInsteadOfGet --------------------------------------------------------------------

const REQUIRABLE_METHODS: &[&str] = &[
    "getArguments",
    "getContext",
    "getActivity",
    "getFragmentManager",
    "getHost",
    "getParentFragment",
    "getView",
];

const REQUIRABLE_REFERENCES: &[&str] = &[
    "arguments",
    "context",
    "activity",
    "fragmentManager",
    "host",
    "parentFragment",
    "view",
];

const KNOWN_NULLCHECKS: &[&str] = &["checkNotNull", "requireNonNull"];

fn check_use_require_call(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let Some(name_bytes) = callee_name(f, call) else { return };
    let Ok(name_str) = std::str::from_utf8(name_bytes) else { return };
    if !REQUIRABLE_METHODS.contains(&name_str) {
        return;
    }
    let Ok(callees) = cx.callees(call) else { return };
    if callees.is_empty() {
        return;
    }
    let method_name = callees[0].sig.name.clone();
    if !callees.iter().all(|c| {
        c.sig.member
            && c.sig.kind == SigKind::Fun
            && c.sig.name == method_name
            && REQUIRABLE_METHODS.contains(&c.sig.name.as_ref())
            && cx.is_subclass_of(&c.sig.owner, FRAGMENT_FQCN)
    }) {
        return;
    }
    let original_name = format!("{method_name}()");
    check_use_require_issue(cx, call, &method_name, &original_name, out);
}

fn check_use_require_ref(cx: &mut Typed, n: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let ident_bytes = unquote(f.text(n));
    let Ok(ident) = std::str::from_utf8(ident_bytes) else { return };
    if !REQUIRABLE_REFERENCES.contains(&ident) {
        return;
    }
    if let Some(p) = tree.parent_of(n) {
        match tree.k(p) {
            K::Call if tree.first_child(p) == Some(n) => return,
            K::UserType
            | K::PackageDirective
            | K::ImportDirective
            | K::ValueArgumentName
            | K::LabelQualifier
            | K::Labeled
            | K::CallableRef => return,
            _ => {}
        }
    }

    let parent = skip_parens_up(f, n);
    if let Some(q) = parent.filter(|&p| matches!(tree.k(p), K::DotQualified | K::SafeQualified)) {
        let Some(recv) = tree.first_child(q) else { return };
        let rty = match cx.sem.type_of(recv) {
            Ty::Unknown if tree.k(recv) == K::NameRef => resolve_unqualified_java_getter_type(cx, recv),
            t => t,
        };
        // `evaluator.findClass(it.canonicalText)` returns null for parameterized types.
        let Ty::Class { fq, args, .. } = &rty else { return };
        if !args.is_empty() || !cx.is_subclass_of(fq, FRAGMENT_FQCN) {
            return;
        }
        check_use_require_issue(cx, q, ident, ident, out);
    } else {
        // `resolved.toUElement() is ULocalVariable`: local val/var (not parameter).
        if let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(n, ident_bytes) {
            if tree.k(decl) != K::ValueParameter {
                return;
            }
        }
        let Some(cls) = tree.ancestor(n, &[K::Class, K::ObjectDeclaration, K::ObjectLiteral]) else {
            return;
        };
        if !cx.class_node_is_subclass_of(cls, FRAGMENT_FQCN) {
            return;
        }
        check_use_require_issue(cx, n, ident, ident, out);
    }
}

/// Resolves the return type of an unqualified synthetic Java getter on an enclosing class's
/// implicit `this` (e.g. `parentFragment` -> `getParentFragment()`, `parentFragmentManager` ->
/// `getParentFragmentManager()`), when `Sem::resolve_value` did not find a local/property.
fn resolve_unqualified_java_getter_type(cx: &mut Typed, name_ref: u32) -> Ty {
    let f = cx.f;
    let ident = unquote(f.text(name_ref));
    if !matches!(cx.sem.resolve_value(name_ref, ident), Val::Unknown(_)) {
        return Ty::Unknown;
    }
    let Ok(n) = std::str::from_utf8(ident) else { return Ty::Unknown };
    let getter = match n.as_bytes() {
        [b'i', b's', c, ..] if c.is_ascii_uppercase() => n.to_string(),
        [c, ..] if c.is_ascii_lowercase() => format!("get{}{}", (*c as char).to_ascii_uppercase(), &n[1..]),
        _ => return Ty::Unknown,
    };
    let mut cur = f.tree.parent_of(name_ref);
    while let Some(a) = cur {
        if matches!(f.tree.k(a), K::Class | K::ObjectDeclaration | K::ObjectLiteral) {
            let (supers, _) = cx.sem.node_supers(a);
            for sup in supers {
                let (mems, _) = cx.sem.members(&sup, &getter);
                if let Some(m) = mems.into_iter().find(|m| {
                    m.sig.kind == SigKind::Fun
                        && m.sig.params.is_empty()
                        && m.sig.decl.is_none()
                        && m.sig.flags & crate::sem::stub::flag::STATIC == 0
                }) {
                    return subst(&m.sig.ret, &m.env);
                }
            }
        }
        cur = f.tree.parent_of(a);
    }
    Ty::Unknown
}

fn skip_parens_up(f: &KtFile, n: u32) -> Option<u32> {
    let mut cur = f.tree.parent_of(n)?;
    while f.tree.k(cur) == K::Parenthesized {
        cur = f.tree.parent_of(cur)?;
    }
    Some(cur)
}

/// Parent in UAST, skipping `K::ValueArgument` / `K::ValueArgumentList` / `K::LambdaArgument`
/// wrapper nodes so an argument expression's parent is directly its `K::Call`.
fn uast_parent(f: &KtFile, n: u32) -> Option<u32> {
    let p = f.tree.parent_of(n)?;
    match f.tree.k(p) {
        K::ValueArgument => {
            let list = f.tree.parent_of(p)?;
            if f.tree.k(list) == K::ValueArgumentList {
                f.tree.parent_of(list)
            } else {
                Some(list)
            }
        }
        K::LambdaArgument => f.tree.parent_of(p),
        _ => Some(p),
    }
}

/// `LintUtilsKt.getNearestNonQualifiedReferenceParent` followed by `skipParenthesizedExprUp`.
fn nearest_non_qualified_parent_skip_parens(f: &KtFile, n: u32) -> Option<u32> {
    let mut cur = uast_parent(f, n)?;
    while matches!(f.tree.k(cur), K::DotQualified | K::SafeQualified) {
        cur = uast_parent(f, cur)?;
    }
    while f.tree.k(cur) == K::Parenthesized {
        cur = uast_parent(f, cur)?;
    }
    Some(cur)
}

fn is_bang_bang_postfix(f: &KtFile, n: u32) -> bool {
    if f.tree.k(n) != K::Postfix {
        return false;
    }
    f.op_kind(n) == T::ExclExcl
        || f.tree.last_child(n).is_some_and(|c| f.tree.k(c) == K::OperationRef && f.text(c) == b"!!")
}

fn check_use_require_issue(cx: &mut Typed, expr: u32, method_name: &str, original_name: &str, out: &mut Sink) {
    let f = cx.f;
    let Some(parent) = nearest_non_qualified_parent_skip_parens(f, expr) else { return };

    if is_bang_bang_postfix(f, parent) {
        let original = render_uast_expr(f, parent);
        let bang_target = format!("{original_name}!!");
        let mut replacement = correct_require_method(&original, &bang_target, method_name);
        let stripped = remove_single_parentheses(&original);
        if replacement == stripped {
            let replaced_q = stripped.replace(&format!("{original_name}?"), &bang_target);
            replacement = replace_first_occurrence_after(&replaced_q, "!!", "", &bang_target);
        }
        out.report(
            &USE_REQUIRE_INSTEAD_OF_GET,
            parent,
            f.span(parent).0,
            format!("Use {replacement} instead of {original}"),
        );
        return;
    }

    if f.tree.k(parent) == K::Call {
        let Some(cname) = callee_name(f, parent) else { return };
        let Ok(cname_str) = std::str::from_utf8(cname) else { return };
        if !KNOWN_NULLCHECKS.contains(&cname_str) {
            return;
        }
        let Ok(callees) = cx.callees(parent) else { return };
        if callees.is_empty() {
            return;
        }
        let all_ok = callees.iter().all(|c| {
            KNOWN_NULLCHECKS.contains(&c.sig.name.as_ref())
                && (c.sig.params.len() == 1
                    || cx.arguments(parent, c).is_some_and(|args| !args.iter().any(|(_, idx)| *idx == 1)))
        });
        if !all_ok {
            return;
        }
        let Some(arg0) = value_args(f, parent).next().and_then(|a| arg_expression(f, a)) else {
            return;
        };
        let arg0 = deparenthesize(f, arg0);
        let first_arg = render_uast_expr(f, arg0);
        let original = render_uast_expr(f, parent);
        let replacement = correct_require_method(&first_arg, original_name, method_name);
        out.report(
            &USE_REQUIRE_INSTEAD_OF_GET,
            parent,
            call_start(f, parent),
            format!("Use {replacement} instead of {original}"),
        );
    }
}

fn correct_require_method(source: &str, old: &str, method_name: &str) -> String {
    let base = method_name.strip_prefix("get").unwrap_or(method_name);
    let mut cap = String::with_capacity(base.len());
    let mut chars = base.chars();
    if let Some(first) = chars.next() {
        for uc in first.to_uppercase() {
            cap.push(uc);
        }
        cap.push_str(chars.as_str());
    }
    let require_call = format!("require{cap}()");
    remove_single_parentheses(source).replace(old, &require_call)
}

/// Exact equivalent of `UseRequireInsteadOfGetKt.removeSingleParentheses`:
/// `replace(Regex("[(](?=[^)])"), "").replace(Regex("(?<![(])[)]"), "")`.
fn remove_single_parentheses(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut pass1 = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == '(' && chars.get(i + 1).is_some_and(|&next| next != ')') {
            continue;
        }
        pass1.push(c);
    }
    let chars1: Vec<char> = pass1.chars().collect();
    let mut pass2 = String::with_capacity(pass1.len());
    for (i, &c) in chars1.iter().enumerate() {
        if c == ')' && (i == 0 || chars1[i - 1] != '(') {
            continue;
        }
        pass2.push(c);
    }
    pass2
}

/// Exact equivalent of `UseRequireInsteadOfGet$createUastHandler$1.replaceFirstOccurrenceAfter`:
/// `after + str.substringAfter(after).replaceFirst(oldValue, newValue)`.
fn replace_first_occurrence_after(s: &str, old: &str, new: &str, after: &str) -> String {
    let tail = match s.find(after) {
        Some(idx) => &s[idx + after.len()..],
        None => s,
    };
    let replaced = tail.replacen(old, new, 1);
    format!("{after}{replaced}")
}

fn render_uast_expr(f: &KtFile, n: u32) -> String {
    let tree = f.tree;
    match tree.k(n) {
        K::Parenthesized => {
            if let Some(inner) = tree.first_child(n) {
                format!("({})", render_uast_expr(f, inner))
            } else {
                f.text_str(n).to_string()
            }
        }
        K::Postfix => {
            let mut ch = tree.children(n);
            if let (Some(opnd), Some(op)) = (ch.next(), ch.next()) {
                format!("{}{}", render_uast_expr(f, opnd), f.text_str(op))
            } else {
                f.text_str(n).to_string()
            }
        }
        K::DotQualified => {
            let mut ch = tree.children(n);
            if let (Some(r), Some(s)) = (ch.next(), ch.next()) {
                format!("{}.{}", render_uast_expr(f, r), render_uast_expr(f, s))
            } else {
                f.text_str(n).to_string()
            }
        }
        K::SafeQualified => {
            let mut ch = tree.children(n);
            if let (Some(r), Some(s)) = (ch.next(), ch.next()) {
                format!("{}?.{}", render_uast_expr(f, r), render_uast_expr(f, s))
            } else {
                f.text_str(n).to_string()
            }
        }
        K::Call => {
            if tree.child(n, K::LambdaArgument).is_some() {
                return f.text_str(n).to_string();
            }
            let Some(callee) = tree.first_child(n) else { return f.text_str(n).to_string() };
            let mut out = render_uast_expr(f, callee);
            out.push('(');
            for (i, arg) in value_args(f, n).enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                if let Some(e) = arg_expression(f, arg) {
                    out.push_str(&render_uast_expr(f, e));
                }
            }
            out.push(')');
            out
        }
        _ => f.text_str(n).to_string(),
    }
}

// --- DetachAndAttachSameFragment ---------------------------------------------------------------

#[derive(Clone, PartialEq, Eq, Debug)]
enum ResolvedFragment {
    Local(dataflow::VarId),
    ProjDecl(DeclId),
    NodeMember(u32),
    LibMember(Box<str>, Box<str>),
    ThisClass(Box<str>),
    ThisAnon(u32),
}

fn resolve_fragment_arg(cx: &mut Typed, arg: u32) -> Option<ResolvedFragment> {
    let f = cx.f;
    let arg = deparenthesize(f, arg);
    let ty = cx.sem.type_of(arg);
    if !ty::fq_of(&ty).is_some_and(|fq| cx.is_subclass_of(fq, FRAGMENT_FQCN)) {
        return None;
    }
    match f.tree.k(arg) {
        K::This => {
            if let Some(fq) = obs_enclosing_named_class_fq(cx, arg) {
                Some(ResolvedFragment::ThisClass(fq.into()))
            } else {
                f.tree.ancestor(arg, &[K::ObjectLiteral]).map(ResolvedFragment::ThisAnon)
            }
        }
        K::NameRef => {
            if let ResolvedRef::Local(v) = dataflow::resolve_ref(cx, arg) {
                return Some(ResolvedFragment::Local(v));
            }
            match cx.sem.resolve_value(arg, unquote(f.text(arg))) {
                Val::Member(m) => Some(match m.sig.decl {
                    Some(id) => ResolvedFragment::ProjDecl(id),
                    None => ResolvedFragment::LibMember(m.sig.owner.clone(), m.sig.name.clone()),
                }),
                Val::NodeMember(node) => Some(ResolvedFragment::NodeMember(node)),
                Val::Top(sigs) if sigs.len() == 1 => Some(match sigs[0].decl {
                    Some(id) => ResolvedFragment::ProjDecl(id),
                    None => ResolvedFragment::LibMember(sigs[0].owner.clone(), sigs[0].name.clone()),
                }),
                Val::Classifier(fq) => Some(ResolvedFragment::ThisClass(fq)),
                _ => None,
            }
        }
        K::Call => resolve_fragment_call(cx, arg),
        K::DotQualified | K::SafeQualified => {
            let sel = f.tree.last_child(arg)?;
            match f.tree.k(sel) {
                K::Call => resolve_fragment_call(cx, sel),
                K::NameRef => {
                    if let Some(g) = cx.getter(sel) {
                        return Some(match g.sig.decl {
                            Some(id) => ResolvedFragment::ProjDecl(id),
                            None => ResolvedFragment::LibMember(g.sig.owner.clone(), g.sig.name.clone()),
                        });
                    }
                    let recv = f.tree.first_child(arg)?;
                    let rty = cx.sem.type_of(recv);
                    let name = std::str::from_utf8(unquote(f.text(sel))).ok()?;
                    let (members, _) = cx.sem.members(&rty, name);
                    if members.len() == 1 {
                        let m = &members[0];
                        return Some(match m.sig.decl {
                            Some(id) => ResolvedFragment::ProjDecl(id),
                            None => ResolvedFragment::LibMember(m.sig.owner.clone(), m.sig.name.clone()),
                        });
                    }
                    None
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn resolve_fragment_call(cx: &mut Typed, call: u32) -> Option<ResolvedFragment> {
    let callees = cx.callees(call).ok()?;
    if callees.len() != 1 {
        return None;
    }
    let sig = &callees[0].sig;
    if let Some(id) = sig.decl {
        Some(ResolvedFragment::ProjDecl(id))
    } else if sig.kind == SigKind::Ctor {
        Some(ResolvedFragment::LibMember(sig.owner.clone(), "<init>".into()))
    } else {
        Some(ResolvedFragment::LibMember(sig.owner.clone(), sig.name.clone()))
    }
}

struct DetachAttachHandler {
    attaching: Option<ResolvedFragment>,
    detaching: Option<ResolvedFragment>,
}

fn is_tx_method(cx: &mut Typed, call: u32, expected: &[u8]) -> bool {
    if callee_name(cx.f, call) != Some(expected) {
        return false;
    }
    match cx.callees(call) {
        Ok(callees) => {
            !callees.is_empty()
                && callees.iter().all(|c| {
                    c.sig.member
                        && c.sig.name.as_bytes() == expected
                        && cx.is_subclass_of(&c.sig.owner, FRAGMENT_TRANSACTION_FQCN)
                })
        }
        // `AttachAndDetachInSameTransactionDetector.isMethodOnFragmentClass(..., defaultResult = true)`
        // when invoked on a tracked `FragmentTransaction` whose receiver type wasn't inferred by `Sem`
        // (e.g. via unqualified `parentFragmentManager.beginTransaction()`).
        Err(_) => true,
    }
}

fn first_fragment_arg(cx: &mut Typed, call: u32) -> Option<ResolvedFragment> {
    for arg in value_args(cx.f, call) {
        if let Some(expr) = arg_expression(cx.f, arg) {
            let ty = cx.sem.type_of(expr);
            if ty::fq_of(&ty).is_some_and(|fq| cx.is_subclass_of(fq, FRAGMENT_FQCN)) {
                return resolve_fragment_arg(cx, expr);
            }
        }
    }
    None
}

impl DataFlowHandler for DetachAttachHandler {
    fn receiver(&mut self, cx: &mut Typed, call: u32) {
        if is_tx_method(cx, call, b"attach") {
            self.attaching = first_fragment_arg(cx, call);
        }
        if is_tx_method(cx, call, b"detach") {
            self.detaching = first_fragment_arg(cx, call);
        }
    }

    fn returns_self(&mut self, cx: &mut Typed, call: u32, state: &mut FlowState) -> bool {
        if cx.callees(call).is_ok() {
            return dataflow::default_returns_self(cx, call, true, state);
        }
        // When `call` is chained on a tracked `FragmentTransaction` created from an unqualified
        // Java getter (e.g. `parentFragmentManager.beginTransaction().detach(this).attach(this)`),
        // check `FragmentTransaction`'s member return type directly.
        if let Some(name) = callee_name(cx.f, call).and_then(|b| std::str::from_utf8(b).ok()) {
            let ft_ty = cx.sem.self_type(FRAGMENT_TRANSACTION_FQCN);
            let (mems, _) = cx.sem.members(&ft_ty, name);
            if !mems.is_empty()
                && mems.iter().all(|m| {
                    ty::fq_of(&m.sig.ret).is_some_and(|rfq| cx.is_subclass_of(rfq, FRAGMENT_TRANSACTION_FQCN))
                })
            {
                return true;
            }
        }
        dataflow::default_returns_self(cx, call, true, state)
    }
}

fn call_name_offset(f: &KtFile, call: u32) -> u32 {
    f.tree
        .first_child(call)
        .filter(|&c| f.tree.k(c) == K::NameRef)
        .map_or_else(|| f.span(call).0, |c| f.span(c).0)
}

fn check_detach_attach(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    if callee_name(f, call) != Some(b"beginTransaction") {
        return;
    }
    let is_begin_tx = match cx.callees(call) {
        Ok(callees) => {
            !callees.is_empty()
                && callees.iter().all(|c| {
                    c.sig.member
                        && c.sig.name.as_ref() == "beginTransaction"
                        && cx.is_subclass_of(&c.sig.owner, FRAGMENT_MANAGER_FQCN)
                })
        }
        Err(_) => {
            // Fallback for unqualified synthetic Java getter receivers like `parentFragmentManager.beginTransaction()`.
            value_args(f, call).next().is_none()
                && f.tree.child(call, K::LambdaArgument).is_none()
                && receiver(f, call).is_some_and(|r| {
                    f.tree.k(r) == K::NameRef
                        && ty::fq_of(&resolve_unqualified_java_getter_type(cx, r))
                            .is_some_and(|fq| cx.is_subclass_of(fq, FRAGMENT_MANAGER_FQCN))
                })
        }
    };
    if !is_begin_tx {
        return;
    }
    let Some(method) = dataflow::enclosing_method(f, call) else { return };
    let mut handler = DetachAttachHandler { attaching: None, detaching: None };
    let _state = dataflow::analyze(cx, method, &[call], &mut handler);
    if handler.attaching.is_some() && handler.attaching == handler.detaching {
        out.report(
            &DETACH_AND_ATTACH_SAME_FRAGMENT,
            call,
            call_name_offset(f, call),
            "Calling detach() and attach() in the same FragmentTransaction is a no-op, meaning it does not recreate the Fragment's view. If you would like the view to be recreated, separate these operations into separate transactions.",
        );
    }
}

// --- InvalidFragmentVersionForActivityResult ---------------------------------------------------

fn record_register_for_activity_result(f: &KtFile, call: u32, out: &mut Sink) {
    if !out.is_enabled(&INVALID_FRAGMENT_VERSION_FOR_ACTIVITY_RESULT) || is_variable_invoke(f, call) {
        return;
    }
    let times = uast_visits(f, call) as u64;
    out.fact(ACT_RESULT_CALL, call, call_start(f, call), b"", b"", b"", times);
}

// --- FragmentGradleConfiguration ----------------------------------------------------------------

/// Both `GradleConfigurationDetector`s' `checkDslPropertyAssignment`, over a build script.
fn fragment_testing_dependencies(f: &KtFile, out: &mut Sink) {
    let mut any = false;
    for (n, property) in gradle_library::properties_starting_with(f, b"androidx.fragment:fragment-testing") {
        if property.names.name != b"debugImplementation" {
            let manifest = f.text(property.value).starts_with(b"\"androidx.fragment:fragment-testing-manifest");
            out.fact(TESTING_DEPENDENCY, n, f.span(n).0, b"", b"", b"", u64::from(manifest));
            any = true;
        }
    }
    if any {
        gradle_library::record_declarations(f, TESTING_DECLARATION, out);
    }
}

fn finish_fragment_testing_dependencies(p: &Project, out: &mut ProjectSink) {
    for of_script in p.own(TESTING_DEPENDENCY).chunk_by(|a, b| a.file == b.file) {
        let script = of_script[0].file;
        if !gradle_library::analysed(p, script) {
            continue;
        }
        let testing = gradle_library::loaded(p, script, &FRAGMENT_TESTING_JAR, TESTING_DECLARATION);
        let manifest = gradle_library::loaded(p, script, &FRAGMENT_TESTING_MANIFEST_JAR, TESTING_DECLARATION);
        for d in of_script {
            for _ in 0..usize::from(testing) + usize::from(manifest && d.n == 1) {
                out.report(&FRAGMENT_GRADLE_CONFIGURATION, d, "Replace with debugImplementation.");
            }
        }
    }
}

fn is_fragment_version_below_1_3_0(coords: &str) -> bool {
    let Some(after) = coords.strip_prefix("androidx.fragment:fragment:") else { return false };
    let base = match after.rsplit_once('-') {
        Some((before, _)) => before,
        None => after,
    };
    let mut parts = base.split('.');
    let Some(major) = parts.next().and_then(|s| s.parse::<u32>().ok()) else { return false };
    let Some(minor) = parts.next().and_then(|s| s.parse::<u32>().ok()) else { return false };
    let patch = match parts.next() {
        Some(s) => match s.parse::<u32>() {
            Ok(v) => v,
            Err(_) => return false,
        },
        None => 0,
    };
    (major, minor, patch) < (1, 3, 0)
}

fn model_has_old_fragment(model: &crate::model::Model, dir: &str) -> bool {
    if model.depends_on(dir, "androidx.fragment:fragment") != Some(true) {
        return false;
    }
    let Some(module) = model.find_module(dir) else { return false };
    for (cfg, indices) in &module.classpaths {
        if cfg.to_ascii_lowercase().contains("test") {
            continue;
        }
        for &idx in indices {
            if let Some(art) = model.artifacts.get(idx) {
                if is_fragment_version_below_1_3_0(&art.coordinates) {
                    return true;
                }
            }
        }
    }
    false
}

fn finish_invalid_fragment_version(p: &Project, out: &mut ProjectSink) {
    if !out.is_enabled(&INVALID_FRAGMENT_VERSION_FOR_ACTIVITY_RESULT) {
        return;
    }
    let calls = p.own(ACT_RESULT_CALL);
    if calls.is_empty() {
        return;
    }
    let gradle_apis = p.own(GRADLE_API_FRAG);
    let model = p.model.as_deref();
    if model.is_none() && gradle_apis.is_empty() {
        return;
    }

    let mut bad_module: HashMap<u32, bool> = HashMap::new();
    for c in calls {
        if p.in_test_sources(c.file) {
            continue;
        }
        let m = p.module(c.file);
        let is_bad = *bad_module.entry(m).or_insert_with(|| {
            let from_gradle = if p.modules.is_empty() {
                !gradle_apis.is_empty()
            } else {
                gradle_apis.iter().any(|g| p.module(g.file) == m)
            };
            if from_gradle {
                return true;
            }
            let Some(model) = model else { return false };
            if p.modules.is_empty() {
                model_has_old_fragment(model, ".")
            } else {
                p.modules.get(m as usize).is_some_and(|dir| model_has_old_fragment(model, dir))
            }
        });
        if is_bad {
            for _ in 0..c.n {
                out.report(&INVALID_FRAGMENT_VERSION_FOR_ACTIVITY_RESULT, c, "Upgrade Fragment version to at least 1.3.0.");
            }
        }
    }
}

// --- LaunchDuringComposition (ActivityResultLaunchDetector) ------------------------------------

/// The package name of the file declaring `sig` (`PsiMember.isInPackageName`).
fn sig_package<'a>(cx: &'a Typed, sig: &'a crate::sem::Sig) -> &'a str {
    if !sig.member {
        return &sig.owner;
    }
    if let Some(id) = sig.decl {
        return &cx.sem.w.files[id.0 as usize].package;
    }
    let mut cur: &str = &sig.owner;
    while let Some((before, last)) = cur.rsplit_once('.') {
        if cx.sem.w.cp.class(before).is_some_and(|c| c.nested.iter().any(|n| &**n == last)) {
            cur = before;
        } else {
            return before;
        }
    }
    ""
}

fn check_launch_during_composition(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    if callee_name(f, call) != Some(b"launch") {
        return;
    }
    let Ok(callees) = cx.callees(call) else { return };
    if callees.is_empty() {
        return;
    }
    let matches_pkg = callees.iter().all(|c| {
        c.sig.kind == SigKind::Fun
            && &*c.sig.name == "launch"
            && sig_package(cx, &c.sig) == "androidx.activity.compose"
    });
    if !matches_pkg {
        return;
    }
    if super::composable::in_composition(cx, call) != Some(true) {
        return;
    }
    out.report(
        &LAUNCH_DURING_COMPOSITION,
        call,
        call_name_offset(f, call),
        "Calls to `launch` should happen inside of a SideEffect and not during composition",
    );
}

// LocalContextCastIssueDetector in activity-compose through 1.14.0-alpha03
// compares the resolved PSI name. A regular Kotlin property resolves to
// getLocalContext, even though the source spells it LocalContext.
fn is_local_context(cx: &mut Typed, recv: u32) -> bool {
    use crate::sem::infer::Qual;
    use crate::sem::stub::flag;
    const PACKAGE: &str = "androidx.compose.ui.platform";
    let f = cx.f;
    if let Qual::Class(fq) = cx.sem.qualifier(recv) {
        if let Some(id) = cx.sem.w.classifier(&fq) {
            return &*cx.sem.w.decl(id).name == "LocalContext" && &*cx.sem.w.files[id.0 as usize].package == PACKAGE;
        }
        return &*fq == "androidx.compose.ui.platform.LocalContext";
    }
    let sig = match f.tree.k(recv) {
        K::NameRef => match cx.sem.resolve_value(recv, f.text(recv)) {
            Val::Top(mut sigs) if sigs.len() == 1 => sigs.pop().unwrap(),
            Val::Member(m) => m.sig,
            _ => return false,
        },
        K::DotQualified | K::SafeQualified => {
            let Some((owner, name)) = qualified_parts(f, recv) else { return false };
            if unquote(f.text(name)) != b"LocalContext" {
                return false;
            }
            if let Qual::Package(pkg) = cx.sem.qualifier(owner) {
                let [id] = cx.sem.w.top_level(&pkg, "LocalContext") else { return false };
                cx.sem.proj_sig(*id)
            } else {
                let ty = cx.sem.type_of(owner);
                let (mut members, _) = cx.sem.members(&ty, "LocalContext");
                if members.len() != 1 { return false }
                members.pop().unwrap().sig
            }
        }
        _ => return false,
    };
    if sig.kind != SigKind::Prop || &*sig.name != "LocalContext" || sig_package(cx, &sig) != PACKAGE {
        return false;
    }
    if let Some(id) = sig.decl {
        return sig.flags & (flag::PRIVATE | flag::GETTER | flag::DELEGATED) == flag::PRIVATE
            || cx.written_annotations(id).iter().any(|a| matches!(&**a, "JvmField" | "kotlin.jvm.JvmField"));
    }
    if sig.member && cx.sem.w.cp.class(&sig.owner).is_some_and(|cls| {
        cls.members.iter().any(|m| m.kind == crate::classpath::CallableKind::JavaField && &*m.name == "LocalContext")
    }) {
        return true;
    }
    cx.own_method_anns(&sig).is_some_and(|anns| anns.iter().any(|a| &*a.fq == "kotlin.jvm.JvmField"))
}

fn check_context_cast(cx: &mut Typed, n: u32, out: &mut Sink) {
    let f = cx.f;
    let Some(lhs) = f.tree.first_child(n) else { return };
    if !matches!(f.tree.k(lhs), K::DotQualified | K::SafeQualified) {
        return;
    }
    let Some(recv) = f.tree.first_child(lhs) else { return };
    let Some(rhs) = f.tree.child(n, K::TypeReference) else { return };
    if ty::fq_of(&cx.sem.type_of_ref(rhs)).is_some_and(|fq| cx.is_subclass_of(fq, "android.app.Activity"))
        && ty::fq_of(&cx.sem.type_of(lhs)).is_some_and(|fq| cx.is_subclass_of(fq, "android.content.Context"))
        && is_local_context(cx, recv)
    {
        out.report(&CONTEXT_CAST_TO_ACTIVITY, n, f.span(n).0,
            "LocalContext should not be cast to Activity, use LocalActivity instead");
    }
}
