//! The project model: what Gradle knows that the sources don't say, written once by
//! `greenlight model` ([`gradle`]) and read by every `check` without Gradle or a JVM.
//!
//! # The model file
//!
//! `ROOT/.greenlight/model` (the directory holds a `.gitignore` of `*`, so it is never committed;
//! CI caches it with the Gradle cache its paths point into). UTF-8 text, one record per line,
//! fields separated by single tabs; empty lines and lines starting with `#` are skipped.
//!
//! ```text
//! greenlight-model  2                          the first line: the format's version
//! key           <32 hex digits>               the build files' hash when the model was made
//! key-file      <32 hex digits>  <file>       one build file of that hash, relative to the root
//! jdk           <path>                        the JDK's java.base (a .jmod, or rt.jar)
//! artifact      <group:name:version>  <path>  one library file; numbered 0, 1, 2… in order
//! lib-manifest  <group:name:version>  <path>  one library AAR manifest; numbered 0, 1, 2…
//! module        <project path>  <directory>   `:app`  `app`; relative to the root, `.` for it
//! kind          <app|lib|feature|test>        of the module above: Android module kind
//! agp           <version>                     of the module above: the Android Gradle plugin's
//!                                             version applied to it (`9.3.2`, `9.6.0-alpha02`);
//!                                             absent in models of greenlight 0.4.0 and before
//! gradle-plugin                               of the module above: it builds Gradle plugins
//!                                             (`java-gradle-plugin`, as `kotlin-dsl` applies);
//!                                             absent in models of greenlight 0.4.2 and before
//! sdk          <minSdk>  <targetSdk>         of the module above: defaultConfig SDK levels
//! boot          <path>                        of the module above: android.jar of its compile SDK
//! project-deps  <project paths>               of the module above: space-separated project deps
//! test-project-deps  <project paths>          of the module above: those only its tests have
//! classpath-projects  <configuration>  <project paths>  of the module above: the project modules
//!                                             on that compile classpath (its own, its `api`
//!                                             dependencies' and so on: not what another module
//!                                             depends on with `implementation`); absent: not known,
//!                                             as in models of greenlight 0.4.2 and before
//! namespace     <package>                     of the module above: `android.namespace`
//! codegen       <generators>                  of the module above: what puts classes on its lint's
//!                                             class lookup that greenlight does not read,
//!                                             space-separated: a generator (`kapt`, `ksp`,
//!                                             `annotationProcessor`, `dataBinding`, `viewBinding`,
//!                                             `aidl`, `renderScript`, `plugin:<id>` for a plugin
//!                                             known to generate sources), `testFixtures` (a project's
//!                                             test fixtures on a main compile classpath), `classDir`
//!                                             (a directory of classes on one); empty: none; absent:
//!                                             not known (a model of greenlight 0.4.2 and before)
//! variant-api   <what>                        of the module above, an application: what its variants
//!                                             have that the other records do not say, most of it set
//!                                             by `androidComponents` (a script's or any plugin's),
//!                                             space-separated: `sdk` (a level, or a preview's),
//!                                             `manifest` (a source, or a task that edits the merged
//!                                             one), `res` (a source, or a string by `resValues`),
//!                                             `libraries` (a variant without a manifest-set); empty:
//!                                             nothing; absent: not known
//! jvm-src-dir   <set>  <java|kotlin>  <path>  of the module above, one that is not Android's: a
//!                                             source directory of its source set <set>, whether or
//!                                             not it exists (absent in models before #186)
//! classpath     <configuration>  <artifacts>  of the module above: numbers and ranges (`0-4 7`),
//!                                             in the order Gradle gave them
//! manifest-set  <configuration>  <manifests>  of the module above: indices into lib-manifest
//! lint-jar-set  <lint.jars>                   of the module above: indices into lint-jar (the
//!                                             library lint.jars of its runtime classpaths; absent:
//!                                             not known, as in models of greenlight 0.2.3 and before)
//! declared-dep  <configuration>  <project|module|file>  <path, group:name:version or file:<name>>
//!                                             of the module above: a dependency it declares on
//!                                             detektPlugins, lintChecks or lintPublish (`file`: one
//!                                             file of a lintChecks / lintPublish `files(…)`, by its
//!                                             file name, as its lint-checks-jar names it)
//! lint-checks-jar  <group:name:version or file:<name>>  <path>  of the module above: a jar of its
//!                                             lintChecks / lintPublish, external or a local file
//! placeholder   <scope>  <name>  <value>      of the module above: a `manifestPlaceholders` entry
//! res-value     <scope>  <type>  <name>  <value>   of the module above: a `resValue(type, name, value)`
//! build-config-field  <scope>  <type>  <name>  <value>   of the module above: a `buildConfigField`
//! desugar       <true|false>  <libraries>     of the module above: whether core library desugaring
//!                                             is on (`compileOptions.isCoreLibraryDesugaringEnabled`)
//!                                             and its `coreLibraryDesugaring` dependencies
//!                                             (`group:name:version`, space-separated; may be absent)
//! java-source   <level>                       of the module above: its Java source level (`8`, `17`):
//!                                             `compileOptions.sourceCompatibility`, or, in a module
//!                                             that is not Android's and applies `com.android.lint`,
//!                                             the `java` extension's (may be absent)
//! failed        <project path and what> <why> something Gradle could not resolve: a configuration
//!                                             (`:app debugRuntimeClasspath`), one of its
//!                                             dependencies (`:app debugCompileClasspath: g:n:v`),
//!                                             a module whose task wrote nothing (`:app
//!                                             greenlightModel`), or the build's (`Gradle`,
//!                                             `java.base`); <why> is the message and its causes',
//!                                             down to the root, joined by "; caused by: "
//! ```
//!
//! The `<scope>` of `placeholder`, `res-value` and `build-config-field` is where the build sets
//! it: `defaultConfig`, `buildType:<name>` or `flavor:<name>`. They are not merged into one
//! variant's values here (which wins depends on the variant the check looks at); records of one
//! kind keep the order Gradle gave them within a scope, the scopes in the order above.
//!
//! `artifact` and `lib-manifest` lines come before the `classpath` and `manifest-set` lines that
//! name them. A reader skips a record kind it does not know, so more can be said about a module
//! later (`resValue`, lint options, compiler plugins) without a new format version; the version
//! changes only when what an existing record means does.
//!
//! # Portable paths (format version 2)
//!
//! The `<path>` of `jdk`, `artifact`, `lib-manifest` and `boot` starts with `$GRADLE_USER_HOME`,
//! `$ANDROID_HOME`, `$JAVA_HOME` or `$ROOT` (the project's root) when it is under that directory
//! where the model was written, and is read under the directory of the machine that reads it (see
//! [`portable`]): a model made on one CI runner, or on a laptop, is good on another whose home,
//! SDK, JDK or checkout is elsewhere. Two more records, after `key`, say what the writer had:
//!
//! ```text
//! home          <placeholder>  <directory>    the writer's directory for `$<placeholder>`; a
//!                                             file not under the reader's is looked for there
//! jdk-release   <JAVA_VERSION>                the release file's JAVA_VERSION of the `jdk`'s JDK
//! ```
//!
//! A `jdk` under the reader's `$JAVA_HOME` of another feature release than `jdk-release` is not
//! taken while the writer's is on disk; when it is the only one, `check` says the two differ and
//! leaves `java.base` out. Version 1 models, all of whose paths are absolute, still read; version 2
//! is what is written.
//!
//! The staleness key ([`key::staleness_key`]) is a hash of the build files' names (relative to the
//! root) and of what they say, never of a path on the machine, so the same checkout has the same
//! key everywhere: a model is out of date because the build changed, not because it moved. The
//! `key-file` records say which file changed, and so whether the whole model is out of date or
//! only some modules' part of it ([`staleness`]).

pub mod gradle;
pub mod key;
pub mod portable;

use crate::config::Config;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// The model file, relative to the project root.
pub const MODEL_FILE: &str = ".greenlight/model";

const HEADER: &str = "greenlight-model";
/// The version written: 2, whose paths may start with a placeholder (`portable`).
const VERSION: &str = "2";
/// The versions read: 1 (absolute paths only) and 2.
const READS: [&str; 2] = ["1", "2"];

#[derive(Debug, Default)]
pub struct PathIndex(OnceLock<Box<ModelIndex>>);

impl PartialEq for PathIndex {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

#[derive(Debug)]
struct ModelIndex {
    by_dir: HashMap<String, usize>,
    /// `Module::path` → the first module with it.
    by_path: crate::sem::fx::FxMap<String, usize>,
    source_dirs: HashMap<String, (usize, usize)>,
    manifests: HashMap<String, (usize, usize)>,
    /// `Module::jvm_source_dirs`, as `source_dirs` has the others.
    jvm_source_dirs: HashMap<String, (usize, usize)>,
    /// The source directories (Android's and others') more than one module names.
    shared: std::collections::HashSet<String>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Model {
    /// [`key::staleness_key`] of the project when Gradle ran.
    pub key: String,
    /// The build files the key was made of, and the hash of what each said
    /// ([`key::Snapshot::hashes`]). Empty in a model written before 0.2.4.
    pub key_files: BTreeMap<String, String>,
    pub jdk: Option<PathBuf>,
    /// The `JAVA_VERSION` of the JDK `jdk` is in, when Gradle ran (`21.0.2`).
    pub jdk_release: Option<String>,
    pub artifacts: Vec<Artifact>,
    /// External library AAR manifests (`AndroidManifest.xml`), numbered 0, 1, 2… in order.
    pub lib_manifests: Vec<Artifact>,
    /// External library AAR `lint.jar` files resolved from dependencies, sorted by coordinates.
    pub lint_jars: Vec<Artifact>,
    pub modules: Vec<Module>,
    /// What Gradle could not resolve: where, and why.
    pub failed: Vec<(String, String)>,
    /// Lazily built lookup tables for `find_module`, `module_for_file`, and `source_dir_for_file`.
    #[doc(hidden)]
    pub path_index: PathIndex,
}

#[derive(Debug, PartialEq)]
pub struct Artifact {
    /// `group:name:version`, or `file:name` for a file dependency.
    pub coordinates: String,
    pub path: PathBuf,
}

/// A `manifestPlaceholders` entry of a module's build: `${name}` in a manifest stands for `value`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Placeholder {
    /// `defaultConfig`, `buildType:<name>` or `flavor:<name>`.
    pub scope: String,
    pub name: String,
    pub value: String,
}

/// A generated field of a module's build: `resValue(type, name, value)` or
/// `buildConfigField(type, name, value)`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GeneratedField {
    /// `defaultConfig`, `buildType:<name>` or `flavor:<name>`.
    pub scope: String,
    /// A resource type (`string`, `integer`, …) for `resValue`, a Java type for `buildConfigField`.
    pub kind: String,
    pub name: String,
    /// As the build wrote it: for a `buildConfigField`, Java source (`\"x\"`, `true`).
    pub value: String,
}

/// A module source root or manifest file reported by Gradle (`android.sourceSets`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SourceDir {
    /// Source set name (`main`, `debug`, `release`, `test`, `androidTest`, `testFixtures`, …).
    pub set: String,
    /// `"java"`, `"kotlin"`, `"res"`, `"assets"`, or `"manifest"`.
    pub kind: String,
    /// Path relative to the project root (`/`-separated), or absolute if outside it.
    pub path: String,
}

/// Module-level detekt extension or task configuration reported by Gradle.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DetektModel {
    /// `"extension"` or the task name (`"detekt"`, `"detektDebug"`, `"detektBuildScripts"`, …).
    pub task: String,
    pub config: Vec<String>,
    pub includes: Vec<String>,
    pub excludes: Vec<String>,
    pub build_upon_default_config: Option<bool>,
    pub all_rules: Option<bool>,
    /// For Gradle detekt tasks (`task != "extension"`): whether `task.enabled` is true.
    pub enabled: Option<bool>,
    pub ignored_build_types: Vec<String>,
    pub ignored_flavors: Vec<String>,
    pub ignored_variants: Vec<String>,
    pub baseline: Option<String>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Module {
    /// The Gradle project path: `:`, `:app`, `:core:ui`.
    pub path: String,
    /// Its directory, relative to the root (`.` for the root itself; absolute if outside it).
    pub dir: String,
    /// Android module kind (`"app"`, `"lib"`, `"feature"`, `"test"`), if known.
    pub kind: Option<String>,
    /// The version of the Android Gradle plugin applied to it (`9.3.2`), as the plugin says;
    /// `None` for a module without it, or in a model written before the `agp` record.
    pub agp: Option<String>,
    /// It builds Gradle plugins (`java-gradle-plugin`, which `kotlin-dsl` applies): a module of a
    /// plugin build, whose classpath (AGP, KGP, …) is the build's, not the app's.
    pub gradle_plugin: bool,
    /// `defaultConfig.minSdk`, if known.
    pub min_sdk: Option<u32>,
    /// `defaultConfig.targetSdk`, if known.
    pub target_sdk: Option<u32>,
    /// `android.compileSdk`, if known.
    pub compile_sdk: Option<u32>,
    /// Per-flavor or per-build-type SDK overrides: `(scope, min_sdk, target_sdk)`.
    pub variant_sdks: Vec<(String, Option<u32>, Option<u32>)>,
    /// `defaultConfig.resourceConfigurations` (`resConfigs`), e.g. `["en", "es", "xhdpi"]`.
    pub res_configs: Vec<String>,
    /// AGP's boot classpath (`android.jar`), for an Android module.
    pub boot: Vec<PathBuf>,
    /// Transitive local project module paths this module depends on (`:core:ui`, …).
    pub project_deps: Vec<String>,
    /// The project module paths only its test classpaths depend on.
    pub test_project_deps: Vec<String>,
    /// Its compile classpaths: the configuration's name and indices into `Model::artifacts`.
    pub classpaths: Vec<(String, Vec<usize>)>,
    /// The project modules on each compile classpath, by configuration (the classes lint finds
    /// there besides the libraries'). A configuration not listed: not known.
    pub classpath_projects: Vec<(String, Vec<String>)>,
    /// `android.namespace`: the package of a manifest's relative class names when it has no
    /// `package` attribute.
    pub namespace: Option<String>,
    /// What puts classes on its lint's class lookup that greenlight does not read: a generator
    /// (`ksp`, `kapt`, `annotationProcessor`, `dataBinding`, `viewBinding`, `aidl`, `renderScript`,
    /// `plugin:<id>`), `testFixtures`, `classDir` (see the `codegen` record); `None`: not known.
    pub codegen: Option<Vec<String>>,
    /// What an application's variants have that the rest does not say: `sdk`, `manifest`, `res`,
    /// `libraries` (see the `variant-api` record); `None`: not known.
    pub variant_api: Option<Vec<String>>,
    /// Its external library manifests: the configuration's name and indices into `Model::lib_manifests`.
    pub manifests: Vec<(String, Vec<usize>)>,
    /// Its `manifestPlaceholders`, from `defaultConfig`, the build types and the product flavors.
    pub placeholders: Vec<Placeholder>,
    /// Its `resValue`s, in the same scopes.
    pub res_values: Vec<GeneratedField>,
    /// Its `buildConfigField`s, in the same scopes.
    pub build_config_fields: Vec<GeneratedField>,
    /// Effective AGP `android.lint { ... }` options for this module.
    pub lint: crate::lintopts::LintOptions,
    /// `android.defaultConfig.vectorDrawables.useSupportLibrary`, if known.
    pub vector_support_lib: Option<bool>,
    /// `android.compileOptions.isCoreLibraryDesugaringEnabled` of the configured build (so a
    /// convention plugin's setting too); `None` for a module that is not Android's, or a model
    /// written before the `desugar` record.
    pub desugaring: Option<bool>,
    /// The `coreLibraryDesugaring` dependencies, as `group:name:version`.
    pub desugaring_libs: Vec<String>,
    /// The Java source level lint goes by (`android.compileOptions.sourceCompatibility`, or the
    /// `java` extension's where `com.android.lint` is applied), as the configured build has it;
    /// `None` for any other module, or a model written before the `java-source` record.
    pub java_source: Option<u32>,
    /// Android `sourceSets` directories and manifests (Java and Kotlin directories whether or not
    /// they exist, in models written since #186; the others only when they do).
    pub source_dirs: Vec<SourceDir>,
    /// The Java and Kotlin source directories of a module that is not Android's (the `java` and
    /// Kotlin plugins' source sets, a multiplatform module's included), whether or not they exist.
    /// Empty for an Android module, and in models written before #186.
    pub jvm_source_dirs: Vec<SourceDir>,
    /// Module-level detekt extension/task configuration.
    pub detekt: Vec<DetektModel>,
    /// Indices into `Model::lint_jars`: the library lint.jars on its runtime classpaths. `None`
    /// when the model does not say (written by an older greenlight, with `--no-manifests`, or
    /// for a module whose runtime classpaths were not asked for).
    pub lint_jars: Option<Vec<usize>>,
    /// Dependencies its build declares on `detektPlugins`, `lintChecks` and `lintPublish`:
    /// (configuration, `project`, `module` or `file`, the project path, `group:name:version` or
    /// `file:<file name>`).
    pub declared: Vec<(String, String, String)>,
    /// The jars of its `lintChecks` / `lintPublish` (external, or local files named
    /// `file:<file name>`), as Gradle resolved them.
    pub lint_check_jars: Vec<Artifact>,
}

impl Module {
    /// The `manifestPlaceholders` entries named `name`, in every scope that sets it.
    pub fn placeholders_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Placeholder> + 'a {
        self.placeholders.iter().filter(move |p| p.name == name)
    }

    /// The value `defaultConfig` gives the manifest placeholder `name`: what applies to a variant
    /// without a build type or flavor that sets it too.
    pub fn placeholder(&self, name: &str) -> Option<&str> {
        self.placeholders.iter().find(|p| p.name == name && p.scope == "defaultConfig").map(|p| p.value.as_str())
    }

    /// The `resValue`s that define a resource named `name`, in every scope that sets it.
    pub fn res_values_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a GeneratedField> + 'a {
        self.res_values.iter().filter(move |g| g.name == name)
    }

    /// The `buildConfigField`s named `name`, in every scope that sets it.
    pub fn build_config_fields_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a GeneratedField> + 'a {
        self.build_config_fields.iter().filter(move |g| g.name == name)
    }

    pub(crate) fn detekt_mut(&mut self, task: &str) -> &mut DetektModel {
        if let Some(i) = self.detekt.iter().position(|d| d.task == task) {
            return &mut self.detekt[i];
        }
        self.detekt.push(DetektModel { task: task.to_string(), ..DetektModel::default() });
        self.detekt.last_mut().unwrap()
    }
}

pub(crate) fn norm_dir(d: &str) -> &str {
    let trimmed = d.trim_matches('/');
    if trimmed.is_empty() { "." } else { trimmed }
}

impl Model {
    fn index(&self) -> &ModelIndex {
        self.path_index.0.get_or_init(|| {
            let mut by_dir = HashMap::with_capacity(self.modules.len());
            let mut by_path = crate::sem::fx::FxMap::default();
            by_path.reserve(self.modules.len());
            let mut source_dirs = HashMap::new();
            let mut manifests = HashMap::new();
            let mut jvm_source_dirs = HashMap::new();
            let mut claimed: HashMap<&str, usize> = HashMap::new();
            let mut shared = std::collections::HashSet::new();
            for (mi, m) in self.modules.iter().enumerate() {
                by_dir.entry(norm_dir(&m.dir).to_string()).or_insert(mi);
                by_path.entry(m.path.clone()).or_insert(mi);
                for (si, sd) in m.source_dirs.iter().enumerate() {
                    let p = sd.path.trim_matches('/');
                    if p.is_empty() {
                        continue;
                    }
                    if sd.kind == "manifest" {
                        manifests.entry(p.to_string()).or_insert((mi, si));
                    } else {
                        source_dirs.entry(p.to_string()).or_insert((mi, si));
                    }
                }
                for (si, sd) in m.jvm_source_dirs.iter().enumerate() {
                    let p = sd.path.trim_matches('/');
                    if !p.is_empty() {
                        jvm_source_dirs.entry(p.to_string()).or_insert((mi, si));
                    }
                }
                for sd in m.source_dirs.iter().chain(&m.jvm_source_dirs) {
                    if claimed.insert(sd.path.trim_end_matches('/'), mi).is_some_and(|other| other != mi) {
                        shared.insert(sd.path.trim_end_matches('/').to_string());
                    }
                }
            }
            Box::new(ModelIndex { by_dir, by_path, source_dirs, manifests, jvm_source_dirs, shared })
        })
    }

    /// Look up a module by its directory relative to the project root (`"."` or `""` for root).
    pub fn find_module(&self, module_dir: &str) -> Option<&Module> {
        let norm = norm_dir(module_dir);
        self.index().by_dir.get(norm).map(|&mi| &self.modules[mi])
    }

    /// Look up a module by its Gradle project path (`:app`, `:core:ui`): the index in `modules`
    /// of the first with it.
    pub fn module_index_by_path(&self, path: &str) -> Option<usize> {
        self.index().by_path.get(path).copied()
    }

    /// Find the module owning a project-relative file path (longest matching module directory).
    pub fn module_for_file(&self, rel_path: &str) -> Option<&Module> {
        let idx = self.index();
        let rel = rel_path.trim_matches('/');
        if !rel.is_empty() {
            if let Some(&mi) = idx.by_dir.get(rel) {
                return Some(&self.modules[mi]);
            }
            let mut cur = rel;
            while let Some((up, _)) = cur.rsplit_once('/') {
                if let Some(&mi) = idx.by_dir.get(up) {
                    return Some(&self.modules[mi]);
                }
                cur = up;
            }
        }
        idx.by_dir.get(".").map(|&mi| &self.modules[mi])
    }

    /// Find the module and AGP `sourceSets` directory owning project-relative `rel`.
    pub fn source_dir_for_file(&self, rel: &str) -> Option<(&Module, &SourceDir)> {
        let rel = rel.trim_start_matches('/');
        if rel.is_empty() {
            return None;
        }
        let idx = self.index();
        if idx.manifests.is_empty() && idx.source_dirs.is_empty() {
            return None;
        }
        let exact = match (idx.manifests.get(rel).copied(), idx.source_dirs.get(rel).copied()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        };
        if let Some((mi, si)) = exact {
            return Some((&self.modules[mi], &self.modules[mi].source_dirs[si]));
        }
        let mut cur = rel;
        while let Some((up, _)) = cur.rsplit_once('/') {
            if let Some(&(mi, si)) = idx.source_dirs.get(up) {
                return Some((&self.modules[mi], &self.modules[mi].source_dirs[si]));
            }
            cur = up;
        }
        None
    }

    /// The module and source directory of a module that is not Android's (`Module::jvm_source_dirs`)
    /// owning project-relative `rel`.
    pub fn jvm_source_dir_for_file(&self, rel: &str) -> Option<(&Module, &SourceDir)> {
        let idx = self.index();
        if idx.jvm_source_dirs.is_empty() {
            return None;
        }
        let mut cur = rel.trim_start_matches('/');
        while let Some((up, _)) = cur.rsplit_once('/') {
            if let Some(&(mi, si)) = idx.jvm_source_dirs.get(up) {
                return Some((&self.modules[mi], &self.modules[mi].jvm_source_dirs[si]));
            }
            cur = up;
        }
        None
    }

    /// Whether more than one module names the source directory (or manifest) at `path`, as the
    /// model writes it.
    pub fn shared_source_dir(&self, path: &str) -> bool {
        self.index().shared.contains(path.trim_end_matches('/'))
    }

    /// Whether the module at `module_dir` transitively depends on `group_artifact`
    /// (`"group:artifact"`, e.g. `"androidx.appcompat:appcompat"`), according to its resolved
    /// compile classpaths. Returns `None` when the module is unknown or has no resolved
    /// classpaths in the model.
    pub fn depends_on(&self, module_dir: &str, group_artifact: &str) -> Option<bool> {
        let m = self.find_module(module_dir)?;
        if m.classpaths.is_empty() {
            return None;
        }
        let prefix = format!("{group_artifact}:");
        for (_, indices) in &m.classpaths {
            for &idx in indices {
                if let Some(art) = self.artifacts.get(idx) {
                    if art.coordinates.starts_with(&prefix) {
                        return Some(true);
                    }
                }
            }
        }
        Some(false)
    }

    /// External library AAR manifests resolved for `module_dir`.
    /// Returns `None` if the module is unknown, has no manifest sets recorded (e.g., an older
    /// model), had a manifest/runtime resolution failure, or any listed manifest file is missing
    /// on disk.
    pub fn module_manifests(&self, module_dir: &str) -> Option<Vec<&Path>> {
        let m = self.find_module(module_dir)?;
        if m.manifests.is_empty() {
            return None;
        }
        let mod_prefix = format!("{} ", m.path);
        for (what, _) in &self.failed {
            if what == "Gradle" {
                return None;
            }
            if let Some(rest) = what.strip_prefix(&mod_prefix) {
                let cfg_name = rest.split(':').next().unwrap_or(rest).trim();
                if m.manifests.iter().any(|(c, _)| c == cfg_name) || cfg_name.ends_with("RuntimeClasspath") {
                    return None;
                }
            }
        }
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (cfg, ids) in &m.manifests {
            if cfg.to_ascii_lowercase().contains("test") {
                continue;
            }
            for &idx in ids {
                let art = self.lib_manifests.get(idx)?;
                if !art.path.is_file() {
                    return None;
                }
                if seen.insert(art.path.as_path()) {
                    out.push(art.path.as_path());
                }
            }
        }
        Some(out)
    }

    /// Transitive local project modules that `module` depends on (not including `module` itself).
    pub fn transitive_project_deps(&self, module: &Module) -> Vec<&Module> {
        let mut visited: HashSet<&str> = HashSet::new();
        visited.insert(module.path.as_str());
        let mut stack: Vec<&str> = module.project_deps.iter().map(String::as_str).collect();
        let mut out = Vec::new();
        while let Some(dep_path) = stack.pop() {
            if !visited.insert(dep_path) {
                continue;
            }
            if let Some(dep) = self.modules.iter().find(|m| m.path == dep_path) {
                out.push(dep);
                stack.extend(dep.project_deps.iter().map(String::as_str));
            }
        }
        out
    }

    /// The main project module(s) that lint analyses `module_dir` as part of:
    /// - an `"app"` module is its own main project;
    /// - any other module is checked under the `"app"` module(s) that transitively depend on it
    ///   (or itself if no `"app"` module depends on it).
    pub fn main_modules_for(&self, module_dir: &str) -> Option<Vec<&Module>> {
        let m = self.find_module(module_dir)?;
        if m.kind.as_deref() == Some("app") {
            return Some(vec![m]);
        }
        let mut apps = Vec::new();
        for other in &self.modules {
            if other.path == m.path {
                continue;
            }
            if other.kind.as_deref() == Some("app") && self.transitive_project_deps(other).iter().any(|d| d.path == m.path) {
                apps.push(other);
            }
        }
        if apps.is_empty() {
            // If kind is unknown and another module depends on it, include both so callers that
            // union held permissions never over-report.
            if m.kind.is_none() {
                for other in &self.modules {
                    if other.path != m.path && self.transitive_project_deps(other).iter().any(|d| d.path == m.path) {
                        apps.push(other);
                    }
                }
            }
            apps.push(m);
        }
        Some(apps)
    }

    /// The compose-rules release the build adds to detekt (`detektPlugins` declaring
    /// `io.nlopez.compose.rules:detekt`), when every module that adds it adds the same one.
    pub fn compose_rules_version(&self) -> Option<crate::config::ComposeRulesVersion> {
        let mut found = None;
        for (conf, kind, dep) in self.modules.iter().flat_map(|m| &m.declared) {
            let Some(v) = (conf == "detektPlugins" && kind == "module").then(|| dep.strip_prefix("io.nlopez.compose.rules:detekt:")).flatten() else { continue };
            let v = crate::config::ComposeRulesVersion::parse(v)?;
            if found.is_some_and(|f| f != v) {
                return None;
            }
            found = Some(v);
        }
        found
    }

    /// Read a model file, its placeholders expanded from this process's environment.
    pub fn parse(text: &str) -> Result<Model, String> {
        Model::parse_with(text, &portable::Homes::from_env())
    }

    /// Read a model file, its placeholders resolved under the directories of `homes`, else under
    /// the writer's own (its `home` records), as [`portable::Homes::resolve`] says. The `jdk` is
    /// taken under a directory where it is of the model's `jdk-release`, when one is.
    pub fn parse_with(text: &str, homes: &portable::Homes) -> Result<Model, String> {
        Model::parse_from(text, homes, true)
    }

    /// Read a model file whose libraries are in a bundle (`model --bundle DIR`, read with
    /// `--libraries DIR`): `homes` are the bundle's, and a file it lacks is gone, never taken from
    /// the writer's directories, which would hide a bundle that is missing or incomplete.
    pub fn parse_bundled(text: &str, homes: &portable::Homes) -> Result<Model, String> {
        Model::parse_from(text, homes, false)
    }

    fn parse_from(text: &str, homes: &portable::Homes, writer_fallback: bool) -> Result<Model, String> {
        let mut lines = text.lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#'));
        let first = lines.next().map(|(_, l)| l.split('\t').collect::<Vec<_>>()).unwrap_or_default();
        if first.first() != Some(&HEADER) {
            return Err("not a greenlight model".into());
        }
        if !first.get(1).is_some_and(|v| READS.contains(v)) {
            return Err(format!("format version {} (this greenlight reads {})", first.get(1).unwrap_or(&"?"), READS.join(" and ")));
        }
        let mut m = Model::default();
        // The writer's directories; the path fields are resolved once all of them are read.
        let mut writer: Vec<(&str, &str)> = Vec::new();
        for (n, line) in lines {
            let f: Vec<&str> = line.split('\t').collect();
            let bad = || format!("line {}: malformed `{}`", n + 1, f[0]);
            let field = |i: usize| f.get(i).copied().ok_or_else(bad);
            match f[0] {
                "key" => m.key = field(1)?.to_string(),
                "key-file" => {
                    m.key_files.insert(field(2)?.to_string(), field(1)?.to_string());
                }
                "home" => writer.push((field(1)?, field(2)?)),
                "jdk" => m.jdk = Some(PathBuf::from(field(1)?)),
                "jdk-release" => m.jdk_release = Some(field(1)?.to_string()),
                "artifact" => m.artifacts.push(Artifact { coordinates: field(1)?.to_string(), path: PathBuf::from(field(2)?) }),
                "lib-manifest" => m.lib_manifests.push(Artifact { coordinates: field(1)?.to_string(), path: PathBuf::from(field(2)?) }),
                "lint-jar" => m.lint_jars.push(Artifact { coordinates: field(1)?.to_string(), path: PathBuf::from(field(2)?) }),
                "module" => m.modules.push(Module { path: field(1)?.to_string(), dir: field(2)?.to_string(), ..Module::default() }),
                "kind" => {
                    let k = field(1)?.to_string();
                    m.modules.last_mut().ok_or_else(bad)?.kind = Some(k);
                }
                "agp" => {
                    let v = field(1)?.to_string();
                    m.modules.last_mut().ok_or_else(bad)?.agp = Some(v);
                }
                "gradle-plugin" => m.modules.last_mut().ok_or_else(bad)?.gradle_plugin = true,
                "sdk" => {
                    let min = f.get(1).copied().unwrap_or("");
                    let target = f.get(2).copied().unwrap_or("");
                    let compile = f.get(3).copied().unwrap_or("");
                    let min_sdk = if min.is_empty() { None } else { Some(min.parse().map_err(|_| bad())?) };
                    let target_sdk = if target.is_empty() { None } else { Some(target.parse().map_err(|_| bad())?) };
                    let compile_sdk = if compile.is_empty() { None } else { Some(compile.parse().map_err(|_| bad())?) };
                    let md = m.modules.last_mut().ok_or_else(bad)?;
                    md.min_sdk = min_sdk;
                    md.target_sdk = target_sdk;
                    md.compile_sdk = compile_sdk;
                }
                "variant-sdk" => {
                    let scope = field(1)?.to_string();
                    let min = f.get(2).copied().unwrap_or("");
                    let target = f.get(3).copied().unwrap_or("");
                    let min_sdk = if min.is_empty() { None } else { Some(min.parse().map_err(|_| bad())?) };
                    let target_sdk = if target.is_empty() { None } else { Some(target.parse().map_err(|_| bad())?) };
                    m.modules.last_mut().ok_or_else(bad)?.variant_sdks.push((scope, min_sdk, target_sdk));
                }
                "res-config" => {
                    let vals: Vec<String> = f.get(1).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                    let dst = &mut m.modules.last_mut().ok_or_else(bad)?.res_configs;
                    for v in vals {
                        if !dst.contains(&v) {
                            dst.push(v);
                        }
                    }
                }
                "boot" => {
                    let p = PathBuf::from(field(1)?);
                    m.modules.last_mut().ok_or_else(bad)?.boot.push(p);
                }
                "project-deps" => {
                    let deps: Vec<String> = f.get(1).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                    m.modules.last_mut().ok_or_else(bad)?.project_deps = deps;
                }
                "test-project-deps" => {
                    let deps: Vec<String> = f.get(1).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                    m.modules.last_mut().ok_or_else(bad)?.test_project_deps = deps;
                }
                "classpath" => {
                    let ids = parse_ids(f.get(2).copied().unwrap_or(""), m.artifacts.len()).ok_or_else(bad)?;
                    let name = field(1)?.to_string();
                    m.modules.last_mut().ok_or_else(bad)?.classpaths.push((name, ids));
                }
                "classpath-projects" => {
                    let name = field(1)?.to_string();
                    let deps: Vec<String> = f.get(2).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                    m.modules.last_mut().ok_or_else(bad)?.classpath_projects.push((name, deps));
                }
                "namespace" => {
                    let ns = field(1)?.to_string();
                    m.modules.last_mut().ok_or_else(bad)?.namespace = Some(ns);
                }
                "codegen" => {
                    let what: Vec<String> = f.get(1).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                    m.modules.last_mut().ok_or_else(bad)?.codegen = Some(what);
                }
                "variant-api" => {
                    let what: Vec<String> = f.get(1).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                    m.modules.last_mut().ok_or_else(bad)?.variant_api = Some(what);
                }
                "manifest-set" => {
                    let ids = parse_ids(f.get(2).copied().unwrap_or(""), m.lib_manifests.len()).ok_or_else(bad)?;
                    let name = field(1)?.to_string();
                    m.modules.last_mut().ok_or_else(bad)?.manifests.push((name, ids));
                }
                "lint-jar-set" => {
                    let ids = parse_ids(f.get(1).copied().unwrap_or(""), m.lint_jars.len()).ok_or_else(bad)?;
                    m.modules.last_mut().ok_or_else(bad)?.lint_jars = Some(ids);
                }
                "declared-dep" => {
                    let d = (field(1)?.to_string(), field(2)?.to_string(), field(3)?.to_string());
                    m.modules.last_mut().ok_or_else(bad)?.declared.push(d);
                }
                "lint-checks-jar" => {
                    let a = Artifact { coordinates: field(1)?.to_string(), path: PathBuf::from(field(2)?) };
                    m.modules.last_mut().ok_or_else(bad)?.lint_check_jars.push(a);
                }
                "placeholder" => {
                    let p = Placeholder { scope: field(1)?.to_string(), name: field(2)?.to_string(), value: f.get(3).copied().unwrap_or("").to_string() };
                    m.modules.last_mut().ok_or_else(bad)?.placeholders.push(p);
                }
                "res-value" | "build-config-field" => {
                    let g = GeneratedField {
                        scope: field(1)?.to_string(),
                        kind: field(2)?.to_string(),
                        name: field(3)?.to_string(),
                        value: f.get(4).copied().unwrap_or("").to_string(),
                    };
                    let md = m.modules.last_mut().ok_or_else(bad)?;
                    if f[0] == "res-value" {
                        md.res_values.push(g);
                    } else {
                        md.build_config_fields.push(g);
                    }
                }
                "lint-flag" => {
                    let v: bool = field(2)?.parse().map_err(|_| bad())?;
                    let md = m.modules.last_mut().ok_or_else(bad)?;
                    match field(1)? {
                        "warningsAsErrors" => md.lint.warnings_as_errors = Some(v),
                        "ignoreWarnings" => md.lint.ignore_warnings = Some(v),
                        "checkAllWarnings" => md.lint.check_all_warnings = Some(v),
                        "ignoreTestSources" => md.lint.ignore_test_sources = Some(v),
                        "ignoreTestFixturesSources" => md.lint.ignore_test_fixtures_sources = Some(v),
                        "checkTestSources" => md.lint.check_test_sources = Some(v),
                        "checkDependencies" => md.lint.check_dependencies = Some(v),
                        "abortOnError" => md.lint.abort_on_error = Some(v),
                        "checkReleaseBuilds" => md.lint.check_release_builds = Some(v),
                        _ => {}
                    }
                }
                "lint-list" => {
                    let ids: Vec<String> = f.get(2).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                    let name = field(1)?;
                    let md = m.modules.last_mut().ok_or_else(bad)?;
                    match name {
                        "disable" => md.lint.disable.extend(ids),
                        "enable" => md.lint.enable.extend(ids),
                        _ => md.lint.add(name, &ids),
                    }
                }
                "lint-file" => {
                    let path = field(2)?.to_string();
                    let md = m.modules.last_mut().ok_or_else(bad)?;
                    match field(1)? {
                        "lintConfig" => md.lint.lint_config.push(path),
                        "baseline" => md.lint.baseline = Some(path),
                        _ => {}
                    }
                }
                "vector-support" => {
                    let v: bool = field(1)?.parse().map_err(|_| bad())?;
                    m.modules.last_mut().ok_or_else(bad)?.vector_support_lib = Some(v);
                }
                "desugar" => {
                    let v: bool = field(1)?.parse().map_err(|_| bad())?;
                    let md = m.modules.last_mut().ok_or_else(bad)?;
                    md.desugaring = Some(v);
                    md.desugaring_libs = f.get(2).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                }
                "java-source" => {
                    let v: u32 = field(1)?.parse().map_err(|_| bad())?;
                    m.modules.last_mut().ok_or_else(bad)?.java_source = Some(v);
                }
                "src-dir" => {
                    let sd = SourceDir { set: field(1)?.to_string(), kind: field(2)?.to_string(), path: field(3)?.to_string() };
                    m.modules.last_mut().ok_or_else(bad)?.source_dirs.push(sd);
                }
                "jvm-src-dir" => {
                    let sd = SourceDir { set: field(1)?.to_string(), kind: field(2)?.to_string(), path: field(3)?.to_string() };
                    m.modules.last_mut().ok_or_else(bad)?.jvm_source_dirs.push(sd);
                }
                "detekt-config" => {
                    let task = field(1)?;
                    let path = field(2)?.to_string();
                    let d = m.modules.last_mut().ok_or_else(bad)?.detekt_mut(task);
                    if !d.config.contains(&path) {
                        d.config.push(path);
                    }
                }
                "detekt-include" => {
                    let task = field(1)?;
                    let glob = field(2)?.to_string();
                    let d = m.modules.last_mut().ok_or_else(bad)?.detekt_mut(task);
                    if !d.includes.contains(&glob) {
                        d.includes.push(glob);
                    }
                }
                "detekt-exclude" => {
                    let task = field(1)?;
                    let glob = field(2)?.to_string();
                    let d = m.modules.last_mut().ok_or_else(bad)?.detekt_mut(task);
                    if !d.excludes.contains(&glob) {
                        d.excludes.push(glob);
                    }
                }
                "detekt-flag" => {
                    let task = field(1)?;
                    let name = field(2)?;
                    let v: bool = field(3)?.parse().map_err(|_| bad())?;
                    let d = m.modules.last_mut().ok_or_else(bad)?.detekt_mut(task);
                    match name {
                        "buildUponDefaultConfig" => d.build_upon_default_config = Some(v),
                        "allRules" => d.all_rules = Some(v),
                        "enabled" => d.enabled = Some(v),
                        _ => {}
                    }
                }
                "detekt-ignored-build-type" => {
                    let task = field(1)?;
                    let val = field(2)?.to_string();
                    let d = m.modules.last_mut().ok_or_else(bad)?.detekt_mut(task);
                    if !d.ignored_build_types.contains(&val) {
                        d.ignored_build_types.push(val);
                    }
                }
                "detekt-ignored-flavor" => {
                    let task = field(1)?;
                    let val = field(2)?.to_string();
                    let d = m.modules.last_mut().ok_or_else(bad)?.detekt_mut(task);
                    if !d.ignored_flavors.contains(&val) {
                        d.ignored_flavors.push(val);
                    }
                }
                "detekt-ignored-variant" => {
                    let task = field(1)?;
                    let val = field(2)?.to_string();
                    let d = m.modules.last_mut().ok_or_else(bad)?.detekt_mut(task);
                    if !d.ignored_variants.contains(&val) {
                        d.ignored_variants.push(val);
                    }
                }
                "detekt-baseline" => {
                    let task = field(1)?;
                    let path = field(2)?.to_string();
                    m.modules.last_mut().ok_or_else(bad)?.detekt_mut(task).baseline = Some(path);
                }
                "failed" => m.failed.push((field(1)?.to_string(), f.get(2).copied().unwrap_or("").to_string())),
                _ => {}
            }
        }
        if m.key.is_empty() {
            return Err("no `key` record".into());
        }
        let writer = if writer_fallback { portable::Homes::from_records(writer) } else { portable::Homes::none() };
        let resolve = |p: &mut PathBuf, exists: &dyn Fn(&Path) -> bool| {
            if let Some(field) = p.to_str().filter(|s| s.starts_with('$')) {
                *p = homes.resolve(field, &writer, exists);
            }
        };
        let on_disk = |p: &Path| p.is_file();
        for p in m.artifacts.iter_mut().chain(&mut m.lib_manifests).chain(&mut m.lint_jars).map(|a| &mut a.path).chain(m.modules.iter_mut().flat_map(|md| &mut md.boot)) {
            resolve(p, &on_disk);
        }
        for a in m.modules.iter_mut().flat_map(|md| &mut md.lint_check_jars) {
            resolve(&mut a.path, &on_disk);
        }
        let resolve_str = |s: &mut String| {
            if s.starts_with('$') {
                let p = homes.resolve(s, &writer, &|p: &Path| p.exists());
                let norm = p.to_string_lossy().replace('\\', "/");
                if let Some(root) = homes.get("ROOT") {
                    let root_norm = root.replace('\\', "/");
                    let trimmed = root_norm.trim_end_matches('/');
                    if let Some(rel) = norm.strip_prefix(trimmed).and_then(|r| r.strip_prefix('/')) {
                        *s = rel.to_string();
                        return;
                    }
                }
                *s = norm;
            }
        };
        for md in &mut m.modules {
            for p in &mut md.lint.lint_config {
                resolve_str(p);
            }
            if let Some(b) = &mut md.lint.baseline {
                resolve_str(b);
            }
            for sd in md.source_dirs.iter_mut().chain(md.jvm_source_dirs.iter_mut()) {
                resolve_str(&mut sd.path);
            }
            for dm in &mut md.detekt {
                for c in &mut dm.config {
                    resolve_str(c);
                }
                if let Some(b) = &mut dm.baseline {
                    resolve_str(b);
                }
            }
        }
        // A JDK of another release than the model's is not taken while the writer's is there.
        let want = m.jdk_release.clone();
        let same_release = |p: &Path| p.is_file() && !jdk_differs(want.as_deref(), p);
        if let Some(j) = &mut m.jdk {
            resolve(j, &same_release);
        }
        Ok(m)
    }

    /// The model's JDK release and the release of its `jdk` as read here, when the two are of
    /// different feature releases (`java.base` then is not the one Gradle compiled against).
    pub fn jdk_mismatch(&self) -> Option<(String, String)> {
        let want = self.jdk_release.as_deref()?;
        let have = portable::jdk_release(self.jdk.as_deref()?)?;
        jdk_differs(Some(want), self.jdk.as_deref()?).then(|| (want.to_string(), have))
    }

    /// The `failed` records by module: each project path, in order, with the (what, why) of its
    /// records, `what` without the path (`debugRuntimeClasspath`, `compileClasspath: g:n:v`,
    /// `greenlightModel` for a module whose task wrote nothing); and apart, those of the build as
    /// a whole (`Gradle`, `java.base`).
    pub fn failed_by_module(&self) -> FailedByModule<'_> {
        let mut modules: Vec<(&str, Vec<(&str, &str)>)> = Vec::new();
        let mut build = Vec::new();
        for (what, why) in &self.failed {
            if !what.starts_with(':') {
                build.push((what.as_str(), why.as_str()));
                continue;
            }
            let (path, rest) = what.split_once(' ').unwrap_or((what.as_str(), ""));
            match modules.iter_mut().find(|(p, _)| *p == path) {
                Some((_, list)) => list.push((rest, why.as_str())),
                None => modules.push((path, vec![(rest, why.as_str())])),
            }
        }
        modules.sort_by(|a, b| a.0.cmp(b.0));
        FailedByModule { modules, build }
    }

    /// The project paths of the modules with `failed` records, in order.
    pub fn incomplete_modules(&self) -> Vec<&str> {
        self.failed_by_module().modules.into_iter().map(|(p, _)| p).collect()
    }

    /// The first Gradle binary-store / missing-target-nodes edge failure recorded in `failed`,
    /// if any (#220).
    pub fn first_binary_store_edge_error(&self) -> Option<BinaryStoreEdgeError> {
        self.failed.iter().find_map(|(what, why)| BinaryStoreEdgeError::parse(what, why))
    }
}

/// [`Model::failed_by_module`].
#[derive(Debug, Default, PartialEq)]
pub struct FailedByModule<'a> {
    /// Each module's project path and the (what, why) of its `failed` records.
    pub modules: Vec<(&'a str, Vec<(&'a str, &'a str)>)>,
    /// The `failed` records of the build as a whole.
    pub build: Vec<(&'a str, &'a str)>,
}

/// A Gradle binary-store / missing-target-nodes dependency-graph error (#220), extracted from a
/// model's `failed` records (`IllegalStateException: Edge '...' -> ... has no target nodes.`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryStoreEdgeError {
    /// The Gradle project path of the failing configuration (e.g. `":included:lib"`).
    pub project: String,
    /// The configuration name (e.g. `"debugRuntimeClasspath"`).
    pub configuration: String,
    /// The edge reported by Gradle, e.g.
    /// `"'project :included:lib' (debugRuntimeElements) -> androidx.transition:transition:1.6.0"`.
    pub edge: String,
    /// The target coordinate/node on the right-hand side of `->`, if present.
    pub target: Option<String>,
}

impl BinaryStoreEdgeError {
    /// Parse a binary-store missing-target-nodes edge error from one `failed` record `(what, why)`.
    pub fn parse(what: &str, why: &str) -> Option<Self> {
        let end = why.find(" has no target nodes")?;
        let before = &why[..end];
        let start = before.rfind("Edge ")?;
        let edge = before[start + "Edge ".len()..].trim();
        if edge.is_empty() {
            return None;
        }
        let (project, configuration) = project_and_config(what, why)?;
        let target = edge
            .split_once(" -> ")
            .map(|(_, rhs)| rhs.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Some(Self { project, configuration, edge: edge.to_string(), target })
    }

    /// A targeted Gradle command to inspect the failing configuration and edge directly.
    pub fn diagnostic_command(&self, wrapper: &str) -> String {
        let task = |name: &str| {
            if self.project == ":" {
                format!(":{name}")
            } else {
                format!("{}:{name}", self.project)
            }
        };
        match &self.target {
            Some(dep) => format!(
                "{wrapper} {} --configuration {} --dependency {}",
                gradle::quote(&task("dependencyInsight")),
                gradle::quote(&self.configuration),
                gradle::quote(dep),
            ),
            None => format!(
                "{wrapper} {} --configuration {}",
                gradle::quote(&task("dependencies")),
                gradle::quote(&self.configuration),
            ),
        }
    }
}

pub(crate) fn default_wrapper() -> &'static str {
    if cfg!(windows) { r".\gradlew.bat" } else { "./gradlew" }
}

fn project_and_config(what: &str, why: &str) -> Option<(String, String)> {
    // A compile provider can fail while Gradle resolves its *runtime* graph. Keep the
    // requesting module in the failure record, but diagnose the graph Gradle named.
    let requested = what.split_once(' ').filter(|(project, _)| project.starts_with(':'));
    let graph = why.split_once(" has no target nodes")?.0.rsplit_once("configuration '")
        .and_then(|(_, tail)| tail.split_once('\''))
        .and_then(|(path, _)| path.rsplit_once(':'))
        .filter(|(path, config)| (path.is_empty() || path.starts_with(':')) && !config.is_empty());
    if let Some((path, config)) = graph {
        let project = if path.is_empty() { ":" } else { path };
        // Gradle may print a build-local path, omitting the composite's prefix.
        let qualified = requested.map(|(p, _)| p).filter(|p| p.ends_with(project)).unwrap_or(project);
        return Some((qualified.to_string(), config.to_string()));
    }
    let (project, rest) = requested?;
    let config = rest.split(':').next()?.trim();
    (!config.is_empty()).then(|| (project.to_string(), config.to_string()))
}

/// `names` joined by commas, the first `cap` of them: ":a, :b, :c and 4 more".
pub fn some_names(names: &[&str], cap: usize) -> String {
    let shown = names.iter().take(cap).copied().collect::<Vec<_>>().join(", ");
    if names.len() > cap { format!("{shown} and {} more", names.len() - cap) } else { shown }
}

/// One `failed` record's why, short: its first message and its root cause, when it has causes
/// (`model` records the chain as "A; caused by: B; caused by: C").
pub fn brief_why(why: &str) -> String {
    match (why.split_once("; caused by: "), why.rsplit_once("; caused by: ")) {
        (Some((first, _)), Some((_, root))) if why.matches("; caused by: ").count() > 1 => {
            format!("{} … caused by: {}", gradle::shorten(first, 120), gradle::shorten(root, 120))
        }
        _ => gradle::shorten(why, 200),
    }
}

impl Model {

    /// The model file's text, its paths under this process's Gradle user home, Android SDK and
    /// JDK written with placeholders.
    pub fn write(&self) -> String {
        self.write_with(&portable::Homes::from_env())
    }

    /// The model file's text, its paths under the directories of `homes` written with
    /// placeholders (`portable::Homes::none()`: every path as it is).
    pub fn write_with(&self, homes: &portable::Homes) -> String {
        let path = |p: &Path| homes.portable(p);
        let rel_or_port = |s: &str| {
            let p = Path::new(s);
            if p.is_absolute() { homes.portable(p) } else { s.to_string() }
        };
        let mut out = format!(
            "{HEADER}\t{VERSION}\n# Written by `greenlight model`; do not edit. The format is described in greenlight's src/model/mod.rs.\n"
        );
        out.push_str(&format!("key\t{}\n", self.key));
        for (name, hash) in &self.key_files {
            out.push_str(&format!("key-file\t{hash}\t{name}\n"));
        }
        for (name, dir) in homes.records() {
            out.push_str(&format!("home\t{name}\t{dir}\n"));
        }
        if let Some(j) = &self.jdk {
            out.push_str(&format!("jdk\t{}\n", path(j)));
        }
        if let Some(r) = &self.jdk_release {
            out.push_str(&format!("jdk-release\t{r}\n"));
        }
        for a in &self.artifacts {
            out.push_str(&format!("artifact\t{}\t{}\n", a.coordinates, path(&a.path)));
        }
        for a in &self.lib_manifests {
            out.push_str(&format!("lib-manifest\t{}\t{}\n", a.coordinates, path(&a.path)));
        }
        for a in &self.lint_jars {
            out.push_str(&format!("lint-jar\t{}\t{}\n", a.coordinates, path(&a.path)));
        }
        for m in &self.modules {
            out.push_str(&format!("module\t{}\t{}\n", m.path, m.dir));
            if let Some(k) = &m.kind {
                out.push_str(&format!("kind\t{k}\n"));
            }
            if let Some(v) = &m.agp {
                out.push_str(&format!("agp\t{v}\n"));
            }
            if m.gradle_plugin {
                out.push_str("gradle-plugin\n");
            }
            if m.min_sdk.is_some() || m.target_sdk.is_some() || m.compile_sdk.is_some() {
                let min = m.min_sdk.map(|n| n.to_string()).unwrap_or_default();
                let target = m.target_sdk.map(|n| n.to_string()).unwrap_or_default();
                if let Some(c) = m.compile_sdk {
                    out.push_str(&format!("sdk\t{min}\t{target}\t{c}\n"));
                } else {
                    out.push_str(&format!("sdk\t{min}\t{target}\n"));
                }
            }
            for (scope, min, target) in &m.variant_sdks {
                let min = min.map(|n| n.to_string()).unwrap_or_default();
                let target = target.map(|n| n.to_string()).unwrap_or_default();
                out.push_str(&format!("variant-sdk\t{scope}\t{min}\t{target}\n"));
            }
            if !m.res_configs.is_empty() {
                out.push_str(&format!("res-config\t{}\n", m.res_configs.join(" ")));
            }
            for b in &m.boot {
                out.push_str(&format!("boot\t{}\n", path(b)));
            }
            if !m.project_deps.is_empty() {
                out.push_str(&format!("project-deps\t{}\n", m.project_deps.join(" ")));
            }
            if !m.test_project_deps.is_empty() {
                out.push_str(&format!("test-project-deps\t{}\n", m.test_project_deps.join(" ")));
            }
            for (name, ids) in &m.classpaths {
                out.push_str(&format!("classpath\t{name}\t{}\n", write_ids(ids)));
            }
            for (name, deps) in &m.classpath_projects {
                out.push_str(&format!("classpath-projects\t{name}\t{}\n", deps.join(" ")));
            }
            if let Some(ns) = &m.namespace {
                out.push_str(&format!("namespace\t{ns}\n"));
            }
            if let Some(what) = &m.codegen {
                out.push_str(&format!("codegen\t{}\n", what.join(" ")));
            }
            if let Some(what) = &m.variant_api {
                out.push_str(&format!("variant-api\t{}\n", what.join(" ")));
            }
            for (name, ids) in &m.manifests {
                out.push_str(&format!("manifest-set\t{name}\t{}\n", write_ids(ids)));
            }
            if let Some(ids) = &m.lint_jars {
                out.push_str(&format!("lint-jar-set\t{}\n", write_ids(ids)));
            }
            for (conf, kind, dep) in &m.declared {
                out.push_str(&format!("declared-dep\t{conf}\t{kind}\t{dep}\n"));
            }
            for a in &m.lint_check_jars {
                out.push_str(&format!("lint-checks-jar\t{}\t{}\n", a.coordinates, path(&a.path)));
            }
            for p in &m.placeholders {
                out.push_str(&format!("placeholder\t{}\t{}\t{}\n", p.scope, p.name, p.value));
            }
            for g in &m.res_values {
                out.push_str(&format!("res-value\t{}\t{}\t{}\t{}\n", g.scope, g.kind, g.name, g.value));
            }
            for g in &m.build_config_fields {
                out.push_str(&format!("build-config-field\t{}\t{}\t{}\t{}\n", g.scope, g.kind, g.name, g.value));
            }
            for (name, flag) in [
                ("warningsAsErrors", m.lint.warnings_as_errors),
                ("ignoreWarnings", m.lint.ignore_warnings),
                ("checkAllWarnings", m.lint.check_all_warnings),
                ("ignoreTestSources", m.lint.ignore_test_sources),
                ("ignoreTestFixturesSources", m.lint.ignore_test_fixtures_sources),
                ("checkTestSources", m.lint.check_test_sources),
                ("checkDependencies", m.lint.check_dependencies),
                ("abortOnError", m.lint.abort_on_error),
                ("checkReleaseBuilds", m.lint.check_release_builds),
            ] {
                if let Some(v) = flag {
                    out.push_str(&format!("lint-flag\t{name}\t{v}\n"));
                }
            }
            for (name, list) in [
                ("disable", &m.lint.disable),
                ("enable", &m.lint.enable),
                ("checkOnly", &m.lint.check_only),
                ("informational", &m.lint.informational),
                ("warning", &m.lint.warning),
                ("error", &m.lint.error),
                ("fatal", &m.lint.fatal),
            ] {
                if !list.is_empty() {
                    out.push_str(&format!("lint-list\t{name}\t{}\n", list.join(" ")));
                }
            }
            for c in &m.lint.lint_config {
                out.push_str(&format!("lint-file\tlintConfig\t{}\n", rel_or_port(c)));
            }
            if let Some(b) = &m.lint.baseline {
                out.push_str(&format!("lint-file\tbaseline\t{}\n", rel_or_port(b)));
            }
            if let Some(v) = m.vector_support_lib {
                out.push_str(&format!("vector-support\t{v}\n"));
            }
            if let Some(v) = m.desugaring {
                if m.desugaring_libs.is_empty() {
                    out.push_str(&format!("desugar\t{v}\n"));
                } else {
                    out.push_str(&format!("desugar\t{v}\t{}\n", m.desugaring_libs.join(" ")));
                }
            }
            if let Some(v) = m.java_source {
                out.push_str(&format!("java-source\t{v}\n"));
            }
            for sd in &m.source_dirs {
                out.push_str(&format!("src-dir\t{}\t{}\t{}\n", sd.set, sd.kind, rel_or_port(&sd.path)));
            }
            for sd in &m.jvm_source_dirs {
                out.push_str(&format!("jvm-src-dir\t{}\t{}\t{}\n", sd.set, sd.kind, rel_or_port(&sd.path)));
            }
            for dm in &m.detekt {
                for c in &dm.config {
                    out.push_str(&format!("detekt-config\t{}\t{}\n", dm.task, rel_or_port(c)));
                }
                for inc in &dm.includes {
                    out.push_str(&format!("detekt-include\t{}\t{inc}\n", dm.task));
                }
                for ex in &dm.excludes {
                    out.push_str(&format!("detekt-exclude\t{}\t{ex}\n", dm.task));
                }
                if let Some(v) = dm.build_upon_default_config {
                    out.push_str(&format!("detekt-flag\t{}\tbuildUponDefaultConfig\t{v}\n", dm.task));
                }
                if let Some(v) = dm.all_rules {
                    out.push_str(&format!("detekt-flag\t{}\tallRules\t{v}\n", dm.task));
                }
                if let Some(v) = dm.enabled {
                    out.push_str(&format!("detekt-flag\t{}\tenabled\t{v}\n", dm.task));
                }
                for bt in &dm.ignored_build_types {
                    out.push_str(&format!("detekt-ignored-build-type\t{}\t{bt}\n", dm.task));
                }
                for fl in &dm.ignored_flavors {
                    out.push_str(&format!("detekt-ignored-flavor\t{}\t{fl}\n", dm.task));
                }
                for vr in &dm.ignored_variants {
                    out.push_str(&format!("detekt-ignored-variant\t{}\t{vr}\n", dm.task));
                }
                if let Some(b) = &dm.baseline {
                    out.push_str(&format!("detekt-baseline\t{}\t{}\n", dm.task, rel_or_port(b)));
                }
            }
        }
        for (what, why) in &self.failed {
            out.push_str(&format!("failed\t{what}\t{why}\n"));
        }
        out
    }
}

/// Reads the lint `IssueRegistry` class names advertised by a library `lint.jar` (from
/// `META-INF/services/com.android.tools.lint.client.api.IssueRegistry` and `META-INF/MANIFEST.MF`
/// `Lint-Registry-v2:` / `Lint-Registry:`). Returns an empty list if the jar cannot be read.
pub fn lint_jar_registries(path: &Path) -> Vec<String> {
    let Ok(file) = std::fs::File::open(path) else { return Vec::new() };
    let Ok(meta) = file.metadata() else { return Vec::new() };
    let Ok(zip) = crate::classpath::zip::Zip::open(crate::classpath::zip::Store::File(file, meta.len())) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut inflated = 0u64;
    let service = b"META-INF/services/com.android.tools.lint.client.api.IssueRegistry";
    let manifest = b"META-INF/MANIFEST.MF";
    let targets: Vec<(u32, bool)> = zip
        .entries()
        .filter_map(|(at, name)| {
            if name == service {
                Some((at, true))
            } else if name.eq_ignore_ascii_case(manifest) {
                Some((at, false))
            } else {
                None
            }
        })
        .collect();
    for (at, is_service) in targets {
        let Ok(bytes) = zip.read(at, &mut inflated) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        if is_service {
            for line in text.lines() {
                let s = line.split('#').next().unwrap_or("").trim();
                if !s.is_empty() && !out.iter().any(|x| x == s) {
                    out.push(s.to_string());
                }
            }
        } else {
            // Unfold JAR manifest continuation lines (lines beginning with a single space).
            let mut unfolded = Vec::<String>::new();
            for line in text.lines() {
                let line = line.trim_end_matches('\r');
                if let Some(cont) = line.strip_prefix(' ') {
                    if let Some(last) = unfolded.last_mut() {
                        last.push_str(cont);
                    }
                } else {
                    unfolded.push(line.to_string());
                }
            }
            for line in unfolded {
                if let Some((k, v)) = line.split_once(':') {
                    if k.eq_ignore_ascii_case("Lint-Registry-v2") || k.eq_ignore_ascii_case("Lint-Registry") {
                        let cls = v.trim();
                        if !cls.is_empty() && !out.iter().any(|x| x == cls) {
                            out.push(cls.to_string());
                        }
                    }
                }
            }
        }
    }
    out.sort();
    out
}

impl Model {

    /// Every module's classpaths as one, each file once, in an order that does not depend on how
    /// Gradle was run. The resolver takes the first file that has a class, so: the platform first,
    /// as on a boot classpath (android.jar, the newest compile SDK first, then the JDK), then the
    /// libraries by name, a library's newest version first, as Gradle itself would pick it.
    ///
    /// A library that only modules of Gradle plugins ([`Module::gradle_plugin`]: a plugin build's,
    /// typed against AGP, KGP and what they bring) have at some version is left out when the other
    /// modules have that library too: their code is compiled against their versions, and a plugin
    /// build's newer one would come first and stand in for them.
    pub fn union_classpath(&self) -> Vec<PathBuf> {
        let mut seen: HashSet<&Path> = HashSet::new();
        let mut out = Vec::new();
        let mut boot: Vec<&PathBuf> = self.modules.iter().flat_map(|m| &m.boot).collect();
        boot.sort_by(|a, b| platform_of(b).cmp(&platform_of(a)).then_with(|| a.cmp(b)));
        let plugins_only = self.plugin_only_versions();
        let mut libs: Vec<&Artifact> = self.artifacts.iter().enumerate().filter(|(i, _)| !plugins_only.contains(i)).map(|(_, a)| a).collect();
        libs.sort_by(|a, b| {
            let (an, av) = split_version(&a.coordinates);
            let (bn, bv) = split_version(&b.coordinates);
            an.cmp(bn).then_with(|| compare_versions(bv, av)).then_with(|| a.path.cmp(&b.path))
        });
        for p in boot.into_iter().chain(self.jdk.as_ref()).chain(libs.into_iter().map(|a| &a.path)) {
            if seen.insert(p) {
                out.push(p.clone());
            }
        }
        out
    }

    /// The artifacts (indices into `artifacts`) that only modules of Gradle plugins have, of a
    /// library (`group:name`) other modules have at a version of their own.
    fn plugin_only_versions(&self) -> HashSet<usize> {
        if !self.modules.iter().any(|m| m.gradle_plugin) {
            return HashSet::new();
        }
        let ids = |plugin: bool| -> HashSet<usize> {
            self.modules.iter().filter(|m| m.gradle_plugin == plugin).flat_map(|m| m.classpaths.iter().flat_map(|(_, ids)| ids.iter().copied())).collect()
        };
        let (app, plugins) = (ids(false), ids(true));
        let library = |i: usize| self.artifacts.get(i).map(|a| split_version(&a.coordinates)).filter(|(_, v)| !v.is_empty()).map(|(name, _)| name);
        let app_libraries: HashSet<&str> = app.iter().filter_map(|&i| library(i)).collect();
        plugins.into_iter().filter(|i| !app.contains(i) && library(*i).is_some_and(|name| app_libraries.contains(name))).collect()
    }

    /// Active non-test Android variant names for module `m` given optional CLI/config selectors.
    /// Defaults to debug variants (`*Debug` / `debug`), falling back to all non-test variants
    /// recorded in the model when no debug variant exists (e.g. a `--build-type release` model).
    pub fn active_variants<'a>(&self, m: &'a Module, selected_variant: Option<&str>, selected_build_type: Option<&str>) -> Vec<&'a str> {
        let mut all: Vec<&'a str> = Vec::new();
        for (cfg_name, _) in &m.classpaths {
            if is_test_name(cfg_name) {
                continue;
            }
            let Some(v) = cfg_name.strip_suffix("CompileClasspath") else { continue };
            if v.is_empty() || is_test_name(v) || all.iter().any(|x| x.eq_ignore_ascii_case(v)) {
                continue;
            }
            all.push(v);
        }
        if all.is_empty() {
            return all;
        }
        if let Some(want) = selected_variant {
            let matched: Vec<&'a str> = all.iter().copied().filter(|v| v.eq_ignore_ascii_case(want)).collect();
            return matched;
        }
        if let Some(bt) = selected_build_type {
            let bt_low = bt.to_ascii_lowercase();
            let matched: Vec<&'a str> = all.iter().copied().filter(|v| camel_words(v).last().is_some_and(|w| w == &bt_low)).collect();
            return matched;
        }
        let debug: Vec<&'a str> = all.iter().copied().filter(|v| camel_words(v).last().is_some_and(|w| w == "debug")).collect();
        if !debug.is_empty() { debug } else { all }
    }

    /// Whether `rel` belongs to a non-main, non-test variant source set of an Android module that
    /// none of the module's active variants build (for example `src/release/…` during a debug run).
    pub fn source_set_inactive_for_lint(&self, rel: &str, selected_variant: Option<&str>, selected_build_type: Option<&str>) -> bool {
        let Some((m, sd)) = self.source_dir_for_file(rel) else { return false };
        if sd.set == "main" || is_test_name(&sd.set) {
            return false;
        }
        let active = self.active_variants(m, selected_variant, selected_build_type);
        if active.is_empty() {
            return false;
        }
        !active.iter().any(|v| variant_builds_set(v, &sd.set))
    }
}

/// Whether a configuration or source set name is a test set (`test`, `testDebug`, `androidTest`,
/// `debugUnitTest…`, `testFixtures`), by camelCase word boundary (so `latest` / `contest` are not).
pub fn is_test_name(name: &str) -> bool {
    camel_words(name).iter().any(|w| w == "test")
}

/// `freeStagingDebug` → `["free", "staging", "debug"]`.
pub fn camel_words(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in s.chars() {
        if c.is_ascii_uppercase() || out.is_empty() {
            out.push(String::new());
        }
        out.last_mut().unwrap().push(c.to_ascii_lowercase());
    }
    out
}

/// Whether variant `variant` (e.g. `freeStagingDebug`) builds source set `set` (`main`, `debug`,
/// `free`, `freeStaging`, `freeStagingDebug`).
pub fn variant_builds_set(variant: &str, set: &str) -> bool {
    if set == "main" {
        return true;
    }
    let vw = camel_words(variant);
    let sw = camel_words(set);
    !sw.is_empty() && vw.windows(sw.len()).any(|w| w == sw.as_slice())
}

/// The platform level in an SDK path (`…/platforms/android-36.1/android.jar` → `(36, 1)`).
fn platform_of(p: &Path) -> (u32, u32) {
    let Some(name) = p.parent().and_then(|d| d.file_name()).and_then(|n| n.to_str()) else { return (0, 0) };
    let Some(level) = name.strip_prefix("android-") else { return (0, 0) };
    let mut parts = level.split(|c: char| !c.is_ascii_digit()).map(|s| s.parse().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

fn split_version(coordinates: &str) -> (&str, &str) {
    match coordinates.rsplit_once(':') {
        Some((name, version)) if !coordinates.starts_with("file:") => (name, version),
        _ => (coordinates, ""),
    }
}

/// Maven-like order: numbers as numbers, and a qualifier (`-alpha01`, `-rc1`) before the release.
fn compare_versions(a: &str, b: &str) -> Ordering {
    let split = |v: &str| -> Vec<String> { v.split(['.', '-', '+', '_']).map(str::to_string).collect() };
    let (a, b) = (split(a), split(b));
    for i in 0..a.len().max(b.len()) {
        let number = |s: Option<&String>| s.map(|s| s.parse::<u64>().ok());
        let ord = match (number(a.get(i)), number(b.get(i))) {
            (Some(Some(x)), Some(Some(y))) => x.cmp(&y),
            (Some(Some(_)), Some(None)) => Ordering::Greater,
            (Some(None), Some(Some(_))) => Ordering::Less,
            (Some(None), Some(None)) => a[i].cmp(&b[i]),
            // One ran out: `1.0.1` is after `1.0`, `1.0-rc1` before it.
            (Some(Some(_)), None) => Ordering::Greater,
            (Some(None), None) => Ordering::Less,
            (None, Some(Some(_))) => Ordering::Less,
            (None, Some(None)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    Ordering::Equal
}

fn parse_ids(s: &str, count: usize) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    for part in s.split(' ').filter(|p| !p.is_empty()) {
        let (from, to) = match part.split_once('-') {
            Some((a, b)) => (a.parse().ok()?, b.parse().ok()?),
            None => {
                let n: usize = part.parse().ok()?;
                (n, n)
            }
        };
        if from > to || to >= count {
            return None;
        }
        out.extend(from..=to);
    }
    Some(out)
}

fn write_ids(ids: &[usize]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < ids.len() {
        let mut j = i;
        while j + 1 < ids.len() && ids[j + 1] == ids[j] + 1 {
            j += 1;
        }
        parts.push(if j == i { ids[i].to_string() } else { format!("{}-{}", ids[i], ids[j]) });
        i = j + 1;
    }
    parts.join(" ")
}

/// Gives the type rules their libraries from the project's model, when the configuration and the
/// command line name no classpath. A model that is absent, unreadable or older than the build
/// files adds nothing and one warning: the run goes on with library types unknown.
pub fn apply(cfg: &mut Config) {
    apply_read(cfg, None);
}

/// Read the model synchronously when present (`cmd_check` attaches its Gradle metadata before `Engine::new`).
pub fn read_now(root: &Path) -> Read {
    read(root)
}

/// What `apply` reads (the model, checked against the build files, whose walk takes a while in a
/// large build), read on another thread while the run is set up. `None` when there is no model
/// to read.
pub fn read_ahead(cfg: &Config) -> Option<std::thread::JoinHandle<Read>> {
    if !cfg.root.join(MODEL_FILE).is_file() {
        return None;
    }
    let root = cfg.root.clone();
    std::thread::Builder::new().spawn(move || read(&root)).ok()
}

/// `apply`, with what `read_ahead` read, if anything.
pub fn apply_read(cfg: &mut Config, ahead: Option<std::thread::JoinHandle<Read>>) {
    if cfg.classpath_given || !cfg.classpath.is_empty() {
        // Still attach a fresh model if one is present, without touching classpath or warnings.
        if cfg.model.is_none() {
            if let Some(m) = match ahead.map(|h| h.join()) {
                Some(Ok((_, model, _))) => model,
                _ if cfg.root.join(MODEL_FILE).is_file() => read(&cfg.root).1,
                _ => None,
            } {
                cfg.model = Some(m);
            }
        }
        return;
    }
    let (classpath, model, warnings) = match ahead.map(|h| h.join()) {
        Some(Ok(r)) => r,
        _ => read(&cfg.root),
    };
    cfg.warnings.extend(warnings);
    if let Some(classpath) = classpath {
        cfg.classpath = classpath;
    }
    if let Some(model) = model {
        cfg.model = Some(model);
    }
}

/// Attach a fresh model silently when no semantic type rules are active (so checks that read
/// `Model::depends_on` or manifests can use it without warning when no model exists).
pub fn apply_model_only(cfg: &mut Config, ahead: Option<std::thread::JoinHandle<Read>>) {
    if cfg.model.is_some() {
        return;
    }
    let model = match ahead.map(|h| h.join()) {
        Some(Ok((_, model, _))) => model,
        _ if cfg.root.join(MODEL_FILE).is_file() => read(&cfg.root).1,
        _ => None,
    };
    if let Some(model) = model {
        cfg.model = Some(model);
    }
}

/// Why the project has no usable model (`--require-model`): what `read` warns of when it reads
/// none.
pub fn problem(root: &Path) -> String {
    let (_, model, warnings) = read(root);
    match (model, warnings.into_iter().next()) {
        (None, Some(w)) => w,
        _ => format!("no {MODEL_FILE}: run `greenlight model` (on the Gradle build) to make it"),
    }
}

/// How a model stands to the build files as they are now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Staleness {
    Fresh,
    /// Each changed build file (`files`) is one module's own. Out of date is the model's part for
    /// the directories `dirs`: those modules, the modules under them (a parent's script can
    /// configure its children) and every module that depends on one of them, whose classpaths
    /// take in what those export.
    Modules { files: Vec<String>, dirs: Vec<String> },
    /// A file every module may depend on changed (settings, a version catalog, the root's script
    /// or properties, a script plugin, the wrapper, build logic). `files` is empty when the model
    /// does not say what it was made of: one written before 0.2.4, or with another key.
    Global { files: Vec<String> },
}

impl Staleness {
    /// "`a/build.gradle.kts` and 2 more changed", for a message.
    fn changed(files: &[String]) -> String {
        match files {
            [] => "the build files changed".into(),
            [one] => format!("{one} changed"),
            [first, rest @ ..] => format!("{first} and {} more changed", rest.len()),
        }
    }

    /// What `read` warns of for a model that is not read because it is out of date.
    fn warning(&self) -> String {
        let why = match self {
            Staleness::Global { files } | Staleness::Modules { files, .. } if !files.is_empty() => format!("{} since it was made", Staleness::changed(files)),
            _ => "the build files changed since it was made".to_string(),
        };
        format!("{MODEL_FILE} is out of date ({why}): library types are unknown; run `greenlight model`")
    }

    /// "3 modules (a, b, c)", the first few named.
    fn modules(dirs: &[String]) -> String {
        let shown: Vec<&str> = dirs.iter().take(6).map(String::as_str).collect();
        let more = if dirs.len() > shown.len() { format!(", and {} more", dirs.len() - shown.len()) } else { String::new() };
        format!("{} module{} ({}{more})", dirs.len(), if dirs.len() == 1 { "" } else { "s" }, shown.join(", "))
    }
}

/// How `model` stands to the build files of `now`.
pub fn staleness(model: &Model, now: &key::Snapshot) -> Staleness {
    if model.key == now.key() {
        return Staleness::Fresh;
    }
    let files = key::changed(&model.key_files, &now.hashes);
    if model.key_files.is_empty() || files.is_empty() {
        return Staleness::Global { files: Vec::new() };
    }
    let global: Vec<String> = files.iter().filter(|f| now.confined_to(f).is_none()).cloned().collect();
    if !global.is_empty() {
        return Staleness::Global { files: global };
    }
    let mut dirs: BTreeSet<String> = files.iter().filter_map(|f| now.confined_to(f)).map(str::to_string).collect();
    let under = |dir: &str, top: &str| dir == top || dir.strip_prefix(top).is_some_and(|r| r.starts_with('/'));
    // The modules there, and their children by directory or by project path.
    let mut stale: Vec<bool> = model.modules.iter().map(|m| dirs.iter().any(|d| under(&m.dir, d))).collect();
    let tops: Vec<String> = model.modules.iter().zip(&stale).filter(|(_, &s)| s).map(|(m, _)| format!("{}:", m.path)).collect();
    for (m, s) in model.modules.iter().zip(&mut stale) {
        *s |= tops.iter().any(|t| m.path.starts_with(t.as_str()));
    }
    // And whatever depends on one of them, through its own classpaths or its tests'.
    loop {
        let paths: HashSet<&str> = model.modules.iter().zip(&stale).filter(|(_, &s)| s).map(|(m, _)| m.path.as_str()).collect();
        let mut grew = false;
        for (m, s) in model.modules.iter().zip(&mut stale) {
            if !*s && m.project_deps.iter().chain(&m.test_project_deps).any(|d| paths.contains(d.as_str())) {
                *s = true;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    dirs.extend(model.modules.iter().zip(&stale).filter(|(_, &s)| s).map(|(m, _)| m.dir.clone()));
    Staleness::Modules { files, dirs: dirs.into_iter().collect() }
}

/// What a run took of `.greenlight/model` before its engine was made ([`attach_for_run`]), and
/// what it is to warn of about it once it knows which rules are on.
#[derive(Debug, Default)]
pub struct ForRun {
    /// A model file is on disk (read, or found out of date or unreadable).
    pub model_file: bool,
    /// No classpath was given (`--classpath` or greenlight.toml): the run's libraries are the
    /// model's, if it has any.
    pub from_model: bool,
    /// About the model and its libraries: absent, unreadable, out of date, incomplete.
    pub warnings: Vec<String>,
}

impl ForRun {
    /// What to warn of when a rule on needs types: what is wrong with the libraries, when they
    /// are the model's.
    pub fn types_warnings(self) -> Vec<String> {
        if self.from_model {
            self.warnings
        } else {
            Vec::new()
        }
    }
}

/// [`read_for`], and what a run takes of it before its engine is made: the model, and with types
/// on and no classpath given, its classpath too, so that every check is configured with the
/// libraries the run reads (#209: a check that keeps `RuleConfig::classpath` from `configure` saw
/// none in a run with a model and no `--classpath`, while the lint hand-off gave its ids to
/// greenlight). Every command that makes an engine of the project's configuration (`check`,
/// `baseline`, `parity`, `rules --lint-handoff`) goes through here, and the engine is not given
/// libraries after it is made (`Engine::run` checks that in a debug build).
///
/// The warnings wait for the caller, which shows them once it knows a rule on needs types: with
/// no model file, that there is none (in a Gradle build with no classpath given), as
/// [`apply`] warns.
pub fn attach_for_run(cfg: &mut Config) -> ForRun {
    let from_model = !cfg.classpath_given && cfg.classpath.is_empty();
    let Some((classpath, model, warnings)) = read_for(cfg) else {
        let warnings = if from_model { read(&cfg.root).2 } else { Vec::new() };
        return ForRun { model_file: false, from_model, warnings };
    };
    if cfg.model.is_none() {
        cfg.model = model;
    }
    // `--no-types` reads no library: `Engine::new` would drop it, and count it as dropped (which
    // turns off the checks that read it outside the second pass).
    if let (true, true, Some(classpath)) = (from_model, cfg.types_enabled, classpath) {
        cfg.classpath = classpath;
    }
    ForRun { model_file: true, from_model, warnings }
}

/// What `check` does about the model on disk, by `cfg.stale_model` (see
/// [`crate::config::StaleModel`]): what it read, `None` when there is no model file. A model out
/// of date for some modules only is kept, and those modules' directories put in
/// `cfg.stale_modules`. Whether the run then stops, or goes on with a warning, depends on whether
/// a rule on needs the model, which is known only once the engine is made: that is [`settle`]'s,
/// from what this leaves in `cfg.stale`.
pub fn read_for(cfg: &mut Config) -> Option<Read> {
    use crate::config::{StaleModel, StaleNote};
    if !cfg.root.join(MODEL_FILE).is_file() {
        return None;
    }
    let (read, staleness, incomplete) = read_staleness(&cfg.root, cfg.libraries.as_deref());
    cfg.model_incomplete = incomplete;
    let root = gradle::quote(&cfg.root.display().to_string());
    // `only_stale`: the change is confined to some modules, which `model --only-stale` re-resolves.
    let fix = |only_stale: bool| {
        let how = if only_stale { format!("greenlight model --only-stale {root} (those modules only)") } else { format!("greenlight model {root}") };
        format!("\n  To bring it up to date: {how}\n  To check without it this once: --stale-model drop (a warning; the rules that need library types then find less), or --no-types")
    };
    match staleness {
        None | Some(Staleness::Fresh) => Some(read),
        // As it was before 0.2.4: no model, and a warning when a rule needs types.
        Some(stale) if cfg.stale_model == StaleModel::Drop => Some((None, None, vec![stale.warning()])),
        Some(Staleness::Global { files }) => {
            let why = if files.is_empty() {
                "the build files changed since it was made, or an older greenlight made it".to_string()
            } else {
                format!("{} since it was made, which every module's libraries can depend on", Staleness::changed(&files))
            };
            // Not read: what else it says (lint options, source sets) comes from the build
            // scripts instead, as without a model.
            cfg.stale = Some(StaleNote::Fail {
                error: format!("{MODEL_FILE} is out of date: {why}.{}", fix(false)),
                warning: format!("{MODEL_FILE} is out of date ({why}): checked without it, as no rule on needs it; run `greenlight model`"),
            });
            Some((None, None, Vec::new()))
        }
        Some(Staleness::Modules { files, dirs }) => {
            let what = format!("{MODEL_FILE} is out of date for {}: {} since it was made", Staleness::modules(&dirs), Staleness::changed(&files));
            cfg.stale = Some(if cfg.stale_model == StaleModel::Fail || cfg.require_model {
                let by = if cfg.stale_model == StaleModel::Fail { "stale-model = \"fail\"" } else { "require-model" };
                StaleNote::Fail { error: format!("{what} ({by}).{}", fix(true)), warning: format!("{what}; no rule on needs it; run `greenlight model --only-stale`") }
            } else {
                StaleNote::Held(format!(
                    "{what}. There the rules that need types or the model are not judged and their baseline entries are held; run `greenlight model --only-stale {root}` to bring those modules up to date"
                ))
            });
            cfg.stale_modules = dirs;
            Some(read)
        }
    }
}

/// What [`read_for`] left in `cfg.stale`, once the run knows whether a rule on judges from the
/// model (`judges`: one needs types, or reads the model or the classpath, and types are on):
/// then a model out of date as a whole, or under `stale-model = "fail"`, stops the run (the
/// error); otherwise the run goes on, with a warning.
pub fn settle(cfg: &mut Config, judges: bool) -> Result<(), String> {
    use crate::config::StaleNote;
    match cfg.stale.take() {
        None => Ok(()),
        Some(StaleNote::Fail { error, .. }) if judges => Err(error),
        Some(StaleNote::Fail { warning, .. }) => {
            cfg.warnings.push(warning);
            Ok(())
        }
        Some(StaleNote::Held(warning)) => {
            if judges {
                cfg.warnings.push(warning);
            }
            Ok(())
        }
    }
}

/// The model's classpath, the parsed model if fresh, and the warnings about it.
pub type Read = (Option<Vec<PathBuf>>, Option<Arc<Model>>, Vec<String>);

/// A model out of date, wholly or for some modules, is not read: `check` itself goes through
/// [`read_for`], which keeps what is still good of it.
fn read(root: &Path) -> Read {
    match read_staleness(root, None) {
        (read, None | Some(Staleness::Fresh), _) => read,
        (_, Some(stale), _) => (None, None, vec![stale.warning()]),
    }
}

/// What the model file says, how it stands to the build files (`None` when it is absent or
/// unreadable), and why it is incomplete (libraries not on disk, placeholders unknown here, what
/// Gradle could not resolve), if it is. A model that is out of date is given all the same, for
/// the caller to judge. With `libraries`, a bundle `model --bundle` made, the libraries are read
/// from it alone.
fn read_staleness(root: &Path, libraries: Option<&Path>) -> (Read, Option<Staleness>, Option<String>) {
    let mut warnings = Vec::new();
    let path = root.join(MODEL_FILE);
    let unknown = "library types are unknown; run `greenlight model`";
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Without a Gradle build there is nothing to make a model from.
            if is_gradle_build(root) {
                warnings.push(format!("no {MODEL_FILE}: {unknown} (or pass --classpath)"));
            }
            return ((None, None, warnings), None, None);
        }
        Err(e) => {
            warnings.push(format!("{MODEL_FILE}: {e}: {unknown}"));
            return ((None, None, warnings), None, None);
        }
    };
    let (homes, parse): (_, fn(&str, &portable::Homes) -> Result<Model, String>) = match libraries {
        Some(dir) => (portable::Homes::bundle(dir).with_root(root), Model::parse_bundled),
        None => (portable::Homes::from_env().with_root(root), Model::parse_with),
    };
    let model = match parse(&text, &homes) {
        Ok(m) => m,
        Err(e) => {
            warnings.push(format!("{MODEL_FILE}: {e}: {unknown}"));
            return ((None, None, warnings), None, None);
        }
    };
    let staleness = staleness(&model, &key::Snapshot::of(root));
    let mut classpath = model.union_classpath();
    let mut notes = Vec::new();
    // What leaves library types unknown: `--require-model` fails on it.
    let mut missing = Vec::new();
    if let Some(dir) = libraries.filter(|d| !d.is_dir()) {
        missing.push(format!("its library bundle {} does not exist", dir.display()));
    }
    // Another JDK than Gradle's: its java.base is not the one the sources were compiled against.
    if let (Some((want, have)), Some(jdk)) = (model.jdk_mismatch(), &model.jdk) {
        classpath.retain(|p| p != jdk);
        notes.push(format!("it was made with Java {want}, and its JDK here, {}, is Java {have}, so java.base is left out", jdk.display()));
    }
    let all = classpath.len();
    // Gradle cleans its caches: a library of the model may since have gone.
    classpath.retain(|p| p.is_file());
    let gone = all - classpath.len();
    if gone > 0 {
        let where_ = match libraries {
            Some(dir) => format!("in the library bundle {}", dir.display()),
            None => "on disk".to_string(),
        };
        missing.push(format!("{gone} of its {all} libraries are not {where_}"));
    }
    let unknown_homes = unknown_placeholders(&model);
    if !unknown_homes.is_empty() {
        let names: Vec<String> = unknown_homes.iter().map(|n| format!("${n}")).collect();
        missing.push(format!("its paths start with {}, which {} not set here", names.join(" and "), if names.len() == 1 { "is" } else { "are" }));
    }
    // `greenlight model` exited 1 for it: making it again changes nothing until the build is fixed.
    let failed = model.failed.len();
    if failed > 0 {
        let modules = model.incomplete_modules();
        let at = match modules.len() {
            0 => String::new(),
            1..=5 => format!(" for {}", some_names(&modules, 5)),
            n => format!(" for {n} modules ({})", some_names(&modules, 5)),
        };
        missing.push(format!("Gradle could not resolve {failed} {}{at} when it was made", if failed == 1 { "thing" } else { "things" }));
    }
    let mut fix = match libraries {
        Some(dir) => format!("make the bundle again: `greenlight model --bundle {}`", dir.display()),
        None => "run `greenlight model`".to_string(),
    };
    if failed > 0 {
        fix = format!("fix the build's dependencies or repositories, then {fix}");
        for (what, why) in model.failed.iter().take(3) {
            fix.push_str(&format!("\n  {what}: {}", brief_why(why)));
        }
        if failed > 3 {
            fix.push_str(&format!("\n  … and {} more (the `failed` lines of {MODEL_FILE})", failed - 3));
        }
        if let Some(edge) = model.first_binary_store_edge_error() {
            fix.push_str(&format!(
                "\n  first missing-target-nodes edge ({} {}): {}\n  to inspect with Gradle directly: {}",
                edge.project,
                edge.configuration,
                edge.edge,
                edge.diagnostic_command(default_wrapper()),
            ));
        }
    }
    let incomplete = (!missing.is_empty()).then(|| format!("{MODEL_FILE} is incomplete ({}): {fix}", missing.join("; ")));
    notes.splice(0..0, missing);
    if !notes.is_empty() {
        warnings.push(format!("{MODEL_FILE} is incomplete ({}): some library types are unknown; {fix}", notes.join("; ")));
    }
    ((Some(classpath), Some(Arc::new(model)), warnings), Some(staleness), incomplete)
}

/// The placeholders the model's paths, as read, still start with (neither this machine nor the
/// writer's directory had the file), each once.
fn unknown_placeholders(model: &Model) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    let paths = model.jdk.iter().chain(model.artifacts.iter().chain(&model.lib_manifests).map(|a| &a.path)).chain(model.modules.iter().flat_map(|m| &m.boot));
    for name in paths.filter_map(|p| portable::unresolved(p)) {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Whether the JDK whose `java.base` is at `java_base` is of another feature release than `want`
/// (a `JAVA_VERSION`). Unknown when either is not known: then it does not differ.
fn jdk_differs(want: Option<&str>, java_base: &Path) -> bool {
    match (want, portable::jdk_release(java_base)) {
        (Some(want), Some(have)) => portable::java_feature(want) != portable::java_feature(&have),
        _ => false,
    }
}

fn is_gradle_build(root: &Path) -> bool {
    ["settings.gradle.kts", "settings.gradle", "build.gradle.kts", "build.gradle"].iter().any(|f| root.join(f).is_file())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn sample() -> Model {
        let art = |c: &str, p: &str| Artifact { coordinates: c.into(), path: p.into() };
        Model {
            key: "00112233445566778899aabbccddeeff".into(),
            jdk: Some("/jdk/jmods/java.base.jmod".into()),
            jdk_release: Some("21.0.2".into()),
            artifacts: vec![
                art("g:lib:1.2.0", "/c/lib-1.2.0.jar"),
                art("g:lib:1.10.0", "/c/lib-1.10.0.jar"),
                art("a:other:2.0", "/c/with space/other-2.0.jar"),
                art("file:local.jar", "/p/libs/local.jar"),
            ],
            lib_manifests: vec![
                art("androidx.core:core:1.13.0", "/c/core/AndroidManifest.xml"),
            ],
            lint_jars: Vec::new(),
            modules: vec![
                Module {
                    path: ":app".into(),
                    dir: "app".into(),
                    kind: Some("app".into()),
                    min_sdk: Some(24),
                    target_sdk: Some(35),
                    boot: vec!["/sdk/platforms/android-34/android.jar".into()],
                    project_deps: vec![":lib".into()],
                    classpaths: vec![("debugCompileClasspath".into(), vec![0, 1, 2, 3]), ("releaseCompileClasspath".into(), vec![2, 0])],
                    manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
                    placeholders: vec![
                        Placeholder { scope: "defaultConfig".into(), name: "appAuthority".into(), value: "com.example.app".into() },
                        Placeholder { scope: "flavor:paid".into(), name: "appAuthority".into(), value: "com.example.paid".into() },
                        Placeholder { scope: "buildType:debug".into(), name: "empty".into(), value: String::new() },
                    ],
                    res_values: vec![GeneratedField { scope: "defaultConfig".into(), kind: "string".into(), name: "api_host".into(), value: "example.com".into() }],
                    build_config_fields: vec![
                        GeneratedField { scope: "defaultConfig".into(), kind: "String".into(), name: "HOST".into(), value: "\"example.com\"".into() },
                        GeneratedField { scope: "buildType:release".into(), kind: "boolean".into(), name: "VERBOSE".into(), value: "false".into() },
                    ],
                    ..Module::default()
                },
                Module {
                    path: ":lib".into(),
                    dir: "lib".into(),
                    kind: Some("lib".into()),
                    min_sdk: Some(24),
                    target_sdk: None,
                    boot: vec!["/sdk/platforms/android-36/android.jar".into()],
                    project_deps: vec![],
                    classpaths: vec![("debugCompileClasspath".into(), vec![])],
                    manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                    ..Module::default()
                },
            ],
            failed: vec![(":lib debugCompileClasspath".into(), "not found".into())],
            ..Model::default()
        }
    }

    #[test]
    fn written_models_read_back() {
        let m = sample();
        let none = portable::Homes::none();
        let text = m.write_with(&none);
        assert!(text.starts_with("greenlight-model\t2\n"));
        assert!(text.contains("classpath\tdebugCompileClasspath\t0-3\n"));
        assert!(text.contains("classpath\treleaseCompileClasspath\t2 0\n"));
        assert_eq!(Model::parse_with(&text, &none).unwrap(), m);
    }

    #[test]
    fn paths_are_written_with_placeholders_and_read_under_the_readers_homes() {
        let env = |vars: &'static [(&'static str, &'static str)]| move |n: &str| vars.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string());
        let ci = portable::Homes::from_lookup(env(&[("GRADLE_USER_HOME", "/c"), ("ANDROID_HOME", "/sdk"), ("JAVA_HOME", "/jdk")]), false).with_root(Path::new("/p"));
        let m = sample();
        let text = m.write_with(&ci);
        for line in [
            // What the writer had, after the key.
            "key\t00112233445566778899aabbccddeeff\nhome\tGRADLE_USER_HOME\t/c\nhome\tANDROID_HOME\t/sdk\nhome\tJAVA_HOME\t/jdk\nhome\tROOT\t/p\n",
            "jdk\t$JAVA_HOME/jmods/java.base.jmod\njdk-release\t21.0.2\n",
            "artifact\tg:lib:1.2.0\t$GRADLE_USER_HOME/lib-1.2.0.jar\n",
            "artifact\ta:other:2.0\t$GRADLE_USER_HOME/with space/other-2.0.jar\n",
            // The project's own file: under its root.
            "artifact\tfile:local.jar\t$ROOT/libs/local.jar\n",
            "lib-manifest\tandroidx.core:core:1.13.0\t$GRADLE_USER_HOME/core/AndroidManifest.xml\n",
            "boot\t$ANDROID_HOME/platforms/android-34/android.jar\n",
        ] {
            assert!(text.contains(line), "{line:?} in\n{text}");
        }
        // The same machine reads back what it wrote.
        assert_eq!(Model::parse_with(&text, &ci).unwrap(), m);
        // Another, Windows, reads it under its own directories and checkout.
        let win = portable::Homes::from_lookup(env(&[("USERPROFILE", r"C:\Users\x"), ("ANDROID_HOME", "C:/Android/Sdk"), ("JAVA_HOME", r"C:\jdk")]), true).with_root(Path::new(r"D:\a\p"));
        let there = Model::parse_with(&text, &win).unwrap();
        assert_eq!(there.jdk, Some(PathBuf::from(r"C:\jdk\jmods\java.base.jmod")));
        assert_eq!(there.artifacts[0].path, PathBuf::from(r"C:\Users\x\.gradle\lib-1.2.0.jar"));
        assert_eq!(there.artifacts[3].path, PathBuf::from(r"D:\a\p\libs\local.jar"));
        assert_eq!(there.lib_manifests[0].path, PathBuf::from(r"C:\Users\x\.gradle\core\AndroidManifest.xml"));
        assert_eq!(there.modules[0].boot, [PathBuf::from("C:/Android/Sdk/platforms/android-34/android.jar")]);
        // One without JAVA_HOME, where the writer's JDK is not either, keeps that placeholder, and says so.
        let bare = portable::Homes::from_lookup(env(&[("HOME", "/home/y")]), false);
        let here = Model::parse_with(&text, &bare).unwrap();
        assert_eq!(here.jdk, Some(PathBuf::from("$JAVA_HOME/jmods/java.base.jmod")));
        assert_eq!(here.artifacts[0].path, PathBuf::from("/home/y/.gradle/lib-1.2.0.jar"));
        assert_eq!(unknown_placeholders(&here), ["JAVA_HOME", "ROOT"]);
        assert!(unknown_placeholders(&Model::parse_with(&text, &ci).unwrap()).is_empty());
    }

    #[test]
    fn a_model_reads_on_the_machine_that_wrote_it_whatever_its_environment() {
        let dir = std::env::temp_dir().join(format!("greenlight-model-homes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = |rel: &str, text: &str| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, text).unwrap();
            p
        };
        let jdk_a = file("jdk-a/jmods/java.base.jmod", "jmod");
        file("jdk-a/release", "JAVA_VERSION=\"21.0.2\"\n");
        let jdk_b = file("jdk-b/jmods/java.base.jmod", "jmod");
        file("jdk-b/release", "JAVA_VERSION=\"17.0.9\"\n");
        let jar = file("custom-gradle/caches/a.jar", "jar");
        let d = |rel: &str| dir.join(rel).to_string_lossy().into_owned();
        let (gradle, a, b) = (d("custom-gradle"), d("jdk-a"), d("jdk-b"));
        let writer = portable::Homes::from_lookup(|n| match n {
            "GRADLE_USER_HOME" => Some(gradle.clone()),
            "JAVA_HOME" => Some(a.clone()),
            _ => None,
        }, cfg!(windows));
        let m = Model { key: "k".into(), jdk: Some(jdk_a.clone()), jdk_release: portable::jdk_release(&jdk_a), artifacts: vec![Artifact { coordinates: "g:a:1".into(), path: jar.clone() }], ..Model::default() };
        assert_eq!(m.jdk_release.as_deref(), Some("21.0.2"));
        let text = m.write_with(&writer);
        assert!(text.contains("jdk\t$JAVA_HOME/jmods/java.base.jmod\n") && text.contains("\t$GRADLE_USER_HOME/caches/a.jar\n"), "{text}");

        // A hook or IDE started without the shell's variables: the writer's directories.
        let hook = portable::Homes::from_lookup(|n| (n == "HOME").then(|| d("no-such-home")), cfg!(windows));
        let read = Model::parse_with(&text, &hook).unwrap();
        assert_eq!((read.jdk.as_deref(), read.artifacts[0].path.as_path()), (Some(jdk_a.as_path()), jar.as_path()));
        assert!(unknown_placeholders(&read).is_empty() && read.jdk_mismatch().is_none());

        // JAVA_HOME switched to another release: the writer's JDK, while it is there.
        let switched = portable::Homes::from_lookup(|n| (n == "JAVA_HOME").then(|| b.clone()), cfg!(windows));
        assert_eq!(Model::parse_with(&text, &switched).unwrap().jdk, Some(jdk_a.clone()));
        // When it is gone, the reader's, and the model says they differ.
        std::fs::remove_dir_all(dir.join("jdk-a")).unwrap();
        let read = Model::parse_with(&text, &switched).unwrap();
        assert_eq!(read.jdk, Some(jdk_b.clone()));
        assert_eq!(read.jdk_mismatch(), Some(("21.0.2".to_string(), "17.0.9".to_string())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn version_1_models_of_absolute_paths_still_read() {
        let v1 = "greenlight-model\t1\nkey\tabc\njdk\t/jdk/jmods/java.base.jmod\nartifact\tg:a:1\t/home/me/.gradle/caches/a.jar\nmodule\t:app\tapp\nboot\t/sdk/platforms/android-35/android.jar\nclasspath\tdebugCompileClasspath\t0\n";
        let homes = portable::Homes::from_lookup(|n| (n == "HOME").then(|| "/home/me".to_string()), false);
        let m = Model::parse_with(v1, &homes).unwrap();
        assert_eq!(m.jdk, Some(PathBuf::from("/jdk/jmods/java.base.jmod")));
        assert_eq!(m.artifacts[0].path, PathBuf::from("/home/me/.gradle/caches/a.jar"));
        assert_eq!(m.modules[0].boot, [PathBuf::from("/sdk/platforms/android-35/android.jar")]);
        // Written again, it is version 2, with the placeholder.
        let again = m.write_with(&homes);
        assert!(again.starts_with("greenlight-model\t2\n") && again.contains("\t$GRADLE_USER_HOME/caches/a.jar\n"), "{again}");
        assert_eq!(Model::parse_with(&again, &homes).unwrap(), m);
    }

    #[test]
    fn unknown_records_are_skipped() {
        let text = "greenlight-model\t1\n# a comment\n\nkey\tabc\nmodule\t:app\tapp\nmanifest\t/m.xml\nclasspath\tdebugCompileClasspath\t\n";
        let m = Model::parse(text).unwrap();
        assert_eq!(m.modules[0].classpaths, vec![("debugCompileClasspath".to_string(), vec![])]);
    }

    #[test]
    fn bad_models_are_errors() {
        assert!(Model::parse("").is_err());
        assert!(Model::parse("something else\n").is_err());
        assert!(Model::parse("greenlight-model\t3\nkey\tabc\n").is_err());
        assert!(Model::parse("greenlight-model\t2\nkey\tabc\n").is_ok());
        assert!(Model::parse("greenlight-model\t1\n").is_err());
        // A classpath naming an artifact that is not there, and one with no module.
        assert!(Model::parse("greenlight-model\t1\nkey\ta\nmodule\t:a\ta\nclasspath\tc\t0\n").is_err());
        assert!(Model::parse("greenlight-model\t1\nkey\ta\nboot\t/x\n").is_err());
    }

    #[test]
    fn union_is_platform_first_then_newest_version_first() {
        let cp: Vec<String> = sample().union_classpath().iter().map(|p| p.display().to_string()).collect();
        assert_eq!(
            cp,
            [
                "/sdk/platforms/android-36/android.jar",
                "/sdk/platforms/android-34/android.jar",
                "/jdk/jmods/java.base.jmod",
                "/c/with space/other-2.0.jar",
                "/p/libs/local.jar",
                "/c/lib-1.10.0.jar",
                "/c/lib-1.2.0.jar",
            ]
        );
    }

    /// A plugin build's module (#210 review, F3): its newer version of a library the app's modules
    /// have does not stand in for theirs, and is left out; a library only it has (AGP) stays, and
    /// a version both have stays. Its record survives a write and a read.
    #[test]
    fn union_leaves_out_a_plugin_builds_versions_of_the_apps_libraries() {
        let art = |c: &str| Artifact { coordinates: c.into(), path: format!("/c/{}.jar", c.replace(':', "-")).into() };
        let module = |path: &str, gradle_plugin: bool, ids: Vec<usize>| Module {
            path: path.into(),
            dir: path.trim_start_matches(':').into(),
            gradle_plugin,
            classpaths: vec![("compileClasspath".into(), ids)],
            ..Module::default()
        };
        let mut model = Model {
            key: "00112233445566778899aabbccddeeff".into(),
            artifacts: vec![
                art("org.jetbrains.kotlin:kotlin-reflect:2.3.0"),
                art("org.jetbrains.kotlin:kotlin-reflect:2.4.21"),
                art("com.android.tools.build:gradle:9.3.2"),
                art("org.yaml:snakeyaml:2.0"),
                art("file:local.jar"),
            ],
            modules: vec![module(":app", false, vec![0, 3, 4]), module(":plugins", true, vec![1, 2, 3, 4])],
            ..Model::default()
        };
        let names = |m: &Model| -> Vec<String> { m.union_classpath().iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect() };
        let want = ["com.android.tools.build-gradle-9.3.2.jar", "file-local.jar.jar", "org.jetbrains.kotlin-kotlin-reflect-2.3.0.jar", "org.yaml-snakeyaml-2.0.jar"];
        assert_eq!(names(&model), want);
        let read = Model::parse(&model.write()).unwrap();
        assert_eq!(read.modules.iter().map(|m| m.gradle_plugin).collect::<Vec<_>>(), [false, true]);
        assert_eq!(names(&read), want);
        // Without the record (a model of 0.4.2 and before), every version is in, the newest first.
        model.modules[1].gradle_plugin = false;
        assert_eq!(names(&model)[2..4], ["org.jetbrains.kotlin-kotlin-reflect-2.4.21.jar", "org.jetbrains.kotlin-kotlin-reflect-2.3.0.jar"]);
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert_eq!(compare_versions("1.10.0", "1.9.9"), Ordering::Greater);
        assert_eq!(compare_versions("1.0.0-alpha01", "1.0.0"), Ordering::Less);
        assert_eq!(compare_versions("1.0.0-alpha02", "1.0.0-alpha01"), Ordering::Greater);
        assert_eq!(compare_versions("1.0.1", "1.0"), Ordering::Greater);
        assert_eq!(compare_versions("1.0", "1.0-rc1"), Ordering::Greater);
        assert_eq!(compare_versions("2.0", "2.0"), Ordering::Equal);
    }

    #[test]
    fn apply_uses_a_fresh_model_and_warns_once_otherwise() {
        let dir = std::env::temp_dir().join(format!("greenlight-apply-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".greenlight")).unwrap();
        let run = || {
            let mut cfg = Config::new(dir.clone());
            apply(&mut cfg);
            (cfg.classpath, cfg.warnings)
        };
        // No Gradle build: nothing to say.
        assert_eq!(run(), (vec![], vec![]));
        std::fs::write(dir.join("settings.gradle.kts"), "include(\":app\")\n").unwrap();
        let (cp, warnings) = run();
        assert!(cp.is_empty() && warnings.len() == 1 && warnings[0].starts_with("no .greenlight/model"), "{warnings:?}");

        let jar = dir.join("a.jar");
        std::fs::write(&jar, "jar").unwrap();
        let model = Model {
            key: key::staleness_key(&dir),
            artifacts: vec![Artifact { coordinates: "g:a:1".into(), path: jar.clone() }],
            ..Model::default()
        };
        std::fs::write(dir.join(MODEL_FILE), model.write()).unwrap();
        assert_eq!(run(), (vec![jar.clone()], vec![]));

        // A classpath named by the user wins.
        let mut cfg = Config::new(dir.clone());
        cfg.classpath_given = true;
        apply(&mut cfg);
        assert!(cfg.classpath.is_empty() && cfg.warnings.is_empty());

        std::fs::write(dir.join("settings.gradle.kts"), "include(\":app\", \":lib\")\n").unwrap();
        let (cp, warnings) = run();
        assert!(cp.is_empty() && warnings.len() == 1 && warnings[0].contains("out of date"), "{warnings:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn depends_on_checks_transitive_artifacts() {
        let text = "\
greenlight-model\t1
key\t0123456789abcdef0123456789abcdef
artifact\tandroidx.appcompat:appcompat:1.7.0\t/cache/appcompat-1.7.0.aar
artifact\torg.jetbrains.kotlin:kotlin-stdlib:2.0.0\t/cache/kotlin-stdlib.jar
module\t:app\tapp
classpath\tdebugCompileClasspath\t0-1
module\t:core\tcore
classpath\tdebugCompileClasspath\t1
";
        let m = Model::parse(text).unwrap();
        assert_eq!(m.depends_on("app", "androidx.appcompat:appcompat"), Some(true));
        assert_eq!(m.depends_on("core", "androidx.appcompat:appcompat"), Some(false));
        assert_eq!(m.depends_on("missing", "androidx.appcompat:appcompat"), None);
    }

    #[test]
    fn module_manifests_and_graph_queries() {
        let dir = std::env::temp_dir().join(format!("greenlight-manifests-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let m1 = dir.join("core-manifest.xml");
        let m2 = dir.join("missing-manifest.xml");
        std::fs::write(&m1, "<manifest/>").unwrap();

        let model = Model {
            key: "0123456789abcdef0123456789abcdef".into(),
            lib_manifests: vec![
                Artifact { coordinates: "androidx.core:core:1.13.0".into(), path: m1.clone() },
                Artifact { coordinates: "com.example:gone:1.0.0".into(), path: m2.clone() },
            ],
            modules: vec![
                Module {
                    path: ":app".into(),
                    dir: "app".into(),
                    kind: Some("app".into()),
                    min_sdk: Some(24),
                    target_sdk: Some(35),
                    project_deps: vec![":feature".into()],
                    manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
                    ..Module::default()
                },
                Module {
                    path: ":feature".into(),
                    dir: "feature".into(),
                    kind: Some("lib".into()),
                    project_deps: vec![":core:ui".into()],
                    manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                    ..Module::default()
                },
                Module {
                    path: ":core:ui".into(),
                    dir: "core/ui".into(),
                    kind: Some("lib".into()),
                    manifests: vec![("debugRuntimeClasspath".into(), vec![0, 1])],
                    ..Module::default()
                },
                Module {
                    path: ":legacy".into(),
                    dir: "legacy".into(),
                    ..Module::default()
                },
            ],
            ..Model::default()
        };
        let parsed = Model::parse(&model.write()).unwrap();
        assert_eq!(parsed, model);

        assert_eq!(parsed.module_for_file("core/ui/src/main/Foo.kt").map(|m| m.path.as_str()), Some(":core:ui"));
        assert_eq!(parsed.module_for_file("app/src/main/App.kt").map(|m| m.path.as_str()), Some(":app"));

        // Present manifest succeeds; empty manifest-set succeeds; missing file on disk returns None;
        // older module without any manifest-set returns None.
        assert_eq!(parsed.module_manifests("app"), Some(vec![m1.as_path()]));
        assert_eq!(parsed.module_manifests("feature"), Some(vec![]));
        assert_eq!(parsed.module_manifests("core/ui"), None);
        assert_eq!(parsed.module_manifests("legacy"), None);

        // Transitive project dependencies and main module mapping.
        let app = parsed.find_module("app").unwrap();
        let deps: Vec<&str> = parsed.transitive_project_deps(app).iter().map(|m| m.path.as_str()).collect();
        assert_eq!(deps, vec![":feature", ":core:ui"]);
        let mains: Vec<&str> = parsed.main_modules_for("core/ui").unwrap().iter().map(|m| m.path.as_str()).collect();
        assert_eq!(mains, vec![":app"]);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn lint_vector_source_dirs_and_detekt_round_trip_and_lookup() {
        let repo_root = if cfg!(windows) { r"C:\repo" } else { "/repo" };
        let extra_lint = if cfg!(windows) { r"C:\repo\app\extra-lint.xml" } else { "/repo/app/extra-lint.xml" };
        let mut lint = crate::lintopts::LintOptions::default();
        lint.warnings_as_errors = Some(true);
        lint.disable = vec!["HardcodedText".into()];
        lint.lint_config = vec!["app/lint.xml".into(), extra_lint.into()];
        lint.baseline = Some("app/lint-baseline.xml".into());

        let m = Model {
            key: "00112233445566778899aabbccddeeff".into(),
            modules: vec![Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                lint,
                vector_support_lib: Some(true),
                source_dirs: vec![
                    SourceDir { set: "main".into(), kind: "res".into(), path: "app/custom-res".into() },
                    SourceDir { set: "main".into(), kind: "manifest".into(), path: "app/CustomManifest.xml".into() },
                    SourceDir { set: "debug".into(), kind: "res".into(), path: "app/custom-res/nested".into() },
                ],
                detekt: vec![DetektModel {
                    task: "extension".into(),
                    config: vec!["config/detekt.yml".into()],
                    includes: vec!["**/*.kt".into()],
                    excludes: vec!["**/generated/**".into()],
                    build_upon_default_config: Some(true),
                    all_rules: Some(false),
                    enabled: Some(true),
                    ignored_build_types: vec!["release".into(), "benchmark".into()],
                    ignored_flavors: vec!["demo".into()],
                    ignored_variants: vec!["demoRelease".into()],
                    baseline: Some("app/detekt-baseline.xml".into()),
                }],
                ..Module::default()
            }],
            lint_jars: vec![Artifact { coordinates: "androidx.compose.runtime:runtime:1.7.0".into(), path: PathBuf::from(format!("{repo_root}/ext/lint.jar")) }],
            ..Model::default()
        };

        let homes = portable::Homes::none().with_root(Path::new(repo_root));
        let text = m.write_with(&homes);
        assert!(text.contains("lint-jar\tandroidx.compose.runtime:runtime:1.7.0\t$ROOT/ext/lint.jar\n"));
        assert!(text.contains("lint-flag\twarningsAsErrors\ttrue\n"));
        assert!(text.contains("lint-file\tlintConfig\tapp/lint.xml\n"));
        assert!(text.contains("lint-file\tlintConfig\t$ROOT/app/extra-lint.xml\n"));
        assert!(text.contains("vector-support\ttrue\n"));
        assert!(text.contains("src-dir\tmain\tres\tapp/custom-res\n"));
        assert!(text.contains("detekt-config\textension\tconfig/detekt.yml\n"));
        assert!(text.contains("detekt-flag\textension\tenabled\ttrue\n"));
        assert!(text.contains("detekt-ignored-build-type\textension\trelease\n"));
        let parsed = Model::parse_with(&text, &homes).unwrap();
        assert_eq!(parsed.lint_jars, m.lint_jars);
        assert_eq!(parsed.modules[0].lint.lint_config, vec!["app/lint.xml", "app/extra-lint.xml"]);
        assert_eq!(parsed.modules[0].lint.baseline.as_deref(), Some("app/lint-baseline.xml"));
        assert_eq!(parsed.modules[0].vector_support_lib, Some(true));
        assert_eq!(parsed.modules[0].source_dirs, m.modules[0].source_dirs);
        assert_eq!(parsed.modules[0].detekt, m.modules[0].detekt);

        // Lookup: exact manifest match, longest prefix match, and sibling prefix non-match.
        assert_eq!(parsed.source_dir_for_file("app/CustomManifest.xml").map(|(_, sd)| sd.kind.as_str()), Some("manifest"));
        assert!(parsed.source_dir_for_file("app/CustomManifest.xml/extra").is_none());
        assert_eq!(parsed.source_dir_for_file("app/custom-res/nested/values/strings.xml").map(|(_, sd)| sd.set.as_str()), Some("debug"));
        assert_eq!(parsed.source_dir_for_file("app/custom-res/values/strings.xml").map(|(_, sd)| sd.set.as_str()), Some("main"));
        assert!(parsed.source_dir_for_file("app/custom-res2/values/strings.xml").is_none());
    }

    /// Minimal uncompressed ZIP builder for testing `lint_jar_registries` (and `lintjars`).
    pub(crate) fn make_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, data) in entries {
            let local_off = out.len() as u32;
            let nb = name.as_bytes();
            out.extend_from_slice(&[b'P', b'K', 3, 4]);
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(nb);
            out.extend_from_slice(data);

            cd.extend_from_slice(&[b'P', b'K', 1, 2]);
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&local_off.to_le_bytes());
            cd.extend_from_slice(nb);
        }
        let cd_off = out.len() as u32;
        let cd_size = cd.len() as u32;
        out.extend_from_slice(&cd);
        out.extend_from_slice(&[b'P', b'K', 5, 6]);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn lint_jar_registries_reads_service_and_manifest_headers() {
        let dir = std::env::temp_dir().join(format!("greenlight-lint-jar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let jar = dir.join("lint.jar");
        let bytes = make_stored_zip(&[
            (
                "META-INF/MANIFEST.MF",
                b"Manifest-Version: 1.0\r\nLint-Registry-v2: androidx.compose.runtime.lint.\r\n RuntimeIssueRegistry\r\n",
            ),
            (
                "META-INF/services/com.android.tools.lint.client.api.IssueRegistry",
                b"# comment\ncom.example.CustomIssueRegistry\nandroidx.compose.runtime.lint.RuntimeIssueRegistry\n",
            ),
        ]);
        std::fs::write(&jar, bytes).unwrap();
        assert_eq!(
            lint_jar_registries(&jar),
            vec![
                "androidx.compose.runtime.lint.RuntimeIssueRegistry",
                "com.example.CustomIssueRegistry",
            ]
        );
        assert!(lint_jar_registries(&dir.join("missing.jar")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sdk_variant_sdk_and_res_configs_round_trip() {
        let model = Model {
            key: "0123456789abcdef0123456789abcdef".into(),
            modules: vec![Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                target_sdk: Some(35),
                compile_sdk: Some(36),
                variant_sdks: vec![
                    ("flavor:free".into(), Some(26), Some(35)),
                    ("buildType:debug".into(), Some(28), None),
                ],
                res_configs: vec!["en".into(), "fr".into(), "es-rMX".into()],
                ..Module::default()
            }],
            ..Model::default()
        };
        let text = model.write();
        assert!(text.contains("sdk\t24\t35\t36\n"), "{text}");
        assert!(text.contains("variant-sdk\tflavor:free\t26\t35\n"), "{text}");
        assert!(text.contains("variant-sdk\tbuildType:debug\t28\t\n"), "{text}");
        assert!(text.contains("res-config\ten fr es-rMX\n"), "{text}");
        let parsed = Model::parse(&text).unwrap();
        assert_eq!(parsed.modules[0].min_sdk, Some(24));
        assert_eq!(parsed.modules[0].target_sdk, Some(35));
        assert_eq!(parsed.modules[0].compile_sdk, Some(36));
        assert_eq!(parsed.modules[0].variant_sdks, model.modules[0].variant_sdks);
        assert_eq!(parsed.modules[0].res_configs, model.modules[0].res_configs);

        // Legacy 2-field `sdk` record still parses with compile_sdk = None.
        let legacy = "greenlight-model\t1\nkey\t0123456789abcdef0123456789abcdef\nmodule\t:app\tapp\nkind\tapp\nsdk\t21\t34\n";
        let legacy_parsed = Model::parse(legacy).unwrap();
        assert_eq!(legacy_parsed.modules[0].min_sdk, Some(21));
        assert_eq!(legacy_parsed.modules[0].target_sdk, Some(34));
        assert_eq!(legacy_parsed.modules[0].compile_sdk, None);
    }
    #[test]
    fn the_desugar_record_round_trips() {
        let module = |path: &str, on: bool, libs: &[&str]| Module {
            path: path.into(),
            dir: path.trim_start_matches(':').into(),
            desugaring: Some(on),
            desugaring_libs: libs.iter().map(|l| l.to_string()).collect(),
            ..Module::default()
        };
        let m = Model {
            key: "00112233445566778899aabbccddeeff".into(),
            modules: vec![module(":app", true, &["com.android.tools:desugar_jdk_libs:2.1.5"]), module(":lib", false, &[]), Module { path: ":plain".into(), dir: "plain".into(), ..Module::default() }],
            ..Model::default()
        };
        let homes = portable::Homes::none();
        let text = m.write_with(&homes);
        assert!(text.contains("desugar\ttrue\tcom.android.tools:desugar_jdk_libs:2.1.5\n"), "{text}");
        assert!(text.contains("desugar\tfalse\n"), "{text}");
        let parsed = Model::parse_with(&text, &homes).unwrap();
        assert_eq!(parsed.modules[0].desugaring, Some(true));
        assert_eq!(parsed.modules[0].desugaring_libs, vec!["com.android.tools:desugar_jdk_libs:2.1.5"]);
        assert_eq!((parsed.modules[1].desugaring, parsed.modules[1].desugaring_libs.len()), (Some(false), 0));
        // A model written before the record (or a module that is not Android's) says nothing.
        assert_eq!(parsed.modules[2].desugaring, None);
    }

    #[test]
    fn the_java_source_record_round_trips() {
        let module = |path: &str, java_source| Module { path: path.into(), dir: path.trim_start_matches(':').into(), java_source, ..Module::default() };
        let m = Model { key: "00112233445566778899aabbccddeeff".into(), modules: vec![module(":app", Some(8)), module(":lib", None)], ..Model::default() };
        let homes = portable::Homes::none();
        let text = m.write_with(&homes);
        assert_eq!(text.matches("java-source\t8\n").count(), 1, "{text}");
        let parsed = Model::parse_with(&text, &homes).unwrap();
        assert_eq!((parsed.modules[0].java_source, parsed.modules[1].java_source), (Some(8), None));
    }

    #[test]
    fn the_agp_record_round_trips() {
        let module = |path: &str, agp: Option<&str>| Module { path: path.into(), dir: path.trim_start_matches(':').into(), kind: Some("app".into()), agp: agp.map(str::to_string), ..Module::default() };
        let m = Model {
            key: "00112233445566778899aabbccddeeff".into(),
            modules: vec![module(":app", Some("9.3.2")), module(":beta", Some("9.6.0-alpha02")), module(":plain", None)],
            ..Model::default()
        };
        let homes = portable::Homes::none();
        let text = m.write_with(&homes);
        assert!(text.contains("module\t:app\tapp\nkind\tapp\nagp\t9.3.2\n"), "{text}");
        assert_eq!(text.matches("agp\t").count(), 2, "{text}");
        let parsed = Model::parse_with(&text, &homes).unwrap();
        assert_eq!(parsed.modules, m.modules);
        // A model written before the record says nothing; an `agp` record outside a module is bad.
        let old = "greenlight-model\t2\nkey\t0123456789abcdef0123456789abcdef\nmodule\t:app\tapp\nkind\tapp\n";
        assert_eq!(Model::parse(old).unwrap().modules[0].agp, None);
        assert!(Model::parse("greenlight-model\t2\nkey\t0123456789abcdef0123456789abcdef\nagp\t9.3.2\n").is_err());
    }

    #[test]
    fn the_class_lookup_records_round_trip() {
        let m = Model {
            key: "00112233445566778899aabbccddeeff".into(),
            modules: vec![
                Module {
                    path: ":app".into(),
                    dir: "app".into(),
                    kind: Some("app".into()),
                    classpath_projects: vec![("debugCompileClasspath".into(), vec![":core".into(), ":lib".into()]), ("releaseCompileClasspath".into(), Vec::new())],
                    namespace: Some("com.example.app".into()),
                    codegen: Some(vec!["kapt".into(), "viewBinding".into()]),
                    variant_api: Some(vec!["manifest".into(), "sdk".into()]),
                    ..Module::default()
                },
                Module { path: ":lib".into(), dir: "lib".into(), codegen: Some(Vec::new()), variant_api: Some(Vec::new()), ..Module::default() },
                Module { path: ":old".into(), dir: "old".into(), ..Module::default() },
            ],
            ..Model::default()
        };
        let homes = portable::Homes::none();
        let text = m.write_with(&homes);
        assert!(text.contains("classpath-projects\tdebugCompileClasspath\t:core :lib\n"), "{text}");
        assert!(text.contains("classpath-projects\treleaseCompileClasspath\t\n") || text.contains("classpath-projects\treleaseCompileClasspath\n"), "{text}");
        assert_eq!(Model::parse_with(&text, &homes).unwrap().modules, m.modules);
        // A model written before the records says nothing of them.
        let old = "greenlight-model\t2\nkey\t0123456789abcdef0123456789abcdef\nmodule\t:app\tapp\nkind\tapp\n";
        let app = &Model::parse(old).unwrap().modules[0];
        assert_eq!((app.classpath_projects.len(), &app.namespace, &app.codegen, &app.variant_api), (0, &None, &None, &None));
    }

    /// A build of five modules: `:app` depends on `:lib`, `:lib:impl` is under `:lib`, `:tests`
    /// depends on `:app` through its tests only, `:other` on nothing.
    fn stale_project(tag: &str) -> (PathBuf, Model) {
        let dir = std::env::temp_dir().join(format!("greenlight-stale-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in [
            ("settings.gradle.kts", "pluginManagement { includeBuild(\"plugins\") }\nlistOf(\"app\", \"lib\").forEach { include(\":$it\") }\n"),
            ("build.gradle.kts", "plugins {}\n"),
            ("gradle.properties", "org.gradle.jvmargs=-Xmx2g\n"),
            ("gradle/libs.versions.toml", "[versions]\nx = \"1\"\n"),
            ("plugins/settings.gradle.kts", ""),
            ("plugins/build.gradle.kts", ""),
            ("plugins/src/main/kotlin/P.kt", "class P\n"),
            ("app/build.gradle.kts", "dependencies { implementation(project(\":lib\")) }\n"),
            ("lib/build.gradle.kts", "plugins {}\n"),
            ("lib/impl/build.gradle.kts", "plugins {}\n"),
            ("tests/build.gradle.kts", "plugins {}\n"),
            ("other/build.gradle.kts", "plugins {}\n"),
        ] {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let module = |path: &str, dir: &str, deps: &[&str], test_deps: &[&str]| Module {
            path: path.into(),
            dir: dir.into(),
            project_deps: deps.iter().map(|d| d.to_string()).collect(),
            test_project_deps: test_deps.iter().map(|d| d.to_string()).collect(),
            ..Module::default()
        };
        let snapshot = key::Snapshot::of(&dir);
        let model = Model {
            key: snapshot.key(),
            key_files: snapshot.hashes,
            modules: vec![
                module(":app", "app", &[":lib"], &[]),
                module(":lib", "lib", &[], &[]),
                module(":lib:impl", "lib/impl", &[], &[]),
                module(":other", "other", &[], &[]),
                module(":tests", "tests", &[], &[":app"]),
            ],
            ..Model::default()
        };
        std::fs::create_dir_all(dir.join(".greenlight")).unwrap();
        std::fs::write(dir.join(MODEL_FILE), model.write()).unwrap();
        (dir, model)
    }

    #[test]
    fn a_run_takes_the_models_classpath_before_its_engine_is_made() {
        use crate::config::StaleModel;
        let (dir, mut model) = stale_project("for-run");
        let jar = dir.join("lib.jar");
        std::fs::write(&jar, b"").unwrap();
        model.artifacts = vec![Artifact { coordinates: "g:lib:1".into(), path: jar.clone() }, Artifact { coordinates: "g:gone:1".into(), path: dir.join("gone.jar") }];
        std::fs::write(dir.join(MODEL_FILE), model.write()).unwrap();
        let given = dir.join("given.jar");
        // (classpath given, types on, stale policy)
        let run = |classpath: bool, types: bool, policy: StaleModel| {
            let mut cfg = Config::new(dir.clone());
            cfg.stale_model = policy;
            cfg.types_enabled = types;
            if classpath {
                cfg.classpath = vec![given.clone()];
                cfg.classpath_given = true;
            }
            let r = attach_for_run(&mut cfg);
            (r, cfg)
        };
        // The model's libraries that are on disk; the one gone is warned of once types are needed.
        let (r, cfg) = run(false, true, StaleModel::Hold);
        assert!(r.model_file && r.from_model && cfg.model.is_some());
        assert_eq!(cfg.classpath, [jar.clone()]);
        let warnings = r.types_warnings();
        assert!(warnings.len() == 1 && warnings[0].contains("1 of its 2 libraries are not on disk"), "{warnings:?}");
        // A classpath given wins, and nothing is said about the model's libraries.
        let (r, cfg) = run(true, true, StaleModel::Hold);
        assert!(r.model_file && !r.from_model && cfg.model.is_some());
        assert_eq!(cfg.classpath, [given.clone()]);
        assert!(r.types_warnings().is_empty());
        // `--no-types`: the model, no libraries (none to drop either).
        let (_, cfg) = run(false, false, StaleModel::Hold);
        assert!(cfg.model.is_some() && cfg.classpath.is_empty());
        // Out of date for some modules: kept, libraries and all.
        std::fs::write(dir.join("lib/build.gradle.kts"), "plugins { id(\"x\") }\n").unwrap();
        let (_, cfg) = run(false, true, StaleModel::Hold);
        assert!(cfg.model.is_some() && cfg.classpath == [jar.clone()] && !cfg.stale_modules.is_empty());
        // Dropped: no model, no libraries, and a warning for when types are needed.
        let (r, cfg) = run(false, true, StaleModel::Drop);
        assert!(cfg.model.is_none() && cfg.classpath.is_empty());
        assert!(r.types_warnings()[0].contains("is out of date"));
        // Out of date as a whole: not read, for `settle` to fail the run or warn.
        std::fs::write(dir.join("gradle/libs.versions.toml"), "[versions]\nx = \"2\"\n").unwrap();
        let (_, cfg) = run(false, true, StaleModel::Hold);
        assert!(cfg.model.is_none() && cfg.classpath.is_empty() && cfg.stale.is_some());
        // No model file: nothing taken; with no classpath given, the warning `apply` gives.
        std::fs::remove_file(dir.join(MODEL_FILE)).unwrap();
        let (r, cfg) = run(false, true, StaleModel::Hold);
        assert!(!r.model_file && cfg.model.is_none() && cfg.classpath.is_empty());
        assert_eq!(r.types_warnings(), ["no .greenlight/model: library types are unknown; run `greenlight model` (or pass --classpath)"]);
        let (r, cfg) = run(true, true, StaleModel::Hold);
        assert!(r.types_warnings().is_empty() && cfg.classpath == [given]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_model_is_out_of_date_for_some_modules_or_as_a_whole() {
        let (dir, model) = stale_project("kinds");
        let now = || staleness(&model, &key::Snapshot::of(&dir));
        let modules = |files: &[&str], dirs: &[&str]| Staleness::Modules { files: files.iter().map(|f| f.to_string()).collect(), dirs: dirs.iter().map(|d| d.to_string()).collect() };
        let global = |files: &[&str]| Staleness::Global { files: files.iter().map(|f| f.to_string()).collect() };
        assert_eq!(now(), Staleness::Fresh);
        // The `key-file` records come back from the file.
        assert_eq!(Model::parse(&model.write()).unwrap().key_files, model.key_files);
        assert_eq!(Model::parse(&model.write()).unwrap().modules[4].test_project_deps, [":app"]);

        // What says nothing new leaves it fresh.
        std::fs::write(dir.join("other/build.gradle.kts"), "// A comment.\n  plugins { } /* and another */\n").unwrap();
        std::fs::write(dir.join("gradle.properties"), "org.gradle.jvmargs=-Xmx4g\n").unwrap();
        assert_eq!(now(), Staleness::Fresh);

        // A module nothing depends on: itself.
        std::fs::write(dir.join("other/build.gradle.kts"), "plugins { id(\"x\") }\n").unwrap();
        assert_eq!(now(), modules(&["other/build.gradle.kts"], &["other"]));
        // A module with a child and dependents: all of them, the tests' dependents too.
        std::fs::write(dir.join("lib/build.gradle.kts"), "plugins { id(\"x\") }\n").unwrap();
        assert_eq!(now(), modules(&["lib/build.gradle.kts", "other/build.gradle.kts"], &["app", "lib", "lib/impl", "other", "tests"]));
        std::fs::write(dir.join("other/build.gradle.kts"), "plugins {}\n").unwrap();
        std::fs::write(dir.join("lib/build.gradle.kts"), "plugins {}\n").unwrap();
        std::fs::write(dir.join("lib/impl/gradle.lockfile"), "a:b:1=c\n").unwrap();
        assert_eq!(now(), modules(&["lib/impl/gradle.lockfile"], &["lib/impl"]));
        std::fs::remove_file(dir.join("lib/impl/gradle.lockfile")).unwrap();
        // A module the model does not know (new, or one that resolves nothing), and one gone.
        std::fs::create_dir_all(dir.join("fresh")).unwrap();
        std::fs::write(dir.join("fresh/build.gradle.kts"), "plugins {}\n").unwrap();
        std::fs::remove_file(dir.join("tests/build.gradle.kts")).unwrap();
        assert_eq!(now(), modules(&["fresh/build.gradle.kts", "tests/build.gradle.kts"], &["fresh", "tests"]));
        std::fs::remove_dir_all(dir.join("fresh")).unwrap();
        std::fs::write(dir.join("tests/build.gradle.kts"), "plugins {}\n").unwrap();
        assert_eq!(now(), Staleness::Fresh);

        // What every module may depend on: the whole model, whatever else changed.
        std::fs::write(dir.join("other/build.gradle.kts"), "plugins { id(\"x\") }\n").unwrap();
        for (file, text) in [
            ("gradle/libs.versions.toml", "[versions]\nx = \"2\"\n"),
            ("settings.gradle.kts", "pluginManagement { includeBuild(\"plugins\") }\ninclude(\":app\")\n"),
            ("build.gradle.kts", "plugins { id(\"y\") }\n"),
            ("gradle.properties", "android.useAndroidX=true\n"),
            ("plugins/src/main/kotlin/P.kt", "class Q\n"),
            ("plugins/build.gradle.kts", "plugins { id(\"z\") }\n"),
        ] {
            let before = std::fs::read_to_string(dir.join(file)).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
            assert_eq!(now(), global(&[file]), "{file}");
            std::fs::write(dir.join(file), before).unwrap();
        }
        // A model that does not say what it was made of.
        let old = Model { key: "0123456789abcdef0123456789abcdef".into(), ..Model::default() };
        assert_eq!(staleness(&old, &key::Snapshot::of(&dir)), global(&[]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_stale_model_is_kept_in_part_dropped_or_fails_the_run_by_policy() {
        use crate::config::StaleModel;
        let (dir, _) = stale_project("policy");
        // `judges`: whether a rule on needs the model.
        let read = |policy: StaleModel, require: bool, judges: bool| {
            let mut cfg = Config::new(dir.clone());
            cfg.stale_model = policy;
            cfg.require_model = require;
            let r = read_for(&mut cfg);
            let settled = settle(&mut cfg, judges).map(|()| r);
            (settled, cfg)
        };
        // Fresh: read whole, under every policy.
        for policy in [StaleModel::Hold, StaleModel::Drop, StaleModel::Fail] {
            let (r, cfg) = read(policy, true, true);
            assert!(matches!(r, Ok(Some((Some(_), Some(_), _)))) && cfg.stale_modules.is_empty() && cfg.warnings.is_empty());
        }

        // Some modules' own files changed.
        std::fs::write(dir.join("lib/build.gradle.kts"), "plugins { id(\"x\") }\n").unwrap();
        let (r, cfg) = read(StaleModel::Hold, false, true);
        assert!(matches!(r, Ok(Some((Some(_), Some(_), _)))));
        assert_eq!(cfg.stale_modules, ["app", "lib", "lib/impl", "tests"]);
        assert_eq!(cfg.warnings.len(), 1);
        assert!(cfg.warnings[0].starts_with(".greenlight/model is out of date for 4 modules (app, lib, lib/impl, tests): lib/build.gradle.kts changed since it was made."), "{}", cfg.warnings[0]);
        // Nothing on needs it: nothing is held, nothing said.
        let (r, cfg) = read(StaleModel::Hold, false, false);
        assert!(matches!(r, Ok(Some((Some(_), Some(_), _)))) && cfg.warnings.is_empty());
        let (r, cfg) = read(StaleModel::Drop, false, true);
        let Ok(Some((None, None, warnings))) = r else { panic!("the model is dropped") };
        assert_eq!(warnings, [".greenlight/model is out of date (lib/build.gradle.kts changed since it was made): library types are unknown; run `greenlight model`"]);
        assert!(cfg.stale_modules.is_empty() && cfg.warnings.is_empty());
        for (policy, require, by) in [(StaleModel::Fail, false, "(stale-model = \"fail\")"), (StaleModel::Hold, true, "(require-model)")] {
            let (r, _) = read(policy, require, true);
            let e = r.unwrap_err();
            assert!(e.contains("is out of date for 4 modules") && e.contains(by) && e.contains("greenlight model "), "{e}");
            // Nothing on needs the model: a warning.
            let (r, cfg) = read(policy, require, false);
            assert!(r.is_ok() && cfg.warnings.len() == 1 && cfg.warnings[0].contains("no rule on needs it"), "{:?}", cfg.warnings);
        }

        // A file every module depends on changed.
        std::fs::write(dir.join("gradle/libs.versions.toml"), "[versions]\nx = \"2\"\n").unwrap();
        for policy in [StaleModel::Hold, StaleModel::Fail] {
            let (r, cfg) = read(policy, false, true);
            let e = r.unwrap_err();
            assert!(e.starts_with(".greenlight/model is out of date: gradle/libs.versions.toml changed since it was made"), "{e}");
            assert!(e.contains(&format!("greenlight model {}", gradle::quote(&dir.display().to_string()))) && e.contains("--stale-model drop") && e.contains("--no-types"), "{e}");
            assert!(cfg.stale_modules.is_empty());
            // Nothing on needs the model: it is not read, and the run says so.
            let (r, cfg) = read(policy, false, false);
            assert!(matches!(r, Ok(Some((None, None, _)))));
            assert!(cfg.warnings.len() == 1 && cfg.warnings[0].contains("checked without it"), "{:?}", cfg.warnings);
        }
        let (r, _) = read(StaleModel::Drop, false, true);
        assert!(matches!(r, Ok(Some((None, None, w))) if w.len() == 1 && w[0].contains("gradle/libs.versions.toml changed")));
        // `read`, which the library's `apply` goes through, never keeps a part.
        let (classpath, model, warnings) = super::read(&dir);
        assert!(classpath.is_none() && model.is_none() && warnings.len() == 1);

        // No model file: nothing read, nothing said here.
        std::fs::remove_file(dir.join(MODEL_FILE)).unwrap();
        let (r, cfg) = read(StaleModel::Fail, false, true);
        assert!(matches!(r, Ok(None)) && cfg.warnings.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_gradle_could_not_resolve_makes_the_model_incomplete() {
        let (dir, mut model) = stale_project("failed");
        let incomplete = |model: &Model, libraries: Option<&Path>| {
            std::fs::write(dir.join(MODEL_FILE), model.write()).unwrap();
            let ((_, read, warnings), staleness, why) = read_staleness(&dir, libraries);
            assert!(read.is_some() && staleness == Some(Staleness::Fresh));
            (why, warnings)
        };
        assert_eq!(incomplete(&model, None), (None, vec![]));
        // One record: named, with the fix that changes something.
        model.failed = vec![(":lib debugCompileClasspath: org.example:absent:1.0".into(), "Could not find org.example:absent:1.0.".into())];
        let (why, warnings) = incomplete(&model, None);
        assert_eq!(
            why.as_deref(),
            Some(".greenlight/model is incomplete (Gradle could not resolve 1 thing for :lib when it was made): fix the build's dependencies or repositories, then run `greenlight model`\n  :lib debugCompileClasspath: org.example:absent:1.0: Could not find org.example:absent:1.0.")
        );
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("some library types are unknown; fix the build's dependencies"), "{}", warnings[0]);
        // `java.base` and the catch-all `Gradle` count like any other; past three, a count; a long
        // reason is shortened; with the other reasons, each is given.
        model.failed = vec![
            ("Gradle".into(), "failed (exit status: 1) before every module was read".into()),
            ("java.base".into(), "no jmods/java.base.jmod or rt.jar in the JDK /jdk".into()),
            (":a x".into(), "y".repeat(300)),
            (":b x".into(), "z".into()),
            (":c x".into(), "z".into()),
        ];
        model.artifacts = vec![Artifact { coordinates: "g:lib:1".into(), path: dir.join("gone.jar") }];
        let bundle = dir.join("no-bundle");
        let why = incomplete(&model, Some(&bundle)).0.unwrap();
        assert!(why.starts_with(&format!(".greenlight/model is incomplete (its library bundle {} does not exist; 1 of its 1 libraries are not in the library bundle {}; Gradle could not resolve 5 things for :a, :b, :c when it was made): fix the build's dependencies or repositories, then make the bundle again: `greenlight model --bundle {}`\n  Gradle: failed", bundle.display(), bundle.display(), bundle.display())), "{why}");
        assert!(why.contains("\n  java.base: no jmods") && why.contains(&format!("\n  :a x: {}…\n", "y".repeat(200))) && !why.contains(":b x"), "{why}");
        assert!(why.ends_with("\n  … and 2 more (the `failed` lines of .greenlight/model)"), "{why}");
        // `--require-model` fails on it.
        let mut cfg = Config::new(dir.clone());
        cfg.require_model = true;
        read_for(&mut cfg);
        assert!(cfg.model_incomplete.is_some_and(|w| w.contains("Gradle could not resolve 5 things")));
        // Past five modules, a count.
        model.failed = (0..7).map(|i| (format!(":m{i} debugRuntimeClasspath"), "boom".to_string())).collect();
        model.artifacts.clear();
        let why = incomplete(&model, None).0.unwrap();
        assert!(why.contains("(Gradle could not resolve 7 things for 7 modules (:m0, :m1, :m2, :m3, :m4 and 2 more) when it was made)"), "{why}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn failed_records_are_grouped_by_module() {
        let model = Model {
            failed: vec![
                (":app debugCompileClasspath: g:absent:1".into(), "Could not find g:absent:1.".into()),
                (":b:lib debugRuntimeClasspath".into(), "Could not resolve all dependencies; caused by: Problems writing to Binary store in /t/gradle1.bin (exist: true); caused by: java.lang.IllegalStateException: Edge has no target nodes.".into()),
                ("Gradle".into(), "failed (exit status: 1) before every module was read".into()),
                (":app releaseCompileClasspath".into(), "boom".into()),
                (":b:gone greenlightModel".into(), "the task did not run".into()),
                ("java.base".into(), "no jmods".into()),
                (":bare".into(), "x".into()),
            ],
            ..Model::default()
        };
        let by = model.failed_by_module();
        assert_eq!(
            by.modules,
            vec![
                (":app", vec![("debugCompileClasspath: g:absent:1", "Could not find g:absent:1."), ("releaseCompileClasspath", "boom")]),
                (":b:gone", vec![("greenlightModel", "the task did not run")]),
                (":b:lib", vec![("debugRuntimeClasspath", model.failed[1].1.as_str())]),
                (":bare", vec![("", "x")]),
            ]
        );
        assert_eq!(by.build, vec![("Gradle", "failed (exit status: 1) before every module was read"), ("java.base", "no jmods")]);
        assert_eq!(model.incomplete_modules(), [":app", ":b:gone", ":b:lib", ":bare"]);
        assert_eq!(Model::default().failed_by_module(), FailedByModule::default());
        assert_eq!(some_names(&[":a", ":b", ":c"], 2), ":a, :b and 1 more");
        assert_eq!(some_names(&[":a", ":b"], 2), ":a, :b");
        // A chain is told by its first message and its root cause.
        assert_eq!(brief_why(&model.failed[1].1), "Could not resolve all dependencies … caused by: java.lang.IllegalStateException: Edge has no target nodes.");
        assert_eq!(brief_why("a; caused by: b"), "a; caused by: b");
    }

    /// #220: Gradle binary-store / missing-target-nodes edge errors surface the first affected
    /// edge and a targeted Gradle diagnostic command, while preserving `--require-model` strict
    /// failure and keeping usable compile classpaths accessible.
    #[test]
    fn binary_store_edge_errors_surface_edge_and_diagnostic_command() {
        let why = "Could not resolve all dependencies for configuration ':included:lib:debugRuntimeClasspath'.; \
                   caused by: Problems writing to Binary store in /var/folders/tmp/gradle123.bin (exist: true); \
                   caused by: java.lang.IllegalStateException: Edge 'project :included:lib' (debugRuntimeElements) -> androidx.transition:transition:1.6.0 has no target nodes.";
        let parsed = BinaryStoreEdgeError::parse(":included:lib debugRuntimeClasspath", why).unwrap();
        assert_eq!(parsed.project, ":included:lib");
        assert_eq!(parsed.configuration, "debugRuntimeClasspath");
        assert_eq!(parsed.edge, "'project :included:lib' (debugRuntimeElements) -> androidx.transition:transition:1.6.0");
        assert_eq!(parsed.target.as_deref(), Some("androidx.transition:transition:1.6.0"));
        assert_eq!(
            parsed.diagnostic_command("./gradlew"),
            "./gradlew :included:lib:dependencyInsight --configuration debugRuntimeClasspath --dependency androidx.transition:transition:1.6.0"
        );

        let compile = ":included:lib debugCompileClasspath";
        assert_eq!(BinaryStoreEdgeError::parse(compile, why).unwrap(), parsed);
        let local = why.replace("configuration ':included:lib:", "configuration ':lib:");
        assert_eq!(BinaryStoreEdgeError::parse(compile, &local).unwrap(), parsed);
        let other = why.replace("configuration ':included:lib:", "configuration ':other:");
        assert_eq!(BinaryStoreEdgeError::parse(compile, &other).unwrap().project, ":other");

        // Sub-label (`: artifacts`), root project `:`, build-level `Gradle` fallback, and missing `->`.
        let sub = BinaryStoreEdgeError::parse(":included:lib debugRuntimeClasspath: artifacts", why).unwrap();
        assert_eq!(sub, parsed);
        let root_edge = BinaryStoreEdgeError::parse(
            ": debugRuntimeClasspath",
            "IllegalStateException: Edge 'project :' (debugRuntimeElements) -> com.example:dep:1.0 has no target nodes.",
        )
        .unwrap();
        assert_eq!(
            root_edge.diagnostic_command("./gradlew"),
            "./gradlew :dependencyInsight --configuration debugRuntimeClasspath --dependency com.example:dep:1.0"
        );
        let no_target = BinaryStoreEdgeError::parse(
            ":included:lib debugRuntimeClasspath",
            "IllegalStateException: Edge 'project :included:lib' (debugRuntimeElements) has no target nodes.",
        )
        .unwrap();
        assert_eq!(no_target.target, None);
        assert_eq!(no_target.diagnostic_command("./gradlew"), "./gradlew :included:lib:dependencies --configuration debugRuntimeClasspath");
        let build_level = BinaryStoreEdgeError::parse("Gradle", why).unwrap();
        assert_eq!(build_level, parsed);

        // Non-matching errors return None.
        assert_eq!(BinaryStoreEdgeError::parse(":app debugCompileClasspath: g:a:1", "Could not find g:a:1."), None);
        assert_eq!(
            BinaryStoreEdgeError::parse(":app debugRuntimeClasspath", "Problems writing to Binary store; caused by: java.nio.channels.ClosedByInterruptException"),
            None
        );
        assert_eq!(
            BinaryStoreEdgeError::parse(":app debugRuntimeClasspath", "java.lang.IllegalStateException: Edge has no target nodes."),
            None
        );

        // Strict `--require-model` still rejects the model and surfaces the edge + diagnostic
        // command, while usable compile classpaths stay readable on the parsed model.
        let (dir, mut model) = stale_project("binary-store");
        let jar = dir.join("compile.jar");
        let manifest = dir.join("AndroidManifest.xml");
        std::fs::write(&jar, "jar").unwrap();
        std::fs::write(&manifest, "<manifest/>").unwrap();
        model.artifacts = vec![Artifact { coordinates: "androidx.core:core:1.13.0".into(), path: jar.clone() }];
        model.lib_manifests = vec![Artifact { coordinates: "androidx.core:core:1.13.0".into(), path: manifest }];
        model.modules.push(Module {
            path: ":included:lib".into(),
            dir: "included/lib".into(),
            kind: Some("lib".into()),
            classpaths: vec![("debugCompileClasspath".into(), vec![0])],
            manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
            ..Module::default()
        });
        model.failed = vec![(":included:lib debugRuntimeClasspath".into(), why.into())];
        std::fs::write(dir.join(MODEL_FILE), model.write()).unwrap();

        let mut cfg = Config::new(dir.clone());
        cfg.require_model = true;
        let ((cp, loaded, warnings), _, incomplete) = read_staleness(&dir, None);
        let loaded = loaded.unwrap();
        assert_eq!(cp.unwrap(), vec![jar]);
        assert_eq!(loaded.depends_on("included/lib", "androidx.core:core"), Some(true));
        // Runtime manifests are withheld for the failed runtime configuration.
        assert_eq!(loaded.module_manifests("included/lib"), None);
        // `--require-model` strictly rejects the incomplete model with the edge + command.
        let inc = incomplete.unwrap();
        assert!(inc.contains("first missing-target-nodes edge (:included:lib debugRuntimeClasspath): 'project :included:lib' (debugRuntimeElements) -> androidx.transition:transition:1.6.0"), "{inc}");
        assert!(inc.contains("to inspect with Gradle directly:"), "{inc}");
        assert!(inc.contains(":included:lib:dependencyInsight --configuration debugRuntimeClasspath --dependency androidx.transition:transition:1.6.0"), "{inc}");
        assert!(warnings[0].contains(":included:lib:dependencyInsight --configuration debugRuntimeClasspath --dependency androidx.transition:transition:1.6.0"), "{}", warnings[0]);
        read_for(&mut cfg);
        assert!(cfg.model_incomplete.is_some_and(|w| w.contains("first missing-target-nodes edge")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
