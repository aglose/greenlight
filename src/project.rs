//! The project as a whole: what checks that need more than one file read.
//!
//! Nothing is read twice for this. While each thread checks its files it also notes facts (a
//! resource defined here, a resource used there, a class declared, whatever a check asks to
//! remember), each a few integers and byte ranges. When every file has been seen the threads'
//! facts are joined and sorted, and each project check reads the ones it needs. The cost is the
//! size of the facts, not of the project.

use crate::engine::{FileKind, Finding, SourceFile};
use crate::rules::lint::gradle_library;
use crate::rules::lint::gradle::java_level::{java_levels, may_stop_lint, may_turn_off, JavaLevels};
use crate::rules::{Fact, FactBuf, IdHash, RuleMeta, Severity, Str, CORE};
use std::cell::Cell;
use std::collections::HashSet;

thread_local! {
    /// Active check owner for the current worker thread during parallel `Engine::finish`.
    static FINISH_OWNER: Cell<Option<u16>> = const { Cell::new(None) };
}

/// Tags of the shared facts (owner `CORE`).
pub mod core {
    /// A resource is defined: `a` its type (`string`), `b` its name, `c` the configuration of the
    /// folder it is in (`es`, `night`, empty for the default); `n` is `ResFlags`.
    pub const RES_DEF: u16 = 1;
    /// A resource is used: `a` its type, `b` its name. `n` is 1 for a framework resource
    /// (`@android:…`), else 0.
    pub const RES_REF: u16 = 2;
    /// A class, interface or object is declared: `a` its fully qualified name, `b` its simple
    /// name, `c` the simple names of its supertypes, comma-separated; `n` is `ClassFlags`.
    pub const CLASS: u16 = 3;
    /// A Java source file: `a` the package it declares, `b` its name without `.java`. greenlight does
    /// not read Java; this says only that Java code is there (see `Project::java_may_declare`).
    pub const JAVA_FILE: u16 = 7;
    /// A Gradle build script applies a plugin: `a` its id (`com.android.application`), or, for
    /// `alias(libs.plugins.x.y)`, `libs.plugins.x.y` (`Project::modules_info` resolves it).
    pub const GRADLE_PLUGIN: u16 = 4;
    /// A Gradle build script depends on another module: `a` the configuration (`implementation`,
    /// `api`, …), `b` the project path (`:core:ui`; a type-safe accessor `projects.core.ui` too).
    pub const GRADLE_DEPENDENCY: u16 = 5;
    /// A Gradle build script states an SDK level with a literal: `a` is `minSdk`, `targetSdk` or
    /// `compileSdk`, `n` the level.
    pub const GRADLE_SDK: u16 = 6;
    /// A Gradle build script names a ProGuard file for the variant lint analyses by default
    /// (debug): in `defaultConfig { }` or the `debug` build type. `a` the path as written
    /// (relative to the module), `b` `consumer` for `consumerProguardFiles`, else empty.
    pub const GRADLE_PROGUARD: u16 = 8;
    /// A Gradle build script changes `resourceConfigurations` (or calls `resConfigs`): `b` the
    /// literal value it adds; `a` is `default` when that is surely done to the module's
    /// `defaultConfig { }`, `others` when it may be done to other modules (`subprojects { }`),
    /// else empty (a product flavor's, a conditional one); `n` is
    /// `RES_CONFIG_ADDS`, or `RES_CONFIG_UNREAD` (it adds what is no literal) or
    /// `RES_CONFIG_TAKES` (it may take values away, or the name is another declaration's), both
    /// without a value.
    pub const GRADLE_RES_CONFIG: u16 = 9;
    pub const RES_CONFIG_ADDS: u64 = 0;
    pub const RES_CONFIG_UNREAD: u64 = 1;
    pub const RES_CONFIG_TAKES: u64 = 2;
    /// A Gradle build script moves a source set's manifest: `srcFile(…)` (`sourceSets { … manifest }`)
    /// or the source set's `setRoot(…)`; `a` is `others` when it may do so in other modules.
    pub const GRADLE_MANIFEST_MOVED: u16 = 10;
    /// A Gradle build script says whether a library has resources (`androidResources { enable =
    /// false }`): `n` is 1 for a literal `true`, else 0; `a` as for `GRADLE_MANIFEST_MOVED`.
    pub const GRADLE_ANDROID_RESOURCES: u16 = 11;
}

/// Salt of `FactBuf::declared` entries for functions (`Project::declares_function`).
pub(crate) const FUN_SALT: u64 = 0x9e37_79b9_7f4a_7c15;

/// Bits of a `RES_DEF` fact's `n`.
pub mod res_flags {
    /// `translatable="false"`.
    pub const NOT_TRANSLATABLE: u64 = 1;
    /// Defined by a file of its own (`res/drawable/x.xml`), not an entry in a values file.
    pub const FILE: u64 = 2;
    /// An `@+id/…` in a layout.
    pub const INLINE_ID: u64 = 4;
    /// Bits 8..14: the quantities a `<plurals>` defines (zero, one, two, few, many, other).
    pub const QUANTITY_SHIFT: u32 = 8;
}

/// Bits of a `CLASS` fact's `n`.
pub mod class_flags {
    pub const ABSTRACT: u64 = 1;
    pub const INTERFACE: u64 = 2;
    pub const OBJECT: u64 = 4;
    pub const PRIVATE: u64 = 8;
    pub const INNER: u64 = 16;
    /// Nested in another class or object.
    pub const NESTED: u64 = 32;
}

pub struct Project<'a> {
    pub files: &'a [SourceFile],
    /// The project root, absolute: a project check may read a file it needs that the engine does
    /// not parse (an image's header, a ProGuard file) at `root.join(p.path(file))`.
    pub root: std::path::PathBuf,
    /// Directories that hold a Gradle build file, relative to the root (`""` for the root itself),
    /// sorted. A file belongs to the nearest such directory above it.
    pub modules: &'a [String],
    /// Whether the project has a Gradle version catalog (`gradle/libs.versions.toml`).
    pub has_version_catalog: bool,
    /// `version_catalogs`, once asked for.
    catalogs: std::sync::OnceLock<Vec<crate::catalog::Catalog>>,
    /// `unread_build`, once asked for.
    unread_build: std::sync::OnceLock<UnreadBuild>,
    /// Per module (index as in `modules`), the project modules on its compile classpath as the
    /// lint checks that look resources up across modules read them from the model
    /// (`rules::lint::resource_scope`), each worked out once a check asks for it.
    pub(crate) compile_projects: std::sync::OnceLock<crate::rules::lint::resource_scope::CompileProjects>,
    /// lint's minSdkVersion (1 when not stated: `min_sdk_known`).
    pub min_sdk: u32,
    pub min_sdk_known: bool,
    /// The stated targetSdkVersion, if any (configuration, `--target-sdk`, root manifest).
    pub target_sdk: Option<u32>,
    /// Per module (index as in `modules`), what its Gradle build says: see `ModuleInfo`.
    pub module_info: Vec<ModuleInfo>,
    /// lint's command-line layout: the root's `project.properties` says `android.library=true`.
    pub android_library: bool,
    /// Per module (index as in `modules`): the modules that check it as a dependency (`lint {
    /// checkDependencies = true }` on a module that depends on it, directly or through others).
    /// lint analyses its files in those modules' runs, as part of them: see `main_modules`.
    pub lint_covers: Vec<Vec<u32>>,
    /// The parsed project model (`.greenlight/model`), when available.
    pub model: Option<std::sync::Arc<crate::model::Model>>,
    /// The directories of the modules whose part of the model is out of date (`Config::stale_modules`).
    pub stale_modules: Vec<String>,
    /// The run's library classpath, when available.
    pub sdk_home: Option<std::path::PathBuf>,
    pub compile_sdk: Option<u32>,
    pub classpath: Vec<std::path::PathBuf>,
    /// Why the run did not read every file of the project (`Config::narrows_walk`), if it did not:
    /// what the project declares may then be more than the facts say.
    pub narrowed: Option<String>,
    /// lint's options for each module (`lint.xml` and the build's `lint { }`): see `lint_option`.
    #[allow(clippy::type_complexity)]
    lint_options: Option<Box<dyn Fn(&str, &str, &str) -> Option<String> + Send + Sync + 'a>>,
    /// `[[lint.modules]]`: SDK levels for modules neither the model nor their script states.
    pub lint_modules: Vec<crate::config::LintModule>,
    facts: Vec<Fact>,
    declared: HashSet<u64, IdHash>,
    /// Per file: its rank in lint's visiting order (`lint_rank`).
    rank: Vec<u32>,
    bytes: Vec<u8>,
    mentions: HashSet<u64, IdHash>,
    file_module: Vec<u32>,
    pub(crate) owner: u16,
    /// What `read_files` has read, by file.
    file_bytes: std::sync::Mutex<std::collections::HashMap<u32, Option<std::sync::Arc<[u8]>>>>,
}

impl<'a> Project<'a> {
    pub(crate) fn build(files: &'a [SourceFile], modules: &'a [String], has_version_catalog: bool, min_sdk: u32, bufs: Vec<FactBuf>) -> Project<'a> {
        let total: usize = bufs.iter().map(|b| b.facts.len()).sum();
        let total_bytes: usize = bufs.iter().map(|b| b.bytes.len()).sum();
        let mut facts = Vec::with_capacity(total);
        let mut bytes = Vec::with_capacity(total_bytes);
        let mut mentions: HashSet<u64, IdHash> = HashSet::default();
        let mut declared: HashSet<u64, IdHash> = HashSet::default();
        for b in bufs {
            let base = bytes.len() as u32;
            bytes.extend_from_slice(&b.bytes);
            facts.extend(b.facts.into_iter().map(|mut f| {
                f.a.start += base;
                f.b.start += base;
                f.c.start += base;
                f.ignore.start += base;
                f
            }));
            if mentions.is_empty() {
                mentions = b.mentions;
            } else {
                mentions.extend(b.mentions);
            }
            if declared.is_empty() {
                declared = b.declared;
            } else {
                declared.extend(b.declared);
            }
        }
        // Sorted by `(owner, tag, file, off)`, stably (one thread notes a whole file's facts in
        // order). Bucket by `owner` first so each owner's slice can be sorted in parallel.
        if facts.len() >= 4096 {
            let mut owner_ids: Vec<u16> = Vec::new();
            let mut owner_map: crate::sem::fx::FxMap<u16, usize> = crate::sem::fx::FxMap::default();
            let mut buckets: Vec<Vec<Fact>> = Vec::new();
            for f in facts {
                let idx = match owner_map.get(&f.owner) {
                    Some(&i) => i,
                    None => {
                        let i = buckets.len();
                        owner_map.insert(f.owner, i);
                        owner_ids.push(f.owner);
                        buckets.push(Vec::new());
                        i
                    }
                };
                buckets[idx].push(f);
            }
            let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(buckets.len());
            if threads > 1 {
                let next = std::sync::atomic::AtomicUsize::new(0);
                let mut wrapped: Vec<std::sync::Mutex<Vec<Fact>>> = buckets.into_iter().map(std::sync::Mutex::new).collect();
                std::thread::scope(|s| {
                    for _ in 0..threads {
                        let (next, wrapped) = (&next, &wrapped);
                        s.spawn(move || loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(slot) = wrapped.get(i) else { break };
                            slot.lock().unwrap().sort_by_key(|f| (f.tag, f.file, f.off));
                        });
                    }
                });
                buckets = wrapped.drain(..).map(|m| m.into_inner().unwrap()).collect();
            } else {
                for b in &mut buckets {
                    b.sort_by_key(|f| (f.tag, f.file, f.off));
                }
            }
            let mut order: Vec<(u16, usize)> = owner_ids.into_iter().enumerate().map(|(i, o)| (o, i)).collect();
            order.sort_unstable_by_key(|&(o, _)| o);
            facts = Vec::with_capacity(total);
            for (_, i) in order {
                facts.extend(std::mem::take(&mut buckets[i]));
            }
        } else {
            facts.sort_by_key(|f| (f.owner, f.tag, f.file, f.off));
        }
        let file_module: Vec<u32> = files.iter().map(|f| module_of(modules, &f.rel)).collect();
        let rank = lint_ranks(files, modules, &file_module);
        Project {
            files,
            root: std::path::PathBuf::new(),
            modules,
            has_version_catalog,
            catalogs: std::sync::OnceLock::new(),
            unread_build: std::sync::OnceLock::new(),
            compile_projects: std::sync::OnceLock::new(),
            min_sdk,
            min_sdk_known: false,
            target_sdk: None,
            module_info: modules.iter().map(|_| ModuleInfo::default()).collect(),
            android_library: false,
            lint_covers: Vec::new(),
            model: None,
            stale_modules: Vec::new(),
            sdk_home: None,
            compile_sdk: None,
            classpath: Vec::new(),
            narrowed: None,
            lint_options: None,
            lint_modules: Vec::new(),
            facts,
            declared,
            rank,
            bytes,
            mentions,
            file_module,
            owner: 0,
            file_bytes: std::sync::Mutex::new(std::collections::HashMap::new()),
        }
    }

    /// The version catalogs (`gradle/*.versions.toml`), read the first time a check asks.
    pub fn version_catalogs(&self) -> &[crate::catalog::Catalog] {
        self.catalogs.get_or_init(|| crate::catalog::Catalog::read_all(&self.root))
    }

    /// The default catalog, `libs`, if the project has it.
    pub fn version_catalog(&self) -> Option<&crate::catalog::Catalog> {
        self.version_catalogs().iter().find(|c| c.name == "libs")
    }

    /// Read what each module's Gradle build says (from the `GRADLE_*` facts its build script left)
    /// into `module_info`; `root` is where `gradle/libs.versions.toml` is looked for.
    pub(crate) fn read_gradle_model(&mut self, root: &std::path::Path) {
        let catalog = if self.has_version_catalog { std::fs::read_to_string(root.join("gradle/libs.versions.toml")).unwrap_or_default() } else { String::new() };
        let mut info: Vec<ModuleInfo> = self.modules.iter().map(|_| ModuleInfo::default()).collect();
        for f in self.core(core::GRADLE_PLUGIN) {
            let m = self.module(f.file);
            if m == u32::MAX || !self.path(f.file).ends_with("build.gradle.kts") {
                continue;
            }
            let mut id = self.str(f.a).to_string();
            if let Some(alias) = id.strip_prefix("libs.plugins.") {
                id = catalog_plugin(&catalog, alias).unwrap_or(id.clone());
            }
            let mi = &mut info[m as usize];
            match id.as_str() {
                "com.android.application" => mi.kind = ModuleKind::Application,
                "com.android.library" | "com.android.kotlin.multiplatform.library" | "com.android.dynamic-feature" if mi.kind != ModuleKind::Application => mi.kind = ModuleKind::Library,
                _ => {}
            }
            mi.plugins.push(id);
        }
        let settings = std::fs::read_to_string(root.join("settings.gradle.kts")).unwrap_or_default();
        let remaps = project_dir_remaps(&settings);
        for f in self.core(core::GRADLE_DEPENDENCY) {
            let m = self.module(f.file);
            if m == u32::MAX {
                continue;
            }
            if let Some(d) = self.module_of_project_path(self.str(f.b), &remaps) {
                let mi = &mut info[m as usize];
                if d != m && !mi.dependencies.contains(&d) {
                    mi.dependencies.push(d);
                }
                if d != m {
                    mi.script_dependencies.push((d, f.a));
                }
            }
        }
        for f in self.core(core::GRADLE_SDK) {
            let m = self.module(f.file);
            if m == u32::MAX {
                continue;
            }
            let level = if f.n == u64::MAX {
                // `libs.versions.x.get().toInt()`.
                match catalog_entry(&catalog, "[versions]", self.str(f.b)).and_then(|v| v.trim_matches('"').parse().ok()) {
                    Some(v) => v,
                    None => continue,
                }
            } else {
                f.n as u32
            };
            let mi = &mut info[m as usize];
            match self.str(f.a) {
                "minSdk" => mi.min_sdk = Some(level),
                "targetSdk" => mi.target_sdk = Some(level),
                "compileSdk" => mi.compile_sdk = Some(level),
                _ => {}
            }
        }
        for f in self.core(core::GRADLE_PROGUARD) {
            let m = self.module(f.file);
            if m == u32::MAX || !self.path(f.file).ends_with("build.gradle.kts") {
                continue;
            }
            let mi = &mut info[m as usize];
            if self.str(f.b) == "consumer" && mi.kind != ModuleKind::Library {
                continue;
            }
            let path = join_rel(&self.modules[m as usize], self.str(f.a));
            if !mi.proguard_files.contains(&path) {
                mi.proguard_files.push(path);
            }
        }
        // What takes values away counts last: when it runs (in `finalizeDsl { }`, in a function of the
        // script) is not known.
        let (takes, adds): (Vec<&Fact>, Vec<&Fact>) = self.core(core::GRADLE_RES_CONFIG).iter().partition(|f| f.n == core::RES_CONFIG_TAKES);
        for f in adds.into_iter().chain(takes) {
            let sure = self.str(f.a) == "default";
            let own = self.module_of_script(f);
            for d in info[own.map_or(0..self.modules.len(), |m| m..m + 1)].iter_mut().map(|mi| &mut mi.densities) {
                match f.n {
                    core::RES_CONFIG_ADDS if own.is_some() && sure => d.keep(self.str(f.b)),
                    core::RES_CONFIG_ADDS => d.open |= is_applicable_density(self.str(f.b)),
                    core::RES_CONFIG_UNREAD => d.open = true,
                    _ => *d = Densities::unknown(),
                }
            }
        }
        for f in self.core(core::GRADLE_MANIFEST_MOVED) {
            let about = self.module_of_script(f).map_or(0..self.modules.len(), |m| m..m + 1);
            info[about].iter_mut().for_each(|mi| mi.manifest_moved = true);
        }
        for (mi, m) in info.iter_mut().zip(self.modules) {
            // Gradle takes the Groovy script of the two.
            if !mi.densities.every.is_empty() && root.join(m).join("build.gradle").is_file() {
                mi.densities = Densities::unknown();
            }
        }
        if let Some(model) = self.model.as_deref() {
            for (idx, m_dir) in self.modules.iter().enumerate() {
                let Some(mm) = model.find_module(m_dir) else { continue };
                let mi = &mut info[idx];
                // Of a module whose part of the model is out of date, neither says.
                mi.densities = if self.stale_modules.contains(m_dir) { Densities::unknown() } else { Densities::of_model(mm, &mi.densities) };
                if let Some(k) = mm.kind.as_deref() {
                    match k {
                        "app" => {
                            mi.kind = ModuleKind::Application;
                            if !mi.plugins.iter().any(|p| p == "com.android.application") {
                                mi.plugins.push("com.android.application".into());
                            }
                        }
                        "lib" | "feature" => {
                            if mi.kind != ModuleKind::Application {
                                mi.kind = ModuleKind::Library;
                            }
                            if !mi.plugins.iter().any(|p| p.starts_with("com.android.")) {
                                mi.plugins.push("com.android.library".into());
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(v) = mm.min_sdk {
                    mi.min_sdk = Some(v);
                }
                if let Some(v) = mm.target_sdk {
                    mi.target_sdk = Some(v);
                }
                if let Some(v) = mm.compile_sdk {
                    mi.compile_sdk = Some(v);
                }
                if !mm.res_configs.is_empty() {
                    mi.res_configs = mm.res_configs.clone();
                }
                if mm.vector_support_lib.is_some() {
                    mi.vector_support_lib = mm.vector_support_lib;
                }
                for dep_path in &mm.project_deps {
                    if let Some(dep_mod) = model.modules.iter().find(|d| &d.path == dep_path) {
                        let dep_dir = if dep_mod.dir == "." { "" } else { dep_mod.dir.as_str() };
                        if let Some(d_idx) = self.modules.iter().position(|d| d == dep_dir) {
                            let d_u32 = d_idx as u32;
                            if d_u32 != idx as u32 && !mi.dependencies.contains(&d_u32) {
                                mi.dependencies.push(d_u32);
                            }
                        }
                    }
                }
            }
        }
        // A library without resources (`LibraryAndroidResources.enable`, on by default).
        let default_off = std::fs::read(root.join("gradle.properties"))
            .is_ok_and(|text| crate::model::key::properties(&text).iter().any(|(k, v)| k == "android.library.defaults.buildfeatures.androidresources" && !v.trim().eq_ignore_ascii_case("true")));
        let mut own_word: Vec<Option<bool>> = vec![None; info.len()];
        let mut others_off = default_off;
        for f in self.core(core::GRADLE_ANDROID_RESOURCES) {
            let on = f.n == 1;
            match self.module_of_script(f) {
                Some(m) => own_word[m] = Some(own_word[m].unwrap_or(true) && on),
                None => others_off |= !on,
            }
        }
        for (mi, own) in info.iter_mut().zip(own_word) {
            let library = mi.kind != ModuleKind::Application && !mi.plugins.iter().any(|p| p == "com.android.dynamic-feature");
            mi.no_resources = library && !own.unwrap_or(!others_off);
        }
        // `[[lint.modules]]`: the levels greenlight.toml gives a module, where nothing else does.
        for (idx, m_dir) in self.modules.iter().enumerate() {
            let Some(lm) = self.lint_modules.iter().find(|lm| lm.names(m_dir)) else { continue };
            let mi = &mut info[idx];
            if mi.min_sdk.is_none() {
                mi.min_sdk = lm.min_sdk;
            }
            if mi.target_sdk.is_none() {
                mi.target_sdk = lm.target_sdk;
            }
        }
        self.module_info = info;
        let mut remapped = false;
        for (f_idx, sf) in self.files.iter().enumerate() {
            if let Some((mm, _)) = self.model.as_deref().and_then(|m| m.source_dir_for_file(&sf.rel)) {
                let mod_dir = if mm.dir == "." { "" } else { mm.dir.as_str() };
                if let Some(m_idx) = self.modules.iter().position(|d| d == mod_dir) {
                    let m_u32 = m_idx as u32;
                    if self.file_module[f_idx] != m_u32 {
                        self.file_module[f_idx] = m_u32;
                        remapped = true;
                    }
                }
            }
        }
        if remapped {
            self.rank = lint_ranks(self.files, self.modules, &self.file_module);
        }
        // A project without Gradle says what it is in `project.properties` (Eclipse/ADT style).
        if let Ok(props) = std::fs::read_to_string(root.join("project.properties")) {
            self.android_library = props.lines().any(|l| {
                let l = l.trim();
                l.strip_prefix("android.library").map(|r| r.trim_start().strip_prefix('=').map(|v| v.trim() == "true")) == Some(Some(true))
            });
        }
    }

    /// The module a build script's fact is about: the script's own, unless it configures others (`a` is
    /// `others`). `None`: it may be about any (the root's `subprojects { }`, a script others apply).
    fn module_of_script(&self, f: &Fact) -> Option<usize> {
        let (m, path) = (self.module(f.file) as usize, self.path(f.file));
        let own = path.rsplit('/').next() == Some("build.gradle.kts") && (path.contains('/') || self.str(f.a) == "default");
        (own && m < self.modules.len() && self.str(f.a) != "others").then_some(m)
    }

    /// The densities the build keeps for the module of `file`, as the model or the build scripts
    /// say; `None` where a part of the build greenlight does not read may say otherwise, or for
    /// a file of no module.
    pub fn densities(&self, file: u32) -> Option<&Densities> {
        self.module_info(file).map(|mi| &mi.densities).filter(|d| d.modelled || !self.unread_build().res_configs)
    }

    /// What the parts of the build greenlight does not follow name: see `UnreadBuild`. Read the first
    /// time a check asks.
    pub fn unread_build(&self) -> &UnreadBuild {
        self.unread_build.get_or_init(|| UnreadBuild::read(&self.root, self.files))
    }

    /// Whether a file is in a test source set (`src/test/`, `src/androidTest/`, …), which lint
    /// does not analyse unless `checkTestSources` is on. Files there are still listed (a
    /// project check sees every file); a check that must not count them asks this.
    pub fn in_test_sources(&self, file: u32) -> bool {
        in_test_sources_at(self.model.as_deref(), &self.files[file as usize].rel)
    }

    /// Whether the project has Java sources at all.
    pub fn has_java(&self) -> bool {
        !self.core(core::JAVA_FILE).is_empty()
    }

    /// Whether a module (an index into `modules`) has Java sources.
    pub fn has_java_in_module(&self, module: u32) -> bool {
        self.core(core::JAVA_FILE).iter().any(|f| self.module(f.file) == module)
    }

    /// Whether Java code may declare the class with this fully qualified name (`a.b.C`, or a
    /// nested `a.b.C.D`): some Java file is in its package, or in a package it could be nested
    /// under. greenlight does not read Java, so this is the conservative answer: a project check that
    /// would report a class as missing, or conclude that nothing handles something, stays silent
    /// where it says yes. Never wrong when it says no.
    pub fn java_may_declare(&self, fq: &[u8]) -> bool {
        let files = self.core(core::JAVA_FILE);
        if files.is_empty() {
            return false;
        }
        let mut cut = fq.len();
        while let Some(dot) = fq[..cut].iter().rposition(|&b| b == b'.') {
            let package = &fq[..dot];
            if files.iter().any(|f| self.s(f.a) == package) {
                return true;
            }
            cut = dot;
        }
        // A file in the default package declares classes with no package (`C`, nested `C.D`): it
        // can only be the one whose first segment is that file's class.
        let first = fq.split(|&b| b == b'.').next().unwrap_or(fq);
        files.iter().any(|f| f.a.len == 0 && self.s(f.b) == first)
    }

    /// Whether Kotlin code in the project declares something by this name: a class, object,
    /// function, property, parameter, type alias or enum entry. Never wrong when it says no.
    pub fn declares(&self, name: &[u8]) -> bool {
        self.declared.contains(&crate::rules::name_hash(name))
    }

    /// Whether Kotlin code in the project declares a function by this name.
    pub fn declares_function(&self, name: &[u8]) -> bool {
        self.declared.contains(&(crate::rules::name_hash(name) ^ FUN_SALT))
    }

    /// A file's rank in the order lint visits files (smaller first): module by module; within a
    /// module, source set by source set (`main` first, as the build model lists them), and in a
    /// `res` directory the folders by name (`values` before `values-v21`), then the files by name.
    /// Paths compare component by component, so `layout/a.xml` comes before `layout-land/a.xml`.
    pub fn lint_rank(&self, file: u32) -> u32 {
        self.rank[file as usize]
    }

    /// This check's facts under a tag, in lint's visiting order (`lint_rank`), and within a file
    /// by offset, then in the order they were noted.
    pub fn own_lint_order(&self, tag: u16) -> Vec<&Fact> {
        self.lint_order(self.own(tag))
    }

    /// The shared facts under a tag, in lint's visiting order.
    pub fn core_lint_order(&self, tag: u16) -> Vec<&Fact> {
        self.lint_order(self.core(tag))
    }

    fn lint_order<'f>(&self, facts: &'f [Fact]) -> Vec<&'f Fact> {
        let mut v: Vec<&Fact> = facts.iter().collect();
        // Stable: equal keys keep the order they were noted in.
        v.sort_by_key(|f| (self.rank[f.file as usize], f.off));
        v
    }

    /// The resource folder a file is in (`res/values-fr` of `res/values-fr/strings.xml`), as the
    /// index of its `FileKind::Dir` entry, for reporting at the folder (`ProjectSink::report_dir`).
    pub fn dir_of(&self, file: u32) -> Option<u32> {
        let rel = &self.files[file as usize].rel;
        let dir = &rel[..rel.rfind('/')?];
        let i = self.files.binary_search_by(|f| f.rel.as_str().cmp(dir)).ok()?;
        (self.files[i].kind == FileKind::Dir).then_some(i as u32)
    }

    /// The module a file belongs to, and what its build says (`None` outside any module).
    pub fn module_info(&self, file: u32) -> Option<&ModuleInfo> {
        self.module_info.get(self.module(file) as usize)
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes of one of a fact's strings.
    #[inline]
    pub fn s(&self, s: Str) -> &[u8] {
        &self.bytes[s.start as usize..(s.start + s.len) as usize]
    }

    #[inline]
    pub fn str(&self, s: Str) -> &str {
        std::str::from_utf8(self.s(s)).unwrap_or("")
    }

    fn range(&self, owner: u16, tag: u16) -> &[Fact] {
        let lo = self.facts.partition_point(|f| (f.owner, f.tag) < (owner, tag));
        let hi = self.facts.partition_point(|f| (f.owner, f.tag) <= (owner, tag));
        &self.facts[lo..hi]
    }

    /// Runs `f` with `owner` as the active check owner on the current thread (used by parallel
    /// `Engine::finish` so checks can read `p.own(...)` concurrently without mutating `Project`).
    pub(crate) fn with_owner<R>(&self, owner: u16, f: impl FnOnce() -> R) -> R {
        struct Guard(Option<u16>);
        impl Drop for Guard {
            fn drop(&mut self) {
                FINISH_OWNER.with(|c| c.set(self.0));
            }
        }
        let prev = FINISH_OWNER.with(|c| c.replace(Some(owner)));
        let _guard = Guard(prev);
        f()
    }

    #[inline]
    fn active_owner(&self) -> u16 {
        FINISH_OWNER.with(|c| c.get()).unwrap_or(self.owner)
    }

    pub fn all_own(&self) -> &[Fact] {
        let owner = self.active_owner();
        let lo = self.facts.partition_point(|f| f.owner < owner);
        let hi = self.facts.partition_point(|f| f.owner <= owner);
        &self.facts[lo..hi]
    }

    /// The facts the running check recorded under a tag, ordered by file and position.
    pub fn own(&self, tag: u16) -> &[Fact] {
        self.range(self.active_owner(), tag)
    }

    /// The shared facts under a tag (`core::RES_DEF`, …), ordered by file and position.
    pub fn core(&self, tag: u16) -> &[Fact] {
        self.range(CORE, tag)
    }

    /// Whether any Kotlin code mentions this name after a dot (`R.string.NAME`, `Alias.NAME`), or
    /// a check noted it with `out.mention`. Never wrong when it says no.
    pub fn mentioned(&self, name: &[u8]) -> bool {
        self.mentions.contains(&crate::rules::name_hash(name))
    }

    /// Note which modules check which as a dependency: `covers` is `lintopts::covers`' answer (a
    /// checking module's directory and those of the modules it depends on).
    pub(crate) fn set_lint_covers(&mut self, covers: &[(String, Vec<String>)]) {
        let index = |dir: &String| self.modules.iter().position(|m| m == dir).map(|i| i as u32);
        let mut by_module: Vec<Vec<u32>> = vec![Vec::new(); self.modules.len()];
        for (checker, reached) in covers {
            let Some(c) = index(checker) else { continue };
            for m in reached.iter().filter_map(index) {
                if m != c && !by_module[m as usize].contains(&c) {
                    by_module[m as usize].push(c);
                }
            }
        }
        self.lint_covers = by_module;
    }

    /// Read lint's options (`lint_option`) from the run's configuration.
    pub(crate) fn set_lint_options(&mut self, cfg: &'a crate::config::Config) {
        let r = std::sync::Mutex::new(crate::lintopts::Resolver::new(cfg));
        self.lint_options = Some(Box::new(move |rel, id, name| r.lock().ok()?.option(rel, id, name)));
    }

    /// The value of option `name` of lint issue `id` where `file` is (`<option name value>` of an
    /// `<issue>` in the `lint.xml` files that apply to its module: `lintopts::Resolver::option`).
    /// `None` when none sets it, or the run has no configuration to read.
    pub fn lint_option(&self, file: u32, id: &str, name: &str) -> Option<String> {
        (self.lint_options.as_ref()?)(self.path(file), id, name)
    }

    /// lint's "main project" for a file's findings: the module whose lint run reports them. A
    /// module that checks its dependencies (`checkDependencies = true`) reports the findings of
    /// the modules it depends on, judged against its own build (its minSdkVersion, its
    /// desugaring, its resources); several may check one module. A module no other checks is
    /// its own main project.
    pub fn main_modules(&self, file: u32) -> Vec<u32> {
        let m = self.module(file);
        match self.lint_covers.get(m as usize) {
            Some(c) if !c.is_empty() => c.clone(),
            _ => vec![m],
        }
    }

    /// The module a file belongs to, as an index into `modules`.
    #[inline]
    pub fn module(&self, file: u32) -> u32 {
        self.file_module[file as usize]
    }

    pub fn path(&self, file: u32) -> &str {
        &self.files[file as usize].rel
    }

    /// A file's length in bytes, from the file system (the file is not opened).
    pub fn file_len(&self, file: u32) -> Option<u64> {
        std::fs::metadata(self.root.join(self.path(file))).ok().map(|m| m.len())
    }

    /// The contents of files of the project that the engine does not parse (images), read from
    /// disk on every core, each at most once a run: `f(file, bytes)` for each of `files`, in that
    /// order. `bytes` is `None` for a file that cannot be read. A file asked for again (by this
    /// check or another) is not read again.
    pub fn read_files<T: Send>(&self, files: &[u32], f: impl Fn(u32, Option<&[u8]>) -> T + Sync) -> Vec<T> {
        let one = |file: u32| -> T {
            let cached = self.file_bytes.lock().unwrap().get(&file).cloned();
            let bytes = match cached {
                Some(b) => b,
                None => {
                    let b: Option<std::sync::Arc<[u8]>> = std::fs::read(self.root.join(self.path(file))).ok().map(Into::into);
                    if std::env::var_os("GREENLIGHT_TRACE_READS").is_some() {
                        eprintln!("read {}", self.path(file));
                    }
                    self.file_bytes.lock().unwrap().entry(file).or_insert(b).clone()
                }
            };
            f(file, bytes.as_deref())
        };
        par_map(files, one)
    }

    /// The first `n` bytes of files, for a check that looks no further (a magic number, a first
    /// line): `f(file, bytes, complete)` for each of `files`, in that order, on every core. `bytes`
    /// is `None` for a file that cannot be read; `complete` says the bytes are the whole file
    /// (it is no longer than `n`), so a check that needs more asks `read_files` for those files.
    /// Nothing is kept: a file already read whole (`read_files`) answers from memory, the others
    /// are opened for `n` bytes only.
    pub fn read_prefixes<T: Send>(&self, files: &[u32], n: usize, f: impl Fn(u32, Option<&[u8]>, bool) -> T + Sync) -> Vec<T> {
        let one = |file: u32| -> T {
            let cached = self.file_bytes.lock().unwrap().get(&file).cloned();
            if let Some(b) = cached {
                return match b.as_deref() {
                    Some(b) => f(file, Some(&b[..b.len().min(n)]), b.len() <= n),
                    None => f(file, None, false),
                };
            }
            use std::io::Read;
            let mut buf = Vec::new();
            let read = std::fs::File::open(self.root.join(self.path(file))).and_then(|h| h.take(n as u64 + 1).read_to_end(&mut buf));
            if std::env::var_os("GREENLIGHT_TRACE_READS").is_some() {
                eprintln!("read {} (first {n} bytes)", self.path(file));
            }
            if read.is_err() {
                return f(file, None, false);
            }
            let complete = buf.len() <= n;
            buf.truncate(n);
            f(file, Some(&buf), complete)
        };
        par_map(files, one)
    }
}

/// `one` on each of `files`, on every core (a few files at a time per core), results in order.
fn par_map<T: Send>(files: &[u32], one: impl Fn(u32) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(files.len().div_ceil(4));
    if threads <= 1 {
        return files.iter().map(|&file| one(file)).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<Option<T>> = (0..files.len()).map(|_| None).collect();
    let parts: Vec<Vec<(usize, T)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= files.len() {
                            break;
                        }
                        done.push((i, one(files[i])));
                    }
                    done
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("reader panicked")).collect()
    });
    for (i, t) in parts.into_iter().flatten() {
        out[i] = Some(t);
    }
    out.into_iter().map(|t| t.expect("every file was read")).collect()
}

/// What a module's Gradle build script says, as far as greenlight reads it (literal values in
/// `build.gradle.kts`: no convention plugins, no Groovy scripts).
#[derive(Clone, Debug, Default)]
pub struct ModuleInfo {
    pub kind: ModuleKind,
    /// Plugin ids it applies (`alias(libs.plugins.x)` resolved through the version catalog).
    pub plugins: Vec<String>,
    /// The modules it depends on (`project(":x")`, `projects.x`), as indices into `modules`, in
    /// the order the build script names them.
    pub dependencies: Vec<u32>,
    /// What its build script declares on other modules: the module, and the configuration
    /// (`implementation`, `api`, `testImplementation`, …, read with `Project::s`), in the order
    /// the script names them. From the script only, not the model.
    pub script_dependencies: Vec<(u32, Str)>,
    pub min_sdk: Option<u32>,
    pub target_sdk: Option<u32>,
    pub compile_sdk: Option<u32>,
    /// The ProGuard files of the debug variant (what `./gradlew lint` analyses), as paths
    /// relative to the project root: `proguardFiles(…)` in `defaultConfig` or the `debug` build
    /// type, and a library's `consumerProguardFiles(…)`.
    pub proguard_files: Vec<String>,
    /// `android.defaultConfig.vectorDrawables.useSupportLibrary` from `.greenlight/model`, if known.
    pub vector_support_lib: Option<bool>,
    /// `defaultConfig.resourceConfigurations` (`resConfigs`) from `.greenlight/model`.
    pub res_configs: Vec<String>,
    /// The densities among them, from the script or the model.
    pub densities: Densities,
    /// Its build script moves a source set's manifest, so `src/main/AndroidManifest.xml` may be
    /// none of the module's (the model says where they are).
    pub manifest_moved: bool,
    /// A library whose build turns its resources off (`androidResources { enable = false }`): lint
    /// then has neither its `res` directories nor its `resourceConfigurations`.
    pub no_resources: bool,
}

/// lint's `Project.getApplicableDensities()`: the densities the build keeps, those its variant's
/// `resourceConfigurations` name (`defaultConfig`'s and the product flavors' together).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Densities {
    /// Those every variant of the module keeps (`hdpi`), sorted. None, with `open` false: the
    /// build restricts no density (lint's `null`).
    pub every: Vec<String>,
    /// Whether a variant may keep others, which greenlight cannot tell: a product flavor names one,
    /// the script computes them, or a script that is not the module's own names one.
    pub open: bool,
    /// The model says so, whatever the scripts do.
    pub modelled: bool,
}

impl Densities {
    fn unknown() -> Densities {
        Densities { open: true, ..Densities::default() }
    }

    fn keep(&mut self, name: &str) {
        if is_applicable_density(name) {
            if let Err(at) = self.every.binary_search_by(|d| d.as_str().cmp(name)) {
                self.every.insert(at, name.to_string());
            }
        }
    }

    /// What the model says, which has the values of the `defaultConfig` and of every flavor in
    /// one list: `script` (what the build script says) tells them apart for a module with flavors.
    fn of_model(module: &crate::model::Module, script: &Densities) -> Densities {
        let mut all = Densities { modelled: true, ..Densities::default() };
        module.res_configs.iter().for_each(|c| all.keep(c));
        if all.every.is_empty() {
            // Nothing, or a model written before it had them.
            all.open = script.open || !script.every.is_empty();
            return all;
        }
        // AGP names a configuration by its variant: `debugCompileClasspath` is that of a module
        // without flavors, `freeDebugCompileClasspath` of one with them.
        let names = module.classpaths.iter().chain(&module.manifests).map(|(name, _)| name.as_str());
        if names.into_iter().any(|n| matches!(n, "debugCompileClasspath" | "debugRuntimeClasspath" | "releaseCompileClasspath" | "releaseRuntimeClasspath")) {
            return all;
        }
        let every: Vec<String> = all.every.iter().filter(|d| script.every.contains(d)).cloned().collect();
        Densities { open: every.len() != all.every.len(), every, modelled: false }
    }
}

/// What is named where greenlight does not follow a build: in its Groovy scripts, wherever they are, in
/// the Kotlin ones the run leaves out (`exclude`), and in the sources of `buildSrc` and of included
/// builds (what has settings of its own, or the root's settings name in an `includeBuild`). What is
/// done there, and to which module, is not known.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnreadBuild {
    /// `resourceConfigurations` or `resConfigs`.
    pub res_configs: bool,
    /// `androidResources`.
    pub android_resources: bool,
    /// What may give a module other libraries than it declares, or have lint analyse another variant
    /// (`gradle_library::changes_in`): here, in a script other than a project's `build.gradle.kts`, which may
    /// be applied to any, and, of the projects' own scripts, only one that configures other projects.
    pub library_changes: u64,
    /// A library that may name the watch feature (`names_watch_library`), in any script but a
    /// module's own, which only that module goes by, or in a version catalog outside `gradle/` or a
    /// `gradle.properties`.
    pub watch_libraries: bool,
    /// A project or such a library in the sources of `buildSrc` or an included build, or in such a
    /// file: a module may depend on another, or on such a library, by it.
    pub dependencies: bool,
    /// `android.hardware.type.watch` in a manifest of an included build, or of an `.aar` file: a
    /// module may have either by a coordinate, or the file.
    pub watch_manifests: bool,
    /// One of `VARIANT_CHOICES`, in the same scripts and sources as `watch_libraries`.
    pub variants: bool,
    /// `extendsFrom`, in the same: a configuration may have another's dependencies.
    pub extends: bool,
    /// A manifest put elsewhere, added or changed, in the same scripts and sources.
    pub manifests: bool,
    /// The Java levels set in the same, a catalog's versions unread.
    pub java_levels: JavaLevels,
    /// What may keep lint from running in a module, and options of lint's, in the same.
    pub stops_lint: bool,
    pub lint_options: bool,
}

/// Whether an external library may name `android.hardware.type.watch` in its manifest, by its
/// coordinate or a part of it: Horologist's (most do, 0.8.4-alpha), and any with `wear` or `watch` in
/// it (`co.tryterra:terra-wearos`, `org.jraf:android-wear-color-picker`), but for groups none of
/// whose libraries does.
pub fn is_watch_library(coordinate: &str) -> bool {
    const NONE_DOES: &[&str] = &["androidx.", "com.google.android.wearable", "com.google.android.support", "com.google.android.gms", "com.squareup.leakcanary"];
    let c = coordinate.to_ascii_lowercase();
    ["horologist", "wear", "watch"].iter().any(|w| c.contains(w)) && !NONE_DOES.iter().any(|group| c.starts_with(group))
}

/// Whether a build script, a source of the build, a version catalog or a `gradle.properties` may name
/// such a library: a coordinate, or a string that may be a part of one (`"crashreport-wear"`) and is
/// not said to be another name (`namespace = "com.example.wear"`, a module the settings include).
pub fn names_watch_library(text: &str) -> bool {
    let includes = text.contains("include") && !text.contains("library(");
    text.lines().any(|line| {
        let other = includes || ["amespace", "applicationId", "rootProject.name"].iter().any(|name| line.contains(name));
        line.split(['"', '\'']).enumerate().any(|(n, piece)| {
            let names = piece.split(|c: char| !(c.is_ascii_alphanumeric() || "._-:${}".contains(c)));
            names.filter(|name| is_watch_library(name) && !name.starts_with(':')).any(|name| {
                let coordinate = name.split_once(':').is_some_and(|(_, artifact)| !artifact.is_empty());
                coordinate || n % 2 == 1 && !other || name.to_ascii_lowercase().contains("horologist")
            })
        })
    })
}

/// The feature whose name in its merged manifest makes a module a Wear app to lint.
pub const WATCH_FEATURE: &[u8] = b"android.hardware.type.watch";

/// What a build may name to have lint analyse another variant than the debug one.
pub const VARIANT_CHOICES: &[&str] = &["isDefault", "setDefault", "testBuildType", "beforeVariants", "variantFilter"];

impl UnreadBuild {
    fn read(root: &std::path::Path, files: &[SourceFile]) -> UnreadBuild {
        let scripts: HashSet<&str> = files.iter().map(|f| f.rel.as_str()).filter(|f| f.ends_with(".gradle.kts")).collect();
        let mut found = UnreadBuild::default();
        let settings = ["settings.gradle.kts", "settings.gradle"].map(|s| std::fs::read_to_string(root.join(s)).unwrap_or_default());
        let included: Vec<&str> = settings.iter().flat_map(|s| included_builds(s)).collect();
        // (directory, whether it is in `buildSrc` or an included build)
        let mut dirs = vec![(String::new(), false)];
        while let Some((dir, build)) = dirs.pop() {
            for e in std::fs::read_dir(root.join(&dir)).into_iter().flatten().flatten() {
                let (path, name) = (e.path(), e.file_name());
                let name = name.to_string_lossy();
                let rel = join_rel(&dir, &name);
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    let build = build || name == "buildSrc" || included.contains(&rel.as_str()) || ["settings.gradle.kts", "settings.gradle"].iter().any(|s| path.join(s).is_file());
                    // `buildSrc/src/main/kotlin/com/example/build`: a package may have any name.
                    let skipped = crate::skipped::NAMES.contains(&&*name) && !(build && rel.split('/').any(|part| part == "src"));
                    if !name.starts_with('.') && !skipped && (build || name != "src") {
                        dirs.push((rel, build));
                    }
                    continue;
                }
                if build && name == "AndroidManifest.xml" {
                    found.watch_manifests |= std::fs::read(&path).is_ok_and(|text| names_watch(&text));
                } else if name.ends_with(".aar") {
                    found.watch_manifests |= aar_manifest(&path).is_none_or(|text| names_watch(&text));
                } else if name == "gradle.properties" || name.ends_with(".toml") && !(dir == "gradle" && name.ends_with(".versions.toml")) {
                    let names = std::fs::read_to_string(&path).is_ok_and(|text| names_watch_library(&text));
                    found.watch_libraries |= names;
                    found.dependencies |= names;
                }
                let unread = name.ends_with(".gradle")
                    || name.ends_with(".gradle.kts") && !scripts.contains(rel.as_str())
                    || build && [".kt", ".kts", ".java", ".groovy"].iter().any(|x| name.ends_with(x));
                if !unread && !name.ends_with(".gradle.kts") {
                    continue;
                }
                let text = std::fs::read(&path).unwrap_or_default();
                let text = String::from_utf8_lossy(&text);
                let reaches_others = match &*name {
                    "build.gradle.kts" if !unread => gradle_library::configures_another(&text),
                    "build.gradle" | "build.gradle.kts" => gradle_library::configures_others(&text),
                    _ => true,
                };
                if build || reaches_others {
                    // An included build's settings are for its own catalogs.
                    let own = if build && name.starts_with("settings.gradle") { gradle_library::CATALOG } else { 0 };
                    found.library_changes |= gradle_library::changes_in(&text) & !own;
                }
                // A build script of `buildSrc` or an included build applies to that build alone.
                if !matches!(&*name, "build.gradle" | "build.gradle.kts") && !(build && name.starts_with("settings.gradle")) {
                    found.library_changes |= gradle_library::applied_in(&text, None, dir.split('/').filter(|s| !s.is_empty()).count());
                }
                // `settings.gradle.kts`, `dependencies.gradle.kts`: read, but not for what they name.
                let shared = build || !matches!(&*name, "build.gradle" | "build.gradle.kts");
                if unread || shared {
                    // Java's `getResourceConfigurations()` too.
                    found.res_configs |= unread && ["esourceConfigurations", "resConfig", "ResConfig"].iter().any(|w| text.contains(w));
                    found.android_resources |= unread && text.contains("ndroidResources");
                    let watch_library = shared && names_watch_library(&text);
                    found.watch_libraries |= watch_library;
                    found.variants |= shared && VARIANT_CHOICES.iter().any(|w| text.contains(w));
                    if shared {
                        found.java_levels = found.java_levels.and(java_levels(&text, |_| None));
                        found.stops_lint |= may_stop_lint(&text);
                        found.lint_options |= may_turn_off(&text);
                        // Other sources and scripts, which are not looked for.
                        found.java_levels.unread |= build && ["srcDir", "SrcDir", "apply(from", "apply from", "\"from\""].iter().any(|w| text.contains(w));
                    }
                    found.extends |= shared && text.contains("extendsFrom");
                    // A task that only reads the merged manifest changes nothing.
                    let changes = text.contains("MERGED_MANIFEST") && ["toTransform", "toCreate"].iter().any(|w| text.contains(w));
                    let moves = text.contains("srcFile") && text.contains("manifest");
                    found.manifests |= (shared || dir.is_empty()) && (changes || moves || ["StaticManifestFile", "GeneratedManifestFile"].iter().any(|w| text.contains(w)));
                    found.dependencies |= build && (watch_library || ["roject(", "rojects", "evaluationDependsOn"].iter().any(|w| text.contains(w)));
                }
            }
        }
        found
    }
}

/// The directories a settings script includes builds from, as `includeBuild("build-logic")` says.
fn included_builds(settings: &str) -> impl Iterator<Item = &str> {
    settings.split("includeBuild").skip(1).filter_map(|after| {
        let quoted = after.trim_start_matches(['(', ' ']);
        let dir = quoted.strip_prefix(['"', '\''])?.split(['"', '\'']).next()?;
        Some(dir.trim_start_matches("./").trim_end_matches('/'))
    })
}

fn names_watch(manifest: &[u8]) -> bool {
    manifest.windows(WATCH_FEATURE.len()).any(|w| w == WATCH_FEATURE)
}

/// The manifest in an `.aar` file; `None` when it cannot be read.
fn aar_manifest(path: &std::path::Path) -> Option<Vec<u8>> {
    use crate::classpath::zip::{Store, Zip};
    let file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let zip = Zip::open(Store::File(file, len)).ok()?;
    let at = zip.entries().find(|(_, name)| *name == b"AndroidManifest.xml")?.0;
    zip.read(at, &mut 0).ok()
}

/// A `resourceConfigurations` value `getApplicableDensities` counts: `Density.getEnum(name)`, by its
/// exact name, `isRecommended()` (not `tvdpi`) and neither `nodpi` nor `anydpi`.
fn is_applicable_density(name: &str) -> bool {
    matches!(name, "ldpi" | "mdpi" | "hdpi" | "xhdpi" | "xxhdpi" | "xxxhdpi")
}

/// The project and external AAR manifests that form a main module's merged manifest.
#[derive(Clone, Debug, Default)]
pub struct MergedManifests {
    /// File indices into `Project::files` for the main module and its transitive project dependencies.
    pub project_files: Vec<u32>,
    /// External AAR `AndroidManifest.xml` paths from `.greenlight/model`.
    pub external_paths: Vec<std::path::PathBuf>,
}

impl Project<'_> {
    /// `main_mod` followed by all transitive local project dependencies (breadth-first, deduplicated).
    pub fn transitive_deps(&self, main_mod: u32) -> Vec<u32> {
        let mut out = Vec::new();
        if (main_mod as usize) >= self.module_info.len() {
            return out;
        }
        out.push(main_mod);
        let mut head = 0;
        while head < out.len() {
            let cur = out[head];
            head += 1;
            if let Some(mi) = self.module_info.get(cur as usize) {
                for &dep in &mi.dependencies {
                    if (dep as usize) < self.module_info.len() && !out.contains(&dep) {
                        out.push(dep);
                    }
                }
            }
        }
        out
    }

    /// Substitute `${placeholder}` occurrences in `text` using `.greenlight/model`'s
    /// `manifestPlaceholders` for `module` (preferring `buildType:debug`, then `defaultConfig`,
    /// then a unique value across scopes). Unknown placeholders are preserved as written.
    pub fn substitute_placeholders(&self, module: u32, text: &str) -> String {
        if !text.contains("${") {
            return text.to_string();
        }
        let Some(model) = self.model.as_deref() else { return text.to_string() };
        let Some(dir) = self.modules.get(module as usize) else { return text.to_string() };
        let Some(mm) = model.find_module(dir) else { return text.to_string() };
        if mm.placeholders.is_empty() {
            return text.to_string();
        }
        fn lookup<'m>(mm: &'m crate::model::Module, name: &str) -> Option<&'m str> {
            if let Some(p) = mm.placeholders.iter().find(|p| p.name == name && p.scope == "buildType:debug") {
                return Some(p.value.as_str());
            }
            if let Some(v) = mm.placeholder(name) {
                return Some(v);
            }
            let mut first: Option<&'m str> = None;
            for p in &mm.placeholders {
                if p.name == name {
                    match first {
                        None => first = Some(p.value.as_str()),
                        Some(v) if v != p.value.as_str() => return None,
                        Some(_) => {}
                    }
                }
            }
            first
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(i) = rest.find("${") {
            out.push_str(&rest[..i]);
            let after = &rest[i + 2..];
            if let Some(end) = after.find('}') {
                let name = &after[..end];
                if let Some(val) = lookup(mm, name) {
                    out.push_str(val);
                } else {
                    out.push_str(&rest[i..i + 2 + end + 1]);
                }
                rest = &after[end + 1..];
            } else {
                out.push_str(&rest[i..]);
                rest = "";
                break;
            }
        }
        out.push_str(rest);
        out
    }

    /// Collect all non-test manifest files belonging to `main_mod` and its transitive local
    /// project dependencies, plus any external AAR manifests recorded for `main_mod` in
    /// `.greenlight/model`.
    pub fn merged_manifests(&self, main_mod: u32) -> MergedManifests {
        let mut out = MergedManifests::default();
        let mods = self.transitive_deps(main_mod);
        for (idx, sf) in self.files.iter().enumerate() {
            let f = idx as u32;
            if sf.kind == FileKind::Xml(crate::rules::XmlKind::Manifest) && !self.in_test_sources(f) && mods.contains(&self.module(f)) {
                out.project_files.push(f);
            }
        }
        if let (Some(model), Some(dir)) = (self.model.as_deref(), self.modules.get(main_mod as usize)) {
            let lookup_dir = if dir.is_empty() { "." } else { dir.as_str() };
            if let Some(paths) = model.module_manifests(lookup_dir) {
                out.external_paths.extend(paths.into_iter().map(std::path::Path::to_path_buf));
            }
        }
        out
    }

    /// Parse and visit every manifest in `main_mod`'s merged manifest view (in-project manifests
    /// first, then external AAR manifests). The callback receives `(xml_file, is_external_aar)`.
    pub fn visit_merged_manifests(&self, main_mod: u32, mut visit: impl FnMut(&crate::xml::XmlFile, bool)) {
        let merged = self.merged_manifests(main_mod);
        let mut doc = crate::xml::XmlDoc::default();
        for f in merged.project_files {
            let cached = self.file_bytes.lock().unwrap().get(&f).cloned();
            let bytes = match cached {
                Some(b) => b,
                None => {
                    let b: Option<std::sync::Arc<[u8]>> = std::fs::read(self.root.join(self.path(f))).ok().map(Into::into);
                    self.file_bytes.lock().unwrap().entry(f).or_insert(b).clone()
                }
            };
            if let Some(bytes) = bytes.as_deref() {
                doc.parse(bytes);
                let xf = crate::xml::XmlFile { path: self.path(f), src: bytes, doc: &doc, kind: crate::rules::XmlKind::Manifest };
                visit(&xf, false);
            }
        }
        for path in merged.external_paths {
            if let Ok(bytes) = std::fs::read(&path) {
                doc.parse(&bytes);
                let name = path.to_string_lossy();
                let xf = crate::xml::XmlFile { path: &name, src: &bytes, doc: &doc, kind: crate::rules::XmlKind::Manifest };
                visit(&xf, true);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModuleKind {
    /// Not known: no Android plugin seen (a JVM or multiplatform module, a convention plugin).
    #[default]
    Unknown,
    Application,
    Library,
}

/// The value of the entry of a version catalog's section (`[versions]`) whose accessor is `alias`
/// (`android.minSdk` for `android-minSdk = "24"`), as written after the `=`.
fn catalog_entry<'c>(catalog: &'c str, section: &str, alias: &str) -> Option<&'c str> {
    let mut inside = false;
    for line in catalog.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            inside = t == section;
            continue;
        }
        if !inside {
            continue;
        }
        let Some(eq) = t.find('=') else { continue };
        let key = t[..eq].trim().trim_matches('"');
        let normal: String = key.chars().map(|c| if c == '-' || c == '_' { '.' } else { c }).collect();
        if normal == alias {
            return Some(t[eq + 1..].trim());
        }
    }
    None
}

/// The id of `[plugins] x-y = { id = "…" }` (or `x-y = "id:version"`) in a version catalog, for the
/// accessor `x.y`.
pub(crate) fn catalog_plugin(catalog: &str, alias: &str) -> Option<String> {
    let mut in_plugins = false;
    for line in catalog.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_plugins = t == "[plugins]";
            continue;
        }
        if !in_plugins {
            continue;
        }
        let Some(eq) = t.find('=') else { continue };
        let key = t[..eq].trim().trim_matches('"');
        // Gradle's accessors turn `-`, `_` and `.` in an alias into `.`.
        let normal: String = key.chars().map(|c| if c == '-' || c == '_' { '.' } else { c }).collect();
        if normal != alias {
            continue;
        }
        let value = t[eq + 1..].trim();
        if let Some(i) = value.find("id") {
            let rest = &value[i + 2..];
            let rest = rest.trim_start().strip_prefix('=')?.trim_start();
            let rest = rest.strip_prefix('"')?;
            return Some(rest[..rest.find('"')?].to_string());
        }
        let v = value.trim_matches('"');
        return Some(v.split(':').next().unwrap_or(v).to_string());
    }
    None
}

/// Each file's rank in lint's visiting order.
fn lint_ranks(files: &[SourceFile], modules: &[String], file_module: &[u32]) -> Vec<u32> {
    let mut order: Vec<u32> = (0..files.len() as u32).collect();
    let key = |i: u32| {
        let rel = files[i as usize].rel.as_str();
        let m = file_module[i as usize];
        let module_dir = if m == u32::MAX { "" } else { modules[m as usize].as_str() };
        let inner = rel.strip_prefix(module_dir).unwrap_or(rel).trim_start_matches('/');
        (m, source_set_rank(inner), inner)
    };
    order.sort_by(|&a, &b| {
        let (ma, sa, pa) = key(a);
        let (mb, sb, pb) = key(b);
        ma.cmp(&mb).then(sa.cmp(&sb)).then_with(|| cmp_components(pa, pb))
    });
    let mut rank = vec![0u32; files.len()];
    for (r, &i) in order.iter().enumerate() {
        rank[i as usize] = r as u32;
    }
    rank
}

/// Where a source set comes in AGP's list of a variant's source providers: `main` first, then
/// product flavors, then the build type (`debug`, `release`), then test source sets; files not
/// in a `src/<set>/` directory (lint's command-line layout) count as `main`.
fn source_set_rank(inner: &str) -> u8 {
    let Some(rest) = inner.strip_prefix("src/") else { return 0 };
    let set = rest.split('/').next().unwrap_or("");
    match set {
        "main" | "commonMain" | "androidMain" => 0,
        "debug" | "release" => 2,
        s if s.starts_with("test") || s.starts_with("androidTest") || s.ends_with("Test") => 3,
        _ => 1,
    }
}

/// Paths compared one component at a time (`a/b` < `a-x/b`, unlike byte order).
fn cmp_components(a: &str, b: &str) -> std::cmp::Ordering {
    a.split('/').cmp(b.split('/'))
}

/// The project whose lint run reads the build's version catalogs (`gradle/*.versions.toml`):
/// lint's `isDesignatedGradleRootHolder` (lint 9.6). `Project.getTomlFiles` is empty in every
/// other project's run.
#[derive(Debug, PartialEq)]
pub(crate) enum CatalogHolder {
    /// The project in this directory (relative to the root, `""` for the root itself): the one
    /// the settings script includes first, else the first direct subdirectory with a build script.
    Dir(String),
    /// Every application project: the settings include nothing lint finds and no direct
    /// subdirectory of the root has a build script.
    Apps,
    /// greenlight cannot tell which (two settings scripts, a project directory set in a way it
    /// cannot evaluate).
    Unknown,
}

/// `isDesignatedGradleRootHolder` for the build at `root`: the Gradle path of the first project
/// the settings script includes (`findFirstIncludedModulePath`), mapped to its directory; with
/// none, the first direct subdirectory of the root, by path, holding `build.gradle`,
/// `build.gradle.kts` or `build.gradle.dcl`; with none, any application project.
pub(crate) fn catalog_holder(root: &std::path::Path, model: Option<&crate::model::Model>) -> CatalogHolder {
    // lint takes the first of the root's files named so, in the order the file system lists them.
    let settings: Vec<String> = ["settings.gradle", "settings.gradle.kts"]
        .iter()
        .map(|n| root.join(n))
        .filter(|p| p.is_file())
        .filter_map(|p| std::fs::read(p).ok())
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .collect();
    if settings.len() > 1 {
        return CatalogHolder::Unknown;
    }
    if let Some(path) = settings.first().and_then(|s| first_included_module_path(s)) {
        return match included_project_dir(&path, &settings[0], model) {
            Some(dir) => CatalogHolder::Dir(dir),
            None => CatalogHolder::Unknown,
        };
    }
    let Ok(listing) = std::fs::read_dir(root) else { return CatalogHolder::Apps };
    let mut names: Vec<String> = listing.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    // `File.compareTo`: the paths' strings, in UTF-16 order.
    names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    for name in names {
        let dir = root.join(&name);
        if ["build.gradle", "build.gradle.kts", "build.gradle.dcl"].iter().any(|b| dir.join(b).exists()) {
            // lint names the directory whether or not it is a project. Without a settings script
            // the root is the build's only project; with one that says which it includes, only
            // those are. A directory that is none is nobody's: no run reads the catalogs.
            let project = match settings.first() {
                None => false,
                Some(s) => settings_project_dirs(s).is_none_or(|dirs| dirs.contains(&name)),
            };
            return if project { CatalogHolder::Dir(name) } else { CatalogHolder::Unknown };
        }
    }
    CatalogHolder::Apps
}

/// lint's `findFirstIncludedModulePath(settings)`: the path the first match of
/// `^\s*include\s*\(?\s*(('(:[^']+)')|("(:[^"]+)"))` (multi-line) quotes, colon included; `None`
/// when nothing matches or the path has a `$`.
pub(crate) fn first_included_module_path(settings: &str) -> Option<String> {
    // Java's `\s` (no Unicode classes): space, tab, the line ends, vertical tab, form feed.
    let ws = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
    let at = |start: usize| -> Option<String> {
        let mut rest = settings[start..].trim_start_matches(ws).strip_prefix("include")?.trim_start_matches(ws);
        rest = rest.strip_prefix('(').unwrap_or(rest).trim_start_matches(ws);
        let quote = rest.chars().next().filter(|&q| q == '\'' || q == '"')?;
        let body = rest[1..].strip_prefix(':')?;
        let end = body.find(quote)?;
        (end > 0).then(|| format!(":{}", &body[..end]))
    };
    let mut line_start = true;
    for (i, c) in settings.char_indices() {
        if line_start {
            if let Some(path) = at(i) {
                return (!path.contains('$')).then_some(path);
            }
        }
        // Java's line ends, which `^` follows in multi-line mode.
        line_start = matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
    }
    None
}

/// The directory (relative to the root, `""` for the root) of the project at Gradle path `path`
/// (`:core:ui`): the model's, else a literal `projectDir` remap of the settings script, else the
/// path's own (`core/ui`). `None` when the script sets a project directory greenlight cannot
/// evaluate, or the project lies outside the root.
fn included_project_dir(path: &str, settings: &str, model: Option<&crate::model::Model>) -> Option<String> {
    if let Some(m) = model.and_then(|m| m.modules.iter().find(|m| m.path == path)) {
        return match m.dir.as_str() {
            "." | "" => Some(String::new()),
            d if d.starts_with('/') || d.starts_with("..") => None,
            d => Some(d.trim_end_matches('/').to_string()),
        };
    }
    let segments: Vec<&str> = path[1..].split(':').collect();
    if segments.iter().any(|s| s.is_empty() || s.chars().any(|c| c.is_whitespace() || c == '/' || c == '\\')) {
        return None;
    }
    let colon = |p: &str| if p.starts_with(':') { p.to_string() } else { format!(":{p}") };
    let remaps: Vec<(String, String)> = project_dir_remaps(settings).into_iter().map(|(p, d)| (colon(&p), d)).collect();
    if let Some((_, dir)) = remaps.iter().find(|(p, _)| p == path) {
        return (!dir.starts_with('/') && !dir.starts_with("..")).then(|| dir.clone());
    }
    // Any other `projectDir`, or a remapped parent (whose directory the child's follows).
    if settings.lines().filter(|l| l.contains("projectDir")).count() != remaps.len() || remaps.iter().any(|(p, _)| path.starts_with(&format!("{p}:"))) {
        return None;
    }
    Some(segments.join("/"))
}

/// The index of the deepest module directory that is a prefix of a path.
/// The literal `project(":x").projectDir = file("dir")` lines of a settings script: (`:x`, `dir`).
fn project_dir_remaps(settings: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in settings.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("project(\"") else { continue };
        let Some((path, rest)) = rest.split_once('"') else { continue };
        let rest = rest.trim_start_matches(')').trim_start();
        let Some(rest) = rest.strip_prefix(".projectDir").map(str::trim_start).and_then(|r| r.strip_prefix('=')) else { continue };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix("file(\"").or_else(|| rest.strip_prefix("File(\"")) else { continue };
        let Some((dir, _)) = rest.split_once('"') else { continue };
        if path.contains('$') || dir.contains('$') {
            continue;
        }
        out.push((path.to_string(), dir.trim_start_matches("./").trim_end_matches('/').to_string()));
    }
    out
}

/// The directories (relative to the root, `""` for the root) of the projects a settings script
/// includes: each `include(…)` path, the parents it implies (`:a:b` makes `:a` a project too),
/// with literal `projectDir` remaps applied. `None` when the script says it in a way greenlight
/// cannot evaluate: an `include` of anything but string literals (or called on a receiver), a
/// `projectDir` line that is not a literal remap, a remapped project with an included child (its
/// directory depends on the order of the two), or no included path at all (a settings plugin may
/// include the projects).
pub(crate) fn settings_project_dirs(settings: &str) -> Option<Vec<String>> {
    let b = settings.as_bytes();
    let mut paths: Vec<String> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' | b'\'' => i = skip_string(b, i).1,
            b'/' if b.get(i + 1) == Some(&b'/') => i = b[i..].iter().position(|&c| c == b'\n').map_or(b.len(), |n| i + n),
            b'/' if b.get(i + 1) == Some(&b'*') => i = find(b, i + 2, b"*/").map_or(b.len(), |n| n + 2),
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                if &b[start..i] == b"include" {
                    if start > 0 && b[start - 1] == b'.' {
                        return None;
                    }
                    i = include_args(b, i, &mut paths)?;
                }
            }
            _ => i += 1,
        }
    }
    let colon = |p: &str| if p.starts_with(':') { p.to_string() } else { format!(":{p}") };
    let remaps: Vec<(String, String)> = project_dir_remaps(settings).into_iter().map(|(p, d)| (colon(&p), d)).collect();
    if paths.is_empty() || settings.lines().filter(|l| l.contains("projectDir")).count() != remaps.len() {
        return None;
    }
    let mut projects: Vec<String> = Vec::new();
    for p in paths {
        let p = colon(&p);
        let mut end = p.len();
        while end > 1 {
            projects.push(p[..end].to_string());
            end = p[..end].rfind(':').unwrap_or(0);
        }
    }
    projects.sort();
    projects.dedup();
    let remapped = |p: &str| remaps.iter().find(|(r, _)| r == p).map(|(_, d)| d.clone());
    for (r, _) in &remaps {
        let child = format!("{r}:");
        if projects.iter().any(|p| p.starts_with(&child) && remapped(p).is_none()) {
            return None;
        }
    }
    let mut dirs: Vec<String> = projects.iter().map(|p| remapped(p).unwrap_or_else(|| p.trim_start_matches(':').replace(':', "/"))).collect();
    dirs.push(String::new());
    dirs.sort();
    dirs.dedup();
    Some(dirs)
}

/// The string literals an `include` passes (`include(":a", ":b")`, Groovy's `include ':a', ':b'`),
/// from just after the word; where the call ends, or `None` if an argument is not a literal.
fn include_args(b: &[u8], mut i: usize, out: &mut Vec<String>) -> Option<usize> {
    let skip_ws = |mut i: usize, newlines: bool| {
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t' || b[i] == b'\r' || (newlines && b[i] == b'\n')) {
            i += 1;
        }
        i
    };
    i = skip_ws(i, false);
    let paren = b.get(i) == Some(&b'(');
    if paren {
        i += 1;
    }
    loop {
        i = skip_ws(i, true);
        if paren && b.get(i) == Some(&b')') {
            return Some(i + 1);
        }
        if !matches!(b.get(i), Some(b'"' | b'\'')) {
            return None;
        }
        let (s, end) = skip_string(b, i);
        let s = std::str::from_utf8(s).ok()?;
        if s.contains('$') || s.is_empty() {
            return None;
        }
        out.push(s.to_string());
        i = skip_ws(end, paren);
        match b.get(i) {
            Some(b',') => i += 1,
            Some(b')') if paren => return Some(i + 1),
            // Groovy's call without parentheses ends with the line (or a `;`, a comment, a
            // closing brace); anything else (`':a' + suffix`) is an expression.
            None | Some(b'\n' | b';' | b'/' | b'}') if !paren => return Some(i),
            _ => return None,
        }
    }
}

/// The text of the string literal that starts at `i` (its quote, or three for a raw or Groovy
/// multi-line string), and where it ends.
fn skip_string(b: &[u8], i: usize) -> (&[u8], usize) {
    let q = b[i];
    if b.get(i..i + 3) == Some(&[q, q, q][..]) {
        let close = find(b, i + 3, &[q, q, q]).unwrap_or(b.len());
        return (&b[i + 3..close], (close + 3).min(b.len()));
    }
    let mut j = i + 1;
    while j < b.len() && b[j] != q && b[j] != b'\n' {
        j += if b[j] == b'\\' { 2 } else { 1 };
    }
    let j = j.min(b.len());
    (&b[i + 1..j], (j + 1).min(b.len()))
}

fn find(b: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    b.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|n| from + n)
}

impl Project<'_> {
    /// The module a Gradle project path (`:core:ui`) names: a literal `projectDir` remap in
    /// `settings.gradle.kts`, else the directory `core/ui`, else the one module directory named
    /// like the path's last part (a remap greenlight cannot evaluate, such as
    /// `project(":$feature").projectDir = file("features/$feature")` in a loop).
    fn module_of_project_path(&self, path: &str, remaps: &[(String, String)]) -> Option<u32> {
        let find = |dir: &str| self.modules.binary_search_by(|x| x.as_str().cmp(dir)).ok().map(|d| d as u32);
        if let Some((_, dir)) = remaps.iter().find(|(p, _)| p == path) {
            return find(dir);
        }
        let dir = path.trim_start_matches(':').replace(':', "/");
        if let Some(d) = find(&dir) {
            return Some(d);
        }
        let last = dir.rsplit('/').next()?;
        let mut hits = self.modules.iter().enumerate().filter(|(_, m)| m.rsplit('/').next() == Some(last));
        let (i, _) = hits.next()?;
        hits.next().is_none().then_some(i as u32)
    }
}

/// `dir/path` with `.` and `..` segments resolved, as a path relative to the project root.
fn join_rel(dir: &str, path: &str) -> String {
    let mut parts: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// `Project::in_test_sources` of the file at `rel`, for a second pass that has no `Project`.
pub(crate) fn in_test_sources_at(model: Option<&crate::model::Model>, rel: &str) -> bool {
    if let Some((_, sd)) = model.and_then(|m| m.source_dir_for_file(rel)) {
        return sd.set.starts_with("test") || sd.set.starts_with("androidTest") || sd.set.ends_with("Test");
    }
    crate::config::LINT_TEST_SOURCES.iter().any(|g| crate::glob::glob_match(g.as_bytes(), rel.as_bytes()))
}

pub(crate) fn module_of(modules: &[String], rel: &str) -> u32 {
    let mut dir = rel;
    loop {
        dir = match dir.rfind('/') {
            Some(i) => &dir[..i],
            None => "",
        };
        if let Ok(i) = modules.binary_search_by(|m| m.as_str().cmp(dir)) {
            return i as u32;
        }
        if dir.is_empty() {
            return u32::MAX;
        }
    }
}

/// Where a project check reports.
pub struct ProjectSink<'p> {
    pub(crate) issues: &'static [&'static RuleMeta],
    pub(crate) base: u16,
    pub(crate) bytes: &'p [u8],
    pub(crate) findings: Vec<Finding>,
    /// Per rule: whether it is on in this run.
    pub(crate) enabled: &'p [bool],
    /// Per rule and file: whether the configuration (`lint.xml`'s `<ignore path>`, a rule's
    /// excludes) keeps the rule's findings out of that file.
    pub(crate) excluded: &'p dyn Fn(u16, u32) -> bool,
}

impl ProjectSink<'_> {
    fn issue_index(&self, issue: &'static RuleMeta) -> u16 {
        let i = self.issues.iter().position(|m| std::ptr::eq(*m, issue)).expect("a check reports only the issues it lists in issues()");
        self.base + i as u16
    }

    /// Whether an issue of the running check is on in this run (lint's `isEnabled(ISSUE)`).
    pub fn is_enabled(&self, issue: &'static RuleMeta) -> bool {
        match self.issues.iter().position(|m| std::ptr::eq(*m, issue)) {
            Some(i) => self.enabled.get(self.base as usize + i).copied().unwrap_or(true),
            None => false,
        }
    }

    /// lint's `configuration.isIgnored(context, ISSUE, Location.create(file), message)` for a path
    /// ignore: whether the configuration keeps this issue's findings out of a file. A finding
    /// reported there is dropped anyway; a check asks when lint's detector acts on the answer.
    pub fn ignored_at_file(&self, issue: &'static RuleMeta, file: u32) -> bool {
        (self.excluded)(self.issue_index(issue), file)
    }

    /// Whether the suppressions noted where a fact was recorded (`tools:ignore`, `<!--suppress
    /// -->`, `@Suppress`/`@SuppressLint`) silence an issue, as lint matches them (ids in any case,
    /// `all`, aliases, categories).
    pub fn suppressed_at(&self, issue: &'static RuleMeta, at: &Fact) -> bool {
        let ignore = &self.bytes[at.ignore.start as usize..(at.ignore.start + at.ignore.len) as usize];
        crate::engine::fact_suppressed(ignore, issue)
    }

    /// Report an issue at the place a fact was recorded, unless it is suppressed there.
    pub fn report(&mut self, issue: &'static RuleMeta, at: &Fact, msg: impl Into<String>) {
        self.report_with(issue, at, None, msg);
    }

    /// `report`, with a severity of the finding's own (lint's `Incident.overrideSeverity`).
    pub fn report_with(&mut self, issue: &'static RuleMeta, at: &Fact, severity: Option<Severity>, msg: impl Into<String>) {
        if self.suppressed_at(issue, at) {
            return;
        }
        let rule = self.issue_index(issue);
        self.findings.push(Finding { rule, file: at.file, line: at.line, col: at.col, msg: msg.into(), anchor: at.anchor, severity, node: u32::MAX, sig: crate::rules::NO_SIG, alt: crate::rules::NO_SIG });
    }

    /// Report an issue at a given line and column (1-based; UTF-16 columns) of any file, with no
    /// suppression applied (check `suppressed_at` against the fact the place came from if lint
    /// would).
    pub fn report_at(&mut self, issue: &'static RuleMeta, file: u32, line: u32, col: u32, msg: impl Into<String>) {
        let rule = self.issue_index(issue);
        self.findings.push(Finding { rule, file, line, col, msg: msg.into(), anchor: 0, severity: None, node: u32::MAX, sig: crate::rules::NO_SIG, alt: crate::rules::NO_SIG });
    }

    /// Report an issue about a file as a whole (lint's `Location.create(file)`): no line, no column.
    pub fn report_file(&mut self, issue: &'static RuleMeta, file: u32, msg: impl Into<String>) {
        let rule = self.issue_index(issue);
        self.findings.push(Finding { rule, file, line: 0, col: 0, msg: msg.into(), anchor: 0, severity: None, node: u32::MAX, sig: crate::rules::NO_SIG, alt: crate::rules::NO_SIG });
    }

    /// Report an issue about a resource folder (lint's `Location.create(folder)` in a
    /// `ResourceFolderScanner`): `dir` is its `FileKind::Dir` entry (`Project::dir_of`).
    pub fn report_dir(&mut self, issue: &'static RuleMeta, dir: u32, msg: impl Into<String>) {
        self.report_file(issue, dir, msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_names_a_watch_library() {
        for text in [
            "implementation(\"co.tryterra:terra-wearos:0.0.6\")",
            "implementation 'org.jraf:android-wear-color-picker:3.0.0'",
            "implementation(\"fr.nicolaspomepuy.androidwearcrashreport\", \"crashreport-wear\", \"0.6\")",
            "kit=co.tryterra:terra-wearos:0.0.6",
            "implementation(\"com.example:kit:1\"); implementation(\"com.example:WatchKit:1\")",
            "api(horologist.layout)",
            "include(\":app\")\ncreate(\"libs\") { library(\"kit\", \"a.b\", \"c-wear\").version(\"1\") }",
        ] {
            assert!(names_watch_library(text), "{text}");
        }
        for text in [
            "implementation(\"androidx.wear.compose:compose-material:1.4.0\")",
            "implementation(\"com.google.android.gms:play-services-wearable:19.0.0\")",
            "implementation(project(\":wear:ui\"))\nimplementation(projects.wear.ui)",
            "namespace = \"com.example.wear\"\napplicationId = \"com.example.wear\"",
            "include(\"app\", \"wear\")",
            "// what to watch: nothing",
        ] {
            assert!(!names_watch_library(text), "{text}");
        }
    }

    #[test]
    fn the_first_include_is_lints() {
        let first = |s: &str| first_included_module_path(s);
        assert_eq!(first("include(\":core\", \":app\")\n").as_deref(), Some(":core"));
        assert_eq!(first("rootProject.name = \"x\"\n  include ':a:b'\ninclude(\":c\")").as_deref(), Some(":a:b"));
        assert_eq!(first("include(\n    \":app\"\n)").as_deref(), Some(":app"));
        // Only at a line's start, a path with its colon, the first match only.
        assert_eq!(first("// include(\":x\")\nfoo; include(\":y\")\ninclude(\"app\")\ninclude(\":z\")").as_deref(), Some(":z"));
        assert_eq!(first("includeBuild(\":b\")\n"), None);
        assert_eq!(first("include(\":\")\n"), None);
        assert_eq!(first("include(\":$name\")\ninclude(\":app\")\n"), None);
        // A block comment does not hide it from the regex.
        assert_eq!(first("/*\ninclude(\":old\")\n*/\ninclude(\":app\")\n").as_deref(), Some(":old"));
    }

    #[test]
    fn the_catalog_holder_is_lints() {
        let root = std::env::temp_dir().join(format!("greenlight-catalog-holder-{}", std::process::id()));
        let write = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let holder = || catalog_holder(&root, None);
        let _ = std::fs::remove_dir_all(&root);
        write("build.gradle.kts", "");
        write("src/main/AndroidManifest.xml", "");
        assert_eq!(holder(), CatalogHolder::Apps);
        write("tools/build.gradle", "");
        write("b/build.gradle.dcl", "");
        write("a/README", "");
        // `b` is first, but no project: there is no settings script.
        assert_eq!(holder(), CatalogHolder::Unknown);
        // Without a path lint takes (no colon), the listing decides.
        write("settings.gradle.kts", "include(\"b\", \"tools\")\n");
        assert_eq!(holder(), CatalogHolder::Dir("b".into()));
        write("settings.gradle.kts", "include(\"tools\")\n");
        assert_eq!(holder(), CatalogHolder::Unknown);
        write("settings.gradle.kts", "include(\":core:ui\", \":app\")\n");
        assert_eq!(holder(), CatalogHolder::Dir("core/ui".into()));
        write("settings.gradle.kts", "include(\":ui\")\nproject(\":ui\").projectDir = file(\"lib/ui\")\n");
        assert_eq!(holder(), CatalogHolder::Dir("lib/ui".into()));
        write("settings.gradle.kts", "include(\":ui\")\nproject(':ui').projectDir = file('lib/ui')\n");
        assert_eq!(holder(), CatalogHolder::Unknown);
        write("settings.gradle", "include ':app'\n");
        assert_eq!(holder(), CatalogHolder::Unknown);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn lint_visits_folders_by_name() {
        assert!(cmp_components("res/values/a.xml", "res/values-v21/a.xml").is_lt());
        assert!(cmp_components("res/layout/a.xml", "res/layout-land/a.xml").is_lt());
        assert!(source_set_rank("src/main/res/values/a.xml") < source_set_rank("src/debug/res/values/a.xml"));
    }

    #[test]
    fn version_catalog() {
        let c = "[versions]\nandroid-minSdk = \"24\"\n[plugins]\nandroid-application = { id = \"com.android.application\", version.ref = \"agp\" }\nkotlin_jvm = \"org.jetbrains.kotlin.jvm:2.0\"\n";
        assert_eq!(catalog_plugin(c, "android.application").as_deref(), Some("com.android.application"));
        assert_eq!(catalog_plugin(c, "kotlin.jvm").as_deref(), Some("org.jetbrains.kotlin.jvm"));
        assert_eq!(catalog_entry(c, "[versions]", "android.minSdk"), Some("\"24\""));
    }

    #[test]
    fn settings_included_builds() {
        let kts = "pluginManagement { includeBuild(\"build-logic\") }\nincludeBuild(\"./gradle/plugins/\") { }\nincludeBuild(file(\"x\"))\nincludeBuild 'tools'\n";
        assert_eq!(included_builds(kts).collect::<Vec<_>>(), ["build-logic", "gradle/plugins", "tools"]);
    }

    #[test]
    fn settings_includes() {
        let dirs = |s: &str| settings_project_dirs(s).map(|d| d.join(","));
        let kts = "pluginManagement { repositories { google() } }\n// include(\":old\")\n/* include(\":gone\") */\nrootProject.name = \"x\"\ninclude(\":app\")\ninclude(\n    \":core:ui\",\n    \":feature\",\n)\nproject(\":feature\").projectDir = file(\"libs/feature\")\nincludeBuild(\"build-logic\")\n";
        assert_eq!(dirs(kts).as_deref(), Some(",app,core,core/ui,libs/feature"));
        assert_eq!(dirs("include ':app', 'lib'\ninclude ':a:b'\n").as_deref(), Some(",a,a/b,app,lib"));
        // What greenlight cannot evaluate: every directory with a build script counts.
        assert_eq!(dirs("rootProject.name = \"x\"\n"), None);
        assert_eq!(dirs("listOf(\"a\", \"b\").forEach { include(\":$it\") }\n"), None);
        assert_eq!(dirs("include(*modules.toTypedArray())\n"), None);
        assert_eq!(dirs("include(\":a\")\nproject(\":a\").projectDir = file(\"$root/a\")\n"), None);
        assert_eq!(dirs("include ':a'\nproject(':a').projectDir = new File('x/a')\n"), None);
        assert_eq!(dirs("include(\"feature\")\nproject(\"feature\").projectDir = file(\"libs/feature\")\n").as_deref(), Some(",libs/feature"));
        assert_eq!(dirs("val note = \"\"\"\ninclude(\":old\")\n\"\"\"\ninclude(\":app\")\n").as_deref(), Some(",app"));
        assert_eq!(dirs("include(\":app\")\nsettings.include(\":feature\")\n"), None);
        assert_eq!(dirs("include ':feature' + flavorSuffix\n"), None);
        assert_eq!(dirs("include()\n"), None);
        // A child's directory follows its parent's remap only if the remap comes first.
        assert_eq!(dirs("include(\":a\")\nproject(\":a\").projectDir = file(\"libs/a\")\ninclude(\":a:b\")\n"), None);
    }
}
