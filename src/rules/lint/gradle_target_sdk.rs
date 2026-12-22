//! `ExpiredTargetSdkVersion`, `ExpiringTargetSdkVersion` and `OldTargetApi`: the target SDK levels
//! of `GradleDetector`, in build scripts, version catalogs and manifests.
//!
//! Source: lint-checks `TargetSdkCheck.kt`, and its callers in `GradleDetector.kt`
//! (`checkTargetSdkVersion`, `visitTomlDocument`, `visitAttribute`).
//!
//! The requirement is no lookup: lint 9.6 knows Google Play's of 2023 (`TargetSdkRequirements`) and
//! asks only whether today is past its deadline. It is, so lint reports the expired level, and
//! `ExpiringTargetSdkVersion` only where the date is another one: `[lint] today = "2023-06-01"` in
//! `greenlight.toml`, which stands for the calendar lint's own tests set. The fixtures recorded
//! without it hold on any later day.
//!
//! A Wear app has a minimum of its own, and no `OldTargetApi`. Whether a module is one, lint asks
//! its merged manifest: see [`Wear`]. Where greenlight cannot tell, it reports nothing.

use super::{dsl, module_kind, MANIFEST_TARGET, SCRIPT_TARGET, WATCH};
use crate::rules::prelude::*;
use std::borrow::Cow;

/// The API level Google Play requires from [`DEADLINE`] on, and of a Wear app
/// (`MINIMUM_TARGET_SDK_VERSION`, `MINIMUM_WEAR_TARGET_SDK_VERSION`).
const MINIMUM: i32 = 33;
const MINIMUM_WEAR: i32 = 30;
/// The year before's (`PREVIOUS_MINIMUM_TARGET_SDK_VERSION`, `PREVIOUS_WEAR_…`).
const PREVIOUS_MINIMUM: i32 = 31;
const PREVIOUS_MINIMUM_WEAR: i32 = 30;
/// 2023-08-31, the last day before the minimum is enforced, as days since 1970-01-01.
const DEADLINE: i64 = 19_600;
/// The highest API level lint 9.6 knows. With a newer SDK platform installed lint also reports
/// this level, which greenlight then misses.
const HIGHEST_KNOWN_API: i32 = 37;

const NOT_LATEST_MESSAGE: &str = "Not targeting the latest versions of Android; compatibility modes apply. Consider testing and updating this version. Consult the `android.os.Build.VERSION_CODES` javadoc for details.";

/// `checkTargetSdk`: the issue a target SDK level is, on the day `today` (days since 1970-01-01),
/// and its message.
fn verdict(version: i32, wear: bool, today: i64) -> Option<(&'static RuleMeta, Cow<'static, str>)> {
    let (minimum, previous) = if wear { (MINIMUM_WEAR, PREVIOUS_MINIMUM_WEAR) } else { (MINIMUM, PREVIOUS_MINIMUM) };
    let expired = |level: i32| Some((&dsl::EXPIRED_TARGET_SDK_VERSION, format!("Google Play requires that apps target API level {level} or higher.").into()));
    if version >= minimum {
        (version < HIGHEST_KNOWN_API && !wear).then_some((&dsl::TARGET_NEWER, Cow::Borrowed(NOT_LATEST_MESSAGE)))
    } else if today > DEADLINE {
        expired(minimum)
    } else if version < previous {
        expired(previous)
    } else {
        let message = format!("Google Play will soon require that apps target API level {minimum} or higher. This will be required for new apps and updates starting on August 31, 2023.");
        Some((&dsl::EXPIRING_TARGET_SDK_VERSION, message.into()))
    }
}

/// Whether `checkTargetSdkVersion` looks at a level at all (a manifest's it always does).
pub(super) fn is_checked(version: i32) -> bool {
    (1..HIGHEST_KNOWN_API).contains(&version)
}

/// The `n` of a target fact: the level, and in a build script whether a comment there names
/// `ExpiringTargetSdkVersion`, which silences `ExpiredTargetSdkVersion` too.
pub(super) fn packed(version: i32, expiring_silenced: bool) -> u64 {
    u64::from(expiring_silenced) << 32 | u64::from(version as u32)
}

/// The API level of a codename or another string that is no number, as `targetSdkVersion("S")` and
/// `preview("S")` take one (`SdkVersionUtil.getVersion`).
pub(super) fn codename_level(name: &[u8]) -> Option<i32> {
    let name = std::str::from_utf8(name).ok()?;
    if name.starts_with("android-") {
        return None;
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        // `30-ext8`, `30.0`; a plain number is not for a string to say.
        let digits = name.find(|c: char| !c.is_ascii_digit())?;
        let extension = name[digits..].strip_prefix("-ext").is_some_and(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_digit()));
        return if extension || &name[digits..] == ".0" { name[..digits].parse().ok() } else { None };
    }
    crate::rules::lint::api::api_by_preview_name(name).and_then(|level| i32::try_from(level).ok())
}

/// The target SDK levels of the project; `runs_lint`: whether lint analyses a fact's module.
pub(super) fn check(p: &Project, out: &mut ProjectSink, today: i64, runs_lint: impl Fn(&&Fact) -> bool) {
    let wear = Wear::new(p);
    let mut report = |fact: &Fact, version: i32| {
        let Some((issue, message)) = wear.is_wear(p.module(fact.file)).and_then(|wear| verdict(version, wear, today)) else { return };
        if fact.n >> 32 == 0 || !std::ptr::eq(issue, &dsl::EXPIRED_TARGET_SDK_VERSION) {
            out.report(issue, fact, message);
        }
    };
    for fact in p.own(SCRIPT_TARGET).iter().filter(&runs_lint) {
        let accessor = p.str(fact.a);
        let version = if accessor.is_empty() { Some(fact.n as u32 as i32) } else { catalog_level(p, accessor) };
        if let Some(version) = version.filter(|&v| is_checked(v)) {
            report(fact, version);
        }
    }
    for fact in p.own(MANIFEST_TARGET).iter().filter(|f| in_debug_variant(p, f.file) == Some(true)).filter(&runs_lint) {
        report(fact, fact.n as u32 as i32);
    }
    check_catalogs(p, out, today, &wear);
}

/// `findCorrespondingTomlInt`: the level `libs.versions.x.y.get().toInt()` stands for (`accessor`
/// is `x.y`), a string of `gradle/libs.versions.toml`; not 1, nor one below it.
fn catalog_level(p: &Project, accessor: &str) -> Option<i32> {
    let (_, version) = p.version_catalog()?.version(accessor)?.lint.as_ref()?;
    version.parse().ok().filter(|&v| v >= 2)
}

/// `visitTomlDocument`'s "well known version keys": the `[versions]` entries of every catalog whose
/// alias says it is a target SDK, reported at their values, in the run of the one project that
/// reads the catalogs.
fn check_catalogs(p: &Project, out: &mut ProjectSink, today: i64, wear: &Wear) {
    let Some(module) = super::catalogs_reader(p) else { return };
    for catalog in p.version_catalogs() {
        let Some(file) = super::catalog_file(p, catalog) else { continue };
        let text = catalog.text.as_bytes();
        let mut lines = None;
        for entry in catalog.versions.iter().filter(|e| names_target_sdk(&e.alias)) {
            let Some((at, value)) = &entry.lint else { continue };
            let Some(version) = value.parse::<i32>().ok().filter(|&v| is_checked(v)) else { continue };
            let Some((issue, message)) = wear.is_wear(module).and_then(|wear| verdict(version, wear, today)) else { continue };
            let silenced = |issue: &RuleMeta| crate::engine::text_comment_suppressed(text, *at, issue);
            if super::contains(text, b"noinspection ") && (silenced(issue) || std::ptr::eq(issue, &dsl::EXPIRED_TARGET_SDK_VERSION) && silenced(&dsl::EXPIRING_TARGET_SDK_VERSION)) {
                continue;
            }
            let (line, col) = lines.get_or_insert_with(|| crate::rules::lint::proguard::LineStarts::new(text)).line_col(text, *at);
            out.report_at(issue, file, line, col, message);
        }
    }
}

/// `isTargetSdkTomlVersionKey`: whether an alias is one of three names, or ends in one after a
/// separator, in any case and with any of the separators for another.
fn names_target_sdk(alias: &str) -> bool {
    let alias = alias.as_bytes();
    let separator = |c: u8| matches!(c, b'.' | b'_' | b'-');
    [&b"targetSdk"[..], b"targetSdkVersion", b"target_sdk_version"].iter().any(|name| {
        let Some(at) = alias.len().checked_sub(name.len()) else { return false };
        alias[at..].iter().zip(*name).all(|(&a, &n)| a.eq_ignore_ascii_case(&n) || separator(a) && separator(n)) && (at == 0 || separator(alias[at - 1]))
    })
}

/// Whether the debug variant, the one lint analyses, has this manifest: `None` where greenlight
/// cannot tell (a product flavor's, one at a place the build script gives).
fn in_debug_variant(p: &Project, file: u32) -> Option<bool> {
    if p.in_test_sources(file) {
        return Some(false);
    }
    let rel = p.path(file);
    if let Some((_, dir)) = p.model.as_deref().and_then(|m| m.source_dir_for_file(rel)) {
        return set_in_debug_variant(&dir.set);
    }
    let Some(module) = p.modules.get(p.module(file) as usize) else {
        // The command line's layout has no variants; in a Gradle build, a file of no module.
        return Some(p.modules.is_empty());
    };
    let inner = rel.strip_prefix(module.as_str()).unwrap_or(rel).trim_start_matches('/');
    set_in_debug_variant(inner.strip_prefix("src/")?.strip_suffix("/AndroidManifest.xml")?)
}

fn set_in_debug_variant(set: &str) -> Option<bool> {
    match set {
        "main" | "androidMain" | "debug" => Some(true),
        "release" => Some(false),
        _ => None,
    }
}

/// Whether a dependency in this configuration is on the debug variant's runtime classpath, whose
/// manifests an application's is merged with: `None` for a product flavor's or another build
/// type's, and for what is no configuration greenlight knows (`"api"(…)`, `add("api", …)`).
fn runs_in_debug_variant(configuration: &str) -> Option<bool> {
    match configuration {
        "implementation" | "api" | "runtimeOnly" | "debugImplementation" | "debugApi" | "debugRuntimeOnly" => Some(true),
        "compileOnly" | "compileOnlyApi" | "debugCompileOnly" | "releaseImplementation" | "releaseApi" | "releaseRuntimeOnly" | "releaseCompileOnly" => Some(false),
        "ksp" | "kapt" | "annotationProcessor" | "lintChecks" | "lintPublish" | "coreLibraryDesugaring" => Some(false),
        _ => {
            let test = ["Implementation", "Api", "RuntimeOnly", "CompileOnly"].iter().filter_map(|base| configuration.strip_suffix(base)).any(|set| ["test", "androidTest", "testDebug", "androidTestDebug", "testRelease"].contains(&set));
            test.then_some(false)
        }
    }
}

const WATCH_FEATURE: &[u8] = b"android.hardware.type.watch";
/// The group of the external libraries known to name the feature in their manifests: most of
/// Horologist's do (0.8.4-alpha), none of `androidx.wear`'s.
const WATCH_LIBRARIES: &str = "com.google.android.horologist";

/// How a manifest names the watch feature (`WATCH`'s `n`).
const DECLARES: u64 = 0;
/// `tools:node="remove"`.
const REMOVES: u64 = 1;
/// Any other `tools:node`.
const UNSURE: u64 = 2;
/// Not by its name, but the merged manifest may have it, or not, for this element: a placeholder
/// for the name, `tools:node="removeAll"`.
const MERGES: u64 = 3;

/// Notes an element `<uses-feature android:name="android.hardware.type.watch">` of a manifest's
/// root, which is where lint looks (`WearDetector`), required or not.
pub(super) fn watch_feature(f: &XmlFile, e: u32, out: &mut Sink) {
    if f.parent(e).is_none() || f.parent(e) != f.root() {
        return;
    }
    let name = f.attr_uri(e, ANDROID_URI, b"name").map(|a| f.value(a)).unwrap_or_default();
    let node = f.tools_attr(e, b"node").map(|a| f.value(a));
    let how = match node.as_deref() {
        None if &*name == WATCH_FEATURE => DECLARES,
        Some(b"remove") if &*name == WATCH_FEATURE => REMOVES,
        Some(_) if &*name == WATCH_FEATURE => UNSURE,
        _ if node.as_deref() == Some(b"removeAll") || super::contains(&name, b"${") => MERGES,
        _ => return,
    };
    out.fact(WATCH, e, f.elem(e).start, b"", b"", b"", how);
}

/// Which modules are Wear apps to lint (`WearDetector.isWearProject`): those whose merged manifest
/// names the watch feature. An application's has the manifests of its own main and debug source
/// sets, those of the libraries on its debug runtime classpath and its dynamic features'; a
/// feature's its own and the libraries', not the application's; a library's only its own.
struct Wear<'a, 'p> {
    p: &'a Project<'p>,
    /// The manifests that name the feature: the module, whether the debug variant has the manifest
    /// for certain, and how it names it.
    named: Vec<(u32, bool, u64)>,
    /// The version catalogs' accessors of [`WATCH_LIBRARIES`] and of the bundles with one.
    watch_accessors: Vec<String>,
}

impl<'a, 'p> Wear<'a, 'p> {
    fn new(p: &'a Project<'p>) -> Self {
        let named = p.own(WATCH).iter().filter_map(|f| match in_debug_variant(p, f.file) {
            Some(false) => None,
            sure => Some((p.module(f.file), sure.is_some(), f.n)),
        });
        let accessor = |alias: &str| alias.replace(['-', '_'], ".");
        let accessors = p.version_catalogs().iter().flat_map(|c| {
            let is_watch = |alias: &str| c.library(alias).is_some_and(|l| l.group == WATCH_LIBRARIES);
            let libraries = c.libraries.iter().filter(|l| l.group == WATCH_LIBRARIES).map(move |l| format!("{}.{}", c.name, accessor(&l.alias)));
            let bundles = c.bundles.iter().filter(move |b| b.libraries.iter().any(|l| is_watch(l)));
            libraries.chain(bundles.map(move |b| format!("{}.bundles.{}", c.name, accessor(&b.alias))))
        });
        Wear { p, named: named.collect(), watch_accessors: accessors.collect() }
    }

    /// `None` when greenlight cannot tell.
    fn is_wear(&self, module: u32) -> Option<bool> {
        let p = self.p;
        if p.modules.is_empty() {
            // The command line's layout: lint reads a manifest by itself as it is, unmerged.
            return Some(self.named.iter().any(|n| n.2 != MERGES));
        }
        let kind = module_kind(p, module);
        let own = || self.named.iter().filter(|n| n.0 == module);
        if own().next().is_some() {
            return if own().any(|&(_, sure, how)| !sure || matches!(how, UNSURE | MERGES)) {
                None
            } else if own().all(|n| n.2 == DECLARES) {
                Some(true)
            } else if own().all(|n| n.2 == REMOVES) {
                // About the manifests it is merged with; a library's keeps the element.
                match kind {
                    Some("app") => Some(false),
                    Some("lib") => Some(true),
                    _ => None,
                }
            } else {
                None
            };
        }
        if kind == Some("lib") {
            return Some(false);
        }
        if self.library_names_it(module) {
            return None;
        }
        let merged = self.dependencies(module, false);
        let names = |m: &u32| self.named.iter().any(|n| n.0 == *m);
        if !merged.iter().any(names) {
            if !self.is_modeled(module) && merged.iter().any(|&m| self.declares_watch_library(m)) {
                return None;
            }
            // Unless one on the way may depend on another greenlight does not see.
            let elsewhere = !self.named.is_empty() || !self.watch_accessors.is_empty();
            return (!elsewhere || merged.iter().all(|&m| self.is_read(m))).then_some(false);
        }
        let plain = self.named.iter().filter(|n| merged.contains(&n.0)).all(|&(_, sure, how)| sure && how == DECLARES);
        (matches!(kind, Some("app" | "feature")) && plain && self.dependencies(module, true).iter().any(names)).then_some(true)
    }

    /// The module and those its manifest is merged with in the debug variant; `sure`: without those
    /// that may or may not be, and its dynamic features.
    fn dependencies(&self, module: u32, sure: bool) -> Vec<u32> {
        let mut seen = vec![module];
        if !sure && module_kind(self.p, module) != Some("feature") {
            // What depends on an application is a dynamic feature of it, or its tests.
            let dependents = (0u32..).zip(&self.p.module_info).filter(|(_, info)| info.dependencies.contains(&module)).map(|(m, _)| m);
            seen.extend(dependents.filter(|&m| module_kind(self.p, m) != Some("test")));
        }
        let mut next = 0;
        while let Some(&m) = seen.get(next) {
            next += 1;
            let Some(info) = self.p.module_info.get(m as usize) else { continue };
            for &d in info.dependencies.iter().filter(|&&d| module_kind(self.p, d) != Some("app")) {
                // One the model alone tells of has no configuration.
                let configurations = info.script_dependencies.iter().filter(|s| s.0 == d).map(|s| runs_in_debug_variant(self.p.str(s.1)));
                let on = configurations.reduce(|a, b| if a == Some(true) || b == Some(true) { Some(true) } else { a.and(b) }).flatten();
                if (on == Some(true) || on.is_none() && !sure) && !seen.contains(&d) {
                    seen.push(d);
                }
            }
        }
        seen
    }

    /// Whether greenlight knows every module this one depends on: from the model, or its Kotlin build
    /// script, unless a plugin that is not Android's, Google's or Kotlin's, a script it applies or the
    /// root project's script may add another.
    fn is_read(&self, module: u32) -> bool {
        let p = self.p;
        if self.is_modeled(module) {
            return true;
        }
        let Some(dir) = p.modules.get(module as usize) else { return false };
        let script = std::fs::read(p.root.join(dir).join("build.gradle.kts"));
        // `apply(from = "x")`, `apply { from("x") }`.
        let applies = |text: &[u8]| super::contains(text, b"apply") && super::contains(text, b"from");
        super::has_vendor_plugins_only(p, module)
            && script.is_ok_and(|text| !applies(&text))
            && !super::scripts(p, "").any(|text| super::contains(&text, b"project(") || applies(&text))
    }

    /// Whether the build model tells of the module.
    fn is_modeled(&self, module: u32) -> bool {
        let dir = self.p.modules.get(module as usize);
        dir.is_some_and(|dir| self.p.model.as_deref().is_some_and(|m| m.find_module(dir).is_some()))
    }

    /// Whether the module's build script, or the root project's, names one of [`WATCH_LIBRARIES`]
    /// or its accessor, in whatever configuration.
    fn declares_watch_library(&self, module: u32) -> bool {
        let p = self.p;
        let dir = p.modules.get(module as usize).map_or("", |dir| dir.as_ref());
        let names = |text: Vec<u8>| super::contains(&text, WATCH_LIBRARIES.as_bytes()) || self.watch_accessors.iter().any(|a| super::contains(&text, a.as_bytes()));
        super::scripts(p, dir).chain(super::scripts(p, "")).any(names)
    }

    /// Whether the manifest of an external library the model lists for the module holds the
    /// feature's name.
    fn library_names_it(&self, module: u32) -> bool {
        self.p.model.is_some() && self.p.merged_manifests(module).external_paths.iter().any(|path| std::fs::read(path).is_ok_and(|text| super::contains(&text, WATCH_FEATURE)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(version: i32, wear: bool, date: &str) -> Option<(&'static str, Option<i32>)> {
        let today = crate::rules::lint::network_security_config::parse_iso_local_date(date.as_bytes()).unwrap();
        verdict(version, wear, today).map(|(issue, message)| (issue.id, message.split("API level ").nth(1).and_then(|m| m.split(' ').next()?.parse().ok())))
    }

    /// `TargetSdkCheckTest`'s days and the days around the deadline.
    #[test]
    fn the_verdict_goes_by_the_day() {
        let expired = |level| Some(("ExpiredTargetSdkVersion", Some(level)));
        for before in ["2022-12-31", "2023-06-01", "2023-08-31"] {
            assert_eq!(at(30, false, before), expired(31));
            assert_eq!(at(31, false, before), Some(("ExpiringTargetSdkVersion", Some(33))));
            assert_eq!(at(32, false, before), Some(("ExpiringTargetSdkVersion", Some(33))));
            assert_eq!(at(29, true, before), expired(30));
            assert_eq!(at(30, true, before), None);
        }
        for after in ["2023-09-01", "2026-12-22", "2100-01-01"] {
            for version in [0, 28, 31, 32] {
                assert_eq!(at(version, false, after), expired(33));
            }
            assert_eq!(at(29, true, after), expired(30));
            assert_eq!(at(32, true, after), None);
        }
        assert_eq!(at(33, false, "2023-06-01"), Some(("OldTargetApi", None)));
        assert_eq!(at(36, false, "2026-12-22"), Some(("OldTargetApi", None)));
        assert_eq!(at(37, false, "2026-12-22"), None);
        assert_eq!(at(33, true, "2026-12-22"), None);
    }

    #[test]
    fn catalog_keys() {
        for key in ["targetSdk", "targetSdkVersion", "target_sdk_version", "target-sdk-version", "app-targetSdk", "x.y_TARGETSDK", "minSdk-targetSdk"] {
            assert!(names_target_sdk(key), "{key}");
        }
        for key in ["target-sdk", "mytargetSdk", "targetSdk2", "targetSdk-max", "sdk", "", "compileSdk", "targetSdk-compileSdk"] {
            assert!(!names_target_sdk(key), "{key}");
        }
    }

    #[test]
    fn debug_runtime_configurations() {
        for c in ["implementation", "api", "runtimeOnly", "debugImplementation", "debugRuntimeOnly"] {
            assert_eq!(runs_in_debug_variant(c), Some(true), "{c}");
        }
        for c in ["compileOnly", "compileOnlyApi", "debugCompileOnly", "releaseImplementation", "testImplementation", "testDebugImplementation", "androidTestApi", "ksp", "lintChecks"] {
            assert_eq!(runs_in_debug_variant(c), Some(false), "{c}");
        }
        for c in ["paidImplementation", "freeDebugApi", "stagingRuntimeOnly", "add", "testFixtures", ""] {
            assert_eq!(runs_in_debug_variant(c), None, "{c}");
        }
    }
}
