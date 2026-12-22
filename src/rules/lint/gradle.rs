//! lint's `GradleDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/GradleDetector.kt`.
//! Issues:
//! - AccidentalOctal: Accidental Octal (gradle)
//! - AndroidGradlePluginVersion: Obsolete Android Gradle Plugin Version (gradle)
//! - AnnotationProcessorOnCompilePath: Annotation Processor on Compile Classpath (gradle)
//! - BomWithoutPlatform: Using a BOM without platform call (gradle)
//! - UseOfBundledGooglePlayServices: Use of bundled version of Google Play services (gradle)
//! - ChromeOsAbiSupport: Missing ABI Support for ChromeOS (gradle)
//! - GradleCompatible: Incompatible Gradle Versions (gradle)
//! - CoreLibDesugaringV1: Android 15 requires desugar_jdk_libs 2.+ (gradle)
//! - DataBindingWithoutKapt: Data Binding without Annotation Processing (gradle)
//! - GradleDependency: Obsolete Gradle Dependency (gradle)
//! - GradleDeprecated: Deprecated Gradle Construct (gradle)
//! - GradleDeprecatedConfiguration: Deprecated Gradle Configuration (gradle)
//! - OutdatedLibrary: Outdated Library (gradle)
//! - DevModeObsolete: Dev Mode Obsolete (gradle)
//! - DuplicatePlatformClasses: Duplicate Platform Classes (gradle)
//! - EditedTargetSdkVersion: Manually Edited TargetSdkVersion (gradle)
//! - ExpiredTargetSdkVersion: TargetSdkVersion No Longer Supported (gradle)
//! - ExpiringTargetSdkVersion: TargetSdkVersion Soon Expiring (gradle)
//! - GradleGetter: Gradle Implicit Getter Call (gradle)
//! - GradlePluginVersion: Incompatible Android Gradle Plugin (gradle)
//! - HighAppVersionCode: VersionCode too high (gradle)
//! - GradleIdeError: Gradle IDE Support Issues (gradle)
//! - InstantAppDeprecation: Instant App Deprecation (gradle)
//! - JavaPluginLanguageLevel: No Explicit Java Language Level Given (gradle)
//! - JcenterRepositoryObsolete: JCenter Maven repository is read-only (gradle)
//! - KaptUsageInsteadOfKsp: Kapt usage should be replaced with KSP (gradle)
//! - KtxExtensionAvailable: KTX Extension Available (gradle)
//! - LifecycleAnnotationProcessorWithJava8: Lifecycle Annotation Processor with Java 8 Compile Option (gradle)
//! - MinSdkTooLow: API Version Too Low (gradle, off by default)
//! - SimilarGradleDependency: Multiple Versions Gradle Dependency (gradle)
//! - NotInterpolated: Incorrect Interpolation (gradle)
//! - GradlePath: Gradle Path Issues (gradle)
//! - PlaySdkIndexDeprecated: Library is marked as deprecated in SDK Index (gradle)
//! - PlaySdkIndexGenericIssues: Library has issues in SDK Index (gradle)
//! - PlaySdkIndexNonCompliant: Library has policy issues in SDK Index (gradle)
//! - PlaySdkIndexVulnerability: Library has vulnerability issues in SDK Index (gradle)
//! - GradleDynamicVersion: Gradle Dynamic Version (gradle)
//! - NewerVersionAvailable: Newer Library Versions Available (gradle)
//! - R8GradualApi: R8 Gradual API can be used only with experimental flag (gradle)
//! - RiskyLibrary: Libraries with Privacy or Security Risks (gradle)
//! - StringShouldBeInt: String should be int (gradle)
//! - UseTomlInstead: Use TOML Version Catalog Instead (gradle)
//! - OldTargetApi: Target SDK attribute is not targeting latest version (gradle)
//!
//! Ported: the checks of `dsl.rs` (one walk of each module's `build.gradle.kts`, see there), and
//! `UseTomlInstead` for the build scripts of Android modules (`build.gradle.kts` that applies an
//! Android plugin or has `android { }`; Groovy scripts are not parsed, and lint does not visit
//! other `*.gradle.kts` scripts), as lint's
//! `UastGradleVisitor` feeds `checkDslPropertyAssignment`: a call with one unnamed, non-lambda
//! argument that is a statement of a `dependencies { }` block (or `implementation(…)` one block
//! deeper, `constraints { }`), outside `settings.gradle.kts`, in a project with a version catalog.
//! The dependency string is rendered as `GradleContext.getStringLiteralValue` does: literal parts
//! as text, other parts as `${source}`; a `+` chain counts only when lint types it `String` (greenlight
//! knows that when it starts with a string template or `x.toString()`), and `platform(…)`,
//! `testFixtures(…)`, `enforcedPlatform(…)` are looked into. Which message lint gives, if any,
//! depends on what the catalog already holds (`createMoveToTomlFix`): greenlight reports only
//! coordinates whose group or name is an expression (`${…}`), which no catalog entry matches,
//! and with no version variable named (`getVersionVariable`) and no `$` version (resolved through
//! the build model): those get "Use version catalog instead". A literal coordinate
//! (`"g:n:1.0"`) needs the catalog's contents and is not reported (greenlight's `Project` does not
//! expose the catalog's libraries). A `// noinspection UseTomlInstead` comment right before the
//! statement (or one around it) suppresses it, as lint's `isSuppressedWithComment` does.
//!
//! `SimilarGradleDependency` is `visitTomlDocument`'s, on the version catalogs
//! (`gradle/*.versions.toml`, which the engine lists as text files): see
//! `check_similar_gradle_dependency`.

use crate::rules::prelude::*;
use std::borrow::Cow;

#[path = "gradle_dsl.rs"]
mod dsl;

pub const IMPLEMENTED: bool = true;

pub static USE_TOML_INSTEAD: RuleMeta = RuleMeta {
    id: "UseTomlInstead",
    origin: Origin::Lint,
    set: "Productivity",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static KAPT_USAGE_INSTEAD_OF_KSP: RuleMeta = RuleMeta {
    id: "KaptUsageInsteadOfKsp",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static DUPLICATE_PLATFORM_CLASSES: RuleMeta = RuleMeta {
    id: "DuplicatePlatformClasses",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static GRADLE_COMPATIBLE: RuleMeta = RuleMeta {
    id: "GradleCompatible",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static SIMILAR_GRADLE_DEPENDENCY: RuleMeta = RuleMeta {
    id: "SimilarGradleDependency",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &USE_TOML_INSTEAD,
    &SIMILAR_GRADLE_DEPENDENCY,
    &KAPT_USAGE_INSTEAD_OF_KSP,
    &DUPLICATE_PLATFORM_CLASSES,
    &GRADLE_COMPATIBLE,
    &dsl::ANNOTATION_PROCESSOR_ON_COMPILE_PATH,
    &dsl::BOM_WITHOUT_PLATFORM,
    &dsl::BUNDLED_GMS,
    &dsl::CHROMEOS_ABI_SUPPORT,
    &dsl::CORE_LIB_DESUGARING_V1,
    &dsl::DATA_BINDING_WITHOUT_KAPT,
    &dsl::DEPRECATED,
    &dsl::DEPRECATED_CONFIGURATION,
    &dsl::HIGH_APP_VERSION_CODE,
    &dsl::INSTANT_APP_DEPRECATION,
    &dsl::JAVA_PLUGIN_LANGUAGE_LEVEL,
    &dsl::JCENTER_REPOSITORY_OBSOLETE,
    &dsl::KTX_EXTENSION_AVAILABLE,
    &dsl::MIN_SDK_TOO_LOW,
    &dsl::PATH,
    &dsl::PLUS,
    &dsl::STRING_INTEGER,
    &dsl::TARGET_NEWER,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[
    ("AccidentalOctal", "not ported: a Kotlin script cannot write an octal literal; Groovy scripts are not parsed"),
    (
        "AndroidGradlePluginVersion",
        "its message names the newest Android Gradle Plugin (and Gradle) there is when lint runs: for the same script lint 9.6 says 9.5.3 online and, from the data it ships, 8.13.0 offline",
    ),
    ("GradleDependency", "needs the latest versions of the dependencies (network, Maven metadata)"),
    ("OutdatedLibrary", "needs the Google Play SDK Index"),
    ("DevModeObsolete", "lint reports it only outside a Gradle run (in the IDE): `./gradlew lint` never does"),
    ("EditedTargetSdkVersion", "needs lint's record of the previous targetSdkVersion"),
    ("ExpiredTargetSdkVersion", "needs the date and Google Play's current target API requirements"),
    ("ExpiringTargetSdkVersion", "needs the date and Google Play's current target API requirements"),
    ("GradleGetter", "Groovy scripts only (not parsed by greenlight)"),
    (
        "GradlePluginVersion",
        "its message (for a version before 7.3.0) names the newest stable Android Gradle Plugin there is when lint runs: for the same script lint 9.6 says 9.5.3 online and its own 9.4.1 offline",
    ),
    ("GradleIdeError", "needs the IDE's Gradle sync model"),
    ("LifecycleAnnotationProcessorWithJava8", "needs the module's Java language level from the build model"),
    ("NotInterpolated", "Groovy scripts only (single-quoted strings)"),
    ("PlaySdkIndexDeprecated", "needs the Google Play SDK Index"),
    ("PlaySdkIndexGenericIssues", "needs the Google Play SDK Index"),
    ("PlaySdkIndexNonCompliant", "needs the Google Play SDK Index"),
    ("PlaySdkIndexVulnerability", "needs the Google Play SDK Index"),
    ("NewerVersionAvailable", "needs the latest versions of the dependencies (network)"),
    ("R8GradualApi", "needs the Android Gradle Plugin version and gradle.properties"),
    ("RiskyLibrary", "needs the Google Play SDK Index"),
];

/// A dependency lint would move to the version catalog, at its value.
const DEPENDENCY: u16 = 1;
/// A `targetSdk` in a build script that is not the latest (`OldTargetApi`), unless the module is a
/// Wear one.
const SCRIPT_TARGET: u16 = 2;
/// The same, at a manifest's `android:targetSdkVersion`.
const MANIFEST_TARGET: u16 = 3;
/// A manifest declares `uses-feature android.hardware.type.watch`.
const WATCH: u16 = 4;
/// A build script that itself applies an Android plugin or configures `android { }`.
const ANDROID_SCRIPT: u16 = 5;
/// A declared dependency statement in `dependencies { }`: `a` = configuration (`kapt`, `implementation`, …),
/// `b` = `group:artifact` (when literal/template) or empty, `c` = catalog accessor (`libs.foo.bar`) or empty.
const DECLARED_DEP: u16 = 6;
/// A `desugar_jdk_libs` 1.x dependency in a build script (`CoreLibDesugaringV1`): `a` = the
/// version's lower bound, `n` = the compile SDK the script itself sets last in `android { }`
/// ([`SCRIPT_SDK_UNSET`] when it sets none, [`SCRIPT_SDK_UNREAD`] when greenlight cannot read it),
/// `b` = the catalog accessor of an unread `libs.versions.x.get().toInt()` (`x`), or empty.
const SCRIPT_DESUGAR: u16 = 7;
/// A dependency on a BOM outside `platform(…)`, in a configuration lint asks for
/// (`BomWithoutPlatform`): `a` = empty, or the alias (as an accessor) of a library of the `libs`
/// catalog, which says whether it is a BOM.
const SCRIPT_BOM: u16 = 8;
/// A deprecated configuration (`GradleDeprecatedConfiguration`): `a` = its name, `n` = 1 when the
/// script always sets `dynamicFeatures` to a literal.
const SCRIPT_CONFIGURATION: u16 = 9;
/// A library with a `-ktx` artifact of its version (`KtxExtensionAvailable`): `a` = the aliases of
/// the `libs` catalog's plugins the script applies, each before a space; `n` = bit 0 when it
/// applies the Kotlin Android plugin by its id, bit 1 when it may exclude the standard library.
const SCRIPT_KTX: u16 = 10;
/// A `SCRIPT_DESUGAR` script sets no compile SDK.
const SCRIPT_SDK_UNSET: u64 = u64::MAX;
/// A `SCRIPT_DESUGAR` script sets a compile SDK greenlight does not read.
const SCRIPT_SDK_UNREAD: u64 = u64::MAX - 1;

/// The newest stable `com.android.tools:desugar_jdk_libs` 2.x, which lint looks up in Google's
/// Maven repository (online, or its cached index) to suggest. Check it against
/// https://dl.google.com/dl/android/maven2/com/android/tools/desugar_jdk_libs/maven-metadata.xml
/// (2.1.5 since 2025-02-25).
const LATEST_DESUGAR_JDK_LIBS: &str = "2.1.5";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn gradle_kinds(&self) -> &'static [K] {
        &[K::File, K::Call]
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest]
    }

    fn elements(&self) -> &'static [&'static str] {
        &["uses-feature"]
    }

    fn attributes(&self) -> &'static [&'static str] {
        &["targetSdkVersion"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        if f.android(e, b"name").is_some_and(|a| &*f.value(a) == b"android.hardware.type.watch") {
            out.fact(WATCH, e, f.elem(e).start, b"", b"", b"", 0);
        }
    }

    // `visitAttribute`: Integer.parseInt of the value.
    fn attribute(&self, f: &XmlFile, e: u32, a: &Attr, out: &mut Sink) {
        if f.is_android(a) && std::str::from_utf8(&f.value(a)).ok().and_then(|v| v.parse::<i32>().ok()).is_some_and(dsl::not_latest_target) {
            out.fact(MANIFEST_TARGET, e, a.name_start, b"", b"", b"", 0);
        }
    }

    fn gradle_node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if !is_module_build_script(f) {
            return;
        }
        if f.tree.k(n) == K::File {
            if dsl::script(f, out) {
                out.fact(ANDROID_SCRIPT, n, 0, b"", b"", b"", 0);
            }
            return;
        }
        let Some(st) = dependency_statement(f, n) else { return };
        let (property, value) = (st.property, st.value);
        let tree = f.tree;
        // Record declared dependency coordinates or catalog accessors for KaptUsageInsteadOfKsp,
        // DuplicatePlatformClasses, and GradleCompatible (wearable `compile` vs `compileOnly`).
        if let Some(notation) = dependency_notation(f, value) {
            match notation {
                Notation::Coordinate(ga) => out.fact(DECLARED_DEP, n, f.span(n).0, property, &ga, b"", 0),
                Notation::Catalog(accessor) => out.fact(DECLARED_DEP, n, f.span(n).0, property, b"", accessor, 0),
            }
        }
        // The dependency string as lint renders it, and the node it reports at.
        let (dep, at) = match dependency_string(f, value) {
            Some(Some(d)) => (d, value),
            Some(None) => {
                // `platform(…)`, `testFixtures(…)`, `enforcedPlatform(…)` around one argument.
                let v = deparenthesize(f, value);
                if tree.k(v) != K::Call || !matches!(callee_name(f, v), Some(b"platform") | Some(b"testFixtures") | Some(b"enforcedPlatform")) {
                    return;
                }
                let mut a = value_args(f, v);
                let (Some(inner), None) = (a.next(), a.next()) else { return };
                let Some(inner) = arg_expression(f, inner) else { return };
                match dependency_string(f, inner) {
                    Some(Some(d)) => (d, inner),
                    _ => return,
                }
            }
            None => return,
        };
        let src = f.text(value);
        // `Dependency.parse`: `group:name[:version]`, after an `@extension` is cut off.
        let coord = match dep.iter().rposition(|&b| b == b'@') {
            Some(i) => &dep[..i],
            None => &dep[..],
        };
        let parts: Vec<&[u8]> = coord.split(|&b| b == b':').collect();
        let (group, name, version) = match parts.as_slice() {
            [g, n] => (*g, *n, None),
            [g, n, v] => (*g, *n, Some(*v)),
            _ => return,
        };
        if group.iter().all(|b| b.is_ascii_whitespace()) || dep.contains(&b'+') {
            return;
        }
        // A version with `$` is resolved through the build model: not known to greenlight.
        if let Some(v) = version {
            if v.contains(&b'$') || v.is_empty() {
                return;
            }
        }
        let resolved = version.is_none_or(|v| !contains(src, v));
        if dep.contains(&b'$') && !resolved {
            return;
        }
        // Which message, if any, depends on what the version catalog already has. A coordinate
        // whose group or name is an expression (`${…}`) is in no catalog, and with no version
        // variable named in it lint offers to add it: "Use version catalog instead".
        if !(contains(group, b"${") || contains(name, b"${")) || version_variable(src) {
            return;
        }
        out.fact(DEPENDENCY, n, f.span(at).0, b"", b"", b"", 0);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        // lint asks the module's merged manifest whether it is a Wear app: its own manifests and
        // those of the modules it depends on.
        let watch: Vec<u32> = p.own(WATCH).iter().filter(|f| !p.in_test_sources(f.file)).map(|f| p.module(f.file)).collect();
        let is_wear = |module: u32| {
            if watch.is_empty() {
                return false;
            }
            let mut seen = vec![module];
            let mut next = 0;
            while next < seen.len() {
                let m = seen[next];
                next += 1;
                if watch.contains(&m) {
                    return true;
                }
                for &d in p.module_info.get(m as usize).map_or(&[][..], |i| &i.dependencies) {
                    if !seen.contains(&d) {
                        seen.push(d);
                    }
                }
            }
            false
        };
        for fact in p.own(SCRIPT_TARGET).iter().chain(p.own(MANIFEST_TARGET).iter().filter(|f| !p.in_test_sources(f.file))) {
            if !is_wear(p.module(fact.file)) {
                out.report(&dsl::TARGET_NEWER, fact, dsl::NOT_LATEST_MESSAGE);
            }
        }
        // Not the root's script or a JVM module's, which lint does not analyse. The engine drops
        // those when some module names an Android plugin; with convention plugins only, none does.
        let android_scripts: Vec<u32> = p.own(ANDROID_SCRIPT).iter().map(|f| f.file).collect();
        let is_android_script = |file: u32| {
            android_scripts.contains(&file)
                || p.module_info
                    .get(p.module(file) as usize)
                    .is_some_and(|m| m.plugins.iter().any(|id| id.starts_with("com.android.")))
                || p.model.as_deref().is_some_and(|model| {
                    p.modules
                        .get(p.module(file) as usize)
                        .and_then(|dir| model.find_module(dir))
                        .is_some_and(|mm| mm.kind.is_some())
                })
        };
        if p.has_version_catalog {
            for fact in p.own(DEPENDENCY) {
                if is_android_script(fact.file) {
                    out.report(&USE_TOML_INSTEAD, fact, "Use version catalog instead");
                }
            }
        }
        // `checkCoreLibraryDesugaringCompatibility`: lint asks the build model for the compile
        // target. greenlight takes the model's (`.greenlight/model`), else the last one the
        // script sets in `android { }`, else (the script sets none) the module's. Silent when
        // none of them says, or for a preview.
        for fact in p.own(SCRIPT_DESUGAR) {
            if !is_android_script(fact.file) {
                continue;
            }
            if script_compile_sdk(p, fact).is_some_and(|sdk| sdk >= 35) {
                let message = format!(
                    "Core library desugaring runtime library version {} does not support `compileSdk=35` or later; please upgrade to version {LATEST_DESUGAR_JDK_LIBS}",
                    p.str(fact.a)
                );
                out.report(&dsl::CORE_LIB_DESUGARING_V1, fact, message);
            }
        }
        let runs_lint = |fact: &&Fact| {
            let module = p.module(fact.file);
            match module_kind(p, module) {
                Some("test") => false,
                Some("feature") => is_listed_feature(p, module),
                _ => p.module_info.get(module as usize).is_none_or(|m| dsl::has_lint_task(m.plugins.iter().map(String::as_str))),
            }
        };
        for fact in p.own(SCRIPT_BOM).iter().filter(runs_lint) {
            let alias = p.str(fact.a);
            let coordinate = || p.version_catalog()?.library(alias)?.lint.as_ref()?.coordinate.as_deref();
            if alias.is_empty() || coordinate().is_some_and(dsl::is_bom) {
                out.report(&dsl::BOM_WITHOUT_PLATFORM, fact, dsl::BOM_MESSAGE);
            }
        }
        for fact in p.own(SCRIPT_CONFIGURATION).iter().filter(runs_lint) {
            if let Some(message) = dsl::deprecated_configuration_message(p.str(fact.a), || suggest_api(p, fact)) {
                out.report(&dsl::DEPRECATED_CONFIGURATION, fact, message);
            }
        }
        for fact in p.own(SCRIPT_KTX).iter().filter(runs_lint) {
            if applies_kotlin_android(p, fact) && has_kotlin_stdlib(p, fact) {
                out.report(&dsl::KTX_EXTENSION_AVAILABLE, fact, dsl::KTX_MESSAGE);
            }
        }
        check_kapt_usage(p, out, &is_android_script);
        check_model_dependencies(p, out, &is_android_script);
        if out.is_enabled(&SIMILAR_GRADLE_DEPENDENCY) && catalogs_are_read(p) {
            check_similar_gradle_dependency(p, out);
        }
    }
}

/// Whether lint reads the version catalogs in this build: in one project's run only, the one
/// `isDesignatedGradleRootHolder` picks (`project::catalog_holder`), and greenlight reports
/// only when that is an Android module that runs lint (an application, library or dynamic
/// feature). A project lint does not run in, one that is no project, or one greenlight cannot
/// name, and the catalogs are nobody's.
fn catalogs_are_read(p: &Project) -> bool {
    use crate::project::{CatalogHolder, ModuleKind};
    const PLUGINS: &[&str] = &["com.android.application", "com.android.library", "com.android.dynamic-feature"];
    let android = |dir: &str, app: bool| {
        let model = p.model.as_deref().and_then(|m| m.find_module(dir)).and_then(|mm| mm.kind.as_deref());
        if model.is_some_and(|k| if app { k == "app" } else { matches!(k, "app" | "lib" | "feature") }) {
            return true;
        }
        let Ok(i) = p.modules.binary_search_by(|m| m.as_str().cmp(dir)) else { return false };
        let Some(info) = p.module_info.get(i) else { return false };
        if app {
            info.kind == ModuleKind::Application
        } else {
            info.plugins.iter().any(|id| PLUGINS.contains(&id.as_str()))
        }
    };
    match crate::project::catalog_holder(&p.root, p.model.as_deref()) {
        CatalogHolder::Dir(dir) => android(&dir, false),
        // Each application project's run reads them; greenlight answers for the root's only (its
        // options are the ones `lintopts` gives the catalogs).
        CatalogHolder::Apps => android("", true),
        CatalogHolder::Unknown => false,
    }
}

/// `SimilarGradleDependency`: `GradleDetector.visitTomlDocument`'s `checkDuplication`, on each
/// version catalog (`gradle/*.versions.toml`, declared in the settings or not). The entries of
/// `[libraries]` are grouped by the `group:name` of their coordinate, those of `[plugins]` by
/// the plugin id; every entry of a group of two or more is reported at its value, whatever the
/// versions (two aliases of one version included). An entry lint reads no version for is in no
/// group. A section lint's TOML parser reads otherwise than Gradle (`Catalog::irregular`: a
/// `[libraries.x]` table, a dotted key) or a file greenlight did not read whole is left alone.
fn check_similar_gradle_dependency(p: &Project, out: &mut ProjectSink) {
    for catalog in p.version_catalogs() {
        if !catalog.plain {
            continue;
        }
        // `p.files` is sorted by path, one entry per path.
        let Ok(file) = p.files.binary_search_by(|sf| sf.rel.as_str().cmp(&catalog.path)) else { continue };
        if p.files[file].kind != FileKind::Text {
            continue;
        }
        let file = file as u32;
        if out.ignored_at_file(&SIMILAR_GRADLE_DEPENDENCY, file) {
            continue;
        }
        let quiet = |section: &str| catalog.irregular.iter().any(|s| s == section);
        let libraries = if quiet("libraries") { &[][..] } else { &catalog.libraries[..] };
        let plugins = if quiet("plugins") { &[][..] } else { &catalog.plugins[..] };
        let groups = [
            duplicates(libraries.iter().filter_map(|l| l.lint.as_ref()).filter_map(|e| Some((e.value_at, library_key(e.coordinate.as_deref()?))))),
            duplicates(plugins.iter().filter_map(|l| l.lint.as_ref()).filter_map(|e| Some((e.value_at, plugin_key(e.coordinate.as_deref()?))))),
        ];
        if groups.iter().all(Vec::is_empty) {
            continue;
        }
        // The text `read_all` parsed.
        let text = catalog.text.as_bytes();
        let suppressible = contains(text, b"noinspection ");
        let lines = crate::rules::lint::proguard::LineStarts::new(text);
        for (at, key) in groups.into_iter().flatten() {
            if at >= text.len() || suppressible && crate::engine::text_comment_suppressed(text, at, &SIMILAR_GRADLE_DEPENDENCY) {
                continue;
            }
            let (line, col) = lines.line_col(text, at);
            out.report_at(&SIMILAR_GRADLE_DEPENDENCY, file, line, col, format!("There are multiple dependencies {key} but with different version"));
        }
    }
}

/// The members of every group of two or more entries with one key: `checkDuplication`'s `groupBy`.
fn duplicates<'a>(entries: impl Iterator<Item = (usize, Cow<'a, str>)>) -> Vec<(usize, Cow<'a, str>)> {
    let entries: Vec<(usize, Cow<str>)> = entries.collect();
    let mut count: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (_, key) in &entries {
        *count.entry(key).or_default() += 1;
    }
    let keep: Vec<bool> = entries.iter().map(|(_, key)| count[key.as_ref()] > 1).collect();
    entries.into_iter().zip(keep).filter(|(_, k)| *k).map(|(e, _)| e).collect()
}

/// `Dependency.parse`: the group (if the text has a `:`) and the name of a coordinate, after an
/// `@extension` is cut off.
fn group_and_name(coordinate: &str) -> (Option<&str>, &str) {
    let c = coordinate.rfind('@').map_or(coordinate, |i| &coordinate[..i]);
    match c.split_once(':') {
        Some((group, rest)) => (Some(group), rest.split(':').next().unwrap_or(rest)),
        None => (None, c),
    }
}

/// A library's key: `"${dep.group}:${dep.name}"` (a missing group printed `null`, as Kotlin does).
/// With a group, that is how the coordinate starts.
fn library_key(coordinate: &str) -> Cow<'_, str> {
    match group_and_name(coordinate) {
        (Some(group), name) => Cow::Borrowed(&coordinate[..group.len() + 1 + name.len()]),
        (None, name) => Cow::Owned(format!("null:{name}")),
    }
}

/// A plugin's key: the group of `id:id.gradle.plugin:version`, its id (lint's marker coordinate).
/// The id has no `:`, and its marker has one after it whatever `@` there is: the group is the id.
fn plugin_key(coordinate: &str) -> Cow<'_, str> {
    Cow::Borrowed(coordinate.split(':').next().unwrap_or(coordinate))
}

/// `GradleDetector.annotationProcessorsWithKspReplacements` (lint 8.9.0).
const KSP_REPLACEMENTS: &[&str] = &[
    "com.github.bumptech.glide:compiler",
    "androidx.room:room-compiler",
    "com.squareup.moshi:moshi-kotlin-codegen",
    "com.github.liujingxing.rxhttp:rxhttp-compiler",
    "se.ansman.kotshi:compiler",
    "com.linecorp.lich:savedstate-compiler",
    "io.github.amrdeveloper:easyadapter-compiler",
    "com.airbnb:deeplinkdispatch-processor",
    "com.airbnb.android:epoxy-processor",
    "com.airbnb.android:paris-processor",
];

/// `BlockedDependencies.isForbiddenDependency` (lint 8.9.0).
const FORBIDDEN_PLATFORM_DEPS: &[&str] = &[
    "org.apache.httpcomponents:httpclient",
    "xpp3:xpp3",
    "commons-logging:commons-logging",
    "xerces:xmlParserAPIs",
    "org.json:json",
    "org.khronos:opengl-api",
    "com.google.android:android",
];

const KAPT_KSP_MSG: &str =
    "This library supports using KSP instead of kapt, which greatly improves performance. Learn more: https://developer.android.com/studio/build/migrate-to-ksp";

const DUPLICATE_SOLUTIONS: &str =
    "Solutions include finding newer versions or alternative libraries that don't have the same problem (for example, for `httpclient` use `HttpUrlConnection` or `okhttp` instead), or repackaging the library using something like `jarjar`.";

// --- Dependency declarations ----------------------------------------------------------------
//
// What this check and the opt-in dependency callback (`api::lint::Detector::check_dsl_property_assignment`,
// `PluginExtV1::check_gradle_dependency`) both take for a dependency declaration: one recognition,
// so the two cannot drift. Only what the one walk of a module's `build.gradle.kts` already has:
// no second pass, no evaluation, no model.

/// Whether lint visits this script with its Gradle scanners: a module's `build.gradle.kts`, not
/// `settings.gradle.kts` nor another `*.gradle.kts` (one applied with `apply(from = …)`, or none at
/// all). Groovy scripts are not parsed.
pub fn is_module_build_script(f: &KtFile) -> bool {
    f.path.rsplit('/').next().unwrap_or(f.path) == "build.gradle.kts"
}

/// Whether greenlight can tell that lint analyses the module of this build script, so that its
/// dependency declarations may be handed to the opt-in callback (whose findings no engine filter
/// can tell from the built-in checks' own, which make this test per finding in `finish`). lint
/// analyses the projects that have its task: an Android module (or a JVM module applying
/// `com.android.lint`) of the build `gradle lint` runs in; not the root project of a build whose
/// root applies no such plugin, not a JVM module, not `buildSrc`, not a build of build logic or
/// any other included build. A miss is allowed here, an extra finding is not, so:
///
/// - with a model, the model's kind of the script's module decides (`app`, `lib` or `feature`; a
///   module the model does not have, or of another kind, is not delivered);
/// - without one, the script itself must say so (`gradle_dsl::says_android`: an Android plugin
///   applied by its literal id, or `android { }` at its top level, what makes the built-in checks'
///   `ANDROID_SCRIPT`), and it must not lie in `buildSrc` or below a directory, other than the
///   root, with a `settings.gradle(.kts)` of its own. A module whose convention plugin alone makes
///   it an Android module is missed.
///
/// Only a module's `build.gradle.kts` (`is_module_build_script`) is ever delivered. The engine
/// asks this once per build script, and only when a check that subscribes is on in it.
pub fn lint_analyses(f: &KtFile, model: Option<&crate::model::Model>) -> bool {
    if !is_module_build_script(f) {
        return false;
    }
    let dir = f.path.rsplit_once('/').map_or("", |(d, _)| d);
    if let Some(model) = model {
        return model.find_module(dir).and_then(|m| m.kind.as_deref()).is_some_and(|k| matches!(k, "app" | "lib" | "feature"));
    }
    !in_another_build(f.root, dir) && dsl::says_android(f)
}

/// Whether `dir` (relative to the root, `/`-separated) is `buildSrc` or lies in it, or it or a
/// directory above it below the root has a settings script: a build other than the root's.
fn in_another_build(root: &str, dir: &str) -> bool {
    if dir == "buildSrc" || dir.starts_with("buildSrc/") {
        return true;
    }
    let root = std::path::Path::new(root);
    let mut d = dir;
    while !d.is_empty() {
        let at = root.join(d);
        if at.join("settings.gradle.kts").is_file() || at.join("settings.gradle").is_file() {
            return true;
        }
        d = d.rsplit_once('/').map_or("", |(up, _)| up);
    }
    false
}

/// A call lint's `UastGradleVisitor.handleMethodCall` hands to `checkDslPropertyAssignment` that
/// greenlight takes for a dependency statement: `property(value)` as a statement of a
/// `dependencies { }` block (or `declarativeDependencies { }`, or `implementation(…)` one block
/// deeper, `constraints { }`).
pub struct DependencyStatement<'a> {
    /// The call itself (lint's `statementCookie`).
    pub call: u32,
    /// Its callee, a name (lint's `propertyCookie`, `methodIdentifier`).
    pub callee: u32,
    /// The configuration, as written: `implementation`, `debugImplementation`, `ksp`, …
    pub property: &'a [u8],
    /// The one argument's expression, as written (lint's `valueCookie`; its text is lint's `value`).
    pub value: u32,
    /// The name of the block the call is a statement of (lint's `parent`; empty if that block's
    /// call has no simple name, as lint's `""`).
    pub parent: &'a [u8],
    /// The receiver of that block's call (`androidMain` of `androidMain.dependencies { }`), else
    /// the name of the block around it (lint's `parentParent`).
    pub parent_parent: Option<Vec<u8>>,
}

/// The dependency statement `n` is, if it is one (`n` a `K::Call` of a module's build script).
pub fn dependency_statement<'a>(f: &KtFile<'a>, n: u32) -> Option<DependencyStatement<'a>> {
    let tree = f.tree;
    let property = callee_name(f, n)?;
    // `UastGradleVisitor.handleMethodCall`: one unnamed argument that is not a lambda, the
    // call a statement of a named block (`isMethodCallInClosure`).
    if tree.child(n, K::LambdaArgument).is_some() {
        return None;
    }
    let mut args = value_args(f, n);
    let (Some(arg), None) = (args.next(), args.next()) else { return None };
    if is_named_arg(f, arg) {
        return None;
    }
    let value = arg_expression(f, arg)?;
    if tree.k(value) == K::Lambda {
        return None;
    }
    // An unqualified call: its parents are the named blocks around it.
    if tree.parent_of(n).is_some_and(|p| matches!(tree.k(p), K::DotQualified | K::SafeQualified)) {
        return None;
    }
    let block = statement_of_block(f, n)?;
    let parent_call = block_call(f, block)?;
    let parent = callee_name(f, parent_call);
    let parent_parent = parent_call_parent(f, parent_call);
    let in_dependencies = matches!(parent, Some(b"dependencies") | Some(b"declarativeDependencies"))
        || parent_parent.as_deref() == Some(&b"dependencies"[..]) && property == b"implementation";
    if !in_dependencies {
        return None;
    }
    // `files(…)` paths are another check.
    if f.text(value).starts_with(b"files") {
        return None;
    }
    Some(DependencyStatement { call: n, callee: tree.first_child(n)?, property, value, parent: parent.unwrap_or(b""), parent_parent })
}

/// What a dependency statement's value declares, when greenlight can tell without evaluating it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notation<'a> {
    /// A version-catalog accessor, a plain dotted chain of names (`libs.androidx.room.compiler`),
    /// as written (comments between its parts included).
    Catalog(&'a [u8]),
    /// `group:artifact` of a string coordinate whose group and artifact are literal text (its
    /// version, after the last `:`, may be a template).
    Coordinate(Vec<u8>),
}

/// The notation of a statement's value (inside parentheses), if it is one greenlight recognises.
pub fn dependency_notation<'a>(f: &KtFile<'a>, value: u32) -> Option<Notation<'a>> {
    let v = deparenthesize(f, value);
    if let Some(ga) = extract_group_artifact_from_expr(f, v) {
        return Some(Notation::Coordinate(ga));
    }
    is_catalog_accessor(f, v).then(|| Notation::Catalog(f.text(v)))
}

/// A dependency declaration: a statement whose notation greenlight recognises. Exactly the
/// statements this check records as `DECLARED_DEP`, of a module's `build.gradle.kts`.
pub struct DeclaredDependency<'a> {
    pub statement: DependencyStatement<'a>,
    pub notation: Notation<'a>,
}

/// The dependency declaration `n` is, if it is one: the callback's event.
pub fn declared_dependency<'a>(f: &KtFile<'a>, n: u32) -> Option<DeclaredDependency<'a>> {
    if f.tree.k(n) != K::Call || !is_module_build_script(f) {
        return None;
    }
    let statement = dependency_statement(f, n)?;
    let notation = dependency_notation(f, statement.value)?;
    Some(DeclaredDependency { statement, notation })
}

// --- Method calls of the dependency blocks --------------------------------------------------
//
// lint's `UastGradleVisitor.handleMethodCall` hands every call of a Kotlin script that has a name
// to `checkMethodCall(context, statement, parent, parentParent, namedArguments, unnamedArguments,
// cookie)`, before it decides whether the call is also a property (`checkDslPropertyAssignment`).
// The opt-in callback (`api::lint::Detector::check_method_call`, `PluginExtV1::check_gradle_method_call`)
// is handed the calls of the dependency blocks: those whose `parent` is `dependencies` or
// `declarativeDependencies`, or whose `parentParent` is `dependencies`, and that greenlight can
// name as lint does (below). Measured against the real lint: `tests/fixtures/ported-gradle-lint`,
// `calls/`.

/// One argument of a call handed to the callback, in the order lint's `valueArguments` has them:
/// those in the parentheses, then the trailing lambda.
#[derive(Clone, Copy, Debug)]
pub struct CallArgument<'a> {
    /// The name of a named argument (`group` of `group = "g"`, without backticks), else `None`
    /// (also for `group = @Suppress("X") "g"`, as lint has it).
    pub name: Option<&'a [u8]>,
    /// The argument's expression (after `name =`, a `*` and any annotations on it), or the
    /// trailing lambda (its label included): its text is lint's.
    pub value: u32,
}

/// A call lint hands to `checkMethodCall` that the callback is handed too.
pub struct MethodCall<'a> {
    /// The call (lint's `cookie`; its location starts at the call's name).
    pub call: u32,
    /// Its name (lint's `statement`).
    pub statement: &'a [u8],
    /// The name of the block around (lint's `parent`).
    pub parent: &'a [u8],
    /// The receiver of that block's call, else the name of the block around it (lint's
    /// `parentParent`).
    pub parent_parent: Option<Vec<u8>>,
    pub arguments: Vec<CallArgument<'a>>,
}

/// The call of a dependency block `n` is, if lint hands it to `checkMethodCall` and greenlight
/// can tell what with (`n` a `K::Call` of a module's build script). Lint finds the block around a
/// call by `getSurroundingNamedBlock`: up through binary expressions and through the calls it is
/// an argument of, then a `return`, to a block that is a lambda's body, whose call names it. So
/// this is a call
///
/// - with a simple name, not qualified (lint takes a qualified call's `parent` from its receiver)
///   and not a receiver;
/// - a statement of such a block (annotated or not), or inside the arguments of one, or an operand
///   of a binary expression there (not of `?:`, `as`, `is`, `!`, `!!`, `[…]`, `if`, a string
///   template or parentheses, which UAST does not make binary expressions or calls: lint names no
///   block for a call inside those);
/// - whose block is a dependency block.
pub fn method_call<'a>(f: &KtFile<'a>, n: u32) -> Option<MethodCall<'a>> {
    let tree = f.tree;
    if tree.k(n) != K::Call || !is_module_build_script(f) {
        return None;
    }
    // A name in backticks: lint has it without them.
    let simple = |s: &&[u8]| !s.starts_with(b"`");
    let statement = callee_name(f, n).filter(simple)?;
    let block = surrounding_block(f, n)?;
    let parent_call = block_call(f, block)?;
    let parent = callee_name(f, parent_call).filter(simple)?;
    let parent_parent = parent_call_parent(f, parent_call);
    if !(matches!(parent, b"dependencies" | b"declarativeDependencies") || parent_parent.as_deref() == Some(&b"dependencies"[..])) {
        return None;
    }
    let mut arguments = Vec::new();
    for arg in value_args(f, n) {
        let mut name = tree.child(arg, K::ValueArgumentName).and_then(|v| tree.first_child(v)).map(|r| {
            let t = f.text(r);
            t.strip_prefix(b"`").and_then(|t| t.strip_suffix(b"`")).unwrap_or(t)
        });
        let mut value = arg_expression(f, arg)?;
        // `group = @Suppress("X") "g"`: UAST has the expression without its annotations, and lint
        // reads the name from that expression's parent (`sourcePsi.parent as? KtValueArgument`),
        // the annotated expression, so the argument is unnamed.
        while tree.k(value) == K::Annotated {
            value = tree.last_child(value)?;
            name = None;
        }
        arguments.push(CallArgument { name, value });
    }
    // The trailing lambda, a label on it included; not one with annotations.
    for la in tree.children(n).filter(|&c| tree.k(c) == K::LambdaArgument) {
        let value = tree.first_child(la).filter(|&e| matches!(tree.k(e), K::Lambda | K::Labeled))?;
        arguments.push(CallArgument { name: None, value });
    }
    Some(MethodCall { call: n, statement, parent, parent_parent, arguments })
}

/// `getSurroundingNamedBlock`'s walk from a call to the block it names its `parent` by: up through
/// binary expressions (`UBinaryExpression`: every Kotlin binary expression but `?:`), the calls it
/// is an argument of and an annotation on it, then a `return`, to a block.
fn surrounding_block(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    let mut x = call;
    loop {
        let p = tree.parent_of(x)?;
        match tree.k(p) {
            K::Binary if f.op_kind(p) != T::Elvis => x = p,
            K::ValueArgument => {
                let list = tree.parent_of(p).filter(|&l| tree.k(l) == K::ValueArgumentList)?;
                x = tree.parent_of(list).filter(|&c| tree.k(c) == K::Call)?;
            }
            K::Annotated if tree.last_child(p) == Some(x) => x = p,
            _ => break,
        }
    }
    let mut p = tree.parent_of(x)?;
    if tree.k(p) == K::Return {
        p = tree.parent_of(p)?;
    }
    (tree.k(p) == K::Block).then_some(p)
}

/// Extract `group:artifact` from a string literal or string template whose group and artifact are
/// literal text (the version after the last `:` may be a literal or a template variable).
fn extract_group_artifact_from_expr(f: &KtFile, e: u32) -> Option<Vec<u8>> {
    let tree = f.tree;
    if tree.k(e) != K::StringTemplate || f.text(e).starts_with(b"\"\"\"") || f.text(e).len() <= 2 {
        return None;
    }
    let mut rendered = Vec::new();
    for entry in tree.children(e) {
        match tree.k(entry) {
            K::LiteralStringEntry => rendered.extend_from_slice(f.text(entry)),
            K::EscapeStringEntry => match f.text(entry) {
                b"\\$" => rendered.push(b'$'),
                b"\\\"" => rendered.push(b'"'),
                b"\\\\" => rendered.push(b'\\'),
                b"\\'" => rendered.push(b'\''),
                _ => return None,
            },
            K::ShortTemplateEntry | K::LongTemplateEntry => {
                if f.text(entry).contains(&b':') {
                    return None;
                }
                rendered.extend_from_slice(b"${}");
            }
            _ => return None,
        }
    }
    let coord = match rendered.iter().rposition(|&b| b == b'@') {
        Some(i) => &rendered[..i],
        None => &rendered[..],
    };
    let parts: Vec<&[u8]> = coord.split(|&b| b == b':').collect();
    if parts.len() < 2 {
        return None;
    }
    let (group, artifact) = (parts[0], parts[1]);
    if group.is_empty() || artifact.is_empty() || group.contains(&b'$') || artifact.contains(&b'$') {
        return None;
    }
    let mut ga = Vec::with_capacity(group.len() + 1 + artifact.len());
    ga.extend_from_slice(group);
    ga.push(b':');
    ga.extend_from_slice(artifact);
    Some(ga)
}

/// Whether `e` is a plain dotted identifier chain like `libs.androidx.room.compiler`.
fn is_catalog_accessor(f: &KtFile, mut e: u32) -> bool {
    let tree = f.tree;
    if tree.k(e) != K::DotQualified {
        return false;
    }
    while tree.k(e) == K::DotQualified {
        let Some((lhs, rhs)) = qualified_parts(f, e) else { return false };
        if tree.k(rhs) != K::NameRef {
            return false;
        }
        e = lhs;
    }
    tree.k(e) == K::NameRef
}

/// The compile SDK of the module of a `SCRIPT_DESUGAR` fact: the build model's; else what its
/// script sets last (an integer, or a `[versions]` entry of the `libs` catalog); else, when the
/// script sets none, what greenlight read of the module's build (`ModuleInfo::compile_sdk`).
fn script_compile_sdk(p: &Project, fact: &Fact) -> Option<u64> {
    let module = p.module(fact.file);
    let dir = p.modules.get(module as usize)?;
    if let Some(sdk) = p.model.as_deref().and_then(|m| m.find_module(dir)).and_then(|m| m.compile_sdk) {
        return Some(u64::from(sdk));
    }
    match fact.n {
        SCRIPT_SDK_UNSET => p.module_info.get(module as usize).and_then(|m| m.compile_sdk).map(u64::from),
        SCRIPT_SDK_UNREAD => {
            let alias = p.str(fact.b);
            if alias.is_empty() {
                return None;
            }
            let entry = p.version_catalog()?.versions.iter().find(|v| crate::catalog::same_alias(&v.alias, alias))?;
            let version = &entry.version;
            if version.strictly.is_some() || version.prefer.is_some() {
                return None;
            }
            version.require.as_deref()?.parse().ok()
        }
        level => Some(level),
    }
}

/// What a module is to the Android Gradle Plugin, as the build model names it (`app`, `lib`,
/// `feature`, `test`): from the model, else from the plugins it applies. A JVM module lint runs in
/// is `jvm`. `None` when greenlight does not know.
fn module_kind<'a>(p: &'a Project, module: u32) -> Option<&'a str> {
    let model = p.model.as_deref().and_then(|m| m.find_module(p.modules.get(module as usize)?));
    if let Some(kind) = model.and_then(|m| m.kind.as_deref()) {
        return Some(kind);
    }
    let plugins = &p.module_info.get(module as usize)?.plugins;
    let mut android = plugins.iter().filter(|id| id.starts_with("com.android."));
    let mut kinds = [("com.android.application", "app"), ("com.android.library", "lib"), ("com.android.dynamic-feature", "feature"), ("com.android.test", "test")]
        .iter()
        .filter(|(id, _)| plugins.iter().any(|p| p == id));
    match (kinds.next(), kinds.next()) {
        (Some((_, kind)), None) => Some(kind),
        (None, _) => (android.next()? == "com.android.lint" && android.next().is_none()).then_some("jvm"),
        // Which of them the build applies is not in the script.
        _ => None,
    }
}

/// `suggestApiConfigurationUse` for the module of a `SCRIPT_CONFIGURATION` fact, by its type:
/// whether another module can consume it. An application can be when its `dynamicFeatures` are
/// not empty (that a dynamic feature depends on it is not enough). `None` when greenlight cannot
/// tell.
fn suggest_api(p: &Project, fact: &Fact) -> Option<bool> {
    let module = p.module(fact.file);
    match module_kind(p, module)? {
        "lib" | "feature" | "jvm" => Some(true),
        "app" => {
            let is_feature = |m: usize| p.module_info[m].dependencies.contains(&module) && module_kind(p, m as u32) == Some("feature");
            let has_feature = (0..p.module_info.len()).any(is_feature);
            if fact.n == 1 && has_feature {
                return Some(true);
            }
            // Each of its dynamic features depends on it.
            (has_no_dynamic_features(p, module) || p.model.is_some() && !has_feature).then_some(false)
        }
        _ => None,
    }
}

/// Whether the `dynamicFeatures` of an application are empty for certain: nothing can set them out
/// of greenlight's sight, as a plugin that is not Android's, Google's or Kotlin's may, a script or
/// plugin that its script applies, or the root project's script.
fn has_no_dynamic_features(p: &Project, application: u32) -> bool {
    const VENDORS: &[&str] = &["com.android.", "com.google.", "androidx.", "org.jetbrains.kotlin.", "kotlin-"];
    let Some(dir) = p.modules.get(application as usize) else { return false };
    p.module_info[application as usize].plugins.iter().all(|id| VENDORS.iter().any(|v| id.starts_with(v)))
        && std::fs::read(p.root.join(dir).join("build.gradle.kts")).is_ok_and(|script| !dsl::may_set_dynamic_features(&script, false))
        && !scripts(p, "").any(|script| dsl::may_set_dynamic_features(&script, true))
}

/// Whether an application lists a dynamic feature: its script, or the root project's, has the name
/// `dynamicFeatures` outside a `//` comment. lint reports a feature's findings with those of the application that lists
/// it, and nowhere when none does.
fn is_listed_feature(p: &Project, feature: u32) -> bool {
    let depends_on = p.module_info.get(feature as usize).into_iter().flat_map(|m| &m.dependencies);
    let mut dirs = depends_on.filter_map(|&m| p.modules.get(m as usize)).map(|dir| dir.as_ref()).chain([""]);
    let code = |line: &[u8]| line.windows(2).position(|w| w == b"//").unwrap_or(line.len());
    let names_them = |line: &[u8]| contains(&line[..code(line)], b"dynamicFeatures");
    dirs.any(|dir| scripts(p, dir).any(|script| script.split(|&b| b == b'\n').any(names_them)))
}

/// Whether a `SCRIPT_KTX` fact's script applies the Kotlin Android plugin where lint looks for it:
/// in `plugins { }`, by its id or by an alias of the `libs` catalog (`kotlin("android")` and
/// `apply(plugin = …)` it does not see).
fn applies_kotlin_android(p: &Project, fact: &Fact) -> bool {
    fact.n & 1 != 0
        || p.str(fact.a).split_terminator(' ').any(|alias| {
            let plugin = p.version_catalog().and_then(|c| c.plugin(alias));
            let id = plugin.and_then(|e| e.lint.as_ref()?.coordinate.as_deref()?.split(':').next());
            matches!(id, Some("kotlin-android" | "org.jetbrains.kotlin.android"))
        })
}

/// Whether the main artifact of a `SCRIPT_KTX` fact's module depends on the Kotlin standard
/// library: what the build model says; else yes, since the Kotlin plugin adds it, unless
/// `gradle.properties` turns that off, or the script or the root project's may exclude it.
fn has_kotlin_stdlib(p: &Project, fact: &Fact) -> bool {
    let Some(dir) = p.modules.get(p.module(fact.file) as usize) else { return false };
    if let Some(model) = p.model.as_deref() {
        if let Some(module) = model.find_module(dir).filter(|m| !m.classpaths.is_empty()) {
            return module.classpaths.iter().any(|(configuration, ids)| {
                !configuration.to_ascii_lowercase().contains("test")
                    && ids.iter().any(|&id| model.artifacts.get(id).is_some_and(|a| a.coordinates.starts_with("org.jetbrains.kotlin:kotlin-stdlib:")))
            });
        }
    }
    let turned_off = |properties: std::path::PathBuf| std::fs::read_to_string(properties).is_ok_and(|text| text.contains("kotlin.stdlib.default.dependency"));
    let excluded = || scripts(p, "").any(|text| dsl::may_exclude_kotlin_stdlib(&text));
    fact.n & 2 == 0 && !turned_off(p.root.join("gradle.properties")) && !turned_off(p.root.join(dir).join("gradle.properties")) && !excluded()
}

/// The text of a module's build script, in Kotlin or in Groovy (the root project's directory is "").
fn scripts(p: &Project, dir: &str) -> impl Iterator<Item = Vec<u8>> {
    let dir = p.root.join(dir);
    ["build.gradle.kts", "build.gradle"].into_iter().filter_map(move |name| std::fs::read(dir.join(name)).ok())
}

/// Resolve a `DECLARED_DEP` fact to `group:artifact` (from literal string or version catalog).
fn resolve_declared_ga<'a>(p: &'a Project, fact: &'a Fact) -> Option<std::borrow::Cow<'a, str>> {
    let direct = p.str(fact.b);
    if !direct.is_empty() {
        return Some(std::borrow::Cow::Borrowed(direct));
    }
    let accessor = p.str(fact.c);
    let (cat_name, alias) = accessor.split_once('.')?;
    let cat = p.version_catalogs().iter().find(|c| c.name == cat_name)?;
    let lib = cat.library(alias)?;
    Some(std::borrow::Cow::Owned(format!("{}:{}", lib.group, lib.name)))
}

/// `GradleDetector.checkKaptUsage`: flags `kapt(...)` dependencies in `KSP_REPLACEMENTS`.
fn check_kapt_usage(p: &Project, out: &mut ProjectSink, is_android_script: &dyn Fn(u32) -> bool) {
    if !out.is_enabled(&KAPT_USAGE_INSTEAD_OF_KSP) {
        return;
    }
    for fact in p.own(DECLARED_DEP) {
        if p.s(fact.a) != b"kapt" || !is_android_script(fact.file) {
            continue;
        }
        let Some(ga) = resolve_declared_ga(p, fact) else { continue };
        if KSP_REPLACEMENTS.contains(&ga.as_ref()) {
            out.report(&KAPT_USAGE_INSTEAD_OF_KSP, fact, KAPT_KSP_MSG);
        }
    }
}

/// Model-backed Gradle dependency checks: `DuplicatePlatformClasses` and `GradleCompatible`.
fn check_model_dependencies(p: &Project, out: &mut ProjectSink, is_android_script: &dyn Fn(u32) -> bool) {
    let Some(model) = p.model.as_deref() else { return };

    // 1. DuplicatePlatformClasses: direct forbidden dependencies in `build.gradle.kts` confirmed
    //    on the module's non-test compile classpath when `minSdk < 23 || usesLegacyHttpLibrary`.
    if out.is_enabled(&DUPLICATE_PLATFORM_CLASSES) {
        for fact in p.own(DECLARED_DEP) {
            if !is_android_script(fact.file) {
                continue;
            }
            let cfg = p.str(fact.a);
            if cfg.to_ascii_lowercase().contains("test") {
                continue;
            }
            let Some(ga) = resolve_declared_ga(p, fact) else { continue };
            if !FORBIDDEN_PLATFORM_DEPS.contains(&ga.as_ref()) {
                continue;
            }
            let m = p.module(fact.file);
            let Some(mod_dir) = p.modules.get(m as usize) else { continue };
            let Some(mm) = model.find_module(mod_dir) else { continue };
            // `filterIncident`: mainProject.minSdk < 23 || usesLegacyHttpLibrary(mainProject).
            let uses_legacy_http = mm
                .boot
                .iter()
                .any(|bp| bp.file_name().is_some_and(|n| n == "org.apache.http.legacy.jar"));
            let min_sdk = mm
                .min_sdk
                .or_else(|| p.module_info.get(m as usize).and_then(|mi| mi.min_sdk))
                .or_else(|| p.min_sdk_known.then_some(p.min_sdk));
            if !uses_legacy_http && !min_sdk.is_some_and(|s| s < 23) {
                continue;
            }
            let prefix = format!("{ga}:");
            let on_compile = mm.classpaths.iter().any(|(c, ids)| {
                !c.to_ascii_lowercase().contains("test")
                    && ids.iter().any(|&idx| model.artifacts.get(idx).is_some_and(|a| a.coordinates.starts_with(&prefix)))
            });
            if !on_compile {
                continue;
            }
            let artifact = ga.split_once(':').map_or(ga.as_ref(), |(_, a)| a);
            let msg = format!("`{artifact}` defines classes that conflict with classes now provided by Android. {DUPLICATE_SOLUTIONS}");
            out.report(&DUPLICATE_PLATFORM_CLASSES, fact, msg);
        }
    }

    // 2. GradleCompatible: Play Services/Firebase version consistency and Wearable consistency.
    if !out.is_enabled(&GRADLE_COMPATIBLE) {
        return;
    }

    // 2a. Wearable `com.google.android.wearable:wearable` declared as non-compileOnly (`compile`/`implementation`/`api`).
    for fact in p.own(DECLARED_DEP) {
        if !is_android_script(fact.file) {
            continue;
        }
        let cfg = p.str(fact.a);
        if !matches!(cfg, "compile" | "implementation" | "api") {
            continue;
        }
        let Some(ga) = resolve_declared_ga(p, fact) else { continue };
        if ga.as_ref() != "com.google.android.wearable:wearable" {
            continue;
        }
        let m = p.module(fact.file);
        let Some(mod_dir) = p.modules.get(m as usize) else { continue };
        let Some(mm) = model.find_module(mod_dir) else { continue };
        let has_wearable = mm.classpaths.iter().any(|(c, ids)| {
            !c.to_ascii_lowercase().contains("test")
                && ids
                    .iter()
                    .any(|&idx| model.artifacts.get(idx).is_some_and(|a| a.coordinates.starts_with("com.google.android.wearable:wearable:")))
        });
        if has_wearable {
            out.report(&GRADLE_COMPATIBLE, fact, "This dependency should be marked as `compileOnly`, not `compile`");
        }
    }

    // 2b. Per-module resolved compile classpath checks (`checkConsistentPlayServices` + `checkConsistentWearableLibraries`).
    for (idx, mod_dir) in p.modules.iter().enumerate() {
        let m = idx as u32;
        let Some(mm) = model.find_module(mod_dir) else { continue };
        let Some(gradle_file) = super::media_browser_service_compat_version::find_module_build_file(p, m) else {
            continue;
        };
        if !is_android_script(gradle_file) {
            continue;
        }
        let mut gms_by_ver: std::collections::BTreeMap<&str, Vec<(&str, &str, &str)>> = std::collections::BTreeMap::new();
        let mut support_wearable: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        let mut google_wearable: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();

        for (cfg, ids) in &mm.classpaths {
            if cfg.to_ascii_lowercase().contains("test") {
                continue;
            }
            for &art_idx in ids {
                let Some(art) = model.artifacts.get(art_idx) else { continue };
                let mut parts = art.coordinates.splitn(3, ':');
                let (Some(g), Some(a), Some(v)) = (parts.next(), parts.next(), parts.next()) else { continue };
                if g == "com.google.android.gms" || g == "com.google.firebase" {
                    if !a.starts_with("multidex") && !a.starts_with("renderscript") && !a.starts_with("firebase-jobdispatcher") && a != "support-annotations" {
                        gms_by_ver.entry(v).or_default().push((g, a, v));
                    }
                }
                if a == "wearable" && g == "com.google.android.support" {
                    support_wearable.insert(v);
                }
                if a == "wearable" && g == "com.google.android.wearable" {
                    google_wearable.insert(v);
                }
            }
        }

        let build_src = std::fs::read_to_string(p.root.join(p.path(gradle_file))).ok();

        // Play Services / Firebase version consistency (major < 14).
        if gms_by_ver.len() > 1 {
            let mut versions: Vec<&str> = gms_by_ver.keys().copied().collect();
            versions.sort_by(|a, b| b.cmp(a));
            let second_major = versions[1]
                .split(['.', '-', '+'])
                .next()
                .and_then(|s| s.parse::<u32>().ok());
            if second_major.is_some_and(|maj| maj < 14) {
                let first = gms_by_ver[versions[0]]
                    .iter()
                    .min_by(|x, y| format!("{}:{}:{}", x.0, x.1, x.2).cmp(&format!("{}:{}:{}", y.0, y.1, y.2)))
                    .copied()
                    .unwrap();
                let second = gms_by_ver[versions[1]]
                    .iter()
                    .min_by(|x, y| format!("{}:{}:{}", x.0, x.1, x.2).cmp(&format!("{}:{}:{}", y.0, y.1, y.2)))
                    .copied()
                    .unwrap();
                let first_str = format!("{}:{}:{}", first.0, first.1, first.2);
                let second_str = format!("{}:{}:{}", second.0, second.1, second.2);
                let msg = format!(
                    "All gms/firebase libraries must use the exact same version specification (mixing versions can lead to runtime crashes). Found versions {}. Examples include `{first_str}` and `{second_str}`",
                    versions.join(", ")
                );
                let pos = build_src
                    .as_deref()
                    .and_then(|src| super::media_browser_service_compat_version::dependency_location(src, first.0, first.1, first.2));
                match pos {
                    Some((line, col)) => out.report_at(&GRADLE_COMPATIBLE, gradle_file, line, col, msg),
                    None => out.report_file(&GRADLE_COMPATIBLE, gradle_file, msg),
                }
            }
        }

        // Wearable support vs wearable provided library consistency.
        if !support_wearable.is_empty() {
            if google_wearable.is_empty() {
                let v = *support_wearable.iter().next().unwrap();
                let msg = format!(
                    "Project depends on com.google.android.support:wearable:{v}, so it must also depend (as a provided dependency) on com.google.android.wearable:wearable:{v}"
                );
                let pos = build_src
                    .as_deref()
                    .and_then(|src| super::media_browser_service_compat_version::dependency_location(src, "com.google.android.support", "wearable", v));
                match pos {
                    Some((line, col)) => out.report_at(&GRADLE_COMPATIBLE, gradle_file, line, col, msg),
                    None => out.report_file(&GRADLE_COMPATIBLE, gradle_file, msg),
                }
            } else if support_wearable != google_wearable {
                let s_list: Vec<&str> = support_wearable.iter().copied().collect();
                let w_list: Vec<&str> = google_wearable.iter().copied().collect();
                let fmt_list = |l: &[&str]| {
                    if l.len() == 1 {
                        l[0].to_string()
                    } else {
                        format!("[{}]", l.join(", "))
                    }
                };
                let msg = format!(
                    "The wearable libraries for com.google.android.support and com.google.android.wearable must use **exactly** the same versions; found {} and {}",
                    fmt_list(&s_list),
                    fmt_list(&w_list)
                );
                let pos = build_src
                    .as_deref()
                    .and_then(|src| super::media_browser_service_compat_version::dependency_location(src, "com.google.android.support", "wearable", s_list[0]));
                match pos {
                    Some((line, col)) => out.report_at(&GRADLE_COMPATIBLE, gradle_file, line, col, msg),
                    None => out.report_file(&GRADLE_COMPATIBLE, gradle_file, msg),
                }
            }
        }
    }
}

/// Whether lint's `getVersionVariable(value)` names a version variable (which it then looks up in
/// the catalog's `[versions]`).
fn version_variable(value: &[u8]) -> bool {
    if !value.contains(&b'$') {
        return false;
    }
    let strip = |v: &[u8], q: u8| -> Vec<u8> {
        if v.len() >= 2 && v[0] == q && v[v.len() - 1] == q {
            v[1..v.len() - 1].to_vec()
        } else {
            v.to_vec()
        }
    };
    let v = strip(&strip(value, b'\''), b'"');
    let last = match v.iter().rposition(|&b| b == b':') {
        Some(i) => &v[i + 1..],
        None => &v[..],
    };
    let name: &[u8] = if let Some(rest) = last.strip_prefix(b"${") {
        let Some(end) = last.iter().position(|&b| b == b'}') else { return false };
        if end < last.len() - 1 && last[end + 1] != b'@' {
            return false;
        }
        rest.strip_suffix(b"}").unwrap_or(rest)
    } else if let Some(rest) = last.strip_prefix(b"$") {
        rest
    } else {
        return false;
    };
    // Kotlin's `Char.isLetter` on each character.
    std::str::from_utf8(name).is_ok_and(|n| n.chars().all(|c| c.is_alphabetic()))
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

/// The block a call is a statement of, when it is directly one (`isMethodCallInClosure`).
fn statement_of_block(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    // `@Suppress("X") implementation(…)`: the annotation wraps the statement, and lint's visitor
    // reaches the call all the same (its cookies are the call's, not the annotation's).
    let mut statement = call;
    if let Some(a) = tree.parent_of(call).filter(|&a| tree.k(a) == K::Annotated && tree.last_child(a) == Some(call)) {
        statement = a;
    }
    tree.parent_of(statement).filter(|&b| tree.k(b) == K::Block)
}

/// The call whose lambda a block is the body of (`getSurroundingNamedBlock`).
fn block_call(f: &KtFile, block: u32) -> Option<u32> {
    let tree = f.tree;
    let fl = tree.parent_of(block).filter(|&x| tree.k(x) == K::FunctionLiteral)?;
    let lambda = tree.parent_of(fl).filter(|&x| tree.k(x) == K::Lambda)?;
    let mut a = tree.parent_of(lambda)?;
    while matches!(tree.k(a), K::LambdaArgument | K::ValueArgument | K::ValueArgumentList) {
        a = tree.parent_of(a)?;
    }
    (tree.k(a) == K::Call).then_some(a)
}

/// The second name of lint's parent list for a call in `parent_call`'s block: the receiver of
/// `parent_call` as written (`androidMain` of `androidMain.dependencies { }`), else the name of
/// the block around it.
fn parent_call_parent(f: &KtFile, parent_call: u32) -> Option<Vec<u8>> {
    let tree = f.tree;
    if let Some(q) = tree.parent_of(parent_call).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(parent_call)) {
        let mut recv = tree.first_child(q)?;
        // `getPropertyHierarchy`: the last selector of the receiver.
        while matches!(tree.k(recv), K::DotQualified | K::SafeQualified) {
            recv = tree.last_child(recv)?;
        }
        return Some(f.text(recv).to_vec());
    }
    // lint's `getParentN(call, 2)`: `getSurroundingNamedBlock` again, from the block's call, by the
    // same walk as from the call (`return@x dependencies { }` steps over the `return`; `null ?:
    // dependencies { }` names no block). An annotation on the block's call (`@Suppress("X")
    // dependencies { }`) wraps it as one on a statement does.
    let block = surrounding_block(f, parent_call)?;
    let outer = block_call(f, block)?;
    callee_name(f, outer).map(|n| n.to_vec())
}

/// `GradleContext.getStringLiteralValue` for a Kotlin script value: `Some(Some(s))` the string
/// lint gets, `Some(None)` none (lint tries other forms), `None` greenlight cannot tell.
fn dependency_string(f: &KtFile, value: u32) -> Option<Option<Vec<u8>>> {
    let tree = f.tree;
    let text = f.text(value);
    if text.len() <= 2 {
        return Some(None);
    }
    if text.starts_with(b"\"") {
        let mut out = Vec::new();
        return render(f, value, &mut out).then_some(Some(out));
    }
    // `a + b + …` of type `String`: greenlight knows the type when the leftmost operand is
    // `x.toString()`.
    let v = value;
    if tree.k(v) == K::Binary && f.op_kind(v) == T::Plus {
        let mut left = v;
        while tree.k(left) == K::Binary && f.op_kind(left) == T::Plus {
            left = tree.first_child(left)?;
        }
        let is_string = matches!(tree.k(left), K::DotQualified | K::SafeQualified)
            && qualified_parts(f, left).is_some_and(|(_, s)| tree.k(s) == K::Call && callee_name(f, s) == Some(b"toString") && value_args(f, s).next().is_none());
        if !is_string {
            return None;
        }
        let mut out = Vec::new();
        return render(f, v, &mut out).then_some(Some(out));
    }
    Some(None)
}

/// `getKotlinStringLiteralValue` / `appendIntoKotlinString`: literal parts as their text, any
/// other part as `${source}` when it is no constant. `false` where greenlight cannot tell whether
/// lint's constant evaluator would give it a value.
fn render(f: &KtFile, e: u32, out: &mut Vec<u8>) -> bool {
    let tree = f.tree;
    match tree.k(e) {
        K::Binary if f.op_kind(e) == T::Plus => tree.children(e).filter(|&c| tree.k(c) != K::OperationRef).all(|c| render(f, c, out)),
        K::Parenthesized => tree.first_child(e).is_some_and(|c| render(f, c, out)),
        K::StringTemplate => {
            if f.text(e).starts_with(b"\"\"\"") {
                return false;
            }
            for entry in tree.children(e) {
                match tree.k(entry) {
                    K::LiteralStringEntry => out.extend_from_slice(f.text(entry)),
                    K::EscapeStringEntry => {
                        let t = f.text(entry);
                        match t {
                            b"\\$" => out.push(b'$'),
                            b"\\\"" => out.push(b'"'),
                            b"\\\\" => out.push(b'\\'),
                            b"\\'" => out.push(b'\''),
                            _ => return false,
                        }
                    }
                    K::ShortTemplateEntry | K::LongTemplateEntry => {
                        let Some(x) = tree.first_child(entry) else { return false };
                        if !non_constant(f, x) {
                            return false;
                        }
                        out.extend_from_slice(b"${");
                        out.extend_from_slice(f.text(x));
                        out.push(b'}');
                    }
                    _ => return false,
                }
            }
            true
        }
        _ => {
            if !non_constant(f, e) {
                return false;
            }
            out.extend_from_slice(b"${");
            out.extend_from_slice(f.text(e));
            out.push(b'}');
            true
        }
    }
}

/// Whether lint's `ConstantEvaluator.evaluateString` surely gives no value: a call chain with no
/// literal in it, or a name the script declares with an initializer that is no literal.
fn non_constant(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    let e = deparenthesize(f, e);
    let literal_inside = tree.descendants(e).chain(std::iter::once(e)).any(|d| {
        matches!(tree.k(d), K::StringTemplate | K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null)
    });
    match tree.k(e) {
        K::Call => !literal_inside,
        K::DotQualified | K::SafeQualified => !literal_inside && tree.descendants(e).any(|d| tree.k(d) == K::Call),
        K::NameRef => {
            let Some(decl) = super::tile_service_activity::types::resolve_name(f, e, f.text(e)) else { return false };
            if tree.k(decl) != K::Property {
                return false;
            }
            initializer(f, decl).is_some_and(|i| {
                let i = deparenthesize(f, i);
                // A `when` without a subject whose conditions are no constants, or a call: lint's
                // constant evaluator does not evaluate them.
                match tree.k(i) {
                    K::When => tree.children(i).all(|c| tree.k(c) == K::WhenEntry),
                    K::Call | K::DotQualified | K::SafeQualified => non_constant(f, i),
                    _ => false,
                }
            })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kotlin::KtWorkspace;

    /// Every form a dependency may be declared in, one per line, with whether greenlight
    /// recognises it (`docs/CUSTOM-RULES.md`, section 5, has the same list).
    const SCRIPT: &str = r#"plugins { id("com.android.library") }

dependencies {
    implementation(libs.example.images)
    debugImplementation("com.example:debug:1.0")
    ksp( /* c */ libs.room.compiler)
    api(libs./* c */example.core)
    testImplementation("com.example:t:$v")
    implementation("$group:a:1.0")
    implementation(platform(libs.compose.bom))
    implementation(project(":core"))
    implementation(files("a.jar"))
    add("implementation", libs.example.images)
    implementation(dep)
    implementation(group = "g", name = "a", version = "1")
    implementation(dependencyNotation = "g:a:1")
    implementation(libs.example.images) { isTransitive = false }
    implementation((libs.example.paren))
    implementation(libs.example.images.get())
    constraints {
        implementation("com.example:constrained:1.0")
        api("com.example:x:1.0")
    }
    "implementation"(libs.example.quoted)
    // a comment before
    implementation /* between */ (libs.example.spaced)
    implementation("""com.example:raw:1.0""")
    implementation("com.example:tab\t:1.0")
    implementation("com.example:at:1.0@aar")
    implementation(libs.bundles.ui)
    implementation(kotlin("stdlib"))
    implementation(group + ":a:1.0")
}

buildscript {
    dependencies {
        classpath("com.android.tools.build:gradle:8.0.0")
    }
}

kotlin {
    sourceSets {
        androidMain.dependencies {
            implementation(libs.example.kmp)
        }
    }
}

val x = listOf(1).map { implementation(libs.example.lambda) }
"#;

    fn with_script<R>(path: &str, src: &str, then: impl FnOnce(&KtFile) -> R) -> R {
        let mut ws = KtWorkspace::default();
        ws.parse_script(src.as_bytes());
        let mut f = KtFile::new(path, src.as_bytes(), &ws.lexed, &ws.tree);
        f.script = true;
        then(&f)
    }

    fn line_col(f: &KtFile, off: u32) -> String {
        let (l, c) = f.lexed.line_col(f.src, off);
        format!("{l}:{c}")
    }

    /// The callback's events: where each cookie starts, and what it is handed.
    fn events(f: &KtFile) -> Vec<String> {
        (0..f.tree.len())
            .filter_map(|n| declared_dependency(f, n))
            .map(|d| {
                let st = &d.statement;
                let (notation, kind) = match &d.notation {
                    Notation::Catalog(a) => (String::from_utf8_lossy(a).into_owned(), "catalog"),
                    Notation::Coordinate(ga) => (String::from_utf8_lossy(ga).into_owned(), "coordinate"),
                };
                format!(
                    "{} {} value={} {} {kind} {notation} in {}/{} property@{} value@{}",
                    line_col(f, f.span(st.call).0),
                    String::from_utf8_lossy(st.property),
                    line_col(f, f.span(st.value).0),
                    String::from_utf8_lossy(f.text(st.value)),
                    String::from_utf8_lossy(st.parent),
                    st.parent_parent.as_deref().map_or("-".into(), String::from_utf8_lossy),
                    line_col(f, f.span(st.callee).0),
                    line_col(f, f.span(st.value).0),
                )
            })
            .collect()
    }

    /// The `DECLARED_DEP` facts the built-in check records walking the same script, as
    /// (offset, configuration, group:artifact, accessor).
    fn declared_facts(f: &KtFile) -> Vec<(u32, Vec<u8>, Vec<u8>, Vec<u8>)> {
        let mut out = Sink::new();
        for n in 0..f.tree.len() {
            if Check.gradle_kinds().contains(&f.tree.k(n)) {
                Check.gradle_node(f, n, &mut out);
            }
        }
        let s = |x: crate::rules::Str| out.facts.bytes[x.start as usize..(x.start + x.len) as usize].to_vec();
        out.facts.facts.iter().filter(|x| x.tag == DECLARED_DEP).map(|x| (x.off, s(x.a), s(x.b), s(x.c))).collect()
    }

    #[test]
    fn similar_dependency_keys_are_lints() {
        // `Dependency.parse`: `@ext` cut off, then group and name; no `:` has no group.
        assert_eq!(library_key("g:n:1.0"), "g:n");
        assert_eq!(library_key("g:n:1.0@aar"), "g:n");
        assert_eq!(library_key("g:n:1:classifier"), "g:n");
        assert_eq!(library_key("g:n"), "g:n");
        assert_eq!(library_key("n"), "null:n");
        assert_eq!(library_key("g@x:n:1"), "null:g");
        // The plugin marker `id:id.gradle.plugin:version`'s group.
        assert_eq!(plugin_key("com.x.p:1.0"), "com.x.p");
        assert_eq!(plugin_key("com.x.p"), "com.x.p");
        assert_eq!(plugin_key("com.x.p:a:1.0@x"), "com.x.p");
        // Kept as `Dependency.parse` reads lint's marker coordinate, whatever `@` and `:` there are.
        for c in ["com.x.p", "com.x.p:1.0", "a@b:1", "a:1@b", "a@b", "@", ":", "a::b", "a@b@c:d@e:f", "", "a:b:c@d:e"] {
            let id = c.split(':').next().unwrap_or(c);
            let version = c.rsplit(':').next().unwrap_or(c);
            let marker = format!("{id}:{id}.gradle.plugin:{version}");
            assert_eq!(plugin_key(c), group_and_name(&marker).0.unwrap_or(""), "{c}");
            let (group, name) = group_and_name(c);
            assert_eq!(library_key(c), format!("{}:{name}", group.unwrap_or("null")), "{c}");
        }
        let found = duplicates([(1, "a".into()), (2, "b".into()), (3, "a".into())].into_iter());
        assert_eq!(found, [(1, Cow::from("a")), (3, Cow::from("a"))]);
    }

    #[test]
    fn the_declarations_delivered_are_those_greenlight_recognises() {
        with_script("app/build.gradle.kts", SCRIPT, |f| {
            assert_eq!(
                events(f),
                [
                    "4:5 implementation value=4:20 libs.example.images catalog libs.example.images in dependencies/- property@4:5 value@4:20",
                    "5:5 debugImplementation value=5:25 \"com.example:debug:1.0\" coordinate com.example:debug in dependencies/- property@5:5 value@5:25",
                    // A comment before the value or inside it moves no range.
                    "6:5 ksp value=6:18 libs.room.compiler catalog libs.room.compiler in dependencies/- property@6:5 value@6:18",
                    "7:5 api value=7:9 libs./* c */example.core catalog libs./* c */example.core in dependencies/- property@7:5 value@7:9",
                    // A template version: the coordinate without it.
                    "8:5 testImplementation value=8:24 \"com.example:t:$v\" coordinate com.example:t in dependencies/- property@8:5 value@8:24",
                    // Parentheses: the value as written (lint's), the notation inside.
                    "18:5 implementation value=18:20 (libs.example.paren) catalog libs.example.paren in dependencies/- property@18:5 value@18:20",
                    "21:9 implementation value=21:24 \"com.example:constrained:1.0\" coordinate com.example:constrained in constraints/dependencies property@21:9 value@21:24",
                    "26:5 implementation value=26:35 libs.example.spaced catalog libs.example.spaced in dependencies/- property@26:5 value@26:35",
                    "29:5 implementation value=29:20 \"com.example:at:1.0@aar\" coordinate com.example:at in dependencies/- property@29:5 value@29:20",
                    "30:5 implementation value=30:20 libs.bundles.ui catalog libs.bundles.ui in dependencies/- property@30:5 value@30:20",
                    "37:9 classpath value=37:19 \"com.android.tools.build:gradle:8.0.0\" coordinate com.android.tools.build:gradle in dependencies/buildscript property@37:9 value@37:19",
                    "44:13 implementation value=44:28 libs.example.kmp catalog libs.example.kmp in dependencies/androidMain property@44:13 value@44:28",
                ]
            );
        });
    }

    /// An annotation on the statement (`@Suppress("X") implementation(…)`) does not hide it: lint's
    /// visitor reaches the call, and its cookies are the call's (the real lint's report of
    /// `tests/fixtures/ported-gradle-lint/suppress/`). The annotation then suppresses by its names.
    #[test]
    fn an_annotated_statement_is_a_declaration_at_the_call() {
        let src = "dependencies {\n    @Suppress(\"X\")\n    implementation(libs.a.b)\n    @Suppress(\"Y\") @SuppressLint(\"Z\") api(libs.c.d)\n}\n";
        with_script("app/build.gradle.kts", src, |f| {
            assert_eq!(
                events(f),
                [
                    "3:5 implementation value=3:20 libs.a.b catalog libs.a.b in dependencies/- property@3:5 value@3:20",
                    "4:39 api value=4:43 libs.c.d catalog libs.c.d in dependencies/- property@4:39 value@4:43",
                ]
            );
        });
    }

    /// An annotation on the block's call (`@Suppress("X") dependencies { }`) leaves lint's
    /// `parentParent` as it is without one (the real lint's report of
    /// `tests/fixtures/ported-gradle-lint/forms/`).
    #[test]
    fn an_annotated_block_keeps_the_block_around_it() {
        let src = "buildscript {\n    @Suppress(\"X\") dependencies {\n        classpath(libs.a.b)\n    }\n}\ndependencies {\n    @Suppress(\"X\")\n    constraints {\n        implementation(libs.c.d)\n    }\n}\n";
        with_script("app/build.gradle.kts", src, |f| {
            assert_eq!(
                events(f),
                [
                    "3:9 classpath value=3:19 libs.a.b catalog libs.a.b in dependencies/buildscript property@3:9 value@3:19",
                    "9:9 implementation value=9:24 libs.c.d catalog libs.c.d in constraints/dependencies property@9:9 value@9:24",
                ]
            );
            assert_eq!(declared_facts(f).len(), 2);
        });
    }

    /// Which scripts' declarations are handed over: those of a module greenlight can tell lint
    /// analyses (docs/CUSTOM-RULES.md, "Which scripts").
    #[test]
    fn declarations_are_handed_over_where_lint_analyses_the_module() {
        let decl = "dependencies {\n    implementation(libs.a.b)\n}\n";
        let says = |path: &str, head: &str| with_script(path, &format!("{head}{decl}"), |f| lint_analyses(f, None));
        assert!(says("app/build.gradle.kts", "plugins {\n    id(\"com.android.library\")\n}\n"));
        assert!(says("app/build.gradle.kts", "plugins {\n    @Suppress(\"X\") id(\"com.android.application\")\n}\n"));
        assert!(says("app/build.gradle.kts", "plugins {\n    alias(libs.plugins.convention)\n}\nandroid {\n    namespace = \"a\"\n}\n"));
        assert!(says("lint/build.gradle.kts", "plugins {\n    `java-library`\n    id(\"com.android.lint\")\n}\n"));
        assert!(says("build.gradle.kts", "plugins {\n    id(\"com.android.application\")\n}\n"), "a root that is an Android module");
        assert!(says("app/build.gradle.kts", "apply(plugin = \"com.android.library\")\n"));
        // Not: nothing Android in the script, an alias only, a plugin not applied, a convention
        // plugin, a JVM module, `android { }` not at the top level, another script.
        assert!(!says("app/build.gradle.kts", ""));
        assert!(!says("app/build.gradle.kts", "plugins {\n    alias(libs.plugins.android.library)\n}\n"));
        assert!(!says("build.gradle.kts", "plugins {\n    id(\"com.android.library\") version \"9.0\" apply false\n}\n"));
        assert!(!says("app/build.gradle.kts", "plugins {\n    id(\"example.android.library\")\n}\n"));
        assert!(!says("jvm/build.gradle.kts", "plugins {\n    `java-library`\n}\n"));
        assert!(!says("app/build.gradle.kts", "subprojects {\n    android {\n    }\n}\n"));
        assert!(!says("app/deps.gradle.kts", "plugins {\n    id(\"com.android.library\")\n}\n"));
        assert!(!says("buildSrc/build.gradle.kts", "plugins {\n    id(\"com.android.library\")\n}\n"));
        assert!(!says("buildSrc/lib/build.gradle.kts", "plugins {\n    id(\"com.android.library\")\n}\n"));
        // With a model, its kind of the module decides, whatever the script says.
        let model = crate::model::Model::parse("greenlight-model\t2\nkey\t0\nmodule\t:\t.\nmodule\t:app\tapp\nkind\tlib\nmodule\t:jvm\tjvm\nmodule\t:t\tt\nkind\ttest\n").unwrap();
        let with = |path: &str, head: &str| with_script(path, &format!("{head}{decl}"), |f| lint_analyses(f, Some(&model)));
        assert!(with("app/build.gradle.kts", "plugins {\n    id(\"example.android.library\")\n}\n"));
        assert!(!with("jvm/build.gradle.kts", "plugins {\n    id(\"com.android.library\")\n}\n"));
        assert!(!with("build.gradle.kts", ""));
        assert!(!with("t/build.gradle.kts", ""));
        assert!(!with("gone/build.gradle.kts", "plugins {\n    id(\"com.android.library\")\n}\n"));
        assert!(!with("app/settings.gradle.kts", ""));
    }

    /// The callback and the built-in check take the same statements for dependency declarations,
    /// with the same configuration and notation: one recognition, so they cannot drift.
    #[test]
    fn the_callback_and_the_built_in_check_recognise_the_same_declarations() {
        with_script("app/build.gradle.kts", SCRIPT, |f| {
            let from_events: Vec<(u32, Vec<u8>, Vec<u8>, Vec<u8>)> = (0..f.tree.len())
                .filter_map(|n| declared_dependency(f, n))
                .map(|d| {
                    let (ga, accessor) = match d.notation {
                        Notation::Coordinate(ga) => (ga, Vec::new()),
                        Notation::Catalog(a) => (Vec::new(), a.to_vec()),
                    };
                    (f.span(d.statement.call).0, d.statement.property.to_vec(), ga, accessor)
                })
                .collect();
            let facts = declared_facts(f);
            assert_eq!(facts.len(), 12);
            assert_eq!(from_events, facts);
        });
    }

    /// Lint's Gradle scanners see a module's `build.gradle.kts` only: no event for another Kotlin
    /// script, and none for a Groovy `build.gradle` (which greenlight never parses: were its text
    /// handed over as Kotlin, still nothing).
    #[test]
    fn only_a_modules_kotlin_build_script_has_declarations() {
        for path in ["build.gradle", "app/build.gradle", "settings.gradle.kts", "gradle/deps.gradle.kts", "app/build.gradle.kts.bak"] {
            with_script(path, SCRIPT, |f| {
                assert!(events(f).is_empty(), "{path}");
                assert!(declared_facts(f).is_empty(), "{path}");
            });
        }
        with_script("build.gradle.kts", SCRIPT, |f| assert_eq!(events(f).len(), 12));
    }

    /// The method-call events, as the probe of `tools/lint/gradle-deps/` writes lint's.
    fn calls(f: &KtFile) -> Vec<String> {
        let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        (0..f.tree.len())
            .filter_map(|n| method_call(f, n))
            .map(|c| {
                let arg = |a: &CallArgument| match a.name {
                    Some(n) => format!("{}={}", s(n), s(f.text(a.value))),
                    None => s(f.text(a.value)),
                };
                format!(
                    "{} {} {}/{} {}",
                    line_col(f, f.span(c.call).0),
                    s(c.statement),
                    s(c.parent),
                    c.parent_parent.as_deref().map_or("-".into(), s),
                    c.arguments.iter().map(arg).collect::<Vec<_>>().join(" | ").replace('\n', "\\n")
                )
            })
            .collect()
    }

    /// Which calls `checkMethodCall` is handed and greenlight names as lint does: the parents,
    /// the arguments, where lint names no block (each as the real lint's report of
    /// `tests/fixtures/ported-gradle-lint/calls/` has it).
    #[test]
    fn the_calls_of_the_dependency_blocks() {
        let src = r#"dependencies {
    implementation(group = "g", name = "a", version = "1")
    mySet("g", "a", "1")
    implementation(libs.a.b) { isTransitive = false }
    mySet("g:a:1") {
        exclude(group = "g", `module` = "m")
    }
    mySet(platform(libs.a.b))
    mySet(pick(a("x") + a("y") to a("z")))
    mySet(pick(null ?: a("e")))
    mySet((a("p")))
    mySet("${a("t")}")
    mySet(pick(a("c") as Any))
    mySet(pick(!r(true)))
    mySet(pick { return@pick a("r") })
    mySet(pick l@{ a("l") })
    mySet(pick(*arrayOf(a("s"))))
    @Suppress("X") mySet(group = "g")
    listOf(1).forEach { mySet(a("f")) }
    project.dependencies.add("mySet", libs.a.b)
    "mySet"(libs.a.b)
    `mySet`(libs.a.b)
    acc += a("q")
    constraints {
        api("g:a:1") { because("b") }
    }
}
androidMain.dependencies {
    api(libs.a.b, transitive = false)
}
buildscript {
    dependencies {
        classpath(group = "g", name = "a")
    }
}
android {
    implementation(libs.a.b)
}
implementation(libs.a.b)
"#;
        with_script("app/build.gradle.kts", src, |f| {
            assert_eq!(
                calls(f),
                [
                    "2:5 implementation dependencies/- group=\"g\" | name=\"a\" | version=\"1\"",
                    "3:5 mySet dependencies/- \"g\" | \"a\" | \"1\"",
                    "4:5 implementation dependencies/- libs.a.b | { isTransitive = false }",
                    "5:5 mySet dependencies/- \"g:a:1\" | {\\n        exclude(group = \"g\", `module` = \"m\")\\n    }",
                    "6:9 exclude mySet/dependencies group=\"g\" | module=\"m\"",
                    "8:5 mySet dependencies/- platform(libs.a.b)",
                    "8:11 platform dependencies/- libs.a.b",
                    "9:5 mySet dependencies/- pick(a(\"x\") + a(\"y\") to a(\"z\"))",
                    "9:11 pick dependencies/- a(\"x\") + a(\"y\") to a(\"z\")",
                    "9:16 a dependencies/- \"x\"",
                    "9:25 a dependencies/- \"y\"",
                    "9:35 a dependencies/- \"z\"",
                    "10:5 mySet dependencies/- pick(null ?: a(\"e\"))",
                    "10:11 pick dependencies/- null ?: a(\"e\")",
                    "11:5 mySet dependencies/- (a(\"p\"))",
                    "12:5 mySet dependencies/- \"${a(\"t\")}\"",
                    "13:5 mySet dependencies/- pick(a(\"c\") as Any)",
                    "13:11 pick dependencies/- a(\"c\") as Any",
                    "14:5 mySet dependencies/- pick(!r(true))",
                    "14:11 pick dependencies/- !r(true)",
                    "15:5 mySet dependencies/- pick { return@pick a(\"r\") }",
                    "15:11 pick dependencies/- { return@pick a(\"r\") }",
                    "15:30 a pick/dependencies \"r\"",
                    "16:5 mySet dependencies/- pick l@{ a(\"l\") }",
                    "16:11 pick dependencies/- l@{ a(\"l\") }",
                    "17:5 mySet dependencies/- pick(*arrayOf(a(\"s\")))",
                    "17:11 pick dependencies/- arrayOf(a(\"s\"))",
                    "17:17 arrayOf dependencies/- a(\"s\")",
                    "17:25 a dependencies/- \"s\"",
                    "18:20 mySet dependencies/- group=\"g\"",
                    "23:12 a dependencies/- \"q\"",
                    "24:5 constraints dependencies/- {\\n        api(\"g:a:1\") { because(\"b\") }\\n    }",
                    "25:9 api constraints/dependencies \"g:a:1\" | { because(\"b\") }",
                    "29:5 api dependencies/androidMain libs.a.b | transitive=false",
                    "33:9 classpath dependencies/buildscript group=\"g\" | name=\"a\"",
                ]
            );
        });
        // Only a module's Kotlin build script, as for the declarations.
        for path in ["build.gradle", "settings.gradle.kts", "gradle/deps.gradle.kts"] {
            with_script(path, src, |f| assert!(calls(f).is_empty(), "{path}"));
        }
    }

    /// An annotation on an argument's expression: lint has the expression without it, and the
    /// argument unnamed, as it reads the name from the expression's parent, the annotated
    /// expression (the real lint's report of `tests/fixtures/ported-gradle-lint/calls/`). A label
    /// stays, name and all.
    #[test]
    fn an_annotated_argument_is_unnamed_and_without_its_annotation() {
        let src = r#"dependencies {
    implementation(group = @Suppress("X") "g", name = "a")
    mySet(dependencyNotation = @Suppress("X") use("d"))
    mySet(use(@Suppress("X") use("c")))
    mySet(dependencyNotation = l@ use("l"))
}
"#;
        with_script("app/build.gradle.kts", src, |f| {
            assert_eq!(
                calls(f),
                [
                    "2:5 implementation dependencies/- \"g\" | name=\"a\"",
                    "3:5 mySet dependencies/- use(\"d\")",
                    "3:47 use dependencies/- \"d\"",
                    "4:5 mySet dependencies/- use(@Suppress(\"X\") use(\"c\"))",
                    "4:11 use dependencies/- use(\"c\")",
                    "4:30 use dependencies/- \"c\"",
                    // Not `use("l")`: lint names no block for a call in a labelled expression.
                    "5:5 mySet dependencies/- dependencyNotation=l@ use(\"l\")",
                ]
            );
        });
    }

    /// The block's call as the value of a `return`: lint's `parentParent` steps over it, as its
    /// `parent` does; after `?:` it names no block (the real lint's report of
    /// `tests/fixtures/ported-gradle-lint/calls/`).
    #[test]
    fn a_returned_block_keeps_the_block_around_it() {
        let src = r#"run {
    return@run dependencies {
        mySet(use("x"))
    }
}
subprojects {
    return@subprojects dependencies { add("mySet", use("w")) }
}
dependencies {
    return@dependencies constraints {
        implementation(libs.a.b)
    }
}
dependencies {
    null ?: constraints {
        implementation(libs.c.d)
    }
}
"#;
        with_script("app/build.gradle.kts", src, |f| {
            assert_eq!(
                calls(f),
                [
                    "3:9 mySet dependencies/run use(\"x\")",
                    "3:15 use dependencies/run \"x\"",
                    "7:39 add dependencies/subprojects \"mySet\" | use(\"w\")",
                    "7:52 use dependencies/subprojects \"w\"",
                    "10:25 constraints dependencies/- {\\n        implementation(libs.a.b)\\n    }",
                    "11:9 implementation constraints/dependencies libs.a.b",
                ]
            );
            // The declarations, which take the same `parentParent`.
            assert_eq!(
                events(f),
                [
                    "11:9 implementation value=11:24 libs.a.b catalog libs.a.b in constraints/dependencies property@11:9 value@11:24",
                ]
            );
        });
    }

    /// lint calls `checkMethodCall` for every call it hands to `checkDslPropertyAssignment`, with
    /// the same name and blocks: so is every declaration delivered a call delivered.
    #[test]
    fn every_declaration_is_a_call_too() {
        with_script("app/build.gradle.kts", SCRIPT, |f| {
            let mut n = 0;
            for d in (0..f.tree.len()).filter_map(|x| declared_dependency(f, x)) {
                let c = method_call(f, d.statement.call).expect("a call");
                assert_eq!((c.statement, c.parent, &c.parent_parent), (d.statement.property, d.statement.parent, &d.statement.parent_parent));
                assert_eq!(c.arguments.len(), 1);
                assert!(c.arguments[0].name.is_none() && c.arguments[0].value == d.statement.value);
                n += 1;
            }
            assert_eq!(n, 12);
        });
    }
}
