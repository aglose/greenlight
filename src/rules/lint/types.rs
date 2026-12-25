//! What a lint check that needs names and types resolved can ask: the second pass's handle.
//!
//! A check gets a `Typed` in `LintCheck::sem_node` and `sem_file`. It holds the resolver the
//! detekt rules use (`cx.sem`: `call_cands`, `type_of`, `resolve_value`…), and on top of it
//! what lint's detectors ask of UAST and its evaluator:
//!
//! - which declarations a call can mean (`callees`), each with what it overrides;
//! - the annotations around such a declaration as lint's `AnnotationHandler` lists them
//!   (`context`, then `relevant` for the names a detector registered): on the method and the
//!   methods it overrides, on its class and that class's supertypes, on the outer classes, on
//!   the Kotlin file and on the package, with the origin of each and whether it is inherited.
//!   Library declarations answer from their class files and the SDK's external annotations
//!   (`classpath::annotations`), project declarations from their source;
//! - the annotations of the parameter an argument is passed for (`arguments`, `parameter`);
//! - whether a name can be within reach of some annotations at all (`may_be_annotated`), from
//!   a list of the libraries' annotated names kept with the library cache and the project's
//!   own text: the cheap question a check asks before it has a call resolved;
//! - what a lambda is typed as returning where it is written (`lambda_result`);
//! - lint's API database for the classpath's `android.jar` (`api`).
//!
//! Every answer is three-valued: yes, no, or unknown (`None`, or an `Err` with the resolver's
//! reason). A check reports only on a yes or a no it can stand behind; on unknown it says
//! nothing, exactly as the detekt rules of the second pass do. What is unknown here: a callee
//! the resolver cannot name, a declaration in Java source, an annotation whose class cannot be
//! resolved, a supertype that is missing, a property in `context` (its getter's annotations are
//! read only by `getter_anns`).
//!
//! Nothing here is read or built unless a check asks: a run whose lint checks ask for neither
//! second-pass hook never constructs a `Typed`.

use crate::classpath::{self as cp, Ann, AnnSource, AnnValue, ApiDb};
use crate::config::Config;
use crate::kotlin::{KtFile, KtWorkspace, K};
use crate::rules::psi;
use crate::sem::fx::FxMap;
use crate::sem::stub::{flag, DeclId, DeclKind, World, NONE};
use crate::sem::ty::{self, subst, Env, Ty};
use crate::sem::{Cls, Ctx, Sem, Sig, SigKind, Why};
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// Where an annotation around a declaration is written (lint's `AnnotationOrigin`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    Parameter,
    Method,
    Class,
    OuterClass,
    File,
    Package,
}

/// One annotation around a declaration.
#[derive(Clone, Debug)]
pub struct Info {
    pub ann: Arc<Ann>,
    pub origin: Origin,
    /// It is on a declaration this one overrides or extends, not on this one itself
    /// (`AnnotationInfo.isInherited`).
    pub inherited: bool,
    /// The annotations before this one that are on the same declaration level
    /// (`origin`) but come from another supertype: lint's order among them is not modelled, so
    /// a check that asks what is "closer" must not rely on it.
    pub unordered: bool,
}

impl Info {
    pub fn fq(&self) -> &str {
        &self.ann.fq
    }

    /// The last segment of the annotation's name.
    pub fn simple(&self) -> &str {
        self.ann.fq.rsplit('.').next().unwrap_or(&self.ann.fq)
    }

    /// From the SDK's or a library's external annotations, not from a class file or source.
    pub fn external(&self) -> bool {
        self.ann.source == AnnSource::External
    }
}

/// The annotations written on one declaration (and, where they count, on what it overrides).
#[derive(Debug)]
struct Group {
    origin: Origin,
    /// Each with whether it is inherited.
    anns: Vec<(Arc<Ann>, bool)>,
    /// Added without lint's relevance filter (a Kotlin file's annotations): matched by name
    /// alone, never through an annotation's own annotations.
    plain: bool,
}

/// The annotations around a declaration, nearest first.
#[derive(Debug, Default)]
pub struct Context {
    groups: Vec<Rc<Group>>,
}

impl Context {
    /// Whether nothing at all is written around the declaration.
    pub fn is_empty(&self) -> bool {
        self.groups.iter().all(|g| g.anns.is_empty())
    }

    /// Each group's annotations, nearest group first: (its level, whether the group is matched
    /// by name alone, the annotations with whether each is inherited).
    pub fn groups(&self) -> impl Iterator<Item = (Origin, bool, &[(Arc<Ann>, bool)])> + '_ {
        self.groups.iter().map(|g| (g.origin, g.plain, g.anns.as_slice()))
    }
}

/// A declaration a call can mean.
#[derive(Clone, Debug)]
pub struct Callee {
    pub sig: Arc<Sig>,
    /// The receiver's type arguments for the owner's parameters.
    pub env: Env,
}

/// An annotation as a source file has it.
#[derive(Debug)]
struct SrcAnn {
    /// The type as written: `CheckResult`, `androidx.annotation.CheckResult`.
    name: Box<str>,
    /// The use-site target (`get`, `param`, `file`…), if one is written.
    target: Option<Box<str>>,
    /// The arguments in order: the name if one is given, and the value where it is a literal
    /// (`AnnValue::Expr` with the text otherwise).
    args: Vec<(Option<Box<str>>, AnnValue)>,
}

/// The annotations of one project file's declarations.
#[derive(Debug, Default)]
struct FileAnns {
    file: Vec<SrcAnn>,
    /// By the declaration's index in the file's stub.
    decls: FxMap<u32, Vec<SrcAnn>>,
    /// By declaration and value parameter.
    params: FxMap<(u32, u32), Vec<SrcAnn>>,
    /// By property: the annotations on its `get()` accessor.
    getters: FxMap<u32, Vec<SrcAnn>>,
}

/// What the checks of the second pass share for a run. Everything is read when first asked.
pub struct Shared {
    /// The root is a Gradle build: its test source sets are test sources. (In lint's
    /// command-line layout no folder is.)
    gradle: bool,
    api: OnceLock<Option<ApiDb>>,
    private_api: OnceLock<Option<Arc<cp::PrivateApiDb>>>,
    /// Per project file, as the world numbers them.
    sources: OnceLock<Vec<OnceLock<Arc<FileAnns>>>>,
    /// The packages the project's `package-info.java` files annotate (`java_packages`).
    java_packages: OnceLock<Vec<Box<str>>>,
    /// The project's names within reach of some annotations, by the annotations (joined).
    project_names: RwLock<FxMap<Box<str>, Arc<ProjectNames>>>,
    /// Cached opt-in marker reachability and resolved markers for `androidx_annotation_experimental`.
    pub(crate) opt_in_reach: OnceLock<Arc<super::androidx_annotation_experimental::OptInReach>>,
    pub(crate) opt_in_reach_init: Mutex<()>,
    pub(crate) opt_in_markers: RwLock<FxMap<Box<str>, Option<Arc<super::androidx_annotation_experimental::MarkerInfo>>>>,
    pub(crate) opt_in_class_markers: RwLock<FxMap<Box<str>, Arc<[Arc<super::androidx_annotation_experimental::MarkerInfo>]>>>,
    /// Whether any project class has a `Fragment` lifecycle root for `FragmentLiveDataObserve` etc.
    pub(crate) has_fragment_obs_roots: OnceLock<bool>,
    /// Whether `androidx.lifecycle.ViewModel` is on the classpath or in the project.
    pub(crate) has_view_model: OnceLock<bool>,
    /// Whether Error Prone's `@Immutable` is on the classpath or in the project (`Immutable`).
    pub(crate) has_immutable: OnceLock<bool>,
    /// Discovered Compose stability configuration (`stability_config.conf` + compiler flags).
    pub(crate) compose_stability_config: OnceLock<Arc<crate::rules::own::stability::StabilityConfig>>,
    /// In lint's command-line layout: what the root `AndroidManifest.xml` holds (lint's merged
    /// manifest there), read once. `None`: no such file.
    cli_manifest: OnceLock<Option<Arc<super::permission::GradleManifest>>>,
    /// In a Gradle build: merged manifest permissions per module directory (from the module's
    /// manifests, its project dependencies' manifests, and the model's AAR library manifests).
    gradle_manifests: Mutex<FxMap<Box<str>, Option<Arc<super::permission::GradleManifest>>>>,
    /// Each main module's merged manifest, by its directory (`compute_gradle_manifest_cached`).
    main_manifests: MainManifests,
}

/// The names of the project's declarations that may be within reach of some annotations.
#[derive(Default)]
pub(crate) struct ProjectNames {
    /// Any name may be.
    pub(crate) all: bool,
    pub(crate) names: crate::sem::fx::FxSet<Box<str>>,
    /// Project file indices (`World::files` index) that mention any annotation or belong to an
    /// annotated library package.
    pub(crate) files: crate::sem::fx::FxSet<u32>,
}

fn mentions_any(src: &[u8], words: &[Vec<u8>]) -> bool {
    if words.len() <= 2 {
        return words.iter().any(|w| cp::contains(src, w));
    }
    let mut table = [false; 256];
    let mut min_len = usize::MAX;
    for w in words {
        if !w.is_empty() {
            table[w[0] as usize] = true;
            min_len = min_len.min(w.len());
        }
    }
    if min_len == usize::MAX || src.len() < min_len {
        return false;
    }
    let limit = src.len() - min_len + 1;
    let mut i = 0;
    while i < limit {
        let b = src[i];
        if table[b as usize] {
            let rest = &src[i..];
            for w in words {
                if !w.is_empty() && w[0] == b && rest.starts_with(w) {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

/// See `Typed::may_be_annotated`: the project's side.
pub(crate) fn project_names(world: &World, wanted: &[&str], lib_packages: &[Box<str>], java_packages: &[Box<str>]) -> ProjectNames {
    let mut out = ProjectNames { all: !java_packages.is_empty(), ..Default::default() };
    if out.all {
        return out;
    }
    // A file can put a declaration within reach only by naming the annotation: as it is
    // called, or as an alias the project gives it (an import's alias is in the same file).
    let mut words: Vec<Vec<u8>> = wanted.iter().map(|w| w.rsplit('.').next().unwrap_or(w).as_bytes().to_vec()).filter(|w| !w.is_empty()).collect();
    words.sort_unstable();
    words.dedup();
    let mut mentioning = vec![false; world.files.len()];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    loop {
        let chunk = world.files.len().div_ceil(threads).max(1);
        std::thread::scope(|s| {
            for (files, flags) in world.files.chunks(chunk).zip(mentioning.chunks_mut(chunk)) {
                let words = &words;
                s.spawn(move || {
                    for (f, flag) in files.iter().zip(flags) {
                        if !*flag {
                            *flag = mentions_any(&f.src, words);
                        }
                    }
                });
            }
        });
        let mut grew = false;
        for (f, _) in world.files.iter().zip(&mentioning).filter(|(_, m)| **m) {
            for d in f.decls.iter().filter(|d| d.kind == DeclKind::TypeAlias) {
                if !d.name.is_empty() && !words.iter().any(|w| w == d.name.as_bytes()) {
                    words.push(d.name.as_bytes().to_vec());
                    grew = true;
                }
            }
        }
        if !grew {
            break;
        }
    }
    for (fi, (f, m)) in world.files.iter().zip(&mentioning).enumerate() {
        if *m || lib_packages.iter().any(|p| *p == f.package) {
            out.files.insert(fi as u32);
            out.names.extend(f.decls.iter().filter(|d| !d.name.is_empty()).map(|d| d.name.clone()));
        }
    }
    out
}

impl Shared {
    pub fn new(gradle: bool) -> Shared {
        Shared {
            gradle,
            api: OnceLock::new(),
            private_api: OnceLock::new(),
            sources: OnceLock::new(),
            java_packages: OnceLock::new(),
            project_names: RwLock::default(),
            opt_in_reach: OnceLock::new(),
            opt_in_reach_init: Mutex::new(()),
            opt_in_markers: RwLock::default(),
            opt_in_class_markers: RwLock::default(),
            has_fragment_obs_roots: OnceLock::new(),
            has_view_model: OnceLock::new(),
            has_immutable: OnceLock::new(),
            compose_stability_config: OnceLock::new(),
            cli_manifest: OnceLock::new(),
            gradle_manifests: Mutex::new(FxMap::default()),
            main_manifests: Mutex::new(FxMap::default()),
        }
    }

    /// Populates `java_packages` from the `package-info.java` paths already discovered during
    /// Pass 1's full parallel directory walk, avoiding a second serial walk in Pass 2.
    pub fn set_java_packages_from_files(&self, root: &std::path::Path, files: Vec<String>) {
        let _ = self.java_packages.set(parse_package_infos(root, files).into_iter().map(|(_, p)| p).collect());
    }

    /// Precomputes `project_names` for all `sets` in a single parallel pass over `world.files`
    /// using a first-byte dispatch table, avoiding 20+ full-codebase scans on worker threads.
    pub fn prefetch_project_names(&self, world: &World, sets: &[&[&str]], cfg: &Config) {
        let mut unique: Vec<(Box<str>, &[&str])> = Vec::new();
        let existing = self.project_names.read().unwrap_or_else(|e| e.into_inner());
        for &wanted in sets {
            if wanted.is_empty() {
                continue;
            }
            let joined: Box<str> = wanted.join("\0").into();
            if !existing.contains_key(&joined) && !unique.iter().any(|(k, _)| *k == joined) {
                unique.push((joined, wanted));
            }
        }
        drop(existing);
        if unique.is_empty() {
            return;
        }
        let java_pkgs = self.java_packages(cfg);
        if !java_pkgs.is_empty() {
            let all_true = Arc::new(ProjectNames { all: true, names: Default::default(), files: Default::default() });
            let mut w = self.project_names.write().unwrap_or_else(|e| e.into_inner());
            for (joined, _) in unique {
                w.entry(joined).or_insert_with(|| all_true.clone());
            }
            return;
        }
        // Process in chunks of up to 128 sets using a u128 bitmask per file.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        for chunk in unique.chunks(128) {
            let count = chunk.len();
            // Build first-byte dispatch table: byte -> Vec<(bitmask, word_bytes)>.
            let mut word_masks: FxMap<&[u8], u128> = FxMap::default();
            for (si, (_, wanted)) in chunk.iter().enumerate() {
                let bit = 1u128 << si;
                for &w in *wanted {
                    let simple = w.rsplit('.').next().unwrap_or(w).as_bytes();
                    if !simple.is_empty() {
                        *word_masks.entry(simple).or_insert(0) |= bit;
                    }
                }
            }
            let mut by_first: [Vec<(u128, &[u8])>; 256] = std::array::from_fn(|_| Vec::new());
            let mut has_first = [false; 256];
            for (&word, &mask) in &word_masks {
                let b = word[0] as usize;
                has_first[b] = true;
                by_first[b].push((mask, word));
            }
            let all_bits = if count == 128 { u128::MAX } else { (1u128 << count) - 1 };
            let mut file_masks = vec![0u128; world.files.len()];
            let files_per_chunk = world.files.len().div_ceil(threads).max(1);
            std::thread::scope(|s| {
                for (files, masks) in world.files.chunks(files_per_chunk).zip(file_masks.chunks_mut(files_per_chunk)) {
                    let (by_first, has_first) = (&by_first, &has_first);
                    s.spawn(move || {
                        for (f, out_mask) in files.iter().zip(masks) {
                            let src = &f.src;
                            let len = src.len();
                            let mut mask = 0u128;
                            let mut i = 0usize;
                            while i < len {
                                let b = src[i] as usize;
                                if has_first[b] {
                                    let rest = &src[i..];
                                    for &(wmask, word) in &by_first[b] {
                                        if (mask & wmask) != wmask && rest.len() >= word.len() && rest.starts_with(word) {
                                            mask |= wmask;
                                            if mask == all_bits {
                                                break;
                                            }
                                        }
                                    }
                                    if mask == all_bits {
                                        break;
                                    }
                                }
                                i += 1;
                            }
                            *out_mask = mask;
                        }
                    });
                }
            });
            // Check whether any matched file defines a typealias (rare): run the exact fixpoint
            // loop ONLY for sets that actually hit a typealias-declaring file.
            let mut needs_fixpoint = 0u128;
            for (f, &mask) in world.files.iter().zip(&file_masks) {
                if mask != 0 && f.decls.iter().any(|d| d.kind == DeclKind::TypeAlias && !d.name.is_empty()) {
                    needs_fixpoint |= mask;
                }
            }
            let mut built: Vec<(Box<str>, Arc<ProjectNames>)> = Vec::with_capacity(count);
            for (si, (joined, wanted)) in chunk.iter().enumerate() {
                let lib = world.cp.annotated_names(wanted);
                let pn = if (needs_fixpoint >> si) & 1 != 0 {
                    project_names(world, wanted, &lib.packages, java_pkgs)
                } else {
                    let bit = 1u128 << si;
                    let mut out = ProjectNames::default();
                    for (f, &mask) in world.files.iter().zip(&file_masks) {
                        if (mask & bit) != 0 || lib.packages.iter().any(|p| *p == f.package) {
                            out.files.insert(f.file);
                            out.names.extend(f.decls.iter().filter(|d| !d.name.is_empty()).map(|d| d.name.clone()));
                        }
                    }
                    out
                };
                built.push((joined.clone(), Arc::new(pn)));
            }
            let mut w = self.project_names.write().unwrap_or_else(|e| e.into_inner());
            for (joined, pn) in built {
                w.entry(joined).or_insert(pn);
            }
        }
    }

    /// The packages a `package-info.java` of the project annotates. Java source is not read
    /// further: what such a package's annotations are is unknown.
    ///
    /// The files are those of `annotated_package_infos`, looked for in every run, never taken
    /// from the run's own list of files: that list has `.java` files only when a check with a
    /// project hook is on, and leaves out those `exclude` names, which lint still reads (the
    /// exclusion is greenlight's own). So the answer is the same whichever checks are on, and an
    /// excluded `package-info.java` leaves its package unknown as any other does.
    fn java_packages(&self, cfg: &Config) -> &[Box<str>] {
        self.java_packages.get_or_init(|| annotated_package_infos(&cfg.root).into_iter().map(|(_, package)| package).collect())
    }
}

fn parse_package_infos(root: &std::path::Path, files: Vec<String>) -> Vec<(String, Box<str>)> {
    let mut out = Vec::new();
    for rel in files {
        let Ok(text) = std::fs::read(root.join(&rel)) else { continue };
        if !text.contains(&b'@') {
            continue;
        }
        // `package a.b;` after its annotations.
        let text = String::from_utf8_lossy(&text);
        let package = text.lines().map(str::trim).find_map(|l| l.strip_prefix("package ")).map(|l| l.trim_end_matches(';').trim().to_string());
        out.push((rel, package.unwrap_or_default().into()));
    }
    out
}

/// The project's `package-info.java` files that annotate their package: each one's path
/// relative to the root, and its package (empty when it cannot be read: any package may be
/// meant).
///
/// The whole tree is looked through, as the lint hand-off walks it (`lint_handoff::walk`: hidden
/// directories and build outputs aside, any `build` inside a `src/` included), `exclude`d
/// paths included. That is more than lint reads: a Gradle lint run reads only the modules'
/// source sets, so a `package-info.java` outside them (`tools/gen/p/`) or one `exclude` names
/// leaves a package unknown here that lint knows. Being silent there is the safe side; the
/// hand-off keeps the checks that need types with lint whenever such a file is not one it counts
/// as Java lint reads (`lint_handoff::plan`), so that neither misses what lint reports.
pub fn annotated_package_infos(root: &std::path::Path) -> Vec<(String, Box<str>)> {
    let mut files = Vec::new();
    crate::lint_handoff::walk(root, root, &mut |rel, name| {
        if name == "package-info.java" {
            files.push(rel.to_string());
        }
        true
    });
    parse_package_infos(root, files)
}

struct ReachEntry {
    key: usize,
    lib: Arc<cp::AnnotatedNames>,
    project: Arc<ProjectNames>,
    any: bool,
    any_upper: bool,
}

/// What a worker keeps from file to file.
#[derive(Default)]
pub struct Cache {
    proj: FxMap<DeclId, Option<Rc<Context>>>,
    /// Library declarations, by owner then name.
    lib: FxMap<Box<str>, FxMap<Box<str>, Vec<(Arc<Sig>, Option<Rc<Context>>)>>>,
    /// The part of a context a class gives its members: its own annotations and its
    /// supertypes', its outer classes', its file's and its package's.
    classes: FxMap<Box<str>, Option<Rc<Vec<Rc<Group>>>>>,
    /// An annotation class's own annotations.
    metas: FxMap<Box<str>, Option<Rc<Vec<Arc<Ann>>>>>,
    /// The annotations written on a project declaration, resolved (`Typed::written_anns`).
    written_anns: FxMap<DeclId, Rc<Vec<Arc<Ann>>>>,
    /// The names within reach of some annotations, by the list asked with (its address: the
    /// lists are constants of the checks).
    reach: Vec<ReachEntry>,
    /// What `Immutable` has worked out about classes.
    pub(crate) immutable: super::immutable::Memo,
    /// What Compose stability inference has worked out about classes.
    pub(crate) compose_stability: crate::rules::own::stability::Memo,
}

pub struct Typed<'s, 'a> {
    pub sem: &'s mut Sem<'a>,
    pub f: &'a KtFile<'a>,
    shared: &'a Shared,
    cfg: &'a Config,
    cache: &'s mut Cache,
    test_source: Option<bool>,
    /// What `manifest_info` found for this file, so that the shared map's lock is taken once
    /// per file and not once per node.
    manifest: std::cell::OnceCell<Option<Arc<super::permission::GradleManifest>>>,
    /// The file's imports, read once (`imports`).
    imports: Option<Vec<crate::rules::android::Import<'a>>>,
    /// Per-file cache of `composable::boundary` keyed by the enclosing lambda, function or accessor.
    pub(crate) in_comp: FxMap<u32, Option<super::composable::Boundary>>,
    /// Per-file cache of `callees_of(sem, call)` so multiple rules checking the same call reuse it.
    callees_cache: FxMap<u32, Result<Rc<[Callee]>, Why>>,
    /// Per-file cache of `annotation_fq_in`: by the name written and the context's classes and
    /// type parameters (`ann_key` is the buffer that key is made in).
    ann_fqs: FxMap<Box<str>, Option<Rc<str>>>,
    ann_key: String,
}

/// A type's class, for telling overloads apart. `None`: a type parameter, or not known.
fn param_key(sig: &Sig, env: &Env) -> Vec<Option<Box<str>>> {
    sig.params.iter().map(|p| ty::fq_of(&subst(&p.ty, env)).map(Box::from)).collect()
}

/// Kotlin sees one Java collection type as two (`List` and `MutableList`).
fn same_but_mutability(a: &str, b: &str) -> bool {
    let strip = |s: &str| s.strip_prefix("kotlin.collections.").map(|r| r.replace("Mutable", ""));
    match (strip(a), strip(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

enum Same {
    Yes,
    No,
    Maybe,
}

/// Whether two parameter lists are the same signature (one method overriding the other).
fn same_params(a: &[Option<Box<str>>], b: &[Option<Box<str>>]) -> Same {
    if a.len() != b.len() {
        return Same::No;
    }
    let mut maybe = false;
    for (x, y) in a.iter().zip(b) {
        match (x, y) {
            (Some(x), Some(y)) if x == y => {}
            (Some(x), Some(y)) if same_but_mutability(x, y) => maybe = true,
            (Some(_), Some(_)) => return Same::No,
            (None, None) => {}
            _ => maybe = true,
        }
    }
    if maybe {
        Same::Maybe
    } else {
        Same::Yes
    }
}

/// The member of a library class, or the top-level callable of a library package, a signature
/// was made from: its place in the list.
fn lib_index(members: &[cp::Callable], sig: &Sig) -> Option<usize> {
    let mut found = None;
    for (i, m) in members.iter().enumerate() {
        let kind = match m.kind {
            cp::CallableKind::Fun => SigKind::Fun,
            cp::CallableKind::Ctor => SigKind::Ctor,
            cp::CallableKind::Prop | cp::CallableKind::JavaField => SigKind::Prop,
        };
        if kind != sig.kind || (kind != SigKind::Ctor && (m.name != sig.name || m.ret != sig.ret)) || m.receiver != sig.recv || m.params.len() != sig.params.len() {
            continue;
        }
        if !m.params.iter().zip(&sig.params).all(|(p, s)| p.ty == s.ty && p.vararg == s.vararg) {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(i);
    }
    found
}

/// Unescape a regular double-quoted Kotlin string literal body (after stripping the outer quotes).
fn unescape_kotlin_str(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            't' => out.push('\t'),
            'b' => out.push('\u{0008}'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            '$' => out.push('$'),
            'u' => {
                let mut hex = String::with_capacity(4);
                for _ in 0..4 {
                    hex.push(chars.next()?);
                }
                let code = u32::from_str_radix(&hex, 16).ok()?;
                out.push(char::from_u32(code)?);
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Look up a top-level string `const val <name> = <expr>` in the same file (bounded recursion).
/// Only string constants are folded here so integer `@IntDef(A, B)` arguments keep their
/// `AnnValue::Expr("A")` symbol name for typedef checks.
fn same_file_const_str(f: &KtFile, name: &[u8], depth: u8) -> Option<AnnValue> {
    if depth > 4 {
        return None;
    }
    let tree = f.tree;
    for c in tree.children(0) {
        if tree.k(c) == K::Property && f.has_modifier(c, crate::kotlin::Soft::Const) && f.name(c) == Some(name) {
            if let Some(init) = psi::initializer(f, c) {
                let v = literal_depth(f, init, depth + 1);
                if matches!(v, AnnValue::Str(_)) {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// A literal (or simple compile-time string/const expression) as an annotation's value.
fn literal(f: &KtFile, e: u32) -> AnnValue {
    literal_depth(f, e, 0)
}

fn literal_depth(f: &KtFile, e: u32, depth: u8) -> AnnValue {
    let e = psi::deparenthesize(f, e);
    let text = f.text_str(e);
    let as_text = || AnnValue::Expr(text.into());
    match f.tree.k(e) {
        K::BoolConst => AnnValue::Bool(text == "true"),
        K::IntConst => {
            let t = text.replace('_', "");
            let t = t.trim_end_matches(['L', 'l', 'u', 'U']);
            let parsed = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                i64::from_str_radix(h, 16).ok()
            } else if let Some(b) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
                i64::from_str_radix(b, 2).ok()
            } else {
                t.parse().ok()
            };
            parsed.map_or_else(as_text, AnnValue::Int)
        }
        K::FloatConst => text.replace('_', "").trim_end_matches(['f', 'F']).parse().map_or_else(|_| as_text(), AnnValue::Float),
        K::StringTemplate => match psi::plain_string(f, e) {
            Some(s) if text.starts_with("\"\"\"") => AnnValue::Str(String::from_utf8_lossy(s).into()),
            Some(s) if !s.contains(&b'\\') => AnnValue::Str(String::from_utf8_lossy(s).into()),
            Some(s) => std::str::from_utf8(s).ok().and_then(unescape_kotlin_str).map_or_else(as_text, |u| AnnValue::Str(u.into())),
            None => {
                // Plain string with Kotlin escape sequences (`\"`, `\n`, `\uXXXX`, etc.) and no
                // `$` interpolation entries: decode directly from the quoted source text.
                let plain_or_escape = f.tree.children(e).all(|c| matches!(f.tree.k(c), K::LiteralStringEntry | K::EscapeStringEntry));
                if plain_or_escape && text.starts_with('"') && !text.starts_with("\"\"\"") && text.ends_with('"') && text.len() >= 2 {
                    unescape_kotlin_str(&text[1..text.len() - 1]).map_or_else(as_text, |u| AnnValue::Str(u.into()))
                } else {
                    as_text()
                }
            }
        },
        K::Binary if depth < 8 && f.op(e).is_some_and(|op| op.kind == crate::kotlin::T::Plus) => {
            let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
            if let (Some(l), Some(r)) = (kids.next(), kids.next()) {
                match (literal_depth(f, l, depth + 1), literal_depth(f, r, depth + 1)) {
                    (AnnValue::Str(a), AnnValue::Str(b)) => AnnValue::Str(format!("{a}{b}").into()),
                    _ => as_text(),
                }
            } else {
                as_text()
            }
        }
        K::NameRef => same_file_const_str(f, f.text(e), depth).unwrap_or_else(as_text),
        K::Prefix if text.starts_with('-') => match f.tree.first_child(e).map(|c| literal_depth(f, c, depth + 1)) {
            Some(AnnValue::Int(i)) => AnnValue::Int(-i),
            Some(AnnValue::Float(x)) => AnnValue::Float(-x),
            _ => as_text(),
        },
        _ => as_text(),
    }
}

fn src_ann(f: &KtFile, entry: u32) -> SrcAnn {
    let tree = f.tree;
    let name: Box<str> = tree.child(entry, K::TypeReference).map(|t| f.text_str(t)).unwrap_or("").split('<').next().unwrap_or("").trim().into();
    // `@get:Name`, or `@file:[Name Other]` where the target is the list's.
    let holder = match tree.parent_of(entry) {
        Some(p) if tree.k(p) == K::Annotation => p,
        _ => entry,
    };
    let text = f.text_str(holder);
    let target = text.strip_prefix('@').and_then(|t| {
        let end = t.find(|c: char| !c.is_ascii_alphabetic())?;
        (end > 0 && t[end..].trim_start().starts_with(':')).then(|| t[..end].into())
    });
    let mut args = Vec::new();
    if let Some(list) = tree.child(entry, K::ValueArgumentList) {
        for a in tree.children(list).filter(|&a| tree.k(a) == K::ValueArgument) {
            let name = tree.child(a, K::ValueArgumentName).map(|n| f.text_str(n).trim_matches('`').into());
            let value = psi::arg_expression(f, a).map_or(AnnValue::Expr("".into()), |e| literal(f, e));
            args.push((name, value));
        }
    }
    SrcAnn { name, target, args }
}

/// The annotations a file's declarations carry, from its text.
fn file_anns(world: &World, fi: u32) -> FileAnns {
    let fs = &world.files[fi as usize];
    let mut out = FileAnns::default();
    if !fs.src.contains(&b'@') {
        return out;
    }
    let mut ws = KtWorkspace::default();
    let f = match world.parsed.get(fs.file as usize).and_then(|p| p.as_ref()) {
        Some(pk) => KtFile::new("", &fs.src, &pk.lexed, &pk.tree),
        None => {
            ws.parse(&fs.src);
            KtFile::new("", &fs.src, &ws.lexed, &ws.tree)
        }
    };
    let tree = f.tree;
    if let Some(list) = tree.child(0, K::FileAnnotationList) {
        out.file = tree.descendants(list).filter(|&n| tree.k(n) == K::AnnotationEntry).map(|n| src_ann(&f, n)).collect();
    }
    for (i, d) in fs.decls.iter().enumerate() {
        if d.node >= tree.len() {
            continue;
        }
        let anns: Vec<SrcAnn> = f.annotations(d.node).map(|a| src_ann(&f, a)).collect();
        if !anns.is_empty() {
            out.decls.insert(i as u32, anns);
        }
        if d.kind == DeclKind::Prop {
            let getter = tree.children(d.node).find(|&c| {
                if tree.k(c) != K::PropertyAccessor {
                    return false;
                }
                let at = match tree.child(c, K::ModifierList) {
                    Some(l) => tree.tok_end[l as usize],
                    None => tree.tok_start[c as usize],
                };
                f.tok(at).soft() == crate::kotlin::Soft::Get
            });
            if let Some(g) = getter {
                let anns: Vec<SrcAnn> = f.annotations(g).map(|a| src_ann(&f, a)).collect();
                if !anns.is_empty() {
                    out.getters.insert(i as u32, anns);
                }
            }
        }
        if matches!(d.kind, DeclKind::Fun | DeclKind::Ctor) {
            for (pi, p) in psi::value_params(&f, d.node).enumerate() {
                let anns: Vec<SrcAnn> = f.annotations(p).map(|a| src_ann(&f, a)).collect();
                if !anns.is_empty() {
                    out.params.insert((i as u32, pi as u32), anns);
                }
            }
        }
    }
    out
}

/// `android.annotation.X` is `androidx.annotation.X` to lint (`AndroidPlatformAnnotations`).
fn from_platform(fq: &str) -> Option<String> {
    fq.strip_prefix("android.annotation.").map(|rest| format!("androidx.annotation.{rest}"))
}

/// Whether a detector that registered `names` (qualified names, or simple ones without a dot)
/// is told of an annotation of this name.
fn named(fq: &str, names: &[&str]) -> bool {
    let simple = fq.rsplit('.').next().unwrap_or(fq);
    names.iter().any(|n| *n == fq || *n == simple)
}

/// Whether class `sub` is a subclass or subinterface of `sup` (not `sup` itself), as far as its
/// supertypes are known.
fn is_strict_subclass(sem: &mut Sem, sub: &str, sup: &str) -> bool {
    sub != sup && sem.lin(sub).items.iter().any(|t| ty::is_class(t, sup))
}

/// The declarations a call can mean, without those another of them overrides. More than one:
/// overloads the resolver does not choose between. `Typed::callees`, for code that has the
/// resolver but not a `Typed` (`crate::api`).
pub fn callees_of(sem: &mut Sem, call: u32) -> Result<Vec<Callee>, Why> {
    let cands = sem.call_cands_rc(call)?;
    if cands.is_empty() {
        return Err(Why::Unresolved);
    }
    // One candidate has nothing to be told apart from.
    if let [c] = cands.as_slice() {
        return Ok(vec![Callee { sig: c.sig.clone(), env: c.env.clone() }]);
    }
    // Made when two candidates are compared: most pairs are not of one class and its subclass.
    let mut keys: Vec<Option<Vec<Option<Box<str>>>>> = vec![None; cands.len()];
    let mut out = Vec::new();
    'cands: for (i, c) in cands.iter().enumerate() {
        for (j, d) in cands.iter().enumerate() {
            if i == j || !c.sig.member || !d.sig.member || c.sig.kind != SigKind::Fun || d.sig.kind != SigKind::Fun || c.sig.owner == d.sig.owner {
                continue;
            }
            // `d` is declared in a subtype of `c`'s class with the same parameters: `c` is what
            // `d` overrides, and the call means `d`.
            if !is_strict_subclass(sem, &d.sig.owner, &c.sig.owner) {
                continue;
            }
            for k in [i, j] {
                if keys[k].is_none() {
                    keys[k] = Some(param_key(&cands[k].sig, &cands[k].env));
                }
            }
            match same_params(keys[i].as_deref().unwrap_or(&[]), keys[j].as_deref().unwrap_or(&[])) {
                Same::Yes => continue 'cands,
                Same::Maybe => return Err(Why::Overload),
                Same::No => {}
            }
        }
        out.push(Callee { sig: c.sig.clone(), env: c.env.clone() });
    }
    Ok(out)
}

impl<'s, 'a> Typed<'s, 'a> {
    pub fn new(sem: &'s mut Sem<'a>, shared: &'a Shared, cfg: &'a Config, cache: &'s mut Cache) -> Typed<'s, 'a> {
        let f = sem.f;
        Typed {
            sem,
            f,
            shared,
            cfg,
            cache,
            test_source: None,
            manifest: std::cell::OnceCell::new(),
            imports: None,
            in_comp: FxMap::default(),
            callees_cache: FxMap::default(),
            ann_fqs: FxMap::default(),
            ann_key: String::new(),
        }
    }

    /// The file's imports (`android::imports`), read the first time a check asks.
    pub fn imports(&mut self) -> &[crate::rules::android::Import<'a>] {
        let f = self.f;
        self.imports.get_or_insert_with(|| crate::rules::android::imports(f).collect())
    }

    /// `android::imported` (O(1) hash lookup via `KtFile::import_index`).
    #[inline]
    pub fn imported(&mut self, simple: &[u8]) -> Option<&'a [u8]> {
        crate::rules::android::imported(self.f, simple)
    }

    #[inline]
    pub(crate) fn shared(&self) -> &'a Shared {
        self.shared
    }

    #[inline]
    pub(crate) fn java_packages(&self) -> &'a [Box<str>] {
        self.shared.java_packages(self.cfg)
    }

    /// The annotations written on the project declaration `id`, as `make` resolves them, made
    /// once per worker: they do not depend on the file that asks.
    pub fn written_anns(&mut self, id: crate::sem::stub::DeclId, make: impl FnOnce(&mut Typed<'s, 'a>) -> Vec<Arc<Ann>>) -> Rc<Vec<Arc<Ann>>> {
        if let Some(a) = self.cache.written_anns.get(&id) {
            return a.clone();
        }
        let a = Rc::new(make(self));
        self.cache.written_anns.insert(id, a.clone());
        a
    }

    /// Whether the file is in a test source set (`JavaContext.isTestSource`).
    pub fn is_test_source(&mut self) -> bool {
        let (shared, path, cfg) = (self.shared, self.f.path, self.cfg);
        *self.test_source.get_or_insert_with(|| {
            if let Some((_, sd)) = cfg.model.as_deref().and_then(|m| m.source_dir_for_file(path)) {
                return sd.set.starts_with("test") || sd.set.starts_with("androidTest") || sd.set.ends_with("Test");
            }
            shared.gradle && crate::config::LINT_TEST_SOURCES.iter().any(|g| crate::glob::glob_match(g.as_bytes(), path.as_bytes()))
        })
    }

    /// Whether the file's module has the library `group:artifact` on a class path of its own, where
    /// a model says so (the run's class path is every module's).
    pub fn module_has_library(&self, group_artifact: &str) -> Option<bool> {
        let model = self.cfg.model.as_deref()?;
        model.depends_on(&model.module_for_file(self.f.path)?.dir, group_artifact)
    }

    /// Whether the root is a Gradle build (else lint's command-line layout).
    pub fn gradle(&self) -> bool {
        self.shared.gradle
    }

    /// The project's root directory, which `KtFile::path` is relative to.
    pub fn root(&self) -> &'a std::path::Path {
        &self.cfg.root
    }

    /// The parsed project model (`.greenlight/model`), when available.
    pub fn model(&self) -> Option<&'a crate::model::Model> {
        self.cfg.model.as_deref()
    }

    /// Merged manifest permissions (and in Gradle builds, module SDK levels) for the current file:
    /// - In lint's command-line layout: the root `AndroidManifest.xml`.
    /// - In a Gradle build: merged from the main project module's non-test manifests, its
    ///   transitive local project dependencies' manifests, and its AAR library manifests from
    ///   `.greenlight/model`. Returns `None` when the model or its library manifests are absent,
    ///   incomplete, or missing on disk.
    pub fn manifest_info(&self) -> Option<Arc<super::permission::GradleManifest>> {
        self.manifest.get_or_init(|| self.manifest_info_uncached()).clone()
    }

    fn manifest_info_uncached(&self) -> Option<Arc<super::permission::GradleManifest>> {
        let cfg = self.cfg;
        if !self.shared.gradle {
            return self
                .shared
                .cli_manifest
                .get_or_init(|| {
                    std::fs::read(cfg.root.join("AndroidManifest.xml")).ok().map(|src| {
                        Arc::new(super::permission::GradleManifest {
                            held: super::permission::Held::read(&src),
                            min_sdk: None,
                            target_sdk: None,
                        })
                    })
                })
                .clone();
        }
        let model = cfg.model.as_deref()?;
        let module = model.module_for_file(self.f.path)?;
        let key: Box<str> = module.dir.as_str().into();
        if let Some(cached) = self.shared.gradle_manifests.lock().unwrap().get(&key) {
            return cached.clone();
        }
        let computed = compute_gradle_manifest_cached(&cfg.root, model, &module.dir, &self.shared.main_manifests);
        self.shared.gradle_manifests.lock().unwrap().insert(key, computed.clone());
        computed
    }

    /// The worker's memo of `Immutable`'s answers about classes.
    pub(crate) fn immutable_memo(&mut self) -> &mut super::immutable::Memo {
        &mut self.cache.immutable
    }

    /// The worker's memo of Compose stability inference answers.
    pub(crate) fn compose_stability_memo(&mut self) -> &mut crate::rules::own::stability::Memo {
        &mut self.cache.compose_stability
    }

    /// The project's Compose stability configuration (`stability_config.conf` + compiler flags),
    /// discovered lazily once per run.
    pub(crate) fn compose_stability_config(&self) -> Arc<crate::rules::own::stability::StabilityConfig> {
        let (shared, cfg) = (self.shared, self.cfg);
        shared.compose_stability_config.get_or_init(|| Arc::new(crate::rules::own::stability::StabilityConfig::discover(&cfg.root))).clone()
    }

    /// An annotation class's own annotations (meta-annotations), memoized per worker.
    pub(crate) fn annotation_metas(&mut self, fq: &str) -> Option<Rc<Vec<Arc<Ann>>>> {
        self.metas(fq)
    }

    /// lint's API database for the classpath's `android.jar`; `None` without one.
    pub fn api(&self) -> Option<&'a ApiDb> {
        let (shared, cfg) = (self.shared, self.cfg);
        shared.api.get_or_init(|| ApiDb::for_classpath(&cfg.classpath, cfg.lib_cache.as_deref())).as_ref().filter(|db| db.available())
    }

    /// lint's restricted reflection API database (`private-apis.txt` from `tools.lint-checks.jar`).
    pub fn private_api(&self) -> Option<&'a cp::PrivateApiDb> {
        let (shared, cfg) = (self.shared, self.cfg);
        shared.private_api.get_or_init(|| cp::PrivateApiDb::for_classpath_cached(&cfg.classpath, cfg.lib_cache.as_deref())).as_deref()
    }

    fn reach_index(&mut self, wanted: &'static [&'static str]) -> usize {
        let key = wanted.as_ptr() as usize;
        if let Some(at) = self.cache.reach.iter().position(|e| e.key == key) {
            return at;
        }
        let world = self.sem.w;
        let lib = world.cp.annotated_names(wanted);
        let joined: Box<str> = wanted.join("\0").into();
        let (shared, cfg) = (self.shared, self.cfg);
        let cached = shared.project_names.read().unwrap_or_else(|e| e.into_inner()).get(&joined).cloned();
        let project = if let Some(p) = cached {
            p
        } else {
            let t = std::time::Instant::now();
            let p = Arc::new(project_names(world, wanted, &lib.packages, shared.java_packages(cfg)));
            if std::env::var_os("GREENLIGHT_TIMING").is_some() {
                eprintln!(
                    "timing: names within reach of {}: {} in the libraries ({}, {} packages), {} in the project{} ({:.1} ms)",
                    wanted.join(", "),
                    lib.names.len(),
                    if lib.complete { "complete" } else { "not complete: every name may be" },
                    lib.packages.len(),
                    p.names.len(),
                    if p.all { ", where every name may be" } else { "" },
                    t.elapsed().as_secs_f64() * 1e3
                );
            }
            shared.project_names.write().unwrap_or_else(|e| e.into_inner()).entry(joined).or_insert(p).clone()
        };
        let any = !lib.complete || !lib.names.is_empty() || project.all || !project.names.is_empty();
        let any_upper = !lib.complete
            || project.all
            || lib.names.iter().any(|n| n.as_bytes().first().is_some_and(|b| b.is_ascii_uppercase()))
            || project.names.iter().any(|n| n.as_bytes().first().is_some_and(|b| b.is_ascii_uppercase()));
        self.cache.reach.push(ReachEntry { key, lib, project, any, any_upper });
        self.cache.reach.len() - 1
    }

    /// Whether ANY declaration in the project or libraries may be within reach of `wanted`.
    /// `false` lets a check skip nodes without resolving types or manifests at all.
    #[inline]
    pub fn any_may_be_annotated(&mut self, wanted: &'static [&'static str]) -> bool {
        let at = self.reach_index(wanted);
        self.cache.reach[at].any
    }

    /// Whether any uppercase-starting declaration (e.g. a class) may be within reach of `wanted`.
    #[inline]
    pub fn any_upper_may_be_annotated(&mut self, wanted: &'static [&'static str]) -> bool {
        let at = self.reach_index(wanted);
        self.cache.reach[at].any_upper
    }

    /// Whether a declaration called `name` may be within reach of one of the annotations
    /// `wanted` (as for `relevant`): carry one, override a declaration that does, or be in a
    /// class, file or package that does. `false` is certain, and lets a check pass a use by
    /// without having it resolved. It answers for the declaration's own name: a use under
    /// another (an import's alias, `invoke` called as a value) is not what is asked. An
    /// annotation reached only through another annotation's class is not followed.
    #[inline]
    pub fn may_be_annotated(&mut self, name: &str, wanted: &'static [&'static str]) -> bool {
        let at = self.reach_index(wanted);
        let e = &self.cache.reach[at];
        e.project.all || e.lib.may_have(name) || e.project.names.contains(name)
    }

    /// `may_be_annotated`, of the project's declarations only.
    pub fn may_be_annotated_in_project(&mut self, name: &str, wanted: &'static [&'static str]) -> bool {
        let at = self.reach_index(wanted);
        let project = &self.cache.reach[at].project;
        project.all || project.names.contains(name)
    }

    // --- callees --------------------------------------------------------------------------

    /// Cached slice of declarations a call can mean (`callees`), avoiding repeated resolution and
    /// `Vec` allocations when multiple checks inspect the same call.
    pub fn callees_rc(&mut self, call: u32) -> Result<Rc<[Callee]>, Why> {
        if let Some(hit) = self.callees_cache.get(&call) {
            return hit.clone();
        }
        let res = callees_of(self.sem, call).map(Rc::<[Callee]>::from);
        self.callees_cache.insert(call, res.clone());
        res
    }

    /// The declarations a call can mean, without those another of them overrides. More than
    /// one: overloads the resolver does not choose between; a check reports only what holds
    /// for all of them.
    pub fn callees(&mut self, call: u32) -> Result<Vec<Callee>, Why> {
        self.callees_rc(call).map(|rc| rc.to_vec())
    }

    /// The Java getter a qualified read `recv.name` calls (Kotlin's synthetic property), given
    /// `name`; `None` when it reads something else, is written to, or is not resolved.
    pub fn getter(&mut self, sel: u32) -> Option<Callee> {
        let tree = self.f.tree;
        let q = tree.parent_of(sel).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(sel))?;
        let recv = tree.first_child(q).filter(|&r| r != sel)?;
        // An assignment's target calls the setter.
        if let Some(b) = tree.parent_of(q) {
            if tree.k(b) == K::Binary && tree.first_child(b) == Some(q) && crate::sem::solve::is_assignment(self.f.op_kind(b)) {
                return None;
            }
        }
        let c = self.sem.java_getter(recv, sel).ok()??;
        Some(Callee { sig: c.sig, env: c.env })
    }

    /// What holds for every declaration a call can mean: `ask` answers for one (`None`:
    /// unknown), and the answers must be equal.
    pub fn for_all_callees<X: PartialEq>(&mut self, call: u32, mut ask: impl FnMut(&mut Self, &Callee) -> Option<X>) -> Option<X> {
        let callees = self.callees_rc(call).ok()?;
        let mut out: Option<X> = None;
        for c in callees.iter() {
            let x = ask(self, c)?;
            match &out {
                None => out = Some(x),
                Some(o) if *o == x => {}
                Some(_) => return None,
            }
        }
        out
    }

    fn is_subclass(&mut self, sub: &str, sup: &str) -> bool {
        is_strict_subclass(self.sem, sub, sup)
    }

    // --- annotations ----------------------------------------------------------------------

    fn sources(&mut self, fi: u32) -> Arc<FileAnns> {
        let world = self.sem.w;
        let all = self.shared.sources.get_or_init(|| (0..world.files.len()).map(|_| OnceLock::new()).collect());
        match all.get(fi as usize) {
            Some(cell) => cell.get_or_init(|| Arc::new(file_anns(world, fi))).clone(),
            None => Arc::new(file_anns(world, fi)),
        }
    }

    /// A source annotation with its class resolved where it is written. `None`: the class is
    /// not known.
    fn resolve(&mut self, a: &SrcAnn, ctx: &Ctx) -> Option<Arc<Ann>> {
        let t = self.sem.resolve_text(&a.name, ctx);
        let fq = ty::fq_of(&t)?;
        let values = a.args.iter().enumerate().map(|(i, (name, v))| (name.clone().unwrap_or_else(|| if i == 0 { "value".into() } else { format!("#{i}").into() }), v.clone())).collect();
        Some(Arc::new(Ann { fq: fq.into(), values, source: AnnSource::Visible }))
    }

    /// The annotations written on a project declaration itself (without a use-site target),
    /// or on one of its value parameters.
    fn decl_anns(&mut self, id: DeclId, param: Option<u32>, inherited: bool, out: &mut Vec<(Arc<Ann>, bool)>) -> Option<()> {
        let src = self.sources(id.0);
        let list = match param {
            None => src.decls.get(&id.1),
            Some(p) => src.params.get(&(id.1, p)),
        };
        let Some(list) = list else { return Some(()) };
        let ctx = self.sem.decl_ctx(id, false);
        for a in list {
            match (a.target.as_deref(), param) {
                (None, _) | (Some("param"), Some(_)) => out.push((self.resolve(a, &ctx)?, inherited)),
                _ => {}
            }
        }
        Some(())
    }

    /// The annotations written on a project declaration (or on a primary constructor's
    /// `val`/`var` parameter), as written, whatever their use-site target.
    pub fn written_annotations(&mut self, id: DeclId) -> Vec<Box<str>> {
        let src = self.sources(id.0);
        src.decls.get(&id.1).map(|l| l.iter().map(|a| a.name.clone()).collect()).unwrap_or_default()
    }

    /// The method a library signature is, with its annotations.
    fn lib_member(&mut self, sig: &Sig) -> Option<cp::MemberAnns> {
        let cp = &self.sem.w.cp;
        if sig.member {
            if self.sem.w.classifier(&sig.owner).is_some() || self.sem.w.is_ambiguous(&sig.owner) {
                return None;
            }
            let class = cp.class(&sig.owner)?;
            let i = lib_index(&class.members, sig)?;
            cp.class_anns(&sig.owner)?.members.get(i)?.clone()
        } else {
            if sig.owner.is_empty() && sig.decl.is_none() {
                // A local function.
                return None;
            }
            let i = lib_index(&cp.callables(&sig.owner, &sig.name), sig)?;
            Some(cp.callable_anns(&sig.owner, &sig.name).get(i)?.as_ref()?.member.clone())
        }
    }

    /// The annotations on the getter of a library property (what a Kotlin class file has for
    /// it: `getValue()`, not its setter). `None`: a project property, a Java field, or not known.
    pub fn lib_getter_anns(&mut self, sig: &Sig) -> Option<Vec<Ann>> {
        if sig.kind != SigKind::Prop || sig.decl.is_some() {
            return None;
        }
        let m = self.lib_member(sig)?;
        m.is_method().then_some(m.anns)
    }

    /// The annotations on a method itself.
    fn method_anns(&mut self, sig: &Sig, inherited: bool, out: &mut Vec<(Arc<Ann>, bool)>) -> Option<()> {
        match sig.decl {
            Some(id) => self.decl_anns(id, None, inherited, out),
            None => {
                if sig.kind == SigKind::Ctor && matches!(self.sem.class(&sig.owner), Some(Cls::Proj(_))) {
                    return Some(());
                }
                let m = self.lib_member(sig)?;
                out.extend(m.anns.into_iter().map(|a| (Arc::new(a), inherited)));
                Some(())
            }
        }
    }

    /// The methods `sig` overrides, in its class's supertypes.
    fn overridden(&mut self, sig: &Sig) -> Option<Vec<Arc<Sig>>> {
        if !sig.member || sig.kind != SigKind::Fun || sig.flags & (flag::STATIC | flag::PRIVATE) != 0 {
            return Some(Vec::new());
        }
        // A Kotlin function says when it overrides.
        if sig.decl.is_some_and(|id| self.sem.w.decl(id).flags & flag::OVERRIDE == 0) {
            return Some(Vec::new());
        }
        let me = self.sem.self_type(&sig.owner);
        let (members, complete) = self.sem.members(&me, &sig.name);
        if !complete {
            return None;
        }
        let key = param_key(sig, &Env::new());
        let mut out = Vec::new();
        for m in members {
            if m.sig.owner == sig.owner || m.sig.kind != SigKind::Fun || m.sig.flags & (flag::STATIC | flag::PRIVATE) != 0 {
                continue;
            }
            match same_params(&key, &param_key(&m.sig, &m.env)) {
                Same::Yes => out.push(m.sig.clone()),
                Same::Maybe => return None,
                Same::No => {}
            }
        }
        Some(out)
    }

    /// Filter a list of overridden methods down to direct super methods (excluding any method
    /// overridden by another method in the list, matching `PsiMethod.findSuperMethods()`).
    fn filter_direct_supers(&mut self, all: Vec<Arc<Sig>>) -> Vec<Arc<Sig>> {
        let mut out = Vec::new();
        for (i, m) in all.iter().enumerate() {
            let shadowed = all.iter().enumerate().any(|(j, other)| i != j && self.is_subclass(&other.owner, &m.owner));
            if !shadowed && !out.iter().any(|x: &Arc<Sig>| x.owner == m.owner && x.name == m.name && x.params.len() == m.params.len()) {
                out.push(m.clone());
            }
        }
        out
    }

    /// The direct super methods overridden by Kotlin function AST node `fun_node` (works for both
    /// named classes/objects and anonymous object literals / local classes). `None` if unknown.
    pub fn direct_overridden_of_fun(&mut self, fun_node: u32) -> Option<Vec<Arc<Sig>>> {
        let f = self.f;
        let tree = f.tree;
        if tree.k(fun_node) != K::Fun || !psi::is_override(f, fun_node) || psi::receiver_type(f, fun_node).is_some() {
            return Some(Vec::new());
        }
        let body = tree.parent_of(fun_node).filter(|&b| tree.k(b) == K::ClassBody)?;
        let class = tree.parent_of(body)?;
        // Fast path: named class/object function indexed in the file's stub.
        if let Some(file_idx) = self.sem.w.file_index(self.sem.fs.file) {
            if let Some(decl_idx) = self.sem.fs.decls.iter().position(|d| d.node == fun_node && d.kind == DeclKind::Fun) {
                let sig = self.sem.proj_sig((file_idx, decl_idx as u32));
                let all = self.overridden(&sig)?;
                return Some(self.filter_direct_supers(all));
            }
        }
        // Fallback: anonymous object (`object : Super() { ... }`), local class, or enum entry.
        let name = f.name_node(fun_node).map(|x| f.text_str(x))?.trim_matches('`').to_string();
        let mut key: Vec<Option<Box<str>>> = Vec::new();
        for p in psi::value_params(f, fun_node) {
            let ty_ref = tree.child(p, K::TypeReference)?;
            let t = self.sem.type_of_ref(ty_ref);
            key.push(ty::fq_of(&t).map(Box::from));
        }
        let (supers, complete) = self.sem.node_supers(class);
        if !complete {
            return None;
        }
        let mut all = Vec::new();
        for sup in &supers {
            let (members, mem_complete) = self.sem.members(sup, &name);
            if !mem_complete {
                return None;
            }
            for m in members {
                if m.sig.kind != SigKind::Fun || m.sig.recv.is_some() || m.sig.flags & (flag::STATIC | flag::PRIVATE) != 0 {
                    continue;
                }
                match same_params(&key, &param_key(&m.sig, &m.env)) {
                    Same::Yes => all.push(m.sig.clone()),
                    Same::Maybe => return None,
                    Same::No => {}
                }
            }
        }
        Some(self.filter_direct_supers(all))
    }

    /// Direct annotations on `sig` only (`JavaEvaluator.getAnnotations(method, inHierarchy = false)`).
    pub fn own_method_anns(&mut self, sig: &Sig) -> Option<Vec<Arc<Ann>>> {
        let mut out = Vec::new();
        self.method_anns(sig, false, &mut out)?;
        Some(out.into_iter().map(|(a, _)| a).collect())
    }

    /// The annotations written on a project declaration itself (a function, class or object),
    /// with their classes resolved where they are written: `JavaEvaluator.getAnnotations(owner,
    /// inHierarchy = false)` for a source declaration. `None`: an annotation's class is unknown.
    pub fn own_decl_anns(&mut self, id: DeclId) -> Option<Vec<Arc<Ann>>> {
        let mut out = Vec::new();
        self.decl_anns(id, None, false, &mut out)?;
        Some(out.into_iter().map(|(a, _)| a).collect())
    }

    /// The annotations written on one value parameter of a project function, resolved where
    /// they are written. `None`: an annotation's class is unknown.
    pub fn own_param_anns(&mut self, id: DeclId, param: u32) -> Option<Vec<Arc<Ann>>> {
        let mut out = Vec::new();
        self.decl_anns(id, Some(param), false, &mut out)?;
        Some(out.into_iter().map(|(a, _)| a).collect())
    }

    /// The qualified name of the class an annotation entry of this file names, resolved where
    /// it is written (imports, aliases, typealiases). `None`: not known.
    pub fn annotation_fq(&mut self, entry: u32) -> Option<String> {
        let f = self.f;
        let tr = f.tree.child(entry, K::TypeReference)?;
        let name = f.text_str(tr).split('<').next().unwrap_or("").trim().to_string();
        let ctx = self.sem.node_ctx(entry);
        let t = self.sem.resolve_text(&name, &ctx);
        ty::fq_of(&t).map(str::to_string)
    }

    /// `annotation_fq`, for the annotation entries of one declaration (`KtFile::annotations`):
    /// `ctx` starts as `None` for the declaration and keeps the context its entries are resolved
    /// in, which is the same for all of them (`node_ctx` of an entry goes up through the
    /// modifier list to the declaration, whose own scope is outside it). The answers are kept
    /// for the file, by the name written and that context.
    pub fn annotation_fq_in(&mut self, entry: u32, ctx: &mut Option<Ctx<'a>>) -> Option<Rc<str>> {
        let f = self.f;
        let tr = f.tree.child(entry, K::TypeReference)?;
        let name = f.text_str(tr).split('<').next().unwrap_or("").trim();
        let ctx = ctx.get_or_insert_with(|| self.sem.node_ctx(entry));
        let key = &mut self.ann_key;
        key.clear();
        key.push_str(name);
        for (sep, list) in [('\0', &ctx.classes), ('\0', &ctx.tparams)] {
            key.push(sep);
            for (i, c) in list.iter().enumerate() {
                if i > 0 {
                    key.push('\u{1}');
                }
                key.push_str(c);
            }
        }
        if let Some(fq) = self.ann_fqs.get(key.as_str()) {
            return fq.clone();
        }
        let t = self.sem.resolve_text(name, ctx);
        let fq: Option<Rc<str>> = ty::fq_of(&t).map(Rc::from);
        self.ann_fqs.insert(self.ann_key.as_str().into(), fq.clone());
        fq
    }

    /// Annotations on `sig` and any methods `sig` overrides (`JavaEvaluator.getAnnotations(method, inHierarchy = true)`).
    pub fn inherited_method_anns(&mut self, sig: &Sig) -> Option<Vec<Arc<Ann>>> {
        let mut out = Vec::new();
        self.method_anns(sig, false, &mut out)?;
        for s in self.overridden(sig)? {
            self.method_anns(&s, true, &mut out)?;
        }
        Some(out.into_iter().map(|(a, _)| a).collect())
    }

    /// The annotations on every method `sig` overrides, not on `sig` itself. `None`: not known.
    pub fn super_method_anns(&mut self, sig: &Sig) -> Option<Vec<Arc<Ann>>> {
        let mut out = Vec::new();
        for s in self.overridden(sig)? {
            self.method_anns(&s, true, &mut out)?;
        }
        Some(out.into_iter().map(|(a, _)| a).collect())
    }


    /// Annotations on `sig` and on the methods it directly overrides (`PsiMethod.annotations` of
    /// the method and of `findSuperMethods()`, for a method that overrides).
    pub fn direct_super_method_anns(&mut self, sig: &Sig) -> Option<Vec<Arc<Ann>>> {
        let mut out = Vec::new();
        self.method_anns(sig, false, &mut out)?;
        let all = self.overridden(sig)?;
        for s in self.filter_direct_supers(all) {
            self.method_anns(&s, true, &mut out)?;
        }
        Some(out.into_iter().map(|(a, _)| a).collect())
    }


    /// The annotations on every supertype of a class (interfaces included), not on the class
    /// itself. `None`: not known.
    pub fn supertype_anns(&mut self, fq: &str) -> Option<Vec<Arc<Ann>>> {
        let lin = self.sem.lin(fq);
        if !lin.complete {
            return None;
        }
        let mut out = Vec::new();
        for t in lin.items.iter().skip(1) {
            let sup = ty::fq_of(t)?;
            if sup == "kotlin.Any" {
                continue;
            }
            self.own_class_anns(sup, true, &mut out)?;
        }
        Some(out.into_iter().map(|(a, _)| a).collect())
    }

    /// The annotations on the getter of a project property: those written on the property with
    /// the use-site target `get`, and those on its `get()` accessor. `None`: an annotation's
    /// class is not known.
    pub fn src_getter_anns(&mut self, id: DeclId) -> Option<Vec<Arc<Ann>>> {
        let src = self.sources(id.0);
        let on_prop = src.decls.get(&id.1).into_iter().flatten().filter(|a| a.target.as_deref() == Some("get"));
        let on_getter = src.getters.get(&id.1).into_iter().flatten().filter(|a| a.target.is_none());
        let written: Vec<&SrcAnn> = on_prop.chain(on_getter).collect();
        if written.is_empty() {
            return Some(Vec::new());
        }
        let ctx = self.sem.decl_ctx(id, false);
        written.into_iter().map(|a| self.resolve(a, &ctx)).collect()
    }

    /// The methods `sig` overrides directly (`PsiMethod.findSuperMethods()`): of those it
    /// overrides, the ones no other of them overrides. `None`: not known.
    pub fn direct_overridden(&mut self, sig: &Sig) -> Option<Vec<Arc<Sig>>> {
        let all = self.overridden(sig)?;
        Some(self.filter_direct_supers(all))
    }

    /// The annotations of a property's getter itself (`KaPropertySymbol.getter.annotations`).
    /// A library property: its getter method's; a project one: those written `@get:` on it and
    /// those on its `get` accessor. `None`: not known (no getter method found, an annotation
    /// class that does not resolve).
    pub fn prop_getter_anns(&mut self, sig: &Sig) -> Option<Vec<Arc<Ann>>> {
        if sig.kind != SigKind::Prop {
            return None;
        }
        match sig.decl {
            None => Some(self.lib_member(sig)?.anns.into_iter().map(Arc::new).collect()),
            Some(id) => {
                let src = self.sources(id.0);
                let ctx = self.sem.decl_ctx(id, false);
                let mut out = Vec::new();
                let own = src.decls.get(&id.1).into_iter().flatten().filter(|a| a.target.as_deref() == Some("get"));
                let accessor = src.getters.get(&id.1).into_iter().flatten().filter(|a| a.target.is_none());
                for a in own.chain(accessor) {
                    out.push(self.resolve(a, &ctx)?);
                }
                Some(out)
            }
        }
    }

    /// Whether class `sub` is `sup` or a subclass/subinterface of `sup`.
    pub fn is_subclass_of(&mut self, sub: &str, sup: &str) -> bool {
        sub == sup || self.is_subclass(sub, sup)
    }

    /// Whether the class/object AST node `class` is a subclass of `sup`.
    pub fn class_node_is_subclass_of(&mut self, class: u32, sup: &str) -> bool {
        let (supers, _) = self.sem.node_supers(class);
        supers.iter().any(|t| ty::fq_of(t).is_some_and(|fq| self.is_subclass_of(fq, sup)))
    }

    /// Resolve a `super.foo(...)` or `super<T>.foo(...)` call belonging to `class`.
    /// Returns the direct super method candidates matching the name and argument count (`None` if
    /// supertypes are incomplete or the call cannot be resolved).
    pub fn super_callees(&mut self, super_node: u32, call: u32, class: u32) -> Option<Vec<Arc<Sig>>> {
        let f = self.f;
        let tree = f.tree;
        let callee = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef)?;
        let name = f.text_str(callee).trim_matches('`');
        let supers: Vec<Ty> = if let Some(ty_ref) = tree.child(super_node, K::TypeReference) {
            let t = self.sem.type_of_ref(ty_ref);
            if !matches!(t, Ty::Class { .. }) {
                return None;
            }
            vec![t]
        } else {
            let (s, complete) = self.sem.node_supers(class);
            if !complete {
                return None;
            }
            s
        };
        let arg_count = psi::value_args(f, call).count()
            + tree.children(call).filter(|&c| tree.k(c) == K::LambdaArgument).count();
        let mut all = Vec::new();
        for sup in &supers {
            let (members, complete) = self.sem.members(sup, name);
            if !complete {
                return None;
            }
            for m in members {
                if m.sig.kind != SigKind::Fun || m.sig.recv.is_some() || m.sig.flags & (flag::STATIC | flag::PRIVATE) != 0 {
                    continue;
                }
                let has_vararg = m.sig.params.iter().any(|p| p.vararg);
                let min_args = m.sig.params.iter().filter(|p| !p.has_default && !p.vararg).count();
                let max_args = if has_vararg { usize::MAX } else { m.sig.params.len() };
                if arg_count >= min_args && arg_count <= max_args {
                    all.push(m.sig);
                }
            }
        }
        if all.is_empty() {
            return None;
        }
        Some(self.filter_direct_supers(all))
    }

    /// A class's own annotations.
    fn own_class_anns(&mut self, fq: &str, inherited: bool, out: &mut Vec<(Arc<Ann>, bool)>) -> Option<()> {
        match self.sem.class(fq)? {
            Cls::Proj(id) => self.decl_anns(id, None, inherited, out),
            Cls::Lib(l) => {
                // A builtin has no class file; to lint it is the Java class it maps to, which
                // no annotation a detector asks for is on.
                if l.origin == cp::Origin::Builtin {
                    return Some(());
                }
                let anns = self.sem.w.cp.class_anns(fq)?;
                out.extend(anns.anns.iter().map(|a| (Arc::new(a.clone()), inherited)));
                Some(())
            }
        }
    }

    /// The annotations on a class itself, not on its supertypes (`PsiClass.getAnnotation`).
    /// `None`: not known (the class, or an annotation's class, does not resolve).
    pub fn class_annotations(&mut self, fq: &str) -> Option<Vec<Arc<Ann>>> {
        let mut out = Vec::new();
        self.own_class_anns(fq, false, &mut out)?;
        Some(out.into_iter().map(|(a, _)| a).collect())
    }

    /// The class a class extends (`PsiClass.getSuperClass()`), interfaces left out: `Some(None)`
    /// for one that extends nothing but `Any` / `Object` (an interface, an object without a
    /// superclass), `None` when that is not known.
    pub fn superclass(&mut self, fq: &str) -> Option<Option<Box<str>>> {
        let supers: Vec<Ty> = match self.sem.class(fq)? {
            Cls::Proj(id) => {
                let d = self.sem.w.decl(id);
                match d.kind {
                    DeclKind::Interface | DeclKind::AnnotationClass => return Some(None),
                    DeclKind::EnumClass => return Some(Some("kotlin.Enum".into())),
                    _ => {}
                }
                let ctx = self.sem.decl_ctx(id, false);
                d.supers.iter().map(|s| self.sem.resolve_text(s, &ctx)).collect()
            }
            Cls::Lib(l) => {
                if matches!(l.kind, cp::ClassKind::Interface | cp::ClassKind::AnnotationClass) {
                    return Some(None);
                }
                l.supertypes.clone()
            }
        };
        for t in &supers {
            let sfq = ty::fq_of(t)?;
            let is_class = match self.sem.class(sfq)? {
                Cls::Proj(id) => !matches!(self.sem.w.decl(id).kind, DeclKind::Interface | DeclKind::AnnotationClass),
                Cls::Lib(l) => !matches!(l.kind, cp::ClassKind::Interface | cp::ClassKind::AnnotationClass),
            };
            if is_class {
                return Some((!matches!(sfq, "kotlin.Any" | "java.lang.Object")).then(|| sfq.into()));
            }
        }
        Some(None)
    }

    /// A class's annotations and those of all its supertypes (`getAnnotations(…, inHierarchy)`).
    fn class_group(&mut self, fq: &str, origin: Origin) -> Option<Group> {
        let mut anns = Vec::new();
        self.own_class_anns(fq, false, &mut anns)?;
        let lin = self.sem.lin(fq);
        if !lin.complete {
            return None;
        }
        for t in lin.items.iter().skip(1) {
            let sup = ty::fq_of(t)?;
            if sup == "kotlin.Any" {
                continue;
            }
            self.own_class_anns(sup, true, &mut anns)?;
        }
        Some(Group { origin, anns, plain: false })
    }

    /// The class a nested class is in.
    fn outer_class(&mut self, fq: &str) -> Option<Option<Box<str>>> {
        match self.sem.class(fq)? {
            Cls::Proj(id) => {
                let fs = &self.sem.w.files[id.0 as usize];
                let parent = fs.decls[id.1 as usize].parent;
                Some((parent != NONE).then(|| fs.decls[parent as usize].fq.clone()))
            }
            Cls::Lib(_) => {
                let Some((before, last)) = fq.rsplit_once('.') else { return Some(None) };
                match self.sem.w.cp.class(before) {
                    Some(outer) if outer.nested.iter().any(|n| &**n == last) => Some(Some(before.into())),
                    _ => Some(None),
                }
            }
        }
    }

    /// A Kotlin source file's annotations: lint adds each as it is, by name.
    fn file_group(&mut self, fi: u32) -> Option<Group> {
        let src = self.sources(fi);
        let ctx = Ctx { fs: &self.sem.w.files[fi as usize], classes: Vec::new(), tparams: Vec::new() };
        let mut anns = Vec::new();
        for a in &src.file {
            anns.push((self.resolve(a, &ctx)?, false));
        }
        Some(Group { origin: Origin::File, anns, plain: true })
    }

    fn package_group(&mut self, package: &str) -> Option<Group> {
        let (shared, cfg) = (self.shared, self.cfg);
        if shared.java_packages(cfg).iter().any(|p| p.is_empty() || &**p == package) {
            return None;
        }
        let anns = self.sem.w.cp.package_anns(package).iter().map(|a| (Arc::new(a.clone()), false)).collect();
        Some(Group { origin: Origin::Package, anns, plain: false })
    }

    /// What a class gives the context of its members.
    fn class_part(&mut self, fq: &str) -> Option<Rc<Vec<Rc<Group>>>> {
        let key = self.sem.class_key(fq);
        if let Some(known) = self.cache.classes.get(&*key) {
            return known.clone();
        }
        let found = (|| {
            let mut out = Vec::new();
            let annotation = match self.sem.class(fq)? {
                Cls::Proj(id) => self.sem.w.decl(id).kind == DeclKind::AnnotationClass,
                Cls::Lib(l) => l.kind == cp::ClassKind::AnnotationClass,
            };
            // Annotations are not inherited inside annotation classes (`getMemberAnnotations`).
            if !annotation {
                out.push(Rc::new(self.class_group(fq, Origin::Class)?));
            }
            let mut top: Box<str> = fq.into();
            while let Some(outer) = self.outer_class(&top)? {
                out.push(Rc::new(self.class_group(&outer, Origin::OuterClass)?));
                top = outer;
            }
            let package = match self.sem.class(&top)? {
                Cls::Proj(id) => {
                    out.push(Rc::new(self.file_group(id.0)?));
                    self.sem.w.files[id.0 as usize].package.clone()
                }
                Cls::Lib(_) => top.rsplit_once('.').map_or("", |(p, _)| p).into(),
            };
            out.push(Rc::new(self.package_group(&package)?));
            Some(Rc::new(out))
        })();
        self.cache.classes.insert(key.into_owned().into_boxed_str(), found.clone());
        found
    }

    /// The annotations around a declaration, as `AnnotationHandler.getMemberAnnotations` lists
    /// them for a method: its own and those of the methods it overrides, its class's (with
    /// supertypes), the outer classes', the file's, the package's. `None`: not known.
    pub fn context(&mut self, callee: &Callee) -> Option<Rc<Context>> {
        let sig = &callee.sig;
        if sig.kind == SigKind::Prop {
            return None;
        }
        match sig.decl {
            Some(id) => {
                if let Some(known) = self.cache.proj.get(&id) {
                    return known.clone();
                }
            }
            None => {
                if let Some(known) = self.cache.lib.get(&*sig.owner).and_then(|m| m.get(&*sig.name)).and_then(|v| v.iter().find(|(s, _)| Arc::ptr_eq(s, sig))) {
                    return known.1.clone();
                }
            }
        }
        let found = self.context_of(sig).map(Rc::new);
        match sig.decl {
            Some(id) => drop(self.cache.proj.insert(id, found.clone())),
            None => {
                if !self.cache.lib.contains_key(&*sig.owner) {
                    self.cache.lib.insert(sig.owner.clone(), FxMap::default());
                }
                let by_name = self.cache.lib.get_mut(&*sig.owner).unwrap();
                if !by_name.contains_key(&*sig.name) {
                    by_name.insert(sig.name.clone(), Vec::new());
                }
                by_name.get_mut(&*sig.name).unwrap().push((sig.clone(), found.clone()));
            }
        }
        found
    }

    /// The annotations around a member field, as `getMemberAnnotations` lists them: `own` (the
    /// field's), then its class's (with supertypes), the outer classes', the file's, the
    /// package's. `None`: not known.
    pub fn field_context(&mut self, owner: &str, own: Vec<Arc<Ann>>) -> Option<Context> {
        let mut groups = vec![Rc::new(Group { origin: Origin::Method, anns: own.into_iter().map(|a| (a, false)).collect(), plain: false })];
        groups.extend(self.class_part(owner)?.iter().cloned());
        Some(Context { groups })
    }

    fn context_of(&mut self, sig: &Arc<Sig>) -> Option<Context> {
        let mut method = Vec::new();
        self.method_anns(sig, false, &mut method)?;
        for s in self.overridden(sig)? {
            self.method_anns(&s, true, &mut method)?;
        }
        let mut groups = vec![Rc::new(Group { origin: Origin::Method, anns: method, plain: false })];
        if sig.member {
            groups.extend(self.class_part(&sig.owner)?.iter().cloned());
        } else {
            // A top-level function: its file's class, the file, the package.
            match sig.decl {
                Some(id) => groups.push(Rc::new(self.file_group(id.0)?)),
                None => {
                    let cp = &self.sem.w.cp;
                    let i = lib_index(&cp.callables(&sig.owner, &sig.name), sig)?;
                    let tops = cp.callable_anns(&sig.owner, &sig.name);
                    let file = &tops.get(i)?.as_ref()?.file;
                    groups.push(Rc::new(Group { origin: Origin::Class, anns: file.iter().map(|a| (Arc::new(a.clone()), false)).collect(), plain: false }));
                }
            }
            groups.push(Rc::new(self.package_group(&sig.owner)?));
        }
        Some(Context { groups })
    }

    /// An annotation class's own annotations (not its supertypes'). `Some(empty)` for a class
    /// that is not on the classpath, as lint ignores an annotation it cannot resolve.
    fn metas(&mut self, fq: &str) -> Option<Rc<Vec<Arc<Ann>>>> {
        if let Some(known) = self.cache.metas.get(fq) {
            return known.clone();
        }
        let found = (|| {
            let mut anns = Vec::new();
            match self.sem.class(fq) {
                Some(Cls::Proj(id)) => {
                    if self.sem.w.decl(id).kind != DeclKind::AnnotationClass {
                        return Some(Rc::new(Vec::new()));
                    }
                    self.decl_anns(id, None, false, &mut anns)?;
                }
                Some(Cls::Lib(l)) => {
                    if l.kind != cp::ClassKind::AnnotationClass {
                        return Some(Rc::new(Vec::new()));
                    }
                    if let Some(c) = self.sem.w.cp.class_anns(fq) {
                        anns.extend(c.anns.iter().map(|a| (Arc::new(a.clone()), false)));
                    }
                }
                None => {
                    if self.sem.w.is_ambiguous(fq) {
                        return None;
                    }
                }
            }
            Some(Rc::new(anns.into_iter().map(|(a, _)| a).collect()))
        })();
        self.cache.metas.insert(fq.into(), found.clone());
        found
    }

    /// Whether going on through the annotations of `anns`' classes would reach one `names`
    /// has. lint does that only when it has found nothing for any detector that is on, which
    /// depends on the run: a hit there is unknown here.
    fn deeper_hit(&mut self, anns: &[Arc<Ann>], names: &[&str], depth: u32) -> Option<bool> {
        if depth > 4 {
            return Some(false);
        }
        for a in anns {
            if named(&a.fq, names) || from_platform(&a.fq).is_some_and(|p| named(&p, names)) {
                return Some(true);
            }
            if a.fq.starts_with("java.") || a.fq.starts_with("kotlin.") || a.fq.starts_with("android.annotation.") {
                continue;
            }
            let metas = self.metas(&a.fq)?;
            if self.deeper_hit(&metas, names, depth + 1)? {
                return Some(true);
            }
        }
        Some(false)
    }

    /// The annotations of a context a detector that registered `names` is told of
    /// (`applicableAnnotations`: qualified names, or simple names without a dot), nearest
    /// first: lint's `filterRelevantAnnotations`, with the annotations that annotation classes
    /// carry themselves and `android.annotation.X` read as `androidx.annotation.X`. An
    /// annotation whose name already came nearer is left out, as lint does not visit it.
    pub fn relevant(&mut self, context: &Context, names: &[&str]) -> Option<Vec<Info>> {
        let mut out: Vec<Info> = Vec::new();
        for g in &context.groups {
            let first = out.len();
            let mut metas_seen: Vec<Arc<Ann>> = Vec::new();
            for (a, inherited) in &g.anns {
                let push = |ann: Arc<Ann>, out: &mut Vec<Info>| {
                    if !out.iter().any(|i| i.ann.fq == ann.fq) {
                        let unordered = *inherited && out[first..].iter().any(|i| i.inherited);
                        out.push(Info { ann, origin: g.origin, inherited: *inherited, unordered });
                    }
                };
                if named(&a.fq, names) {
                    push(a.clone(), &mut out);
                    continue;
                }
                if g.plain || a.fq.starts_with("java.") || a.fq.starts_with("kotlin.") {
                    continue;
                }
                if let Some(platform) = from_platform(&a.fq) {
                    if named(&platform, names) {
                        push(Arc::new(Ann { fq: platform.into(), values: a.values.clone(), source: a.source }), &mut out);
                    }
                    continue;
                }
                // An annotation class's own annotations count (a typedef's `@IntDef`).
                let metas = self.metas(&a.fq)?;
                for m in metas.iter() {
                    if names.contains(&&*m.fq) {
                        push(m.clone(), &mut out);
                    } else if let Some(platform) = from_platform(&m.fq) {
                        if named(&platform, names) {
                            push(Arc::new(Ann { fq: platform.into(), values: m.values.clone(), source: m.source }), &mut out);
                        }
                    }
                }
                metas_seen.extend(metas.iter().cloned());
            }
            if out.len() == first && !metas_seen.is_empty() {
                let unseen: Vec<Arc<Ann>> = metas_seen.into_iter().filter(|m| !names.contains(&&*m.fq)).collect();
                if self.deeper_hit(&unseen, names, 0)? {
                    return None;
                }
            }
        }
        Some(out)
    }

    // --- arguments and parameters ---------------------------------------------------------

    /// Which parameter of `callee` each argument of a call is passed for, as (the argument's
    /// expression, the parameter's index); a trailing lambda is the last. `None` where the
    /// arguments do not fit the parameters.
    pub fn arguments(&self, call: u32, callee: &Callee) -> Option<Vec<(u32, usize)>> {
        let f = self.f;
        let params = &callee.sig.params;
        let mut out = Vec::new();
        let mut next = 0usize;
        let mut named_seen = false;
        for a in psi::value_args(f, call) {
            let e = psi::arg_expression(f, a)?;
            if let Some(n) = f.tree.child(a, K::ValueArgumentName) {
                let name = f.text_str(n).trim_matches('`');
                let i = params.iter().position(|p| &*p.name == name)?;
                // Java parameters have no names a call can use.
                if callee.sig.decl.is_none() && params[i].name.starts_with('p') && params[i].name[1..].parse::<u32>().is_ok() {
                    return None;
                }
                named_seen = true;
                out.push((e, i));
                continue;
            }
            if named_seen {
                return None;
            }
            let p = params.get(next)?;
            out.push((e, next));
            if !p.vararg {
                next += 1;
            }
        }
        for l in f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument) {
            let e = f.tree.first_child(l)?;
            out.push((e, params.len().checked_sub(1)?));
        }
        Some(out)
    }

    /// The annotations of a parameter of `callee`: its own and those of the same parameter of
    /// the methods it overrides, then the annotations around the declaration without the
    /// method's own (to lint those are the result's, not the parameters').
    pub fn parameter(&mut self, callee: &Callee, index: usize, names: &[&str]) -> Option<Vec<Info>> {
        let sig = &callee.sig;
        let mut own = Vec::new();
        self.param_anns(sig, index, false, &mut own)?;
        for s in self.overridden(sig)? {
            self.param_anns(&s, index, true, &mut own)?;
        }
        let around = self.context(callee)?;
        let mut groups = vec![Rc::new(Group { origin: Origin::Parameter, anns: own, plain: false })];
        groups.extend(around.groups.iter().skip(1).cloned());
        self.relevant(&Context { groups }, names)
    }

    /// Whether a method `callee` overrides carries, on parameter `index`, an annotation one of
    /// `names` names (by qualified or simple name). `None`: not known.
    pub fn overridden_parameter_named(&mut self, callee: &Callee, index: usize, names: &[&str]) -> Option<bool> {
        let mut anns = Vec::new();
        for s in self.overridden(&callee.sig)? {
            self.param_anns(&s, index, true, &mut anns)?;
        }
        Some(anns.iter().any(|(a, _)| named(&a.fq, names)))
    }

    fn param_anns(&mut self, sig: &Sig, index: usize, inherited: bool, out: &mut Vec<(Arc<Ann>, bool)>) -> Option<()> {
        match sig.decl {
            Some(id) => self.decl_anns(id, Some(index as u32), inherited, out),
            None => {
                let m = self.lib_member(sig)?;
                // The descriptor's parameters: an extension's receiver first, a suspend
                // function's continuation last; a constructor's may start with ones the
                // source does not have.
                let extra = sig.recv.is_some() as usize;
                let suspend = (sig.flags & flag::SUSPEND != 0) as usize;
                let at = if sig.kind == SigKind::Ctor {
                    (m.params.len() >= sig.params.len()).then(|| m.params.len() - sig.params.len() + index)?
                } else {
                    if m.params.len() != sig.params.len() + extra + suspend {
                        return None;
                    }
                    index + extra
                };
                out.extend(m.params.get(at)?.iter().map(|a| (Arc::new(a.clone()), inherited)));
                Some(())
            }
        }
    }

    // --- lambdas --------------------------------------------------------------------------

    /// What a type a lambda is passed or assigned to makes of the lambda's result. `None`:
    /// not known (a type parameter, which the lambda's own body decides).
    fn function_result(&mut self, t: &Ty) -> Option<LambdaResult> {
        let Ty::Class { fq, args, suspend_fn, .. } = t else { return None };
        if is_function_type(fq) {
            if *suspend_fn || fq.starts_with("kotlin.coroutines.") {
                return Some(LambdaResult::Suspend);
            }
            return match &args.last()?.ty {
                Ty::Class { fq, .. } if &**fq == "kotlin.Unit" => Some(LambdaResult::Unit),
                Ty::Class { .. } => Some(LambdaResult::Value),
                _ => None,
            };
        }
        // A functional interface: what its one abstract method returns.
        let lin = self.sem.lin(fq);
        if !lin.complete {
            return None;
        }
        let mut result: Option<(Box<str>, Ty)> = None;
        for item in lin.items.iter() {
            let Some(ifq) = ty::fq_of(item) else { continue };
            let found: Vec<(Box<str>, Ty)> = match self.sem.class(ifq)? {
                Cls::Proj(id) => {
                    let d = self.sem.w.decl(id);
                    if d.kind != DeclKind::Interface {
                        continue;
                    }
                    // Which of an interface's functions have a body is not in the stub: a
                    // `fun interface` with one function is the plain case, the rest unknown.
                    let fs = &self.sem.w.files[id.0 as usize];
                    let funs: Vec<u32> = d.children.iter().copied().filter(|&k| fs.decls[k as usize].kind == DeclKind::Fun).collect();
                    match funs.as_slice() {
                        [] => continue,
                        [one] if d.flags & flag::FUN_INTERFACE != 0 => {
                            let sig = self.sem.proj_sig((id.0, *one));
                            vec![(sig.name.clone(), sig.ret.clone())]
                        }
                        _ => return None,
                    }
                }
                Cls::Lib(l) => {
                    if l.kind != cp::ClassKind::Interface {
                        continue;
                    }
                    l.members
                        .iter()
                        .filter(|m| m.kind == cp::CallableKind::Fun && m.flags & cp::callable_flags::ABSTRACT != 0 && m.flags & cp::callable_flags::STATIC == 0 && !matches!(&*m.name, "equals" | "hashCode" | "toString"))
                        .map(|m| (m.name.clone(), m.ret.clone()))
                        .collect()
                }
            };
            for (name, ret) in found {
                match &result {
                    None => result = Some((name, ret)),
                    // The same method declared again in a subinterface.
                    Some((n, r)) if *n == name && ty::fq_of(r) == ty::fq_of(&ret) => {}
                    Some(_) => return None,
                }
            }
        }
        match result?.1 {
            Ty::Class { fq, .. } if &*fq == "kotlin.Unit" => Some(LambdaResult::Unit),
            Ty::Class { .. } => Some(LambdaResult::Value),
            _ => None,
        }
    }

    /// What a lambda is typed as returning, from where it is written: the parameter it is
    /// passed for (of every declaration the call can mean), or the declared type of the
    /// property it initializes. `None` where that is not known, and for a lambda written
    /// anywhere else: its body decides then, which is not worked out.
    pub fn lambda_result(&mut self, lambda: u32) -> Option<LambdaResult> {
        let f = self.f;
        let tree = f.tree;
        let mut e = lambda;
        let mut p = tree.parent_of(e)?;
        while matches!(tree.k(p), K::Labeled | K::Parenthesized | K::Annotated) {
            e = p;
            p = tree.parent_of(p)?;
        }
        match tree.k(p) {
            K::LambdaArgument | K::ValueArgument => {
                let call = if tree.k(p) == K::LambdaArgument { tree.parent_of(p)? } else { tree.parent_of(tree.parent_of(p)?)? };
                if tree.k(call) != K::Call {
                    return None;
                }
                let arg = if tree.k(p) == K::LambdaArgument { tree.first_child(p)? } else { psi::arg_expression(f, p)? };
                self.for_all_callees(call, |cx, callee| {
                    let sig = &callee.sig;
                    match sig.kind {
                        SigKind::Fun => {}
                        SigKind::Ctor => {
                            // The constructor of an interface is the conversion of a lambda.
                            let interface = match cx.sem.class(&sig.owner)? {
                                Cls::Proj(id) => cx.sem.w.decl(id).kind == DeclKind::Interface,
                                Cls::Lib(l) => l.kind == cp::ClassKind::Interface,
                            };
                            if interface {
                                return Some(LambdaResult::SamConstructor);
                            }
                        }
                        SigKind::Prop => return None,
                    }
                    let args = cx.arguments(call, callee)?;
                    let (_, i) = args.iter().find(|(x, _)| *x == arg)?;
                    let t = subst(&sig.params.get(*i)?.ty, &callee.env);
                    cx.function_result(&t)
                })
            }
            K::Property => {
                let type_ref = psi::declared_type(f, p)?;
                if psi::initializer(f, p) != Some(e) {
                    return None;
                }
                let t = self.sem.type_of_ref(type_ref);
                self.function_result(&t)
            }
            _ => None,
        }
    }
}

/// What a lambda is typed as returning, from where it is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LambdaResult {
    /// `(…) -> Unit`, or a functional interface whose method returns nothing.
    Unit,
    /// Something else.
    Value,
    /// A suspend function type, whatever it returns.
    Suspend,
    /// The argument of a functional interface's constructor (`Runnable { … }`), which lint
    /// does not resolve as a call.
    SamConstructor,
}

fn is_function_type(fq: &str) -> bool {
    let n = fq.strip_prefix("kotlin.Function").or_else(|| fq.strip_prefix("kotlin.coroutines.SuspendFunction")).or_else(|| fq.strip_prefix("kotlin.jvm.functions.Function"));
    n.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Non-test `AndroidManifest.xml` files belonging to one Gradle module directory:
/// returns `(path, is_main_manifest)` pairs (`is_main_manifest` is true for `src/main/AndroidManifest.xml`
/// or `<dir>/AndroidManifest.xml`, where `tools:node="remove"` applies unconditionally).
pub(super) fn module_manifest_paths(root: &std::path::Path, module_dir: &str) -> Vec<(std::path::PathBuf, bool)> {
    let base = if module_dir == "." || module_dir.is_empty() { root.to_path_buf() } else { root.join(module_dir) };
    let mut out = Vec::new();
    let direct = base.join("AndroidManifest.xml");
    if direct.is_file() {
        out.push((direct, true));
    }
    let src_dir = base.join("src");
    if let Ok(entries) = std::fs::read_dir(&src_dir) {
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|e| e.file_type().ok().filter(|t| t.is_dir()).and_then(|_| e.file_name().into_string().ok()))
            .collect();
        names.sort();
        for name in names {
            if name.to_ascii_lowercase().contains("test") {
                continue;
            }
            let manifest = src_dir.join(&name).join("AndroidManifest.xml");
            if manifest.is_file() {
                out.push((manifest, name == "main"));
            }
        }
    }
    out
}

/// Compute merged manifest permissions and SDK levels for a Gradle module using `.greenlight/model`.
pub(super) fn compute_gradle_manifest(root: &std::path::Path, model: &crate::model::Model, module_dir: &str) -> Option<super::permission::GradleManifest> {
    let mains = model.main_modules_for(module_dir)?;
    if mains.is_empty() {
        return None;
    }
    let mut per_main = Vec::with_capacity(mains.len());
    for main in mains {
        per_main.push(main_manifest(root, model, main)?);
    }
    if per_main.len() == 1 {
        return per_main.into_iter().next();
    }
    Some(combine_mains(&per_main.iter().collect::<Vec<_>>()))
}

/// Each main module's merged manifest, by its directory, made once.
type MainManifests = Mutex<FxMap<Box<str>, Arc<OnceLock<Option<Arc<super::permission::GradleManifest>>>>>>;

/// `compute_gradle_manifest`, with each main module's merged manifest made once and kept in
/// `mains` (by its directory): the library modules of an app share it.
fn compute_gradle_manifest_cached(root: &std::path::Path, model: &crate::model::Model, module_dir: &str, mains_cache: &MainManifests) -> Option<Arc<super::permission::GradleManifest>> {
    let mains = model.main_modules_for(module_dir)?;
    if mains.is_empty() {
        return None;
    }
    let mut per_main: Vec<Arc<super::permission::GradleManifest>> = Vec::with_capacity(mains.len());
    for main in mains {
        // Made by the first thread to ask; the others wait for it rather than make it again.
        let cell = mains_cache.lock().unwrap().entry(main.dir.as_str().into()).or_default().clone();
        per_main.push(cell.get_or_init(|| main_manifest(root, model, main).map(Arc::new)).clone()?);
    }
    if per_main.len() == 1 {
        return per_main.into_iter().next();
    }
    Some(Arc::new(combine_mains(&per_main.iter().map(|m| &**m).collect::<Vec<_>>())))
}

/// One main module's merged manifest: its own manifests, its project dependencies' and its
/// libraries'. `None` when one cannot be read.
fn main_manifest(root: &std::path::Path, model: &crate::model::Model, main: &crate::model::Module) -> Option<super::permission::GradleManifest> {
    use super::permission::{GradleManifest, Held, ManifestPerms};
    let lib_manifests = model.module_manifests(&main.dir)?;
    let main_paths = module_manifest_paths(root, &main.dir);
    let mut main_perms: Vec<(ManifestPerms, bool)> = Vec::with_capacity(main_paths.len());
    for (path, is_main) in &main_paths {
        let src = std::fs::read(path).ok()?;
        main_perms.push((Held::read_manifest(&src), *is_main));
    }
    let mut dep_perms: Vec<ManifestPerms> = Vec::new();
    for dep in model.transitive_project_deps(main) {
        for (path, _) in module_manifest_paths(root, &dep.dir) {
            let src = std::fs::read(&path).ok()?;
            dep_perms.push(Held::read_manifest(&src));
        }
    }
    for path in lib_manifests {
        let src = std::fs::read(path).ok()?;
        dep_perms.push(Held::read_manifest(&src));
    }
    let all_main: Vec<&ManifestPerms> = main_perms.iter().map(|(p, _)| p).collect();
    let main_removals: Vec<&ManifestPerms> = main_perms.iter().filter(|(_, is_main)| *is_main).map(|(p, _)| p).collect();
    let main_owned: Vec<ManifestPerms> = main_perms.iter().map(|(p, _)| ManifestPerms {
        permissions: p.permissions.clone(),
        removed: p.removed.clone(),
        remove_all: p.remove_all,
        revocable: p.revocable.clone(),
        min_sdk: p.min_sdk,
        target_sdk: p.target_sdk,
    }).collect();
    let held = Held::merge(&main_owned, &main_removals, &dep_perms);
    let min_sdk = main.min_sdk.or_else(|| all_main.iter().find_map(|p| p.min_sdk));
    let target_sdk = main.target_sdk.or_else(|| all_main.iter().find_map(|p| p.target_sdk)).or(min_sdk);
    Some(GradleManifest { held, min_sdk, target_sdk })
}

/// What several main modules' manifests have in common, for a module each of them takes in.
fn combine_mains(per_main: &[&super::permission::GradleManifest]) -> super::permission::GradleManifest {
    use super::permission::{GradleManifest, Held};
    let helds: Vec<Held> = per_main.iter().map(|m| Held { permissions: m.held.permissions.clone(), revocable: m.held.revocable.clone() }).collect();
    let min_sdk = {
        let first = per_main[0].min_sdk;
        first.filter(|&v| per_main[1..].iter().all(|m| m.min_sdk == Some(v)))
    };
    let target_sdk = {
        let first = per_main[0].target_sdk;
        first.filter(|&v| per_main[1..].iter().all(|m| m.target_sdk == Some(v)))
    };
    GradleManifest { held: Held::union_conservative(&helds), min_sdk, target_sdk }
}

#[cfg(test)]
mod tests {
    use super::annotated_package_infos;

    #[test]
    fn package_infos_are_found_as_the_handoff_walks_the_tree() {
        let root = std::env::temp_dir().join(format!("greenlight-package-infos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        // A package named `build` in a source set is a package, and one anywhere below a `src` may be
        // (the safe side again); a module's `build/` is output.
        write("app/src/main/java/a/build/package-info.java", "@Deprecated\npackage a.build;\n");
        write("app/src/c/build/package-info.java", "@Deprecated\npackage c.build;\n");
        write("app/build/generated/g/package-info.java", "@Deprecated\npackage g;\n");
        write(".idea/h/package-info.java", "@Deprecated\npackage h;\n");
        // Outside every source set: looked at too (the safe side, see the doc comment).
        write("tools/gen/p/package-info.java", "@Deprecated\npackage p;\n");
        // No annotation: the package is known. A package that cannot be read: any may be meant.
        write("app/src/main/java/n/package-info.java", "package n;\n");
        write("app/src/main/java/u/package-info.java", "@Deprecated\n");
        let found = annotated_package_infos(&root);
        let found: Vec<(&str, &str)> = found.iter().map(|(rel, p)| (rel.as_str(), &**p)).collect();
        assert_eq!(found, [("app/src/c/build/package-info.java", "c.build"), ("app/src/main/java/a/build/package-info.java", "a.build"), ("app/src/main/java/u/package-info.java", ""), ("tools/gen/p/package-info.java", "p")]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
