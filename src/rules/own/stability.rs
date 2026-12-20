//! Jetpack Compose 12-phase stability inference engine (`StabilityInferencer.kt`,
//! `KnownStableConstructs.kt`, `StabilityConfigParser.kt`).
//!
//! Computes compile-time Compose stability for any resolved `Ty`:
//!
//! 1. **Primitives, `String`, `Unit`, `Nothing`, function types** → `Stable`.
//! 2. **Type parameter (`Ty::Param`)** → substituted via `env`, else `Unknown` (never flagged).
//! 3. **Nullable unwrap** → nullability does not change stability.
//! 4. **Inline / `value` class** → recurse on its underlying constructor property type.
//! 5. **Annotations (`@Stable`, `@Immutable`, `@StableMarker` meta-annotations)** → `Stable`
//!    (checked before cycle bailout so `@Immutable data class Node(val children: ImmutableList<Node>)`
//!    resolves cleanly as `Stable`).
//! 6. **Cycle detection** → conservative `Unstable(Reason::Cycle)` to guarantee termination.
//! 7. **Known Stable Constructs registry** (`Pair`, `Triple`, `Result`, `ImmutableList`,
//!    `PersistentList`, `ClosedRange`, `dagger.Lazy`, `BigInteger`, `BigDecimal`, `Locale`, …) →
//!    generic bitmask evaluated against substituted type arguments.
//! 8. **External stability config (`stability_config.conf` / `compose_stability_config.conf`)** →
//!    discovered automatically from the project's `*.gradle.kts` `composeCompiler { stabilityConfigurationFile(s) }`
//!    settings and parsed with exact `*` / `**` / `<*,_>` bitmask semantics.
//! 9. **Separately-compiled library classes with `@StabilityInferred(parameters = mask)`** →
//!    `RuntimeStable` when all bitmask-selected type arguments are `Stable`/`RuntimeStable`, or
//!    `Unstable` if a participating type argument is `Unstable`.
//! 10. **Java classes (`cp::Origin::Java`, non-enum, unconfigured)** → `Unstable(Reason::JavaClass)`.
//! 11. **Interfaces & abstract classes** → standard mutable/read-only collection interfaces
//!     (`List`, `Set`, `Map`, `Collection`, `Iterable`, `Mutable*`) are `Unstable(Reason::Collection)`;
//!     other unannotated interfaces/abstract classes are `UncertainInterface` (silent unless
//!     explicitly inspected).
//! 12. **Field-by-field analysis** over the class's linearized superclass hierarchy:
//!     - `enum class` → `Stable`
//!     - any non-delegated `var` property → `Unstable(Reason::MutableVar)`
//!     - any field whose type is `Unstable` → `Unstable(Reason::UnstableField)`
//!     - delegated properties (`by mutableStateOf(...)`) → `Unknown` (silent, never false-positive)
//!     - any unresolved / unknown field type → `Unknown` (silent, never guess).
//!
//! Results are memoized per worker thread in `Memo` (attached to `rules::lint::types::Cache`),
//! and `StabilityConfig` is discovered and parsed once per run on `Shared`.

use crate::classpath::{self as cp, AnnValue, ClassKind, Origin};
use crate::rules::lint::types::Typed;
use crate::sem::fx::FxMap;
use crate::sem::stub::{flag, DeclId, DeclKind};
use crate::sem::ty::{self, Env, Ty};
use crate::sem::Cls;
use std::path::{Path, PathBuf};

pub const STABLE_ANN: &str = "androidx.compose.runtime.Stable";
pub const IMMUTABLE_ANN: &str = "androidx.compose.runtime.Immutable";
pub const STABLE_MARKER_ANN: &str = "androidx.compose.runtime.StableMarker";
pub const STABILITY_INFERRED_ANN: &str = "androidx.compose.runtime.internal.StabilityInferred";

/// The stability verdict for a resolved Compose type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Stability {
    /// Proven compile-time stable (`Certain(true)`).
    Stable,
    /// Separately compiled with `@StabilityInferred(parameters = …)` whose participating type
    /// arguments are all `Stable` or `RuntimeStable`. Not a bug or an unstable verdict.
    RuntimeStable,
    /// Proven unstable (`Certain(false)`), with the concrete cause for diagnostics.
    Unstable(Reason),
    /// An unannotated interface or abstract/open class whose implementations are unknown at
    /// compile time (distinct from standard collection interfaces like `List`/`Set`/`Map`).
    UncertainInterface(Box<str>),
    /// Cannot be determined (missing classpath, unresolved type, type parameter, delegated
    /// property, incomplete supertype hierarchy). Rules stay silent on `Unknown`.
    Unknown,
}

impl Stability {
    pub fn is_stable_or_runtime(&self) -> bool {
        matches!(self, Stability::Stable | Stability::RuntimeStable)
    }

    pub fn unstable_reason(&self) -> Option<&Reason> {
        match self {
            Stability::Unstable(r) => Some(r),
            _ => None,
        }
    }
}

/// Concrete reason why a type was classified as `Stability::Unstable`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Reason {
    /// A mutable `var` backing property on `class_fq`.
    MutableVar { class_fq: Box<str>, prop: Box<str> },
    /// A `val` backing property whose type is itself unstable.
    UnstableField { class_fq: Box<str>, prop: Box<str>, cause: Box<Reason> },
    /// Standard Kotlin collection or array type (`List`, `Set`, `Map`, `MutableList`, `Array`, …).
    Collection(Box<str>),
    /// An unconfigured Java class (no Kotlin metadata, not in `KnownStableConstructs` or `stability_config.conf`).
    JavaClass(Box<str>),
    /// A generic container (`Pair`, `ImmutableList`, `@StabilityInferred`, …) instantiated with an unstable type argument.
    UnstableTypeArg { container_fq: Box<str>, arg_index: usize, cause: Box<Reason> },
    /// A recursive type reference without `@Stable`/`@Immutable`.
    Cycle(Box<str>),
}

impl Reason {
    /// A concise, developer-friendly explanation of the root cause.
    pub fn describe(&self) -> String {
        match self {
            Reason::MutableVar { class_fq, prop } => {
                format!("`{}` has mutable `var {prop}`", short_name(class_fq))
            }
            Reason::UnstableField { class_fq, prop, cause } => {
                format!("`{}.{prop}` is unstable ({})", short_name(class_fq), cause.describe())
            }
            Reason::Collection(fq) => {
                format!("`{}` is treated as unstable by the Compose compiler", short_name(fq))
            }
            Reason::JavaClass(fq) => {
                format!("Java class `{fq}` has no Compose stability config entry")
            }
            Reason::UnstableTypeArg { container_fq, cause, .. } => {
                format!("`{}` has an unstable type argument ({})", short_name(container_fq), cause.describe())
            }
            Reason::Cycle(fq) => {
                format!("recursive type `{}` without `@Stable`/`@Immutable`", short_name(fq))
            }
        }
    }
}

fn short_name(fq: &str) -> &str {
    fq.rsplit('.').next().unwrap_or(fq)
}

/// Per-worker memoization table stored on `rules::lint::types::Cache`.
#[derive(Default)]
pub(crate) struct Memo {
    file: Option<u32>,
    /// Memoized stability for non-generic classes (classes with 0 type params).
    non_generic: FxMap<Box<str>, Stability>,
    /// Memoized annotation check: whether `fq` carries `@Stable`, `@Immutable`, or a
    /// `@StableMarker`-annotated annotation.
    has_stable_marker: FxMap<Box<str>, Option<bool>>,
    /// Memoized `@StabilityInferred(parameters = mask)` on library classes.
    inferred_mask: FxMap<Box<str>, Option<Option<i64>>>,
}

fn memo<'c>(cx: &'c mut Typed) -> &'c mut Memo {
    let (file, per_file) = (cx.sem.fs.file, cx.sem.w.has_ambiguous());
    let m = cx.compose_stability_memo();
    if per_file && m.file != Some(file) {
        *m = Memo { file: Some(file), ..Memo::default() };
    }
    m
}

/// Parsed external Compose stability configuration (`stability_config.conf`) + compiler flags
/// discovered from the project's Gradle scripts.
#[derive(Default, Debug, Clone)]
pub struct StabilityConfig {
    entries: Vec<ConfigEntry>,
    /// True if any module's `composeCompiler { }` explicitly disables Strong Skipping Mode.
    pub strong_skipping_disabled: bool,
}

#[derive(Debug, Clone)]
struct ConfigEntry {
    pattern: Pattern,
    /// Bitmask of participating type parameters (bit `i` set = `Ti` participates; `None` = all
    /// type parameters participate unless `0`, matching Compose's `StabilityConfigParser`).
    /// In Compose's `StabilityConfigParser`:
    /// - `com.example.Foo` (no `<>`): bitmask = 0 (all type args ignored / unconditionally stable)
    /// - `com.example.Foo<*,_>`: bit 0 set, bit 1 clear (`0b01`)
    mask: u32,
}

#[derive(Debug, Clone)]
enum Pattern {
    /// Exact class FQN (e.g. `kotlin.time.Instant`).
    Exact(Box<str>),
    /// Single-package wildcard (`kotlinx.datetime.*`): matches classes directly in that package
    /// (and nested classes of classes in that package? In Compose's regex `*` matches `[^.]+` —
    /// wait: `kotlinx.datetime.*` matches `kotlinx.datetime.Instant`, and `java.time.**` matches
    /// subpackages too).
    SingleWildcard(Box<str>),
    /// Multi-segment wildcard (`java.time.**`).
    MultiWildcard(Box<str>),
}

impl StabilityConfig {
    /// Discover and parse all Compose stability configuration files referenced by the project's
    /// `*.gradle.kts` scripts (or standard root config files if present).
    pub fn discover(root: &Path) -> Self {
        let mut cfg = StabilityConfig::default();
        let mut conf_paths: Vec<PathBuf> = Vec::new();
        let mut gradle_files: Vec<PathBuf> = Vec::new();
        collect_gradle_scripts(root, root, &mut gradle_files);
        for gf in &gradle_files {
            let Ok(text) = std::fs::read_to_string(gf) else { continue };
            let stripped = strip_kotlin_comments(&text);
            if stripped.contains("StrongSkipping.disabled")
                || stripped.contains("enableStrongSkippingMode = false")
                || stripped.contains("enableStrongSkippingMode.set(false)")
            {
                cfg.strong_skipping_disabled = true;
            }
            if !stripped.contains("stabilityConfigurationFile") {
                continue;
            }
            extract_conf_paths(root, gf.parent().unwrap_or(root), &stripped, &mut conf_paths);
        }
        // Also check common root-level filenames if they exist (e.g., unit test fixtures).
        for name in ["compose_stability_config.conf", "stability_config.conf"] {
            let p = root.join(name);
            if p.is_file() && !conf_paths.contains(&p) {
                conf_paths.push(p);
            }
        }
        conf_paths.sort();
        conf_paths.dedup();
        for p in conf_paths {
            if let Ok(text) = std::fs::read_to_string(&p) {
                cfg.parse_text(&text);
            }
        }
        cfg
    }

    pub fn parse_text(&mut self, text: &str) {
        for raw in text.lines() {
            let line = raw.split("//").next().unwrap_or("").trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (class_part, mask) = match line.find('<') {
                Some(idx) => {
                    let cls = line[..idx].trim();
                    let args_str = line[idx + 1..].trim().trim_end_matches('>');
                    let mut m = 0u32;
                    for (i, tok) in args_str.split(',').enumerate() {
                        if i < 32 && tok.trim() == "*" {
                            m |= 1u32 << i;
                        }
                    }
                    (cls, m)
                }
                None => (line, 0u32),
            };
            if class_part.is_empty() {
                continue;
            }
            let pattern = if let Some(prefix) = class_part.strip_suffix(".**") {
                Pattern::MultiWildcard(format!("{prefix}.").into())
            } else if let Some(prefix) = class_part.strip_suffix(".*") {
                Pattern::SingleWildcard(format!("{prefix}.").into())
            } else {
                Pattern::Exact(class_part.into())
            };
            self.entries.push(ConfigEntry { pattern, mask });
        }
    }

    /// Match a class FQN against the parsed entries, returning the stability bitmask if matched.
    pub fn match_class(&self, fq: &str) -> Option<u32> {
        for entry in &self.entries {
            let hit = match &entry.pattern {
                Pattern::Exact(exact) => fq == &**exact,
                Pattern::SingleWildcard(prefix) => {
                    fq.strip_prefix(&**prefix).is_some_and(|rest| !rest.is_empty() && !rest.contains('.'))
                }
                Pattern::MultiWildcard(prefix) => fq.starts_with(&**prefix),
            };
            if hit {
                return Some(entry.mask);
            }
        }
        None
    }
}

/// Strip `//` line comments and `/* ... */` block comments (respecting double-quoted strings)
/// so commented-out Gradle flags never affect stability config.
fn strip_kotlin_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut in_str = false;
    while i < bytes.len() {
        if in_str {
            let b = bytes[i];
            out.push(b as char);
            if b == b'\\' && i + 1 < bytes.len() {
                i += 1;
                out.push(bytes[i] as char);
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if bytes[i] == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
            continue;
        }
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if bytes[i] == b'\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn collect_gradle_scripts(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if name.starts_with('.') || matches!(&*name, "build" | "target" | "node_modules" | "iosApp") {
                continue;
            }
            // Limit depth to 4 levels for speed.
            let depth = path.strip_prefix(root).map_or(0, |r| r.components().count());
            if depth <= 4 {
                collect_gradle_scripts(root, &path, out);
            }
        } else if name.ends_with(".gradle.kts") {
            out.push(path);
        }
    }
}

fn extract_conf_paths(root: &Path, module_dir: &Path, text: &str, out: &mut Vec<PathBuf>) {
    // Look for quoted string literals ending in `.conf` or `.txt` on lines mentioning
    // `stabilityConfigurationFile`.
    for line in text.lines() {
        if !line.contains("stabilityConfigurationFile") {
            continue;
        }
        let mut rest = line;
        while let Some(s) = rest.find('"') {
            rest = &rest[s + 1..];
            let Some(e) = rest.find('"') else { break };
            let lit = &rest[..e];
            rest = &rest[e + 1..];
            if lit.is_empty() || lit.contains('$') {
                continue;
            }
            let candidates = [root.join(lit), module_dir.join(lit)];
            for c in candidates {
                if c.is_file() {
                    out.push(c);
                    break;
                }
            }
        }
    }
}

/// Official Compose compiler `KnownStableConstructs` registry (`fq -> type-param bitmask`).
/// Sorted bytewise for `binary_search_by_key`.
const KNOWN_STABLE: &[(&str, u32)] = &[
    ("androidx.compose.runtime.MutableState", 0),
    ("androidx.compose.runtime.State", 0),
    ("com.google.common.collect.ImmutableCollection", 0b1),
    ("com.google.common.collect.ImmutableList", 0b1),
    ("com.google.common.collect.ImmutableMap", 0b11),
    ("com.google.common.collect.ImmutableSet", 0b1),
    ("dagger.Lazy", 0b1),
    ("java.math.BigDecimal", 0),
    ("java.math.BigInteger", 0),
    ("java.util.Comparator", 0),
    ("java.util.Locale", 0),
    ("kotlin.Comparator", 0),
    ("kotlin.Pair", 0b11),
    ("kotlin.Result", 0b1),
    ("kotlin.Triple", 0b111),
    ("kotlin.coroutines.EmptyCoroutineContext", 0),
    ("kotlin.enums.EnumEntries", 0),
    ("kotlin.ranges.CharRange", 0),
    ("kotlin.ranges.ClosedFloatingPointRange", 0b1),
    ("kotlin.ranges.ClosedRange", 0b1),
    ("kotlin.ranges.IntRange", 0),
    ("kotlin.ranges.LongRange", 0),
    ("kotlin.ranges.UIntRange", 0),
    ("kotlin.ranges.ULongRange", 0),
    ("kotlin.reflect.KClass", 0),
    ("kotlin.reflect.KFunction", 0),
    ("kotlin.reflect.KProperty", 0),
    ("kotlin.reflect.KProperty0", 0),
    ("kotlin.reflect.KProperty1", 0),
    ("kotlin.reflect.KProperty2", 0),
    ("kotlin.time.Duration", 0),
    ("kotlin.uuid.Uuid", 0),
    ("kotlinx.collections.immutable.ImmutableCollection", 0b1),
    ("kotlinx.collections.immutable.ImmutableList", 0b1),
    ("kotlinx.collections.immutable.ImmutableMap", 0b11),
    ("kotlinx.collections.immutable.ImmutableSet", 0b1),
    ("kotlinx.collections.immutable.PersistentCollection", 0b1),
    ("kotlinx.collections.immutable.PersistentList", 0b1),
    ("kotlinx.collections.immutable.PersistentMap", 0b11),
    ("kotlinx.collections.immutable.PersistentSet", 0b1),
];

/// Standard Kotlin / Java collection and array types that the Compose compiler classifies as
/// unstable (unless explicitly overridden via `stability_config.conf`).
const UNSTABLE_COLLECTIONS: &[&str] = &[
    "java.util.ArrayDeque",
    "java.util.ArrayList",
    "java.util.Collection",
    "java.util.HashMap",
    "java.util.HashSet",
    "java.util.LinkedHashMap",
    "java.util.LinkedHashSet",
    "java.util.LinkedList",
    "java.util.List",
    "java.util.Map",
    "java.util.Set",
    "java.util.TreeMap",
    "java.util.TreeSet",
    "kotlin.Array",
    "kotlin.BooleanArray",
    "kotlin.ByteArray",
    "kotlin.CharArray",
    "kotlin.DoubleArray",
    "kotlin.FloatArray",
    "kotlin.IntArray",
    "kotlin.LongArray",
    "kotlin.ShortArray",
    "kotlin.UByteArray",
    "kotlin.UIntArray",
    "kotlin.ULongArray",
    "kotlin.UShortArray",
    "kotlin.collections.ArrayDeque",
    "kotlin.collections.ArrayList",
    "kotlin.collections.Collection",
    "kotlin.collections.HashMap",
    "kotlin.collections.HashSet",
    "kotlin.collections.Iterable",
    "kotlin.collections.LinkedHashMap",
    "kotlin.collections.LinkedHashSet",
    "kotlin.collections.List",
    "kotlin.collections.Map",
    "kotlin.collections.MutableCollection",
    "kotlin.collections.MutableIterable",
    "kotlin.collections.MutableList",
    "kotlin.collections.MutableMap",
    "kotlin.collections.MutableSet",
    "kotlin.collections.Set",
];

/// Compute the Compose stability of `ty` using the 12-phase algorithm.
pub fn stability_of(cx: &mut Typed, ty: &Ty) -> Stability {
    let mut visiting = Vec::new();
    let empty_env = Env::default();
    stability_inner(cx, ty, &empty_env, &mut visiting, 0)
}

const MAX_DEPTH: usize = 24;

fn stability_inner(cx: &mut Typed, ty: &Ty, env: &Env, visiting: &mut Vec<Box<str>>, depth: usize) -> Stability {
    if depth > MAX_DEPTH {
        return Stability::Unknown;
    }
    match ty {
        Ty::Unknown => Stability::Unknown,
        // Phase 2: type parameter substitution.
        Ty::Param { name, .. } => match env.iter().find(|(k, _)| k == name).map(|(_, v)| v) {
            Some(bound) => stability_inner(cx, bound, &Env::default(), visiting, depth + 1),
            None => Stability::Unknown,
        },
        // Phase 3: nullable unwrap happens implicitly because we inspect `fq` and `args` regardless of `null`.
        Ty::Class { fq, args, ext_fn, suspend_fn, .. } => {
            // Phase 1: primitives, String, Unit, Nothing, and function types.
            if is_phase1_stable(fq, *ext_fn, *suspend_fn) {
                return Stability::Stable;
            }
            // Fast path: non-generic class cached in worker memo (only when not inside a cycle walk).
            let can_cache = args.is_empty() && visiting.is_empty();
            if can_cache {
                let key = cx.sem.class_key(fq).into_owned();
                if let Some(cached) = memo(cx).non_generic.get(key.as_str()).cloned() {
                    return cached;
                }
            }
            let verdict = classify_class(cx, fq, args, env, visiting, depth);
            if can_cache {
                let key = cx.sem.class_key(fq).into_owned();
                memo(cx).non_generic.insert(key.into_boxed_str(), verdict.clone());
            }
            verdict
        }
    }
}

fn is_phase1_stable(fq: &str, ext_fn: bool, suspend_fn: bool) -> bool {
    if ext_fn || suspend_fn {
        return true;
    }
    if fq.starts_with("kotlin.Function") || fq.starts_with("kotlin.coroutines.SuspendFunction") {
        return true;
    }
    matches!(
        fq,
        "kotlin.Boolean"
            | "kotlin.Byte"
            | "kotlin.Short"
            | "kotlin.Int"
            | "kotlin.Long"
            | "kotlin.Float"
            | "kotlin.Double"
            | "kotlin.Char"
            | "kotlin.UByte"
            | "kotlin.UShort"
            | "kotlin.UInt"
            | "kotlin.ULong"
            | "kotlin.String"
            | "kotlin.Unit"
            | "kotlin.Nothing"
            | "java.lang.Boolean"
            | "java.lang.Byte"
            | "java.lang.Short"
            | "java.lang.Integer"
            | "java.lang.Long"
            | "java.lang.Float"
            | "java.lang.Double"
            | "java.lang.Character"
            | "java.lang.String"
            | "java.lang.Void"
    )
}

fn classify_class(cx: &mut Typed, fq: &str, args: &[cp::TyArg], env: &Env, visiting: &mut Vec<Box<str>>, depth: usize) -> Stability {
    // Phase 7 & 8 before classpath lookup?
    // Wait: check Phase 5 (@Stable/@Immutable) and Phase 7 (KnownStableConstructs) and Phase 8
    // (stability_config.conf) in order!
    // First: Phase 5 — explicit `@Stable` / `@Immutable` / `@StableMarker` annotations.
    // Checked BEFORE cycle bailout so recursive `@Immutable` classes resolve to `Stable`.
    if has_stable_marker(cx, fq) == Some(true) {
        return Stability::Stable;
    }

    // Phase 7 — Known Stable Constructs registry.
    if let Ok(idx) = KNOWN_STABLE.binary_search_by_key(&fq, |&(k, _)| k) {
        let mask = KNOWN_STABLE[idx].1;
        return eval_bitmask(cx, fq, mask, args, env, visiting, depth, false);
    }

    // Phase 8 — External `stability_config.conf` match.
    let cfg = cx.compose_stability_config();
    if let Some(mask) = cfg.match_class(fq) {
        return eval_bitmask(cx, fq, mask, args, env, visiting, depth, false);
    }

    // Standard mutable/read-only collection interfaces and arrays (`List`, `Set`, `Map`, `Array`, …).
    // Checked after Phase 8 so a project's `stability_config.conf` can override them if desired.
    if UNSTABLE_COLLECTIONS.binary_search(&fq).is_ok() {
        return Stability::Unstable(Reason::Collection(fq.into()));
    }

    // Phase 6 — Cycle detection on the instantiated type (not raw FQN alone), so finite nested
    // generic instantiations like `Boxed<Boxed<Int>>` are NOT mistaken for recursive cycles.
    let visit_key = inst_key(fq, args, env);
    if visiting.iter().any(|v| &**v == visit_key.as_str()) {
        return Stability::Unstable(Reason::Cycle(fq.into()));
    }

    let Some(cls) = cx.sem.class(fq) else {
        // Class not found on classpath or in project: never guess!
        return Stability::Unknown;
    };

    match cls {
        Cls::Lib(lib) => classify_lib_class(cx, fq, &visit_key, &lib, args, env, visiting, depth),
        Cls::Proj(decl_id) => classify_proj_class(cx, fq, &visit_key, decl_id, args, env, visiting, depth),
    }
}

fn inst_key(fq: &str, args: &[cp::TyArg], env: &Env) -> String {
    if args.is_empty() {
        return fq.to_string();
    }
    let mut s = String::from(fq);
    s.push('<');
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        let sub = ty::subst(&a.ty, env);
        format_ty_key(&sub, &mut s);
    }
    s.push('>');
    s
}

fn format_ty_key(t: &Ty, out: &mut String) {
    match t {
        Ty::Unknown => out.push('?'),
        Ty::Param { name, .. } => out.push_str(name),
        Ty::Class { fq, args, .. } => {
            out.push_str(fq);
            if !args.is_empty() {
                out.push('<');
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    format_ty_key(&a.ty, out);
                }
                out.push('>');
            }
        }
    }
}

fn eval_bitmask(
    cx: &mut Typed,
    fq: &str,
    mask: u32,
    args: &[cp::TyArg],
    env: &Env,
    visiting: &mut Vec<Box<str>>,
    depth: usize,
    is_runtime: bool,
) -> Stability {
    if mask == 0 {
        return if is_runtime { Stability::RuntimeStable } else { Stability::Stable };
    }
    let mut saw_runtime = is_runtime;
    let mut saw_unknown = false;
    for i in 0..32 {
        if (mask & (1u32 << i)) == 0 {
            continue;
        }
        let Some(arg) = args.get(i) else {
            saw_unknown = true;
            continue;
        };
        let s = stability_inner(cx, &arg.ty, env, visiting, depth + 1);
        match s {
            Stability::Stable => {}
            Stability::RuntimeStable => saw_runtime = true,
            Stability::Unstable(cause) => {
                return Stability::Unstable(Reason::UnstableTypeArg {
                    container_fq: fq.into(),
                    arg_index: i,
                    cause: Box::new(cause),
                });
            }
            Stability::UncertainInterface(_) | Stability::Unknown => saw_unknown = true,
        }
    }
    if saw_unknown {
        Stability::Unknown
    } else if saw_runtime {
        Stability::RuntimeStable
    } else {
        Stability::Stable
    }
}

#[allow(clippy::too_many_arguments)]
fn classify_lib_class(
    cx: &mut Typed,
    fq: &str,
    visit_key: &str,
    lib: &cp::Class,
    args: &[cp::TyArg],
    env: &Env,
    visiting: &mut Vec<Box<str>>,
    depth: usize,
) -> Stability {
    // Enums and annotations are always stable.
    if matches!(lib.kind, ClassKind::EnumClass | ClassKind::EnumEntry | ClassKind::AnnotationClass) {
        return Stability::Stable;
    }
    // Phase 4: Kotlin `value` / `inline` class — stability is the underlying property's stability.
    if lib.origin == Origin::Kotlin && (lib.flags & cp::class_flags::VALUE) != 0 {
        if let Some(prop) = lib.members.iter().find(|m| m.kind == cp::CallableKind::Prop) {
            let sub_env = build_lib_env(lib, args, env);
            visiting.push(visit_key.into());
            let s = stability_inner(cx, &prop.ret, &sub_env, visiting, depth + 1);
            visiting.pop();
            return s;
        }
    }
    // Phase 9: `@StabilityInferred(parameters = mask)` emitted by Compose compiler.
    if let Some(Some(mask)) = stability_inferred_mask(cx, fq) {
        let mask_u32 = if mask < 0 { 0 } else { mask as u32 };
        return eval_bitmask(cx, fq, mask_u32, args, env, visiting, depth, true);
    }
    // Phase 10: Java classes (no Kotlin metadata, not in KnownStableConstructs or config).
    if lib.origin == Origin::Java {
        if lib.kind == ClassKind::Interface || (lib.flags & cp::class_flags::ABSTRACT) != 0 {
            return Stability::UncertainInterface(fq.into());
        }
        return Stability::Unstable(Reason::JavaClass(fq.into()));
    }
    // Phase 11: Kotlin interface or abstract class without `@Stable`/`@Immutable`.
    if lib.kind == ClassKind::Interface || (lib.flags & cp::class_flags::ABSTRACT) != 0 {
        return Stability::UncertainInterface(fq.into());
    }
    // Kotlin object with no mutable `var` properties is stable (e.g. `EmptyList` / singletons).
    if matches!(lib.kind, ClassKind::Object | ClassKind::CompanionObject) {
        let has_var = lib.members.iter().any(|m| m.kind == cp::CallableKind::Prop && (m.flags & cp::callable_flags::VAR) != 0);
        return if has_var {
            let prop = lib.members.iter().find(|m| m.kind == cp::CallableKind::Prop && (m.flags & cp::callable_flags::VAR) != 0).map(|m| m.name.clone()).unwrap_or_default();
            Stability::Unstable(Reason::MutableVar { class_fq: fq.into(), prop })
        } else {
            Stability::Stable
        };
    }
    // External Kotlin class without `@StabilityInferred`: check if it definitely has a `var`
    // property; otherwise return `Unknown` (avoid false positives on external Compose-runtime or
    // stdlib classes whose `@StabilityInferred` might live in a separate artifact).
    if let Some(var_prop) = lib.members.iter().find(|m| m.kind == cp::CallableKind::Prop && (m.flags & cp::callable_flags::VAR) != 0) {
        return Stability::Unstable(Reason::MutableVar { class_fq: fq.into(), prop: var_prop.name.clone() });
    }
    Stability::Unknown
}

#[allow(clippy::too_many_arguments)]
fn classify_proj_class(
    cx: &mut Typed,
    fq: &str,
    visit_key: &str,
    decl_id: DeclId,
    args: &[cp::TyArg],
    env: &Env,
    visiting: &mut Vec<Box<str>>,
    depth: usize,
) -> Stability {
    let (kind, flags, tparams, children) = {
        let fs = &cx.sem.w.files[decl_id.0 as usize];
        let d = &fs.decls[decl_id.1 as usize];
        (d.kind, d.flags, d.type_params.clone(), d.children.clone())
    };

    // Enums and annotations are always stable.
    if matches!(kind, DeclKind::EnumClass | DeclKind::EnumEntry | DeclKind::AnnotationClass) {
        return Stability::Stable;
    }
    // Phase 4: `value` / `inline` class — check underlying constructor property.
    if (flags & flag::VALUE) != 0 {
        let underlying = children.iter().copied().find(|&ci| {
            let d = &cx.sem.w.files[decl_id.0 as usize].decls[ci as usize];
            d.kind == DeclKind::Prop && (d.flags & flag::CTOR_PROP) != 0
        });
        if let Some(prop_idx) = underlying {
            let sig = cx.sem.proj_sig((decl_id.0, prop_idx));
            let sub_env = build_proj_env(&tparams, args, env);
            visiting.push(visit_key.into());
            let s = stability_inner(cx, &sig.ret, &sub_env, visiting, depth + 1);
            visiting.pop();
            return s;
        }
        return Stability::Unknown;
    }
    // Phase 11: interface or abstract class without `@Stable`/`@Immutable`.
    if kind == DeclKind::Interface || (flags & flag::ABSTRACT) != 0 {
        return Stability::UncertainInterface(fq.into());
    }

    // Phase 12: field-by-field analysis across the linearized superclass hierarchy.
    let sub_env = build_proj_env(&tparams, args, env);
    let lin = cx.sem.lin(fq);
    let lin_complete = lin.complete;
    let lin_items = lin.items.clone();

    visiting.push(visit_key.into());
    let mut saw_runtime = false;
    let mut saw_unknown = !lin_complete;

    for sup_ty in &lin_items {
        let Some(sup_fq) = ty::fq_of(sup_ty) else { continue };
        if sup_fq == "kotlin.Any" || sup_fq == "java.lang.Object" {
            continue;
        }
        let Some(sup_cls) = cx.sem.class(sup_fq) else {
            saw_unknown = true;
            continue;
        };
        match sup_cls {
            Cls::Proj(sup_id) => {
                let (sup_kind, sup_children) = {
                    let fs = &cx.sem.w.files[sup_id.0 as usize];
                    let d = &fs.decls[sup_id.1 as usize];
                    (d.kind, d.children.clone())
                };
                if sup_kind == DeclKind::Interface {
                    continue;
                }
                // Build substitution environment for `sup_ty` in terms of `sub_env`.
                let sup_subst = ty::subst(sup_ty, &sub_env);
                let sup_env = if let Ty::Class { args: sup_args, .. } = &sup_subst {
                    let sup_tp = cx.sem.w.files[sup_id.0 as usize].decls[sup_id.1 as usize].type_params.clone();
                    build_proj_env(&sup_tp, sup_args, &Env::default())
                } else {
                    Env::default()
                };
                for ci in sup_children {
                    let (pkind, pflags, pname, has_recv) = {
                        let d = &cx.sem.w.files[sup_id.0 as usize].decls[ci as usize];
                        (d.kind, d.flags, d.name.clone(), d.receiver.is_some())
                    };
                    if pkind != DeclKind::Prop || has_recv {
                        continue;
                    }
                    if (pflags & (flag::CONST | flag::ABSTRACT | flag::EXPECT)) != 0 {
                        continue;
                    }
                    // Skip computed properties with custom getters (no backing field).
                    if (pflags & flag::GETTER) != 0 && (pflags & flag::CTOR_PROP) == 0 && (pflags & flag::DELEGATED) == 0 {
                        continue;
                    }
                    // Delegated properties (`by mutableStateOf(...)`, `by lazy`): delegate holds
                    // the backing field; conservative Unknown so we never false-positive on Compose state delegates.
                    if (pflags & flag::DELEGATED) != 0 {
                        saw_unknown = true;
                        continue;
                    }
                    // Any non-delegated `var` immediately poisons stability!
                    if (pflags & flag::VAR) != 0 {
                        visiting.pop();
                        return Stability::Unstable(Reason::MutableVar {
                            class_fq: sup_fq.into(),
                            prop: pname,
                        });
                    }
                    let sig = cx.sem.proj_sig((sup_id.0, ci));
                    let field_s = stability_inner(cx, &sig.ret, &sup_env, visiting, depth + 1);
                    match field_s {
                        Stability::Stable => {}
                        Stability::RuntimeStable => saw_runtime = true,
                        Stability::Unstable(cause) => {
                            visiting.pop();
                            return Stability::Unstable(Reason::UnstableField {
                                class_fq: sup_fq.into(),
                                prop: pname,
                                cause: Box::new(cause),
                            });
                        }
                        Stability::UncertainInterface(_) | Stability::Unknown => {
                            saw_unknown = true;
                        }
                    }
                }
            }
            Cls::Lib(sup_lib) => {
                if sup_lib.kind == ClassKind::Interface {
                    continue;
                }
                // Check library superclass stability (e.g. a ViewModel or Java base class).
                if has_stable_marker(cx, sup_fq) == Some(true) || stability_inferred_mask(cx, sup_fq).flatten().is_some() {
                    saw_runtime = true;
                    continue;
                }
                if sup_lib.origin == Origin::Java {
                    // Extending a Java class that isn't configured (e.g. Exception) — conservative Unknown
                    // unless the subclass itself has unstable fields.
                    saw_unknown = true;
                    continue;
                }
                if let Some(var_prop) = sup_lib.members.iter().find(|m| m.kind == cp::CallableKind::Prop && (m.flags & cp::callable_flags::VAR) != 0) {
                    visiting.pop();
                    return Stability::Unstable(Reason::MutableVar {
                        class_fq: sup_fq.into(),
                        prop: var_prop.name.clone(),
                    });
                }
            }
        }
    }

    visiting.pop();

    // An `open` class with all-stable own fields is still open to unstable subclasses, so return
    // `UncertainInterface` (not `Stable` and not `Unstable`).
    if (flags & flag::OPEN) != 0 {
        return Stability::UncertainInterface(fq.into());
    }
    if saw_unknown {
        Stability::Unknown
    } else if saw_runtime {
        Stability::RuntimeStable
    } else {
        Stability::Stable
    }
}

fn build_proj_env(tparams: &[Box<str>], args: &[cp::TyArg], outer: &Env) -> Env {
    let mut env = Env::default();
    for (tp, arg) in tparams.iter().zip(args.iter()) {
        env.push((std::sync::Arc::from(&**tp), ty::subst(&arg.ty, outer)));
    }
    env
}

fn build_lib_env(lib: &cp::Class, args: &[cp::TyArg], outer: &Env) -> Env {
    let mut env = Env::default();
    for (tp, arg) in lib.type_params.iter().zip(args.iter()) {
        env.push((std::sync::Arc::from(&*tp.name), ty::subst(&arg.ty, outer)));
    }
    env
}

/// Whether class `fq` carries `@Stable`, `@Immutable`, or any annotation meta-annotated with
/// `@StableMarker`.
pub fn has_stable_marker(cx: &mut Typed, fq: &str) -> Option<bool> {
    let key = cx.sem.class_key(fq).into_owned();
    if let Some(&cached) = memo(cx).has_stable_marker.get(key.as_str()) {
        return cached;
    }
    let ans = compute_has_stable_marker(cx, fq);
    memo(cx).has_stable_marker.insert(key.into_boxed_str(), ans);
    ans
}

fn compute_has_stable_marker(cx: &mut Typed, fq: &str) -> Option<bool> {
    if own_has_stable_marker(cx, fq)? {
        return Some(true);
    }
    // Compose compiler propagates `@Stable` / `@Immutable` / `@StableMarker` from supertypes
    // (including `@Immutable sealed interface` implemented by concrete data classes).
    let lin = cx.sem.lin(fq);
    let items = lin.items.clone();
    for sup_ty in &items {
        let Some(sup_fq) = ty::fq_of(sup_ty) else { continue };
        if sup_fq == fq || sup_fq == "kotlin.Any" || sup_fq == "java.lang.Object" {
            continue;
        }
        if own_has_stable_marker(cx, sup_fq) == Some(true) {
            return Some(true);
        }
    }
    Some(false)
}

fn own_has_stable_marker(cx: &mut Typed, fq: &str) -> Option<bool> {
    let anns = cx.class_annotations(fq)?;
    for a in &anns {
        if matches!(&*a.fq, STABLE_ANN | IMMUTABLE_ANN) {
            return Some(true);
        }
        // Check meta-annotation `@StableMarker` on `a.fq`.
        if let Some(metas) = cx.annotation_metas(&a.fq) {
            if metas.iter().any(|m| &*m.fq == STABLE_MARKER_ANN) {
                return Some(true);
            }
        }
    }
    Some(false)
}

/// Read `@androidx.compose.runtime.internal.StabilityInferred(parameters = N)` on class `fq`.
fn stability_inferred_mask(cx: &mut Typed, fq: &str) -> Option<Option<i64>> {
    let key = cx.sem.class_key(fq).into_owned();
    if let Some(&cached) = memo(cx).inferred_mask.get(key.as_str()) {
        return cached;
    }
    let ans = cx.class_annotations(fq).map(|anns| {
        anns.iter().find(|a| &*a.fq == STABILITY_INFERRED_ANN).and_then(|a| match a.value("parameters") {
            Some(AnnValue::Int(v)) => Some(*v),
            _ => Some(0),
        })
    });
    memo(cx).inferred_mask.insert(key.into_boxed_str(), ans);
    ans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_sorted_for_binary_search() {
        assert!(KNOWN_STABLE.windows(2).all(|w| w[0].0 < w[1].0), "KNOWN_STABLE must be sorted");
        assert!(UNSTABLE_COLLECTIONS.windows(2).all(|w| w[0] < w[1]), "UNSTABLE_COLLECTIONS must be sorted");
    }

    #[test]
    fn stability_config_parses_exact_wildcards_and_bitmasks() {
        let mut cfg = StabilityConfig::default();
        cfg.parse_text(
            r#"
            // Comment line
            kotlinx.datetime.*
            kotlin.time.Instant
            java.time.**
            com.example.Box<*,_>
            com.example.PairLike<*,*>
            "#,
        );
        assert_eq!(cfg.match_class("kotlinx.datetime.Instant"), Some(0));
        assert_eq!(cfg.match_class("kotlinx.datetime.sub.Foo"), None);
        assert_eq!(cfg.match_class("kotlin.time.Instant"), Some(0));
        assert_eq!(cfg.match_class("kotlin.time.Duration"), None);
        assert_eq!(cfg.match_class("java.time.LocalDate"), Some(0));
        assert_eq!(cfg.match_class("java.time.chrono.IsoChronology"), Some(0));
        assert_eq!(cfg.match_class("com.example.Box"), Some(0b01));
        assert_eq!(cfg.match_class("com.example.PairLike"), Some(0b11));
    }
}
