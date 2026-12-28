//! Library declarations, read from the jars themselves.
//!
//! A resolver asks two things of the classpath: what a class is (its kind, type parameters,
//! supertypes and members), and which top-level Kotlin functions and properties of a package have
//! a given name. Both are answered here without a JVM and without the compiler:
//!
//! - a Java class from its class file (`classfile`, `java_sig`), with Java's types mapped to
//!   Kotlin's the way the compiler maps them;
//! - a Kotlin class from the `@kotlin.Metadata` on its class file, and top-level declarations from
//!   the metadata of the file facades the archive's `.kotlin_module` lists (`kotlin_metadata`);
//! - `kotlin.String`, `kotlin.collections.List` and the other builtins, which are no class files,
//!   from the `.kotlin_builtins` files of kotlin-stdlib.
//!
//! Opening a classpath reads each archive's central directory (`zip`) and indexes the entries by
//! a hash of their names. Nothing is inflated then. A class is read, decoded and remembered the
//! first time it is asked for; a package's facades are read on the first question about the
//! package, and each of its declarations decoded the first time its name is asked for. Lookups
//! take a shared lock on one shard of a map, so many threads can ask at once.
//!
//! Where an archive has a class more than once on the classpath, the first archive wins, as on
//! the JVM. What cannot be decoded is left out (a member, a class) or is `Ty::Unknown` (a type),
//! never guessed; `decode_everything` decodes all there is and says what failed.
//!
//! That is `Jars`. `Classpath` (`cached`) is what the rest of the program asks: it can keep the
//! answers in a file between runs (`store`), and a run that finds the file for its archives
//! opens none of them until it asks something no earlier run did.

mod annotations;
mod apidb;
pub(crate) mod classfile;
mod display;
pub(crate) mod inflate;
mod java_sig;
mod kotlin_jvm;
mod kotlin_metadata;
mod private_api;
mod protobuf;
mod cached;
pub(crate) mod sha256;
mod store;
#[cfg(test)]
mod tests;
pub(crate) mod zip;

pub(crate) use annotations::contains;
pub use annotations::{annotation_named, Ann, AnnSource, AnnValue, AnnotatedNames, ClassAnns, Const, MemberAnns, TopAnns};
pub use apidb::{ApiDb, ApiInfo, ApiVersion, ExtensionSdk};
pub use cached::{CacheHit, Classpath};
pub use private_api::{PrivateApiDb, Restriction};

/// Function names declared in `kotlin`, `kotlin.*` and `kotlinx.coroutines.*` whose return type
/// is not concrete `Unit` or `Nothing`, split into all such names and those whose return type
/// may match detekt's default `IgnoredReturnValue` `returnValueTypes` (or is a type parameter).
#[derive(Default)]
pub struct StdlibFunNames {
    pub all: crate::sem::fx::FxSet<Box<str>>,
    pub default_ret: crate::sem::fx::FxSet<Box<str>>,
}

fn is_default_return_value_type(ty: &Ty) -> bool {
    match ty {
        Ty::Class { fq, null, .. } => {
            if *null == Null::Platform {
                return false;
            }
            fq.starts_with("kotlin.Function")
                || fq.starts_with("kotlin.coroutines.SuspendFunction")
                || &**fq == "kotlin.sequences.Sequence"
                || (fq.starts_with("kotlinx.coroutines.flow.") && fq.ends_with("Flow"))
                || (fq.starts_with("java.util.stream.") && fq.ends_with("Stream"))
        }
        // A type parameter or unknown type may instantiate to a matching return type.
        Ty::Param { .. } | Ty::Unknown => true,
    }
}

fn is_non_unit_ret(ty: &Ty) -> bool {
    !matches!(ty, Ty::Class { fq, .. } if matches!(&**fq, "kotlin.Unit" | "kotlin.Nothing"))
}

use classfile::ClassFile;
use kotlin_metadata::{DeclKind, JvmSig, Part};
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Instant;
use zip::{Store, Zip};

/// The lint issues a lint check jar (a library's `lint.jar`, a project's `lintChecks` jar)
/// holds, read from its classes: the ids `Issue.create` is called with, sorted, and every string
/// constant of the shape of an issue id (whether the jar mentions an id at all). `None` when the
/// archive cannot be read.
pub fn lint_jar_ids(path: &Path) -> Option<(Vec<String>, HashSet<String>)> {
    let file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let zip = Zip::open(Store::File(file, len)).ok()?;
    let mut inflated = 0u64;
    let (mut issues, mut names) = (Vec::new(), HashSet::new());
    let classes: Vec<u32> = zip.entries().filter(|(_, n)| n.ends_with(b".class")).map(|(at, _)| at).collect();
    for at in classes {
        let Ok(bytes) = zip.read(at, &mut inflated) else { continue };
        let Ok(cf) = ClassFile::parse(&bytes) else { continue };
        let ids = cf.lint_issue_ids();
        for id in ids.issues {
            if !issues.contains(&id) {
                issues.push(id);
            }
        }
        names.extend(ids.names);
    }
    for (stem, built) in RUNTIME_ISSUE_IDS {
        if names.contains(*stem) {
            for id in *built {
                if !issues.iter().any(|i| i == id) {
                    issues.push(id.to_string());
                }
                names.insert(id.to_string());
            }
        }
    }
    issues.sort();
    Some((issues, names))
}

/// Issue ids a library's lint checks build at run time, so no class holds them whole: the
/// constant a jar does hold, and the ids it makes of it. annotation-experimental's
/// `ExperimentalDetector` creates `"UnsafeOptInUsage" + level` for the levels `Error` and
/// `Warning` (every release since 1.0).
pub const RUNTIME_ISSUE_IDS: &[(&str, &[&str])] = &[("UnsafeOptInUsage", &["UnsafeOptInUsageError", "UnsafeOptInUsageWarning"])];

/// What goes wrong reading an archive or a declaration says what, and no more.
pub(crate) type Res<T> = Result<T, &'static str>;

/// Whether a type admits `null`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Null {
    NotNull,
    Nullable,
    /// From Java without a nullability annotation (`String!`): either, as far as Kotlin knows.
    Platform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Variance {
    Inv,
    In,
    Out,
    /// `*`: only as a type argument.
    Star,
}

/// A type argument. For `Variance::Star`, `ty` is `Ty::Unknown`.
#[derive(Debug, Clone, PartialEq)]
pub struct TyArg {
    pub variance: Variance,
    pub ty: Ty,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    /// `fq` is the Kotlin name with dots, nested classes too (`kotlin.String`, `java.util.Locale`,
    /// `kotlin.collections.Map.Entry`). For an inner class of a generic class the arguments of the
    /// outer class follow its own.
    ///
    /// A function type is the class `kotlin.FunctionN` with the parameter types and then the
    /// result as arguments; `ext_fn` says the first argument is the receiver (`T.() -> Unit`). A
    /// suspend function type has `suspend_fn` and is `kotlin.coroutines.SuspendFunctionN`, again
    /// with the parameters and the result as arguments (the metadata writes it as the
    /// `FunctionN+1` taking a `Continuation` that it compiles to; it is put back). `flex_mut`
    /// marks a Java mutability-flexible collection type (`(Mutable)List<T>`, `(Mutable)Set<T>`,
    /// `(Mutable)Map<K, V>`, etc.), which remains a flexible type in Kotlin even when annotated
    /// `@NonNull`/`@Nullable`.
    Class { fq: Arc<str>, args: Vec<TyArg>, null: Null, ext_fn: bool, suspend_fn: bool, flex_mut: bool },
    /// A type parameter of the callable or of a class around it.
    Param { name: Arc<str>, null: Null },
    /// A type that could not be read, or the absent type of a `*` argument.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClassKind {
    Class,
    Interface,
    Object,
    CompanionObject,
    EnumClass,
    EnumEntry,
    AnnotationClass,
}

/// Where a class's description came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// `@kotlin.Metadata` on a class file.
    Kotlin,
    /// A class file without it.
    Java,
    /// A `.kotlin_builtins` file, or a function type's class, which exists in no file.
    Builtin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeParam {
    pub name: Box<str>,
    /// The upper bounds. For Java, a bound of `Object` is left out.
    pub bounds: Vec<Ty>,
    /// Declaration-site variance (`out E`); `Inv` for Java.
    pub variance: Variance,
}

/// Bits of `Class::flags`.
pub mod class_flags {
    pub const PUBLIC: u32 = 1;
    pub const PROTECTED: u32 = 1 << 1;
    pub const INTERNAL: u32 = 1 << 2;
    pub const PRIVATE: u32 = 1 << 3;
    /// Java's default visibility.
    pub const PACKAGE_PRIVATE: u32 = 1 << 4;
    pub const ABSTRACT: u32 = 1 << 5;
    pub const OPEN: u32 = 1 << 6;
    pub const FINAL: u32 = 1 << 7;
    pub const SEALED: u32 = 1 << 8;
    pub const DATA: u32 = 1 << 9;
    pub const INNER: u32 = 1 << 10;
    pub const VALUE: u32 = 1 << 11;
    /// A Kotlin `fun interface`. Not set for a Java interface with one abstract method.
    pub const FUN_INTERFACE: u32 = 1 << 12;
    /// `@Deprecated`, Java's or Kotlin's.
    pub const DEPRECATED: u32 = 1 << 13;
}

/// Bits of `Callable::flags`. The visibility bits are those of `class_flags`.
pub mod callable_flags {
    pub const PUBLIC: u32 = 1;
    pub const PROTECTED: u32 = 1 << 1;
    pub const INTERNAL: u32 = 1 << 2;
    pub const PRIVATE: u32 = 1 << 3;
    /// Java's default visibility.
    pub const PACKAGE_PRIVATE: u32 = 1 << 4;
    pub const ABSTRACT: u32 = 1 << 5;
    pub const OPEN: u32 = 1 << 6;
    pub const FINAL: u32 = 1 << 7;
    /// A Java static method or field.
    pub const STATIC: u32 = 1 << 8;
    pub const SUSPEND: u32 = 1 << 9;
    pub const OPERATOR: u32 = 1 << 10;
    pub const INFIX: u32 = 1 << 11;
    pub const INLINE: u32 = 1 << 12;
    /// A `var`, or a Java field that is not final.
    pub const VAR: u32 = 1 << 13;
    /// A `const val`, or a Java static final field with a constant value.
    pub const CONST: u32 = 1 << 14;
    /// `@Deprecated`, Java's or Kotlin's. For Kotlin it is read off the JVM method the
    /// declaration compiles to, so it is missing where there is none: a `const val`, a property
    /// without accessors, a builtin whose file does not keep annotations.
    pub const DEPRECATED: u32 = 1 << 15;
    pub const LATEINIT: u32 = 1 << 16;
    /// A Kotlin constructor that is not the primary one.
    pub const SECONDARY: u32 = 1 << 17;
    /// A Kotlin function with a contract (`returns() implies …`, `callsInPlace`).
    pub const CONTRACT: u32 = 1 << 18;
    /// An inline function one of whose parameters is `noinline` or `crossinline`.
    pub const INLINE_MIXED: u32 = 1 << 19;
    /// A Java member whose type or result is annotated nullable or not null by an annotation
    /// the compiler takes as it stands (not one it only warns about, nor one it does not know).
    pub const NULL_EXACT: u32 = 1 << 20;
    /// Kotlin's `@Deprecated(level = DeprecationLevel.HIDDEN)`, read off the JVM method as
    /// `DEPRECATED` is: no call sees the declaration.
    pub const HIDDEN: u32 = 1 << 21;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    pub fq: Box<str>,
    pub kind: ClassKind,
    pub origin: Origin,
    pub type_params: Vec<TypeParam>,
    pub supertypes: Vec<Ty>,
    /// What this class declares, not what it inherits. Kotlin: constructors, functions,
    /// properties. Java: fields, constructors, methods (not synthetic or bridge ones; private ones
    /// too). A Kotlin enum's `values`, `valueOf` and `entries` are not declared in its metadata.
    pub members: Vec<Callable>,
    /// Simple names of the nested classes (the companion among them).
    pub nested: Vec<Box<str>>,
    /// Simple name of the companion object.
    pub companion: Option<Box<str>>,
    /// The entries of an enum. For a Java enum they are not among `members`.
    pub enum_entries: Vec<Box<str>>,
    /// Bits of `class_flags`.
    pub flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CallableKind {
    Fun,
    Prop,
    Ctor,
    JavaField,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    /// For Java, `p0`, `p1`… unless the class file has the names (`MethodParameters`).
    pub name: Box<str>,
    /// For a `vararg` parameter, the type of one element.
    pub ty: Ty,
    pub has_default: bool,
    pub vararg: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Callable {
    /// `<init>` for a constructor.
    pub name: Box<str>,
    pub kind: CallableKind,
    /// The extension receiver.
    pub receiver: Option<Ty>,
    pub params: Vec<Param>,
    /// The result; for a property or field its type; for a constructor the class.
    pub ret: Ty,
    pub type_params: Vec<TypeParam>,
    /// Bits of `callable_flags`.
    pub flags: u32,
    /// `param_flags` bits of each parameter, in order; empty when none has any.
    pub param_flags: Vec<u8>,
}

/// Bits of `Callable::param_flags`, from a Kotlin function's metadata.
pub mod param_flags {
    /// The parameter's type is annotated `@androidx.compose.runtime.Composable`.
    pub const COMPOSABLE: u8 = 1;
    pub const NOINLINE: u8 = 1 << 1;
    pub const CROSSINLINE: u8 = 1 << 2;
}

/// A top-level Kotlin `typealias`.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeAlias {
    pub fq: Box<str>,
    pub type_params: Vec<TypeParam>,
    /// What it stands for, fully expanded; may name the alias's type parameters.
    pub expansion: Ty,
    /// The visibility bit of `class_flags`.
    pub flags: u32,
}

/// A field or method exactly as a class file has it; for checking against `javap`.
#[derive(Debug, Clone, PartialEq)]
pub struct RawMember {
    pub name: Box<str>,
    pub descriptor: Box<str>,
    pub access: u16,
    pub method: bool,
    /// Whether `Class::members` has it (it is not synthetic, a bridge or the static initializer).
    pub kept: bool,
}

/// What has been done so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// Archives whose directory was read.
    pub archives: usize,
    /// Classes decoded on request (each once).
    pub classes: u64,
    /// Packages whose facades were read.
    pub packages: u64,
    /// Bytes that came out of inflate.
    pub bytes_inflated: u64,
    /// Time spent reading and decoding classes and packages.
    pub decode_nanos: u64,
    /// Answers taken from what an earlier run kept, and how many answers that is in all.
    pub cached: u64,
    pub kept: u64,
    /// How `open_cached` resolved the on-disk index (`None` when uncached or missed).
    pub cache_hit: CacheHit,
    /// Archives hashed with SHA-256 to verify content identity during `open_cached`.
    pub hashed_archives: u64,
    /// Time spent validating and opening the on-disk cache in `open_cached`.
    pub open_nanos: u64,
}

/// What `Classpath::decode_everything` did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub archives: usize,
    /// Class files read, and their size.
    pub class_files: u64,
    pub bytes: u64,
    pub java_classes: u64,
    pub kotlin_classes: u64,
    /// File facades and multi-file parts: the classes that hold top-level declarations.
    pub facades: u64,
    /// Class files that describe nothing Kotlin code can name: synthetic classes (lambdas,
    /// `$DefaultImpls`, `$WhenMappings`) and multi-file facades (their parts are read instead).
    pub other_class_files: u64,
    pub builtin_classes: u64,
    pub module_files: u64,
    /// Members of classes and top-level declarations decoded.
    pub callables: u64,
    pub type_aliases: u64,
    /// Entries that could not be decoded.
    pub failures: u64,
    /// Types that named a type parameter not in scope (in local classes, which nothing can ask
    /// for by name); they are `Ty::Unknown`.
    pub unresolved_type_params: u64,
    /// Facades a `.kotlin_module` lists that are not in any archive.
    pub missing_facades: u64,
    /// Facades in an archive that no `.kotlin_module` lists: their declarations are not found by
    /// `callables`.
    pub unlisted_facades: u64,
    /// When checking: Kotlin functions, constructors and getters whose JVM method could be said
    /// from what was decoded, and those for which the class file has no such method.
    pub signatures_checked: u64,
    pub signature_mismatches: u64,
}

/// An entry `decode_everything` could not decode, or (`signature`) a Kotlin declaration in it
/// whose JVM method, as decoded, the class file does not have.
pub struct Failure<'a> {
    pub archive: &'a Path,
    pub entry: &'a str,
    pub error: &'a str,
    pub signature: bool,
}

/// What `Jars::index` gives.
pub(crate) struct Index {
    /// The hash of each package's directory, sorted, each once.
    pub packages: Vec<u64>,
    /// The hash of each class file's name without `.class`.
    pub classes: Vec<u64>,
    /// The names of the builtin classes, sorted.
    pub builtins: Vec<Box<str>>,
}

/// A hash of a name, for the indexes and for the file `store` keeps: changing it makes the kept
/// files unreadable, which `store::FORMAT` must then say.
fn hash(bytes: &[u8]) -> u64 {
    const K: u64 = 0x517c_c1b7_2722_0a95;
    let mut h = 0x9e37_79b9_7f4a_7c15u64 ^ bytes.len() as u64;
    let (chunks, rest) = bytes.as_chunks::<8>();
    for c in chunks {
        h = (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(K);
    }
    if !rest.is_empty() {
        let mut last = [0u8; 8];
        last[..rest.len()].copy_from_slice(rest);
        h = (h.rotate_left(5) ^ u64::from_le_bytes(last)).wrapping_mul(K);
    }
    h ^= h >> 32;
    h = h.wrapping_mul(0x9fb2_1c65_1e98_df25);
    h ^ (h >> 29)
}

/// For maps whose keys are already hashes.
#[derive(Default)]
struct Same(u64);

impl Hasher for Same {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        self.0 = hash(bytes);
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = v;
    }
}

/// For maps keyed by a name: `hash` of it.
#[derive(Default)]
struct NameHasher(u64);

impl Hasher for NameHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        self.0 = hash(bytes) ^ self.0.rotate_left(17);
    }
    fn write_u8(&mut self, _: u8) {
        // The 0xff that ends a `str`: adds nothing.
    }
}

type ByName<V> = HashMap<Box<str>, V, BuildHasherDefault<NameHasher>>;

/// The class index is split so that it can be built on several threads.
const INDEX_SHARDS: usize = 16;
/// The maps of what has been decoded are split so that lookups rarely wait on each other.
const MEMO_SHARDS: usize = 64;

/// One archive of the classpath: its directory, and what was noted of it while indexing.
struct Archive {
    path: PathBuf,
    zip: Zip,
    /// What precedes class names in the archive: `classes/` in a jmod.
    prefix: &'static [u8],
    /// The `META-INF/*.kotlin_module` entries, and what they say once read: for each package,
    /// the internal names of its facade classes.
    modules: Vec<u32>,
    module_map: OnceLock<ByName<Vec<Box<str>>>>,
    /// The `.kotlin_builtins` entries, with the package each is for.
    builtins: Vec<(Box<str>, u32)>,
    /// Per-`.class` entry summary `(zip_offset, 256-bit bloom of L...; simple names)` recorded
    /// during the first `annotated_names_batch` scan (`[0; 4]` when no annotation attributes exist,
    /// `[u64::MAX; 4]` when unreadable/malformed) so follow-up scans skip non-matching classes.
    ann_blooms: OnceLock<Box<[(u32, [u64; 4])]>>,
}

/// What reading an archive's directory found.
struct Scan {
    archive: Archive,
    /// Each class: the hash of its internal name and its directory record.
    classes: Vec<(u64, u32)>,
    /// The hash of each directory with classes in or below it.
    dirs: Vec<u64>,
    /// For an aar: its `classes.jar` entry.
    classes_jar: Option<u32>,
}

/// Archives indexed together: the jars of the classpath, or the jars inside its aars.
#[derive(Default)]
struct Layer {
    archives: Vec<Archive>,
    /// Hash of a class's internal name to `archive << 32 | directory record`. The first archive
    /// that has a class wins, as on a JVM classpath.
    classes: Vec<HashMap<u64, u64, BuildHasherDefault<Same>>>,
    /// `(hash of a package's directory, archive)`, sorted.
    packages: Vec<(u64, u32)>,
}

/// A `.kotlin_builtins` file once read: its declarations, and its classes by name.
struct Builtins {
    part: Part,
    classes: ByName<(u32, u32)>,
}

/// A `.kotlin_builtins` file of the classpath.
struct BuiltinFile {
    package: Box<str>,
    archive: usize,
    at: u32,
    data: OnceLock<Option<Arc<Builtins>>>,
}

/// The declarations of one name in a package: where they are, and what they are once decoded.
#[derive(Default)]
struct Slot {
    /// The part (an index into `PackageData::parts`) and the declaration in it.
    decls: Vec<(u32, kotlin_metadata::Decl)>,
    callables: OnceLock<Arc<[Callable]>>,
    alias: OnceLock<Option<Arc<TypeAlias>>>,
}

enum PartRef {
    Own(Box<Part>),
    Builtin(Arc<Builtins>),
}

impl PartRef {
    fn part(&self) -> &Part {
        match self {
            PartRef::Own(p) => p,
            PartRef::Builtin(b) => &b.part,
        }
    }
}

/// Per-module archive allowlist bitsets over `Jars::main` and `Jars::nested` (`.aar`) archives.
/// Builtins and `.jmod` (JDK) archives are always allowed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveMask {
    main: Arc<[u64]>,
    aar: Arc<[u64]>,
    matched: usize,
}

impl ArchiveMask {
    /// Whether at least one requested non-jmod archive matched the opened classpath.
    #[inline]
    pub fn has_matches(&self) -> bool {
        self.matched > 0
    }

    #[inline]
    fn allows_main(&self, idx: usize) -> bool {
        self.main.get(idx >> 6).is_some_and(|w| (w & (1u64 << (idx & 63))) != 0)
    }

    #[inline]
    fn allows_aar(&self, idx: usize) -> bool {
        self.aar.get(idx >> 6).is_some_and(|w| (w & (1u64 << (idx & 63))) != 0)
    }

    #[inline]
    fn allows(&self, is_aar: bool, idx: usize) -> bool {
        if is_aar { self.allows_aar(idx) } else { self.allows_main(idx) }
    }
}

/// The top-level declarations of a package, across every archive.
#[derive(Default)]
struct PackageData {
    parts: Vec<PartRef>,
    /// For each part, the class file it came from (none for builtins).
    part_names: Vec<Option<Box<str>>>,
    /// For each part, `(is_aar, archive_idx)` it came from (`None` for builtins).
    part_archives: Vec<Option<(bool, usize)>>,
    names: ByName<Slot>,
}

pub(crate) struct Jars {
    main: Layer,
    /// The aars: their `classes.jar` is read when a lookup first gets past the jars.
    aars: Vec<(PathBuf, Zip, u32)>,
    nested: OnceLock<Layer>,
    builtins: Vec<BuiltinFile>,
    classes: Vec<RwLock<ByName<Option<Arc<Class>>>>>,
    /// Per-archive decoded classes used only when a module's `ArchiveMask` excludes the global
    /// winning archive (e.g., KMP multi-target or distinct per-module library versions).
    scoped_classes: Vec<RwLock<HashMap<(bool, usize, Box<str>), Option<Arc<Class>>>>>,
    packages: Vec<RwLock<ByName<Arc<OnceLock<PackageData>>>>>,
    no_callables: Arc<[Callable]>,
    /// The `annotations.zip` files of the classpath, what each package's say, and what has been
    /// read of the classes' annotations (`annotations`).
    external: OnceLock<Vec<annotations::ExtZip>>,
    external_pkgs: RwLock<ByName<Arc<annotations::ExtPackage>>>,
    class_anns: Vec<RwLock<ByName<Option<Arc<ClassAnns>>>>>,
    /// Set by a caller that already runs on every core: a package is then read on the thread
    /// that asks for it, not on threads of its own.
    serial: std::sync::atomic::AtomicBool,
    stat_classes: AtomicU64,
    stat_packages: AtomicU64,
    stat_inflated: AtomicU64,
    stat_nanos: AtomicU64,
    /// Declarations that failed to decode on request (they are left out of the answers).
    stat_failures: AtomicU64,
}

/// Runs `f` over `items` on up to `threads` threads; the results in the order of the items.
fn parallel<T: Sync, R: Send>(items: &[T], threads: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = threads.min(items.len());
    if threads <= 1 {
        return items.iter().map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else { return done };
                        done.push((i, f(item)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    out.sort_unstable_by_key(|&(i, _)| i);
    out.into_iter().map(|(_, r)| r).collect()
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).min(8)
}

/// Reads the directory of the archive in `zip` and notes its classes, packages, module files and
/// builtins files.
fn scan(path: &Path, zip: Zip, prefix: &'static [u8]) -> Scan {
    let mut classes = Vec::new();
    let mut dirs = Vec::new();
    let mut modules = Vec::new();
    let mut builtins = Vec::new();
    let mut last_dir: Option<&[u8]> = None;
    for (at, name) in zip.entries() {
        let Some(name) = name.strip_prefix(prefix) else { continue };
        if let Some(stem) = name.strip_suffix(b".class") {
            // Not classes anyone names: module and package descriptors, and the copies for
            // other Java versions of a multi-release jar.
            if name.starts_with(b"META-INF/") || stem.ends_with(b"module-info") || stem.ends_with(b"package-info") {
                continue;
            }
            classes.push((hash(stem), at));
            let dir = &stem[..stem.iter().rposition(|&c| c == b'/').unwrap_or(0)];
            if last_dir != Some(dir) {
                last_dir = Some(dir);
                // The directory and every one above it: `a.b` is a package if `a.b.c` has classes.
                let mut d = dir;
                loop {
                    dirs.push(hash(d));
                    match d.iter().rposition(|&c| c == b'/') {
                        Some(i) => d = &d[..i],
                        None => break,
                    }
                }
            }
        } else if name.starts_with(b"META-INF/") && name.ends_with(b".kotlin_module") {
            modules.push(at);
        } else if name.ends_with(b".kotlin_builtins") {
            let dir = &name[..name.iter().rposition(|&c| c == b'/').unwrap_or(0)];
            builtins.push((String::from_utf8_lossy(dir).replace('/', ".").into(), at));
        }
    }
    dirs.sort_unstable();
    dirs.dedup();
    let archive = Archive { path: path.to_path_buf(), zip, prefix, modules, module_map: OnceLock::new(), builtins, ann_blooms: OnceLock::new() };
    Scan { archive, classes, dirs, classes_jar: None }
}

/// Opens one entry of the classpath; `None` when it is missing or not an archive.
fn open_archive(path: &PathBuf) -> Option<Scan> {
    let file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let zip = Zip::open(Store::File(file, len)).ok()?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case("aar") {
        // The classes are in a jar inside; only where it is, for now.
        let classes_jar = zip.entries().find(|(_, name)| *name == b"classes.jar").map(|(at, _)| at);
        let archive =
            Archive { path: path.clone(), zip, prefix: b"", modules: Vec::new(), module_map: OnceLock::new(), builtins: Vec::new(), ann_blooms: OnceLock::new() };
        return Some(Scan { archive, classes: Vec::new(), dirs: Vec::new(), classes_jar: Some(classes_jar?) });
    }
    let prefix: &'static [u8] = if ext.eq_ignore_ascii_case("jmod") { b"classes/" } else { b"" };
    Some(scan(path, zip, prefix))
}

impl Layer {
    /// Joins what the archives' directories hold into one index.
    fn build(scans: Vec<Scan>) -> Layer {
        let mut packages = Vec::new();
        let mut class_lists = Vec::with_capacity(scans.len());
        let mut archives = Vec::with_capacity(scans.len());
        for (i, s) in scans.into_iter().enumerate() {
            packages.extend(s.dirs.iter().map(|&d| (d, i as u32)));
            class_lists.push(s.classes);
            archives.push(s.archive);
        }
        packages.sort_unstable();
        let total: usize = class_lists.iter().map(|c| c.len()).sum();
        // Each shard is filled by one thread, which walks the archives in order: the first
        // archive to have a name keeps it.
        let shards: Vec<usize> = (0..INDEX_SHARDS).collect();
        let classes = parallel(&shards, if total < 20_000 { 1 } else { threads() }, |&shard| {
            let mut map = HashMap::with_capacity_and_hasher(total / INDEX_SHARDS * 9 / 8 + 16, Default::default());
            for (archive, list) in class_lists.iter().enumerate() {
                for &(h, at) in list {
                    if (h >> 60) as usize == shard {
                        map.entry(h).or_insert((archive as u64) << 32 | at as u64);
                    }
                }
            }
            map
        });
        Layer { archives, classes, packages }
    }

    /// The archive and directory record of the class with this internal name.
    fn find(&self, internal: &[u8]) -> Option<(usize, u32)> {
        let h = hash(internal);
        let &loc = self.classes.get((h >> 60) as usize)?.get(&h)?;
        let (archive, at) = ((loc >> 32) as usize, loc as u32);
        // Two names with one hash are possible, if unlikely: the entry must be this name.
        let a = &self.archives[archive];
        let name = a.zip.name(at).strip_prefix(a.prefix)?.strip_suffix(b".class")?;
        (name == internal).then_some((archive, at))
    }

    /// The archive and directory record of the class with this internal name, restricted to
    /// archives whose bit is set in `bits`.
    fn find_masked(&self, internal: &[u8], bits: &[u64]) -> Option<(usize, u32)> {
        if let Some((a, at)) = self.find(internal) {
            if bits.get(a >> 6).is_some_and(|w| (w & (1u64 << (a & 63))) != 0) {
                return Some((a, at));
            }
        }
        let dir = &internal[..internal.iter().rposition(|&c| c == b'/').unwrap_or(0)];
        let dir_h = hash(dir);
        for a in self.with_package(dir_h) {
            if !bits.get(a >> 6).is_some_and(|w| (w & (1u64 << (a & 63))) != 0) {
                continue;
            }
            let arch = &self.archives[a];
            for (at, name) in arch.zip.entries() {
                if let Some(stem) = name.strip_prefix(arch.prefix).and_then(|s| s.strip_suffix(b".class")) {
                    if stem == internal {
                        return Some((a, at));
                    }
                }
            }
        }
        None
    }

    /// The archives with classes in or below the package whose directory hashes to `h`.
    fn with_package(&self, h: u64) -> impl Iterator<Item = usize> + '_ {
        let from = self.packages.partition_point(|&(p, _)| p < h);
        self.packages[from..].iter().take_while(move |&&(p, _)| p == h).map(|&(_, a)| a as usize)
    }
}

/// `a.b.c` as the directory `a/b/c`.
fn slashed(dotted: &str) -> Vec<u8> {
    dotted.bytes().map(|b| if b == b'.' { b'/' } else { b }).collect()
}

/// The class of a function type, which no file declares: `kotlin.Function2<in P1, in P2, out R>`
/// with `operator fun invoke(p1: P1, p2: P2): R`; likewise `kotlin.coroutines.SuspendFunctionN`
/// and the reflection ones.
fn function_class(fq: &str) -> Option<Class> {
    let kinds = [
        ("kotlin.Function", false, false),
        ("kotlin.coroutines.SuspendFunction", true, false),
        ("kotlin.reflect.KFunction", false, true),
        ("kotlin.reflect.KSuspendFunction", true, true),
    ];
    let (digits, suspend, reflect) = kinds.iter().find_map(|&(p, s, r)| fq.strip_prefix(p).map(|d| (d, s, r)))?;
    if digits.is_empty() || digits.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit()) || (digits.len() > 1 && digits.starts_with('0')) {
        return None;
    }
    let arity: usize = digits.parse().ok()?;
    let param = |name: String| Ty::Param { name: name.into(), null: Null::NotNull };
    let class = |fq: String, args: Vec<Ty>| Ty::Class {
        fq: fq.into(),
        args: args.into_iter().map(|ty| TyArg { variance: Variance::Inv, ty }).collect(),
        null: Null::NotNull,
        ext_fn: false,
        suspend_fn: false,
        flex_mut: false,
    };
    let mut type_params: Vec<TypeParam> =
        (1..=arity).map(|i| TypeParam { name: format!("P{i}").into(), bounds: Vec::new(), variance: Variance::In }).collect();
    type_params.push(TypeParam { name: "R".into(), bounds: Vec::new(), variance: Variance::Out });
    let own_args = || type_params.iter().map(|p| param(p.name.to_string())).collect::<Vec<_>>();
    let supertypes = if reflect {
        let plain = if suspend { "kotlin.coroutines.SuspendFunction" } else { "kotlin.Function" };
        vec![class("kotlin.reflect.KFunction".into(), vec![param("R".into())]), class(format!("{plain}{arity}"), own_args())]
    } else {
        vec![class("kotlin.Function".into(), vec![param("R".into())])]
    };
    let invoke = Callable {
        name: "invoke".into(),
        kind: CallableKind::Fun,
        receiver: None,
        params: (1..=arity)
            .map(|i| Param { name: format!("p{i}").into(), ty: param(format!("P{i}")), has_default: false, vararg: false })
            .collect(),
        ret: param("R".into()),
        type_params: Vec::new(),
        flags: callable_flags::PUBLIC
            | callable_flags::ABSTRACT
            | callable_flags::OPERATOR
            | if suspend { callable_flags::SUSPEND } else { 0 },
        param_flags: Vec::new(),
    };
    Some(Class {
        fq: fq.into(),
        kind: ClassKind::Interface,
        origin: Origin::Builtin,
        type_params,
        supertypes,
        members: if reflect { Vec::new() } else { vec![invoke] },
        nested: Vec::new(),
        companion: None,
        enum_entries: Vec::new(),
        flags: class_flags::PUBLIC | class_flags::ABSTRACT,
    })
}

/// What a class file turned out to be.
enum Decoded {
    Class(Class),
    /// A file facade or multi-file part: top-level declarations.
    Facade(Part),
    /// A synthetic class or a multi-file facade: nothing to say.
    Other,
}

impl Jars {
    /// Opens a classpath: `.jar`, `.aar` (the `classes.jar` inside it) and `.jmod` files (the
    /// classes under `classes/`). An entry that is missing or unreadable is skipped. Only each
    /// archive's central directory is read.
    pub fn open(entries: &[PathBuf]) -> Jars {
        let scans = parallel(entries, threads(), open_archive);
        let mut jars = Vec::new();
        let mut aars = Vec::new();
        for s in scans.into_iter().flatten() {
            match s.classes_jar {
                Some(at) => aars.push((s.archive.path, s.archive.zip, at)),
                None => jars.push(s),
            }
        }
        let main = Layer::build(jars);
        // The first builtins file for a package is the one used.
        let mut builtins: Vec<BuiltinFile> = Vec::new();
        for (i, a) in main.archives.iter().enumerate() {
            for (package, at) in &a.builtins {
                if !builtins.iter().any(|b| b.package == *package) {
                    builtins.push(BuiltinFile { package: package.clone(), archive: i, at: *at, data: OnceLock::new() });
                }
            }
        }
        Jars {
            main,
            aars,
            nested: OnceLock::new(),
            builtins,
            classes: (0..MEMO_SHARDS).map(|_| RwLock::default()).collect(),
            scoped_classes: (0..MEMO_SHARDS).map(|_| RwLock::default()).collect(),
            packages: (0..MEMO_SHARDS).map(|_| RwLock::default()).collect(),
            no_callables: Arc::from(Vec::new()),
            external: OnceLock::new(),
            external_pkgs: RwLock::default(),
            class_anns: (0..MEMO_SHARDS).map(|_| RwLock::default()).collect(),
            serial: std::sync::atomic::AtomicBool::new(false),
            stat_classes: AtomicU64::new(0),
            stat_packages: AtomicU64::new(0),
            stat_inflated: AtomicU64::new(0),
            stat_nanos: AtomicU64::new(0),
            stat_failures: AtomicU64::new(0),
        }
    }

    /// The jars inside the aars, read and indexed the first time they are needed.
    fn nested(&self) -> Option<&Layer> {
        if self.aars.is_empty() {
            return None;
        }
        Some(self.nested.get_or_init(|| {
            let scans = parallel(&self.aars, threads(), |(path, zip, at)| {
                let mut inflated = 0;
                let jar = zip.read(*at, &mut inflated).ok()?;
                self.stat_inflated.fetch_add(inflated, Ordering::Relaxed);
                Some(scan(path, Zip::open(Store::Mem(jar)).ok()?, b""))
            });
            Layer::build(scans.into_iter().flatten().collect())
        }))
    }

    /// The layers in the order they are asked; the second is opened by asking for it.
    fn layers(&self) -> impl Iterator<Item = &Layer> {
        std::iter::once(&self.main).chain(std::iter::once_with(|| self.nested()).flatten())
    }

    /// Build an `ArchiveMask` matching `paths` (exact or canonical path match). JDK `.jmod`
    /// archives are always included in the mask.
    pub fn mask_for(&self, paths: &[PathBuf]) -> ArchiveMask {
        let mut allowed: HashSet<PathBuf> = HashSet::with_capacity(paths.len() * 2);
        for p in paths {
            allowed.insert(p.clone());
            if let Ok(c) = std::fs::canonicalize(p) {
                allowed.insert(c);
            }
        }
        let matches = |p: &PathBuf| {
            allowed.contains(p)
                || std::fs::canonicalize(p).ok().is_some_and(|c| allowed.contains(&c))
        };
        let mut main = vec![0u64; self.main.archives.len().div_ceil(64).max(1)];
        let mut matched = 0usize;
        for (i, a) in self.main.archives.iter().enumerate() {
            let is_jmod = a.path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("jmod"));
            if is_jmod {
                main[i >> 6] |= 1u64 << (i & 63);
            } else if matches(&a.path) {
                main[i >> 6] |= 1u64 << (i & 63);
                matched += 1;
            }
        }
        let mut aar = vec![0u64; self.aars.len().div_ceil(64).max(1)];
        for (i, (p, _, _)) in self.aars.iter().enumerate() {
            if matches(p) {
                aar[i >> 6] |= 1u64 << (i & 63);
                matched += 1;
            }
        }
        ArchiveMask { main: Arc::from(main), aar: Arc::from(aar), matched }
    }

    /// The archive and directory record of the class with this internal name.
    fn find(&self, internal: &[u8]) -> Option<(&Archive, u32)> {
        self.layers().find_map(|l| l.find(internal).map(|(a, at)| (&l.archives[a], at)))
    }

    /// Like `find`, also returning `(is_aar, archive_index)` for archive-mask checks.
    fn find_loc(&self, internal: &[u8]) -> Option<(bool, usize, u32)> {
        if let Some((a, at)) = self.main.find(internal) {
            return Some((false, a, at));
        }
        self.nested()?.find(internal).map(|(a, at)| (true, a, at))
    }

    /// Like `find_loc`, restricted to archives allowed by `mask`.
    fn find_loc_masked(&self, internal: &[u8], mask: &ArchiveMask) -> Option<(bool, usize, u32)> {
        if let Some((a, at)) = self.main.find_masked(internal, &mask.main) {
            return Some((false, a, at));
        }
        if mask.aar.iter().any(|&w| w != 0) {
            if let Some(nested) = self.nested() {
                if let Some((a, at)) = nested.find_masked(internal, &mask.aar) {
                    return Some((true, a, at));
                }
            }
        }
        None
    }

    fn archive_at(&self, is_aar: bool, idx: usize) -> Option<&Archive> {
        if is_aar {
            self.nested()?.archives.get(idx)
        } else {
            self.main.archives.get(idx)
        }
    }

    fn read(&self, archive: &Archive, at: u32) -> Res<Vec<u8>> {
        let mut inflated = 0;
        let bytes = archive.zip.read(at, &mut inflated);
        self.stat_inflated.fetch_add(inflated, Ordering::Relaxed);
        bytes
    }

    fn read_into<'a>(&self, archive: &Archive, at: u32, scratch: &'a mut zip::ZipScratch) -> Res<&'a [u8]> {
        let mut inflated = 0;
        let bytes = archive.zip.read_into(at, scratch, &mut inflated);
        self.stat_inflated.fetch_add(inflated, Ordering::Relaxed);
        bytes
    }

    fn read_until_slice<'a, F: FnMut(&[u8]) -> usize>(
        &self,
        archive: &Archive,
        at: u32,
        whole: &'a [u8],
        scratch: &'a mut zip::ZipScratch,
        first_check: usize,
        on_progress: F,
    ) -> Res<(&'a [u8], bool)> {
        let mut inflated = 0;
        let res = archive.zip.read_until_from_slice(at, whole, scratch, &mut inflated, first_check, on_progress);
        self.stat_inflated.fetch_add(inflated, Ordering::Relaxed);
        res
    }

    fn read_until<'a, F: FnMut(&[u8]) -> usize>(
        &self,
        archive: &Archive,
        at: u32,
        scratch: &'a mut zip::ZipScratch,
        first_check: usize,
        on_progress: F,
    ) -> Res<(&'a [u8], bool)> {
        let mut inflated = 0;
        let res = archive.zip.read_until(at, scratch, &mut inflated, first_check, on_progress);
        self.stat_inflated.fetch_add(inflated, Ordering::Relaxed);
        res
    }

    /// Decodes the bytes of a class file.
    fn decode(&self, bytes: &[u8]) -> Res<Decoded> {
        self.decode_checking(bytes, false).map(|(decoded, _, _)| decoded)
    }

    /// The same, with how many types named a type parameter that is not in scope and, if `jvm`,
    /// the JVM method of each member of a Kotlin class.
    fn decode_checking(&self, bytes: &[u8], jvm: bool) -> Res<(Decoded, u32, Vec<Option<JvmSig>>)> {
        let file = ClassFile::parse(bytes)?;
        let attrs = file.class_attrs()?;
        // What Kotlin deprecates is marked on the methods, not in the metadata.
        let deprecated = |file: &ClassFile| -> Res<Vec<((String, String), bool)>> {
            let methods = file.deprecated_methods()?;
            Ok(methods.iter().map(|(n, d, hidden)| ((classfile::mutf8(n).into_owned(), kotlin_jvm::normalized(&classfile::mutf8(d))), *hidden)).collect())
        };
        match &attrs.meta {
            Some(meta) => match meta.kind {
                1 => {
                    let deprecated = deprecated(&file)?;
                    let mut d = kotlin_metadata::decode_class(&meta.d1, &meta.d2, &|fq| self.class(fq), jvm || !deprecated.is_empty())?;
                    kotlin_metadata::mark_deprecated(&mut d.class.members, &d.jvm, &deprecated);
                    if attrs.deprecated {
                        d.class.flags |= class_flags::DEPRECATED;
                    }
                    Ok((Decoded::Class(d.class), d.unresolved, d.jvm))
                }
                2 | 5 => {
                    let mut part = Part::from_metadata(&meta.d1, &meta.d2)?;
                    part.deprecated = deprecated(&file)?;
                    Ok((Decoded::Facade(part), 0, Vec::new()))
                }
                _ => Ok((Decoded::Other, 0, Vec::new())),
            },
            None => Ok((Decoded::Class(file.java_class(&attrs, &|name| self.find(name).is_some())?), 0, Vec::new())),
        }
    }

    /// A `.kotlin_builtins` file's contents, read once.
    fn builtin_data<'a>(&self, file: &'a BuiltinFile) -> Option<&'a Arc<Builtins>> {
        file.data
            .get_or_init(|| {
                let archive = &self.main.archives[file.archive];
                let part = Part::from_builtins(self.read(archive, file.at).ok()?).ok()?;
                let classes = part.classes.iter().map(|(fq, range)| (fq.clone(), *range)).collect();
                Some(Arc::new(Builtins { part, classes }))
            })
            .as_ref()
    }

    /// The builtin class `fq`, if a builtins file of one of the packages it could be in has it.
    fn builtin_class(&self, fq: &str) -> Option<Class> {
        for file in &self.builtins {
            if !fq.strip_prefix(&*file.package).is_some_and(|rest| rest.starts_with('.')) {
                continue;
            }
            let data = self.builtin_data(file)?;
            if let Some(&range) = data.classes.get(fq) {
                return data.part.class(range, &|outer| self.class(outer)).ok().map(|d| d.class);
            }
        }
        None
    }

    fn load_class(&self, fq: &str) -> Option<Class> {
        if let Some(c) = self.builtin_class(fq).or_else(|| function_class(fq)) {
            return Some(c);
        }
        // `a.b.C.D` may be the class `a/b/C/D`, or `D` nested in `a/b/C`, or `C.D` in `a/b`...
        let mut name = slashed(fq);
        loop {
            if let Some((archive, at)) = self.find(&name) {
                let bytes = self.read(archive, at).ok()?;
                return match self.decode(&bytes) {
                    Ok(Decoded::Class(c)) => Some(c),
                    Ok(_) => None,
                    Err(_) => {
                        self.stat_failures.fetch_add(1, Ordering::Relaxed);
                        None
                    }
                };
            }
            let last = name.iter().rposition(|&b| b == b'/')?;
            name[last] = b'$';
        }
    }

    /// A class by its Kotlin name with dots, nested classes too: `kotlin.String`,
    /// `java.util.Map.Entry`, `kotlin.collections.List`, `kotlin.String.Companion`. `None` for a
    /// name that is no class, and for the classes Kotlin code cannot name (file facades such as
    /// `kotlin.text.StringsKt`, synthetic classes).
    pub fn class(&self, fq: &str) -> Option<Arc<Class>> {
        let shard = &self.classes[(hash(fq.as_bytes()) >> 58) as usize % MEMO_SHARDS];
        if let Some(known) = shard.read().unwrap_or_else(|e| e.into_inner()).get(fq) {
            return known.clone();
        }
        let start = Instant::now();
        let class = self.load_class(fq).map(Arc::new);
        if class.is_some() {
            self.stat_classes.fetch_add(1, Ordering::Relaxed);
        }
        self.stat_nanos.fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
        // Two threads may have decoded it at once: the first to store it is the one kept.
        shard.write().unwrap_or_else(|e| e.into_inner()).entry(fq.into()).or_insert(class).clone()
    }

    /// Like `class`, restricted to archives in `mask` (builtins and `.jmod`s are always visible).
    /// Returns `Ok(true)` when the global `class(fq)` winner is valid for `mask`, or `Ok(false)`
    /// with a scoped lookup result when another archive wins or the class is absent from `mask`.
    pub fn class_in(&self, fq: &str, mask: &ArchiveMask) -> Option<Arc<Class>> {
        if self.builtin_class(fq).is_some() || function_class(fq).is_some() {
            return self.class(fq);
        }
        let mut name = slashed(fq);
        loop {
            if let Some((is_aar, idx, at)) = self.find_loc(&name) {
                if mask.allows(is_aar, idx) {
                    return self.class(fq);
                }
                // Global winner is in another module's archive: check allowed archives only.
                if let Some((m_aar, m_idx, m_at)) = self.find_loc_masked(&name, mask) {
                    let key = (m_aar, m_idx, Box::<str>::from(fq));
                    let shard = &self.scoped_classes[(hash(fq.as_bytes()) >> 58) as usize % MEMO_SHARDS];
                    if let Some(hit) = shard.read().unwrap_or_else(|e| e.into_inner()).get(&key) {
                        return hit.clone();
                    }
                    let cls = self
                        .archive_at(m_aar, m_idx)
                        .and_then(|arch| self.read(arch, m_at).ok())
                        .and_then(|bytes| match self.decode(&bytes) {
                            Ok(Decoded::Class(c)) => Some(Arc::new(c)),
                            _ => None,
                        });
                    return shard.write().unwrap_or_else(|e| e.into_inner()).entry(key).or_insert(cls).clone();
                }
                let _ = at;
                return None;
            }
            let last = name.iter().rposition(|&b| b == b'/')?;
            name[last] = b'$';
        }
    }

    /// Whether the global `class(fq)` winner is allowed by `mask` (so cached callers can reuse
    /// their disk/memory cache directly).
    pub fn class_winner_allowed(&self, fq: &str, mask: &ArchiveMask) -> bool {
        if self.builtin_class(fq).is_some() || function_class(fq).is_some() {
            return true;
        }
        let mut name = slashed(fq);
        loop {
            if let Some((is_aar, idx, _)) = self.find_loc(&name) {
                return mask.allows(is_aar, idx);
            }
            let Some(last) = name.iter().rposition(|&b| b == b'/') else {
                return true;
            };
            name[last] = b'$';
        }
    }

    /// What an archive's `.kotlin_module` files say: for each package, its facade classes.
    fn module_map<'a>(&self, archive: &'a Archive) -> &'a ByName<Vec<Box<str>>> {
        archive.module_map.get_or_init(|| {
            let mut map = ByName::default();
            for &at in &archive.modules {
                let Ok(packages) = self.read(archive, at).and_then(|bytes| kotlin_metadata::parse_module(&bytes)) else {
                    self.stat_failures.fetch_add(1, Ordering::Relaxed);
                    continue;
                };
                for (package, facades) in packages {
                    map.entry(package).or_insert_with(Vec::new).extend(facades);
                }
            }
            map
        })
    }

    /// Reads the facades of `package` in every archive and notes their declarations by name.
    fn load_package(&self, package: &str) -> PackageData {
        let mut data = PackageData::default();
        let dir = hash(&slashed(package));
        // The facade classes the archives with this package list for it, each once.
        let mut facades: Vec<&str> = Vec::new();
        let mut seen = HashSet::new();
        for layer in self.layers() {
            for a in layer.with_package(dir) {
                if let Some(names) = self.module_map(&layer.archives[a]).get(package) {
                    facades.extend(names.iter().map(|n| &**n).filter(|n| seen.insert(*n)));
                }
            }
        }
        let parts = parallel(&facades, if facades.len() < 4 || self.serial.load(Ordering::Relaxed) { 1 } else { threads() }, |name| {
            let (is_aar, idx, at) = self.find_loc(name.as_bytes())?;
            let archive = self.archive_at(is_aar, idx)?;
            match self.read(archive, at).and_then(|bytes| self.decode(&bytes)) {
                Ok(Decoded::Facade(part)) => Some((part, *name, (is_aar, idx))),
                Ok(_) => None,
                Err(_) => {
                    self.stat_failures.fetch_add(1, Ordering::Relaxed);
                    None
                }
            }
        });
        for (part, name, loc) in parts.into_iter().flatten() {
            data.parts.push(PartRef::Own(Box::new(part)));
            data.part_names.push(Some(name.into()));
            data.part_archives.push(Some(loc));
        }
        // Builtins declare a few top-level functions too (`arrayOf`).
        for file in self.builtins.iter().filter(|f| &*f.package == package) {
            if let Some(b) = self.builtin_data(file) {
                data.parts.push(PartRef::Builtin(b.clone()));
                data.part_names.push(None);
                data.part_archives.push(None);
            }
        }
        for (i, part) in data.parts.iter().enumerate() {
            match part.part().decls() {
                Ok(decls) => {
                    for d in decls {
                        data.names.entry(d.name.clone()).or_default().decls.push((i as u32, d));
                    }
                }
                Err(_) => drop(self.stat_failures.fetch_add(1, Ordering::Relaxed)),
            }
        }
        data
    }

    /// Tells the reader that its caller runs on every core already (or no longer does): what a
    /// lookup has to read is then read on the calling thread alone.
    pub fn set_serial(&self, on: bool) {
        self.serial.store(on, Ordering::Relaxed);
    }

    /// The top-level declarations of `package`, read on the first call for it.
    fn package(&self, package: &str) -> Arc<OnceLock<PackageData>> {
        let shard = &self.packages[(hash(package.as_bytes()) >> 58) as usize % MEMO_SHARDS];
        let known = shard.read().unwrap_or_else(|e| e.into_inner()).get(package).cloned();
        let cell = known.unwrap_or_else(|| shard.write().unwrap_or_else(|e| e.into_inner()).entry(package.into()).or_default().clone());
        // Outside the map's lock: another thread asking for the same package waits here, one
        // asking for another does not.
        cell.get_or_init(|| {
            let start = Instant::now();
            let data = self.load_package(package);
            self.stat_packages.fetch_add(1, Ordering::Relaxed);
            self.stat_nanos.fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
            data
        });
        cell
    }

    /// The top-level Kotlin functions and properties named `name` that `package` declares, in
    /// every archive: `("kotlin.text", "format")` is the four `format` overloads.
    pub fn callables(&self, package: &str, name: &str) -> Arc<[Callable]> {
        if !self.has_package(package) {
            return self.no_callables.clone();
        }
        let cell = self.package(package);
        let Some(data) = cell.get() else { return self.no_callables.clone() };
        let Some(slot) = data.names.get(name) else { return self.no_callables.clone() };
        slot.callables
            .get_or_init(|| {
                let start = Instant::now();
                let mut out = Vec::with_capacity(slot.decls.len());
                for (part, decl) in slot.decls.iter().filter(|(_, d)| d.kind != DeclKind::Alias) {
                    match data.parts[*part as usize].part().callable(decl) {
                        Ok(c) => out.push(c),
                        Err(_) => drop(self.stat_failures.fetch_add(1, Ordering::Relaxed)),
                    }
                }
                self.stat_nanos.fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
                Arc::from(out)
            })
            .clone()
    }

    /// Like `callables`, restricted to facade parts whose archive is allowed by `mask` (builtins
    /// are always included).
    pub fn callables_in(&self, package: &str, name: &str, mask: &ArchiveMask) -> Arc<[Callable]> {
        if !self.has_package(package) {
            return self.no_callables.clone();
        }
        let cell = self.package(package);
        let Some(data) = cell.get() else { return self.no_callables.clone() };
        let Some(slot) = data.names.get(name) else { return self.no_callables.clone() };
        let mut out = Vec::new();
        for (part, decl) in slot.decls.iter().filter(|(_, d)| d.kind != DeclKind::Alias) {
            let allowed = match data.part_archives.get(*part as usize).copied().flatten() {
                None => true,
                Some((is_aar, idx)) => mask.allows(is_aar, idx),
            };
            if !allowed {
                continue;
            }
            if let Ok(c) = data.parts[*part as usize].part().callable(decl) {
                out.push(c);
            }
        }
        if out.is_empty() { self.no_callables.clone() } else { Arc::from(out) }
    }

    /// Whether any archive has classes or Kotlin top-level declarations in `package`, or in a
    /// package below it.
    pub fn has_package(&self, package: &str) -> bool {
        let dir = hash(&slashed(package));
        self.layers().any(|l| l.with_package(dir).next().is_some()) || self.builtins.iter().any(|b| &*b.package == package)
    }

    /// Whether `package` declares a classifier named `simple`: a class, interface or object, or
    /// a type alias. A file facade (`StringsKt`) counts too: telling it from a class would mean
    /// reading it.
    pub fn has_classifier(&self, package: &str, simple: &str) -> bool {
        let fq = if package.is_empty() { simple.to_string() } else { format!("{package}.{simple}") };
        for file in self.builtins.iter().filter(|f| &*f.package == package) {
            if self.builtin_data(file).is_some_and(|b| b.classes.contains_key(&*fq)) {
                return true;
            }
        }
        if self.find(&slashed(&fq)).is_some() || function_class(&fq).is_some() {
            return true;
        }
        self.typealias_decl(&fq).is_some()
    }

    /// The simple names `package` declares at its top level: its Kotlin functions, properties
    /// and type aliases, and its classes (a file facade counts as one, as for `has_classifier`).
    /// Sorted, each once. For a caller that asks about many names and wants to drop most of them
    /// without a lookup each.
    pub fn names_in(&self, package: &str) -> Vec<Box<str>> {
        let mut out: Vec<Box<str>> = Vec::new();
        if !self.has_package(package) {
            return out;
        }
        if let Some(data) = self.package(package).get() {
            out.extend(data.names.keys().cloned());
        }
        for file in self.builtins.iter().filter(|f| &*f.package == package) {
            if let Some(b) = self.builtin_data(file) {
                for fq in b.classes.keys() {
                    let simple = if package.is_empty() { Some(&**fq) } else { fq.strip_prefix(package).and_then(|s| s.strip_prefix('.')) };
                    if let Some(first) = simple.and_then(|s| s.split('.').next()) {
                        out.push(first.into());
                    }
                }
            }
        }
        let dir = slashed(package);
        let h = hash(&dir);
        for layer in self.layers() {
            for a in layer.with_package(h) {
                let a = &layer.archives[a];
                for (_, name) in a.zip.entries() {
                    let Some(rest) = name.strip_prefix(a.prefix).and_then(|n| n.strip_prefix(&dir[..])) else { continue };
                    let rest = if dir.is_empty() { Some(rest) } else { rest.strip_prefix(b"/") };
                    let Some(stem) = rest.and_then(|n| n.strip_suffix(b".class")) else { continue };
                    if stem.contains(&b'/') {
                        continue;
                    }
                    let top = stem.split(|&b| b == b'$').next().unwrap_or(stem);
                    if let Ok(top) = std::str::from_utf8(top) {
                        out.push(top.into());
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// A top-level Kotlin type alias, with its type parameters.
    pub fn typealias_decl(&self, fq: &str) -> Option<Arc<TypeAlias>> {
        let (package, name) = fq.rsplit_once('.').unwrap_or(("", fq));
        if !self.has_package(package) {
            return None;
        }
        let cell = self.package(package);
        let data = cell.get()?;
        let slot = data.names.get(name)?;
        slot.alias
            .get_or_init(|| {
                let (part, decl) = slot.decls.iter().find(|(_, d)| d.kind == DeclKind::Alias)?;
                match data.parts[*part as usize].part().alias(decl, package) {
                    Ok(alias) => Some(Arc::new(alias)),
                    Err(_) => {
                        self.stat_failures.fetch_add(1, Ordering::Relaxed);
                        None
                    }
                }
            })
            .clone()
    }

    /// A top-level Kotlin type alias: what it stands for (`kotlin.collections.ArrayList` is
    /// `java.util.ArrayList<E>`). `typealias_decl` has its type parameters too.
    #[cfg(test)]
    pub fn typealias(&self, fq: &str) -> Option<Ty> {
        self.typealias_decl(fq).map(|a| a.expansion.clone())
    }

    pub fn stats(&self) -> Stats {
        Stats {
            archives: self.main.archives.len() + self.aars.len(),
            classes: self.stat_classes.load(Ordering::Relaxed),
            packages: self.stat_packages.load(Ordering::Relaxed),
            bytes_inflated: self.stat_inflated.load(Ordering::Relaxed),
            decode_nanos: self.stat_nanos.load(Ordering::Relaxed),
            cached: 0,
            kept: 0,
            cache_hit: CacheHit::Miss,
            hashed_archives: 0,
            open_nanos: 0,
        }
    }

    /// The names `package` declares in Kotlin at its top level, each with whether it is a
    /// function or property (`NAME_CALLABLE`) and whether a type alias (`NAME_ALIAS`).
    pub(crate) fn package_names(&self, package: &str) -> Vec<(Box<str>, u8)> {
        if !self.has_package(package) {
            return Vec::new();
        }
        let cell = self.package(package);
        let Some(data) = cell.get() else { return Vec::new() };
        let bits = |slot: &Slot| slot.decls.iter().fold(0, |b, (_, d)| b | if d.kind == DeclKind::Alias { cached::NAME_ALIAS } else { cached::NAME_CALLABLE });
        data.names.iter().map(|(name, slot)| (name.clone(), bits(slot))).collect()
    }

    /// Every name there is, as hashes: what answers "is there such a package" and "may there be
    /// such a class" without the archives. Reads the jars inside the aars and the builtins.
    pub(crate) fn index(&self) -> Index {
        let mut packages: Vec<u64> = self.layers().flat_map(|l| l.packages.iter().map(|&(h, _)| h)).collect();
        packages.extend(self.builtins.iter().map(|b| hash(&slashed(&b.package))));
        packages.sort_unstable();
        packages.dedup();
        let classes = self.layers().flat_map(|l| l.classes.iter().flat_map(|m| m.keys().copied())).collect();
        let mut builtins: Vec<Box<str>> = Vec::new();
        for file in &self.builtins {
            if let Some(data) = self.builtin_data(file) {
                builtins.extend(data.classes.keys().cloned());
            }
        }
        builtins.sort_unstable();
        builtins.dedup();
        Index { packages, classes, builtins }
    }

    /// How many declarations asked for so far could not be decoded (and were left out).
    pub fn failures(&self) -> u64 {
        self.stat_failures.load(Ordering::Relaxed)
    }

    /// The fields and methods of the Java class `fq` as its class file has them; for checking
    /// `class` against `javap`.
    pub fn raw_members(&self, fq: &str) -> Option<Vec<RawMember>> {
        let mut name = slashed(fq);
        loop {
            if let Some((archive, at)) = self.find(&name) {
                let bytes = self.read(archive, at).ok()?;
                return ClassFile::parse(&bytes).and_then(|f| f.raw_members()).ok();
            }
            let last = name.iter().rposition(|&b| b == b'/')?;
            name[last] = b'$';
        }
    }

    /// Whether an archive has a class file `class` would look at for `fq` (`a/b/C/D`, `a/b/C$D`,
    /// …), or `fq` is a builtin or function class: whatever the file holds, a file facade or a
    /// synthetic class too, which `class` does not answer for. What lint's `findClass` finds.
    pub fn has_class_file(&self, fq: &str) -> bool {
        if function_class(fq).is_some() || self.builtin_class(fq).is_some() {
            return true;
        }
        let mut name = slashed(fq);
        loop {
            if self.find(&name).is_some() {
                return true;
            }
            match name.iter().rposition(|&b| b == b'/') {
                Some(last) => name[last] = b'$',
                None => return false,
            }
        }
    }

    /// Every class file `class` may find (not the ones an earlier archive shadows), as the
    /// archive and the class's name with dots; for sampling. Reads no class; a nested class is
    /// named with `$` as its file is (`java.util.Map$Entry`), which `class` accepts too.
    pub fn class_file_names(&self) -> Vec<(PathBuf, String)> {
        let mut out = Vec::new();
        for layer in self.layers() {
            for a in &layer.archives {
                for (at, name) in a.zip.entries() {
                    let stem = name.strip_prefix(a.prefix).and_then(|n| n.strip_suffix(b".class"));
                    let first = |s: &&[u8]| self.find(s).is_some_and(|(first, first_at)| std::ptr::eq(first, a) && first_at == at);
                    if let Some(stem) = stem.filter(first) {
                        out.push((a.path.clone(), String::from_utf8_lossy(stem).replace('/', ".")));
                    }
                }
            }
        }
        out
    }

    /// Decodes every class file, facade, builtins file and module file of every archive, shadowed
    /// ones too, on `threads` threads. `check` also compares each entry with the checksum its
    /// archive states, and each Kotlin function with the methods of its class file (see `check`).
    /// What cannot be decoded, or does not match, goes to `failed`.
    pub fn decode_everything(&self, threads: usize, check: bool, failed: &(dyn Fn(&Failure) + Sync)) -> Totals {
        // Every entry to decode, as (layer, archive, directory record).
        let layers: Vec<&Layer> = self.layers().collect();
        let mut work = Vec::new();
        for (l, layer) in layers.iter().enumerate() {
            for (a, archive) in layer.archives.iter().enumerate() {
                work.extend(archive.zip.entries().map(|(at, _)| (l, a, at)));
            }
        }
        let chunks: Vec<&[(usize, usize, u32)]> = work.chunks(64).collect();
        let listed = RwLock::new(HashSet::new());
        let facades = RwLock::new(Vec::new());
        let parts = parallel(&chunks, threads.max(1), |chunk| {
            let mut t = Totals::default();
            for &(l, a, at) in *chunk {
                let archive = &layers[l].archives[a];
                let full_name = archive.zip.name(at);
                let Some(name) = full_name.strip_prefix(archive.prefix) else { continue };
                let is_class = name.ends_with(b".class") && !name.starts_with(b"META-INF/") && !name.ends_with(b"-info.class");
                let is_module = name.starts_with(b"META-INF/") && name.ends_with(b".kotlin_module");
                let is_builtins = name.ends_with(b".kotlin_builtins");
                if !(is_class || is_module || is_builtins) {
                    continue;
                }
                let report = |error: &str, signature: bool| {
                    failed(&Failure { archive: &archive.path, entry: &String::from_utf8_lossy(full_name), error, signature })
                };
                let outcome = self.read(archive, at).and_then(|bytes| {
                    if check && zip::crc32(&bytes) != archive.zip.entry(at).crc {
                        return Err("zip: checksum mismatch");
                    }
                    if is_module {
                        let packages = kotlin_metadata::parse_module(&bytes)?;
                        t.module_files += 1;
                        listed.write().unwrap_or_else(|e| e.into_inner()).extend(packages.into_iter().flat_map(|(_, names)| names));
                        return Ok(());
                    }
                    if is_builtins {
                        let part = Part::from_builtins(bytes)?;
                        self.decode_part(&part, None, &mut t, &report)?;
                        for (_, range) in &part.classes {
                            let d = part.class(*range, &|fq| self.class(fq))?;
                            t.builtin_classes += 1;
                            t.callables += d.class.members.len() as u64;
                            t.unresolved_type_params += d.unresolved as u64;
                        }
                        return Ok(());
                    }
                    t.class_files += 1;
                    t.bytes += bytes.len() as u64;
                    let (decoded, unresolved, jvm) = self.decode_checking(&bytes, check)?;
                    // The methods the class file has, as `name descriptor`, to check against.
                    let methods = |wanted: bool| -> Res<HashSet<String>> {
                        if !wanted {
                            return Ok(HashSet::new());
                        }
                        let raw = ClassFile::parse(&bytes)?.raw_members()?;
                        Ok(raw.iter().filter(|m| m.method).map(|m| format!("{} {}", m.name, kotlin_jvm::normalized(&m.descriptor))).collect())
                    };
                    match decoded {
                        Decoded::Class(c) => {
                            *(if c.origin == Origin::Java { &mut t.java_classes } else { &mut t.kotlin_classes }) += 1;
                            t.callables += c.members.len() as u64;
                            t.unresolved_type_params += unresolved as u64;
                            // An annotation class has a constructor in Kotlin and none on the JVM.
                            let methods = methods(check && !jvm.is_empty())?;
                            for (member, sig) in c.members.iter().zip(&jvm) {
                                let annotation = c.kind == ClassKind::AnnotationClass && member.kind == CallableKind::Ctor;
                                if let Some(sig) = sig.as_ref().filter(|_| check && !annotation) {
                                    check_signature(member, sig, &methods, &mut t, &report);
                                }
                            }
                        }
                        Decoded::Facade(part) => {
                            t.facades += 1;
                            facades.write().unwrap_or_else(|e| e.into_inner()).push(String::from_utf8_lossy(&name[..name.len() - 6]).into_owned());
                            self.decode_part(&part, Some(&methods(check)?), &mut t, &report)?;
                        }
                        Decoded::Other => t.other_class_files += 1,
                    }
                    Ok(())
                });
                if let Err(e) = outcome {
                    t.failures += 1;
                    report(e, false);
                }
            }
            t
        });
        let mut total = Totals { archives: layers.iter().map(|l| l.archives.len()).sum(), ..Totals::default() };
        for t in parts {
            total.class_files += t.class_files;
            total.bytes += t.bytes;
            total.java_classes += t.java_classes;
            total.kotlin_classes += t.kotlin_classes;
            total.facades += t.facades;
            total.other_class_files += t.other_class_files;
            total.builtin_classes += t.builtin_classes;
            total.module_files += t.module_files;
            total.callables += t.callables;
            total.type_aliases += t.type_aliases;
            total.failures += t.failures;
            total.unresolved_type_params += t.unresolved_type_params;
            total.signatures_checked += t.signatures_checked;
            total.signature_mismatches += t.signature_mismatches;
        }
        // Facades the module files and the archives disagree about.
        let listed = listed.into_inner().unwrap_or_else(|e| e.into_inner());
        let facades = facades.into_inner().unwrap_or_else(|e| e.into_inner());
        total.missing_facades = listed.iter().filter(|n| self.find(n.as_bytes()).is_none()).count() as u64;
        total.unlisted_facades = facades.iter().filter(|n| !listed.contains(n.as_str())).count() as u64;
        total
    }

    /// Decodes every top-level declaration of `part`; with `methods` (those of its class file),
    /// checks each against them.
    fn decode_part(&self, part: &Part, methods: Option<&HashSet<String>>, t: &mut Totals, report: &dyn Fn(&str, bool)) -> Res<()> {
        for d in part.decls()? {
            if d.kind == DeclKind::Alias {
                part.alias(&d, "")?;
                t.type_aliases += 1;
                continue;
            }
            let (callable, sig) = part.callable_jvm(&d, methods.is_some())?;
            t.callables += 1;
            if let (Some(methods), Some(sig)) = (methods, sig) {
                check_signature(&callable, &sig, methods, t, report);
            }
        }
        Ok(())
    }

    /// Function names declared in `kotlin`, `kotlin.*` and `kotlinx.coroutines.*` whose return
    /// type is not concrete `Unit`/`Nothing`, used by `IgnoredReturnValue` to skip unrelated calls.
    pub(crate) fn stdlib_fun_names(&self) -> (Vec<Box<str>>, Vec<Box<str>>) {
        let mut all: crate::sem::fx::FxSet<Box<str>> = crate::sem::fx::FxSet::default();
        let mut def: crate::sem::fx::FxSet<Box<str>> = crate::sem::fx::FxSet::default();
        // Synthetic function classes (`kotlin.FunctionN`) declare `invoke` returning `R`.
        all.insert("invoke".into());
        def.insert("invoke".into());
        let mut record = |c: &Callable| {
            if c.kind != CallableKind::Fun || !is_non_unit_ret(&c.ret) {
                return;
            }
            if is_default_return_value_type(&c.ret) {
                def.insert(c.name.clone());
            }
            all.insert(c.name.clone());
        };

        // Builtins (`.kotlin_builtins` for `kotlin`, `kotlin.collections`, etc.).
        let mut builtin_classes: Vec<String> = Vec::new();
        for bf in &self.builtins {
            if bf.package.as_ref() != "kotlin" && !bf.package.starts_with("kotlin.") && !bf.package.starts_with("kotlinx.coroutines.") && bf.package.as_ref() != "kotlinx.coroutines" {
                continue;
            }
            if let Some(b) = self.builtin_data(bf) {
                for name in b.classes.keys() {
                    let fq = if bf.package.is_empty() { name.to_string() } else { format!("{}.{name}", bf.package) };
                    builtin_classes.push(fq);
                }
            }
        }
        for fq in &builtin_classes {
            if let Some(c) = self.class(fq) {
                for m in &c.members {
                    record(m);
                }
            }
        }

        // Packages and classes under `kotlin/` and `kotlinx/coroutines/`.
        let mut pkgs: Vec<String> = Vec::new();
        let mut classes: Vec<String> = Vec::new();
        for layer in self.layers() {
            for archive in &layer.archives {
                for (_, raw_name) in archive.zip.entries() {
                    let Some(name) = raw_name.strip_prefix(archive.prefix) else { continue };
                    let Some(stem) = name.strip_suffix(b".class") else { continue };
                    if !(stem.starts_with(b"kotlin/") || stem.starts_with(b"kotlinx/coroutines/")) {
                        continue;
                    }
                    let Ok(s) = std::str::from_utf8(stem) else { continue };
                    if let Some((dir, _)) = s.rsplit_once('/') {
                        pkgs.push(dir.replace('/', "."));
                    }
                    // Skip anonymous/synthetic class files (`Foo$1`, `Foo$$inlined`, `$DefaultImpls`, `$WhenMappings`).
                    let skip = s.contains("$$")
                        || s.ends_with("$DefaultImpls")
                        || s.ends_with("$WhenMappings")
                        || s.split('$').skip(1).any(|seg| seg.bytes().next().is_some_and(|b| b.is_ascii_digit()));
                    if !skip {
                        classes.push(s.replace(['/', '$'], "."));
                    }
                }
            }
        }
        pkgs.sort_unstable();
        pkgs.dedup();
        classes.sort_unstable();
        classes.dedup();
        for pkg in &pkgs {
            for (name, bits) in self.package_names(pkg) {
                if bits & cached::NAME_CALLABLE != 0 {
                    for c in self.callables(pkg, &name).iter() {
                        record(c);
                    }
                }
            }
        }
        let prev_serial = self.serial.swap(true, Ordering::Relaxed);
        let class_chunks: Vec<&[String]> = classes.chunks(64).collect();
        let per_chunk = parallel(&class_chunks, threads(), |chunk| {
            let mut a: Vec<Box<str>> = Vec::new();
            let mut d: Vec<Box<str>> = Vec::new();
            for fq in *chunk {
                if let Some(c) = self.class(fq) {
                    for m in &c.members {
                        if m.kind == CallableKind::Fun && is_non_unit_ret(&m.ret) {
                            if is_default_return_value_type(&m.ret) {
                                d.push(m.name.clone());
                            }
                            a.push(m.name.clone());
                        }
                    }
                }
            }
            (a, d)
        });
        self.serial.store(prev_serial, Ordering::Relaxed);
        for (a, d) in per_chunk {
            all.extend(a);
            def.extend(d);
        }
        let mut all_v: Vec<Box<str>> = all.into_iter().collect();
        let mut def_v: Vec<Box<str>> = def.into_iter().collect();
        all_v.sort_unstable();
        def_v.sort_unstable();
        (all_v, def_v)
    }
}

/// Counts whether the JVM method `member` should compile to is among `methods`, and reports it
/// if it is not.
fn check_signature(member: &Callable, sig: &JvmSig, methods: &HashSet<String>, t: &mut Totals, report: &dyn Fn(&str, bool)) {
    let Some((name, desc)) = kotlin_jvm::jvm_method(member, sig) else { return };
    t.signatures_checked += 1;
    if !methods.contains(&format!("{name} {desc}")) {
        t.signature_mismatches += 1;
        report(&format!("no method {name}{desc} for `{member}`"), true);
    }
}
