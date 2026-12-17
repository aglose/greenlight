//! lint's `ImmutableDetector` (lint 9.6), with `AbstractSafetyDetector` and `SafetyAnalyzer`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ImmutableDetector.kt`.
//! Issues:
//! - Immutable: Type declaration annotated with @Immutable is not immutable (kotlin-semantic)
//!
//! A check of the second pass (`types`), on Error Prone's `@Immutable` (resolved to
//! `com.google.errorprone.annotations.Immutable`, through imports, aliases and typealiases: another
//! class of that name, or one that does not resolve, is not it). For a named Kotlin class that
//! carries it, or inherits it from a class it extends (the annotation is `@Inherited`; lint walks
//! the superclass chain, not interfaces):
//!
//! - each field that is not final: a primary constructor's `var` parameter, and a `var` property
//!   of the class body that certainly has a backing field (not abstract, delegated or an
//!   extension; with an initializer, `lateinit`, or no accessors), unless annotated `@LazyInit`;
//! - each field (a `val`/`var` parameter, a body property with a backing field) whose type is
//!   certainly mutable: an array (a `vararg` parameter's too); one of Kotlin's types mapped to a
//!   mutable Java type (the collections, `Any`, `Number`, `CharSequence`, `Comparable`,
//!   `Throwable`, …); a project class, interface or object, or a library class or interface, that
//!   is not an enum, an annotation, a function type, a protocol buffer, one of lint's known
//!   immutable types, nor annotated `@Immutable` itself or through its superclasses; and, for a
//!   class that carries the annotation itself without `containerOf`, one of its own type
//!   parameters that is unbounded or bounded by a mutable type. A property without a written type
//!   takes the type of its initializer when that is a call, a reference or a qualified expression.
//!
//! Each report is at the whole declaration, from the comments the compiler binds to it.
//!
//! A named class, interface or object that does not carry the annotation (nor inherit it) but
//! implements an interface that does is reported at its whole declaration, naming the first such
//! interface; lint then leaves its fields alone. Enums are left to `ImmutableEnum`.
//!
//! Not ported (left to lint): anonymous classes, delegated properties (lint checks the delegate's
//! type), properties holding an anonymous object, initializers that branch, library objects and
//! value classes as field types, containers of known immutable types (`Pair<Int, List<Int>>`),
//! type parameters named in `containerOf`, bounded in a `where` clause, or of an outer or super
//! class, the fields a class inherits from superclasses that are not `@Immutable` (reported at
//! the class's name), the `@ImmutableTypeParameter` checks of calls and lambdas, and what an inner
//! or anonymous class captures.

use super::types::Typed;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::stub::{flag, DeclKind};
use crate::sem::ty::{self, Ty};
use crate::sem::Cls;
use crate::classpath as cp;
use crate::sem::fx::FxMap;

pub const IMPLEMENTED: bool = true;

pub static IMMUTABLE: RuleMeta = RuleMeta {
    id: "Immutable",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&IMMUTABLE];

pub static UNPORTED: &[(&str, &str)] = &[];

const IMM: &str = "com.google.errorprone.annotations.Immutable";
const IMM_TYPE_PARAM: &str = "com.google.errorprone.annotations.ImmutableTypeParameter";
const LAZY_INIT: &str = "com.google.errorprone.annotations.concurrent.LazyInit";

/// `ImmutableDetector.KNOWN_IMMUTABLE`: trusted without being looked into. Sorted (bytewise), for
/// `binary_search`.
const KNOWN_IMMUTABLE: &[&str] = &[
    "android.net.Uri",
    "android.util.Size",
    "com.google.common.base.CharMatcher",
    "com.google.common.base.Converter",
    "com.google.common.base.Joiner",
    "com.google.common.base.Optional",
    "com.google.common.base.Splitter",
    "com.google.common.collect.ContiguousSet",
    "com.google.common.collect.ImmutableBiMap",
    "com.google.common.collect.ImmutableCollection",
    "com.google.common.collect.ImmutableList",
    "com.google.common.collect.ImmutableListMultimap",
    "com.google.common.collect.ImmutableMap",
    "com.google.common.collect.ImmutableMultimap",
    "com.google.common.collect.ImmutableMultiset",
    "com.google.common.collect.ImmutableRangeMap",
    "com.google.common.collect.ImmutableRangeSet",
    "com.google.common.collect.ImmutableSet",
    "com.google.common.collect.ImmutableSetMultimap",
    "com.google.common.collect.ImmutableSortedMap",
    "com.google.common.collect.ImmutableSortedMultiset",
    "com.google.common.collect.ImmutableSortedSet",
    "com.google.common.collect.ImmutableTable",
    "com.google.common.collect.Range",
    "com.google.common.graph.ImmutableGraph",
    "com.google.common.graph.ImmutableNetwork",
    "com.google.common.graph.ImmutableValueGraph",
    "com.google.common.hash.HashCode",
    "com.google.common.io.BaseEncoding",
    "com.google.common.net.MediaType",
    "com.google.common.primitives.UnsignedInteger",
    "com.google.common.primitives.UnsignedLong",
    "com.google.protobuf.ByteString",
    "com.google.protobuf.Descriptors.Descriptor",
    "com.google.protobuf.Descriptors.EnumDescriptor",
    "com.google.protobuf.Descriptors.EnumValueDescriptor",
    "com.google.protobuf.Descriptors.FieldDescriptor",
    "com.google.protobuf.Descriptors.FileDescriptor",
    "com.google.protobuf.Descriptors.OneofDescriptor",
    "com.google.protobuf.Descriptors.ServiceDescriptor",
    "com.google.protobuf.Extension",
    "com.google.protobuf.ExtensionRegistry.ExtensionInfo",
    "com.google.protobuf.GeneratedMessage",
    "com.google.protobuf.Parser",
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Class",
    "java.lang.Double",
    "java.lang.Enum",
    "java.lang.Float",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.String",
    "java.lang.Void",
    "java.lang.annotation.Annotation",
    "java.lang.invoke.MethodHandle",
    "java.math.BigDecimal",
    "java.math.BigInteger",
    "java.net.Inet4Address",
    "java.net.Inet6Address",
    "java.net.InetAddress",
    "java.net.URI",
    "java.net.http.HttpClient",
    "java.nio.ByteOrder",
    "java.nio.charset.Charset",
    "java.nio.file.Path",
    "java.nio.file.WatchEvent",
    "java.nio.file.attribute.AclEntry",
    "java.nio.file.attribute.FileTime",
    "java.time.Clock",
    "java.time.Duration",
    "java.time.Instant",
    "java.time.LocalDate",
    "java.time.LocalDateTime",
    "java.time.LocalTime",
    "java.time.MonthDay",
    "java.time.OffsetDateTime",
    "java.time.OffsetTime",
    "java.time.Period",
    "java.time.Year",
    "java.time.YearMonth",
    "java.time.ZoneId",
    "java.time.ZoneOffset",
    "java.time.ZonedDateTime",
    "java.time.chrono.AbstractChronology",
    "java.time.chrono.ChronoLocalDate",
    "java.time.chrono.ChronoLocalDateTime",
    "java.time.chrono.ChronoPeriod",
    "java.time.chrono.ChronoZonedDateTime",
    "java.time.chrono.Chronology",
    "java.time.chrono.Era",
    "java.time.chrono.HijrahChronology",
    "java.time.chrono.HijrahDate",
    "java.time.chrono.IsoChronology",
    "java.time.chrono.JapaneseChronology",
    "java.time.chrono.JapaneseDate",
    "java.time.chrono.JapaneseEra",
    "java.time.chrono.MinguoChronology",
    "java.time.chrono.MinguoDate",
    "java.time.chrono.ThaiBuddhistChronology",
    "java.time.chrono.ThaiBuddhistDate",
    "java.time.format.DateTimeFormatter",
    "java.time.format.DecimalStyle",
    "java.time.temporal.TemporalField",
    "java.time.temporal.TemporalUnit",
    "java.time.temporal.ValueRange",
    "java.time.temporal.WeekFields",
    "java.time.zone.ZoneOffsetTransition",
    "java.time.zone.ZoneOffsetTransitionRule",
    "java.time.zone.ZoneRules",
    "java.time.zone.ZoneRulesProvider",
    "java.util.AbstractMap.SimpleImmutableEntry",
    "java.util.Locale",
    "java.util.Optional",
    "java.util.OptionalDouble",
    "java.util.OptionalInt",
    "java.util.OptionalLong",
    "java.util.UUID",
    "java.util.regex.Pattern",
    "kotlin.Lazy",
    "kotlin.Pair",
    "kotlin.Triple",
    "kotlin.UByte",
    "kotlin.UInt",
    "kotlin.ULong",
    "kotlin.UShort",
    "kotlin.Unit",
    "kotlin.jvm.internal.LongCompanionObject",
    "kotlin.jvm.internal.StringCompanionObject",
    "kotlin.ranges.IntRange",
    "kotlin.ranges.LongRange",
    "kotlin.ranges.UIntRange",
    "kotlin.ranges.ULongRange",
    "kotlin.reflect.KClass",
    "kotlin.text.Regex",
    "kotlin.time.Duration",
];

/// Kotlin's types that are a mutable Java type to lint (light classes map them), by the name
/// lint's message gives that type.
const MAPPED_MUTABLE: &[(&str, &str)] = &[
    ("kotlin.Any", "Object"),
    ("kotlin.Number", "Number"),
    ("kotlin.CharSequence", "CharSequence"),
    ("kotlin.Comparable", "Comparable"),
    ("kotlin.Throwable", "Throwable"),
    ("kotlin.Cloneable", "Cloneable"),
    ("kotlin.collections.Iterable", "Iterable"),
    ("kotlin.collections.MutableIterable", "Iterable"),
    ("kotlin.collections.Iterator", "Iterator"),
    ("kotlin.collections.MutableIterator", "Iterator"),
    ("kotlin.collections.ListIterator", "ListIterator"),
    ("kotlin.collections.Map.Entry", "Entry"),
    ("kotlin.collections.Collection", "Collection"),
    ("kotlin.collections.MutableCollection", "Collection"),
    ("kotlin.collections.List", "List"),
    ("kotlin.collections.MutableList", "List"),
    ("kotlin.collections.Set", "Set"),
    ("kotlin.collections.MutableSet", "Set"),
    ("kotlin.collections.Map", "Map"),
    ("kotlin.collections.MutableMap", "Map"),
    ("kotlin.text.StringBuilder", "StringBuilder"),
    ("java.lang.StringBuilder", "StringBuilder"),
];

/// Kotlin's array classes: a field of one is an array to lint (the unsigned ones are arrays of
/// their signed kinds).
const ARRAYS: &[&str] = &[
    "kotlin.Array",
    "kotlin.IntArray",
    "kotlin.LongArray",
    "kotlin.ShortArray",
    "kotlin.ByteArray",
    "kotlin.CharArray",
    "kotlin.BooleanArray",
    "kotlin.FloatArray",
    "kotlin.DoubleArray",
    "kotlin.UIntArray",
    "kotlin.ULongArray",
    "kotlin.UShortArray",
    "kotlin.UByteArray",
];

#[derive(Default)]
pub struct Check;

/// The annotation, as `Typed::any_may_be_annotated` and the prefetch of `wanted_annotations` ask
/// for it.
const IMM_ANNS: &[&str] = &[IMM];

/// How many hops `chain_annotated` walks up a superclass chain before it gives up.
const CHAIN_LIMIT: u32 = 64;

/// What `chain_annotated` found walking up from a class: the answer, and the hop (counted from
/// that class) that decided it. A walk that reaches the class `h` hops after its own start
/// gets the same answer only while `h + hop` is within `CHAIN_LIMIT`; beyond it, `None`.
#[derive(Clone, Copy)]
struct ChainEnd {
    answer: Option<bool>,
    hop: u32,
}

/// What a worker has worked out about classes, by `Sem::class_key`, so that each is asked of
/// the class (its annotations, its superclass…) once. Where the project declares a name more
/// than once, a name means what the file asking sees, and the answers are kept for one file.
#[derive(Default)]
pub(crate) struct Memo {
    file: Option<u32>,
    has_imm: FxMap<Box<str>, Option<bool>>,
    superclass: FxMap<Box<str>, Option<Option<Box<str>>>>,
    chain: FxMap<Box<str>, ChainEnd>,
    mutable: FxMap<Box<str>, bool>,
}

fn memo<'c>(cx: &'c mut Typed) -> &'c mut Memo {
    let (file, per_file) = (cx.sem.fs.file, cx.sem.w.has_ambiguous());
    let m = cx.immutable_memo();
    if per_file && m.file != Some(file) {
        *m = Memo { file: Some(file), ..Memo::default() };
    }
    m
}

/// Whether `@Immutable` is a class the project or the libraries have.
fn has_immutable(cx: &mut Typed) -> bool {
    // Declared more than once in the project: what it is depends on the file.
    if cx.sem.w.is_ambiguous(IMM) {
        return cx.sem.class(IMM).is_some();
    }
    if let Some(&known) = cx.shared().has_immutable.get() {
        return known;
    }
    let found = cx.sem.class(IMM).is_some();
    let _ = cx.shared().has_immutable.set(found);
    found
}

/// Whether a declaration carries `@Immutable`: `Some(true)` if one of its annotations is it,
/// `Some(false)` if all of them resolve and none is, `None` if that is not known. The second
/// value: the annotation has arguments (`containerOf = …`).
fn own_annotation(cx: &mut Typed, decl: u32) -> Option<(bool, bool)> {
    let f = cx.f;
    let mut ctx = None;
    let mut unknown = false;
    for e in f.annotations(decl) {
        match cx.annotation_fq_in(e, &mut ctx).as_deref() {
            Some(IMM) => {
                let args = f.tree.child(e, K::ValueArgumentList).is_some_and(|l| f.tree.first_child(l).is_some());
                return Some((true, args));
            }
            Some(_) => {}
            None => unknown = true,
        }
    }
    (!unknown).then_some((false, false))
}

/// Whether a class is annotated `@Immutable` itself (`PsiClass.getAnnotation`). `None`: not
/// known.
fn class_has_imm(cx: &mut Typed, fq: &str) -> Option<bool> {
    let key = cx.sem.class_key(fq);
    if let Some(&known) = memo(cx).has_imm.get(&*key) {
        return known;
    }
    let found = cx.class_annotations(fq).map(|anns| anns.iter().any(|a| &*a.fq == IMM));
    memo(cx).has_imm.insert(key.into(), found);
    found
}

/// `Typed::superclass`, kept.
fn superclass(cx: &mut Typed, fq: &str) -> Option<Option<Box<str>>> {
    let key = cx.sem.class_key(fq);
    if let Some(known) = memo(cx).superclass.get(&*key) {
        return known.clone();
    }
    let found = cx.superclass(fq);
    memo(cx).superclass.insert(key.into(), found.clone());
    found
}

/// `hasDirectOrInheritedAnno` along a superclass chain starting at `start` (the class itself, or
/// its superclass): whether one of them carries `@Immutable`. `None`: not known. What it finds
/// is kept for each class it walks through.
fn chain_annotated(cx: &mut Typed, start: Option<&str>) -> Option<bool> {
    let Some(start) = start else { return Some(false) };
    // The classes walked through, by key, the start first.
    let mut walked: Vec<Box<str>> = Vec::new();
    let mut cur: Box<str> = start.into();
    let mut hop = 0;
    let end = loop {
        let key: Box<str> = cx.sem.class_key(&cur).into();
        if let Some(&e) = memo(cx).chain.get(&key) {
            break if hop + e.hop <= CHAIN_LIMIT { ChainEnd { answer: e.answer, hop: hop + e.hop } } else { ChainEnd { answer: None, hop: CHAIN_LIMIT + 1 } };
        }
        walked.push(key);
        if matches!(&*cur, "kotlin.Any" | "java.lang.Object") {
            break ChainEnd { answer: Some(false), hop };
        }
        match class_has_imm(cx, &cur) {
            Some(false) => {}
            answer => break ChainEnd { answer, hop },
        }
        if hop + 1 > CHAIN_LIMIT {
            break ChainEnd { answer: None, hop: CHAIN_LIMIT + 1 };
        }
        match superclass(cx, &cur) {
            Some(Some(s)) => cur = s,
            Some(None) => break ChainEnd { answer: Some(false), hop: hop + 1 },
            None => break ChainEnd { answer: None, hop: hop + 1 },
        }
        hop += 1;
    };
    let m = memo(cx);
    if end.hop <= CHAIN_LIMIT {
        for (k, key) in (0..).zip(walked) {
            m.chain.insert(key, ChainEnd { answer: end.answer, hop: end.hop - k });
        }
    } else if let Some(key) = walked.into_iter().next() {
        // Given up on: from the start, the answer is out of reach; from a class further up, it
        // may not be.
        m.chain.insert(key, end);
    }
    end.answer
}

/// Whether a supertype is a class (rather than an interface). `None`: not known.
fn is_class_kind(cx: &mut Typed, fq: &str) -> Option<bool> {
    Some(match cx.sem.class(fq)? {
        Cls::Proj(id) => !matches!(cx.sem.w.decl(id).kind, DeclKind::Interface | DeclKind::AnnotationClass),
        Cls::Lib(l) => !matches!(l.kind, cp::ClassKind::Interface | cp::ClassKind::AnnotationClass),
    })
}

/// A supertype that makes a class safe to lint whatever it holds: a function type
/// (`isInheritor(kotlin.Function)`), an annotation, or a protocol buffer (left alone).
fn trusted_super(fq: &str) -> bool {
    fq == "kotlin.Function"
        || ty::is_fn_class(fq)
        || fq.starts_with("kotlin.jvm.functions.")
        || matches!(fq, "kotlin.Annotation" | "java.lang.annotation.Annotation")
        || fq.starts_with("com.google.protobuf.")
        || fq.starts_with("com.google.io.protocol.")
}

/// Whether `SafetyAnalyzer.isMarkedSafe` is certainly false for a class: it is mutable to lint.
/// `false` when it is marked safe, or that is not known or not modelled. Kept for the worker.
fn mutable_class(cx: &mut Typed, fq: &str) -> bool {
    // Whatever else holds of it, one of lint's known immutable types is not mutable.
    if KNOWN_IMMUTABLE.binary_search(&fq).is_ok() {
        return false;
    }
    let key = cx.sem.class_key(fq);
    if let Some(&known) = memo(cx).mutable.get(&*key) {
        return known;
    }
    let found = mutable_class_uncached(cx, fq) == Some(true);
    memo(cx).mutable.insert(key.into(), found);
    found
}

/// `mutable_class` worked out, for a class not in `KNOWN_IMMUTABLE`: `Some(true)` when it is
/// mutable to lint, `Some(false)` when it is marked safe, `None` when that is not known or not
/// modelled.
fn mutable_class_uncached(cx: &mut Typed, fq: &str) -> Option<bool> {
    match cx.sem.class(fq)? {
        Cls::Proj(id) => {
            let d = cx.sem.w.decl(id);
            match d.kind {
                DeclKind::EnumClass | DeclKind::AnnotationClass => return Some(false),
                DeclKind::Class | DeclKind::Interface | DeclKind::Object => {}
                _ => return None,
            }
            if d.flags & (flag::VALUE | flag::EXPECT) != 0 {
                return None;
            }
        }
        Cls::Lib(l) => {
            if l.origin == cp::Origin::Builtin {
                return None;
            }
            match l.kind {
                cp::ClassKind::EnumClass | cp::ClassKind::AnnotationClass => return Some(false),
                cp::ClassKind::Class | cp::ClassKind::Interface => {}
                _ => return None,
            }
            if l.flags & cp::class_flags::VALUE != 0 {
                return None;
            }
        }
    }
    if chain_annotated(cx, Some(fq))? {
        return Some(false);
    }
    let lin = cx.sem.lin(fq);
    if !lin.complete {
        return None;
    }
    for t in &lin.items {
        let sfq = ty::fq_of(t)?;
        if trusted_super(sfq) {
            return None;
        }
    }
    Some(true)
}

/// What lint says of a field of type `t` (after "field C.x "), when it certainly reports it.
/// `tparams`: the class's own type parameters lint cannot take as immutable.
fn unsafe_type(cx: &mut Typed, t: &Ty, tparams: &[&[u8]]) -> Option<String> {
    match t {
        Ty::Param { name, .. } => tparams.contains(&name.as_bytes()).then(|| format!("is of generic type {name} which is not guaranteed to be immutable")),
        Ty::Class { fq, .. } => {
            if ARRAYS.contains(&&**fq) {
                return Some("is an array which is mutable".into());
            }
            if let Some((_, java)) = MAPPED_MUTABLE.iter().find(|(k, _)| *k == &**fq) {
                return Some(format!("is of type {java} which is mutable"));
            }
            if mutable_class(cx, fq) {
                let simple = fq.rsplit('.').next().unwrap_or(fq);
                return Some(format!("is of type {simple} which is mutable"));
            }
            None
        }
        Ty::Unknown => None,
    }
}

/// Whether a body property certainly has a backing field: an initializer, `lateinit`, or no
/// accessor at all (assigned in an `init` block or a constructor). One with accessors and neither
/// is left alone: without an initializer, lint's light class may have no field for it.
fn has_backing_field(f: &KtFile, prop: u32) -> bool {
    psi::initializer(f, prop).is_some() || f.has_modifier(prop, Soft::Lateinit) || !f.tree.children(prop).any(|c| f.tree.k(c) == K::PropertyAccessor)
}

/// Whether a var's annotations make lint take its field as final (`@LazyInit`), or are not known.
fn lazy_init_or_unknown(cx: &mut Typed, decl: u32) -> bool {
    let f = cx.f;
    let mut ctx = None;
    for e in f.annotations(decl) {
        match cx.annotation_fq_in(e, &mut ctx).as_deref() {
            Some(fq) if fq != LAZY_INIT => {}
            _ => return true,
        }
    }
    false
}

fn unparen(f: &KtFile, mut e: u32) -> u32 {
    while f.tree.k(e) == K::Parenthesized {
        match f.tree.first_child(e) {
            Some(i) => e = i,
            None => break,
        }
    }
    e
}

/// The type of a field: its written type, else that of an initializer whose type is not in
/// doubt (a call, a reference, a qualified expression: not an object literal, nor a branch).
fn field_type(cx: &mut Typed, decl: u32) -> Ty {
    let f = cx.f;
    if let Some(tr) = psi::declared_type(f, decl) {
        return cx.sem.type_of_ref(tr);
    }
    if f.tree.k(decl) != K::Property {
        return Ty::Unknown;
    }
    let Some(init) = psi::initializer(f, decl) else { return Ty::Unknown };
    let init = unparen(f, init);
    if !matches!(f.tree.k(init), K::Call | K::DotQualified | K::SafeQualified | K::NameRef) {
        return Ty::Unknown;
    }
    match cx.sem.type_of(init) {
        // A type parameter's name is only that of the class's when written.
        Ty::Param { .. } => Ty::Unknown,
        t => t,
    }
}

/// `checkFieldSafety` for one field of `class` (named `cname`).
fn check_field(cx: &mut Typed, decl: u32, cname: &[u8], tparams: &[&[u8]], out: &mut Sink) {
    let f = cx.f;
    let Some(name) = f.name(decl) else { return };
    let report = |out: &mut Sink, tail: &str| {
        let (cname, name) = (String::from_utf8_lossy(cname), String::from_utf8_lossy(name));
        out.report(&IMMUTABLE, decl, psi::psi_start(f, decl), format!("{cname} is annotated as immutable, but field {cname}.{name} {tail}"));
    };
    if f.own_token(decl, T::Var).is_some() && !lazy_init_or_unknown(cx, decl) {
        report(out, "is not final");
    }
    // A `vararg` property's field is an array.
    let tail = if f.has_modifier(decl, Soft::Vararg) {
        Some("is an array which is mutable".to_string())
    } else {
        let t = field_type(cx, decl);
        unsafe_type(cx, &t, tparams)
    };
    if let Some(tail) = tail {
        report(out, &tail);
    }
}

/// Whether `check_fields` may find a field in a declaration: a class with a primary
/// constructor's `val`/`var` parameter, or a property in its body.
fn may_have_fields(f: &KtFile, class: u32) -> bool {
    let tree = f.tree;
    tree.k(class) == K::Class
        && (tree.child(class, K::PrimaryConstructor).is_some_and(|pc| psi::value_params(f, pc).any(|p| f.own_token(p, T::Var).is_some() || f.own_token(p, T::Val).is_some()))
            || psi::members(f, class).any(|m| tree.k(m) == K::Property))
}

/// `checkClass`'s fields: the class's own (the primary constructor's properties and the body's
/// properties with a backing field).
fn check_fields(cx: &mut Typed, class: u32, cname: &[u8], tparams: &[&[u8]], out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    if let Some(pc) = tree.child(class, K::PrimaryConstructor) {
        for p in psi::value_params(f, pc) {
            if f.own_token(p, T::Var).is_none() && f.own_token(p, T::Val).is_none() {
                continue;
            }
            check_field(cx, p, cname, tparams, out);
        }
    }
    for p in psi::members(f, class).filter(|&m| tree.k(m) == K::Property) {
        if psi::receiver_type(f, p).is_some()
            || tree.child(p, K::PropertyDelegate).is_some()
            || f.has_modifier(p, Soft::Abstract)
            || f.has_modifier(p, Soft::Expect)
            || f.has_modifier(p, Soft::Const)
            || !has_backing_field(f, p)
        {
            continue;
        }
        check_field(cx, p, cname, tparams, out);
    }
}

/// The class's own type parameters lint reports a field of (`isSafelyBounded` is false): those
/// without a bound or bounded by a mutable type, not annotated `@ImmutableTypeParameter`, when the
/// class's own `@Immutable` names no `containerOf`, and not bounded in a `where` clause.
fn open_tparams<'a>(cx: &mut Typed<'_, 'a>, class: u32) -> Vec<&'a [u8]> {
    let f = cx.f;
    let tree = f.tree;
    // Those a `where` clause bounds are left alone.
    let constrained: Vec<&[u8]> = match tree.child(class, K::TypeConstraintList) {
        Some(w) => tree.children(w).filter(|&c| tree.k(c) == K::TypeConstraint).filter_map(|c| tree.child(c, K::NameRef)).map(|r| f.text(r)).collect(),
        None => Vec::new(),
    };
    let Some(list) = tree.child(class, K::TypeParameterList) else { return Vec::new() };
    let mut out = Vec::new();
    for tp in tree.children(list).filter(|&tp| tree.k(tp) == K::TypeParameter) {
        let Some(name) = f.name(tp) else { continue };
        if constrained.contains(&name) {
            continue;
        }
        let mut ctx = None;
        if f.annotations(tp).any(|e| cx.annotation_fq_in(e, &mut ctx).is_none_or(|fq| &*fq == IMM_TYPE_PARAM)) {
            continue;
        }
        let open = match tree.child(tp, K::TypeReference) {
            None => true,
            Some(tr) => {
                let t = cx.sem.type_of_ref(tr);
                matches!(t, Ty::Class { .. }) && unsafe_type(cx, &t, &[]).is_some()
            }
        };
        if open {
            out.push(name);
        }
    }
    out
}

fn check_class(cx: &mut Typed, n: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let kind = tree.k(n);
    let anonymous = kind == K::ObjectDeclaration && tree.parent_of(n).is_some_and(|p| tree.k(p) == K::ObjectLiteral);
    if anonymous || (kind == K::Class && psi::is_enum(f, n)) {
        return;
    }
    // Without a supertype, only a class's own annotation and fields can be reported.
    let has_supers = tree.child(n, K::SuperTypeList).is_some();
    if !has_supers && (f.annotations(n).next().is_none() || !may_have_fields(f, n)) {
        return;
    }
    // Nothing in the project or the libraries can carry `@Immutable`.
    if !cx.any_may_be_annotated(IMM_ANNS) || !has_immutable(cx) {
        return;
    }
    let Some((direct, args)) = own_annotation(cx, n) else { return };
    let fields = kind == K::Class
        && !psi::is_interface(f, n)
        && !f.has_modifier(n, Soft::Annotation)
        && !f.has_modifier(n, Soft::Value)
        && !f.has_modifier(n, Soft::Inline)
        && !f.has_modifier(n, Soft::Expect);
    // A companion object without a name is `Companion`; only a class's fields are looked into.
    let cname = f.name(n).unwrap_or_default();
    let fields = fields && !cname.is_empty();
    if direct {
        if fields {
            let tparams = if args { Vec::new() } else { open_tparams(cx, n) };
            check_fields(cx, n, cname, &tparams, out);
        }
        return;
    }
    let (supers, complete) = cx.sem.node_supers(n);
    if supers.is_empty() || !complete {
        return;
    }
    let mut kinds: Vec<(&str, bool)> = Vec::with_capacity(supers.len());
    for t in &supers {
        let Some(fq) = ty::fq_of(t) else { return };
        let Some(class) = is_class_kind(cx, fq) else { return };
        kinds.push((fq, class));
    }
    let superclass = kinds.iter().find(|(_, c)| *c).map(|&(fq, _)| fq);
    let Some(inherited) = chain_annotated(cx, superclass) else { return };
    if inherited {
        if fields {
            check_fields(cx, n, cname, &[], out);
        }
        return;
    }
    // `node.supers`: the superclass (not annotated, as seen), then the interfaces in order.
    for &(fq, class) in &kinds {
        if class {
            continue;
        }
        match class_has_imm(cx, fq) {
            Some(true) => {
                let at = psi::psi_start(f, n);
                out.report(&IMMUTABLE, n, at, format!("Class extends @Immutable type {fq}, but is not annotated as immutable"));
                return;
            }
            Some(false) => {}
            None => return,
        }
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Class, K::ObjectDeclaration]
    }

    fn wanted_annotations(&self) -> &'static [&'static [&'static str]] {
        &[IMM_ANNS]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        check_class(cx, n, out);
    }
}

#[cfg(test)]
mod tests {
    use super::KNOWN_IMMUTABLE;

    #[test]
    fn known_immutable_is_sorted() {
        assert!(KNOWN_IMMUTABLE.windows(2).all(|w| w[0] < w[1]), "KNOWN_IMMUTABLE must stay sorted for binary_search");
    }
}
