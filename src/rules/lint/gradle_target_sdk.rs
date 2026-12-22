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
use crate::project::{is_watch_library, names_watch_library, VARIANT_CHOICES, WATCH_FEATURE};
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
        // `30-ext8`, `30.1`; a plain number is not for a string to say.
        let digits = name.find(|c: char| !c.is_ascii_digit())?;
        let extension = name[digits..].strip_prefix("-ext").is_some_and(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_digit()));
        let minor = name[digits..].strip_prefix('.').is_some_and(|m| m.len() == 1 && m.as_bytes()[0].is_ascii_digit());
        return if extension || minor { name[..digits].parse().ok() } else { None };
    }
    crate::rules::lint::api::api_by_preview_name(name).and_then(|level| i32::try_from(level).ok())
}

/// The target SDK levels of the project; `runs_lint`: whether lint analyses a fact's module.
pub(super) fn check(p: &Project, out: &mut ProjectSink, today: i64, runs_lint: impl Fn(&&Fact) -> bool) {
    // It reads files: only for a level lint looks at.
    let wear = std::cell::LazyCell::new(|| Wear::new(p));
    let mut report = |fact: &Fact, version: i32| {
        // A model lists an included build's projects too: `gradle lint` does not run theirs.
        let dir = p.modules.get(p.module(fact.file) as usize).map_or("", String::as_str);
        if p.root.to_str().is_none_or(|root| super::in_another_build(root, dir)) {
            return;
        }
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
    for fact in p.own(MANIFEST_TARGET).iter().filter(|f| source_set(p, f.file).and_then(|set| in_variant(set, analyses_debug(p, p.module(f.file)))) == Some(true)).filter(&runs_lint) {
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
fn check_catalogs<'a, 'p>(p: &'a Project<'p>, out: &mut ProjectSink, today: i64, wear: &std::cell::LazyCell<Wear<'a, 'p>, impl FnOnce() -> Wear<'a, 'p>>) {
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

/// A source set whose manifests the variant lint analyses may have, by the variant.
#[derive(Clone, Copy, PartialEq)]
enum Set {
    /// Every variant's (`main`).
    Main,
    Debug,
    Release,
    /// Of some variants (a product flavor's), or at a place the build script gives.
    Unsure,
}

/// The source set of a manifest; `None` for one that no variant has.
fn source_set(p: &Project, file: u32) -> Option<Set> {
    if p.in_test_sources(file) {
        return None;
    }
    let rel = p.path(file);
    if let Some((_, dir)) = p.model.as_deref().and_then(|m| m.source_dir_for_file(rel)) {
        return Some(named_set(&dir.set));
    }
    let Some(module) = p.modules.get(p.module(file) as usize) else {
        // The command line's layout has no variants; in a Gradle build, a file of no module.
        return Some(if p.modules.is_empty() { Set::Main } else { Set::Unsure });
    };
    if p.unread_build().manifests || p.module_info(file).is_some_and(|m| m.manifest_moved) {
        return Some(Set::Unsure);
    }
    let inner = rel.strip_prefix(module.as_str()).unwrap_or(rel).trim_start_matches('/');
    let set = inner.strip_prefix("src/").and_then(|inner| inner.strip_suffix("/AndroidManifest.xml"));
    Some(set.map_or(Set::Unsure, named_set))
}

fn named_set(set: &str) -> Set {
    match set {
        "main" | "androidMain" => Set::Main,
        "debug" => Set::Debug,
        "release" => Set::Release,
        _ => Set::Unsure,
    }
}

/// Whether the variant lint analyses has what is a source set's; `debug`: that variant is the debug
/// one for certain ([`analyses_debug`]).
fn in_variant(set: Set, debug: bool) -> Option<bool> {
    match set {
        Set::Main => Some(true),
        Set::Debug if debug => Some(true),
        Set::Release if debug => Some(false),
        _ => None,
    }
}

/// Whether the variant of a module lint analyses is the debug one: AGP's default, unless the build
/// makes another it (`isDefault`), or leaves the debug one out.
fn analyses_debug(p: &Project, module: u32) -> bool {
    let Some(dir) = p.modules.get(module as usize) else { return true };
    !p.unread_build().variants && !super::scripts(p, dir).chain(super::scripts(p, "")).any(|text| VARIANT_CHOICES.iter().any(|name| super::contains(&text, name.as_bytes())))
}

/// The variants on whose runtime classpath a dependency in this configuration is, whose manifests an
/// application's is merged with: `Unsure` for a product flavor's or another build type's, and for
/// what is no configuration greenlight knows (`"api"(…)`, `add("api", …)`); `None` for no variant's.
fn runtime_set(configuration: &str) -> Option<Set> {
    match configuration {
        "implementation" | "api" | "runtimeOnly" => Some(Set::Main),
        "debugImplementation" | "debugApi" | "debugRuntimeOnly" => Some(Set::Debug),
        "releaseImplementation" | "releaseApi" | "releaseRuntimeOnly" => Some(Set::Release),
        "compileOnly" | "compileOnlyApi" | "debugCompileOnly" | "releaseCompileOnly" => None,
        "ksp" | "kapt" | "annotationProcessor" | "lintChecks" | "lintPublish" | "coreLibraryDesugaring" => None,
        _ => {
            let test = ["Implementation", "Api", "RuntimeOnly", "CompileOnly"].iter().filter_map(|base| configuration.strip_suffix(base)).any(|set| ["test", "androidTest", "testDebug", "androidTestDebug", "testRelease"].contains(&set));
            (!test).then_some(Set::Unsure)
        }
    }
}

/// The Gradle plugins greenlight knows to add no dependency on a module or on a library that names
/// the watch feature: an id, or a prefix of ids when it ends in a dot. Not `com.google.` or
/// `androidx.`, under which a build may name its own.
const KNOWN_PLUGINS: &[&str] = &[
    "com.android.application",
    "com.android.library",
    "com.android.dynamic-feature",
    "com.android.test",
    "com.android.compose.screenshot",
    "com.android.built-in-kotlin",
    "com.android.legacy-kapt",
    "com.android.asset-pack",
    "com.google.gms.",
    "com.google.firebase.",
    "com.google.devtools.ksp",
    "com.google.dagger.hilt.android",
    "com.google.protobuf",
    "com.google.android.gms.oss-licenses-plugin",
    "com.google.android.libraries.mapsplatform.secrets-gradle-plugin",
    "androidx.navigation.safeargs",
    "androidx.navigation.safeargs.kotlin",
    "androidx.room",
    "androidx.baselineprofile",
    "org.jetbrains.kotlin.",
    "kotlin-android",
    "kotlin-android-extensions",
    "kotlin-kapt",
    "kotlin-parcelize",
];

pub(super) fn is_known_plugin(id: &str) -> bool {
    KNOWN_PLUGINS.iter().any(|known| id == *known || known.ends_with('.') && id.starts_with(known))
}

/// Whether a script may apply what greenlight does not follow: the word `apply` but for `apply false`
/// and `apply(plugin = "…")` of a known plugin.
pub(super) fn may_apply_another(script: &[u8]) -> bool {
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    words(script, b"apply").any(|at| {
        let rest = script[at..].trim_ascii_start();
        if script.get(at).is_some_and(|&c| word(c)) || at > 5 && word(script[at - 6]) || rest.starts_with(b"false") || rest.starts_with(b"(false)") {
            return false;
        }
        let plugin = rest.strip_prefix(b"(plugin = \"").and_then(|r| std::str::from_utf8(&r[..r.iter().position(|&c| c == b'"')?]).ok());
        !plugin.is_some_and(is_known_plugin)
    })
}

/// How often a script says `project(…)`, `findProject(…)`, or names several (`projects.x`,
/// `subprojects`), or `evaluationDependsOn(…)`, which returns one.
fn mentions_projects(script: &[u8]) -> usize {
    words(script, b"roject").filter(|&at| script.get(at) == Some(&b's') || script[at..].trim_ascii_start().starts_with(b"(")).count() + words(script, b"evaluationDependsOn").count()
}

/// Whether the settings may have a module, an included build or a catalog outside the root, where
/// greenlight does not look, or are in part another script's.
pub(super) fn reaches_outside(settings: &[u8]) -> bool {
    [&b"includeFlat"[..], b"../", b"/..\"", b"\"..\"", b".parent", b"getParent"].iter().any(|name| super::contains(settings, name)) || may_apply_another(settings)
}

/// Whether a script may take a library file (`files("x.aar")`, `fileTree(…)`, `flatDir { … }`) from
/// where `UnreadBuild` does not look: outside the root, in `src`, `build` or a hidden directory, or
/// at a path that is not written in the same line. A `.jar` has no manifest, and a configuration
/// the script itself creates is on no variant's classpath (nor extended by one: see `dependencies`).
fn takes_files_unseen(script: &[u8]) -> bool {
    const UNSEEN: &[&[u8]] = &[b"..", b"arent", b"src/", b"build", b"/.", b"\".", b"\"/", b"~", b"$"];
    let unseen = |line: &[u8]| UNSEEN.iter().any(|part| super::contains(line, part));
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    script.split(|&c| c == b'\n').any(|line| {
        let takes = |call: &[u8]| words(line, call).any(|at| (at == call.len() || !word(line[at - call.len() - 1])) && line[at..].trim_ascii_start().starts_with(b"("));
        let files = takes(b"files") || takes(b"fileTree");
        let jars = super::contains(line, b".jar") && !super::contains(line, b".aar");
        let configuration = line.trim_ascii_start().split(|&c| !word(c)).next().unwrap_or_default();
        let is_apart = || !configuration.is_empty() && super::contains(script, &[b"val ", configuration, b" by configurations.creating"].concat());
        !jars && !is_apart() && (files && !super::contains(line, b"\"") || (files || takes(b"dirs") || takes(b"dir") || super::contains(line, b".aar")) && unseen(line))
    })
}

/// Where each occurrence of `word` in a script ends.
pub(super) fn words<'s>(script: &'s [u8], word: &'s [u8]) -> impl Iterator<Item = usize> + 's {
    script.windows(word.len()).enumerate().filter(move |(_, w)| *w == word).map(move |(at, _)| at + word.len())
}

/// How a manifest names the watch feature (`WATCH`'s `n`).
const DECLARES: u64 = 0;
/// `tools:node="remove"`, whatever library it is of.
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
        Some(b"remove") if &*name == WATCH_FEATURE && f.tools_attr(e, b"selector").is_none() => REMOVES,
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
    /// The manifests that name the feature: the module, the source set, and how the manifest names it.
    named: Vec<(u32, Set, u64)>,
    /// The aliases of the libraries in the version catalogs that may name the feature
    /// ([`is_watch_library`]), and of the bundles with one, in lower case.
    watch_aliases: Vec<String>,
    /// Whether the build has a part greenlight does not see that may name the feature: outside the
    /// root, or known to name it and not known to be whose.
    is_open: bool,
}

impl<'a, 'p> Wear<'a, 'p> {
    fn new(p: &'a Project<'p>) -> Self {
        let mut named = Vec::new();
        for f in p.own(WATCH) {
            let Some(set) = source_set(p, f.file) else { continue };
            named.push((p.module(f.file), set, f.n));
            // Modules may share a manifest: the model says whose it is besides.
            for m in p.model.as_deref().map_or(&[][..], |m| &m.modules) {
                for dir in m.source_dirs.iter().filter(|dir| dir.kind == "manifest" && dir.path == p.path(f.file)) {
                    let at = p.modules.iter().position(|d| d == if m.dir == "." { "" } else { m.dir.as_str() });
                    named.extend(at.map(|at| (at as u32, named_set(&dir.set), f.n)));
                }
            }
        }
        // A manifest the run leaves out (`exclude`), or of test fixtures: lint reads it all the same.
        for (m, dir) in (0u32..).zip(p.modules) {
            let src = p.root.join(dir).join("src");
            for name in std::fs::read_dir(&src).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()) {
                let set = named_set(&name);
                let test = (name.starts_with("test") || name.starts_with("androidTest")) && !name.starts_with("testFixtures");
                let quoted = |text: &[u8]| [b'"', b'\''].iter().any(|&quote| super::contains(text, &[WATCH_FEATURE, &[quote]].concat()));
                if !test && !named.iter().any(|n| n.0 == m && n.1 == set) && std::fs::read(src.join(&name).join("AndroidManifest.xml")).is_ok_and(|text| quoted(&text)) {
                    named.push((m, set, UNSURE));
                }
            }
        }
        let aliases = p.version_catalogs().iter().flat_map(|c| {
            let may_name_it = |l: &crate::catalog::Library| is_watch_library(&format!("{}:{}", l.group, l.name));
            let is_watch = move |alias: &str| c.library(alias).is_some_and(may_name_it);
            let libraries = c.libraries.iter().filter(move |l| may_name_it(l)).map(|l| &l.alias);
            libraries.chain(c.bundles.iter().filter(move |b| b.libraries.iter().any(|l| is_watch(l))).map(|b| &b.alias))
        });
        let watch_aliases = aliases.map(|alias| alias.to_ascii_lowercase()).collect();
        // The settings of the build: the root's, or, for a run on a part of the build, above it.
        let settings = |dir: &std::path::Path| ["settings.gradle.kts", "settings.gradle"].iter().find_map(|name| std::fs::read(dir.join(name)).ok());
        let outside = match settings(&p.root) {
            Some(text) => reaches_outside(&text),
            None => std::path::absolute(&p.root).is_ok_and(|root| root.ancestors().skip(1).any(|dir| settings(dir).is_some())),
        };
        Wear { p, named, watch_aliases, is_open: outside || p.unread_build().watch_manifests }
    }

    /// `None` when greenlight cannot tell.
    fn is_wear(&self, module: u32) -> Option<bool> {
        let p = self.p;
        if p.modules.is_empty() {
            // The command line's layout: lint reads a manifest by itself as it is, unmerged.
            return Some(self.named.iter().any(|n| n.2 != MERGES));
        }
        let kind = module_kind(p, module);
        let debug = analyses_debug(p, module);
        let has = |set: Set| in_variant(set, debug);
        if self.has_moved_manifest(module) {
            return None;
        }
        let own = || self.named.iter().filter(|n| n.0 == module && has(n.1) != Some(false));
        if own().next().is_some() {
            return if own().any(|&(_, set, how)| has(set).is_none() || matches!(how, UNSURE | MERGES)) {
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
        // From here on the libraries matter, which the model may not know.
        let resolved = self.is_resolved(module);
        if resolved && self.library_names_it(module) {
            return None;
        }
        let merged = self.dependencies(module, debug, false);
        if merged.iter().any(|&m| self.has_moved_manifest(m)) {
            return None;
        }
        let names = |m: &u32| self.named.iter().any(|n| n.0 == *m && has(n.1) != Some(false));
        if !merged.iter().any(names) {
            if (!debug || !resolved) && merged.iter().any(|&m| self.declares_watch_library(m)) {
                return None;
            }
            // Unless one on the way may depend on another greenlight does not see.
            let moved = p.module_info.iter().any(|m| m.manifest_moved);
            let elsewhere = moved || self.is_open || !self.named.is_empty() || !self.watch_aliases.is_empty() || p.unread_build().watch_libraries;
            return (!elsewhere || merged.iter().all(|&m| resolved && self.is_modeled(m) || self.is_read(m))).then_some(false);
        }
        // `if (wear) implementation(…)`, `exclude(…)`: one of them may not be there after all.
        const MAY_DROP: &[&[u8]] = &[b"exclude", b"isTransitive", b"ubstitut", b"clear(", b"remove", b"if (", b"if(", b"when", b"sourceSets"];
        let dirs = merged.iter().filter_map(|&m| p.modules.get(m as usize)).map(|dir| dir.as_str());
        if dirs.chain([""]).any(|dir| super::scripts(p, dir).any(|text| MAY_DROP.iter().any(|name| super::contains(&text, name)))) {
            return None;
        }
        let plain = self.named.iter().filter(|n| merged.contains(&n.0) && has(n.1) != Some(false)).all(|&(_, set, how)| has(set) == Some(true) && how == DECLARES);
        // A dynamic feature's has no manifest of a library that its application has too, nor of one
        // that only another feature has.
        let is_left_out = || {
            let all = p.transitive_deps(module);
            let (apps, others): (Vec<u32>, Vec<u32>) = all.iter().skip(1).partition(|&&m| module_kind(p, m) == Some("app"));
            all.iter().any(|&m| !(resolved && self.is_modeled(m) || self.is_read(m)))
                || others.iter().any(|&m| module_kind(p, m) == Some("feature"))
                || apps.iter().any(|&app| p.transitive_deps(app).iter().skip(1).any(names))
        };
        let merges = kind == Some("app") || kind == Some("feature") && !is_left_out();
        (merges && plain && self.dependencies(module, debug, true).iter().any(names)).then_some(true)
    }

    /// Whether the build script moves a manifest of the module, which may then be any file, or adds
    /// or changes one. The model says which it moves.
    fn has_moved_manifest(&self, module: u32) -> bool {
        const ADDS: &[&[u8]] = &[b"addStaticManifestFile", b"addGeneratedManifestFile", b"MERGED_MANIFEST"];
        let dir = self.p.modules.get(module as usize).map_or("", |dir| dir.as_ref());
        !self.is_modeled(module) && (self.p.unread_build().manifests || self.p.module_info.get(module as usize).is_some_and(|m| m.manifest_moved))
            || super::scripts(self.p, dir).chain(super::scripts(self.p, "")).any(|text| ADDS.iter().any(|name| super::contains(&text, name)))
    }

    /// The module and those its manifest is merged with in the variant lint analyses (`debug`: see
    /// [`in_variant`]); `sure`: without those that may or may not be, and its dynamic features.
    fn dependencies(&self, module: u32, debug: bool, sure: bool) -> Vec<u32> {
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
            // `implementation.extendsFrom(compileOnly)`: a configuration may have another's.
            let dir = self.p.modules.get(m as usize).map_or("", |dir| dir.as_ref());
            let extends = || self.p.unread_build().extends || super::scripts(self.p, dir).chain(super::scripts(self.p, "")).any(|text| super::contains(&text, b"extendsFrom"));
            for &d in info.dependencies.iter().filter(|&&d| module_kind(self.p, d) != Some("app")) {
                // One the model alone tells of has no configuration.
                let configurations = info.script_dependencies.iter().filter(|s| s.0 == d).map(|s| runtime_set(self.p.str(s.1)).map_or(Some(false), |set| in_variant(set, debug)));
                let on = configurations.reduce(|a, b| if a == Some(true) || b == Some(true) { Some(true) } else { a.and(b) }).flatten().filter(|&on| on || !extends());
                if (on == Some(true) || on.is_none() && !sure) && !seen.contains(&d) {
                    seen.push(d);
                }
            }
        }
        seen
    }

    /// Whether greenlight knows every module this one depends on from its Kotlin build script: not
    /// where a plugin that is not a known one, a script it applies, the sources of the build
    /// or the root project's script may add another, or the script names one in a way greenlight does
    /// not follow (`project(path)`, `rootProject.subprojects`).
    fn is_read(&self, module: u32) -> bool {
        // In the settings: what configures every project, or a catalog written there.
        const HOOKS: &[&[u8]] = &[b"beforeProject", b"afterProject", b"allprojects", b"projectsLoaded", b"projectsEvaluated", b"gradle.rootProject", b"Listener", b"mavenLocal", b"includeBuild(\".\")"];
        // In a script: what finds a dependency by its alias, or may be a module by another name (its
        // published coordinate, its output).
        const UNFOLLOWED: &[&[u8]] = &[b"findLibrary", b"findBundle", b"mavenLocal", b".aar"];
        let p = self.p;
        let (Some(dir), Some(info)) = (p.modules.get(module as usize), p.module_info.get(module as usize)) else { return false };
        // A module's directory that the settings compute is not found by its path.
        let moves = |text: &[u8]| super::contains(text, b"projectDir") && crate::project::settings_project_dirs(&String::from_utf8_lossy(text)).is_none();
        let hooks = || ["settings.gradle.kts", "settings.gradle"].iter().filter_map(|name| std::fs::read(p.root.join(name)).ok()).any(|text| moves(&text) || names_watch_library(&String::from_utf8_lossy(&text)) || HOOKS.iter().any(|name| super::contains(&text, name)));
        let kotlin_script = |dir: &str| std::fs::read(p.root.join(dir).join("build.gradle.kts")).ok();
        let is_no_android = |m: u32| kotlin_script(&p.modules[m as usize]).is_some_and(|text| !may_apply_another(&text)) && p.module_info.get(m as usize).is_some_and(|info| info.plugins.iter().all(|id| is_known_plugin(id)));
        // Its dynamic features are among the modules that depend on it, if greenlight reads theirs.
        let has_features_read = |text: &[u8]| !super::contains(text, b"dynamicFeatures") || (0..p.modules.len() as u32).all(|m| m == module || module_kind(p, m).is_some() || is_no_android(m));
        let unfollowed = |text: &[u8]| may_apply_another(text) || UNFOLLOWED.iter().any(|name| super::contains(text, name));
        !self.is_open
            && info.plugins.iter().all(|id| is_known_plugin(id))
            && kotlin_script(dir).is_some_and(|text| !unfollowed(&text) && mentions_projects(&text) == info.script_dependencies.len() && has_features_read(&text))
            && (dir.is_empty() || !super::scripts(p, "").any(|text| unfollowed(&text) || super::contains(&text, b"roject(") || super::contains(&text, b"projects.")))
            && !hooks()
            && !p.unread_build().dependencies
    }

    /// Whether the build model tells of the module, and of its build script as it is.
    fn is_modeled(&self, module: u32) -> bool {
        let dir = self.p.modules.get(module as usize);
        dir.is_some_and(|dir| !self.p.stale_modules.contains(dir) && self.p.model.as_deref().is_some_and(|m| m.find_module(dir).is_some()))
    }

    /// Whether the model knows the external libraries of the module, all of them: not one written with
    /// `--no-manifests`, where Gradle could not resolve a classpath, or whose files are gone.
    fn is_resolved(&self, module: u32) -> bool {
        let model = self.p.model.as_deref().zip(self.p.modules.get(module as usize));
        self.is_modeled(module) && model.is_some_and(|(model, dir)| model.module_manifests(dir).is_some())
    }

    /// Whether the module's build script, or the root project's, may have a library that names the
    /// feature, in whatever configuration: one it names ([`names_watch_library`]), by its alias in a
    /// catalog, every part of it, however the script puts them (`with(libs) { implementation(wear.layout) }`),
    /// or a file greenlight does not look at.
    fn declares_watch_library(&self, module: u32) -> bool {
        let p = self.p;
        let dir = p.modules.get(module as usize).map_or("", |dir| dir.as_ref());
        let names = |script: Vec<u8>| {
            let text = script.to_ascii_lowercase();
            super::contains(&text, b"horologist") || names_watch_library(&String::from_utf8_lossy(&script)) || takes_files_unseen(&script) || self.watch_aliases.iter().any(|a| a.split(['-', '_', '.']).all(|part| super::contains(&text, part.as_bytes())))
        };
        super::scripts(p, dir).chain(super::scripts(p, "")).any(names)
    }

    /// Whether the manifest of an external library the model lists for the module holds the
    /// feature's name.
    fn library_names_it(&self, module: u32) -> bool {
        self.p.merged_manifests(module).external_paths.iter().any(|path| std::fs::read(path).is_ok_and(|text| super::contains(&text, WATCH_FEATURE)))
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
    fn runtime_configurations() {
        let set = |c: &str| runtime_set(c).map_or(Some(false), |set| in_variant(set, true));
        for c in ["implementation", "api", "runtimeOnly", "debugImplementation", "debugRuntimeOnly"] {
            assert_eq!(set(c), Some(true), "{c}");
        }
        for c in ["compileOnly", "compileOnlyApi", "debugCompileOnly", "releaseImplementation", "testImplementation", "testDebugImplementation", "androidTestApi", "ksp", "lintChecks"] {
            assert_eq!(set(c), Some(false), "{c}");
        }
        for c in ["paidImplementation", "freeDebugApi", "stagingRuntimeOnly", "add", "testFixtures", ""] {
            assert_eq!(set(c), None, "{c}");
        }
        // Where the variant may be another than the debug one.
        for c in ["debugImplementation", "releaseImplementation"] {
            assert_eq!(runtime_set(c).and_then(|set| in_variant(set, false)), None, "{c}");
        }
    }

    #[test]
    fn library_files_out_of_sight() {
        for s in ["files(\"../x.aar\")", "fileTree(\"/opt/libs\")", "files(kit)", "files(\n\"../x.aar\")", "files(\"src/main/libs/x.aar\")", "files(\"$rootDir/x.aar\")", "flatDir { dirs(\"../libs\") }", "from(\"../x.aar\")"] {
            assert!(takes_files_unseen(s.as_bytes()), "{s}");
        }
        for s in ["files(\"libs/x.aar\")", "fileTree(\"libs\") { include(\"*.aar\") }", "files(\"../x.jar\")", "proguardFiles(getDefaultProguardFile(\"x\"), \"../x.pro\")", "file(\"../x\")", "val probe by configurations.creating\nprobe(fileTree(\"/tree\"))"] {
            assert!(!takes_files_unseen(s.as_bytes()), "{s}");
        }
    }

    #[test]
    fn what_a_script_may_reach() {
        for s in ["apply(plugin = \"wear\")", "apply(from = \"x.gradle\")", "apply { from(\"x\") }", "apply<WearPlugin>()", "plugins.apply(\"wear\")", "apply plugin: 'wear'"] {
            assert!(may_apply_another(s.as_bytes()), "{s}");
        }
        for s in ["id(\"x\") version \"1\" apply false", "id(\"x\").apply(false)", "apply(plugin = \"com.android.application\")", "applyDefault()", "reapply(x)", ""] {
            assert!(!may_apply_another(s.as_bytes()), "{s}");
        }
        assert_eq!(mentions_projects(b"project(\":a\"); projects.a; project (x); findProject(x); rootProject.subprojects; project.name; Project"), 5);
        assert_eq!(mentions_projects(b"evaluationDependsOn(\":a\"); childProjects"), 2);
        for s in ["includeBuild(\"../x\")", "includeFlat(\"x\")", "project(\":a\").projectDir = File(rootDir.parentFile, \"a\")", "file(\"$rootDir/..\")", "apply(from = \"x.settings.gradle.kts\")"] {
            assert!(reaches_outside(s.as_bytes()), "{s}");
        }
        for s in ["pluginManagement { includeBuild(\"build-logic\") }", "include(\":a:b\")\nprintln(\"Loading...\")", "id(\"x\") version \"1\" apply false"] {
            assert!(!reaches_outside(s.as_bytes()), "{s}");
        }
        assert!(is_known_plugin("com.google.gms.google-services") && !is_known_plugin("com.google.samples.wear") && !is_known_plugin("com.android.application.wear"));
    }
}
