//! Tests of the readers on data made here, and of the whole on jars: the Kotlin standard library,
//! kotlinx-coroutines and a JDK's `java.base.jmod` from the list `GREENLIGHT_TEST_CLASSPATH` names,
//! else from this machine's Gradle cache and JDKs; an Android SDK's `android.jar` and an `aar` from
//! the Gradle cache. A test whose jars are not there says so and passes without checking anything,
//! except where the libraries are required (`CI`, `GREENLIGHT_REQUIRE_CLASSPATH`): then the
//! standard library, coroutines and `java.base` must be there, and a missing one fails.

use super::java_sig::{JavaNames, Sig};
use super::zip::{crc32, Store, Zip};
use super::*;
use std::path::{Path, PathBuf};

#[path = "ann_tests.rs"]
mod ann_tests;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

/// 408 bytes of text, and their deflate as a dynamic block (zlib, level 9).
fn sample_text() -> Vec<u8> {
    let mut t = b"The quick brown fox jumps over the lazy dog. ".repeat(3);
    t.extend(b"Pack my box with five dozen liquor jugs; how vexingly quick daft zebras jump! 0123456789 ".repeat(2));
    t.extend(32u8..127);
    t
}

const SAMPLE_DEFLATED: &str = "b58d6952c2401805aff2a12082c8228a222eac02a2801a0454c00999240349864cf6009edd298b2a4fc0efeed74f5031980e\
992f4164d43340a63e2c1c7d65017531039b630d850148544983b037b98fb8a7072072c923b60a3271314721364023a64319df2a560954ea818b7d62285ab0cb4b48b6\
21c42243d6df4104b2b9b3fcf945e1f2aab8bf30440e0ea3b1a3f8712279923a4d67fed175e9e6f6eebe5ca9d6ea8d8766abfdd8797aeef6fa2faf6fc2e07d381a7f7c\
7e4da6b36f24ce252c2b2a592c35dda02b9359b6e37a7e10ae37db9f5f";

#[test]
fn inflate_blocks() {
    let inflate = |src: &[u8], len: usize| {
        let mut out = vec![0u8; len];
        super::inflate::inflate(src, &mut out).map(|n| out[..n].to_vec())
    };
    // A fixed block, a stored block, a dynamic block.
    assert_eq!(inflate(&hex("4b4c4a0600"), 3).unwrap(), b"abc");
    assert_eq!(inflate(&hex("010c00f3ff73746f726564206279746573"), 12).unwrap(), b"stored bytes");
    let text = sample_text();
    assert_eq!(inflate(&hex(SAMPLE_DEFLATED), text.len()).unwrap(), text);
    assert_eq!(crc32(&text), 2531089497);
    // Too little room, and input that stops short, are errors, not panics.
    assert!(inflate(&hex(SAMPLE_DEFLATED), text.len() - 1).is_err());
    let deflated = hex(SAMPLE_DEFLATED);
    for cut in 0..deflated.len() {
        assert!(inflate(&deflated[..cut], text.len()).is_err(), "cut at {cut}");
    }
    // Nor does garbage panic.
    for seed in 0..200u32 {
        let junk: Vec<u8> = (0..64u32).map(|i| (seed.wrapping_mul(2654435761).wrapping_add(i * 40503) >> 7) as u8).collect();
        let _ = inflate(&junk, 256);
    }
}

/// A zip of `files` (name, contents, and the deflated form if it is to be stored deflated), with
/// `prefix` before it as a jmod has its header.
fn zip_of(prefix: &[u8], files: &[(&str, &[u8], Option<&[u8]>)]) -> Vec<u8> {
    let mut out = prefix.to_vec();
    let mut directory = Vec::new();
    for (name, data, deflated) in files {
        let stored = deflated.unwrap_or(data);
        let offset = (out.len() - prefix.len()) as u32;
        let mut common = Vec::new();
        common.extend(20u16.to_le_bytes());
        common.extend(0u16.to_le_bytes());
        common.extend(if deflated.is_some() { 8u16 } else { 0u16 }.to_le_bytes());
        common.extend([0u8; 4]);
        common.extend(crc32(data).to_le_bytes());
        common.extend((stored.len() as u32).to_le_bytes());
        common.extend((data.len() as u32).to_le_bytes());
        common.extend((name.len() as u16).to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        // A local extra field the directory does not mention.
        out.extend(4u16.to_le_bytes());
        out.extend(name.as_bytes());
        out.extend([0xca, 0xfe, 0, 0]);
        out.extend(stored.iter());
        directory.extend(b"PK\x01\x02");
        directory.extend(20u16.to_le_bytes());
        directory.extend(&common);
        directory.extend([0u8; 12]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let at = (out.len() - prefix.len()) as u32;
    out.extend(&directory);
    out.extend(b"PK\x05\x06");
    out.extend([0u8; 4]);
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((directory.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

#[test]
fn zip_entries() {
    let text = sample_text();
    let deflated = hex(SAMPLE_DEFLATED);
    let files: [(&str, &[u8], Option<&[u8]>); 2] = [("a/Plain.class", b"plain", None), ("a/b/Text.class", &text, Some(&deflated))];
    for prefix in [&b""[..], b"JM\x01\x00"] {
        let zip = Zip::open(Store::Mem(zip_of(prefix, &files))).unwrap();
        let entries: Vec<(u32, Vec<u8>)> = zip.entries().map(|(at, name)| (at, name.to_vec())).collect();
        assert_eq!(entries.iter().map(|(_, n)| &n[..]).collect::<Vec<_>>(), [&b"a/Plain.class"[..], b"a/b/Text.class"]);
        let mut inflated = 0;
        assert_eq!(zip.read(entries[0].0, &mut inflated).unwrap(), b"plain");
        assert_eq!(zip.read(entries[1].0, &mut inflated).unwrap(), text);
        assert_eq!(inflated, text.len() as u64);
        assert_eq!(zip.entry(entries[1].0).crc, crc32(&text));
    }
    assert!(Zip::open(Store::Mem(b"not a zip at all, but long enough to hold an end record".to_vec())).is_err());
    assert!(Zip::open(Store::Mem(Vec::new())).is_err());
}

#[test]
fn bit_encoding() {
    use super::kotlin_metadata::decode_bits;
    let data: Vec<u8> = (0..=255u8).chain([0, 0, 127, 128, 255]).collect();
    // Since 1.4: a zero character, then a character per byte, in modified UTF-8.
    let mut utf8 = vec![0xc0, 0x80];
    for &b in &data {
        match b {
            0 => utf8.extend([0xc0, 0x80]),
            1..=127 => utf8.push(b),
            _ => utf8.extend([0xc0 | b >> 6, 0x80 | b & 0x3f]),
        }
    }
    let (first, second) = utf8.split_at(100);
    assert_eq!(decode_bits(&[first, second]).unwrap(), data);
    // Before: seven bits a character, each plus one (so 0x7f is the zero, as two bytes).
    let mut bits = Vec::new();
    for &b in &data {
        bits.extend((0..8).map(|i| b >> i & 1));
    }
    let seven: Vec<u8> = bits.chunks(7).map(|c| c.iter().enumerate().fold(0, |v, (i, bit)| v | bit << i)).collect();
    let mut packed = Vec::new();
    for b in seven {
        match (b + 1) & 0x7f {
            0 => packed.extend([0xc0, 0x80]),
            c => packed.push(c),
        }
    }
    assert_eq!(decode_bits(&[&packed]).unwrap(), data);
    // The same with the marker some compilers put first: U+FFFF.
    let marked = [&[0xef, 0xbf, 0xbf][..], &packed].concat();
    assert_eq!(decode_bits(&[&marked]).unwrap(), data);
}

#[test]
fn java_signatures() {
    let names = JavaNames { inner: &[], exists: &|name| name == b"a/Outer" };
    let ty = |s: &str| Sig::new(s.as_bytes(), &names).ty().unwrap().to_string();
    assert_eq!(ty("I"), "kotlin.Int");
    assert_eq!(ty("V"), "kotlin.Unit");
    assert_eq!(ty("[J"), "kotlin.LongArray!");
    assert_eq!(ty("[[Ljava/lang/String;"), "kotlin.Array<kotlin.Array<kotlin.String!>!>!");
    assert_eq!(ty("Ljava/lang/Integer;"), "kotlin.Int!");
    assert_eq!(ty("Ljava/util/Map<TK;+Ljava/util/List<*>;>;"), "kotlin.collections.MutableMap<K!, out kotlin.collections.MutableList<*>!>!");
    assert_eq!(ty("Ljava/util/Map$Entry<-TK;[B>;"), "kotlin.collections.MutableMap.MutableEntry<in K!, kotlin.ByteArray!>!");
    assert_eq!(ty("Lkotlin/jvm/functions/Function1<TA;TB;>;"), "((A!) -> B!)!");
    assert_eq!(ty("Lkotlin/jvm/functions/FunctionN<TR;>;"), "kotlin.jvm.functions.FunctionN<R!>!");
    // A nested class is known by the class around it being there; `$` alone says nothing.
    assert_eq!(ty("La/Outer$In;"), "a.Outer.In!");
    assert_eq!(ty("La/Other$In;"), "a.Other$In!");
    assert_eq!(ty("La/Outer<TA;>.In<TB;>;"), "a.Outer.In<B!, A!>!");
    let (params, supers) = Sig::new(b"<T:Ljava/lang/Object;U::Ljava/lang/Comparable<TU;>;:Ljava/io/Closeable;>Ljava/lang/Object;Ljava/util/List<TT;>;", &names)
        .class_sig()
        .unwrap();
    assert_eq!(params.iter().map(|p| p.to_string()).collect::<Vec<_>>(), ["T", "U : kotlin.Comparable<U!>! & java.io.Closeable!"]);
    assert_eq!(supers.iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["kotlin.Any!", "kotlin.collections.MutableList<T!>!"]);
    let (params, values, ret) = Sig::new(b"<T:Ljava/lang/Object;>(I[TT;Ljava/lang/String;)TT;^Ljava/io/IOException;", &names).method_sig().unwrap();
    assert_eq!((params.len(), values.len(), ret.to_string()), (1, 3, "T!".to_string()));
    for bad in ["", "L", "Ljava/lang/String", "Q", "[", "Ljava/util/List<", "(I", "<T:"] {
        assert!(Sig::new(bad.as_bytes(), &names).method_sig().is_err(), "{bad}");
    }
}

/// The components of a version, if it is a plain release (`2.1.20`, not `2.2.0-RC`).
fn version(name: &str) -> Option<Vec<u32>> {
    name.split('.').map(|part| part.parse().ok()).collect()
}

/// The newest jar of an artifact in the Gradle cache: `<group>/<artifact>/<version>/<hash>/<artifact>-<version>.<ext>`.
fn gradle_artifact(group: &str, artifact: &str, ext: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let dir = Path::new(&home).join(".gradle/caches/modules-2/files-2.1").join(group).join(artifact);
    let mut versions: Vec<(Vec<u32>, PathBuf)> = Vec::new();
    for v in std::fs::read_dir(dir).ok()?.flatten() {
        let name = v.file_name().to_string_lossy().into_owned();
        let Some(parsed) = version(&name) else { continue };
        let file = format!("{artifact}-{name}.{ext}");
        let found = std::fs::read_dir(v.path()).ok()?.flatten().map(|hash| hash.path().join(&file)).find(|p| p.exists());
        versions.extend(found.map(|p| (parsed, p)));
    }
    versions.sort();
    versions.pop().map(|(_, p)| p)
}

/// The entry of the `GREENLIGHT_TEST_CLASSPATH` list whose file name starts with `prefix` (and, if
/// given, ends with `suffix`).
fn listed(prefix: &str, suffix: &str) -> Option<PathBuf> {
    crate::test_support::classpath_entries()
        .into_iter()
        .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix) && n.to_string_lossy().ends_with(suffix)))
}

/// Says why the jar is missing (failing where the libraries are required), and gives `None`.
fn missing<T>(what: &str, needed: bool) -> Option<T> {
    crate::test_support::skipped("classpath tests", &format!("no {what}"), needed);
    None
}

fn stdlib() -> Option<PathBuf> {
    listed("kotlin-stdlib-", ".jar")
        .or_else(|| gradle_artifact("org.jetbrains.kotlin", "kotlin-stdlib", "jar"))
        .or_else(|| missing("kotlin-stdlib jar in GREENLIGHT_TEST_CLASSPATH or the Gradle cache", true))
}

fn coroutines_jar() -> Option<PathBuf> {
    listed("kotlinx-coroutines-core-jvm-", ".jar")
        .or_else(|| gradle_artifact("org.jetbrains.kotlinx", "kotlinx-coroutines-core-jvm", "jar"))
        .or_else(|| missing("kotlinx-coroutines-core-jvm jar in GREENLIGHT_TEST_CLASSPATH or the Gradle cache", true))
}

/// `android.jar` of the newest installed platform.
fn android_jar() -> Option<PathBuf> {
    let found = android_jar_in_sdk();
    found.or_else(|| missing("Android SDK platform (ANDROID_HOME, or ~/Library/Android/sdk)", false))
}

fn android_jar_in_sdk() -> Option<PathBuf> {
    let sdk = match std::env::var_os("ANDROID_HOME") {
        Some(home) => PathBuf::from(home),
        None => Path::new(&std::env::var_os("HOME")?).join("Library/Android/sdk"),
    };
    let mut platforms: Vec<(Vec<u32>, PathBuf)> = Vec::new();
    for p in std::fs::read_dir(sdk.join("platforms")).ok()?.flatten() {
        let name = p.file_name().to_string_lossy().into_owned();
        let jar = p.path().join("android.jar");
        if let Some(v) = name.strip_prefix("android-").and_then(version).filter(|_| jar.exists()) {
            platforms.push((v, jar));
        }
    }
    platforms.sort();
    platforms.pop().map(|(_, p)| p)
}

fn java_base() -> Option<PathBuf> {
    listed("java.base", ".jmod")
        .or_else(|| java_base_of_a_jdk())
        .or_else(|| missing("java.base.jmod in GREENLIGHT_TEST_CLASSPATH, JAVA_HOME or /Library/Java", true))
}

fn java_base_of_a_jdk() -> Option<PathBuf> {
    let mut homes: Vec<PathBuf> = std::env::var_os("JAVA_HOME").map(PathBuf::from).into_iter().collect();
    if let Ok(jvms) = std::fs::read_dir("/Library/Java/JavaVirtualMachines") {
        homes.extend(jvms.flatten().map(|j| j.path().join("Contents/Home")));
    }
    homes.into_iter().map(|h| h.join("jmods/java.base.jmod")).find(|p| p.exists())
}

fn shown(callables: &[Callable]) -> Vec<String> {
    let mut out: Vec<String> = callables.iter().map(|c| c.to_string()).collect();
    out.sort();
    out
}

fn class_ty(fq: &str, null: Null) -> Ty {
    Ty::Class { fq: fq.into(), args: Vec::new(), null, ext_fn: false, suspend_fn: false, flex_mut: false }
}

#[test]
fn stdlib_top_level() {
    let Some(stdlib) = stdlib() else { return };
    let cp = Jars::open(&[stdlib, PathBuf::from("/no/such.jar")]);
    assert_eq!(cp.stats().archives, 1);

    // The four `format`: on a String and on String.Companion, each with and without a Locale.
    let format = cp.callables("kotlin.text", "format");
    assert_eq!(
        shown(&format),
        [
            "inline fun kotlin.String.Companion.format(format: kotlin.String, vararg args: kotlin.Any?): kotlin.String",
            "inline fun kotlin.String.Companion.format(locale: java.util.Locale?, format: kotlin.String, vararg args: kotlin.Any?): kotlin.String",
            "inline fun kotlin.String.format(locale: java.util.Locale?, vararg args: kotlin.Any?): kotlin.String",
            "inline fun kotlin.String.format(vararg args: kotlin.Any?): kotlin.String",
        ]
    );
    let string = class_ty("kotlin.String", Null::NotNull);
    let plain = format.iter().find(|c| c.params.len() == 1 && c.receiver.as_ref() == Some(&string)).unwrap();
    assert_eq!(plain.kind, CallableKind::Fun);
    assert_eq!(plain.params[0], Param { name: "args".into(), ty: class_ty("kotlin.Any", Null::Nullable), has_default: false, vararg: true });
    assert_eq!(plain.ret, string);
    assert_ne!(plain.flags & callable_flags::PUBLIC, 0);
    assert_ne!(plain.flags & callable_flags::INLINE, 0);
    let on_companion = format.iter().find(|c| c.params.len() == 3).unwrap();
    assert_eq!(on_companion.receiver, Some(class_ty("kotlin.String.Companion", Null::NotNull)));
    assert_eq!(on_companion.params[0].ty, class_ty("java.util.Locale", Null::Nullable));
    assert_eq!(on_companion.params[1].ty, string);
    assert!(!on_companion.params[1].vararg && on_companion.params[2].vararg);

    // `apply`'s block is `T.() -> Unit`: a function type whose first argument is its receiver.
    let apply = cp.callables("kotlin", "apply");
    assert_eq!(shown(&apply), ["inline fun <T> T.apply(block: T.() -> kotlin.Unit): T"]);
    let t = Ty::Param { name: "T".into(), null: Null::NotNull };
    let arg = |ty: Ty| TyArg { variance: Variance::Inv, ty };
    let block = Ty::Class {
        fq: "kotlin.Function1".into(),
        args: vec![arg(t.clone()), arg(class_ty("kotlin.Unit", Null::NotNull))],
        null: Null::NotNull,
        ext_fn: true,
        suspend_fn: false,
        flex_mut: false,
    };
    assert_eq!(apply[0].params[0].ty, block);
    assert_eq!(apply[0].receiver, Some(t.clone()));
    assert_eq!(apply[0].type_params, [TypeParam { name: "T".into(), bounds: Vec::new(), variance: Variance::Inv }]);

    // `forEach` on an Iterable takes `(T) -> Unit`: no receiver in the function type.
    let for_each = cp.callables("kotlin.collections", "forEach");
    let on_iterable = for_each
        .iter()
        .find(|c| matches!(&c.receiver, Some(Ty::Class { fq, .. }) if &**fq == "kotlin.collections.Iterable"))
        .unwrap();
    assert_eq!(on_iterable.to_string(), "inline fun <T> kotlin.collections.Iterable<T>.forEach(action: (T) -> kotlin.Unit): kotlin.Unit");
    assert!(matches!(&on_iterable.params[0].ty, Ty::Class { fq, ext_fn: false, suspend_fn: false, .. } if &**fq == "kotlin.Function1"));

    // Defaults, type parameter bounds, properties, builtins' own functions, moved facades.
    let join = cp.callables("kotlin.collections", "joinToString");
    assert!(join.iter().all(|c| c.params.len() == 6 && c.params.iter().all(|p| p.has_default)));
    assert_eq!(shown(&cp.callables("kotlin", "arrayOf")), ["inline fun <T> arrayOf(vararg elements: T): kotlin.Array<T>"]);
    assert!(shown(&cp.callables("kotlin.collections", "lastIndex")).contains(&"val <T> kotlin.collections.List<T>.lastIndex: kotlin.Int".to_string()));
    assert!(shown(&cp.callables("kotlin.collections", "sorted"))
        .contains(&"fun <T : kotlin.Comparable<T>> kotlin.collections.Iterable<T>.sorted(): kotlin.collections.List<T>".to_string()));
    // `AutoCloseable.use` is declared in package kotlin by a class in kotlin/jdk7.
    assert!(cp.callables("kotlin", "use").iter().any(|c| c.receiver.is_some()));

    // Nothing of that name, no such package, a type alias.
    assert!(cp.callables("kotlin.text", "noSuchFunction").is_empty());
    assert!(cp.callables("no.such.pkg", "format").is_empty());
    assert!(cp.has_package("kotlin.text") && cp.has_package("kotlin") && !cp.has_package("kotlin.tex") && !cp.has_package("no.such"));
    assert_eq!(cp.typealias("kotlin.collections.ArrayList").unwrap().to_string(), "java.util.ArrayList<E>");
    assert_eq!(cp.typealias_decl("kotlin.collections.HashMap").unwrap().type_params.len(), 2);
    assert_eq!(cp.typealias("kotlin.Exception"), Some(class_ty("java.lang.Exception", Null::NotNull)));
    assert_eq!(cp.typealias("kotlin.String"), None);
    assert!(cp.has_classifier("kotlin", "String") && cp.has_classifier("kotlin", "Pair") && cp.has_classifier("kotlin", "Exception"));
    assert!(cp.has_classifier("kotlin.collections", "List") && cp.has_classifier("kotlin.collections", "ArrayList"));
    assert!(!cp.has_classifier("kotlin", "apply") && !cp.has_classifier("kotlin.collections", "Lisp"));
    assert_eq!(cp.failures(), 0);
}

#[test]
fn stdlib_classes() {
    let Some(stdlib) = stdlib() else { return };
    let cp = Jars::open(&[stdlib]);

    // Builtins: no class file has them.
    let string = cp.class("kotlin.String").unwrap();
    assert_eq!((string.kind, string.origin), (ClassKind::Class, Origin::Builtin));
    let members = shown(&string.members);
    for expected in [
        "open val length: kotlin.Int",
        "operator fun plus(other: kotlin.Any?): kotlin.String",
        "open operator fun get(index: kotlin.Int): kotlin.Char",
        "open fun subSequence(startIndex: kotlin.Int, endIndex: kotlin.Int): kotlin.CharSequence",
        "open operator fun compareTo(other: kotlin.String): kotlin.Int",
    ] {
        assert!(members.contains(&expected.to_string()), "{expected} not in {members:?}");
    }
    assert_eq!(string.companion.as_deref(), Some("Companion"));
    assert_eq!(string.supertypes.iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["kotlin.Comparable<kotlin.String>", "kotlin.CharSequence"]);
    assert_eq!(cp.class("kotlin.String.Companion").unwrap().kind, ClassKind::CompanionObject);

    let list = cp.class("kotlin.collections.List").unwrap();
    assert_eq!(list.kind, ClassKind::Interface);
    assert_eq!(list.type_params, [TypeParam { name: "E".into(), bounds: Vec::new(), variance: Variance::Out }]);
    assert_eq!(list.supertypes.iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["kotlin.collections.Collection<E>"]);
    let entry = cp.class("kotlin.collections.Map.Entry").unwrap();
    assert_eq!((entry.origin, entry.kind, entry.type_params.len()), (Origin::Builtin, ClassKind::Interface, 2));
    assert_eq!(shown(&entry.members), ["abstract val key: K", "abstract val value: V"]);
    assert!(cp.class("kotlin.collections.MutableMap.MutableEntry").is_some());
    let int = cp.class("kotlin.Int").unwrap();
    assert!(shown(&int.members).contains(&"operator fun plus(other: kotlin.Long): kotlin.Long".to_string()));
    assert_eq!(cp.class("kotlin.Any").unwrap().supertypes, []);

    // Function types' classes exist in no file at all.
    let f2 = cp.class("kotlin.Function2").unwrap();
    assert_eq!(shown(&f2.members), ["abstract operator fun invoke(p1: P1, p2: P2): R"]);
    assert_eq!(f2.type_params.len(), 3);
    assert!(cp.class("kotlin.coroutines.SuspendFunction0").is_some() && cp.class("kotlin.Function").is_some());
    assert!(cp.class("kotlin.Function01").is_none() && cp.class("kotlin.Functions").is_none());

    // Classes from class files, by their metadata.
    let pair = cp.class("kotlin.Pair").unwrap();
    assert_eq!((pair.origin, pair.kind), (Origin::Kotlin, ClassKind::Class));
    assert_ne!(pair.flags & class_flags::DATA, 0);
    assert!(shown(&pair.members).contains(&"fun copy(first: A = ..., second: B = ...): kotlin.Pair<A, B>".to_string()));
    assert!(shown(&pair.members).contains(&"constructor(first: A, second: B)".to_string()));
    let mode = cp.class("kotlin.LazyThreadSafetyMode").unwrap();
    assert_eq!(mode.kind, ClassKind::EnumClass);
    assert_eq!(mode.enum_entries.iter().map(|e| &**e).collect::<Vec<_>>(), ["SYNCHRONIZED", "PUBLICATION", "NONE"]);
    let sequence_scope = cp.class("kotlin.sequences.SequenceScope").unwrap();
    assert!(shown(&sequence_scope.members).contains(&"abstract suspend fun yield(value: T): kotlin.Unit".to_string()));
    assert_ne!(sequence_scope.flags & class_flags::ABSTRACT, 0);
    let companion = cp.class("kotlin.collections.AbstractList.Companion").unwrap();
    assert_eq!(companion.kind, ClassKind::CompanionObject);
    assert_ne!(companion.flags & class_flags::INTERNAL, 0);
    let regex = cp.class("kotlin.text.Regex").unwrap();
    assert_eq!(regex.companion.as_deref(), Some("Companion"));
    assert!(regex.nested.iter().any(|n| &**n == "Companion"));
    assert!(shown(&regex.members).iter().any(|m| m.starts_with("infix fun matches(")));
    let result = cp.class("kotlin.Result").unwrap();
    assert_ne!(result.flags & class_flags::VALUE, 0);

    // Not classes Kotlin code can name: a facade, a name that is no class, a package.
    assert!(cp.class("kotlin.text.StringsKt").is_none());
    assert!(cp.class("kotlin.text.StringsKt__StringsJVMKt").is_none());
    assert!(cp.class("kotlin.NoSuchClass").is_none() && cp.class("kotlin.text").is_none() && cp.class("").is_none());
    // Asked again, the same object.
    assert!(Arc::ptr_eq(&cp.class("kotlin.Pair").unwrap(), &pair));
    assert_eq!(cp.failures(), 0);
}

#[test]
fn java_classes() {
    let Some(jmod) = java_base() else { return };
    let cp = Jars::open(&[jmod]);
    let locale = cp.class("java.util.Locale").unwrap();
    assert_eq!((locale.origin, locale.kind), (Origin::Java, ClassKind::Class));
    let root = locale.members.iter().find(|m| &*m.name == "ROOT").unwrap();
    assert_eq!(root.kind, CallableKind::JavaField);
    assert_eq!(root.ret, class_ty("java.util.Locale", Null::Platform));
    assert_eq!(root.flags & (callable_flags::STATIC | callable_flags::PUBLIC | callable_flags::VAR), callable_flags::STATIC | callable_flags::PUBLIC);
    assert!(locale.nested.iter().any(|n| &**n == "Builder"));
    let members = shown(&locale.members);
    assert!(members.contains(&"static fun forLanguageTag(p0: kotlin.String!): java.util.Locale!".to_string()), "{members:?}");
    assert!(members.contains(&"constructor(p0: kotlin.String!, p1: kotlin.String!)".to_string())
        || members.contains(&"@Deprecated constructor(p0: kotlin.String!, p1: kotlin.String!)".to_string()));
    assert_eq!(locale.supertypes.iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["kotlin.Any", "kotlin.Cloneable", "java.io.Serializable"]);

    // Nested classes, by Kotlin's name and by the file's.
    let entry = cp.class("java.util.Map.Entry").unwrap();
    assert_eq!((&*entry.fq, entry.kind), ("java.util.Map.Entry", ClassKind::Interface));
    assert_eq!(entry.type_params.iter().map(|p| &*p.name).collect::<Vec<_>>(), ["K", "V"]);
    assert!(shown(&entry.members).contains(&"abstract fun getKey(): K!".to_string()));
    assert_eq!(cp.class("java.util.Map$Entry").unwrap().fq, entry.fq);
    let category = cp.class("java.util.Locale.Category").unwrap();
    assert_eq!(category.kind, ClassKind::EnumClass);
    assert_eq!(category.enum_entries.iter().map(|e| &**e).collect::<Vec<_>>(), ["DISPLAY", "FORMAT"]);
    assert!(shown(&category.members).contains(&"static fun valueOf(p0: kotlin.String!): java.util.Locale.Category!".to_string()));

    // Generics, arrays, varargs, mapped types.
    let list = cp.class("java.util.List").unwrap();
    let members = shown(&list.members);
    for expected in [
        "abstract fun <T> toArray(p0: kotlin.Array<T!>!): kotlin.Array<T!>!",
        "abstract fun addAll(p0: kotlin.collections.MutableCollection<out E!>!): kotlin.Boolean",
        "static fun <E> of(vararg p0: E!): kotlin.collections.MutableList<E!>!",
        "abstract fun get(p0: kotlin.Int): E!",
        "open fun sort(p0: java.util.Comparator<in E!>!): kotlin.Unit",
    ] {
        assert!(members.contains(&expected.to_string()), "{expected} not in {members:?}");
    }
    // What `List` extends depends on the JDK read: up to 20 it is `Collection`, from 21 (JEP 431)
    // `SequencedCollection`, which extends `Collection` in turn.
    let supers = list.supertypes.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    if supers == ["java.util.SequencedCollection<E!>"] {
        let sequenced = cp.class("java.util.SequencedCollection").unwrap();
        let above = sequenced.supertypes.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert_eq!(above, ["kotlin.collections.MutableCollection<E!>"]);
    } else {
        assert_eq!(supers, ["kotlin.collections.MutableCollection<E!>"]);
    }
    let string = cp.class("java.lang.String").unwrap();
    assert!(shown(&string.members).contains(&"static fun format(p0: kotlin.String!, vararg p1: kotlin.Any!): kotlin.String!".to_string()));
    assert!(shown(&string.members).contains(&"open fun toCharArray(): kotlin.CharArray!".to_string()));
    assert!(string.supertypes.iter().any(|t| t.to_string() == "kotlin.Comparable<kotlin.String!>"));
    // An inner class's constructor does not take its outer instance; `Thread.State` has none.
    let itr = cp.class("java.util.AbstractList.Itr").unwrap();
    assert_ne!(itr.flags & class_flags::INNER, 0);
    assert!(shown(&itr.members).iter().any(|m| m.ends_with("constructor()")), "{:?}", shown(&itr.members));
    assert!(cp.class("java.lang.Deprecated").is_some_and(|c| c.kind == ClassKind::AnnotationClass));
    let thread = cp.class("java.lang.Thread").unwrap();
    assert!(thread.members.iter().any(|m| &*m.name == "stop" && m.flags & callable_flags::DEPRECATED != 0));
    assert!(cp.has_package("java.util") && cp.has_package("java") && cp.has_classifier("java.util", "Locale"));
    assert!(!cp.has_classifier("java.util", "Map.Entry") && !cp.has_package("classes.java.util"));
    assert_eq!(cp.failures(), 0);
}

#[test]
fn android_classes() {
    let Some(android) = android_jar() else { return };
    let cp = Jars::open(&[android]);
    let context = cp.class("android.content.Context").unwrap();
    assert_ne!(context.flags & class_flags::ABSTRACT, 0);
    // `getString(int)`: an Int in, a String out; annotated `@NonNull` in recent SDKs.
    let get_string = context.members.iter().find(|m| &*m.name == "getString" && m.params.len() == 1).unwrap();
    assert_eq!(get_string.params[0].ty, class_ty("kotlin.Int", Null::NotNull));
    assert!(matches!(&get_string.ret, Ty::Class { fq, null: Null::NotNull | Null::Platform, .. } if &**fq == "kotlin.String"));
    let formatted = context.members.iter().find(|m| &*m.name == "getString" && m.params.len() == 2).unwrap();
    assert!(formatted.params[1].vararg);
    assert!(matches!(&formatted.params[1].ty, Ty::Class { fq, .. } if &**fq == "kotlin.Any"));
    // Nullability annotations of the SDK are read: `getSystemServiceName` may return null.
    let name = context.members.iter().find(|m| &*m.name == "getSystemServiceName").unwrap();
    assert!(matches!(&name.ret, Ty::Class { null: Null::Nullable | Null::Platform, .. }));
    let view = cp.class("android.view.View").unwrap();
    assert!(view.nested.iter().any(|n| &**n == "OnClickListener"));
    assert_eq!(cp.class("android.view.View.OnClickListener").unwrap().kind, ClassKind::Interface);
    assert_eq!(cp.failures(), 0);
}

#[test]
fn coroutines() {
    let (Some(stdlib), Some(coroutines)) = (stdlib(), coroutines_jar()) else { return };
    let cp = Jars::open(&[stdlib, coroutines]);
    let launch = cp.callables("kotlinx.coroutines", "launch");
    let scope = class_ty("kotlinx.coroutines.CoroutineScope", Null::NotNull);
    let on_scope = launch.iter().find(|c| c.receiver.as_ref() == Some(&scope) && c.params.iter().any(|p| &*p.name == "context")).unwrap();
    // `block: suspend CoroutineScope.() -> Unit`.
    let block = on_scope.params.iter().find(|p| &*p.name == "block").unwrap();
    assert_eq!(block.ty.to_string(), "suspend kotlinx.coroutines.CoroutineScope.() -> kotlin.Unit");
    let arg = |ty: Ty| TyArg { variance: Variance::Inv, ty };
    let expected = Ty::Class {
        fq: "kotlin.coroutines.SuspendFunction1".into(),
        args: vec![arg(scope.clone()), arg(class_ty("kotlin.Unit", Null::NotNull))],
        null: Null::NotNull,
        ext_fn: true,
        suspend_fn: true,
        flex_mut: false,
    };
    assert_eq!(block.ty, expected);
    assert!(on_scope.params.iter().filter(|p| p.has_default).count() >= 2);
    assert_eq!(on_scope.ret, class_ty("kotlinx.coroutines.Job", Null::NotNull));
    let with_context = cp.callables("kotlinx.coroutines", "withContext");
    assert!(with_context.iter().all(|c| c.flags & callable_flags::SUSPEND != 0) && !with_context.is_empty());
    let job = cp.class("kotlinx.coroutines.Job").unwrap();
    assert_eq!(job.companion.as_deref(), Some("Key"));
    assert!(shown(&job.members).contains(&"abstract suspend fun join(): kotlin.Unit".to_string()));
    // `@Deprecated(level = HIDDEN)`, kept for old binaries: `CoroutineContext.cancel(cause: Throwable?)`
    // and a member `Job.cancel(cause: Throwable?)`, beside the ones calls see.
    let hidden = |of: &[Callable]| of.iter().filter(|c| &*c.name == "cancel" && c.flags & callable_flags::HIDDEN != 0).map(|c| c.to_string()).collect::<Vec<_>>();
    let cancel = cp.callables("kotlinx.coroutines", "cancel");
    assert!(hidden(&cancel).contains(&"@Deprecated fun kotlin.coroutines.CoroutineContext.cancel(cause: kotlin.Throwable? = ...): kotlin.Boolean".to_string()), "{:?}", shown(&cancel));
    assert!(cancel.iter().any(|c| c.flags & callable_flags::HIDDEN == 0 && c.receiver.as_ref() == Some(&scope)));
    assert!(!hidden(&job.members).is_empty() && hidden(&job.members).iter().all(|c| !c.contains("CancellationException")), "{:?}", shown(&job.members));
    assert_eq!(cp.failures(), 0);
}

/// Class files and metadata cut short or with bytes changed are errors (or decode to something
/// else), never panics: a jar may be damaged, and nothing here trusts a length it reads.
#[test]
fn damaged_input() {
    let Some(stdlib) = stdlib() else { return };
    let cp = Jars::open(&[stdlib]);
    let mut next = 12345u32;
    let mut random = move || {
        next = next.wrapping_mul(1664525).wrapping_add(1013904223);
        next >> 8
    };
    for name in ["kotlin/Pair", "kotlin/text/StringsKt__StringsJVMKt", "kotlin/collections/AbstractList", "kotlin/text/Regex$Companion"] {
        let (archive, at) = cp.find(name.as_bytes()).unwrap();
        let bytes = cp.read(archive, at).unwrap();
        assert!(cp.decode(&bytes).is_ok());
        for _ in 0..300 {
            let cut = random() as usize % bytes.len();
            let _ = cp.decode(&bytes[..cut]);
            let mut changed = bytes.clone();
            for _ in 0..1 + random() % 4 {
                let i = random() as usize % changed.len();
                changed[i] = random() as u8;
            }
            if let Ok(Decoded::Facade(part)) = cp.decode(&changed) {
                for d in part.decls().unwrap_or_default() {
                    let _ = part.callable(&d);
                }
            }
        }
    }
    // The same for a builtins file and a module file.
    for name in ["kotlin/kotlin.kotlin_builtins", "META-INF/kotlin-stdlib.kotlin_module"] {
        let archive = &cp.main.archives[0];
        let Some((at, _)) = archive.zip.entries().find(|(_, n)| *n == name.as_bytes()) else { continue };
        let bytes = cp.read(archive, at).unwrap();
        for _ in 0..200 {
            let mut changed = bytes.clone();
            changed.truncate(1 + random() as usize % bytes.len());
            let i = random() as usize % changed.len();
            changed[i] = random() as u8;
            let _ = super::kotlin_metadata::parse_module(&changed);
            if let Ok(part) = Part::from_builtins(changed) {
                for d in part.decls().unwrap_or_default() {
                    let _ = part.callable(&d);
                }
                for (_, range) in &part.classes {
                    let _ = part.class(*range, &|_| None);
                }
            }
        }
    }
}

#[test]
fn shared_between_threads() {
    fn shared<T: Send + Sync>() {}
    shared::<Classpath>();
    shared::<Arc<Class>>();
}

#[test]
fn aar() {
    // Any aar will do: its classes are in the `classes.jar` inside it.
    let found = ["androidx.activity/activity", "androidx.core/core", "androidx.fragment/fragment", "androidx.lifecycle/lifecycle-runtime"]
        .iter()
        .find_map(|ga| ga.split_once('/').and_then(|(group, artifact)| gradle_artifact(group, artifact, "aar")));
    let Some(aar) = found.or_else(|| missing("androidx aar in the Gradle cache", false)) else { return };
    let cp = Jars::open(&[aar.clone()]);
    assert_eq!(cp.stats().archives, 1);
    let names = cp.class_file_names();
    assert!(!names.is_empty(), "{} has no classes", aar.display());
    let decoded = names.iter().filter(|(_, name)| cp.class(name).is_some()).count();
    assert!(decoded > 0);
    let package = names[0].1.rsplit_once('.').map_or("", |(p, _)| p);
    assert!(cp.has_package(package));
    let totals = cp.decode_everything(2, true, &|f| assert!(f.signature, "{}: {}", f.entry, f.error));
    assert_eq!((totals.failures, totals.class_files), (0, names.len() as u64));
}

#[test]
fn everything_decodes_on_many_threads() {
    let Some(stdlib) = stdlib() else { return };
    let entries: Vec<PathBuf> = [Some(stdlib), android_jar(), java_base()].into_iter().flatten().collect();
    let cp = Jars::open(&entries);
    let totals = cp.decode_everything(4, true, &|f| panic!("{} {}: {}", f.archive.display(), f.entry, f.error));
    assert_eq!((totals.failures, totals.signature_mismatches), (0, 0));
    assert!(totals.signatures_checked > 5000);
    assert!(totals.kotlin_classes > 300 && totals.facades > 50 && totals.builtin_classes > 50 && totals.module_files >= 1);
    assert_eq!(totals.unlisted_facades, 0);

    // Many threads asking for the same things get the same answers.
    let names = ["kotlin.String", "kotlin.collections.List", "kotlin.Pair", "kotlin.text.Regex", "java.util.Locale", "kotlin.NoSuch"];
    let alone: Vec<Option<Arc<Class>>> = names.iter().map(|n| Jars::open(&entries).class(n)).collect();
    let fresh = Jars::open(&entries);
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                for (name, expected) in names.iter().zip(&alone) {
                    assert_eq!(fresh.class(name).as_deref(), expected.as_deref());
                }
                assert_eq!(fresh.callables("kotlin.text", "format").len(), 4);
                assert_eq!(fresh.callables("kotlin.collections", "map").len(), cp.callables("kotlin.collections", "map").len());
            });
        }
    });
    assert_eq!(fresh.stats().packages, 2);
}

// ---------------------------------------------------------------------------------------------
// What is kept between runs.

/// A directory of this test's own, empty.
fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_class() -> Class {
    let string = class_ty("kotlin.String", Null::Nullable);
    let list = Ty::Class {
        fq: "kotlin.collections.List".into(),
        args: vec![TyArg { variance: Variance::Out, ty: Ty::Param { name: "T".into(), null: Null::Platform } }, TyArg { variance: Variance::Star, ty: Ty::Unknown }],
        null: Null::NotNull,
        ext_fn: true,
        suspend_fn: true,
        flex_mut: true,
    };
    let member = Callable {
        name: "walk".into(),
        kind: CallableKind::Fun,
        receiver: Some(list.clone()),
        params: vec![Param { name: "into".into(), ty: string.clone(), has_default: true, vararg: false }, Param { name: "rest".into(), ty: Ty::Unknown, has_default: false, vararg: true }],
        ret: list.clone(),
        type_params: vec![TypeParam { name: "T".into(), bounds: vec![string.clone(), list.clone()], variance: Variance::In }],
        flags: callable_flags::PUBLIC | callable_flags::SECONDARY,
        param_flags: vec![super::param_flags::COMPOSABLE | super::param_flags::NOINLINE, super::param_flags::CROSSINLINE],
    };
    let field = Callable { name: "<init>".into(), kind: CallableKind::JavaField, receiver: None, params: Vec::new(), ret: Ty::Unknown, type_params: Vec::new(), flags: 0, param_flags: Vec::new() };
    Class {
        fq: "a.b.Outer.Inner".into(),
        kind: ClassKind::AnnotationClass,
        origin: Origin::Builtin,
        type_params: vec![TypeParam { name: "E".into(), bounds: Vec::new(), variance: Variance::Out }],
        supertypes: vec![list, string],
        members: vec![member, field],
        nested: vec!["Companion".into(), "Deep".into()],
        companion: Some("Companion".into()),
        enum_entries: vec!["A".into(), "B".into()],
        flags: class_flags::SEALED | class_flags::DEPRECATED,
    }
}

#[test]
fn kept_answer_round_trip() {
    use super::store::{R, W};
    let class = sample_class();
    let mut w = W::new();
    w.class(&class);
    let bytes = w.finish();
    let mut r = R::new(&bytes);
    assert_eq!(r.class(), class);
    assert!(r.ok());

    let alias = TypeAlias { fq: "a.b.Alias".into(), type_params: class.type_params.clone(), expansion: class.supertypes[0].clone(), flags: class_flags::INTERNAL };
    let mut w = W::new();
    w.alias(&alias);
    w.callable(&class.members[0]);
    w.names(&class.nested);
    let more = w.finish();
    let mut r = R::new(&more);
    assert_eq!((r.alias(), r.callable(), r.names()), (alias, class.members[0].clone(), class.nested.clone()));
    assert!(r.ok());

    // An answer cut short, or with something after it, does not read; nor does one panic on
    // bytes that are not an answer.
    for cut in 0..bytes.len() {
        let mut r = R::new(&bytes[..cut]);
        let _ = r.class();
        assert!(!r.ok(), "cut at {cut}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    let mut r = R::new(&longer);
    let _ = r.class();
    assert!(!r.ok());
    for seed in 0..500u32 {
        let junk: Vec<u8> = (0..96u32).map(|i| (seed.wrapping_mul(2654435761).wrapping_add(i * 40503) >> 9) as u8).collect();
        let mut r = R::new(&junk);
        let _ = r.class();
        let mut r = R::new(&junk);
        let _ = (r.alias(), r.callable(), r.names());
    }
}

#[test]
fn kept_file_whole_or_absent() {
    use super::store::{class_table, write, Contents, Loaded, Packages};
    let dir = scratch_dir("file");
    let path = dir.join("libs-0000000000000000.bin");
    let names: Vec<u64> = (0..1000u64).map(|i| hash(format!("a/b/C{i}").as_bytes())).collect();
    let classes = class_table(names.iter().copied(), names.len());
    let mut packages: Vec<u64> = ["a", "a/b", "kotlin"].iter().map(|p| hash(p.as_bytes())).collect();
    packages.sort_unstable();
    let answers: Vec<(&[u8], &[u8])> = vec![(b"Ca.b.C1", b"one"), (b"Ca.b.C2", b""), (b"Pa.b", b"three")];
    let contents = Contents { key: b"these archives", packages: Packages::Hashes(&packages), builtins: b"kotlin.Any\nkotlin.String", answers: &answers, classes: &classes };
    assert!(write(&path, &contents));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing but the file is left");

    let loaded = Loaded::open(&path, b"these archives").unwrap();
    assert_eq!(loaded.get(b"Ca.b.C1"), Some(&b"one"[..]));
    assert_eq!(loaded.get(b"Ca.b.C2"), Some(&b""[..]));
    assert_eq!(loaded.get(b"Pa.b"), Some(&b"three"[..]));
    assert_eq!(loaded.get(b"Ca.b.C"), None);
    assert_eq!(loaded.get(b"Ca.b.C3"), None);
    assert_eq!(loaded.answers().count(), 3);
    assert!(loaded.has_package(hash(b"a/b")) && loaded.has_package(hash(b"kotlin")) && !loaded.has_package(hash(b"a/c")));
    assert_eq!(loaded.builtins(), b"kotlin.Any\nkotlin.String");
    assert!(names.iter().all(|&h| loaded.may_have_class(h) == Some(true)));
    assert_eq!(loaded.may_have_class(hash(b"a/b/D")), Some(false));

    // For other archives, or another build: not this file.
    assert!(Loaded::open(&path, b"those archives").is_none());
    assert!(Loaded::open(&path, b"these archive").is_none());
    assert!(Loaded::open(&dir.join("libs-0000000000000001.bin"), b"these archives").is_none());

    // Cut short anywhere, or with a byte changed anywhere before the class names: absent.
    let whole = std::fs::read(&path).unwrap();
    let eager = whole.len() - classes.len() * 8;
    let damaged = dir.join("libs-0000000000000002.bin");
    for cut in (0..whole.len()).step_by(7).chain([eager - 1, eager, eager + 1, whole.len() - 1]) {
        std::fs::write(&damaged, &whole[..cut]).unwrap();
        assert!(Loaded::open(&damaged, b"these archives").is_none(), "cut at {cut}");
    }
    for at in 0..eager {
        let mut copy = whole.clone();
        copy[at] ^= 0x40;
        std::fs::write(&damaged, &copy).unwrap();
        assert!(Loaded::open(&damaged, b"these archives").is_none(), "byte {at} changed");
    }
    // A byte changed among the class names: the rest is good, and they are unknown, not wrong.
    let mut copy = whole.clone();
    copy[eager + 80] ^= 1;
    std::fs::write(&damaged, &copy).unwrap();
    let loaded = Loaded::open(&damaged, b"these archives").unwrap();
    assert_eq!(loaded.get(b"Ca.b.C1"), Some(&b"one"[..]));
    assert_eq!(loaded.may_have_class(names[0]), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a classpath says to a set of questions, as text.
fn answers(cp: &Classpath, classes: &[&str], callables: &[(&str, &str)], aliases: &[&str], packages: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for fq in classes {
        out.push(format!("class {fq}: {:?}", cp.class(fq)));
    }
    for (package, name) in callables {
        out.push(format!("callables {package} {name}: {:?}", cp.callables(package, name)));
    }
    for fq in aliases {
        out.push(format!("alias {fq}: {:?}", cp.typealias_decl(fq)));
    }
    for package in packages {
        out.push(format!("package {package}: {} {:?}", cp.has_package(package), cp.names_in(package)));
    }
    out
}

#[test]
fn kept_answers_are_the_archives_answers() {
    let (Some(stdlib), Some(java)) = (stdlib(), java_base()) else { return };
    let dir = scratch_dir("answers");
    // A copy of one archive, so that it can be changed.
    let copy = dir.join("stdlib-copy.jar");
    std::fs::copy(&stdlib, &copy).unwrap();
    let entries = [copy.clone(), java, PathBuf::from("/no/such.jar")];
    let kept = dir.join("kept");
    let bin_files = || {
        std::fs::read_dir(&kept)
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "bin")).collect::<Vec<_>>())
            .unwrap_or_default()
    };

    let classes = ["kotlin.String", "kotlin.collections.List", "kotlin.collections.Map.Entry", "java.util.Map.Entry", "java.util.Locale", "kotlin.Function2", "kotlin.text.Regex", "kotlin.text.StringsKt", "kotlin.NoSuch", "no.such.Class", "kotlin.String.Companion", "kotlin.collections.List.NoSuch"];
    let callables = [("kotlin.text", "format"), ("kotlin.text", "noSuch"), ("kotlin.collections", "listOf"), ("kotlin", "arrayOf"), ("kotlin", "lazy"), ("no.such", "thing"), ("kotlin.collections", "ArrayList")];
    let aliases = ["kotlin.collections.ArrayList", "kotlin.Exception", "kotlin.String", "kotlin.collections.listOf", "no.such.Alias"];
    let packages = ["kotlin", "kotlin.text", "kotlin.collections", "java.util", "no.such", "kotlin.nosuch"];
    let ask = |cp: &Classpath| answers(cp, &classes, &callables, &aliases, &packages);

    let plain = Classpath::open(&entries);
    let want = ask(&plain);
    assert!(!plain.save(), "nothing is kept without a place for it");
    assert!(want.iter().any(|a| a.starts_with("class kotlin.String: Some")) && want.iter().any(|a| a.starts_with("class kotlin.NoSuch: None")));

    // The first run asks the archives and leaves a file.
    let cold = Classpath::open_cached(&entries, Some(&kept));
    assert!(!cold.opened());
    assert_eq!(ask(&cold), want);
    assert!(cold.opened() && cold.stats().cached == 0);
    assert!(cold.save());
    assert_eq!(bin_files().len(), 1);

    // The second opens no archive, gives the same answers, and has nothing to add.
    let warm = Classpath::open_cached(&entries, Some(&kept));
    assert_eq!(ask(&warm), want);
    assert_eq!(ask(&warm), want, "and the same when asked again");
    assert!(!warm.opened(), "every answer came from the file");
    assert!(warm.stats().cached > 0);
    assert!(!warm.save());

    // A class no run asked for: that there is none is known from the file; one there is needs
    // the archives, and is kept from then on.
    let more = Classpath::open_cached(&entries, Some(&kept));
    assert_eq!(more.class("kotlin.text.NoSuchEither"), None);
    assert_eq!(more.class("kotlin.NoSuch.Nested.Deeper"), None);
    assert!(more.callables("kotlin.text", "noSuchEither").is_empty());
    assert_eq!(more.typealias("kotlin.text.NoSuchEither"), None);
    assert!(!more.opened());
    assert_eq!(more.class("kotlin.Pair"), plain.class("kotlin.Pair"));
    assert_eq!(more.callables("kotlin.text", "trim"), plain.callables("kotlin.text", "trim"));
    assert!(more.opened());
    assert_eq!(ask(&more), want);
    assert!(more.save());
    let again = Classpath::open_cached(&entries, Some(&kept));
    assert_eq!(again.class("kotlin.Pair"), plain.class("kotlin.Pair"));
    assert_eq!(again.callables("kotlin.text", "trim"), plain.callables("kotlin.text", "trim"));
    assert_eq!(ask(&again), want);
    assert!(!again.opened() && !again.save());

    // A damaged file is no file: the archives answer, and a good file replaces it.
    let file = bin_files().pop().unwrap();
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[100] ^= 0x10;
    std::fs::write(&file, &bytes).unwrap();
    let damaged = Classpath::open_cached(&entries, Some(&kept));
    assert_eq!(ask(&damaged), want);
    assert!(damaged.opened() && damaged.stats().cached == 0);
    assert!(damaged.save());
    let mended = Classpath::open_cached(&entries, Some(&kept));
    assert_eq!(ask(&mended), want);
    assert!(!mended.opened());

    // Damage among the class names, the last part of the file: the answers are still good,
    // but that there is no such class must then be asked of the archives.
    let file = bin_files().pop().unwrap();
    let mut bytes = std::fs::read(&file).unwrap();
    let at = bytes.len() - 64;
    bytes[at] ^= 0x10;
    std::fs::write(&file, &bytes).unwrap();
    let unsure = Classpath::open_cached(&entries, Some(&kept));
    assert_eq!(ask(&unsure), want);
    assert!(!unsure.opened() && unsure.stats().cached > 0);
    assert_eq!(unsure.class("kotlin.text.NoSuchAtAll"), None);
    assert!(unsure.opened());
    assert!(unsure.save());
    let sure = Classpath::open_cached(&entries, Some(&kept));
    assert_eq!(sure.class("kotlin.text.NoSuchAtAll"), None);
    assert_eq!(sure.class("kotlin.text.NorThis"), None);
    assert!(!sure.opened());

    // Moving the timestamp only (identical verified bytes): relocatable hit, archives not opened!
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::OpenOptions::new().write(true).open(&copy).unwrap().set_modified(later).unwrap();
    let touched = Classpath::open_cached(&entries, Some(&kept));
    assert_eq!(ask(&touched), want);
    assert!(!touched.opened() && touched.stats().cached > 0 && touched.stats().cache_hit == super::CacheHit::Relocated);

    // Other archives: another content-addressed file.
    let other = Classpath::open_cached(&entries[..2], Some(&kept));
    assert_eq!(ask(&other), want);
    assert!(other.opened() && other.save());
    assert_eq!(bin_files().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Minimal stored ZIP archive containing one or more `(entry_name, bytes)` entries.
fn write_zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    let mut out: Vec<u8> = Vec::new();
    let mut cd: Vec<u8> = Vec::new();
    for &(name, data) in entries {
        let local_off = out.len() as u32;
        let nb = name.as_bytes();
        let len = data.len() as u32;
        // Local file header
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes()); // version
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // stored
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0u16.to_le_bytes()); // date
        out.extend_from_slice(&0u32.to_le_bytes()); // crc (unused for stored)
        out.extend_from_slice(&len.to_le_bytes()); // compressed
        out.extend_from_slice(&len.to_le_bytes()); // uncompressed
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(data);
        // Central directory header
        cd.extend_from_slice(b"PK\x01\x02");
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&len.to_le_bytes());
        cd.extend_from_slice(&len.to_le_bytes());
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
    let cd_len = cd.len() as u32;
    out.extend_from_slice(&cd);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    std::fs::write(path, out).unwrap();
}

/// Minimal Java `.class` file for `public class <internal>` with one public static field `<field>:I`
/// so two equal-size classes can differ only in field name (same byte length!).
fn minimal_class_bytes(internal: &str, field_name: &str) -> Vec<u8> {
    let mut b = Vec::new();
    let utf8 = |b: &mut Vec<u8>, s: &str| {
        b.push(1);
        b.extend_from_slice(&(s.len() as u16).to_be_bytes());
        b.extend_from_slice(s.as_bytes());
    };
    b.extend_from_slice(&0xCAFEBABEu32.to_be_bytes());
    b.extend_from_slice(&0u16.to_be_bytes()); // minor
    b.extend_from_slice(&52u16.to_be_bytes()); // major (Java 8)
    b.extend_from_slice(&7u16.to_be_bytes()); // constant_pool_count = 7 (1..=6)
    // #1 Utf8 internal
    utf8(&mut b, internal);
    // #2 Class #1
    b.push(7);
    b.extend_from_slice(&1u16.to_be_bytes());
    // #3 Utf8 java/lang/Object
    utf8(&mut b, "java/lang/Object");
    // #4 Class #3
    b.push(7);
    b.extend_from_slice(&3u16.to_be_bytes());
    // #5 Utf8 field_name
    utf8(&mut b, field_name);
    // #6 Utf8 I
    utf8(&mut b, "I");
    // access_flags: ACC_PUBLIC | ACC_SUPER
    b.extend_from_slice(&0x0021u16.to_be_bytes());
    b.extend_from_slice(&2u16.to_be_bytes()); // this_class
    b.extend_from_slice(&4u16.to_be_bytes()); // super_class
    b.extend_from_slice(&0u16.to_be_bytes()); // interfaces_count
    b.extend_from_slice(&1u16.to_be_bytes()); // fields_count = 1
    b.extend_from_slice(&0x0009u16.to_be_bytes()); // ACC_PUBLIC | ACC_STATIC
    b.extend_from_slice(&5u16.to_be_bytes()); // name_index
    b.extend_from_slice(&6u16.to_be_bytes()); // descriptor_index
    b.extend_from_slice(&0u16.to_be_bytes()); // attributes_count
    b.extend_from_slice(&0u16.to_be_bytes()); // methods_count
    b.extend_from_slice(&0u16.to_be_bytes()); // attributes_count
    b
}

/// #254 verification: moving an identical library set between roots hits the relocatable cache,
/// while reordering duplicate classes, equal-size content replacement, removing a dependency, and
/// truncating the index all miss and match uncached answers exactly.
#[test]
fn relocatable_library_cache_verifies_contents_order_and_integrity() {
    let dir = scratch_dir("relocatable");
    let root_a = dir.join("runner-a/libs");
    let root_b = dir.join("runner-b/other/home/libs");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&root_a).unwrap();
    std::fs::create_dir_all(&root_b).unwrap();

    let jar_a1 = root_a.join("first.jar");
    let jar_a2 = root_a.join("second.jar");
    let cls_first = minimal_class_bytes("com/example/Dup", "alpha");
    let cls_second = minimal_class_bytes("com/example/Dup", "bravo");
    let cls_only2 = minimal_class_bytes("com/example/OnlyTwo", "extra");
    assert_eq!(cls_first.len(), cls_second.len(), "equal-size class replacement");
    write_zip(&jar_a1, &[("com/example/Dup.class", &cls_first)]);
    write_zip(&jar_a2, &[("com/example/Dup.class", &cls_second), ("com/example/OnlyTwo.class", &cls_only2)]);

    // Set mtimes well in the past (>2s) so the non-racy local fast-path can engage.
    let old_time = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    for p in [&jar_a1, &jar_a2] {
        std::fs::OpenOptions::new().write(true).open(p).unwrap().set_modified(old_time).unwrap();
    }

    let entries_a = [jar_a1.clone(), jar_a2.clone()];
    let field_of = |cp: &Classpath, fq: &str| -> Option<String> {
        cp.class(fq).and_then(|c| c.members.first().map(|m| m.name.to_string()))
    };

    // 1. Cold build on Runner A.
    let cold = Classpath::open_cached(&entries_a, Some(&cache));
    assert_eq!(field_of(&cold, "com.example.Dup").as_deref(), Some("alpha"));
    assert_eq!(field_of(&cold, "com.example.OnlyTwo").as_deref(), Some("extra"));
    assert!(cold.opened() && cold.stats().cache_hit == super::CacheHit::Miss);
    assert!(cold.save());

    // 2. Ordinary same-root warm run on Runner A: local fast-path, 0 hashed, 0 archives opened.
    let local_warm = Classpath::open_cached(&entries_a, Some(&cache));
    assert_eq!(field_of(&local_warm, "com.example.Dup").as_deref(), Some("alpha"));
    assert_eq!(field_of(&local_warm, "com.example.OnlyTwo").as_deref(), Some("extra"));
    assert!(!local_warm.opened());
    assert_eq!(local_warm.stats().cache_hit, super::CacheHit::Local);
    assert_eq!(local_warm.stats().hashed_archives, 0);

    // 3. Move identical library set to Runner B with shifted timestamps: relocated hit, 0 opens!
    let jar_b1 = root_b.join("renamed-1.jar");
    let jar_b2 = root_b.join("renamed-2.jar");
    std::fs::copy(&jar_a1, &jar_b1).unwrap();
    std::fs::copy(&jar_a2, &jar_b2).unwrap();
    let shifted_time = std::time::SystemTime::now() - std::time::Duration::from_secs(30);
    for p in [&jar_b1, &jar_b2] {
        std::fs::OpenOptions::new().write(true).open(p).unwrap().set_modified(shifted_time).unwrap();
    }
    let entries_b = [jar_b1.clone(), jar_b2.clone()];
    let relocated = Classpath::open_cached(&entries_b, Some(&cache));
    assert_eq!(field_of(&relocated, "com.example.Dup").as_deref(), Some("alpha"));
    assert_eq!(field_of(&relocated, "com.example.OnlyTwo").as_deref(), Some("extra"));
    assert!(!relocated.opened(), "relocated hit must not open archives");
    assert_eq!(relocated.stats().cache_hit, super::CacheHit::Relocated);
    assert_eq!(relocated.stats().hashed_archives, 2);

    // Second run on Runner B takes the cheap local fast-path!
    let b_warm = Classpath::open_cached(&entries_b, Some(&cache));
    assert_eq!(field_of(&b_warm, "com.example.Dup").as_deref(), Some("alpha"));
    assert!(!b_warm.opened());
    assert_eq!(b_warm.stats().cache_hit, super::CacheHit::Local);
    assert_eq!(b_warm.stats().hashed_archives, 0);

    // 4. Reorder duplicate classes ([b2, b1]): must miss and see "bravo" first!
    let reordered_entries = [jar_b2.clone(), jar_b1.clone()];
    let reordered = Classpath::open_cached(&reordered_entries, Some(&cache));
    assert_eq!(field_of(&reordered, "com.example.Dup").as_deref(), Some("bravo"));
    assert!(reordered.opened() && reordered.stats().cache_hit == super::CacheHit::Miss);

    // 5. Equal-size changed content in jar_b1 (with exact same mtime & file length!): must miss!
    let orig_len = std::fs::metadata(&jar_b1).unwrap().len();
    let cls_gamma = minimal_class_bytes("com/example/Dup", "gamma");
    write_zip(&jar_b1, &[("com/example/Dup.class", &cls_gamma)]);
    assert_eq!(std::fs::metadata(&jar_b1).unwrap().len(), orig_len, "replaced jar must have exact same size");
    // Even if a runner restores the exact same timestamp, a fresh root without local ptr MUST verify bytes.
    let root_c = dir.join("runner-c/libs");
    std::fs::create_dir_all(&root_c).unwrap();
    let jar_c1 = root_c.join("first.jar");
    let jar_c2 = root_c.join("second.jar");
    std::fs::copy(&jar_b1, &jar_c1).unwrap();
    std::fs::copy(&jar_b2, &jar_c2).unwrap();
    for p in [&jar_c1, &jar_c2] {
        std::fs::OpenOptions::new().write(true).open(p).unwrap().set_modified(old_time).unwrap();
    }
    let replaced = Classpath::open_cached(&[jar_c1.clone(), jar_c2.clone()], Some(&cache));
    assert_eq!(field_of(&replaced, "com.example.Dup").as_deref(), Some("gamma"));
    assert!(replaced.opened() && replaced.stats().cache_hit == super::CacheHit::Miss);

    // 6. Remove a dependency ([jar_a1] only): must miss and not see OnlyTwo!
    let removed = Classpath::open_cached(std::slice::from_ref(&jar_a1), Some(&cache));
    assert_eq!(field_of(&removed, "com.example.Dup").as_deref(), Some("alpha"));
    assert_eq!(field_of(&removed, "com.example.OnlyTwo"), None);
    assert!(removed.opened() && removed.stats().cache_hit == super::CacheHit::Miss);

    // 7. Truncate the index file: must discard and rebuild cleanly!
    for entry in std::fs::read_dir(&cache).unwrap().flatten() {
        let p = entry.path();
        if p.extension().is_some_and(|e| e == "bin") {
            let bytes = std::fs::read(&p).unwrap();
            std::fs::write(&p, &bytes[..bytes.len() / 2]).unwrap();
        }
    }
    let truncated = Classpath::open_cached(&entries_a, Some(&cache));
    assert_eq!(field_of(&truncated, "com.example.Dup").as_deref(), Some("alpha"));
    assert!(truncated.opened() && truncated.stats().cache_hit == super::CacheHit::Miss);
    assert!(truncated.save());
    let recovered = Classpath::open_cached(&entries_a, Some(&cache));
    assert_eq!(field_of(&recovered, "com.example.Dup").as_deref(), Some("alpha"));
    assert!(!recovered.opened() && recovered.stats().cache_hit == super::CacheHit::Local);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn kept_answers_on_many_threads() {
    let Some(stdlib) = stdlib() else { return };
    let dir = scratch_dir("threads");
    let entries = [stdlib];
    let plain = Classpath::open(&entries);
    let names = plain.names_in("kotlin.collections");
    assert!(names.len() > 100);
    let ask = |cp: &Classpath| {
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|t| {
                    let names = &names;
                    scope.spawn(move || {
                        let mut out = Vec::new();
                        for name in names.iter().skip(t % 3) {
                            out.push(format!("{:?} {:?} {:?}", cp.callables("kotlin.collections", name), cp.class(&format!("kotlin.collections.{name}")), cp.typealias(&format!("kotlin.collections.{name}"))));
                        }
                        out
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>()
        })
    };
    let want = ask(&plain);
    let cold = Classpath::open_cached(&entries, Some(&dir));
    cold.set_serial(true);
    assert_eq!(ask(&cold), want);
    assert!(cold.save());
    let warm = Classpath::open_cached(&entries, Some(&dir));
    assert_eq!(ask(&warm), want);
    assert!(!warm.opened() && !warm.save());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn archive_mask_isolates_per_module_jars() {
    let (Some(stdlib), Some(coro)) = (stdlib(), coroutines_jar()) else {
        return;
    };
    let mut entries = vec![stdlib.clone(), coro.clone()];
    if let Some(android) = android_jar() {
        entries.push(android);
    }
    let cp = Classpath::open(&entries);
    let mask_only_stdlib = cp.mask_for(&[stdlib.clone()]);
    let mask_with_coro = cp.mask_for(&[stdlib, coro]);
    assert!(mask_only_stdlib.has_matches());
    assert!(mask_with_coro.has_matches());

    // Coroutines classes & top-level callables must NOT leak into a module whose classpath omits coroutines.
    assert!(cp.class_in("kotlinx.coroutines.CoroutineScope", Some(&mask_with_coro)).is_some());
    assert!(cp.class_in("kotlinx.coroutines.CoroutineScope", Some(&mask_only_stdlib)).is_none());
    assert!(!cp.callables_in("kotlinx.coroutines", "launch", Some(&mask_with_coro)).is_empty());
    assert!(cp.callables_in("kotlinx.coroutines", "launch", Some(&mask_only_stdlib)).is_empty());

    // Stdlib classes remain visible in both modules.
    assert!(cp.class_in("kotlin.Pair", Some(&mask_only_stdlib)).is_some());
    assert!(cp.class_in("kotlin.Pair", Some(&mask_with_coro)).is_some());
}
