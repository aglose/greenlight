//! The part of lint's `GradleDetector` that reads a module's build script by itself: what lint's
//! `UastGradleVisitor` feeds `checkDslPropertyAssignment` and `checkMethodCall`, for
//! `build.gradle.kts` (Groovy scripts are not parsed).
//!
//! The visitor is followed to the letter, since the checks depend on its quirks: a "parent" is the
//! name of the call whose lambda a statement is directly in (or the qualifier it is written with),
//! whatever that call is; a call or lambda written after a receiver (`x.dependencies { }`) has no
//! parent of its own; an assignment counts wherever it is.
//!
//! Which scripts: lint visits the build script of a module it analyses, not the root's, a plain
//! JVM module's or `settings.gradle.kts`. greenlight reports in a script that applies an Android
//! plugin (or `com.android.lint`) by id, or configures `android { }` at its top level; a module
//! whose convention plugin does both is missed.
//!
//! What is left undecided (a miss, never an extra finding):
//! - a coordinate, plugin id or suffix with a template (`"$group:name:1.0"`): lint's constant
//!   evaluator and the build model give it a value, except `AnnotationProcessorOnCompilePath`,
//!   which needs only the literal `group:name`;
//! - version catalog references (`libs.…`), for SDK levels too, and a platform codename
//!   (`targetSdkVersion("Q")`);
//! - `DataBindingWithoutKapt` where the `plugins { }` block has an `alias(…)`, which may be kapt.

use super::contains;
use crate::rules::prelude::*;

const fn issue(id: &'static str, set: &'static str, severity: Severity, default_active: bool) -> RuleMeta {
    RuleMeta { id, origin: Origin::Lint, set, default_active, severity, default_excludes: &[], aliases: &[] }
}

pub static ANNOTATION_PROCESSOR_ON_COMPILE_PATH: RuleMeta = issue("AnnotationProcessorOnCompilePath", "Performance", Severity::Warning, true);
pub static BUNDLED_GMS: RuleMeta = issue("UseOfBundledGooglePlayServices", "Performance", Severity::Warning, true);
pub static CHROMEOS_ABI_SUPPORT: RuleMeta = issue("ChromeOsAbiSupport", "Correctness:Chrome OS", Severity::Warning, true);
pub static CORE_LIB_DESUGARING_V1: RuleMeta = issue("CoreLibDesugaringV1", "Correctness", Severity::Error, true);
pub static DATA_BINDING_WITHOUT_KAPT: RuleMeta = issue("DataBindingWithoutKapt", "Correctness", Severity::Warning, true);
pub static DEPRECATED: RuleMeta = issue("GradleDeprecated", "Correctness", Severity::Warning, true);
pub static HIGH_APP_VERSION_CODE: RuleMeta = issue("HighAppVersionCode", "Correctness", Severity::Error, true);
pub static INSTANT_APP_DEPRECATION: RuleMeta = issue("InstantAppDeprecation", "Correctness", Severity::Warning, true);
pub static JAVA_PLUGIN_LANGUAGE_LEVEL: RuleMeta = issue("JavaPluginLanguageLevel", "Interoperability", Severity::Warning, true);
pub static JCENTER_REPOSITORY_OBSOLETE: RuleMeta = issue("JcenterRepositoryObsolete", "Correctness", Severity::Warning, true);
pub static MIN_SDK_TOO_LOW: RuleMeta = issue("MinSdkTooLow", "Correctness", Severity::Warning, false);
pub static PATH: RuleMeta = issue("GradlePath", "Correctness", Severity::Warning, true);
pub static PLUS: RuleMeta = issue("GradleDynamicVersion", "Correctness", Severity::Warning, true);
pub static STRING_INTEGER: RuleMeta = issue("StringShouldBeInt", "Correctness", Severity::Error, true);
pub static TARGET_NEWER: RuleMeta = issue("OldTargetApi", "Correctness", Severity::Warning, true);

/// lint 9.6's `LOWEST_ACTIVE_API`.
const LOWEST_ACTIVE_API: i32 = 16;
/// lint 9.6's `MINIMUM_TARGET_SDK_VERSION`: below it lint reports another issue, which depends on
/// the date.
const MINIMUM_TARGET_SDK_VERSION: i32 = 33;
/// The highest API level lint 9.6 knows. With a newer SDK platform installed lint also reports
/// this level, which greenlight then misses.
const HIGHEST_KNOWN_API: i32 = 37;

pub const NOT_LATEST_MESSAGE: &str = "Not targeting the latest versions of Android; compatibility modes apply. Consider testing and updating this version. Consult the `android.os.Build.VERSION_CODES` javadoc for details.";

/// Whether a target SDK level gets `OldTargetApi`.
pub fn not_latest_target(version: i32) -> bool {
    (MINIMUM_TARGET_SDK_VERSION..HIGHEST_KNOWN_API).contains(&version)
}

const GMS: &str = "com.google.android.gms";

/// lint's `commonAnnotationProcessors` (9.6).
static ANNOTATION_PROCESSORS: &[&str] = &[
    "com.jakewharton:butterknife-compiler",
    "com.github.bumptech.glide:compiler",
    "androidx.databinding:databinding-compiler",
    "com.google.dagger:dagger-compiler",
    "com.google.auto.service:auto-service",
    "android.arch.persistence.room:compiler",
    "android.arch.lifecycle:compiler",
    "io.realm:realm-annotations-processor",
    "com.google.dagger:dagger-android-processor",
    "androidx.room:room-compiler",
    "com.android.databinding:compiler",
    "androidx.lifecycle:lifecycle-compiler",
    "org.projectlombok:lombok",
    "com.google.auto.value:auto-value",
    "org.parceler:parceler",
    "com.github.hotchemi:permissionsdispatcher-processor",
    "com.alibaba:arouter-compiler",
    "org.androidannotations:androidannotations",
    "com.github.Raizlabs.DBFlow:dbflow-processor",
    "frankiesardo:icepick-processor",
    "org.greenrobot:eventbus-annotation-processor",
    "com.ryanharter.auto.value:auto-value-gson",
    "io.objectbox:objectbox-processor",
    "com.arello-mobile:moxy-compiler",
    "com.squareup.dagger:dagger-compiler",
    "io.realm:realm-android",
    "com.bluelinelabs:logansquare-compiler",
    "com.tencent.tinker:tinker-android-anno",
    "com.raizlabs.android:DBFlow-Compiler",
    "com.google.auto.factory:auto-factory",
    "com.airbnb:deeplinkdispatch-processor",
    "com.alipay.android.tools:androidannotations",
    "org.permissionsdispatcher:permissionsdispatcher-processor",
    "com.airbnb.android:epoxy-processor",
    "org.immutables:value",
    "com.github.stephanenicolas.toothpick:toothpick-compiler",
    "com.mindorks.android:placeholderview-compiler",
    "com.github.frankiesardo:auto-parcel-processor",
    "com.hannesdorfmann.fragmentargs:processor",
    "com.evernote:android-state-processor",
    "org.mapstruct:mapstruct-processor",
    "com.iqiyi.component.router:qyrouter-compiler",
    "com.iqiyi.component.mm:mm-compiler",
    "dk.ilios:realmfieldnameshelper",
    "com.lianjia.common.android.router2:compiler",
    "com.smile.gifshow.annotation:invoker_processor",
    "com.f2prateek.dart:dart-processor",
    "com.sankuai.waimai.router:compiler",
    "org.qiyi.card:card-action-compiler",
    "com.iqiyi.video:eventbus-annotation-processor",
    "ly.img.android.pesdk:build-processor",
    "org.apache.logging.log4j:log4j-core",
    "com.github.jokermonn:permissions4m",
    "com.arialyy.aria:aria-compiler",
    "com.smile.gifshow.annotation:provide_processor",
    "com.smile.gifshow.annotation:preference_processor",
    "com.smile.gifshow.annotation:plugin_processor",
    "org.inferred:freebuilder",
    "com.smile.gifshow.annotation:router_processor",
];

/// What a script has said so far, in the order the visitor reads it (lint keeps these as fields of
/// the detector).
#[derive(Default)]
struct State {
    kotlin_android: bool,
    kotlin_kapt: bool,
    /// An `alias(…)` in a `plugins { }` block: which plugin it is only the catalog says.
    alias: bool,
    /// The `id(…)` call that applied a Java plugin.
    java_plugin: Option<u32>,
    source_compatibility: bool,
    target_compatibility: bool,
    /// The right-hand side of the `version =` of a `compileSdk { }` or `targetSdk { }` block being
    /// read: a `release(…)` in it is that SDK level.
    sdk_assignment: Option<(u32, u32)>,
    /// The script applies an Android plugin or configures `android { }`.
    linted: bool,
    /// The `compileSdk` the script sets in `android { }`: the last one read, whatever its form
    /// (`None` when it sets none).
    compile_sdk: Option<CompileSdk>,
}

/// A compile SDK a build script sets.
enum CompileSdk {
    /// An integer, or a `release(…)` of one.
    Level(i32),
    /// `libs.versions.x.get().toInt()` (the accessor `x`), plain or in a `release(…)`.
    Catalog(Vec<u8>),
    /// Anything else: a preview, a codename, a variable, a call.
    Unknown,
}

enum Out {
    Report(&'static RuleMeta, u32, String),
    Target(u32),
    /// A `desugar_jdk_libs` 1.x dependency (`CoreLibDesugaringV1`), at its node, with the version
    /// for the message: whether it is reported depends on the module's compile SDK.
    Desugar(u32, Vec<u8>),
}

struct Visit<'a, 'f> {
    f: &'a KtFile<'f>,
    state: State,
    found: Vec<(u32, Out)>,
}

/// What the visitor says of a call: its name, and the names of what is around it.
pub struct CallNames {
    pub name: Vec<u8>,
    pub parent: Option<Vec<u8>>,
    pub parent_parent: Option<Vec<u8>>,
}

/// The names lint hands `checkMethodCall` with a call (`K::Call`); `None` for one with no name.
pub fn call_names(f: &KtFile, call: u32) -> Option<CallNames> {
    Visit { f, state: State::default(), found: Vec::new() }.call_names(call)
}

/// What the visitor hands `checkDslPropertyAssignment`: the property and the names around it, and
/// the nodes of its value and of the property (`property_at`).
pub struct Property {
    pub names: CallNames,
    pub value: u32,
    pub property_at: u32,
}

/// The property a node sets for lint, if it does: an assignment (`K::Binary`), wherever it is, or
/// a call (`K::Call`) of one unnamed argument that is a statement of a lambda.
pub fn property(f: &KtFile, n: u32) -> Option<Property> {
    let v = Visit { f, state: State::default(), found: Vec::new() };
    match f.tree.k(n) {
        K::Binary => v.assignment(n),
        K::Call => {
            let value = v.property_value(n)?;
            Some(Property { names: v.call_names(n)?, value, property_at: f.tree.first_child(n).unwrap_or(n) })
        }
        _ => None,
    }
}

/// Whether a build script says by itself that lint analyses its module: what [`script`] returns,
/// without its checks (`ANDROID_SCRIPT`). It reads the calls named `android`, `id` and `apply`
/// only, and stops at the first that says so.
pub fn says_android(f: &KtFile) -> bool {
    let v = Visit { f, state: State::default(), found: Vec::new() };
    let tree = f.tree;
    (0..tree.len()).any(|n| {
        if tree.k(n) != K::Call {
            return false;
        }
        match v.method_name(n) {
            Some(name @ (b"android" | b"id" | b"apply")) => v.says_android(n, name, v.first_parent(n)),
            _ => false,
        }
    })
}

/// The checks of one build script; whether it is one lint analyses by what it says itself.
pub fn script(f: &KtFile, out: &mut Sink) -> bool {
    let mut v = Visit { f, state: State::default(), found: Vec::new() };
    let tree = f.tree;
    for n in 0..tree.len() {
        match tree.k(n) {
            K::Call => v.call(n),
            K::Binary => v.binary(n),
            _ => {}
        }
    }
    if let Some(call) = v.state.java_plugin {
        let (source, target) = (v.state.source_compatibility, v.state.target_compatibility);
        if !(source && target) {
            let msg = if target {
                "no Java sourceCompatibility directive"
            } else if source {
                "no Java targetCompatibility directive"
            } else {
                "no Java language level directives"
            };
            v.report(&JAVA_PLUGIN_LANGUAGE_LEVEL, call, call, msg);
        }
    }
    if !v.state.linted {
        return false;
    }
    for (node, found) in v.found {
        match found {
            Out::Report(issue, at, msg) => out.report(issue, node, f.span(at).0, msg),
            Out::Target(at) => out.fact(super::SCRIPT_TARGET, node, f.span(at).0, b"", b"", b"", 0),
            Out::Desugar(at, version) => {
                let (alias, compile_sdk): (&[u8], u64) = match &v.state.compile_sdk {
                    None => (b"", super::SCRIPT_SDK_UNSET),
                    Some(CompileSdk::Level(level)) => (b"", u64::try_from(*level).unwrap_or(super::SCRIPT_SDK_UNREAD)),
                    Some(CompileSdk::Catalog(alias)) => (alias, super::SCRIPT_SDK_UNREAD),
                    Some(CompileSdk::Unknown) => (b"", super::SCRIPT_SDK_UNREAD),
                };
                out.fact(super::SCRIPT_DESUGAR, node, f.span(at).0, &version, alias, b"", compile_sdk);
            }
        }
    }
    true
}

impl Visit<'_, '_> {
    /// A finding about `node` (what suppression is asked about), at the start of `at`.
    fn report(&mut self, issue: &'static RuleMeta, node: u32, at: u32, msg: impl Into<String>) {
        self.found.push((node, Out::Report(issue, at, msg.into())));
    }

    // --- the visitor ------------------------------------------------------------------------

    /// `getSurroundingNamedBlock`: the call whose lambda this node is a statement of, looking
    /// past the binary expressions and calls around it, and an annotation on the statement
    /// (`@Suppress("X") implementation(…)`, which lint's visitor reaches all the same).
    fn surrounding_call(&self, n: u32) -> Option<u32> {
        let tree = self.f.tree;
        let mut x = n;
        loop {
            let p = tree.parent_of(x)?;
            match tree.k(p) {
                K::Binary | K::Call | K::ValueArgument | K::ValueArgumentList | K::LambdaArgument => x = p,
                K::Annotated if tree.last_child(p) == Some(x) => x = p,
                K::Block => return self.lambda_call(p),
                _ => return None,
            }
        }
    }

    /// The call a block is the lambda body of.
    fn lambda_call(&self, block: u32) -> Option<u32> {
        let tree = self.f.tree;
        let literal = tree.parent_of(block).filter(|&x| tree.k(x) == K::FunctionLiteral)?;
        let mut a = tree.parent_of(literal).filter(|&x| tree.k(x) == K::Lambda)?;
        a = tree.parent_of(a)?;
        while matches!(tree.k(a), K::LambdaArgument | K::ValueArgument | K::ValueArgumentList) {
            a = tree.parent_of(a)?;
        }
        (tree.k(a) == K::Call).then_some(a)
    }

    /// `id("…") version "…" apply false`: declared for other scripts.
    fn is_not_applied(&self, call: u32) -> bool {
        let tree = self.f.tree;
        let mut x = call;
        while let Some(p) = tree.parent_of(x).filter(|&p| tree.k(p) == K::Binary) {
            let apply = tree.child(p, K::OperationRef).is_some_and(|o| self.f.text(o) == b"apply");
            if apply && tree.last_child(p).is_some_and(|v| self.f.text(v) == b"false") {
                return true;
            }
            x = p;
        }
        false
    }

    /// `isMethodCallInClosure`: the call is a statement of a lambda, alone or inside a binary
    /// expression that is one, annotated or not.
    fn is_statement_of_lambda(&self, call: u32) -> bool {
        let tree = self.f.tree;
        let mut x = call;
        while let Some(p) = tree.parent_of(x).filter(|&p| tree.k(p) == K::Binary || tree.k(p) == K::Annotated && tree.last_child(p) == Some(x)) {
            x = p;
        }
        tree.parent_of(x).is_some_and(|b| tree.k(b) == K::Block && self.lambda_call(b).is_some())
    }

    /// `getPropertyHierarchy`: `a.b.c` is `c`, `b`, `a`.
    fn property_hierarchy<'s>(&'s self, mut e: u32, into: &mut Vec<&'s [u8]>) {
        let f = self.f;
        while matches!(f.tree.k(e), K::DotQualified | K::SafeQualified) {
            let Some((receiver, selector)) = qualified_parts(f, e) else { break };
            into.push(f.text(selector));
            e = receiver;
        }
        into.push(f.text(e));
    }

    /// A call's name: `invoke` for `"configuration"("…")`.
    fn method_name<'s>(&'s self, call: u32) -> Option<&'s [u8]> {
        let f = self.f;
        let callee = f.tree.first_child(call)?;
        match f.tree.k(callee) {
            K::NameRef => Some(f.text(callee)),
            K::StringTemplate => Some(b"invoke"),
            _ => None,
        }
    }

    /// `getMethodCallHierarchy`: the call's name, then its receiver's hierarchy.
    fn call_hierarchy<'s>(&'s self, call: u32, into: &mut Vec<Option<&'s [u8]>>) {
        into.push(self.method_name(call));
        let tree = self.f.tree;
        if let Some(q) = tree.parent_of(call).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified)) {
            if tree.last_child(q) == Some(call) {
                if let Some(receiver) = tree.first_child(q) {
                    let mut names = Vec::new();
                    self.property_hierarchy(receiver, &mut names);
                    into.extend(names.into_iter().map(Some));
                }
            }
        }
    }

    /// `getParentsN(node, n)`.
    fn parents_n<'s>(&'s self, node: u32, n: u32, into: &mut Vec<Option<&'s [u8]>>) {
        match self.surrounding_call(node) {
            None => into.push(None),
            Some(call) if n == 1 => self.call_hierarchy(call, into),
            Some(call) => self.parents_n(call, n - 1, into),
        }
    }

    /// Whether this call (named `name`, its first parent `parent`) makes the script one lint
    /// analyses: `android { }` at the top level, or an Android plugin (`com.android.*`, so
    /// `com.android.lint` too) applied by its id, in `plugins { }` or with a top-level `apply(…)`.
    fn says_android(&self, call: u32, name: &[u8], parent: Option<&[u8]>) -> bool {
        let f = self.f;
        let tree = f.tree;
        if name == b"android" {
            return tree.parent_of(call).is_some_and(|p| tree.k(p) == K::ScriptInitializer) && tree.child(call, K::LambdaArgument).is_some();
        }
        if name == b"id" && parent == Some(b"plugins") || name == b"apply" && parent.is_none() {
            let first = value_args(f, call).next().and_then(|a| arg_expression(f, a));
            return first.and_then(|a| literal(f, a)).is_some_and(|id| id.starts_with(b"com.android.")) && !self.is_not_applied(call);
        }
        false
    }

    /// The first of a call's parents (`call`'s `parents[0]`).
    fn first_parent<'s>(&'s self, call: u32) -> Option<&'s [u8]> {
        let mut parents = Vec::new();
        self.call_hierarchy(call, &mut parents);
        parents.remove(0);
        self.parents_n(call, 1, &mut parents);
        parents.first().copied().flatten()
    }

    /// A call's name and those of its parents.
    fn call_names(&self, call: u32) -> Option<CallNames> {
        let name = self.method_name(call)?.to_vec();
        let mut parents = Vec::new();
        self.call_hierarchy(call, &mut parents);
        parents.remove(0);
        self.parents_n(call, 1, &mut parents);
        self.parents_n(call, 2, &mut parents);
        let at = |i: usize| parents.get(i).copied().flatten().map(<[u8]>::to_vec);
        Some(CallNames { name, parent: at(0), parent_parent: at(1) })
    }

    /// "Some sort of DSL property": the value of a call with one unnamed argument that is no
    /// lambda, the call a statement of a lambda.
    fn property_value(&self, call: u32) -> Option<u32> {
        let f = self.f;
        let mut args = value_args(f, call);
        let arg = args.next()?;
        if args.next().is_some() || f.tree.child(call, K::LambdaArgument).is_some() || is_named_arg(f, arg) {
            return None;
        }
        let value = arg_expression(f, arg)?;
        (f.tree.k(value) != K::Lambda && self.is_statement_of_lambda(call)).then_some(value)
    }

    fn call(&mut self, call: u32) {
        let f = self.f;
        let tree = f.tree;
        let Some(CallNames { name, parent, parent_parent }) = self.call_names(call) else { return };
        let name = &name[..];

        // What makes this a module lint analyses.
        if self.says_android(call, name, parent.as_deref()) {
            self.state.linted = true;
        }

        let args: Vec<u32> = value_args(f, call).collect();
        let lambda = tree.child(call, K::LambdaArgument);
        self.method_call(call, name, parent.as_deref(), &args, lambda);

        let Some(value) = self.property_value(call) else { return };
        let property_at = tree.first_child(call).unwrap_or(call);
        self.property(name, value, parent.as_deref().unwrap_or(b""), parent_parent.as_deref(), property_at, call);
    }

    /// The property an assignment sets.
    fn assignment(&self, n: u32) -> Option<Property> {
        let f = self.f;
        if !matches!(f.op_kind(n), T::Eq | T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq) {
            return None;
        }
        let (left, value) = (f.tree.first_child(n)?, f.tree.last_child(n)?);
        // `@Suppress("X") versionCode = 1`: the annotation is on the assignment's left side. The
        // property is the name under it; its location (lint's) starts at the annotation.
        let named = if f.tree.k(left) == K::Annotated { f.tree.last_child(left).unwrap_or(left) } else { left };
        let mut hierarchy = Vec::new();
        self.property_hierarchy(named, &mut hierarchy);
        let mut hierarchy: Vec<Option<&[u8]>> = hierarchy.into_iter().map(Some).collect();
        self.parents_n(n, 1, &mut hierarchy);
        self.parents_n(n, 2, &mut hierarchy);
        let at = |i: usize| hierarchy.get(i).copied().flatten().map(<[u8]>::to_vec);
        Some(Property { names: CallNames { name: at(0)?, parent: at(1), parent_parent: at(2) }, value, property_at: left })
    }

    fn binary(&mut self, n: u32) {
        let Some(Property { names, value, property_at }) = self.assignment(n) else { return };
        self.property(&names.name, value, names.parent.as_deref().unwrap_or(b""), names.parent_parent.as_deref(), property_at, n);
    }

    // --- `checkMethodCall` ------------------------------------------------------------------

    fn method_call(&mut self, call: u32, name: &[u8], parent: Option<&[u8]>, args: &[u32], lambda: Option<u32>) {
        let f = self.f;
        if let Some((start, end)) = self.state.sdk_assignment {
            if matches!(name, b"release" | b"preview") && matches!(parent, Some(b"targetSdk" | b"compileSdk")) {
                let at = f.span(call).0;
                if at >= end {
                    self.state.sdk_assignment = None;
                } else if at >= start && name == b"preview" && parent == Some(b"compileSdk") {
                    self.state.compile_sdk = Some(CompileSdk::Unknown);
                } else if at >= start && name == b"release" {
                    let named = args.iter().find(|&&a| f.tree.child(a, K::ValueArgumentName).is_some_and(|n| f.text(n) == b"version"));
                    let value = named.copied().or_else(|| args.iter().copied().find(|&a| !is_named_arg(f, a)));
                    if let Some(value) = value.and_then(|a| arg_expression(f, a)) {
                        let property = parent.unwrap_or(b"").to_vec();
                        self.sdk_version(value, &property, call, true);
                    }
                }
            }
        }
        if name == b"jcenter" && parent == Some(b"repositories") {
            self.report(&JCENTER_REPOSITORY_OBSOLETE, call, call, "JCenter Maven repository is no longer receiving updates: newer library versions may be available elsewhere");
        } else if matches!(parent, Some(b"dependencies" | b"declarativeDependencies")) && name != b"files" && args.len() + usize::from(lambda.is_some()) >= 3 {
            // `implementation("group", "name", "version")`, named or not (`getKtsDependency`).
            let mut gav: [Option<Vec<u8>>; 3] = [None, None, None];
            let mut version_at = None;
            for (index, &arg) in args.iter().take(3).enumerate() {
                let target = match f.tree.child(arg, K::ValueArgumentName).map(|n| f.text(n)) {
                    Some(b"group") => 0,
                    Some(b"name") => 1,
                    Some(b"version") => 2,
                    _ => index,
                };
                gav[target] = arg_expression(f, arg).and_then(|v| literal(f, v));
                if target == 2 {
                    version_at = Some(arg);
                }
            }
            if let ([Some(group), Some(artifact), Some(version)], Some(at)) = (gav, version_at) {
                self.dependency(&group, &artifact, &version, at, call);
            }
        }
    }

    // --- `checkDslPropertyAssignment` -------------------------------------------------------

    fn property(&mut self, property: &[u8], value: u32, parent: &[u8], parent_parent: Option<&[u8]>, property_at: u32, statement: u32) {
        let f = self.f;
        let text = f.text(value);
        let new_dsl = property == b"version" && (parent == b"compileSdk" && parent_parent == Some(b"android") || parent == b"targetSdk" && parent_parent == Some(b"defaultConfig"));
        self.state.sdk_assignment = new_dsl.then(|| f.span(value));
        if new_dsl && parent == b"compileSdk" {
            // Read again below when it is a `release(…)`.
            self.state.compile_sdk = Some(CompileSdk::Unknown);
        }

        match property {
            b"targetSdkVersion" | b"targetSdk" | b"minSdkVersion" | b"minSdk" => {
                if parent == b"defaultConfig" {
                    self.sdk_version(value, property, statement, false);
                }
                return;
            }
            b"compileSdkVersion" | b"compileSdk" => {
                if parent.starts_with(b"android") || parent == b"this" && parent_parent == Some(b"android") {
                    self.sdk_version(value, property, statement, false);
                } else {
                    // Another receiver (`configure<LibraryExtension> { }`, …): which SDK the
                    // module ends up with, only the build knows.
                    self.state.compile_sdk = Some(CompileSdk::Unknown);
                }
            }
            b"compileSdkPreview" => self.state.compile_sdk = Some(CompileSdk::Unknown),
            _ => {}
        }

        if parent == b"defaultConfig" {
            if property == b"packageName" && is_string_literal(text) {
                self.report(&DEPRECATED, property_at, property_at, "Deprecated: Replace 'packageName' with 'applicationId'");
            }
            if property == b"versionCode" && is_digits(text) && std::str::from_utf8(text).ok().and_then(|t| t.parse::<i32>().ok()).is_some_and(|v| v >= 2_000_000_000) {
                self.report(&HIGH_APP_VERSION_CODE, statement, statement, "The 'versionCode' is very high and close to the max allowed value");
            }
        } else if parent == b"plugins" {
            match property {
                b"alias" => self.state.alias = true,
                b"id" => match literal(f, value).as_deref() {
                    Some(b"kotlin-android" | b"org.jetbrains.kotlin.android") => self.state.kotlin_android = true,
                    Some(b"kotlin-kapt" | b"org.jetbrains.kotlin.kapt") => self.state.kotlin_kapt = true,
                    Some(b"java" | b"java-library" | b"application" | b"org.gradle.java" | b"org.gradle.java-library" | b"org.gradle.application") => {
                        self.state.java_plugin = Some(statement);
                    }
                    Some(old @ (b"android" | b"android-library")) => {
                        let (old, new) = if old == b"android" { ("android", "com.android.application") } else { ("android-library", "com.android.library") };
                        self.report(&DEPRECATED, value, value, format!("'{old}' is deprecated; use '{new}' instead"));
                    }
                    _ => {}
                },
                _ => {}
            }
        } else if parent_parent == Some(b"plugins") && property == b"version" {
            // The plugin's version: another issue's business.
        } else if parent == b"dependencies" || parent == b"declarativeDependencies" || parent_parent == Some(b"dependencies") && property == b"implementation" {
            self.dependency_value(property, value, property_at, statement);
        } else if property == b"packageNameSuffix" {
            self.report(&DEPRECATED, property_at, property_at, "Deprecated: Replace 'packageNameSuffix' with 'applicationIdSuffix'");
        } else if property == b"applicationIdSuffix" {
            if literal(f, value).is_some_and(|s| text.len() > 2 && !s.starts_with(b".")) {
                self.report(&PATH, statement, statement, "Application ID suffix should probably start with a \".\"");
            }
        } else if parent == b"dataBinding" && matches!(property, b"enabled" | b"isEnabled") || parent == b"buildFeatures" && property == b"dataBinding" {
            if text == b"true" && self.state.kotlin_android && !self.state.kotlin_kapt && !self.state.alias {
                self.report(&DATA_BINDING_WITHOUT_KAPT, statement, statement, "If you plan to use data binding in a Kotlin project, you should apply the kotlin-kapt plugin.");
            }
        } else if (parent.is_empty() || parent == b"java") && property == b"sourceCompatibility" {
            self.state.source_compatibility = true;
        } else if (parent.is_empty() || parent == b"java") && property == b"targetCompatibility" {
            self.state.target_compatibility = true;
        } else if property == b"include" && parent == b"abi" || property == b"abiFilters" && parent == b"ndk" {
            if !contains(text, b"\"x86_64\"") && !contains(text, b"'x86_64'") {
                self.report(&CHROMEOS_ABI_SUPPORT, value, value, "Missing x86_64 ABI support for ChromeOS");
            }
        } else if parent == b"toolchain" && property == b"languageVersion" {
            self.state.source_compatibility = true;
            self.state.target_compatibility = true;
        }
    }

    /// A value in a `dependencies { }` block.
    fn dependency_value(&mut self, configuration: &[u8], value: u32, property_at: u32, statement: u32) {
        let f = self.f;
        let text = f.text(value);
        // `^files\(['"].*["']\)$`
        if text.starts_with(b"files(") && text.len() >= 9 && matches!(text[6], b'"' | b'\'') && text.ends_with(b")") && matches!(text[text.len() - 2], b'"' | b'\'') && !text.contains(&b'\n') {
            let path = &text[7..text.len() - 2];
            if contains(path, b"\\\\") {
                self.report(&PATH, value, value, "Do not use Windows file separators in .gradle files; use / instead");
            } else if path.starts_with(b"/") {
                self.report(&PATH, value, value, "Avoid using absolute paths in .gradle files");
            }
            return;
        }
        // `platform(…)`, `testFixtures(…)` and `enforcedPlatform(…)` are looked into.
        let at = if [&b"platform("[..], b"testFixtures(", b"enforcedPlatform("].iter().any(|w| text.starts_with(w)) && text.ends_with(b")") {
            let mut args = value_args(f, value);
            let (Some(inner), None) = (args.next(), args.next()) else { return };
            let Some(inner) = arg_expression(f, inner) else { return };
            inner
        } else {
            value
        };
        if is_annotation_processor(f, at) {
            self.annotation_processor(configuration, property_at, statement);
        }
        let Some(dependency) = literal(f, at).filter(|d| f.text(at).len() > 2 && !d.is_empty()) else { return };
        // `Dependency.parse`: `group:name[:version[:classifier]]`, after an `@extension`.
        let coordinate = match dependency.iter().rposition(|&b| b == b'@') {
            Some(i) => &dependency[..i],
            None => &dependency[..],
        };
        let mut parts = coordinate.split(|&b| b == b':');
        let (Some(group), Some(artifact), Some(version)) = (parts.next(), parts.next(), parts.next()) else { return };
        // The required version: what is before `!!`.
        let required = match version.windows(2).position(|w| w == b"!!") {
            Some(i) => &version[..i],
            None => version,
        };
        if required.ends_with(b"+") && !required.iter().any(|b| matches!(b, b'[' | b']' | b'(' | b')' | b',' | b'$')) {
            let message = format!("Avoid using + in version numbers; can lead to unpredictable and unrepeatable builds ({})", String::from_utf8_lossy(&dependency));
            self.report(&PLUS, at, at, message);
        }
        self.dependency(group, artifact, version, at, statement);
    }

    fn annotation_processor(&mut self, configuration: &[u8], property_at: u32, statement: u32) {
        let Ok(configuration) = std::str::from_utf8(configuration) else { return };
        for (exact, suffix) in [("api", "Api"), ("compile", "Compile"), ("implementation", "Implementation"), ("compileOnly", "CompileOnly")] {
            let replacement = if configuration == exact {
                "annotationProcessor".to_string()
            } else if let Some(prefix) = configuration.strip_suffix(suffix) {
                format!("{prefix}AnnotationProcessor")
            } else {
                continue;
            };
            let message = format!("Add annotation processor to processor path using `{replacement}` instead of `{configuration}`");
            self.report(&ANNOTATION_PROCESSOR_ON_COMPILE_PATH, statement, property_at, message);
        }
    }

    /// `checkDependency`, for the Google Play services issues and `CoreLibDesugaringV1`. `at` is
    /// the version (or the whole coordinate), `statement` the declaration.
    fn dependency(&mut self, group: &[u8], artifact: &[u8], version: &[u8], at: u32, statement: u32) {
        if group == b"com.android.tools" && artifact == b"desugar_jdk_libs" {
            if let Some(lower) = desugar_v1(version) {
                self.found.push((at, Out::Desugar(at, lower)));
            }
            return;
        }
        if group != GMS.as_bytes() {
            return;
        }
        let required = match version.windows(2).position(|w| w == b"!!") {
            Some(i) => &version[..i],
            None => version,
        };
        if artifact == b"play-services" && at_least_650(required) {
            self.report(&BUNDLED_GMS, at, at, "Avoid using bundled version of Google Play services SDK.");
        }
        // Versions whose identifier is the text as written.
        if version.is_empty() || !version.iter().all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-')) {
            return;
        }
        if artifact == b"play-services-instantapps" {
            self.report(
                &INSTANT_APP_DEPRECATION,
                statement,
                statement,
                "Instant Apps support will be removed by Google Play in December 2025. Publishing and all Google Play Instant APIs will no longer work. Tooling support will be removed in Android Studio Otter Feature Drop.",
            );
        }
        if artifact == b"play-services-appindexing" {
            let message = format!(
                "Deprecated: Replace '{GMS}:play-services-appindexing:{}' with 'com.google.firebase:firebase-appindexing:10.0.0' or above. More info: http://firebase.google.com/docs/app-indexing/android/migrate",
                String::from_utf8_lossy(version)
            );
            self.report(&DEPRECATED, at, at, message);
        }
    }

    // --- SDK levels -------------------------------------------------------------------------

    /// `checkSdkVersion`.
    fn sdk_version(&mut self, value: u32, property: &[u8], statement: u32, new_dsl: bool) {
        let f = self.f;
        let text = f.text(value);
        let can_be_int = matches!(property, b"compileSdkVersion" | b"targetSdkVersion" | b"minSdkVersion" | b"compileSdk" | b"targetSdk" | b"minSdk");
        if matches!(property, b"compileSdkVersion" | b"compileSdk") {
            // Unless it is an integer, read below.
            self.state.compile_sdk = Some(crate::rules::android::catalog_version_ref(text).map_or(CompileSdk::Unknown, |alias| CompileSdk::Catalog(alias.to_vec())));
        }
        let version = if is_string_literal(text) {
            let Some(string) = literal(f, value) else { return };
            if text.len() > 2 && is_digits(&string) && can_be_int {
                let message = format!("Use an integer rather than a string here (replace {} with just {})", String::from_utf8_lossy(text), String::from_utf8_lossy(&string));
                self.report(&STRING_INTEGER, statement, statement, message);
                return;
            }
            let can_be_string = matches!(property, b"compileSdkVersion" | b"targetSdkVersion" | b"minSdkVersion" | b"compileSdkPreview" | b"targetSdkPreview" | b"minSdkPreview");
            if !can_be_string {
                let property = String::from_utf8_lossy(property);
                let message = if new_dsl {
                    "`release` does not support strings; did you mean `preview`?".to_string()
                } else if property.ends_with("Sdk") {
                    format!("`{property}` does not support strings; did you mean `{property}Preview` ?")
                } else {
                    format!("`{property}` does not support strings")
                };
                self.report(&STRING_INTEGER, statement, statement, message);
            }
            // A codename: not read.
            return;
        } else {
            // `java.lang.Long.decode`.
            let Some(n) = decode(text).filter(|&n| n <= i64::from(i32::MAX)) else { return };
            if !can_be_int {
                return;
            }
            n as i32
        };
        match property {
            b"minSdkVersion" | b"minSdk" => {
                if (1..LOWEST_ACTIVE_API).contains(&version) {
                    let message = format!("The value of minSdkVersion ({version}) is too low. It can be incremented without noticeably reducing the number of supported devices.");
                    self.report(&MIN_SDK_TOO_LOW, statement, statement, message);
                }
            }
            b"targetSdkVersion" | b"targetSdk" => {
                if not_latest_target(version) {
                    self.found.push((statement, Out::Target(statement)));
                }
            }
            b"compileSdkVersion" | b"compileSdk" => self.state.compile_sdk = Some(CompileSdk::Level(version)),
            _ => {}
        }
    }
}

/// `checkCoreLibraryDesugaringCompatibility`: the version's lower bound, when its major version is
/// 1, as lint writes it in the message: a plain version (`1.2.3`), one required strictly
/// (`1.2.3!!`), or a dynamic one (`1.2.+`, whose lower bound lint names
/// `prefix infimum version for "1.2"`). A range or anything else is left out (a miss).
fn desugar_v1(version: &[u8]) -> Option<Vec<u8>> {
    let (lower, prefix) = match version.strip_suffix(b".+") {
        Some(prefix) => (prefix, true),
        None => (version.strip_suffix(b"!!").unwrap_or(version), false),
    };
    let mut parts = lower.split(|&b| b == b'.');
    let plain = |p: &[u8]| !p.is_empty() && p.iter().all(u8::is_ascii_digit) && (p == b"0" || p[0] != b'0');
    if parts.next() != Some(&b"1"[..]) || !parts.all(plain) {
        return None;
    }
    Some(if prefix { [&b"prefix infimum version for \""[..], lower, b"\""].concat() } else { lower.to_vec() })
}

/// The value of a string with no template: a literal, or literals joined by `+`. `None` for
/// anything lint would have to evaluate.
fn literal(f: &KtFile, e: u32) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    // lint takes a value for a string when it starts with a quote.
    (f.text(e).starts_with(b"\"") && append(f, e, &mut out)).then_some(out)
}

fn append(f: &KtFile, e: u32, out: &mut Vec<u8>) -> bool {
    let tree = f.tree;
    match tree.k(e) {
        K::Binary if f.op_kind(e) == T::Plus => tree.children(e).filter(|&c| tree.k(c) != K::OperationRef).all(|c| append(f, c, out)),
        K::StringTemplate => tree.children(e).all(|entry| match tree.k(entry) {
            K::LiteralStringEntry => {
                out.extend_from_slice(f.text(entry));
                true
            }
            K::EscapeStringEntry => match f.text(entry) {
                b"\\$" => {
                    out.push(b'$');
                    true
                }
                b"\\\"" => {
                    out.push(b'"');
                    true
                }
                b"\\\\" => {
                    out.push(b'\\');
                    true
                }
                b"\\'" => {
                    out.push(b'\'');
                    true
                }
                _ => false,
            },
            _ => false,
        }),
        _ => false,
    }
}

/// Whether the dependency string's `group:name` (all before its last `:`) is one of lint's common
/// annotation processors. A template may stand for the version: whatever lint evaluates it to
/// follows the last colon, so long as it brings no colon of its own.
fn is_annotation_processor(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    if tree.k(e) != K::StringTemplate || f.text(e).len() <= 2 {
        return literal(f, e).is_some_and(|d| processor_before_last_colon(&d));
    }
    let mut rendered = Vec::new();
    for entry in tree.children(e) {
        match tree.k(entry) {
            K::LiteralStringEntry => rendered.extend_from_slice(f.text(entry)),
            K::ShortTemplateEntry | K::LongTemplateEntry => {
                if f.text(entry).contains(&b':') || may_hold_colon(f, entry) {
                    return false;
                }
                rendered.extend_from_slice(b"${}");
            }
            _ => return false,
        }
    }
    processor_before_last_colon(&rendered)
}

fn processor_before_last_colon(dependency: &[u8]) -> bool {
    let Some(i) = dependency.iter().rposition(|&b| b == b':') else { return false };
    ANNOTATION_PROCESSORS.iter().any(|p| p.as_bytes() == &dependency[..i])
}

/// Whether a name a template uses is declared in the script with a value that has a colon.
fn may_hold_colon(f: &KtFile, entry: u32) -> bool {
    let tree = f.tree;
    tree.descendants(entry).filter(|&n| tree.k(n) == K::NameRef).any(|name| {
        (0..tree.len()).any(|p| tree.k(p) == K::Property && f.name(p) == Some(f.text(name)) && initializer(f, p).is_some_and(|i| f.text(i).contains(&b':')))
    })
}

/// Whether Gradle version `version` includes or is after 6.5.0, for the plain forms: dotted
/// numbers, a `+` prefix, `[x,y)` ranges are not read.
fn at_least_650(version: &[u8]) -> bool {
    let (numbers, prefix) = match version.strip_suffix(b"+") {
        Some(rest) => (rest.strip_suffix(b".").unwrap_or(rest), true),
        None => (version, false),
    };
    if prefix && numbers.is_empty() {
        return true;
    }
    let Ok(numbers) = std::str::from_utf8(numbers) else { return false };
    let Ok(parts) = numbers.split('.').map(str::parse::<u64>).collect::<Result<Vec<u64>, _>>() else { return false };
    let wanted = [6u64, 5, 0];
    if prefix {
        // `6.+` and `6.5.+` include 6.5.0; `7.+` is after it.
        let n = parts.len().min(3);
        parts[..n] >= wanted[..n]
    } else {
        parts[..] >= wanted[..]
    }
}

fn is_string_literal(token: &[u8]) -> bool {
    token.len() >= 2 && (token[0] == b'"' && token[token.len() - 1] == b'"' || token[0] == b'\'' && token[token.len() - 1] == b'\'')
}

fn is_digits(token: &[u8]) -> bool {
    !token.is_empty() && token.iter().all(u8::is_ascii_digit)
}

/// `java.lang.Long.decode`, without the signs.
fn decode(token: &[u8]) -> Option<i64> {
    let t = std::str::from_utf8(token).ok()?;
    let (radix, digits) = if let Some(rest) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).or_else(|| t.strip_prefix('#')) {
        (16, rest)
    } else if t.len() > 1 && t.starts_with('0') {
        (8, &t[1..])
    } else {
        (10, t)
    };
    if !digits.bytes().next()?.is_ascii_alphanumeric() {
        return None;
    }
    i64::from_str_radix(digits, radix).ok()
}

#[cfg(test)]
mod tests {
    use super::desugar_v1;

    #[test]
    fn desugar_v1_lower_bounds() {
        let lower = |v: &str| desugar_v1(v.as_bytes()).map(|l| String::from_utf8(l).unwrap());
        assert_eq!(lower("1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(lower("1.0.10").as_deref(), Some("1.0.10"));
        assert_eq!(lower("1.2.3!!").as_deref(), Some("1.2.3"));
        assert_eq!(lower("1.+").as_deref(), Some("prefix infimum version for \"1\""));
        assert_eq!(lower("1.1.+").as_deref(), Some("prefix infimum version for \"1.1\""));
        for silent in ["2.0.4", "10.0", "1.2.3-rc01", "[1.0,2.0)", "1.02", "1.2.3!!1.2.2", "$v", "", "1.", "1+"] {
            assert_eq!(lower(silent), None, "{silent}");
        }
    }
}
