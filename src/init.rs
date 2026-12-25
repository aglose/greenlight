//! `greenlight init`: a starter `greenlight.toml` for a repository that already runs detekt, lint or
//! ktlint, from what the repository already has.
//!
//! It looks for (and only reads; nothing else is written):
//!
//! - detekt's YAML configuration: the files a build script passes to detekt
//!   (`config.setFrom(files("…"))`, `config = files("…")`) first, then by location
//!   (`config/detekt/detekt.yml`, `detekt.yml`, any `*.yml` in `config/detekt/`, `tools/detekt/`,
//!   `detekt/`, …, or beside a detekt baseline); the detekt release the build uses (its version
//!   catalog, or the plugin's `version`), for `[detekt] config-version`; `buildUponDefaultConfig`,
//!   written `false` (detekt's default) when a configuration is found and neither a script nor a
//!   convention plugin sets it; whether a module script (or else a convention plugin) applies
//!   detekt's Gradle plugin, which checks source sets only (so `[detekt] include =
//!   ["**/src/**"]`), and what the build excludes from every Detekt task (`withType<Detekt>
//!   { exclude("…") }`, as `[detekt] exclude`, anchored at the source directories; commented out
//!   where `init` cannot tell it holds for every module: under a condition, in one convention
//!   plugin of several, beside a module that applies detekt itself, or with sources other than
//!   the source sets' directories), the build types and variants a detekt extension ignores
//!   (`ignoredBuildTypes`), and, when the build turns plain `detekt` off and runs no test source
//!   set's task, the test source sets (only `detektMain` or `detektDebug` runs); and whether
//!   anything runs detekt with type resolution
//!   (a compilation's or a variant's task, `detektMain`, `detektDebug`, `detektMainJvm`, that CI's
//!   configuration, a git hook, a script or a task runner runs, or one of the build's tasks
//!   depends on; or a Detekt task the build gives a classpath; see `typed`), without which `[detekt]
//!   type-resolution = "off"`, as `./gradlew detekt` never runs the rules detekt marks as needing
//!   it;
//! - `lint.xml` files: one in the directory of a module whose script is `build.gradle.kts` (or the
//!   root's, when every module's is) is read without being named, as lint reads it, and so is one a
//!   `build.gradle.kts` names with `lintConfig`; any other (`tools/lint/lint.xml`, or any lint.xml
//!   of a Groovy build, whose scripts greenlight does not read for lint) is written as
//!   `[lint] config`;
//! - whether ktlint runs: a ktlint, kotlinter or spotless-with-ktlint plugin applied to every
//!   module (or `ktlint_*` properties in `.editorconfig`) turns ktlint's rules on; one applied to
//!   some modules only is listed, with the key left commented; what the build logic excludes from
//!   ktlint (its extension's `filter { exclude("…") }`, as `[ktlint] exclude`);
//! - build logic (`buildSrc`, `build-logic`, an included build that makes Gradle plugins) whose
//!   own build scripts apply none of detekt, ktlint, spotless and the Android plugins, when nothing
//!   at the root reaches it (spotless over `**`, a Detekt task over the project, a command-line run
//!   in CI): no tool checks its sources, so it is a top-level `exclude`;
//! - `minSdk`, from the modules' build scripts (a number, or `libs.versions.x.get().toInt()`),
//!   their `AndroidManifest.xml`s, else a version catalog's `minSdk` entry; written only when
//!   they all agree (a global one would apply to every module whose own greenlight cannot read);
//!   with none of those, the build logic's, when every line that sets it agrees (or chooses among
//!   the same levels: Element X's `if (enterprise) MIN_SDK_ENTERPRISE else MIN_SDK_FOSS`);
//! - detekt, lint and ktlint baselines, told apart by content, for which it prints the
//!   `greenlight baseline --import …` command that takes them over; and greenlight's own (the one a
//!   replaced `greenlight.toml` named, or a file with its header).
//!
//! Every key it writes is one `Config::load` reads, and the file is loaded once written.

use crate::config::Config;
use std::path::Path;

mod rule_sources;
mod specialize;
mod typed;

/// What the build excludes from a tool, as globs: those `init` is sure hold for every module
/// the tool checks, and those it is not (a condition, some modules only), each with their files.
#[derive(Debug, Default, PartialEq)]
pub struct Excludes {
    pub sure: Vec<String>,
    pub sure_in: Vec<String>,
    pub unsure: Vec<String>,
    pub unsure_in: Vec<String>,
}

impl Excludes {
    fn add(&mut self, sure: bool, globs: Vec<String>, file: &str) {
        if globs.is_empty() {
            return;
        }
        let (into, files) = if sure { (&mut self.sure, &mut self.sure_in) } else { (&mut self.unsure, &mut self.unsure_in) };
        for g in globs {
            if !into.contains(&g) {
                into.push(g);
            }
        }
        if !files.iter().any(|f| f == file) {
            files.push(file.to_string());
        }
    }

    /// `[detekt]`'s or `[ktlint]`'s `exclude`, with what says so: active for those sure, commented
    /// out for the others.
    fn render(&self, tool: &str) -> String {
        let mut s = String::new();
        let verb = |files: &[String]| if files.len() > 1 { "exclude" } else { "excludes" };
        if !self.sure.is_empty() {
            s.push_str(&format!("# {} {} these from {tool} (Gradle matches them in each source directory):\nexclude = [{}]\n", self.sure_in.join(", "), verb(&self.sure_in), quoted_list(&self.sure)));
        }
        if !self.unsure.is_empty() {
            let key = if self.sure.is_empty() { "exclude = [" } else { "exclude = [<the above>, " };
            s.push_str(&format!(
                "# {} {} these from {tool} for some modules, or under a condition, or from sources other than\n# the source sets' directories: init cannot tell which files. If they hold for every file {tool}\n# checks here:\n# {key}{}]\n",
                self.unsure_in.join(", "),
                verb(&self.unsure_in),
                quoted_list(&self.unsure)
            ));
        }
        s
    }
}

/// A separate detekt run detected from the build (e.g. `detektBuildScripts` over Gradle Kotlin
/// scripts), emitted as a `[[detekt.sets]]` table.
#[derive(Debug, Default, PartialEq)]
pub struct DetectedDetektSet {
    pub name: String,
    pub include: Vec<String>,
    pub config: Vec<String>,
    pub build_upon_default: Option<bool>,
    pub source: String,
}

/// What `init` found in a repository. Paths are relative to the root, with `/`.
#[derive(Debug, Default, PartialEq)]
pub struct Found {
    /// A Gradle build (`settings.gradle(.kts)` or `build.gradle(.kts)` at the root).
    pub gradle: bool,
    /// The Gradle wrapper `greenlight model` runs (`gradlew`; `gradlew.bat` on Windows).
    pub gradlew: bool,
    /// detekt configuration files, the one to use first.
    pub detekt_configs: Vec<String>,
    /// The configuration files a build script passes to detekt (in its order), and that script.
    pub detekt_named: Option<(Vec<String>, String)>,
    /// Separate detekt sets detected from the build (such as `detektBuildScripts`).
    pub detekt_sets: Vec<DetectedDetektSet>,
    /// The detekt release the build uses, and where that is said.
    pub detekt_version: Option<(String, String)>,
    /// The compose-rules detekt plugin release the build adds (`io.nlopez.compose.rules:detekt`),
    /// and where that is said.
    pub compose_rules_version: Option<(String, String)>,
    /// The first module script (or else convention plugin) that applies detekt's Gradle plugin.
    pub detekt_plugin: Option<String>,
    /// What the build excludes from every Detekt task (`withType<Detekt> { exclude("…") }`).
    pub detekt_excludes: Excludes,
    /// What the build excludes from ktlint (its extension's `filter { exclude("…") }`).
    pub ktlint_excludes: Excludes,
    /// The build logic's directories whose own build runs none of detekt, lint and ktlint (an
    /// included build of convention plugins): no tool checks their sources.
    pub unchecked_logic: Vec<String>,
    /// What runs detekt with type resolution (`runs :app:detektMain`, `gives every Detekt task a
    /// classpath`), and the file that says so.
    pub detekt_typed: Option<(String, String)>,
    /// `buildUponDefaultConfig` as a build script sets it, and which script.
    pub build_upon_default: Option<(bool, String)>,
    pub lint_xmls: Vec<LintXml>,
    /// Unconditional literal `lint { ... }` options extracted from convention plugins, and the
    /// files they came from.
    pub convention_lint: Option<(crate::lintopts::LintOptions, Vec<String>)>,
    pub editorconfig: bool,
    /// Whether, and where, the build runs ktlint.
    pub ktlint: Ktlint,
    /// Each `minSdk` stated, and where.
    pub min_sdks: Vec<(u32, String)>,
    /// Module scripts that set minSdk in a way `init` does not read (`minSdk = Other.LEVEL`).
    pub min_sdk_unread: Vec<String>,
    /// The levels the build logic sets minSdk to (`minSdk = 24`, or the constants a line that
    /// computes it names), the files, and whether every such line agrees and is read (one level,
    /// or one build option's choice among the same levels: `if (enterprise) 33 else 24`).
    pub logic_min_sdks: Option<(Vec<u32>, String, bool)>,
    /// Per module, what the convention plugins it applies set for lint, where that differs from
    /// module to module (`[[lint.modules]]`).
    pub lint_modules: Vec<LintModuleFound>,
    /// Existing baselines: the tool (`detekt`, `lint`, `ktlint`) and the file.
    pub baselines: Vec<(&'static str, String)>,
    /// greenlight's own baseline, found by its header (or named by the `greenlight.toml` replaced).
    pub greenlight_baseline: Option<String>,
    /// `[detekt] rule-sources`: the build's own detekt rule modules (what a module script or a
    /// convention plugin adds to `detektPlugins` as a project), and the file that adds each.
    pub rule_sources: Vec<(String, String)>,
    /// Projects added to `detektPlugins` whose directory was not found, and the file.
    pub rule_sources_unresolved: Vec<(String, String)>,
    /// Per rule module, the project modules and source directories it depends on inside the
    /// checkout, read as helper code (not listed in `rule-sources`): the directory and why.
    pub rule_source_helpers: Vec<(String, Vec<(String, String)>)>,
}

/// A `lint.xml` found.
#[derive(Debug, Default, PartialEq)]
pub struct LintXml {
    pub path: String,
    /// Why greenlight reads it without a key, if it does.
    pub read: Option<String>,
    /// Why it is not read: the Groovy scripts that would have it read, when there are some.
    pub groovy: Option<String>,
}

/// Whether the build runs ktlint.
#[derive(Debug, Default, PartialEq)]
pub enum Ktlint {
    /// Nothing says it does.
    #[default]
    No,
    /// On every file: why.
    All(String),
    /// In these module directories only (`.` for the root), and why.
    Some(Vec<String>, String),
    /// The build has a ktlint plugin, but no module script applies it where `init` can see (a
    /// convention plugin may): where it is.
    Unseen(String),
}

/// Directories never looked into.
const SKIP: &[&str] = &["build", "node_modules", "Pods", "DerivedData", "out", "target"];

/// Directories detekt configurations are kept in, besides the root.
const DETEKT_DIRS: &[&str] = &["config/detekt", "tools/detekt", "detekt", "config", "gradle/detekt", "quality/detekt", "code-quality/detekt", "buildscripts/detekt", "build-logic/detekt"];

const DETEKT_IDS: &[&str] = &["io.gitlab.arturbosch.detekt", "dev.detekt"];
/// The test source sets' directories, which a compilation's or a variant's detekt task
/// (`detektMain`, `detektDebug`) does not check: `test`, `testFixtures`, `testDebug`,
/// `androidTest…`, and a multiplatform or Android target's `…Test` (`jvmTest`, `androidUnitTest`).
const DETEKT_TEST_SETS: &[&str] = &["**/src/test*/**", "**/src/androidTest*/**", "**/src/*Test/**"];
const KTLINT_IDS: &[&str] = &["org.jlleitschuh.gradle.ktlint", "org.jmailen.kotlinter"];
const SPOTLESS_IDS: &[&str] = &["com.diffplug.spotless"];

/// Look at the repository at `root`.
pub fn detect(root: &Path) -> Found {
    let mut files = Vec::new();
    walk(root, "", 0, &mut files);
    files.sort();
    let has = |rel: &str| files.iter().any(|f| f == rel);
    let mut found = Found {
        gradle: ["settings.gradle.kts", "settings.gradle", "build.gradle.kts", "build.gradle"].iter().any(|f| has(f)),
        gradlew: has(if cfg!(windows) { "gradlew.bat" } else { "gradlew" }),
        editorconfig: has(".editorconfig"),
        ..Found::default()
    };

    // Build scripts: the modules' (which greenlight reads for lint's options) and build logic's.
    let logic_dirs: Vec<&str> = files
        .iter()
        .filter_map(|f| f.strip_suffix("/settings.gradle.kts").or_else(|| f.strip_suffix("/settings.gradle")))
        .chain(["buildSrc", "build-logic"])
        .collect();
    let in_logic = |f: &str| logic_dirs.iter().any(|d| f.starts_with(&format!("{d}/")));
    let scripts: Vec<(&String, String)> = files
        .iter()
        .filter(|f| f.ends_with(".gradle.kts") || f.ends_with(".gradle"))
        .filter_map(|f| Some((f, strip_line_comments(&std::fs::read_to_string(root.join(f)).ok()?))))
        .collect();
    let is_module_script = |f: &str| (f == "build.gradle.kts" || f == "build.gradle" || f.ends_with("/build.gradle.kts") || f.ends_with("/build.gradle")) && !in_logic(f);
    let module_scripts = || scripts.iter().filter(|(f, _)| is_module_script(f));
    // Each module directory (`` for the root), and whether its script is a Kotlin one, which is
    // the kind greenlight reads for lint's options.
    let mut modules: Vec<(&str, bool)> = Vec::new();
    for (f, _) in module_scripts() {
        let kts = f.ends_with(".kts");
        let dir = script_dir(f);
        match modules.iter_mut().find(|(d, _)| *d == dir) {
            Some(m) => m.1 |= kts,
            None => modules.push((dir, kts)),
        }
    }
    // Build logic, for whether detekt runs with type resolution: buildSrc and build-logic
    // directories, and the builds a settings script includes (not a nested Gradle root's sources).
    let mut logic: Vec<String> = ["buildSrc", "build-logic"].iter().filter(|d| root.join(d).is_dir()).map(|d| d.to_string()).collect();
    for f in &files {
        let segments: Vec<&str> = f.split('/').collect();
        if let Some(i) = segments.iter().position(|s| *s == "buildSrc" || *s == "build-logic") {
            logic.push(segments[..=i].join("/"));
        }
    }
    let mut ext_logic: Vec<(String, std::path::PathBuf)> = Vec::new();
    for (f, text) in scripts.iter().filter(|(f, _)| f.ends_with("settings.gradle.kts") || f.ends_with("settings.gradle")) {
        let base = script_dir(f);
        for joined in include_build_paths(text, base) {
            if !joined.starts_with("..") && !joined.contains("/..") {
                logic.push(joined);
            } else {
                let abs = root.join(&joined);
                if abs.is_dir() {
                    if let Ok(canon) = crate::paths::canonical(&abs) {
                        if !ext_logic.iter().any(|(_, p)| *p == canon) {
                            ext_logic.push((joined, canon));
                        }
                    }
                }
            }
        }
    }
    logic.sort();
    logic.dedup();
    let mut catalogs = crate::catalog::Catalog::read_all(root);
    load_extra_catalogs(root, &scripts, &ext_logic, &mut catalogs);
    let accessors = |ids: &[&str]| -> Vec<String> {
        catalogs.iter().flat_map(|c| c.plugins.iter().filter(|p| ids.contains(&p.id.as_str())).map(move |p| format!("{}.plugins.{}", c.name, p.alias.replace(['-', '_'], ".")))).collect()
    };

    // Baselines.
    for f in files.iter().filter(|f| f.ends_with(".xml") && f.rsplit('/').next().is_some_and(|n| n.contains("baseline"))) {
        if let Some(tool) = baseline_kind(&root.join(f)) {
            found.baselines.push((tool, f.clone()));
        }
    }
    found.greenlight_baseline = files.iter().find(|f| f.ends_with(".txt") && is_greenlight_baseline(&root.join(f))).cloned();

    // detekt: the files the build passes it, then those where they are usually kept.
    found.detekt_named = scripts.iter().find_map(|(f, text)| {
        let named = named_detekt_configs(text, script_dir(f), root);
        (!named.is_empty()).then(|| (named, f.to_string()))
    });
    let mut detekt: Vec<String> = found.detekt_named.iter().flat_map(|(n, _)| n.clone()).collect();
    for name in ["config/detekt/detekt.yml", "config/detekt/detekt.yaml", "detekt.yml", "detekt.yaml", "config/detekt.yml", "detekt-config.yml", "tools/detekt/detekt.yml", "detekt/detekt.yml"] {
        if has(name) && !detekt.iter().any(|d| d == name) {
            detekt.push(name.to_string());
        }
    }
    let baseline_dirs: Vec<&str> = found.baselines.iter().filter(|(t, _)| *t == "detekt").map(|(_, f)| f.rsplit_once('/').map_or("", |(d, _)| d)).collect();
    for f in &files {
        let (dir, name) = f.rsplit_once('/').unwrap_or(("", f));
        let yaml = name.ends_with(".yml") || name.ends_with(".yaml");
        let detekt_dir = DETEKT_DIRS.contains(&dir) && (dir != "config" || name.contains("detekt"));
        let beside_baseline = baseline_dirs.contains(&dir) && name.contains("detekt");
        if yaml && (detekt_dir || beside_baseline || (dir.is_empty() && name.contains("detekt"))) && !detekt.contains(f) && !f.contains('"') {
            detekt.push(f.clone());
        }
    }
    found.detekt_configs = detekt;
    let detekt_accessors = accessors(DETEKT_IDS);
    let applies_detekt = |t: &str| applies(t, DETEKT_IDS, &detekt_accessors).is_some() || applies_class(t, "DetektPlugin");
    found.detekt_plugin = module_scripts().find(|(_, text)| applies_detekt(text)).map(|(f, _)| f.to_string());
    let mut build_texts = typed::build_texts(root, &scripts, &logic);
    typed::append_external_logic_texts(&ext_logic, &mut build_texts);
    // Convention plugins: the sources of the builds that make Gradle plugins (buildSrc,
    // build-logic, an included build with `kotlin-dsl`, `java-gradle-plugin` or `gradlePlugin { }`),
    // not their own build scripts; not an included build of the product's code.
    let in_dir = |f: &str, d: &str| f.starts_with(&format!("{d}/"));
    let own_script = |f: &str| ["build.gradle.kts", "build.gradle", "settings.gradle.kts", "settings.gradle"].iter().any(|n| f == *n || f.ends_with(&format!("/{n}")));
    let plugin_dirs: Vec<&String> = logic
        .iter()
        .filter(|d| {
            let name = d.rsplit('/').next().unwrap_or(d);
            // Its own scripts, not those of a build inside it (`core-sdk/build-logic`).
            let nested = |f: &str| logic.iter().any(|o| o != *d && in_dir(o, d) && in_dir(f, o));
            name == "buildSrc" || name == "build-logic" || scripts.iter().any(|(f, t)| in_dir(f, d) && !nested(f) && own_script(f) && (t.contains("kotlin-dsl") || t.contains("java-gradle-plugin") || t.contains("gradlePlugin")))
        })
        .collect();
    let ext_plugin_dirs: Vec<&String> = ext_logic
        .iter()
        .map(|(p, _)| p)
        .filter(|d| {
            let name = d.rsplit('/').next().unwrap_or(d);
            name == "buildSrc"
                || name == "build-logic"
                || build_texts.iter().any(|(f, t)| in_dir(f, d) && own_script(f) && (t.contains("kotlin-dsl") || t.contains("java-gradle-plugin") || t.contains("gradlePlugin")))
        })
        .collect();
    // Specialize convention plugin sources for the current composite project so per-composite
    // `when (rootProject.name)` / `if (rootDir.name == ...)` branches only contribute this
    // composite's detekt configs, `minSdk`, excludes, and `lint {}` options.
    let is_convention = |f: &str| (plugin_dirs.iter().any(|d| in_dir(f, d)) || ext_plugin_dirs.iter().any(|d| in_dir(f, d))) && !own_script(f);
    let comp_names = specialize::composite_names(root, &scripts);
    if !comp_names.is_empty() {
        let raw_conventions: Vec<&(String, String)> = build_texts.iter().filter(|(f, _)| is_convention(f)).collect();
        if !raw_conventions.is_empty() {
            let env = specialize::CompositeEnv::build(comp_names, &raw_conventions, root);
            for (f, text) in &mut build_texts {
                if is_convention(f) {
                    *text = env.specialize(text, f, root);
                }
            }
        }
    }
    found.detekt_version = detekt_version(&catalogs, &build_texts);
    found.compose_rules_version = compose_rules_version(&catalogs, &build_texts);
    let detekt_major = found.detekt_version.as_ref().and_then(|(v, _)| v.split('.').next()?.parse::<u32>().ok());
    // A convention plugin's `extensions.configure<DetektExtension> { buildUponDefaultConfig = true }`
    // counts as much as a script's; ignore `buildUponDefaultConfig` inside `detektBuildScripts`
    // tasks so a standalone kts task's `false` never overrides the main detekt config's `true`.
    // A plugin build's own scripts (`build-logic/build.gradle.kts`) configure detekt for the
    // plugin's sources, not for the modules its convention plugins are applied to: not read.
    let plugin_self = |f: &str| own_script(f) && plugin_dirs.iter().chain(ext_plugin_dirs.iter()).any(|d| in_dir(f, d));
    found.build_upon_default = build_texts.iter().filter(|(f, _)| !plugin_self(f)).find_map(|(f, text)| build_upon_default_main(text).map(|b| (b, f.clone())));
    found.detekt_typed = typed::typed_detekt_task(root, &files, &build_texts, detekt_major);
    let module_dirs: Vec<&str> = modules.iter().map(|(d, _)| *d).collect();
    (found.rule_sources, found.rule_sources_unresolved) = rule_sources::detect(root, &files, &build_texts, &module_dirs);
    found.rule_source_helpers = rule_sources::helpers(root, &found.rule_sources);
    let conventions: Vec<&(String, String)> = build_texts.iter().filter(|(f, _)| is_convention(f)).collect();
    // Cross-file string-list constants defined in convention plugins (`val DISABLED = setOf(...)`,
    // `val EXCLUDED = listOf(...)`).
    let mut conv_list_consts: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    for (_, text) in &conventions {
        conv_list_consts.extend(typed::string_list_consts(text));
    }
    // Unconditional literal `lint { ... }` options set in convention plugins.
    let mut conv_lint = crate::lintopts::LintOptions::default();
    let mut conv_lint_files: Vec<String> = Vec::new();
    for (f, text) in &conventions {
        if text.as_bytes().windows(4).any(|w| w.eq_ignore_ascii_case(b"lint")) {
            let o = crate::lintopts::read_convention_lint_options(text.as_bytes(), f, &conv_list_consts);
            if !o.is_empty() {
                conv_lint = conv_lint.over(&o);
                conv_lint_files.push(f.clone());
            }
        }
    }
    if !conv_lint.is_empty() {
        found.convention_lint = Some((conv_lint, conv_lint_files));
    }
    if found.detekt_plugin.is_none() {
        found.detekt_plugin = conventions.iter().find(|(_, t)| applies_detekt(t)).map(|(f, _)| f.clone());
    }
    // The configuration a convention passes to detekt, when it names it from the root
    // (`config.setFrom("$rootDir/config/detekt.yml")`, `rootDir.resolve("../detekt.yml")`,
    // `config.from(isolated.rootProject.projectDirectory.file("tools/detekt/detekt.yml"))`).
    if found.detekt_named.is_none() {
        found.detekt_named = conventions.iter().find_map(|(f, text)| {
            let mut named = rooted_detekt_configs(text, root);
            for rel in resolved_detekt_configs_in_text(text, root) {
                if !named.contains(&rel) {
                    named.push(rel);
                }
            }
            (!named.is_empty()).then(|| (named, f.clone()))
        });
        if let Some((named, _)) = &found.detekt_named {
            let mut configs = named.clone();
            configs.extend(found.detekt_configs.iter().filter(|c| !named.contains(c)).cloned());
            found.detekt_configs = configs;
        }
    }
    // What the build excludes from detekt and ktlint, as globs anchored at a source directory, as
    // Gradle matches them (`**/src/*/{kotlin,java}/org/x/**`). Written as they are where init is
    // sure they hold for every module the tool checks; commented out where not: a condition
    // around them, some conventions but not others, a module that applies the tool itself, a
    // source other than the source sets' directories.
    let custom_source = build_texts.iter().filter(|(f, _)| !plugin_self(f)).any(|(_, t)| typed::custom_source(t));
    let ktlint_accessors_all = accessors(KTLINT_IDS);
    let applies_ktlint = |t: &str| applies(t, KTLINT_IDS, &ktlint_accessors_all).is_some();
    let detekt_needles: Vec<String> = DETEKT_IDS.iter().map(|s| s.to_string()).chain(accessors(DETEKT_IDS)).chain(["DetektPlugin".to_string()]).collect();
    let ktlint_needles: Vec<String> = KTLINT_IDS.iter().map(|s| s.to_string()).chain(accessors(KTLINT_IDS)).chain(["KtlintPlugin".to_string(), "KotlinterPlugin".to_string()]).collect();
    let read_excludes = |pick: fn((Vec<typed::Exclude>, Vec<typed::Exclude>)) -> Vec<typed::Exclude>, applied_by: &dyn Fn(&str) -> bool, needles: &[String], words: &[&str]| -> Excludes {
        let mut out = Excludes::default();
        let applying: Vec<&&(String, String)> = conventions.iter().filter(|(_, t)| applied_by(t)).collect();
        let in_modules = module_scripts().any(|(_, t)| applied_by(t));
        let needles: Vec<&str> = needles.iter().map(String::as_str).collect();
        // Each applying convention applies the tool once, for every module it is applied to; and no
        // other file applies it in a way not read here (`apply(plugin = libs.plugins.detekt.get().pluginId)`,
        // `apply from: "$rootDir/gradle/detekt.gradle"`).
        let once = applying.iter().all(|(_, t)| typed::applies_once(t, &needles));
        let elsewhere = build_texts.iter().filter(|(f, _)| !plugin_self(f)).any(|(f, t)| {
            !applying.iter().any(|(a, _)| a == f)
                && t.lines().any(|l| {
                    let is_plugin_apply = l.contains("apply(")
                        || l.contains("apply ")
                        || l.contains("apply<");
                    is_plugin_apply
                        && !l.contains(".apply {")
                        && !l.contains(".apply{")
                        && !l.contains("apply false")
                        && !l.contains("apply(false)")
                        && words.iter().any(|w| l.to_ascii_lowercase().contains(w))
                })
        });
        for (f, text) in &conventions {
            for e in pick(typed::convention_excludes_with_consts(text, &conv_list_consts)) {
                // Where the convention plugin that applies the tool reaches it: in its own body, or in a
                // function it calls (Element X's `configureCommonQualityChecks()`).
                let reached_from = |a: &&&(String, String)| match &e.function {
                    None => a.0 == *f,
                    Some(fun) => typed::calls(&a.1, fun) || a.0 == *f && typed::calls(text, fun),
                };
                let sure = e.sure && e.scope == typed::Scope::Own && !custom_source && !in_modules && once && !elsewhere && !applying.is_empty() && applying.iter().all(reached_from);
                let globs = typed::exclude_globs(&e.pattern).into_iter().map(|g| format!("**/src/*/{{kotlin,java}}/{g}")).collect();
                out.add(sure, globs, f);
            }
        }
        // The modules' own scripts: a module's for its files, and in `subprojects { }` or
        // `allprojects { }` for the modules under it.
        for (f, text) in module_scripts() {
            let dir = script_dir(f);
            for e in pick(typed::convention_excludes_with_consts(text, &conv_list_consts)) {
                let at = match (e.scope, dir.is_empty()) {
                    (typed::Scope::Own, true) => String::new(),
                    (typed::Scope::Own, false) => format!("{dir}/"),
                    (typed::Scope::All, true) => "**/".to_string(),
                    (typed::Scope::All, false) => format!("{dir}/**/"),
                    (typed::Scope::Sub, true) => "*/**/".to_string(),
                    (typed::Scope::Sub, false) => format!("{dir}/*/**/"),
                };
                let globs = typed::exclude_globs(&e.pattern).into_iter().map(|g| format!("{at}src/*/{{kotlin,java}}/{g}")).collect();
                out.add(e.sure && e.function.is_none() && !custom_source, globs, f);
            }
        }
        out
    };
    found.detekt_excludes = read_excludes(|(d, _)| d, &applies_detekt, &detekt_needles, &["detekt"]);
    found.ktlint_excludes = read_excludes(|(_, k)| k, &applies_ktlint, &ktlint_needles, &["ktlint", "kotlinter"]);
    // Plain `detekt` turned off, with only main or variant tasks left to run (`detektMain`,
    // `detektDebug`): those check no test source set and Detekt's Android integration does not
    // register variant tasks for `com.android.test` modules (`TestExtension`), so neither does
    // greenlight. Sure where every convention plugin and module script that applies detekt turns
    // plain `detekt` off; commented out where only some do.
    if let Some(off_in) = build_texts.iter().find(|(f, t)| !plugin_self(f) && typed::disables_plain_detekt(t)).map(|(f, _)| f.clone()) {
        if !build_texts.iter().any(|(_, t)| typed::names_detekt_test_task(t)) && !typed::ci_names_detekt_test_task(root, &files) {
            let appliers: Vec<&str> = conventions.iter().map(|(_, t)| t.as_str()).chain(module_scripts().map(|(_, t)| t.as_str())).filter(|t| applies_detekt(t)).collect();
            let everywhere = !appliers.is_empty() && appliers.iter().all(|t| typed::disables_plain_detekt(t));
            found.detekt_excludes.add(everywhere, DETEKT_TEST_SETS.iter().map(|g| g.to_string()).collect(), &off_in);
            // The ids that make a module a `com.android.test` one: the plugin's own, and those of the
            // convention plugins that apply it (`company.android.test`). A convention plugin that
            // only reacts to it (`withPlugin("com.android.test") { … }`) is none.
            let agp_test_accessors = accessors(&["com.android.test"]);
            let mut android_test_ids: Vec<String> = vec!["com.android.test".to_string()];
            for (cf, ct) in &conventions {
                let by_accessor = agp_test_accessors.iter().any(|a| ct.lines().any(|l| l.contains("apply") && l.contains(&format!("{a}.get().pluginId"))));
                if applies(ct, &["com.android.test"], &agp_test_accessors).is_none() && !by_accessor && !applies_class(ct, "TestPlugin") {
                    continue;
                }
                // One plugin for every kind of module, which applies `com.android.test` to some:
                // the modules it is applied to cannot be told apart by its id.
                const OTHER_KINDS: &[&str] = &["com.android.application", "com.android.library", "com.android.dynamic-feature", "com.android.kotlin.multiplatform.library"];
                if applies(ct, OTHER_KINDS, &accessors(OTHER_KINDS)).is_some() || applies_class(ct, "AppPlugin") || applies_class(ct, "LibraryPlugin") {
                    continue;
                }
                let name = cf.rsplit('/').next().unwrap_or(cf);
                // A precompiled script plugin is named by its file.
                if let Some(stem) = name.strip_suffix(".gradle.kts").or_else(|| name.strip_suffix(".gradle")) {
                    if !android_test_ids.iter().any(|i| i == stem) {
                        android_test_ids.push(stem.to_string());
                    }
                    continue;
                }
                // A plugin class is named where its build registers it:
                // `gradlePlugin { plugins { register("x") { id = "…"; implementationClass = "…" } } }`,
                // in the plugin build's own script, which may be outside the root (an included build).
                let Some(cls) = [".kt", ".java", ".groovy"].iter().find_map(|e| name.strip_suffix(e)) else { continue };
                for (_, st) in build_texts.iter().filter(|(f, _)| plugin_self(f)) {
                    for id in registered_plugin_ids(st, cls) {
                        let id = match id {
                            RegisteredId::Literal(id) => Some(id),
                            // `id = libs.plugins.company.android.test.get().pluginId`
                            RegisteredId::Accessor(a) => catalogs.iter().find_map(|c| c.plugins.iter().find(|p| format!("{}.plugins.{}", c.name, p.alias.replace(['-', '_'], ".")) == a).map(|p| p.id.clone())),
                        };
                        if let Some(id) = id.filter(|id| !android_test_ids.contains(id)) {
                            android_test_ids.push(id);
                        }
                    }
                }
            }
            let test_id_refs: Vec<&str> = android_test_ids.iter().map(String::as_str).collect();
            let test_accessors = accessors(&test_id_refs);
            let mut test_mod_globs: Vec<String> = Vec::new();
            for (mf, mt) in module_scripts() {
                let dir = script_dir(mf);
                if dir.is_empty() {
                    continue;
                }
                if applies(mt, &test_id_refs, &test_accessors).is_some() {
                    let g = format!("{dir}/**");
                    if !test_mod_globs.contains(&g) {
                        test_mod_globs.push(g);
                    }
                }
            }
            if !test_mod_globs.is_empty() {
                found.detekt_excludes.add(everywhere, test_mod_globs, &off_in);
            }
        }
    }
    // `ignoredBuildTypes` / `ignoredFlavors` / `ignoredVariants` in detekt extensions.
    for (f, text) in conventions.iter().map(|(f, t)| (f.as_str(), t.as_str())).chain(module_scripts().map(|(f, t)| (f.as_str(), t.as_str()))) {
        for (sure, globs) in typed::detekt_ignored_variant_globs(text, &conv_list_consts) {
            found.detekt_excludes.add(sure, globs, f);
        }
    }
    // `detektBuildScripts` (or any Detekt task targeting `*.gradle.kts` / `build.gradle.kts`): emit `[[detekt.sets]]`.
    let has_submodules = modules.iter().any(|(d, _)| !d.is_empty());
    let root_script_text = scripts.iter().find(|(f, _)| *f == "build.gradle.kts" || *f == "build.gradle").map(|(_, t)| t.as_str()).unwrap_or("");
    let root_active_plugins: String = applied_plugins(root_script_text)
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && t != "{" && t != "plugins {" && t != "}" && !t.contains("apply false") && !t.contains("apply(false)")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let root_applies_plugin = applies_detekt(root_script_text) || !root_active_plugins.is_empty();
    let mut script_task_cfgs: Vec<String> = Vec::new();
    // What the build gives every Detekt task, registered ones included.
    let every_task_bud = build_texts.iter().filter(|(f, _)| !plugin_self(f)).find_map(|(_, t)| typed::with_type_detekt_blocks(t).into_iter().find_map(build_upon_default));
    for (f, text) in build_texts.iter().filter(|(f, _)| !plugin_self(f)) {
        let dir = if f.starts_with("..") { "" } else { script_dir(f) };
        let from_convention = is_convention(f);
        for task in typed::detekt_build_script_tasks(text) {
            let mut configs = detekt_configs_named(&task.block, dir, root, false);
            if configs.is_empty() {
                configs = detekt_configs_named(&task.block, "", root, false);
            }
            if configs.is_empty() {
                configs = resolved_detekt_configs_in_text(&task.block, root);
            }
            if configs.is_empty() {
                for s in quoted(&task.block) {
                    if s.ends_with(".yml") || s.ends_with(".yaml") {
                        let base_name = s.rsplit('/').next().unwrap_or(s);
                        if let Some(hit) = found.detekt_configs.iter().find(|c| c.ends_with(&format!("/{base_name}")) || c.as_str() == base_name) {
                            if !configs.contains(hit) {
                                configs.push(hit.clone());
                            }
                        } else if let Some(rel) = resolve_script_path(s, "", true).filter(|rel| root.join(rel).is_file()) {
                            if !configs.contains(&rel) {
                                configs.push(rel);
                            }
                        }
                    }
                }
            }
            if configs.is_empty() && task.name == "detektBuildScripts" {
                if let Some(hit) = found.detekt_configs.iter().find(|c| {
                    let name = c.rsplit('/').next().unwrap_or(c).to_ascii_lowercase();
                    name.contains("kts") || name.contains("build-script") || name.contains("gradle")
                }) {
                    configs.push(hit.clone());
                }
            }
            for c in &configs {
                if !script_task_cfgs.contains(c) {
                    script_task_cfgs.push(c.clone());
                }
            }
            if task.disabled || configs.is_empty() {
                continue;
            }
            let set_include = if task.build_gradle_only {
                if task.subprojects_only || (from_convention && has_submodules && !root_applies_plugin) {
                    vec!["*/**/build.gradle.kts".to_string()]
                } else {
                    vec!["**/build.gradle.kts".to_string()]
                }
            } else {
                vec!["**/*.gradle.kts".to_string()]
            };
            if !found.detekt_sets.iter().any(|s| s.config == configs) {
                found.detekt_sets.push(DetectedDetektSet {
                    name: task.name,
                    include: set_include,
                    config: configs,
                    // A Detekt task the build registers takes `buildUponDefaultConfig` from its
                    // own block, else from `withType<Detekt>`, else defaults to `false` (a
                    // standalone registered `Detekt` task does not inherit the extension's `true`).
                    build_upon_default: build_upon_default(&task.block).or(every_task_bud).or(task.registered.then_some(false)),
                    source: f.clone(),
                });
            }
        }
    }
    // Keep build-script-set configs out of the main `config = ...` selection when another config exists.
    if !script_task_cfgs.is_empty() {
        let has_other = found.detekt_configs.iter().any(|c| !script_task_cfgs.contains(c));
        if has_other {
            if let Some((named, _)) = &mut found.detekt_named {
                named.retain(|c| !script_task_cfgs.contains(c));
                if named.is_empty() {
                    found.detekt_named = None;
                }
            }
            found.detekt_configs.sort_by_key(|c| script_task_cfgs.contains(c));
        }
    }

    // Build logic no tool checks: a plugin build whose own scripts apply none of the tools (in
    // `plugins { }` or by `apply`), when nothing at the root reaches it either (spotless over
    // `**`, a Detekt task over the project directory, ktlint's or detekt's command line in CI).
    let root_catalogs: Vec<&str> = catalogs.iter().map(|c| c.name.as_str()).collect();
    let tool_accessors: Vec<String> = accessors(DETEKT_IDS).into_iter().chain(accessors(KTLINT_IDS)).chain(accessors(SPOTLESS_IDS)).collect();
    let tool_ids: Vec<&str> = DETEKT_IDS.iter().chain(KTLINT_IDS).chain(SPOTLESS_IDS).copied().collect();
    // The convention plugins the root project applies (Tivi's `plugins { id("app.root") }`): a
    // precompiled script named after the id, or the class a `gradlePlugin { }` registers it for.
    let root_text = scripts.iter().find(|(f, _)| *f == "build.gradle.kts" || *f == "build.gradle").map(|(_, t)| t.as_str()).unwrap_or("");
    let root_applied = applied_plugins(root_text);
    let root_ids: Vec<&str> = quoted(&root_applied).into_iter().filter(|q| !q.contains('$')).collect();
    let registered_class = |id: &str| -> Option<String> {
        scripts.iter().filter(|(f, t)| plugin_dirs.iter().any(|d| in_dir(f, d)) && t.contains("implementationClass")).find_map(|(_, t)| {
            let at = t.find(&format!("\"{id}\"")).or_else(|| t.find(&format!("'{id}'")))?;
            let rest = &t[at..];
            let class = quoted(&rest[rest.find("implementationClass")?..]).first()?.to_string();
            Some(class.rsplit('.').next().unwrap_or(&class).to_string())
        })
    };
    let root_conventions: Vec<&&(String, String)> = conventions
        .iter()
        .filter(|(f, _)| {
            let name = f.rsplit('/').next().unwrap_or(f);
            root_ids.iter().any(|id| name == format!("{id}.gradle.kts") || name == format!("{id}.gradle") || registered_class(id).is_some_and(|c| name == format!("{c}.kt")))
        })
        .collect();
    let over_all = |t: &str| {
        // spotless over `**/*.kt`, pinterest's `JavaExec` ktlint task over `**/*.kt`.
        (t.contains("spotless") || t.contains("JavaExec") && t.contains("ktlint")) && quoted(t).iter().any(|q| q.starts_with("**") && q.ends_with(".kt"))
    };
    let reaches_all = module_scripts().any(|(f, t)| over_all(t) || typed::sources_whole_repository(t, script_dir(f).is_empty()))
        || root_conventions.iter().any(|(_, t)| over_all(t) || typed::sources_whole_repository(t, true))
        || conventions.iter().any(|(_, t)| typed::sources_whole_repository(t, false))
        || typed::ci_runs_cli(root, &files);
    if !reaches_all {
        for d in &plugin_dirs {
            // A tool's task the build gives the directory by name (`detekt { input = files("$projectDir/buildSrc") }`,
            // a ktlint task's `"buildSrc/**/*.kt"`).
            // Not a settings script's `includeBuild("plugins")`: a path, in a build script.
            let named = build_texts.iter().filter(|(f, _)| !f.ends_with("settings.gradle.kts") && !f.ends_with("settings.gradle")).any(|(_, t)| {
                let lower = t.to_ascii_lowercase();
                ["detekt", "ktlint", "kotlinter", "spotless"].iter().any(|w| lower.contains(w))
                    && quoted(t).iter().any(|q| q.starts_with(&format!("{d}/")) || q.ends_with(&format!("/{d}")) || q.contains(&format!("/{d}/")))
            });
            if named {
                continue;
            }
            let own: Vec<&(&String, String)> = scripts.iter().filter(|(f, _)| in_dir(f, d) && (f.ends_with("build.gradle.kts") || f.ends_with("build.gradle"))).collect();
            let sources = conventions.iter().any(|(f, _)| in_dir(f, d));
            let checks_itself = own.iter().any(|(_, t)| {
                let applied = applied_plugins(t);
                applies(&applied, &tool_ids, &tool_accessors).is_some()
                    || applied.contains("com.android.")
                    || applied.contains("pluginId")
                    || ["detekt", "ktlint", "kotlinter", "spotless", "android", "Detekt", "Ktlint", "Kotlinter", "Spotless"].iter().any(|w| applied.contains(w))
                    // A plugin from a catalog other than the root's: not known to be none of the tools.
                    || applied.match_indices("alias(").any(|(i, _)| !root_catalogs.iter().any(|c| applied[i + 6..].trim_start().starts_with(&format!("{c}."))))
                    || t.contains("allprojects") || t.contains("subprojects")
            });
            if !own.is_empty() && sources && !checks_itself && !found.unchecked_logic.iter().any(|u| in_dir(d, u)) {
                found.unchecked_logic.push((*d).clone());
            }
        }
    }

    // lint.xml: read for the modules greenlight reads lint's options of, the build.gradle.kts ones.
    let groovy: Vec<String> = modules.iter().filter(|(_, kts)| !kts).map(|(d, _)| if d.is_empty() { "build.gradle".to_string() } else { format!("{d}/build.gradle") }).collect();
    let kts_module = |dir: &str| modules.iter().any(|(d, kts)| *d == dir && *kts);
    for f in files.iter().filter(|f| *f == "lint.xml" || f.ends_with("/lint.xml")) {
        let dir = f.strip_suffix("lint.xml").unwrap_or("").trim_end_matches('/');
        let named_by = |kts: bool| module_scripts().find(|(s, text)| s.ends_with(".kts") == kts && text.contains("lintConfig") && names_file(text, f)).map(|(s, _)| s.to_string());
        let mut xml = LintXml { path: f.clone(), ..LintXml::default() };
        let root_read = dir.is_empty() && found.gradle && !modules.is_empty();
        if root_read && groovy.is_empty() {
            xml.read = Some("at the root, is read for every module".to_string());
        } else if !dir.is_empty() && kts_module(dir) && !in_logic(f) {
            xml.read = Some("in a module's directory, is read for that module".to_string());
        } else if let Some(script) = named_by(true) {
            xml.read = Some(format!("named as lintConfig by {script}, is read from there"));
        } else if let Some(script) = named_by(false) {
            xml.groovy = Some(format!("{script} names it as lintConfig, and greenlight does not read build.gradle (Groovy) scripts for lint's options"));
        } else if root_read {
            let scripts: Vec<&str> = groovy.iter().map(String::as_str).collect();
            xml.groovy = Some(format!("the modules whose scripts are Groovy ({}) do not read it, as greenlight does not read build.gradle for lint's options", list(&scripts)));
        } else if modules.iter().any(|(d, kts)| !kts && *d == dir) {
            xml.groovy = Some(format!("its module's script is {dir}/build.gradle (Groovy), which greenlight does not read for lint's options"));
        }
        found.lint_xmls.push(xml);
    }

    // ktlint: where a plugin that runs it is applied.
    let ktlint_accessors = accessors(KTLINT_IDS);
    let spotless_accessors = accessors(SPOTLESS_IDS);
    let mut everywhere: Option<String> = None;
    let mut some: Vec<String> = Vec::new();
    for (f, text) in module_scripts() {
        let ktlint = applies(text, KTLINT_IDS, &ktlint_accessors);
        let spotless = applies(text, SPOTLESS_IDS, &spotless_accessors).filter(|_| text.contains("ktlint("));
        let dir = script_dir(f);
        // At the root, `apply(plugin = …)` (in allprojects/subprojects) and spotless's targets
        // reach every module.
        if dir.is_empty() && (ktlint == Some(true) || spotless.is_some()) {
            everywhere.get_or_insert_with(|| format!("{f} applies it to every module"));
        } else if ktlint.is_some() || spotless.is_some() {
            some.push(if dir.is_empty() { ".".to_string() } else { dir.to_string() });
        }
    }
    let has_ktlint_props = |p: &Path| std::fs::read_to_string(p).is_ok_and(|t| t.lines().any(|l| l.trim_start().starts_with("ktlint_")));
    let ktlint_properties: Option<String> = files
        .iter()
        .filter(|f| *f == ".editorconfig" || f.ends_with("/.editorconfig"))
        .find(|f| has_ktlint_props(&root.join(f)))
        .cloned()
        .or_else(|| {
            // Composite subproject inside a monorepo: ktlint inherits `.editorconfig` up to the
            // enclosing git root (never walking outside the repository).
            if root.join(".git").exists() {
                return None;
            }
            let mut candidates: Vec<(String, std::path::PathBuf)> = Vec::new();
            let mut dir = root;
            let mut prefix = String::new();
            let mut found_git = false;
            for _ in 0..3 {
                let Some(parent) = dir.parent() else { break };
                prefix.push_str("../");
                candidates.push((format!("{prefix}.editorconfig"), parent.join(".editorconfig")));
                if parent.join(".git").exists() {
                    found_git = true;
                    break;
                }
                dir = parent;
            }
            if !found_git {
                return None;
            }
            candidates.into_iter().find(|(_, p)| p.is_file() && has_ktlint_props(p)).map(|(rel, _)| rel)
        });
    let unseen = catalogs
        .iter()
        .find(|c| c.plugins.iter().any(|p| KTLINT_IDS.contains(&p.id.as_str())) || c.libraries.iter().any(|l| l.group == "com.pinterest.ktlint" || l.name.contains("ktlint") || l.name.contains("kotlinter")))
        .map(|c| c.path.clone())
        .or_else(|| scripts.iter().find(|(f, text)| in_logic(f) && (text.contains("ktlint") || text.contains("kotlinter"))).map(|(f, _)| f.to_string()))
        .or_else(|| conventions.iter().find(|(_, text)| text.contains("ktlint") || text.contains("kotlinter")).map(|(f, _)| f.clone()));
    let all_modules = modules.iter().all(|(d, _)| some.iter().any(|s| s == if d.is_empty() { "." } else { d }));
    found.ktlint = if let Some(why) = everywhere {
        Ktlint::All(why)
    } else if !some.is_empty() && all_modules {
        Ktlint::All("every module's build script applies it".to_string())
    } else if !some.is_empty() {
        Ktlint::Some(some, "their build scripts apply a ktlint, kotlinter or spotless ktlint plugin".to_string())
    } else if let Some(f) = ktlint_properties {
        Ktlint::All(format!("{f} sets ktlint_* properties"))
    } else if let Some((_, f)) = found.baselines.iter().find(|(t, _)| *t == "ktlint") {
        Ktlint::All(format!("there is a ktlint baseline, {f}"))
    } else if let Some(at) = unseen {
        Ktlint::Unseen(at)
    } else {
        Ktlint::No
    };

    // minSdk.
    let mut constants: Vec<(String, u32)> = conventions.iter().flat_map(|(_, t)| typed::level_constants(t)).collect();
    for c in &catalogs {
        for e in &c.versions {
            if let Some(v) = e.version.named().and_then(|v| v.parse().ok()) {
                constants.push((format!("versions:{}", e.alias.replace(['-', '_', '.'], "").to_ascii_lowercase()), v));
            }
        }
    }
    let min_sdk_fun = conventions.iter().any(|(_, t)| t.contains("fun minSdk("));
    let mut sdks: Vec<(u32, String)> = Vec::new();
    for (f, text) in module_scripts() {
        let read = min_sdks_in_script(text, &catalogs);
        for v in &read {
            sdks.push((*v, f.to_string()));
        }
        // A module's own level named by the build logic (`minSdk = AndroidConfig.WEAR_MIN_SDK`), or
        // one not read at all: it is not the others'.
        if read.is_empty() {
            for g in typed::logic_min_sdks(text, &constants, min_sdk_fun) {
                match g {
                    Some(g) => sdks.push((g[0], f.to_string())),
                    None => found.min_sdk_unread.push(f.to_string()),
                }
            }
        }
    }
    for f in files.iter().filter(|f| f.ends_with("AndroidManifest.xml")) {
        if let Some(v) = std::fs::read_to_string(root.join(f)).ok().and_then(|t| manifest_min_sdk(&t)) {
            sdks.push((v, f.clone()));
        }
    }
    // Composite-level `minSdk` in root `settings.gradle(.kts)` (e.g. a settings plugin or
    // `extra["minSdk"] = 24`).
    let mut settings_sdks: Vec<(u32, String)> = Vec::new();
    for (f, text) in scripts.iter().filter(|(f, _)| *f == "settings.gradle.kts" || *f == "settings.gradle") {
        for v in min_sdks_in_script(text, &catalogs) {
            if (1..=99).contains(&v) {
                settings_sdks.push((v, f.to_string()));
            }
        }
    }
    let has_settings_sdk = !settings_sdks.is_empty();
    if sdks.is_empty() && has_settings_sdk {
        sdks.extend(settings_sdks);
    }
    // The build logic's: when no module states one, the level to write; when some do, levels too
    // (the modules whose scripts state none get the convention's).
    let mut groups: Vec<Option<Vec<u32>>> = Vec::new();
    let mut at: Vec<&str> = Vec::new();
    let mut logic_levels: Vec<(u32, String)> = Vec::new();
    for (f, text) in &conventions {
        let g = typed::logic_min_sdks(text, &constants, min_sdk_fun);
        if !g.is_empty() {
            at.push(f);
            for v in g.iter().flatten().map(|g| g[0]) {
                if !logic_levels.iter().any(|(l, x)| *l == v && x == f) {
                    logic_levels.push((v, f.clone()));
                }
            }
            groups.extend(g);
        }
    }
    if let Some(first) = groups.first() {
        let agree = first.is_some() && groups.iter().all(|g| g == first);
        let mut levels: Vec<u32> = groups.iter().flatten().flatten().copied().collect();
        levels.sort_unstable();
        levels.dedup();
        if !(has_settings_sdk && levels.is_empty()) {
            found.logic_min_sdks = Some((levels, at.join(", "), agree));
            if !sdks.is_empty() {
                sdks.extend(logic_levels);
            }
        }
    }
    // Last resort: a `*minSdk` version entry in a catalog when neither module scripts, manifests,
    // nor convention plugins state one directly.
    if sdks.is_empty() && found.logic_min_sdks.is_none() {
        for c in &catalogs {
            if let Some(e) = c.versions.iter().find(|e| e.alias.replace(['-', '_', '.'], "").to_ascii_lowercase().ends_with("minsdk")) {
                if let Some(v) = e.version.named().and_then(|v| v.parse().ok()) {
                    sdks.push((v, format!("{} ({})", c.path, e.alias)));
                }
            }
        }
    }
    // A module whose level is not read may differ from the logic's.
    if !found.min_sdk_unread.is_empty() {
        if let Some((_, f, agree)) = &mut found.logic_min_sdks {
            *agree = false;
            f.push_str(&format!(", {}", found.min_sdk_unread.join(", ")));
        }
    }
    found.min_sdks = sdks;

    // Per module: what the convention plugins it applies set (a minSdk, lint options), for
    // `[[lint.modules]]` where they differ from module to module.
    let mut by_convention: Vec<(Vec<String>, Option<u32>, crate::lintopts::LintOptions, &str)> = Vec::new();
    for (cf, ct) in &conventions {
        let groups = typed::logic_min_sdks(ct, &constants, min_sdk_fun);
        // One level, read on every line that sets it; a convention init is unsure of is left out.
        let min = match groups.first() {
            Some(Some(g)) if g.len() == 1 && groups.iter().all(|x| x.as_ref() == Some(g)) => Some(g[0]),
            Some(_) => continue,
            None => None,
        };
        let lint = if ct.as_bytes().windows(4).any(|w| w.eq_ignore_ascii_case(b"lint")) {
            crate::lintopts::read_convention_lint_options(ct.as_bytes(), cf, &conv_list_consts)
        } else {
            crate::lintopts::LintOptions::default()
        };
        if min.is_none() && lint.is_empty() {
            continue;
        }
        let mut ids: Vec<String> = Vec::new();
        let name = cf.rsplit('/').next().unwrap_or(cf);
        if let Some(stem) = name.strip_suffix(".gradle.kts").or_else(|| name.strip_suffix(".gradle")) {
            // A precompiled script plugin is named by its file, after its package if it has one.
            ids.push(stem.to_string());
            if let Some(pkg) = ct.lines().find_map(|l| l.trim().strip_prefix("package ")).map(str::trim) {
                ids.push(format!("{pkg}.{stem}"));
            }
        } else if let Some(cls) = [".kt", ".java", ".groovy"].iter().find_map(|e| name.strip_suffix(e)) {
            for (_, st) in build_texts.iter().filter(|(f, _)| plugin_self(f)) {
                for id in registered_plugin_ids(st, cls) {
                    let id = match id {
                        RegisteredId::Literal(id) => Some(id),
                        RegisteredId::Accessor(a) => catalogs.iter().find_map(|c| c.plugins.iter().find(|p| format!("{}.plugins.{}", c.name, p.alias.replace(['-', '_'], ".")) == a).map(|p| p.id.clone())),
                    };
                    if let Some(id) = id.filter(|id| !ids.contains(id)) {
                        ids.push(id);
                    }
                }
            }
        }
        if !ids.is_empty() {
            by_convention.push((ids, min, lint, cf.as_str()));
        }
    }
    if !by_convention.is_empty() {
        for (mf, mt) in module_scripts() {
            let applied: Vec<&(Vec<String>, Option<u32>, crate::lintopts::LintOptions, &str)> = by_convention
                .iter()
                .filter(|(ids, ..)| {
                    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                    applies(mt, &refs, &accessors(&refs)).is_some()
                })
                .collect();
            if applied.is_empty() {
                continue;
            }
            let mut levels: Vec<u32> = applied.iter().filter_map(|(_, m, _, _)| *m).collect();
            levels.sort_unstable();
            levels.dedup();
            let opts = applied.iter().fold(crate::lintopts::LintOptions::default(), |acc, (_, _, o, _)| acc.over(o));
            let from: Vec<String> = applied.iter().map(|(_, _, _, f)| f.to_string()).collect();
            // Two conventions that set different levels: which one wins is the order they are applied in.
            let min_sdk = (levels.len() == 1).then(|| levels[0]);
            if min_sdk.is_none() && opts.is_empty() {
                continue;
            }
            found.lint_modules.push(LintModuleFound { dir: script_dir(mf).to_string(), script: mf.to_string(), min_sdk, opts, from });
        }
        // One setting for every module is what `[lint]` says already.
        let first = found.lint_modules.first().map(|m| (m.min_sdk, m.opts.clone()));
        let module_count = module_scripts().filter(|(f, _)| !script_dir(f).is_empty()).count();
        if found.lint_modules.len() == module_count && found.lint_modules.iter().all(|m| Some((m.min_sdk, m.opts.clone())) == first) {
            found.lint_modules.clear();
        }
    }
    found
}

/// What the convention plugins a module applies set for lint (`init` writes a `[[lint.modules]]`).
#[derive(Debug, Default, PartialEq)]
pub struct LintModuleFound {
    /// The module's directory (`` for the root).
    pub dir: String,
    /// Its build script.
    pub script: String,
    pub min_sdk: Option<u32>,
    pub opts: crate::lintopts::LintOptions,
    /// The convention plugins it applies that say so.
    pub from: Vec<String>,
}

/// The directory of a script, relative to the root (`` for the root's).
fn script_dir(f: &str) -> &str {
    f.rsplit_once('/').map_or("", |(d, _)| d)
}

/// The repository's files, relative to `root`: not in hidden or build directories, and not below
/// a source set's own directory (`app/src/main/java/…`), where nothing `init` looks for is.
fn walk(dir: &Path, rel: &str, depth: usize, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let Ok(name) = e.file_name().into_string() else { continue };
        let Ok(ty) = e.file_type() else { continue };
        let child = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        if ty.is_dir() {
            // `app/src/main` is listed (its manifest), what is in its directories is not.
            if name.starts_with('.') || SKIP.contains(&name.as_str()) || depth >= 8 || rel.contains("/src/") || rel.starts_with("src/") {
                continue;
            }
            walk(&e.path(), &child, depth + 1, out);
        } else if ty.is_file() {
            out.push(child);
        }
    }
}

/// A script with its `//` line comments blanked (not inside strings).
fn strip_line_comments(text: &str) -> String {
    text.lines()
        .map(|l| {
            let mut quote = false;
            let b = l.as_bytes();
            for i in 0..b.len() {
                match b[i] {
                    b'"' => quote = !quote,
                    b'/' if !quote && b.get(i + 1) == Some(&b'/') => return &l[..i],
                    _ => {}
                }
            }
            l
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether a script names the file `rel` (by its last two path components, or its whole path).
fn names_file(text: &str, rel: &str) -> bool {
    let tail: Vec<&str> = rel.rsplit('/').take(2).collect();
    let tail = if tail.len() == 2 { format!("{}/{}", tail[1], tail[0]) } else { rel.to_string() };
    text.contains(&tail)
}

/// Whether a script applies one of the plugins `ids`, by its id (`id("…")`, `id '…'`,
/// `apply(plugin = "…")`, `apply plugin: '…'`) or a catalog accessor of it (`alias(libs.plugins.x)`),
/// other than with `apply false`: `Some(true)` when it does so with `apply(plugin …)`, as
/// `allprojects` and `subprojects` blocks do.
fn applies(text: &str, ids: &[&str], accessors: &[String]) -> Option<bool> {
    let mut found = None;
    let mut look = |needle: &str, by_alias: bool| {
        let mut from = 0;
        while let Some(at) = text[from..].find(needle) {
            let start = from + at;
            let end = start + needle.len();
            from = end;
            let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
            let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
            let (before, after) = (&text[line_start..start], &text[end..line_end]);
            if by_alias {
                // `alias(libs.plugins.x)` or Groovy's `alias libs.plugins.x`, not `libs.plugins.xy`.
                let next = after.chars().next();
                let by = before.trim_end();
                if !(by.ends_with("alias(") || by.ends_with("alias")) || next.is_some_and(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_') {
                    continue;
                }
            }
            if after.contains("apply false") || after.contains("apply(false)") {
                continue;
            }
            // Reacting to the plugin, not applying it: `pluginManager.withPlugin("dev.detekt") { … }`.
            let by = before.trim_end();
            if ["withPlugin(", "hasPlugin(", "findPlugin(", "withId(", "getPlugin("].iter().any(|w| by.ends_with(w)) {
                continue;
            }
            let by_apply = !by_alias && before.contains("plugin") && !before.contains("plugins");
            found = Some(found.unwrap_or(false) || by_apply);
        }
    };
    for id in ids {
        for quote in ['"', '\''] {
            look(&format!("{quote}{id}{quote}"), false);
        }
    }
    for a in accessors {
        look(a, true);
    }
    found
}

/// How a plugin build's script gives a registered plugin's id.
#[derive(Debug, PartialEq)]
enum RegisteredId {
    /// `id = "company.android.test"`
    Literal(String),
    /// `id = libs.plugins.company.android.test.get().pluginId`: the catalog accessor.
    Accessor(String),
}

/// The ids a plugin build's script registers the plugin class `class` under: of each
/// `{ id = …; implementationClass = "…" }` block (`register("x") { … }`, `create("x") { … }`,
/// Groovy's `x { … }`) whose implementation class is `class`, by its simple or qualified name.
fn registered_plugin_ids(text: &str, class: &str) -> Vec<RegisteredId> {
    let mut out = Vec::new();
    let b = text.as_bytes();
    for (at, _) in text.match_indices("implementationClass") {
        let line_end = text[at..].find('\n').map_or(text.len(), |i| at + i);
        let named = quoted(&text[at..line_end]).first().is_some_and(|q| *q == class || q.ends_with(&format!(".{class}")));
        if !named {
            continue;
        }
        // The block around it: back to its `{`, forward to its `}`.
        let (mut depth, mut open) = (0i32, None);
        for i in (0..at).rev() {
            match b[i] {
                b'}' => depth += 1,
                b'{' if depth == 0 => {
                    open = Some(i);
                    break;
                }
                b'{' => depth -= 1,
                _ => {}
            }
        }
        let Some(open) = open else { continue };
        let mut depth = 0i32;
        let mut close = text.len();
        for (i, c) in b.iter().enumerate().skip(open) {
            match c {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        for line in text[open + 1..close].split(['\n', ';']) {
            let t = line.trim();
            let Some(rest) = t.strip_prefix("id") else { continue };
            let rest = rest.trim_start();
            // `id = …`, or Groovy's `id '…'`; not `idea`, not `implementationClass`.
            let Some(value) = rest.strip_prefix('=').or_else(|| rest.starts_with(['"', '\'']).then_some(rest)) else { continue };
            let value = value.trim();
            if let Some(q) = quoted(value).first() {
                out.push(RegisteredId::Literal(q.to_string()));
            } else if let Some(a) = value.strip_suffix(".get().pluginId").or_else(|| value.strip_suffix(".get().getPluginId()")) {
                out.push(RegisteredId::Accessor(a.to_string()));
            }
        }
    }
    out
}

/// Whether a script applies a plugin by its class (`apply<DetektPlugin>()`,
/// `pluginManager.apply(DetektPlugin::class.java)`, Groovy's `apply plugin: DetektPlugin`), not
/// imports it.
fn applies_class(text: &str, class: &str) -> bool {
    text.lines().any(|line| {
        line.match_indices(class).any(|(at, _)| {
            let before = &line[..at];
            let after = line[at + class.len()..].chars().next();
            !after.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') && before.contains("apply") && !line.trim_start().starts_with("import ")
        })
    })
}

/// The detekt configuration files a convention plugin names from the root
/// (`config.setFrom("$rootDir/config/detekt.yml")`,
/// `config.from(isolated.rootProject.projectDirectory.file("tools/detekt/detekt.yml"))`): its other
/// paths are each module's own.
fn rooted_detekt_configs(text: &str, root: &Path) -> Vec<String> {
    detekt_configs_named(text, "", root, true)
}

/// The detekt configuration files a script passes to detekt (`config.setFrom(files("…"))`,
/// `config.from(…)`, `config = files("…")`, Groovy's `config files("…")`), that are there: relative
/// to the root, in the script's order. `$rootDir` and `rootProject.file(…)` are the root's; any
/// other relative path is the script's directory's (`dir`), as Gradle's `files` takes it.
fn named_detekt_configs(text: &str, dir: &str, root: &Path) -> Vec<String> {
    detekt_configs_named(text, dir, root, false)
}

/// [`named_detekt_configs`], of the statements that name the root only when `rooted_only`.
fn detekt_configs_named(text: &str, dir: &str, root: &Path, rooted_only: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("config") {
        let start = from + at;
        let end = start + "config".len();
        from = end;
        let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        if word(text[..start].chars().next_back()) || word(text[end..].chars().next()) {
            continue;
        }
        let rest = text[end..].trim_start_matches([' ', '\t']);
        let call = [".setFrom(", ".from(", ".set(", "files(", "file(", "rootProject.file"].iter().any(|p| rest.starts_with(p)) || rest.strip_prefix('=').is_some_and(|r| !r.starts_with('='));
        if !call {
            continue;
        }
        // The statement: to the end of its line, or of its parentheses when they run on.
        let mut depth = 0i32;
        let mut stmt_end = rest.len();
        for (i, c) in rest.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                '\n' if depth <= 0 => {
                    stmt_end = i;
                    break;
                }
                _ => {}
            }
        }
        let stmt = &rest[..stmt_end];
        if rooted_only && !["rootDir", "rootProject", "rootDirectory"].iter().any(|r| stmt.contains(r)) {
            continue;
        }
        let parent_call = [
            "rootDir.parent",
            "rootDir.parentFile",
            "rootProject.rootDir.parent",
            "rootProject.projectDir.parent",
            "project.rootDir.parent",
            "settingsDir.parent",
            "settingsDir.parentFile",
        ]
        .iter()
        .any(|p| stmt.contains(p));
        let by_call = stmt.contains("rootDir") || stmt.contains("rootProject") || stmt.contains("rootDirectory");
        let rooted = by_call;
        for s in quoted(stmt) {
            if !(s.ends_with(".yml") || s.ends_with(".yaml")) {
                continue;
            }
            if rooted_only && !(s.contains("rootDir") || s.contains("rootProject") || by_call && !s.contains('$')) {
                continue;
            }
            let (eff_dir, eff_rooted) = if parent_call && !s.contains('$') { ("..", false) } else { (dir, rooted) };
            if let Some(rel) = resolve_script_path(s, eff_dir, eff_rooted).filter(|rel| root.join(rel).is_file()) {
                if !out.contains(&rel) {
                    out.push(rel);
                }
            }
        }
    }
    out
}

/// Extract detekt YAML configs referenced via `rootDir.resolve("...")`, `rootDir.parentFile.resolve("...")`,
/// `File(rootDir.parent, "...")`, or `rootProject.file("...")` anywhere in a convention plugin (e.g.
/// stored in a helper `val` before `config.setFrom(cfg)`). Only paths whose file name contains
/// `detekt` and exist on disk relative to `root` are kept.
fn resolved_detekt_configs_in_text(text: &str, root: &Path) -> Vec<String> {
    let word_count = |ident: &str| -> usize {
        let b = text.as_bytes();
        text.match_indices(ident)
            .filter(|&(i, _)| {
                let before = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
                let after = b.get(i + ident.len()).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
                !before && !after
            })
            .count()
    };
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if !["rootDir", "rootProject", "rootDirectory"].iter().any(|n| line.contains(n)) {
            continue;
        }
        if !(line.contains(".resolve(") || line.contains("File(") || line.contains(".file(") || line.contains("files(")) {
            continue;
        }
        // If this line declares a `val foo = rootDir.resolve(...)` helper whose only consumer was
        // in another composite's pruned branch, skip it so another composite's config does not leak.
        let trimmed = line.trim().trim_start_matches("private ").trim_start_matches("internal ").trim_start_matches("public ");
        if let Some(rest) = trimmed.strip_prefix("val ") {
            let ident: String = rest.trim_start().chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if !ident.is_empty() && word_count(&ident) < 2 {
                continue;
            }
        }
        let parent_call = [
            "rootDir.parent",
            "rootDir.parentFile",
            "rootProject.rootDir.parent",
            "rootProject.projectDir.parent",
            "project.rootDir.parent",
        ]
        .iter()
        .any(|p| line.contains(p));
        for s in quoted(line) {
            if !(s.ends_with(".yml") || s.ends_with(".yaml")) {
                continue;
            }
            let fname = s.rsplit('/').next().unwrap_or(s).to_ascii_lowercase();
            if !fname.contains("detekt") {
                continue;
            }
            let (eff_dir, eff_rooted) = if parent_call && !s.contains('$') { ("..", false) } else { ("", true) };
            if let Some(rel) = resolve_script_path(s, eff_dir, eff_rooted).filter(|rel| root.join(rel).is_file()) {
                if !out.contains(&rel) {
                    out.push(rel);
                }
            }
        }
    }
    out
}

/// Extract relative paths from `includeBuild(...)` statements in `settings.gradle(.kts)`, supporting
/// string literals (`"../build-logic"`), Gradle path interpolations (`"${rootDir.parent}/build-logic"`,
/// `"$rootDir/../build-logic"`), and `File`/`resolve` expressions (`rootDir.resolve("../build-logic")`,
/// `rootDir.parentFile.resolve("build-logic")`, `File(rootDir.parent, "build-logic")`).
fn include_build_paths(text: &str, base: &str) -> Vec<String> {
    let mut out = Vec::new();
    let b = text.as_bytes();
    for (at, _) in text.match_indices("includeBuild") {
        let end = at + "includeBuild".len();
        if (at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_'))
            || b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        {
            continue;
        }
        let rest = text[end..].trim_start_matches([' ', '\t']);
        let arg_expr = if rest.starts_with('(') {
            let mut depth = 0i32;
            let mut close = rest.len();
            for (i, c) in rest.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            close = i + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            &rest[..close]
        } else {
            rest.lines().next().unwrap_or("")
        };
        let parent_call = [
            "rootDir.parent",
            "rootDir.parentFile",
            "settingsDir.parent",
            "settingsDir.parentFile",
            "rootProject.projectDir.parent",
            "rootProject.rootDir.parent",
        ]
        .iter()
        .any(|p| arg_expr.contains(p));
        let rooted_call = arg_expr.contains("rootDir") || arg_expr.contains("settingsDir") || arg_expr.contains("rootProject");
        let Some(s) = quoted(arg_expr).into_iter().next() else { continue };
        let (eff_dir, eff_rooted) = if parent_call && !s.contains('$') { ("..", false) } else { (base, rooted_call) };
        if let Some(rel) = resolve_script_path(s, eff_dir, eff_rooted) {
            let rel = rel.trim_end_matches('/').to_string();
            if !rel.is_empty() && !out.contains(&rel) {
                out.push(rel);
            }
        }
    }
    out
}

/// The strings in `"…"` or `'…'` in `text`.
/// What a script applies: its `plugins { }` blocks and its `apply(plugin = …)`,
/// `pluginManager.apply(…)` and Groovy `apply plugin:` lines, not what it depends on.
fn applied_plugins(text: &str) -> String {
    let mut out = String::new();
    for (at, _) in text.match_indices("plugins") {
        let b = text.as_bytes();
        if at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_' || b[at - 1] == b'.') {
            continue;
        }
        // The script's own block, not `gradlePlugin { plugins { register(…) } }`'s.
        let depth = text[..at].bytes().fold(0i32, |d, c| d + i32::from(c == b'{') - i32::from(c == b'}'));
        if depth != 0 {
            continue;
        }
        let rest = text[at + "plugins".len()..].trim_start();
        if rest.starts_with('{') {
            let mut depth = 0usize;
            for (i, c) in rest.char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            out.push_str(&rest[..=i]);
                            out.push('\n');
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("apply(") || t.starts_with("apply plugin") || t.starts_with("apply from") || t.starts_with("apply<") || line.contains("pluginManager.apply") || line.contains("plugins.apply") {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// `"a", "b"`: a TOML list's items.
fn quoted_list(items: &[String]) -> String {
    items.iter().map(|i| format!("\"{i}\"")).collect::<Vec<_>>().join(", ")
}

fn quoted(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find(['"', '\'']) {
        let q = rest[open..].chars().next().expect("found");
        let after = &rest[open + 1..];
        let Some(close) = after.find(q) else { break };
        out.push(&after[..close]);
        rest = &after[close + 1..];
    }
    out
}

/// A path a script gives (`"$rootDir/config/detekt.yml"`, `"${rootDir.parent}/detekt.yml"`,
/// `"../config/detekt.yml"`), relative to the root, with `/`; `None` when it is not one `init`
/// can follow (another variable, or an absolute path).
fn resolve_script_path(s: &str, dir: &str, rooted: bool) -> Option<String> {
    let (base, rest) = if let Some(r) = [
        "${rootDir.parentFile}",
        "${rootDir.parent}",
        "${rootProject.rootDir.parentFile}",
        "${rootProject.rootDir.parent}",
        "${rootProject.projectDir.parentFile}",
        "${rootProject.projectDir.parent}",
        "${project.rootDir.parentFile}",
        "${project.rootDir.parent}",
        "${settingsDir.parentFile}",
        "${settingsDir.parent}",
    ]
    .iter()
    .find_map(|p| s.strip_prefix(p))
    {
        ("..", r)
    } else if let Some(r) = [
        "$rootDir",
        "${rootDir}",
        "${rootProject.rootDir}",
        "${rootProject.projectDir}",
        "${project.rootDir}",
        "$settingsDir",
        "${settingsDir}",
    ]
    .iter()
    .find_map(|p| s.strip_prefix(p))
    {
        ("", r)
    } else if let Some(r) = ["$projectDir", "${projectDir}", "${project.projectDir}"].iter().find_map(|p| s.strip_prefix(p)) {
        (dir, r)
    } else {
        (if rooted { "" } else { dir }, s)
    };
    // Another variable, or an absolute path (outside the root, as far as `init` can tell).
    if rest.contains('$') || s.starts_with(['/', '\\']) || s.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for p in rest.split(['/', '\\']) {
        match p {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|&x| x != "..") {
                    parts.pop();
                } else {
                    parts.push("..");
                }
            }
            p => parts.push(p),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// The words after `key` in `text`, at each place `key` stands as a whole word: what follows
/// (` = 24`, `(24)`, ` 24`, `.set(24)`, `.convention(24)`) with the punctuation skipped.
fn values_of<'t>(text: &'t str, key: &str) -> Vec<&'t str> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(key) {
        let start = from + at;
        let end = start + key.len();
        from = end;
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        if word(before) || word(after) {
            continue;
        }
        let rest = text[end..].trim_start_matches([' ', '\t']);
        let rest = rest.strip_prefix("\"]").or_else(|| rest.strip_prefix("']")).map(|r| r.trim_start_matches([' ', '\t'])).unwrap_or(rest);
        let rest = rest.strip_prefix(".set").or_else(|| rest.strip_prefix(".convention")).unwrap_or(rest);
        let rest = rest.trim_start_matches([' ', '\t', '\r', '\n', '=', '(']);
        let rest = rest
            .strip_prefix("value")
            .and_then(|r| r.trim_start_matches([' ', '\t']).strip_prefix('='))
            .map(|r| r.trim_start_matches([' ', '\t', '\r', '\n']))
            .unwrap_or(rest);
        let len = rest.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '(' | ')' | '"'))).unwrap_or(rest.len());
        out.push(rest[..len].trim_end_matches(')').trim_matches('"'));
    }
    out
}

/// Load additional version catalogs referenced from `settings.gradle(.kts)` (`from(files("../gradle/libs.versions.toml"))`),
/// the enclosing monorepo `.git` root's `gradle/*.versions.toml`, or external `includeBuild`
/// `gradle/*.versions.toml` directories.
fn load_extra_catalogs(
    root: &Path,
    scripts: &[(&String, String)],
    ext_logic: &[(String, std::path::PathBuf)],
    catalogs: &mut Vec<crate::catalog::Catalog>,
) {
    let mut push_catalog = |rel: String, abs: &Path, custom_name: Option<String>| {
        if !abs.is_file() || catalogs.iter().any(|c| c.path == rel) {
            return;
        }
        let Ok(text) = std::fs::read_to_string(abs) else { return };
        let file_name = abs.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let name = custom_name.unwrap_or_else(|| file_name.trim_end_matches(".versions.toml").to_string());
        if name.is_empty() {
            return;
        }
        let mut c = crate::catalog::Catalog::parse(&text);
        c.name = name;
        c.path = rel;
        catalogs.push(c);
    };

    // 1. Explicit `versionCatalogs { create("name") { from(files("...")) } }` in settings scripts.
    for (f, text) in scripts.iter().filter(|(f, _)| f.ends_with("settings.gradle.kts") || f.ends_with("settings.gradle")) {
        let base = script_dir(f);
        let mut from = 0;
        while let Some(at) = text[from..].find("from(") {
            let start = from + at;
            from = start + 5;
            let rest = &text[start + 5..];
            let mut depth = 1i32;
            let mut end = rest.len();
            for (i, c) in rest.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = i;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let args = &rest[..end];
            if !args.contains(".versions.toml") {
                continue;
            }
            // Look backwards briefly for `create("libs")` / `maybeCreate("libs")`.
            let before = &text[start.saturating_sub(160)..start];
            let custom_name = before
                .rfind("create(")
                .or_else(|| before.rfind("Create("))
                .and_then(|i| quoted(&before[i..]).into_iter().next())
                .map(str::to_string);
            let parent_call = args.contains("rootDir.parent") || args.contains("settingsDir.parent");
            for s in quoted(args) {
                if !s.ends_with(".versions.toml") {
                    continue;
                }
                let (eff_dir, eff_rooted) = if parent_call && !s.contains('$') { ("..", false) } else { (base, false) };
                if let Some(rel) = resolve_script_path(s, eff_dir, eff_rooted) {
                    let abs = root.join(&rel);
                    push_catalog(rel, &abs, custom_name.clone());
                }
            }
        }
    }

    // 2. Enclosing monorepo git root's `gradle/*.versions.toml` (at most 3 levels up, never outside git).
    if !root.join(".git").exists() {
        let mut dir = root;
        let mut prefix = String::new();
        let mut candidates: Vec<(String, std::path::PathBuf)> = Vec::new();
        let mut found_git = false;
        for _ in 0..3 {
            let Some(parent) = dir.parent() else { break };
            prefix.push_str("../");
            candidates.push((prefix.clone(), parent.to_path_buf()));
            if parent.join(".git").exists() {
                found_git = true;
                break;
            }
            dir = parent;
        }
        if found_git {
            for (up, pdir) in candidates {
                let gdir = pdir.join("gradle");
                let Ok(entries) = std::fs::read_dir(&gdir) else { continue };
                let mut names: Vec<String> = entries
                    .flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|n| n.ends_with(".versions.toml"))
                    .collect();
                names.sort();
                for name in names {
                    let rel = format!("{up}gradle/{name}");
                    push_catalog(rel, &gdir.join(&name), None);
                }
            }
        }
    }

    // 3. External convention builds' own `gradle/*.versions.toml`.
    for (prefix, abs_dir) in ext_logic {
        let gdir = abs_dir.join("gradle");
        let Ok(entries) = std::fs::read_dir(&gdir) else { continue };
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.ends_with(".versions.toml"))
            .collect();
        names.sort();
        for name in names {
            let rel = format!("{prefix}/gradle/{name}");
            push_catalog(rel, &gdir.join(&name), None);
        }
    }
}

/// The `minSdk` levels a build script states: numbers, or a version catalog's entry.
fn min_sdks_in_script(text: &str, catalogs: &[crate::catalog::Catalog]) -> Vec<u32> {
    let mut out = Vec::new();
    for key in ["minSdk", "minSdkVersion"] {
        for v in values_of(text, key) {
            if let Ok(n) = v.parse() {
                out.push(n);
            } else if let Some(n) = catalog_number(v, catalogs) {
                out.push(n);
            }
        }
    }
    out
}

/// `libs.versions.min.sdk.get().toInt()`: the number the catalog `libs` gives `min-sdk`.
fn catalog_number(expr: &str, catalogs: &[crate::catalog::Catalog]) -> Option<u32> {
    let (name, rest) = expr.split_once(".versions.")?;
    let alias = rest.split(".get(").next()?;
    let c = catalogs.iter().find(|c| c.name == name)?;
    c.version(alias)?.version.named()?.parse().ok()
}

/// `<uses-sdk android:minSdkVersion="21">` in a manifest.
fn manifest_min_sdk(text: &str) -> Option<u32> {
    let at = text.find("<uses-sdk")?;
    let tag = &text[at..at + text[at..].find('>')?];
    let v = tag.split("android:minSdkVersion").nth(1)?;
    v.trim_start().strip_prefix('=')?.trim_start().trim_matches(|c| c == '"' || c == '\'').split(['"', '\'']).next()?.trim().parse().ok()
}

/// `buildUponDefaultConfig = true` (or `.set(false)`, or Groovy's `buildUponDefaultConfig true`).
fn build_upon_default(text: &str) -> Option<bool> {
    values_of(text, "buildUponDefaultConfig").into_iter().find_map(|v| match v {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    })
}

/// [`build_upon_default`] over `text` excluding any `detektBuildScripts` task blocks, so a
/// standalone kts task's `buildUponDefaultConfig = false` never overrides the main detekt config.
fn build_upon_default_main(text: &str) -> Option<bool> {
    let tasks = typed::detekt_build_script_tasks(text);
    if tasks.is_empty() {
        return build_upon_default(text);
    }
    let mut masked = text.as_bytes().to_vec();
    for t in tasks {
        let end = t.end.min(masked.len());
        for b in &mut masked[t.start..end] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    }
    let cleaned = std::str::from_utf8(&masked).unwrap_or(text);
    build_upon_default(cleaned)
}

/// The detekt release the build uses: the version catalog's detekt plugin, detekt library
/// (`dev.detekt:detekt-gradle-plugin`), or `detekt` version entry, else a plugin applied with
/// `version "…"` or a detekt Maven coordinate in a build script.
fn detekt_version(catalogs: &[crate::catalog::Catalog], build_texts: &[(String, String)]) -> Option<(String, String)> {
    for c in catalogs {
        let plugin = c.plugins.iter().find(|p| DETEKT_IDS.contains(&p.id.as_str())).and_then(|p| c.resolve(p.version.as_ref()?)?.named());
        let lib = c
            .libraries
            .iter()
            .find(|l| DETEKT_IDS.contains(&l.group.as_str()) && (l.name == "detekt-gradle-plugin" || l.name.starts_with("detekt")))
            .and_then(|l| c.resolve(l.version.as_ref()?)?.named());
        let ver = ["detekt", "detekt-plugin", "detektPlugin", "detektVersion"]
            .iter()
            .find_map(|k| c.version(k).and_then(|e| e.version.named()));
        if let Some(v) = plugin.or(lib).or(ver) {
            return Some((v.to_string(), c.path.clone()));
        }
    }
    for (f, text) in build_texts {
        for id in DETEKT_IDS {
            for quote in ['"', '\''] {
                let applied = format!("{quote}{id}{quote}");
                if let Some(at) = text.find(&applied) {
                    let rest = text[at + applied.len()..].trim_start_matches(')').trim_start();
                    if let Some(v) = rest.strip_prefix("version").map(|r| r.trim_start().trim_start_matches('(').trim_start()) {
                        if let Some(v) = v.strip_prefix(['"', '\'']).and_then(|v| v.split(['"', '\'']).next()) {
                            return Some((v.to_string(), f.to_string()));
                        }
                    }
                }
                // Maven coordinate in convention build script: `"dev.detekt:detekt-gradle-plugin:2.0.0-alpha.5"`
                let coord = format!("{quote}{id}:detekt-gradle-plugin:");
                if let Some(at) = text.find(&coord) {
                    let rest = &text[at + coord.len()..];
                    if let Some(v) = rest.split(quote).next().filter(|v| !v.is_empty() && !v.contains('$')) {
                        return Some((v.to_string(), f.to_string()));
                    }
                }
            }
        }
    }
    None
}

/// The compose-rules detekt plugin release the build adds: the version catalog's
/// `io.nlopez.compose.rules:detekt` library, else that Maven coordinate in a build script
/// (`detektPlugins("io.nlopez.compose.rules:detekt:0.6.2")`).
fn compose_rules_version(catalogs: &[crate::catalog::Catalog], build_texts: &[(String, String)]) -> Option<(String, String)> {
    const GROUP: &str = "io.nlopez.compose.rules";
    for c in catalogs {
        if let Some(v) = c.libraries.iter().find(|l| l.group == GROUP && l.name == "detekt").and_then(|l| c.resolve(l.version.as_ref()?)?.named()) {
            return Some((v.to_string(), c.path.clone()));
        }
    }
    for (f, text) in build_texts {
        for quote in ['"', '\''] {
            let coord = format!("{quote}{GROUP}:detekt:");
            if let Some(at) = text.find(&coord) {
                if let Some(v) = text[at + coord.len()..].split(quote).next().filter(|v| !v.is_empty() && !v.contains('$')) {
                    return Some((v.to_string(), f.to_string()));
                }
            }
        }
    }
    None
}

/// Whose baseline a file is, by its root element: detekt's `<SmellBaseline>`, lint's `<issues>`,
/// ktlint's `<baseline>`.
fn baseline_kind(path: &Path) -> Option<&'static str> {
    let head = head_of(path)?;
    [("<SmellBaseline", "detekt"), ("<issues", "lint"), ("<baseline", "ktlint")].into_iter().find(|(tag, _)| head.contains(tag)).map(|(_, tool)| tool)
}

/// Whether a file is a baseline `greenlight baseline` wrote (its first line).
fn is_greenlight_baseline(path: &Path) -> bool {
    head_of(path).is_some_and(|h| h.starts_with(crate::baseline::HEADER))
}

fn head_of(path: &Path) -> Option<String> {
    let mut head = vec![0u8; 1024];
    let n = std::fs::File::open(path).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).ok()?;
    Some(String::from_utf8_lossy(&head[..n]).into_owned())
}

/// The `minSdk` to write: the one level every place states, if they agree.
pub fn min_sdk(found: &Found) -> Option<u32> {
    if found.logic_min_sdks.as_ref().is_some_and(|(_, _, agree)| !agree) || !found.min_sdk_unread.is_empty() {
        return None;
    }
    let first = found.min_sdks.first()?.0;
    found.min_sdks.iter().all(|(v, _)| *v == first).then_some(first)
}

/// The `baseline` key of a `greenlight.toml`'s text (before any table), as written.
fn baseline_key(toml: &str) -> Option<String> {
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            break;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        if key.trim() == "baseline" {
            let v = value.trim();
            let v = v.split_once(" #").map_or(v, |(v, _)| v).trim();
            return Some(v.trim_matches('"').to_string()).filter(|v| !v.is_empty());
        }
    }
    None
}

/// The `greenlight.toml` text for what was found, with a comment on each choice.
pub fn render(found: &Found) -> String {
    let mut s = String::new();
    s.push_str(
        "# greenlight.toml, written by `greenlight init` from what this repository already has. Every key
# is described in greenlight's README; the command-line options of `greenlight check --help` override
# them for one run.

# Which files are checked, relative to this directory. By default every Kotlin, XML and Gradle file
# (build output and hidden directories are skipped). To narrow it, name directories rather than file
# types, so that lint still sees resources, manifests and build scripts:
# include = [\"*/src/**\"]
# exclude = [\"**/generated/**\"]

# greenlight's own baseline: the findings it holds are not reported again. `greenlight baseline`
# writes it (see below for taking over detekt's, lint's and ktlint's).
",
    );
    if !found.unchecked_logic.is_empty() {
        let dirs: Vec<&str> = found.unchecked_logic.iter().map(String::as_str).collect();
        let globs: Vec<String> = found.unchecked_logic.iter().map(|d| format!("{d}/**")).collect();
        s.push_str(&format!(
            "# {} holds the build's own logic (convention plugins), whose build runs none of detekt, lint\n# and ktlint: not checked.\nexclude = [{}]\n\n",
            list(&dirs),
            globs.iter().map(|g| format!("\"{g}\"")).collect::<Vec<_>>().join(", ")
        ));
    }
    match &found.greenlight_baseline {
        Some(f) => s.push_str(&format!("# Found {f}, a greenlight baseline.\nbaseline = \"{f}\"\n")),
        None => s.push_str("baseline = \"greenlight-baseline.txt\"\n"),
    }

    s.push_str("\n[detekt]\n");
    let toml_list = |files: &[String]| {
        if files.len() == 1 {
            format!("\"{}\"", files[0])
        } else {
            format!("[{}]", files.iter().map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join(", "))
        }
    };
    let set_configs: Vec<&String> = found.detekt_sets.iter().flat_map(|set| set.config.iter()).collect();
    let others: Vec<&String> = match &found.detekt_named {
        Some((named, script)) => {
            let what = if named.len() == 1 { "it" } else { "them, in order (later files win)" };
            s.push_str(&format!("# {script} passes {} to detekt: detekt's rules read their settings from {what}, unchanged.\nconfig = {}\n", list(&named.iter().map(String::as_str).collect::<Vec<_>>()), toml_list(named)));
            found.detekt_configs.iter().filter(|f| !named.contains(f) && !set_configs.contains(f)).collect()
        }
        None => match found.detekt_configs.split_first() {
            Some((first, rest)) => {
                s.push_str(&format!("# Found {first}: detekt's rules read their settings from it, unchanged.\nconfig = \"{first}\"\n"));
                rest.iter().filter(|f| !set_configs.contains(f)).collect()
            }
            None => {
                s.push_str("# No detekt configuration found: detekt's rules run with detekt's defaults. To use one:\n# config = \"config/detekt/detekt.yml\"\n");
                Vec::new()
            }
        },
    };
    if let Some(next) = others.first() {
        let first = found.detekt_configs.first().expect("others come after a first");
        s.push_str(&format!(
            "# Also found: {}. If your build passes several files to one detekt run, list them in order\n# (later files win): config = [\"{first}\", \"{next}\"]. If it runs detekt again over other files with\n# one of them, give that run a [[detekt.sets]] table (README: \"A separate detekt configuration\").\n",
            others.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(", "),
        ));
    }
    match &found.build_upon_default {
        Some((b, f)) => s.push_str(&format!(
            "# {f} sets buildUponDefaultConfig = {b}:\n# {}.\nbuild-upon-default-config = {b}\n",
            if *b { "rules on by default stay on unless the configuration turns them off" } else { "only the rules the configuration turns on are on" }
        )),
        None if !found.detekt_configs.is_empty() => s.push_str(
            "# No build script sets buildUponDefaultConfig, so detekt runs with its default, false: only the\n# rules the configuration turns on are on. (greenlight's own default is true; if a convention plugin\n# sets buildUponDefaultConfig = true, write true here.)\nbuild-upon-default-config = false\n",
        ),
        None => s.push_str("# detekt's buildUponDefaultConfig, if your build sets it (greenlight's default is true: rules on by\n# default stay on unless the configuration turns them off):\n# build-upon-default-config = false\n"),
    }
    let supported: Vec<&str> = crate::rules::detekt_versions::DetektVersion::ALL.iter().map(|v| v.name()).collect();
    match &found.detekt_version {
        Some((v, f)) if crate::rules::detekt_versions::DetektVersion::parse(v).is_some() => {
            let dv = crate::rules::detekt_versions::DetektVersion::parse(v).unwrap();
            s.push_str(&format!("# The build uses detekt {v} ({f}):\n# that release's rule sets and default-active rules.\nconfig-version = \"{}\"\n", dv.name()));
        }
        Some((v, f)) => s.push_str(&format!(
            "# The build uses detekt {v} ({f}). greenlight follows detekt {}; it also reads configurations\n# written for {}. `check` warns about each rule the configuration places in a rule set it is not in.\n",
            crate::rules::detekt_versions::DetektVersion::default().name(),
            supported.join(", ")
        )),
        None => {}
    }
    if let Some((v, f)) = &found.compose_rules_version {
        match crate::config::ComposeRulesVersion::parse(v) {
            Some(_) => s.push_str(&format!("# The build adds compose-rules {v} to detekt ({f}): the Compose rules behave as that\n# release's.\ncompose-rules-version = \"{v}\"\n")),
            None => s.push_str(&format!(
                "# The build adds compose-rules {v} to detekt ({f}), a version init does not read; if it is\n# not the newest, say which:\n# compose-rules-version = \"0.6.2\"\n"
            )),
        }
    }
    if let Some(f) = &found.detekt_plugin {
        s.push_str(&format!(
            "# {f} applies detekt's Gradle plugin, which checks the modules' source sets (src/), not their\n# build scripts:\ninclude = [\"**/src/**\"]\n"
        ));
    }
    s.push_str(&found.detekt_excludes.render("detekt"));
    match &found.detekt_typed {
        Some((what, f)) => s.push_str(&format!(
            "# {f} {what}, which runs detekt with type resolution: the rules that need it run\n# here too, with the library types of .greenlight/model (see [types]).\n"
        )),
        None if uses_detekt(found) => s.push_str(
            "# Nothing here runs detekt with type resolution (a compilation's or a variant's task, such as\n# detektMain, detektDebug or detektMainJvm, or a Detekt task given a classpath): `./gradlew detekt`\n# runs without it, which skips every rule detekt marks as needing it, and so does this. If your CI\n# runs one of those tasks, delete this line.\ntype-resolution = \"off\"\n",
        ),
        None => {}
    }
    s.push_str(&rule_sources::render(&found.rule_sources, &found.rule_sources_unresolved, &found.rule_source_helpers));
    for set in &found.detekt_sets {
        s.push_str(&format!(
            "\n# {} configures `{}` for Gradle Kotlin build scripts:\n[[detekt.sets]]\ninclude = [{}]\nconfig = {}\n",
            set.source,
            set.name,
            quoted_list(&set.include),
            toml_list(&set.config),
        ));
        if let Some(b) = set.build_upon_default {
            s.push_str(&format!("build-upon-default-config = {b}\n"));
        }
    }

    s.push_str("\n[lint]\n");
    let mut wrote_config = false;
    for x in &found.lint_xmls {
        let f = &x.path;
        match &x.read {
            Some(why) => s.push_str(&format!("# Found {f}, which, {why}: no key needed.\n")),
            None if !wrote_config => {
                match &x.groovy {
                    Some(why) => s.push_str(&format!("# Found {f}, which greenlight would not read without a key:\n# {why}.\n# So it is named here: its severities and ignored paths apply to every module, as with lintConfig.\n")),
                    None => s.push_str(&format!("# Found {f}: its severities and ignored paths apply to every module, as with\n# lintConfig.\n")),
                }
                s.push_str(&format!("config = \"{f}\"\n"));
                wrote_config = true;
            }
            None => s.push_str(&format!("# Also found {f}; only one `config` is read for every module.\n")),
        }
    }
    if found.lint_xmls.is_empty() {
        s.push_str("# No lint.xml found. A lint.xml in the directory of a module with a build.gradle.kts is read\n# without a key; one elsewhere:\n# config = \"tools/lint/lint.xml\"\n");
    }
    match (min_sdk(found), found.min_sdks.is_empty()) {
        (Some(v), _) => {
            let at: Vec<&str> = found.min_sdks.iter().map(|(_, f)| f.as_str()).collect();
            s.push_str(&format!("# minSdk {v}, from {}: the API level lint's checks compare with.\nmin-sdk = {v}\n", list(&at)));
        }
        (None, false) => {
            s.push_str("# The modules state different minSdk levels:\n");
            for (n, f) in &found.min_sdks {
                s.push_str(&format!("#   {n}  {f}\n"));
            }
            if let Some((_, f, false)) = &found.logic_min_sdks {
                s.push_str(&format!("#   and the build logic sets it in ways init does not read all of ({f})\n"));
            }
            if !found.min_sdk_unread.is_empty() {
                s.push_str(&format!("#   and {} set it in ways init does not read\n", found.min_sdk_unread.join(", ")));
            }
            let low = found.min_sdks.iter().map(|(v, _)| *v).min().expect("not empty");
            s.push_str(&format!(
                "# lint checks each module with its own, which greenlight reads from the module's build.gradle.kts\n# (or .greenlight/model). A min-sdk here would apply to every module whose own it cannot read, and\n# no one level is right for all of them (a higher one reports SDK_INT checks a lower module needs as\n# obsolete), so none is written: for those modules it is unknown. To set one anyway:\n# min-sdk = {low}\n"
            ));
        }
        (None, true) => match &found.logic_min_sdks {
            Some((levels, f, true)) => {
                let all: Vec<String> = levels.iter().map(u32::to_string).collect();
                let which = if levels.len() == 1 { String::new() } else { format!(", choosing among {} (a build option; the lowest is the default build's in most builds)", all.join(", ")) };
                s.push_str(&format!(
                    "# No module's build script or manifest states minSdk; the build logic sets it ({f}{which}):\nmin-sdk = {}\n",
                    levels[0]
                ));
            }
            Some((levels, f, false)) if levels.is_empty() => s.push_str(&format!(
                "# No module's build script or manifest states minSdk; the build logic sets it ({f}) in a way init\n# does not read. lint's checks that depend on it need it:\n# min-sdk = 24\n"
            )),
            Some((levels, f, false)) => {
                let all: Vec<String> = levels.iter().map(u32::to_string).collect();
                s.push_str(&format!(
                    "# No module's build script or manifest states minSdk; the build logic sets different levels for\n# different modules ({f}: {}). One level here would apply to every module, so none is written.\n# To set one anyway:\n# min-sdk = {}\n",
                    all.join(", "),
                    levels[0]
                ));
            }
            None if !found.min_sdk_unread.is_empty() => s.push_str(&format!(
                "# {} set minSdk in a way init does not read. lint's checks that depend on it need it:\n# min-sdk = 24\n",
                found.min_sdk_unread.join(", ")
            )),
            None => s.push_str("# No minSdk found in the build scripts or manifests. lint's checks that depend on it need it:\n# min-sdk = 24\n"),
        },
    }

    // Per module, the options are in `[[lint.modules]]` below: written here for every module they
    // would be wrong for some.
    let per_module = found.lint_modules.iter().any(|m| !m.opts.is_empty());
    if let (Some((opts, files)), true) = (&found.convention_lint, per_module) {
        let mut flat = String::new();
        lint_option_lines(opts, &mut flat);
        s.push_str(&format!("# {} set lint options for the modules that apply them: see [[lint.modules]] below.\n", files.join(", ")));
        for l in flat.lines() {
            s.push_str(&format!("# {l}\n"));
        }
    } else if let Some((opts, files)) = &found.convention_lint {
        s.push_str(&format!(
            "# {} sets these lint options (without .greenlight/model, convention plugins are not executed):\n",
            files.join(", ")
        ));
        lint_option_lines(opts, &mut s);
    }
    if !found.lint_modules.is_empty() {
        s.push_str("\n# What the convention plugins each module applies set (without .greenlight/model, convention\n# plugins are not executed); a module's own build script, and the model, win over these.\n");
        for m in &found.lint_modules {
            s.push_str(&format!("\n[[lint.modules]]\n# {} applies {}\npath = \"{}\"\n", m.script, m.from.join(", "), if m.dir.is_empty() { "." } else { m.dir.as_str() }));
            if let Some(v) = m.min_sdk {
                s.push_str(&format!("min-sdk = {v}\n"));
            }
            lint_option_lines(&m.opts, &mut s);
        }
    }
    /// lint's options as `[lint]` and `[[lint.modules]]` keys, one per line.
    fn lint_option_lines(opts: &crate::lintopts::LintOptions, s: &mut String) {
        for (key, val) in [
            ("warnings-as-errors", opts.warnings_as_errors),
            ("ignore-warnings", opts.ignore_warnings),
            ("check-all-warnings", opts.check_all_warnings),
            ("ignore-test-sources", opts.ignore_test_sources),
            ("ignore-test-fixtures-sources", opts.ignore_test_fixtures_sources),
            ("check-test-sources", opts.check_test_sources),
            ("check-dependencies", opts.check_dependencies),
            ("abort-on-error", opts.abort_on_error),
            ("check-release-builds", opts.check_release_builds),
        ] {
            if let Some(b) = val {
                s.push_str(&format!("{key} = {b}\n"));
            }
        }
        for (key, list) in [
            ("disable", &opts.disable),
            ("enable", &opts.enable),
            ("check-only", &opts.check_only),
            ("informational", &opts.informational),
            ("warning", &opts.warning),
            ("error", &opts.error),
            ("fatal", &opts.fatal),
        ] {
            if !list.is_empty() {
                s.push_str(&format!("{key} = [{}]\n", quoted_list(list)));
            }
        }
    }

    s.push_str("\n[ktlint]\n");
    let fix = "`greenlight fix` applies ktlint's fixers.";
    match &found.ktlint {
        Ktlint::All(why) => {
            s.push_str(&format!("# The build runs ktlint ({why}): ktlint's rules run, each file as its .editorconfig says\n# (ktlint_* properties, ktlint_code_style). {fix}\nenabled = true\n"));
            s.push_str(&found.ktlint_excludes.render("ktlint"));
        }
        Ktlint::Some(dirs, why) => {
            let dirs: Vec<&str> = dirs.iter().map(String::as_str).collect();
            s.push_str(&format!(
                "# Only some modules run ktlint ({why}): {}. greenlight runs ktlint's rules on\n# every file or on none, so they are off here, where the build's other files would report what its\n# ktlint never checks. To run them on every file:\n# enabled = true\n",
                dirs.join(", ")
            ));
        }
        Ktlint::Unseen(at) => s.push_str(&format!(
            "# {at} has a ktlint plugin, but no module's build script here applies it (a convention plugin\n# may). If the build runs ktlint on every module:\n# enabled = true\n"
        )),
        Ktlint::No if found.editorconfig => s.push_str(
            "# Found .editorconfig, but nothing in the build runs ktlint (no ktlint, kotlinter or spotless ktlint\n# plugin, no ktlint_* property, no ktlint baseline): ktlint's rules are off. To run them:\n# enabled = true\n",
        ),
        Ktlint::No => s.push_str("# Nothing in the build runs ktlint: its rules are off. To run them, with ktlint's defaults:\n# enabled = true\n"),
    }

    s.push_str(
        "
[types]
# The rules that need library types read .greenlight/model, which `greenlight model` asks Gradle for.
# Without it they run with library types unknown, which only means fewer findings. For a fast,
# syntax-only gate:
# enabled = false
# For a CI gate that wants them whole (exit 2 when the model is missing, out of date or incomplete):
# require-model = true
",
    );
    s
}

/// Whether the repository runs detekt: its Gradle plugin, a configuration, a release named, or a
/// baseline.
fn uses_detekt(found: &Found) -> bool {
    found.detekt_plugin.is_some() || !found.detekt_configs.is_empty() || found.detekt_version.is_some() || found.baselines.iter().any(|(t, _)| *t == "detekt")
}

fn list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] if rest.len() < 3 => format!("{} and {last}", rest.join(", ")),
        _ => format!("{}, … ({} files)", items[..2].join(", "), items.len()),
    }
}

/// `greenlight init [ROOT] [--force]`: write `ROOT/greenlight.toml`, load it, and say what was found
/// and what to run next. `shown_root` is ROOT as the user gave it (for the commands printed),
/// `None` for the current directory.
pub fn command(root: &Path, shown_root: Option<&str>, force: bool, quiet: bool) -> Result<i32, String> {
    if !root.is_dir() {
        return Err(format!("{}: not a directory", root.display()));
    }
    let root = crate::paths::canonical(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let target = root.join("greenlight.toml");
    if target.exists() && !force {
        return Err(format!("{} already exists; not overwritten (pass --force to replace it)", target.display()));
    }
    let mut found = detect(&root);
    // The baseline the file being replaced named, while it is there.
    let kept_baseline = std::fs::read_to_string(&target).ok().as_deref().and_then(baseline_key).filter(|b| root.join(b).is_file());
    if let Some(b) = &kept_baseline {
        found.greenlight_baseline = Some(b.clone());
    }
    std::fs::write(&target, render(&found)).map_err(|e| format!("{}: {e}", target.display()))?;
    // What was written must load, or it is no start at all.
    let cfg = Config::load(root.clone(), &target).map_err(|e| format!("wrote {}, but it does not load: {e}", target.display()))?;
    if quiet {
        return Ok(0);
    }
    let mut out = format!("greenlight: wrote {}\n", target.display());
    let mut said = |what: String| out.push_str(&format!("  {what}\n"));
    match (&kept_baseline, &found.greenlight_baseline) {
        (Some(b), _) => said(format!("baseline: {b} (kept from the greenlight.toml replaced)")),
        (None, Some(b)) => said(format!("baseline: {b}")),
        _ => {}
    }
    if let Some(c) = found.detekt_configs.first() {
        said(format!("detekt configuration: {c}"));
    }
    for set in &found.detekt_sets {
        said(format!("detekt set ({}): {}", set.name, set.config.join(", ")));
    }
    if let Some((v, _)) = &found.detekt_version {
        said(format!("detekt version: {v}"));
    }
    match &found.detekt_typed {
        Some((what, f)) => said(format!("detekt type resolution: on ({f} {what})")),
        None if uses_detekt(&found) => said("detekt type resolution: off (nothing runs detektMain or the like; see the file)".to_string()),
        None => {}
    }
    for x in &found.lint_xmls {
        said(format!("lint.xml: {}{}", x.path, if x.read.is_some() { " (read without a key)" } else { "" }));
    }
    match min_sdk(&found) {
        Some(v) => said(format!("minSdk: {v}")),
        None if !found.min_sdks.is_empty() => said("minSdk: the modules differ; none written (see the file)".to_string()),
        None => {}
    }
    match &found.ktlint {
        Ktlint::All(_) => said("ktlint: on".to_string()),
        Ktlint::Some(dirs, _) => said(format!("ktlint: off (only {} run it; see the file)", dirs.join(", "))),
        Ktlint::Unseen(_) => said("ktlint: off (a ktlint plugin no module script applies; see the file)".to_string()),
        Ktlint::No => {}
    }
    for w in &cfg.warnings {
        out.push_str(&format!("greenlight: warning: {w}\n"));
    }
    let root_arg = shown_root.map(|r| format!(" {}", crate::model::gradle::quote(r))).unwrap_or_default();
    out.push_str("\nNext:\n");
    if !found.baselines.is_empty() {
        out.push_str("  # take over the existing baselines (");
        let kinds: Vec<String> = found.baselines.iter().map(|(tool, f)| format!("{tool}: {f}")).collect();
        out.push_str(&kinds.join(", "));
        out.push_str(")\n");
        let imports: String = found.baselines.iter().map(|(_, f)| format!(" --import {}", crate::model::gradle::quote(f))).collect();
        out.push_str(&format!("  greenlight baseline{root_arg}{imports}\n"));
    }
    if found.gradle && found.gradlew {
        out.push_str("  # once, and again when the build changes: the libraries, for the rules that need types\n");
        out.push_str(&format!("  greenlight model{root_arg}\n"));
    } else if found.gradle {
        let wrapper = if cfg!(windows) { "gradlew.bat" } else { "gradlew" };
        out.push_str(&format!("  # `greenlight model` (the libraries, for the rules that need types) runs the Gradle wrapper, and\n  # there is no {wrapper} here: add one (`gradle wrapper`), or name the libraries with --classpath\n"));
    }
    out.push_str("  # the whole project, then only what a branch changed\n");
    out.push_str(&format!("  greenlight check{root_arg}\n"));
    out.push_str(&format!("  greenlight check{root_arg} --changed-since origin/main\n"));
    print!("{out}");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_follow_their_keys_in_every_form() {
        assert_eq!(values_of("minSdk = 24\nminSdkVersion(21)\nminSdkVersion 19\nminSdk.set(26)", "minSdk"), ["24", "26"]);
        assert_eq!(values_of("minSdk = 24\nminSdkVersion(21)\nminSdkVersion 19\n", "minSdkVersion"), ["21", "19"]);
        assert_eq!(values_of("android.defaultConfig.minSdk = 23", "minSdk"), ["23"]);
        // The accessor's own `minSdk` gives nothing that reads as a number.
        assert_eq!(values_of("minSdk = libs.versions.minSdk.get().toInt()", "minSdk"), ["libs.versions.minSdk.get().toInt(", ".get().toInt("]);
        assert_eq!(values_of("minSdkPreview = \"S\"", "minSdk"), Vec::<&str>::new());
        assert_eq!(build_upon_default("detekt {\n    buildUponDefaultConfig = true\n}"), Some(true));
        assert_eq!(build_upon_default("detekt {\n    buildUponDefaultConfig.set(false)\n}"), Some(false));
        assert_eq!(build_upon_default("detekt {\n    buildUponDefaultConfig true\n}"), Some(true));
    }

    #[test]
    fn line_comments_are_not_read() {
        assert_eq!(strip_line_comments("minSdk = 21 // was 19\n// minSdk = 19\nurl = \"http://x\""), "minSdk = 21 \n\nurl = \"http://x\"");
    }

    #[test]
    fn a_manifest_states_min_sdk_in_uses_sdk() {
        assert_eq!(manifest_min_sdk("<manifest><uses-sdk android:minSdkVersion=\"21\" android:targetSdkVersion=\"34\"/></manifest>"), Some(21));
        assert_eq!(manifest_min_sdk("<manifest><uses-sdk android:targetSdkVersion=\"34\"/></manifest>"), None);
        assert_eq!(manifest_min_sdk("<manifest/>"), None);
    }

    #[test]
    fn plugins_are_applied_by_id_alias_or_apply_but_not_apply_false() {
        let ids = &["org.jlleitschuh.gradle.ktlint"];
        let acc = vec!["libs.plugins.ktlint".to_string()];
        assert_eq!(applies("plugins {\n    id(\"org.jlleitschuh.gradle.ktlint\")\n}", ids, &acc), Some(false));
        assert_eq!(applies("plugins {\n    id 'org.jlleitschuh.gradle.ktlint' version '12.1.0'\n}", ids, &acc), Some(false));
        assert_eq!(applies("plugins {\n    alias(libs.plugins.ktlint)\n}", ids, &acc), Some(false));
        assert_eq!(applies("plugins {\n    alias libs.plugins.ktlint\n}", ids, &acc), Some(false));
        assert_eq!(applies("subprojects {\n    apply(plugin = \"org.jlleitschuh.gradle.ktlint\")\n}", ids, &acc), Some(true));
        assert_eq!(applies("subprojects {\n    apply plugin: 'org.jlleitschuh.gradle.ktlint'\n}", ids, &acc), Some(true));
        assert_eq!(applies("plugins {\n    alias(libs.plugins.ktlint) apply false\n    id(\"org.jlleitschuh.gradle.ktlint\") apply false\n}", ids, &acc), None);
        assert_eq!(applies("plugins {\n    alias(libs.plugins.ktlint.gradle)\n}", ids, &acc), None);
        assert_eq!(applies("dependencies { classpath(\"org.jlleitschuh.gradle:ktlint-gradle:12.1.0\") }", ids, &acc), None);
    }

    #[test]
    fn detekt_configs_named_by_a_script() {
        let root = std::env::temp_dir().join(format!("greenlight-init-named-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for f in ["quality/detekt-config.yml", "config/detekt/base.yml", "config/detekt/compose.yml", "app/detekt.yml"] {
            std::fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            std::fs::write(root.join(f), "style:\n").unwrap();
        }
        let named = |text: &str, dir: &str| named_detekt_configs(text, dir, &root);
        assert_eq!(named("detekt {\n    config.setFrom(files(\"$rootDir/quality/detekt-config.yml\"))\n}", ""), ["quality/detekt-config.yml"]);
        assert_eq!(named("detekt {\n    config.setFrom(\n        files(\"${rootDir}/config/detekt/base.yml\", \"$rootDir/config/detekt/compose.yml\")\n    )\n}", "app"), ["config/detekt/base.yml", "config/detekt/compose.yml"]);
        assert_eq!(named("detekt {\n    config = files('../quality/detekt-config.yml')\n}", "app"), ["quality/detekt-config.yml"]);
        assert_eq!(named("detekt {\n    config = rootProject.files(\"config/detekt/base.yml\")\n}", "app"), ["config/detekt/base.yml"]);
        assert_eq!(named("detekt { config.from(\"detekt.yml\") }", "app"), ["app/detekt.yml"]);
        // Groovy's `config files(…)`.
        assert_eq!(named("detekt {\n    config files(\"$projectDir/detekt.yml\")\n}", "app"), ["app/detekt.yml"]);
        // Not there, another variable, another `config`, or a comparison.
        assert!(named("detekt { config.setFrom(files(\"missing.yml\")) }", "").is_empty());
        assert!(named("detekt { config.setFrom(files(\"$buildDir/detekt.yml\")) }", "").is_empty());
        assert!(named("lint { lintConfig = file(\"config/detekt/base.yml\") }", "").is_empty());
        assert!(named("if (config == \"config/detekt/base.yml\") {}", "").is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_greenlight_toml_names_its_baseline() {
        assert_eq!(baseline_key("# x\nbaseline = \"config/greenlight/baseline.txt\"\n\n[detekt]\n"), Some("config/greenlight/baseline.txt".to_string()));
        assert_eq!(baseline_key("baseline = \"b.txt\" # the old one\n"), Some("b.txt".to_string()));
        assert_eq!(baseline_key("[lint]\nbaseline = \"lint-baseline.xml\"\n"), None);
        assert_eq!(baseline_key("# baseline = \"x\"\n"), None);
    }

    #[test]
    fn include_build_and_script_paths_resolve_parent_expressions() {
        let settings = r#"
pluginManagement {
    includeBuild("${rootDir.parent}/gradle-utilities")
    includeBuild(rootDir.resolve("../shared-build"))
    includeBuild(rootDir.parentFile.resolve("plugins"))
    includeBuild(File(rootDir.parent, "more-plugins"))
    includeBuild("../plain")
}
"#;
        assert_eq!(
            include_build_paths(settings, ""),
            vec!["../gradle-utilities", "../shared-build", "../plugins", "../more-plugins", "../plain"]
        );
        assert_eq!(resolve_script_path("${rootDir.parent}/detekt.yml", "", false), Some("../detekt.yml".to_string()));
        assert_eq!(resolve_script_path("${rootDir.parentFile}/config/detekt.yml", "", false), Some("../config/detekt.yml".to_string()));
        assert_eq!(resolve_script_path("../detekt.yml", "", true), Some("../detekt.yml".to_string()));
        assert_eq!(resolve_script_path("$rootDir/../detekt.yml", "app", false), Some("../detekt.yml".to_string()));
    }
}
