//! The part of lint's `GradleDetector` that reads a module's build script by itself: what lint's
//! `UastGradleVisitor` feeds `checkDslPropertyAssignment` and `checkMethodCall`, for
//! `build.gradle.kts` (see groovy_gradle.rs for the optional Groovy scanner).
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
//!   evaluator and the build model give it a value, except `AnnotationProcessorOnCompilePath` and
//!   `BomWithoutPlatform`, which need only the literal `group:name`;
//! - version catalog references (`libs.…`), except `BomWithoutPlatform`'s and a target SDK's, and a
//!   platform codename that is not a target SDK (`compileSdkVersion("android-S")`);
//! - `DataBindingWithoutKapt` where the `plugins { }` block has an `alias(…)`, which may be kapt.

use super::contains;
use crate::rules::prelude::*;

const fn issue(id: &'static str, set: &'static str, severity: Severity, default_active: bool) -> RuleMeta {
    RuleMeta { id, origin: Origin::Lint, set, default_active, severity, default_excludes: &[], aliases: &[] }
}

pub static REMOTE: RuleMeta = issue("NewerVersionAvailable", "Correctness", Severity::Warning, true);
pub static KTX: RuleMeta = issue("KtxExtensionAvailable", "Productivity", Severity::Info, true);
pub static DEPENDENCY: RuleMeta = issue("GradleDependency", "Correctness", Severity::Warning, true);
pub static OUTDATED: RuleMeta = issue("OutdatedLibrary", "Compliance", Severity::Warning, true);
pub static RISKY: RuleMeta = issue("RiskyLibrary", "Security", Severity::Warning, true);
pub static VULNERABILITY: RuleMeta = issue("PlaySdkIndexVulnerability", "Compliance", Severity::Error, true);
pub static GENERIC: RuleMeta = issue("PlaySdkIndexGenericIssues", "Compliance", Severity::Error, false);
pub static POLICY: RuleMeta = issue("PlaySdkIndexNonCompliant", "Compliance", Severity::Error, true);
pub static SDK_DEPRECATED: RuleMeta = issue("PlaySdkIndexDeprecated", "Security", Severity::Error, true);
pub static PLUGIN_VERSION: RuleMeta = issue("GradlePluginVersion", "Correctness", Severity::Error, true);
pub static ANNOTATION_PROCESSOR_ON_COMPILE_PATH: RuleMeta = issue("AnnotationProcessorOnCompilePath", "Performance", Severity::Warning, true);
pub static BOM_WITHOUT_PLATFORM: RuleMeta = issue("BomWithoutPlatform", "Correctness", Severity::Warning, true);
pub static BUNDLED_GMS: RuleMeta = issue("UseOfBundledGooglePlayServices", "Performance", Severity::Warning, true);
pub static CHROMEOS_ABI_SUPPORT: RuleMeta = issue("ChromeOsAbiSupport", "Correctness:Chrome OS", Severity::Warning, true);
pub static CORE_LIB_DESUGARING_V1: RuleMeta = issue("CoreLibDesugaringV1", "Correctness", Severity::Error, true);
pub static DATA_BINDING_WITHOUT_KAPT: RuleMeta = issue("DataBindingWithoutKapt", "Correctness", Severity::Warning, true);
pub static DEPRECATED: RuleMeta = issue("GradleDeprecated", "Correctness", Severity::Warning, true);
pub static DEPRECATED_CONFIGURATION: RuleMeta = issue("GradleDeprecatedConfiguration", "Correctness", Severity::Warning, true);
pub static EXPIRED_TARGET_SDK_VERSION: RuleMeta = issue("ExpiredTargetSdkVersion", "Compliance", Severity::Error, true);
pub static EXPIRING_TARGET_SDK_VERSION: RuleMeta = issue("ExpiringTargetSdkVersion", "Compliance", Severity::Warning, true);
pub static HIGH_APP_VERSION_CODE: RuleMeta = issue("HighAppVersionCode", "Correctness", Severity::Error, true);
pub static INSTANT_APP_DEPRECATION: RuleMeta = issue("InstantAppDeprecation", "Correctness", Severity::Warning, true);
pub static JAVA_PLUGIN_LANGUAGE_LEVEL: RuleMeta = issue("JavaPluginLanguageLevel", "Interoperability", Severity::Warning, true);
pub static JCENTER_REPOSITORY_OBSOLETE: RuleMeta = issue("JcenterRepositoryObsolete", "Correctness", Severity::Warning, true);
pub static LIFECYCLE_ANNOTATION_PROCESSOR_WITH_JAVA8: RuleMeta = issue("LifecycleAnnotationProcessorWithJava8", "Performance", Severity::Warning, true);
pub static MIN_SDK_TOO_LOW: RuleMeta = issue("MinSdkTooLow", "Correctness", Severity::Warning, false);
pub static PATH: RuleMeta = issue("GradlePath", "Correctness", Severity::Warning, true);
pub static PLUS: RuleMeta = issue("GradleDynamicVersion", "Correctness", Severity::Warning, true);
pub static STRING_INTEGER: RuleMeta = issue("StringShouldBeInt", "Correctness", Severity::Error, true);
pub static TARGET_NEWER: RuleMeta = issue("OldTargetApi", "Correctness", Severity::Warning, true);

/// lint 9.6's `LOWEST_ACTIVE_API`.
const LOWEST_ACTIVE_API: i32 = 16;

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

/// lint's `commonBoms` (9.6).
static BOMS: &[&str] = &[
    "androidx.compose:compose-bom",
    "com.google.firebase:firebase-bom",
    "org.jetbrains.kotlin:kotlin-bom",
    "org.jetbrains.kotlinx:kotlinx-coroutines-bom",
    "io.ktor:ktor-bom",
    "com.squareup.okio:okio-bom",
    "com.squareup.okhttp3:okhttp-bom",
    "com.squareup.wire:wire-bom",
    "com.fasterxml.jackson:jackson-bom",
    "io.grpc:grpc-bom",
    "org.http4k:http4k-bom",
    "org.http4k:http4k-connect-bom",
    "org.junit:junit-bom",
    "io.kotest:kotest-bom",
    "io.cucumber:cucumber-bom",
    "io.arrow-kt:arrow-stack",
    "io.sentry:sentry-bom",
    "dev.chrisbanes.compose:compose-bom",
    "org.ow2.asm:asm-bom",
    "software.amazon.awssdk:bom",
    "com.walletconnect:android-bom",
];

pub const BOM_MESSAGE: &str = "BOM should be added with a call to platform()";

/// Whether a version catalog's coordinate (`group:name:version`) is one of lint's common BOMs.
pub fn is_bom(coordinate: &str) -> bool {
    before_last_colon_in(coordinate.as_bytes(), BOMS)
}

/// What a script has said so far, in the order the visitor reads it (lint keeps these as fields of
/// the detector).
#[derive(Default)]
struct State {
    buildscript_repo: bool,
    google_repo: bool,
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
    /// The Android plugins it applies with `apply(plugin = "…")`, which the project's list of a
    /// module's plugins does not have.
    applied_plugins: Vec<String>,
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

/// A target SDK a build script sets.
enum TargetSdk {
    Level(i32),
    /// `libs.versions.x.get().toInt()` (the accessor `x`).
    Catalog(Vec<u8>),
}

enum Out {
    Coordinate(u32, Vec<u8>, Vec<u8>, Vec<u8>),
    Report(&'static RuleMeta, u32, String),
    /// A target SDK level, at its statement: what it is depends on the module and the date.
    Target(u32, TargetSdk),
    /// A `desugar_jdk_libs` 1.x dependency (`CoreLibDesugaringV1`), at its node, with the version
    /// for the message: whether it is reported depends on the module's compile SDK.
    Desugar(u32, Vec<u8>),
    /// A BOM that is not in a `platform(…)` (`BomWithoutPlatform`), at its value; with an alias, a
    /// library of the `libs` catalog, which says whether it is one.
    Bom(u32, Vec<u8>),
    /// A deprecated configuration, at its name: the message may depend on the module's type.
    DeprecatedConfiguration(u32, Vec<u8>),
    /// The Lifecycle annotation processor (`LifecycleAnnotationProcessorWithJava8`), at its value:
    /// whether it is reported depends on the module's Java level.
    Lifecycle(u32),
}

struct Visit<'a, 'f> {
    f: &'a KtFile<'f>,
    state: State,
    found: Vec<(u32, Out)>,
    /// The strings `dependency_strings` asks for.
    strings: Option<Vec<(u32, Option<Vec<u8>>)>>,
}

/// The strings a `dependencies { }` block of the script gives as `configuration("…")`, in lint's
/// order, each with its `group:name`: `None` where greenlight cannot tell what lint makes of it. A
/// value that is no string (`libs.x`, `project(…)`, a variable) is not listed.
pub fn dependency_strings(f: &KtFile) -> Vec<(u32, Option<Vec<u8>>)> {
    let mut v = Visit { f, state: State::default(), found: Vec::new(), strings: Some(Vec::new()) };
    for n in 0..f.tree.len() {
        match f.tree.k(n) {
            K::Call => v.call(n),
            K::Binary => v.binary(n),
            _ => {}
        }
    }
    v.strings.unwrap_or_default()
}

/// What the visitor says of a call: its name, and the names of what is around it.
pub struct CallNames {
    pub name: Vec<u8>,
    pub parent: Option<Vec<u8>>,
    pub parent_parent: Option<Vec<u8>>,
}

/// The names lint hands `checkMethodCall` with a call (`K::Call`); `None` for one with no name.
pub fn call_names(f: &KtFile, call: u32) -> Option<CallNames> {
    Visit { f, state: State::default(), found: Vec::new(), strings: None }.call_names(call)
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
    let v = Visit { f, state: State::default(), found: Vec::new(), strings: None };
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
    let v = Visit { f, state: State::default(), found: Vec::new(), strings: None };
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
    let mut v = Visit { f, state: State::default(), found: Vec::new(), strings: None };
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
    // `targetProjectPath` is a `com.android.test` module's, whatever plugin of the build made it one.
    let no_lint_task = !has_lint_task(v.state.applied_plugins.iter().map(String::as_str)) || contains(f.src, b"targetProjectPath");
    for (node, found) in v.found {
        match found {
            Out::Bom(..) | Out::DeprecatedConfiguration(..) | Out::Lifecycle(..) if no_lint_task => {}
            Out::Coordinate(at, group, artifact, version) => {
                if group != b"com.android.tools.build" || !v.state.buildscript_repo || v.state.google_repo {
                    // Bit zero records the Kotlin plugin. The legacy Index
                    // check points inside a literal coordinate, excluding quotes.
                    let mut flags = u64::from(v.state.kotlin_android);
                    if out.is_enabled(&GENERIC) {
                        let text = f.text(at);
                        if text.starts_with(b"\"") && text.contains(&b':') {
                            let quotes = if text.starts_with(b"\"\"\"") { 3 } else { 1 };
                            flags |= quotes << 1;
                        }
                    }
                    out.fact(super::COORDINATE, node, f.span(at).0, &group, &artifact, &version, flags);
                }
            }
            Out::Report(issue, at, msg) => out.report(issue, node, f.span(at).0, msg),
            Out::Target(at, sdk) => {
                let at = f.span(at).0;
                let expiring = contains(f.src, b"noinspection ") && crate::engine::text_comment_suppressed(f.src, at as usize, &EXPIRING_TARGET_SDK_VERSION);
                let (accessor, level): (&[u8], i32) = match &sdk {
                    TargetSdk::Level(level) => (b"", *level),
                    TargetSdk::Catalog(accessor) => (accessor, 0),
                };
                out.fact(super::SCRIPT_TARGET, node, at, accessor, b"", b"", super::target_sdk::packed(level, expiring));
            }
            Out::Desugar(at, version) => {
                let (alias, compile_sdk): (&[u8], u64) = match &v.state.compile_sdk {
                    None => (b"", super::SCRIPT_SDK_UNSET),
                    Some(CompileSdk::Level(level)) => (b"", u64::try_from(*level).unwrap_or(super::SCRIPT_SDK_UNREAD)),
                    Some(CompileSdk::Catalog(alias)) => (alias, super::SCRIPT_SDK_UNREAD),
                    Some(CompileSdk::Unknown) => (b"", super::SCRIPT_SDK_UNREAD),
                };
                out.fact(super::SCRIPT_DESUGAR, node, f.span(at).0, &version, alias, b"", compile_sdk);
            }
            Out::Lifecycle(at) => {
                let flags = super::java_level::script_flags(f);
                out.fact(super::SCRIPT_LIFECYCLE, node, f.span(at).0, b"", b"", b"", flags);
            }
            Out::Bom(at, alias) => out.fact(super::SCRIPT_BOM, node, f.span(at).0, &alias, b"", b"", 0),
            Out::DeprecatedConfiguration(at, name) => {
                let features = contains(f.src, b"dynamicFeatures") && (0..tree.len()).any(|n| sets_dynamic_features(f, n));
                out.fact(super::SCRIPT_CONFIGURATION, node, f.span(at).0, &name, b"", b"", u64::from(features));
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
    /// (`@Suppress("X") implementation(…)`, which lint's visitor reaches all the same). `a ?: b` is
    /// no binary expression to UAST: a call in one is in no block.
    fn surrounding_call(&self, n: u32) -> Option<u32> {
        let tree = self.f.tree;
        let mut x = n;
        loop {
            let p = tree.parent_of(x)?;
            match tree.k(p) {
                K::Binary if self.f.op_kind(p) == T::Elvis => return None,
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
        let is_binary = |p: u32| tree.k(p) == K::Binary && self.f.op_kind(p) != T::Elvis;
        while let Some(p) = tree.parent_of(x).filter(|&p| is_binary(p) || tree.k(p) == K::Annotated && tree.last_child(p) == Some(x)) {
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
        self.android_plugin(call, name, parent).is_some()
    }

    /// The Android plugin a call applies by its id.
    fn android_plugin(&self, call: u32, name: &[u8], parent: Option<&[u8]>) -> Option<String> {
        let f = self.f;
        if !(name == b"id" && parent == Some(b"plugins") || name == b"apply" && parent.is_none()) {
            return None;
        }
        let first = value_args(f, call).next().and_then(|a| arg_expression(f, a))?;
        let id = literal(f, first).filter(|id| id.starts_with(b"com.android.") && !self.is_not_applied(call))?;
        String::from_utf8(id).ok()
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
        (!matches!(f.tree.k(value), K::Lambda | K::Fun) && self.is_statement_of_lambda(call)).then_some(value)
    }

    fn call(&mut self, call: u32) {
        let f = self.f;
        let tree = f.tree;
        let Some(CallNames { name, parent, parent_parent }) = self.call_names(call) else { return };
        let name = &name[..];

        if parent.as_deref() == Some(b"repositories") && parent_parent.as_deref() == Some(b"buildscript") {
            self.state.buildscript_repo = true;
            self.state.google_repo |= name == b"google";
        }
        // What makes this a module lint analyses.
        if self.says_android(call, name, parent.as_deref()) {
            self.state.linted = true;
            if name == b"apply" {
                self.state.applied_plugins.extend(self.android_plugin(call, name, parent.as_deref()));
            }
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

    // SdkConstants from the lint 9.6.0-alpha08 oracle. Leave ranges and templates undecided.
    fn check_plugin_version(&mut self, version: &[u8], statement: u32) {
        if major_minor(version).is_some_and(|v| v < (7, 3)) {
            self.report(&PLUGIN_VERSION, statement, statement,
                "You must use a newer version of the Android Gradle plugin. The minimum supported version is 7.3.0 and the recommended version is 9.5.3");
        }
    }

    fn binary(&mut self, n: u32) {
        let f = self.f;
        // Kotlin DSL spells plugin versions as infix expressions.
        if f.tree.child(n, K::OperationRef).is_some_and(|op| f.text(op) == b"version")
            && self.surrounding_call(n).and_then(|c| callee_name(f, c)) == Some(b"plugins")
        {
            let Some(id) = f.tree.first_child(n).filter(|&c| callee_name(f, c) == Some(b"id")) else { return };
            let Some(plugin) = value_args(f, id).next().and_then(|a| arg_expression(f, a)).and_then(|v| literal(f, v)) else { return };
            let Some(version) = f.tree.last_child(n).and_then(|v| literal(f, v)) else { return };
            if android_plugin(&plugin) {
                self.check_plugin_version(&version, n);
            }
            return;
        }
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
                } else if at >= start {
                    let parameter: &[u8] = if name == b"release" { b"version" } else { b"codeName" };
                    let named = args.iter().find(|&&a| f.tree.child(a, K::ValueArgumentName).is_some_and(|n| f.text(n) == parameter));
                    let value = named.copied().or_else(|| args.iter().copied().find(|&a| !is_named_arg(f, a)));
                    if let Some(value) = value.and_then(|a| arg_expression(f, a)) {
                        if name == b"release" {
                            let property = parent.unwrap_or(b"").to_vec();
                            self.sdk_version(value, &property, call, true);
                        } else if let Some(name) = f.text(value).strip_prefix(b"\"").and_then(|t| t.strip_suffix(b"\"")) {
                            // lint has only the argument's text here.
                            self.target_codename(name, call);
                        }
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
        } else if let (b"dependencies", Some(strings)) = (parent, &mut self.strings) {
            strings.extend(dependency_string(f, value).map(|library| (value, library)));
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
        // `checkDeprecatedConfigurations`. lint asks for the Android Gradle Plugin 3.0.0 or later,
        // and lint 9.6 runs with no other.
        if DEPRECATED_CONFIGURATIONS.iter().any(|(old, _)| replace_configuration(configuration, old, "").is_some()) {
            // `@Suppress("X") fooCompile = …`: the annotation is around the name.
            let name = if f.tree.k(property_at) == K::Annotated { f.tree.last_child(property_at).unwrap_or(property_at) } else { property_at };
            self.found.push((name, Out::DeprecatedConfiguration(property_at, configuration.to_vec())));
        }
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
        if names_one_of(f, at, ANNOTATION_PROCESSORS) {
            self.annotation_processor(configuration, property_at, statement);
        }
        // What lint would have to evaluate is not looked into (a miss).
        let mut rendered = Vec::new();
        if f.text(at).starts_with(b"\"") {
            if f.tree.k(at) == K::DotQualified {
                // `"g:n:VERSION".replace("VERSION", v)` counts as written.
                rendered.extend_from_slice(f.text(at));
            } else {
                render(f, at, &mut rendered);
            }
        }
        if super::java_level::is_processor(&rendered) {
            self.found.push((value, Out::Lifecycle(value)));
        }
        // `checkForBomUsageWithoutPlatform`.
        if (matches!(configuration, b"implementation" | b"api") || configuration.ends_with(b"Implementation") || configuration.ends_with(b"Api"))
            && !text.starts_with(b"platform(")
            && !text.starts_with(b"enforcedPlatform(")
        {
            if let Some(alias) = text.strip_prefix(b"libs.") {
                if is_accessor(alias) {
                    self.found.push((value, Out::Bom(value, alias.to_vec())));
                }
            } else if names_one_of(f, at, BOMS) {
                self.found.push((value, Out::Bom(value, Vec::new())));
            }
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

    /// `checkDependency`, for the Google Play services issues and `CoreLibDesugaringV1`. `at` is the
    /// version (or the whole coordinate), `statement` the declaration.
    fn dependency(&mut self, group: &[u8], artifact: &[u8], version: &[u8], at: u32, statement: u32) {
        if !version.is_empty() {
            self.found.push((statement, Out::Coordinate(at, group.to_vec(), artifact.to_vec(), version.to_vec())));
        }
        if android_plugin(group) && (artifact == b"gradle" || artifact.strip_suffix(b".gradle.plugin") == Some(group)) {
            self.check_plugin_version(version, statement);
        }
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
            if property == b"targetSdkVersion" {
                self.target_codename(&string, statement);
            }
            return;
        } else {
            if matches!(property, b"targetSdkVersion" | b"targetSdk") {
                if let Some(accessor) = text.strip_prefix(b"libs.versions.").and_then(|t| t.strip_suffix(b".get().toInt()")).filter(|a| is_accessor(a)) {
                    self.found.push((statement, Out::Target(statement, TargetSdk::Catalog(accessor.to_vec()))));
                    return;
                }
            }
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
                self.target(version, statement);
            }
            b"compileSdkVersion" | b"compileSdk" => {
                self.state.compile_sdk = Some(CompileSdk::Level(version));
                const HIGHEST_KNOWN_API: i32 = 37;
                if (1..HIGHEST_KNOWN_API).contains(&version) {
                    let property = String::from_utf8_lossy(property);
                    self.report(&DEPENDENCY, statement, statement, format!("A newer version of `{property}` than {version} is available: {HIGHEST_KNOWN_API}"));
                }
            }
            _ => {}
        }
    }

    fn target(&mut self, version: i32, statement: u32) {
        if super::target_sdk::is_checked(version) {
            self.found.push((statement, Out::Target(statement, TargetSdk::Level(version))));
        }
    }

    /// A target SDK stated by the name of its platform.
    fn target_codename(&mut self, name: &[u8], statement: u32) {
        if let Some(version) = super::target_sdk::codename_level(name) {
            self.target(version, statement);
        }
    }
}

/// `DeprecatedConfiguration`: the configurations the plugin's version 3.0.0 replaced, and by what.
static DEPRECATED_CONFIGURATIONS: &[(&str, &str)] = &[("compile", "implementation"), ("provided", "compileOnly"), ("apk", "runtimeOnly")];

/// `configuration` with `new` in the place of `old`, where it is `old` or ends in it
/// (`debugCompile` for `compile`).
fn replace_configuration(configuration: &[u8], old: &str, new: &str) -> Option<String> {
    let configuration = std::str::from_utf8(configuration).ok()?;
    if configuration == old {
        return Some(new.to_string());
    }
    let capitalized = |name: &str| name.get(..1).map_or(String::new(), |c| c.to_ascii_uppercase() + &name[1..]);
    configuration.strip_suffix(&capitalized(old)).map(|prefix| prefix.to_string() + &capitalized(new))
}

/// lint's message for a deprecated configuration. `suggest_api` says whether another module can
/// consume the module (`suggestApiConfigurationUse`): then `compile` may as well become `api`,
/// outside tests. `None` when that is not known.
pub fn deprecated_configuration_message(configuration: &str, suggest_api: impl FnOnce() -> Option<bool>) -> Option<String> {
    let name = configuration.as_bytes();
    let (old, replacement) = DEPRECATED_CONFIGURATIONS.iter().find_map(|(old, new)| Some((*old, replace_configuration(name, old, new)?)))?;
    let in_tests = configuration.starts_with("test") || configuration.starts_with("androidTest");
    if old != "compile" || in_tests || !suggest_api()? {
        return Some(format!("`{configuration}` is deprecated; replace with `{replacement}`"));
    }
    let api = replace_configuration(name, old, "api")?;
    Some(format!(
        "`{configuration}` is deprecated; replace with either `{api}` to maintain current behavior, or `{replacement}` to improve build performance by not sharing this dependency transitively."
    ))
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

/// `getStringLiteralValue` and `Dependency.parse` of a value: `None` when it is no string or has no
/// group, `Some(None)` when greenlight cannot tell its `group:name`.
fn dependency_string(f: &KtFile, value: u32) -> Option<Option<Vec<u8>>> {
    let text = f.text(value);
    if text.len() <= 2 {
        return None;
    }
    if !text.starts_with(b"\"") {
        // A sum that starts with something else may be a string, and one of several dollars is;
        // `getNamedDependency` reads any text with a `version:`.
        let unsure = f.tree.k(value) == K::Binary || text.starts_with(b"$") || contains(text, b"version:");
        return unsure.then_some(None);
    }
    let mut rendered = Vec::new();
    if !render(f, value, &mut rendered) {
        return Some(None);
    }
    let end = rendered.iter().rposition(|&b| b == b'@').unwrap_or(rendered.len());
    let mut colons = rendered[..end].iter().enumerate().filter(|(_, &b)| b == b':').map(|(i, _)| i);
    let first = colons.next();
    let library = &rendered[..colons.next().unwrap_or(end)];
    if library.iter().any(|b| matches!(b, b'$' | b'\\')) {
        return Some(None);
    }
    first.map(|_| Some(library.to_vec()))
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

/// Whether the dependency string's `group:name` (all before its last `:`) is one of a list. A
/// template, or what is added to a string (`"…:" + version`), may stand for the version: whatever
/// lint evaluates it to follows the last colon, so long as it brings no colon of its own.
fn names_one_of(f: &KtFile, e: u32, list: &[&str]) -> bool {
    let mut rendered = Vec::new();
    // lint takes a value for a string when it starts with a quote.
    f.text(e).len() > 2 && f.text(e).starts_with(b"\"") && render(f, e, &mut rendered) && before_last_colon_in(&rendered, list)
}

/// A string as lint puts it together, with `${}` for what it would have to evaluate. `false` when
/// that may have a colon.
fn render(f: &KtFile, e: u32, out: &mut Vec<u8>) -> bool {
    let tree = f.tree;
    match tree.k(e) {
        K::Binary if f.op_kind(e) == T::Plus => tree.children(e).filter(|&c| tree.k(c) != K::OperationRef).all(|c| render(f, c, out)),
        K::StringTemplate => tree.children(e).all(|entry| match tree.k(entry) {
            K::LiteralStringEntry => {
                out.extend_from_slice(f.text(entry));
                true
            }
            K::EscapeStringEntry => {
                out.extend_from_slice(f.text(entry));
                // `\u003a` is a colon.
                !f.text(entry).starts_with(b"\\u")
            }
            _ => render(f, entry, out),
        }),
        _ => {
            out.extend_from_slice(b"${}");
            !f.text(e).contains(&b':') && !may_hold_colon(f, e)
        }
    }
}

fn before_last_colon_in(dependency: &[u8], list: &[&str]) -> bool {
    let Some(i) = dependency.iter().rposition(|&b| b == b':') else { return false };
    list.iter().any(|p| p.as_bytes() == &dependency[..i])
}

/// Whether lint has a task in a module that applies these plugins: not where its Android plugin is
/// one of another kind (`com.android.test`, a fused library, an asset pack), nor the multiplatform
/// library's without `com.android.lint`.
pub fn has_lint_task<'s>(plugins: impl Iterator<Item = &'s str>) -> bool {
    let mut without = false;
    for id in plugins {
        match id {
            "com.android.application" | "com.android.library" | "com.android.dynamic-feature" | "com.android.lint" => return true,
            "com.android.test" | "com.android.fused-library" | "com.android.kotlin.multiplatform.library" => without = true,
            "com.android.asset-pack" | "com.android.asset-pack-bundle" | "com.android.ai-pack" => without = true,
            _ => {}
        }
    }
    !without
}

/// Whether a node is the `dynamicFeatures` of a statement that gives them a literal module and
/// always runs: `dynamicFeatures += setOf(":x")`, `android.dynamicFeatures.add(":x")`.
fn sets_dynamic_features(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    if tree.k(n) != K::NameRef || f.text(n) != b"dynamicFeatures" {
        return false;
    }
    let mut property = n;
    while let Some(q) = tree.parent_of(property).filter(|&q| tree.k(q) == K::DotQualified && tree.last_child(q) == Some(property)) {
        property = q;
    }
    let Some(statement) = tree.parent_of(property).filter(|&p| tree.first_child(p) == Some(property)) else { return false };
    let Some(value) = tree.last_child(statement) else { return false };
    let sets = match tree.k(statement) {
        K::Binary => matches!(f.op_kind(statement), T::Eq | T::PlusEq),
        K::DotQualified => tree.k(value) == K::Call && matches!(callee_name(f, value), Some(b"add" | b"addAll")),
        _ => false,
    };
    if !sets || !f.text(value).contains(&b'"') {
        return false;
    }
    let mut at = statement;
    while let Some(p) = tree.parent_of(at) {
        let runs = match tree.k(p) {
            K::Call => callee_name(f, p) == Some(b"android"),
            K::LambdaArgument | K::Lambda | K::FunctionLiteral | K::Block | K::ScriptInitializer | K::Script | K::File => true,
            _ => false,
        };
        if !runs {
            return false;
        }
        at = p;
    }
    true
}

/// Whether an application's script may set its `dynamicFeatures`: it names them, or applies a
/// script or plugin that may. The root project's may too when it configures other projects.
pub fn may_set_dynamic_features(script: &[u8], root: bool) -> bool {
    const OWN: [&[u8]; 5] = [b"dynamicFeatures", b"apply(", b"apply<", b"apply {", b"apply from"];
    const OTHERS: [&[u8]; 4] = [b"subprojects", b"allprojects", b"childProjects", b"project("];
    OWN.iter().any(|name| contains(script, name)) || root && OTHERS.iter().any(|name| contains(script, name))
}

/// Whether an alias as a script writes it is one lint looks up: it reads the catalog's `-` and `_`
/// as `.`, not the script's.
fn is_accessor(alias: &[u8]) -> bool {
    !alias.iter().any(|b| matches!(b, b'-' | b'_'))
}

/// Whether a name an expression uses is declared in the script with a value that has a colon.
fn may_hold_colon(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    std::iter::once(e).chain(tree.descendants(e)).filter(|&n| tree.k(n) == K::NameRef).any(|name| {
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

/// `java.lang.Long.decode`.
pub(in crate::rules::lint) fn decode(token: &[u8]) -> Option<i64> {
    let t = std::str::from_utf8(token).ok()?;
    if let Some(t) = t.strip_prefix('-') {
        return decode(t.as_bytes()).filter(|_| !t.starts_with(['-', '+'])).map(|n| -n);
    }
    let t = t.strip_prefix('+').unwrap_or(t);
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
    use super::{deprecated_configuration_message, desugar_v1};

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

    #[test]
    fn deprecated_configurations() {
        let message = |c: &str, api: Option<bool>| deprecated_configuration_message(c, || api);
        let replaced = |old: &str, new: &str| Some(format!("`{old}` is deprecated; replace with `{new}`"));
        assert_eq!(message("compile", Some(false)), replaced("compile", "implementation"));
        assert_eq!(message("debugCompile", Some(false)), replaced("debugCompile", "debugImplementation"));
        assert!(message("debugCompile", Some(true)).unwrap().contains("either `debugApi` to maintain current behavior, or `debugImplementation` to"));
        assert_eq!(message("debugCompile", None), None);
        assert_eq!(message("testCompile", None), replaced("testCompile", "testImplementation"));
        assert_eq!(message("debugProvided", None), replaced("debugProvided", "debugCompileOnly"));
        assert_eq!(message("apk", None), replaced("apk", "runtimeOnly"));
        assert_eq!(message("compileOnly", Some(true)), None);
    }
}

fn android_plugin(id: &[u8]) -> bool {
    matches!(id, b"com.android.base" | b"com.android.application" | b"com.android.library" | b"com.android.test"
        | b"com.android.instant-app" | b"com.android.feature" | b"com.android.dynamic-feature" | b"com.android.settings"
        | b"com.android.asset-pack" | b"com.android.asset-pack-bundle" | b"com.android.ai-pack" | b"com.android.lint"
        | b"com.android.fused-library" | b"com.android.kotlin.multiplatform.library" | b"com.android.tools.build")
}

fn major_minor(version: &[u8]) -> Option<(u32, u32)> {
    let v = std::str::from_utf8(version).ok()?;
    if !v.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')) {
        return None;
    }
    let mut parts = v.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}



pub(in crate::rules::lint) fn context_properties(f: &KtFile, mut visit: impl FnMut(&[u8], &[u8], u32, u32, u32)) -> bool {
    if !says_android(f) { return false; }
    for n in 0..f.tree.len() {
        if let Some(p) = property(f, n) {
            visit(p.names.parent.as_deref().unwrap_or_default(), &p.names.name, p.value, p.property_at, n);
        }
    }
    true
}
