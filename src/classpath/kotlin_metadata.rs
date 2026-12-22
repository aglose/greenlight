//! Kotlin's own description of a declaration: the protobuf messages the compiler writes into
//! `@kotlin.Metadata` on a class file, and into `.kotlin_builtins` and `.kotlin_module` files.
//!
//! The schemas are `metadata.proto`, `jvm_metadata.proto`, `builtins.proto` and `jvm_module.proto`
//! of the Kotlin compiler; field numbers and flag layouts (`Flags.java`) are theirs. A message is
//! read in two steps: first its fields are collected as they come (a function's return type is
//! written before its type parameters, and a type may be a number into a table read later), then
//! they are turned into `Class`, `Callable` and `Ty`. Names are numbers into a string table, of
//! which there are two kinds (`Names`).

use super::classfile::mutf8_push;
use super::protobuf::{Reader, BYTES};
use super::{callable_flags as cf, class_flags as kf, param_flags as pfl};
use super::{Callable, CallableKind, Class, ClassKind, Null, Origin, Param, Res, Ty, TyArg, TypeAlias, TypeParam, Variance};
use std::borrow::Cow;
use std::sync::Arc;

/// Strings a JVM string table refers to by number instead of spelling (`JvmNameResolverBase`).
const PREDEFINED: [&str; 44] = [
    "kotlin/Any",
    "kotlin/Nothing",
    "kotlin/Unit",
    "kotlin/Throwable",
    "kotlin/Number",
    "kotlin/Byte",
    "kotlin/Double",
    "kotlin/Float",
    "kotlin/Int",
    "kotlin/Long",
    "kotlin/Short",
    "kotlin/Boolean",
    "kotlin/Char",
    "kotlin/CharSequence",
    "kotlin/String",
    "kotlin/Comparable",
    "kotlin/Enum",
    "kotlin/Array",
    "kotlin/ByteArray",
    "kotlin/DoubleArray",
    "kotlin/FloatArray",
    "kotlin/IntArray",
    "kotlin/LongArray",
    "kotlin/ShortArray",
    "kotlin/BooleanArray",
    "kotlin/CharArray",
    "kotlin/Cloneable",
    "kotlin/Annotation",
    "kotlin/collections/Iterable",
    "kotlin/collections/MutableIterable",
    "kotlin/collections/Collection",
    "kotlin/collections/MutableCollection",
    "kotlin/collections/List",
    "kotlin/collections/MutableList",
    "kotlin/collections/Set",
    "kotlin/collections/MutableSet",
    "kotlin/collections/Map",
    "kotlin/collections/MutableMap",
    "kotlin/collections/Map.Entry",
    "kotlin/collections/MutableMap.MutableEntry",
    "kotlin/collections/Iterator",
    "kotlin/collections/MutableIterator",
    "kotlin/collections/ListIterator",
    "kotlin/collections/MutableListIterator",
];

/// How one string of a JVM string table is made (`StringTableTypes.Record`): from the string at
/// its index, one the record carries, or a predefined one; then cut, with a character replaced,
/// and turned from a JVM name into a class id.
#[derive(Clone, Copy)]
struct Record {
    predefined: i32,
    /// The record's own string, as a range of `Names::text`; `u32::MAX` when it has none.
    own: (u32, u32),
    operation: u8,
    substring: Option<(i32, i32)>,
    replace: Option<(u32, u32)>,
}

const PLAIN: Record = Record { predefined: -1, own: (u32::MAX, 0), operation: 0, substring: None, replace: None };

/// The string table of one metadata blob. Names of declarations and classes are indices into it.
///
/// On the JVM (`jvm`) the strings are the annotation's `d2` and `records` say how each is to be
/// read; a class name comes out as `kotlin/collections/Map.Entry`. In a `.kotlin_builtins` file
/// the strings are plain and class names are entries of a table of qualified names (`qnames`:
/// parent, short name, and whether it is a package).
pub(crate) struct Names {
    text: String,
    /// String `i` is `text[offs[i]..offs[i + 1]]`.
    offs: Vec<u32>,
    records: Vec<Record>,
    qnames: Vec<(i32, i32, bool)>,
    jvm: bool,
}

impl Names {
    /// The table of a class file: `types` is the `StringTableTypes` message, `d2` the strings.
    fn jvm(types: &[u8], d2: &[&[u8]]) -> Res<Names> {
        let mut text = String::with_capacity(d2.iter().map(|s| s.len()).sum());
        let mut offs = Vec::with_capacity(d2.len() + 1);
        for s in d2 {
            offs.push(text.len() as u32);
            mutf8_push(s, &mut text);
        }
        offs.push(text.len() as u32);
        let mut records = Vec::with_capacity(d2.len());
        let mut r = Reader::new(types);
        let mut pair = Vec::new();
        while let Some((f, w)) = r.field()? {
            if f != 1 {
                // 5 is `local_name`: which names are of local classes. Nothing here asks.
                r.skip(w)?;
                continue;
            }
            let mut rec = PLAIN;
            let mut range = 1;
            let mut m = Reader::new(r.bytes(w)?);
            while let Some((f, w)) = m.field()? {
                match f {
                    1 => range = m.int(w)?,
                    2 => rec.predefined = m.int(w)?,
                    3 => rec.operation = m.int(w)? as u8,
                    4 => {
                        pair.clear();
                        m.ints(w, &mut pair)?;
                        if pair.len() >= 2 {
                            rec.substring = Some((pair[0], pair[1]));
                        }
                    }
                    5 => {
                        pair.clear();
                        m.ints(w, &mut pair)?;
                        if pair.len() >= 2 {
                            rec.replace = Some((pair[0] as u32, pair[1] as u32));
                        }
                    }
                    6 => {
                        let s = std::str::from_utf8(m.bytes(w)?).map_err(|_| "kotlin metadata: string is not UTF-8")?;
                        rec.own = (text.len() as u32, (text.len() + s.len()) as u32);
                        text.push_str(s);
                    }
                    _ => m.skip(w)?,
                }
            }
            if range < 0 || records.len() + range as usize > 1 << 20 {
                return Err("kotlin metadata: string table record repeats too often");
            }
            records.extend(std::iter::repeat_n(rec, range as usize));
        }
        Ok(Names { text, offs, records, qnames: Vec::new(), jvm: true })
    }

    /// The tables of a `.kotlin_builtins` file: a `StringTable` and a `QualifiedNameTable`.
    fn tables(strings: &[u8], qualified: &[u8]) -> Res<Names> {
        let mut text = String::with_capacity(strings.len());
        let mut offs = Vec::new();
        let mut r = Reader::new(strings);
        while let Some((f, w)) = r.field()? {
            if f == 1 {
                offs.push(text.len() as u32);
                text.push_str(std::str::from_utf8(r.bytes(w)?).map_err(|_| "kotlin builtins: string is not UTF-8")?);
            } else {
                r.skip(w)?;
            }
        }
        offs.push(text.len() as u32);
        let mut qnames = Vec::new();
        let mut r = Reader::new(qualified);
        while let Some((f, w)) = r.field()? {
            if f != 1 {
                r.skip(w)?;
                continue;
            }
            // Defaults: no parent, and a package.
            let (mut parent, mut short, mut kind) = (-1, -1, 1);
            let mut m = Reader::new(r.bytes(w)?);
            while let Some((f, w)) = m.field()? {
                match f {
                    1 => parent = m.int(w)?,
                    2 => short = m.int(w)?,
                    3 => kind = m.int(w)?,
                    _ => m.skip(w)?,
                }
            }
            qnames.push((parent, short, kind == 1));
        }
        Ok(Names { text, offs, records: Vec::new(), qnames, jvm: false })
    }

    fn raw(&self, i: i32) -> Res<&str> {
        let i = i as usize;
        match (self.offs.get(i), self.offs.get(i.wrapping_add(1))) {
            (Some(&a), Some(&b)) => Ok(&self.text[a as usize..b as usize]),
            _ => Err("kotlin metadata: string index out of range"),
        }
    }

    /// String `i`, as `JvmNameResolverBase.getString` makes it.
    pub(crate) fn string(&self, i: i32) -> Res<Cow<'_, str>> {
        if !self.jvm {
            return self.raw(i).map(Cow::Borrowed);
        }
        let rec = self.records.get(i as usize).copied().unwrap_or(PLAIN);
        let mut s: Cow<str> = if rec.own.0 != u32::MAX {
            Cow::Borrowed(&self.text[rec.own.0 as usize..rec.own.1 as usize])
        } else if let Some(p) = PREDEFINED.get(rec.predefined as usize).filter(|_| rec.predefined >= 0) {
            Cow::Borrowed(*p)
        } else {
            Cow::Borrowed(self.raw(i)?)
        };
        if rec.substring.is_none() && rec.replace.is_none() && rec.operation == 0 {
            return Ok(s);
        }
        if let Some((begin, end)) = rec.substring {
            // The indices count UTF-16 units, as Java's `substring` does.
            if s.is_ascii() {
                if 0 <= begin && begin <= end && end as usize <= s.len() {
                    s = Cow::Owned(s[begin as usize..end as usize].to_string());
                }
            } else {
                let units: Vec<u16> = s.encode_utf16().collect();
                if 0 <= begin && begin <= end && end as usize <= units.len() {
                    s = Cow::Owned(String::from_utf16_lossy(&units[begin as usize..end as usize]));
                }
            }
        }
        if let Some((from, to)) = rec.replace {
            if let (Some(from), Some(to)) = (char::from_u32(from), char::from_u32(to)) {
                s = Cow::Owned(s.replace(from, &to.to_string()));
            }
        }
        match rec.operation {
            // INTERNAL_TO_CLASS_ID: `java/util/Map$Entry` is `java/util/Map.Entry`.
            1 => s = Cow::Owned(s.replace('$', ".")),
            // DESC_TO_CLASS_ID: `Ljava/util/Map$Entry;` is the same.
            2 => {
                let cut = s.len() >= 2 && s.is_char_boundary(1) && s.is_char_boundary(s.len() - 1);
                let inner = if cut { &s[1..s.len() - 1] } else { &s[..] };
                s = Cow::Owned(inner.replace('$', "."));
            }
            _ => {}
        }
        Ok(s)
    }

    /// The class name at `i`, split into its package (dotted) and the class within it
    /// (`Map.Entry`).
    fn class_id(&self, i: i32) -> Res<(String, String)> {
        if self.jvm {
            let s = self.string(i)?;
            return Ok(match s.rfind('/') {
                Some(at) => (s[..at].replace('/', "."), s[at + 1..].to_string()),
                None => (String::new(), s.into_owned()),
            });
        }
        // Walk up the table: classes, then the packages they are in.
        let (mut package, mut class): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
        let mut at = i;
        let mut steps = 0;
        while at != -1 {
            let &(parent, short, is_package) = self.qnames.get(at as usize).ok_or("kotlin builtins: name index out of range")?;
            steps += 1;
            if steps > self.qnames.len() {
                return Err("kotlin builtins: cyclic qualified name");
            }
            if is_package { &mut package } else { &mut class }.push(self.raw(short)?);
            at = parent;
        }
        package.reverse();
        class.reverse();
        Ok((package.join("."), class.join(".")))
    }

    /// The class name at `i` as Kotlin writes it: `kotlin.collections.Map.Entry`.
    pub(crate) fn class_fq(&self, i: i32) -> Res<Box<str>> {
        if self.jvm {
            let s = self.string(i)?;
            return Ok(if s.contains('/') { s.replace('/', ".").into() } else { s.into() });
        }
        let (package, class) = self.class_id(i)?;
        Ok(if package.is_empty() { class.into() } else { format!("{package}.{class}").into() })
    }

    /// Whether the class name at `i` is `dotted`.
    fn class_is(&self, i: i32, dotted: &str) -> bool {
        if !self.jvm {
            return self.class_fq(i).is_ok_and(|fq| &*fq == dotted);
        }
        self.string(i).is_ok_and(|s| {
            s.len() == dotted.len() && s.bytes().zip(dotted.bytes()).all(|(a, b)| a == b || (a == b'/' && b == b'.'))
        })
    }

    /// Whether an `Annotation` message is of the class `dotted`.
    fn annotation_is(&self, msg: &[u8], dotted: &str) -> Res<bool> {
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            if f == 1 {
                return Ok(self.class_is(r.int(w)?, dotted));
            }
            r.skip(w)?;
        }
        Ok(false)
    }
}

/// The bytes a `d1` holds. The compiler packs the protobuf into strings a class file can carry,
/// one of two ways (`BitEncoding.java`): since Kotlin 1.4 each character is a byte and the first
/// character is 0; before, each character holds seven bits, shifted by one so that 0 is rare, and
/// the first character may be 0xFFFF. `parts` are the strings as the constant pool has them.
pub(crate) fn decode_bits(parts: &[&[u8]]) -> Res<Vec<u8>> {
    let mut out = Vec::with_capacity(parts.iter().map(|p| p.len()).sum());
    let mut marker = None;
    for (n, part) in parts.iter().enumerate() {
        let mut i = 0;
        while i < part.len() {
            // One UTF-16 unit of the string, from its modified UTF-8.
            let b = part[i];
            let unit = if b < 0x80 {
                i += 1;
                b as u16
            } else if b & 0xe0 == 0xc0 {
                let b1 = *part.get(i + 1).ok_or("kotlin metadata: truncated string")?;
                i += 2;
                ((b & 0x1f) as u16) << 6 | (b1 & 0x3f) as u16
            } else {
                let (b1, b2) = match part.get(i + 1..i + 3) {
                    Some(s) => (s[0], s[1]),
                    None => return Err("kotlin metadata: truncated string"),
                };
                i += 3;
                ((b & 0x0f) as u16) << 12 | ((b1 & 0x3f) as u16) << 6 | (b2 & 0x3f) as u16
            };
            if n == 0 && marker.is_none() {
                marker = Some(unit);
                if unit == 0 || unit == 0xffff {
                    continue;
                }
            }
            out.push(unit as u8);
        }
        if n == 0 && marker.is_none() {
            // An empty first string: no marker, the old packing.
            marker = Some(1);
        }
    }
    if marker == Some(0) {
        return Ok(out);
    }
    // Seven bits a byte: undo the shift by one, then join the bits back into bytes.
    for b in out.iter_mut() {
        *b = b.wrapping_add(0x7f) & 0x7f;
    }
    let len = 7 * out.len() / 8;
    let mut result = Vec::with_capacity(len);
    let (mut at, mut bit) = (0usize, 0u32);
    for _ in 0..len {
        let first = (out[at] as u32) >> bit;
        at += 1;
        let second = (out.get(at).copied().unwrap_or(0) as u32 & ((1 << (bit + 1)) - 1)) << (7 - bit);
        result.push((first + second) as u8);
        if bit == 6 {
            at += 1;
            bit = 0;
        } else {
            bit += 1;
        }
    }
    Ok(result)
}

/// A type as a message refers to it: written in place, or by its index in the type table.
#[derive(Clone, Copy)]
enum TypeRef<'a> {
    None,
    Inline(&'a [u8]),
    Id(i32),
}

/// The type table of a class or package (`TypeTable`): types written once and referred to by
/// index. `buf` is the table's message and `ranges` where each type is in it.
#[derive(Clone)]
struct Table<'a> {
    buf: &'a [u8],
    ranges: Cow<'a, [(u32, u32)]>,
    /// The index from which the types are nullable; -1 when none is.
    first_nullable: i32,
}

const NO_TABLE: Table = Table { buf: &[], ranges: Cow::Borrowed(&[]), first_nullable: -1 };

/// Where each type of a `TypeTable` message starts and ends, and its `first_nullable`.
fn scan_table(msg: &[u8]) -> Res<(Vec<(u32, u32)>, i32)> {
    let mut ranges = Vec::new();
    let mut first_nullable = -1;
    let mut r = Reader::new(msg);
    while let Some((f, w)) = r.field()? {
        match f {
            1 => {
                let t = r.bytes(w)?;
                let end = msg.len() - r.rest().len();
                ranges.push(((end - t.len()) as u32, end as u32));
            }
            2 => first_nullable = r.int(w)?,
            _ => r.skip(w)?,
        }
    }
    Ok((ranges, first_nullable))
}

/// `Visibility` (three bits from bit 1 of every declaration's flags) as a flag of ours. The
/// values are the same in `class_flags` and `callable_flags`.
fn visibility(flags: i32) -> u32 {
    match (flags >> 1) & 7 {
        0 => cf::INTERNAL,
        2 => cf::PROTECTED,
        3 => cf::PUBLIC,
        // PRIVATE, PRIVATE_TO_THIS, LOCAL.
        _ => cf::PRIVATE,
    }
}

/// `Modality` (two bits from bit 4) of a function or property.
fn modality(flags: i32) -> u32 {
    match (flags >> 4) & 3 {
        0 => cf::FINAL,
        1 => cf::OPEN,
        _ => cf::ABSTRACT,
    }
}

/// Flags as written before Kotlin 1.0's last format change, in today's layout (`loadOldFlags`).
fn old_flags(old: i32) -> i32 {
    (old & 0x3f).wrapping_add((old >> 8) << 6)
}

/// Turns the messages of one class or package into declarations.
struct Decoder<'a> {
    names: &'a Names,
    table: Table<'a>,
    /// The type parameters in scope, by the id types refer to them with.
    tparams: Vec<(i32, Box<str>)>,
    /// The type parameters of the classes around this one, outermost first: their ids are their
    /// positions. Fetched when a type first names one (`enclosing`).
    outer: Option<Vec<Box<str>>>,
    enclosing: Option<&'a dyn Fn() -> Vec<Box<str>>>,
    /// How many types named a type parameter that is not in scope (they became `Ty::Unknown`).
    unresolved: u32,
    depth: u32,
    /// When checking: for each member decoded, the JVM method the metadata says it compiles to.
    jvm: Option<Vec<Option<JvmSig>>>,
}

/// The JVM method of a function, constructor or property getter as the metadata states it
/// (`JvmMethodSignature`): a name if it is not the declaration's, a descriptor if it is not the
/// one that follows from the classes of the declaration's types.
pub(crate) struct JvmSig {
    pub name: Option<Box<str>>,
    pub desc: Option<Box<str>>,
}

impl<'a> Decoder<'a> {
    fn new(names: &'a Names) -> Decoder<'a> {
        Decoder { names, table: NO_TABLE, tparams: Vec::new(), outer: None, enclosing: None, unresolved: 0, depth: 0, jvm: None }
    }

    /// Notes the `JvmMethodSignature` of the member being decoded, if signatures are wanted.
    /// `absent` is what to note when the member has none.
    fn note_jvm(&mut self, msg: Option<&[u8]>, absent: Option<JvmSig>) -> Res<()> {
        if self.jvm.is_none() {
            return Ok(());
        }
        let mut sig = absent;
        if let Some(msg) = msg {
            let (mut name, mut desc) = (None, None);
            let mut r = Reader::new(msg);
            while let Some((f, w)) = r.field()? {
                match f {
                    1 => name = Some(self.name(r.int(w)?)?),
                    2 => desc = Some(self.name(r.int(w)?)?),
                    _ => r.skip(w)?,
                }
            }
            sig = Some(JvmSig { name, desc });
        }
        self.jvm.as_mut().unwrap().push(sig);
        Ok(())
    }

    fn name(&self, i: i32) -> Res<Box<str>> {
        self.names.string(i).map(|s| s.into())
    }

    fn type_param_name(&mut self, id: i32) -> Option<Box<str>> {
        if let Some((_, name)) = self.tparams.iter().rev().find(|(i, _)| *i == id) {
            return Some(name.clone());
        }
        if self.outer.is_none() {
            self.outer = Some(self.enclosing.map_or(Vec::new(), |f| f()));
        }
        self.outer.as_ref().and_then(|o| o.get(id as usize)).cloned()
    }

    fn ty_ref(&mut self, r: TypeRef<'a>) -> Res<Ty> {
        match r {
            TypeRef::None => Ok(Ty::Unknown),
            TypeRef::Inline(msg) => self.ty(msg, false),
            TypeRef::Id(i) => {
                let &(a, b) = self.table.ranges.get(i as usize).ok_or("kotlin metadata: type id out of range")?;
                let msg = &self.table.buf[a as usize..b as usize];
                self.ty(msg, self.table.first_nullable >= 0 && i >= self.table.first_nullable)
            }
        }
    }

    /// Whether the type `r` refers to carries an annotation of the class `dotted` (field 100 on
    /// the JVM, extension 150 in builtins), without decoding it.
    fn ref_annotated(&self, r: TypeRef<'a>, dotted: &str) -> Res<bool> {
        let msg = match r {
            TypeRef::None => return Ok(false),
            TypeRef::Inline(msg) => msg,
            TypeRef::Id(i) => {
                let &(a, b) = self.table.ranges.get(i as usize).ok_or("kotlin metadata: type id out of range")?;
                &self.table.buf[a as usize..b as usize]
            }
        };
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            if (f == 100 || f == 150) && w == BYTES {
                if self.names.annotation_is(r.bytes(w)?, dotted)? {
                    return Ok(true);
                }
            } else {
                r.skip(w)?;
            }
        }
        Ok(false)
    }

    /// Whether the type `r` refers to is marked nullable, without decoding it.
    fn ref_nullable(&self, r: TypeRef<'a>) -> Res<bool> {
        match r {
            TypeRef::None => Ok(false),
            TypeRef::Id(i) => Ok(self.table.first_nullable >= 0 && i >= self.table.first_nullable),
            TypeRef::Inline(msg) => {
                let mut r = Reader::new(msg);
                while let Some((f, w)) = r.field()? {
                    if f == 3 {
                        return Ok(r.int(w)? != 0);
                    }
                    r.skip(w)?;
                }
                Ok(false)
            }
        }
    }

    /// A `Type` message. `nullable` is what the type table says of it (a type in the table does
    /// not say so itself).
    fn ty(&mut self, msg: &'a [u8], mut nullable: bool) -> Res<Ty> {
        if self.depth > 100 {
            return Err("kotlin metadata: types nested too deep");
        }
        let mut args: Vec<&'a [u8]> = Vec::new();
        let (mut class, mut param_id, mut param_name, mut flags) = (-1, -1, -1, 0);
        let (mut upper, mut outer) = (TypeRef::None, TypeRef::None);
        let mut ext_fn = false;
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            match f {
                1 => flags = r.int(w)?,
                2 => args.push(r.bytes(w)?),
                3 => nullable |= r.int(w)? != 0,
                5 => upper = TypeRef::Inline(r.bytes(w)?),
                8 => upper = TypeRef::Id(r.int(w)?),
                6 => class = r.int(w)?,
                7 => param_id = r.int(w)?,
                9 => param_name = r.int(w)?,
                10 => outer = TypeRef::Inline(r.bytes(w)?),
                11 => outer = TypeRef::Id(r.int(w)?),
                // The type's annotations: field 100 on the JVM, extension 150 in builtins.
                100 | 150 if w == BYTES => ext_fn |= self.names.annotation_is(r.bytes(w)?, "kotlin.ExtensionFunctionType")?,
                _ => r.skip(w)?,
            }
        }
        // A flexible type (`String!`, `(Mutable)List<T>`) is written as its lower bound with the
        // upper bound beside it. The class is the lower bound's; it is a platform type when the
        // bounds differ in nullability.
        let null = match upper {
            TypeRef::None if nullable => Null::Nullable,
            TypeRef::None => Null::NotNull,
            _ if self.ref_nullable(upper)? != nullable => Null::Platform,
            _ if nullable => Null::Nullable,
            _ => Null::NotNull,
        };
        if class >= 0 {
            self.depth += 1;
            let mut targs = Vec::with_capacity(args.len());
            for a in args {
                targs.push(self.ty_arg(a)?);
            }
            // `Outer<A>.Inner<B>`: the arguments of the outer class follow the inner one's.
            if let Ty::Class { args: more, .. } = self.ty_ref(outer)? {
                targs.extend(more);
            }
            self.depth -= 1;
            let mut fq = self.names.class_fq(class)?;
            let suspend_fn = flags & 1 != 0;
            if suspend_fn {
                unwrap_suspend(&mut fq, &mut targs);
            }
            let flex_mut = !matches!(upper, TypeRef::None)
                && matches!(
                    &*fq,
                    "kotlin.collections.MutableIterable"
                        | "kotlin.collections.MutableIterator"
                        | "kotlin.collections.MutableCollection"
                        | "kotlin.collections.MutableList"
                        | "kotlin.collections.MutableSet"
                        | "kotlin.collections.MutableListIterator"
                        | "kotlin.collections.MutableMap"
                        | "kotlin.collections.MutableMap.MutableEntry"
                );
            return Ok(Ty::Class { fq: fq.into(), args: targs, null, ext_fn, suspend_fn, flex_mut });
        }
        // Bit 1 of the flags: definitely not null (`T & Any`).
        let null = if flags & 2 != 0 { Null::NotNull } else { null };
        if param_name >= 0 {
            return Ok(Ty::Param { name: self.name(param_name)?.into(), null });
        }
        if param_id >= 0 {
            return Ok(match self.type_param_name(param_id) {
                Some(name) => Ty::Param { name: name.into(), null },
                None => {
                    self.unresolved += 1;
                    Ty::Unknown
                }
            });
        }
        // An alias name alone (only in the unexpanded form of an alias), or an error type.
        Ok(Ty::Unknown)
    }

    /// A `Type.Argument` message.
    fn ty_arg(&mut self, msg: &'a [u8]) -> Res<TyArg> {
        let mut projection = 2;
        let mut ty = TypeRef::None;
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            match f {
                1 => projection = r.int(w)?,
                2 => ty = TypeRef::Inline(r.bytes(w)?),
                3 => ty = TypeRef::Id(r.int(w)?),
                _ => r.skip(w)?,
            }
        }
        let variance = match projection {
            0 => Variance::In,
            1 => Variance::Out,
            2 => Variance::Inv,
            _ => return Ok(TyArg { variance: Variance::Star, ty: Ty::Unknown }),
        };
        Ok(TyArg { variance, ty: self.ty_ref(ty)? })
    }

    /// `TypeParameter` messages. All of them come into scope before any bound is read: a bound
    /// may name its own parameter or a later one (`T : Comparable<T>`).
    fn type_params(&mut self, protos: &[&'a [u8]]) -> Res<Vec<TypeParam>> {
        let mut out = Vec::with_capacity(protos.len());
        let mut bounds: Vec<Vec<TypeRef<'a>>> = Vec::with_capacity(protos.len());
        let mut ids = Vec::new();
        for msg in protos {
            let (mut id, mut name, mut variance) = (-1, -1, 2);
            let mut bs = Vec::new();
            let mut r = Reader::new(msg);
            while let Some((f, w)) = r.field()? {
                match f {
                    1 => id = r.int(w)?,
                    2 => name = r.int(w)?,
                    4 => variance = r.int(w)?,
                    5 => bs.push(TypeRef::Inline(r.bytes(w)?)),
                    6 => {
                        ids.clear();
                        r.ints(w, &mut ids)?;
                        bs.extend(ids.iter().map(|&i| TypeRef::Id(i)));
                    }
                    _ => r.skip(w)?,
                }
            }
            let name = self.name(name)?;
            self.tparams.push((id, name.clone()));
            let variance = match variance {
                0 => Variance::In,
                1 => Variance::Out,
                _ => Variance::Inv,
            };
            out.push(TypeParam { name, bounds: Vec::new(), variance });
            bounds.push(bs);
        }
        for (param, bs) in out.iter_mut().zip(bounds) {
            for b in bs {
                param.bounds.push(self.ty_ref(b)?);
            }
        }
        Ok(out)
    }

    /// A `ValueParameter` message.
    fn value_param(&mut self, msg: &'a [u8]) -> Res<Param> {
        let (mut flags, mut name) = (0, -1);
        let (mut ty, mut element) = (TypeRef::None, TypeRef::None);
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            match f {
                1 => flags = r.int(w)?,
                2 => name = r.int(w)?,
                3 => ty = TypeRef::Inline(r.bytes(w)?),
                5 => ty = TypeRef::Id(r.int(w)?),
                4 => element = TypeRef::Inline(r.bytes(w)?),
                6 => element = TypeRef::Id(r.int(w)?),
                _ => r.skip(w)?,
            }
        }
        // A vararg parameter has both its array type and its element type; the element is ours.
        let vararg = !matches!(element, TypeRef::None);
        let ty = self.ty_ref(if vararg { element } else { ty })?;
        // Bit 1: DECLARES_DEFAULT_VALUE.
        Ok(Param { name: self.name(name)?, ty, has_default: flags & 2 != 0, vararg })
    }

    /// Makes `table` the type table in force, if the declaration has one of its own (a local
    /// function does); returns the one to put back.
    fn enter_table(&mut self, table: Option<&'a [u8]>) -> Res<Option<Table<'a>>> {
        let Some(buf) = table else { return Ok(None) };
        let (ranges, first_nullable) = scan_table(buf)?;
        Ok(Some(std::mem::replace(&mut self.table, Table { buf, ranges: Cow::Owned(ranges), first_nullable })))
    }

    /// A `Function` message.
    fn function(&mut self, msg: &'a [u8]) -> Res<Callable> {
        let (mut flags, mut old, mut name) = (None, 6, -1);
        let (mut ret, mut receiver) = (TypeRef::None, TypeRef::None);
        let (mut tparams, mut params) = (Vec::new(), Vec::new());
        let (mut table, mut jvm) = (None, None);
        let mut deprecated = false;
        let mut contract = false;
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            match f {
                9 => flags = Some(r.int(w)?),
                // `contract`: what a call of the function tells the compiler's flow analysis.
                32 => {
                    contract = true;
                    r.skip(w)?
                }
                1 => old = r.int(w)?,
                2 => name = r.int(w)?,
                3 => ret = TypeRef::Inline(r.bytes(w)?),
                7 => ret = TypeRef::Id(r.int(w)?),
                4 => tparams.push(r.bytes(w)?),
                5 => receiver = TypeRef::Inline(r.bytes(w)?),
                8 => receiver = TypeRef::Id(r.int(w)?),
                6 => params.push(r.bytes(w)?),
                30 => table = Some(r.bytes(w)?),
                // The JVM's extension: the method's signature.
                100 if w == BYTES => jvm = Some(r.bytes(w)?),
                // Annotations kept in the metadata: field 12, or extension 150 in builtins.
                12 | 150 if w == BYTES => deprecated |= self.names.annotation_is(r.bytes(w)?, "kotlin.Deprecated")?,
                _ => r.skip(w)?,
            }
        }
        let flags = flags.unwrap_or_else(|| old_flags(old));
        self.note_jvm(jvm, Some(JvmSig { name: None, desc: None }))?;
        let mark = self.tparams.len();
        let outer_table = self.enter_table(table)?;
        let type_params = self.type_params(&tparams)?;
        let receiver = match receiver {
            TypeRef::None => None,
            r => Some(self.ty_ref(r)?),
        };
        let mut out_params = Vec::with_capacity(params.len());
        let mut param_flags: Vec<u8> = Vec::new();
        let mut mixed = false;
        for (i, p) in params.into_iter().enumerate() {
            // Bits 2 and 3 of a parameter's flags: crossinline, noinline.
            let mut pf = 0u8;
            let mut ty = TypeRef::None;
            let mut pr = Reader::new(p);
            while let Some((f, w)) = pr.field()? {
                match f {
                    1 => {
                        let bits = pr.int(w)?;
                        mixed |= bits & 12 != 0;
                        if bits & 4 != 0 {
                            pf |= pfl::CROSSINLINE;
                        }
                        if bits & 8 != 0 {
                            pf |= pfl::NOINLINE;
                        }
                    }
                    3 => ty = TypeRef::Inline(pr.bytes(w)?),
                    5 => ty = TypeRef::Id(pr.int(w)?),
                    _ => pr.skip(w)?,
                }
            }
            if self.ref_annotated(ty, "androidx.compose.runtime.Composable")? {
                pf |= pfl::COMPOSABLE;
            }
            if pf != 0 {
                param_flags.resize(i, 0);
                param_flags.push(pf);
            }
            out_params.push(self.value_param(p)?);
        }
        let ret = self.ty_ref(ret)?;
        self.tparams.truncate(mark);
        if let Some(t) = outer_table {
            self.table = t;
        }
        // From bit 8: operator, infix, inline, tailrec, external, suspend.
        let mut bits = visibility(flags) | modality(flags);
        if mixed {
            bits |= cf::INLINE_MIXED;
        }
        for (bit, flag) in [(8, cf::OPERATOR), (9, cf::INFIX), (10, cf::INLINE), (13, cf::SUSPEND)] {
            if flags & (1 << bit) != 0 {
                bits |= flag;
            }
        }
        if deprecated {
            bits |= cf::DEPRECATED;
        }
        if contract {
            bits |= cf::CONTRACT;
        }
        Ok(Callable { name: self.name(name)?, kind: CallableKind::Fun, receiver, params: out_params, ret, type_params, flags: bits, param_flags })
    }

    /// A `Property` message.
    fn property(&mut self, msg: &'a [u8]) -> Res<Callable> {
        let (mut flags, mut old, mut name) = (None, 2054, -1);
        let (mut ret, mut receiver) = (TypeRef::None, TypeRef::None);
        let mut tparams = Vec::new();
        let mut deprecated = false;
        let mut getter = None;
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            match f {
                11 => flags = Some(r.int(w)?),
                1 => old = r.int(w)?,
                2 => name = r.int(w)?,
                3 => ret = TypeRef::Inline(r.bytes(w)?),
                9 => ret = TypeRef::Id(r.int(w)?),
                4 => tparams.push(r.bytes(w)?),
                5 => receiver = TypeRef::Inline(r.bytes(w)?),
                10 => receiver = TypeRef::Id(r.int(w)?),
                // The JVM's extension, `JvmPropertySignature`: its field 3 is the getter.
                100 if w == BYTES => {
                    let mut m = Reader::new(r.bytes(w)?);
                    while let Some((f, w)) = m.field()? {
                        if f == 3 {
                            getter = Some(m.bytes(w)?);
                        } else {
                            m.skip(w)?;
                        }
                    }
                }
                14 | 150 if w == BYTES => deprecated |= self.names.annotation_is(r.bytes(w)?, "kotlin.Deprecated")?,
                _ => r.skip(w)?,
            }
        }
        let flags = flags.unwrap_or_else(|| old_flags(old));
        self.note_jvm(getter, None)?;
        let mark = self.tparams.len();
        let type_params = self.type_params(&tparams)?;
        let receiver = match receiver {
            TypeRef::None => None,
            r => Some(self.ty_ref(r)?),
        };
        let ret = self.ty_ref(ret)?;
        self.tparams.truncate(mark);
        // From bit 8: var, has getter, has setter, const, lateinit.
        let mut bits = visibility(flags) | modality(flags);
        for (bit, flag) in [(8, cf::VAR), (11, cf::CONST), (12, cf::LATEINIT)] {
            if flags & (1 << bit) != 0 {
                bits |= flag;
            }
        }
        if deprecated {
            bits |= cf::DEPRECATED;
        }
        Ok(Callable { name: self.name(name)?, kind: CallableKind::Prop, receiver, params: Vec::new(), ret, type_params, flags: bits, param_flags: Vec::new() })
    }

    /// A `Constructor` message; `owner` is the type it makes.
    fn constructor(&mut self, msg: &'a [u8], owner: &Ty) -> Res<Callable> {
        let mut flags = 6;
        let mut params = Vec::new();
        let mut deprecated = false;
        let mut jvm = None;
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            match f {
                1 => flags = r.int(w)?,
                2 => params.push(r.bytes(w)?),
                100 if w == BYTES => jvm = Some(r.bytes(w)?),
                3 | 150 if w == BYTES => deprecated |= self.names.annotation_is(r.bytes(w)?, "kotlin.Deprecated")?,
                _ => r.skip(w)?,
            }
        }
        self.note_jvm(jvm, Some(JvmSig { name: None, desc: None }))?;
        let mut out_params = Vec::with_capacity(params.len());
        for p in params {
            out_params.push(self.value_param(p)?);
        }
        // Bit 4: a secondary constructor.
        let mut bits = visibility(flags) | cf::FINAL;
        if flags & 16 != 0 {
            bits |= cf::SECONDARY;
        }
        if deprecated {
            bits |= cf::DEPRECATED;
        }
        Ok(Callable {
            name: "<init>".into(),
            kind: CallableKind::Ctor,
            receiver: None,
            params: out_params,
            ret: owner.clone(),
            type_params: Vec::new(),
            flags: bits,
            param_flags: Vec::new(),
        })
    }

    /// A `TypeAlias` message of `package`.
    fn type_alias(&mut self, msg: &'a [u8], package: &str) -> Res<TypeAlias> {
        let (mut flags, mut name) = (6, -1);
        let mut expanded = TypeRef::None;
        let mut tparams = Vec::new();
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            match f {
                1 => flags = r.int(w)?,
                2 => name = r.int(w)?,
                3 => tparams.push(r.bytes(w)?),
                6 => expanded = TypeRef::Inline(r.bytes(w)?),
                7 => expanded = TypeRef::Id(r.int(w)?),
                _ => r.skip(w)?,
            }
        }
        let mark = self.tparams.len();
        let type_params = self.type_params(&tparams)?;
        let expansion = self.ty_ref(expanded)?;
        self.tparams.truncate(mark);
        let name = self.names.string(name)?;
        let fq = if package.is_empty() { name.into() } else { format!("{package}.{name}").into() };
        Ok(TypeAlias { fq, type_params, expansion, flags: visibility(flags) })
    }
}

/// A class, with what else decoding it found.
pub(crate) struct DecodedClass {
    pub class: Class,
    /// How many types named a type parameter that is not in scope.
    pub unresolved: u32,
    /// If asked for: the JVM method of each of `class.members`, in their order (none for a
    /// property without a getter).
    pub jvm: Vec<Option<JvmSig>>,
}

/// A `Class` message. `jvm` asks for the members' JVM signatures too. `lookup` finds an enclosing class, for its type parameters.
fn class(names: &Names, msg: &[u8], origin: Origin, lookup: &dyn Fn(&str) -> Option<Arc<Class>>, jvm: bool) -> Res<DecodedClass> {
    let (mut flags, mut fq_name, mut companion) = (6, -1, -1);
    let (mut tparams, mut supertypes) = (Vec::new(), Vec::new());
    let (mut ctors, mut functions, mut properties, mut entries) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut supertype_ids, mut nested) = (Vec::new(), Vec::new());
    let mut table = None;
    let mut deprecated = false;
    let mut r = Reader::new(msg);
    while let Some((f, w)) = r.field()? {
        match f {
            1 => flags = r.int(w)?,
            3 => fq_name = r.int(w)?,
            4 => companion = r.int(w)?,
            5 => tparams.push(r.bytes(w)?),
            6 => supertypes.push(TypeRef::Inline(r.bytes(w)?)),
            2 => r.ints(w, &mut supertype_ids)?,
            7 => r.ints(w, &mut nested)?,
            8 => ctors.push(r.bytes(w)?),
            9 => functions.push(r.bytes(w)?),
            10 => properties.push(r.bytes(w)?),
            13 => entries.push(r.bytes(w)?),
            30 => table = Some(r.bytes(w)?),
            25 | 150 if w == BYTES => deprecated |= names.annotation_is(r.bytes(w)?, "kotlin.Deprecated")?,
            _ => r.skip(w)?,
        }
    }
    supertypes.extend(supertype_ids.iter().map(|&i| TypeRef::Id(i)));
    let (package, relative) = names.class_id(fq_name)?;
    let fq: Box<str> = if package.is_empty() { relative.as_str().into() } else { format!("{package}.{relative}").into() };
    // The classes around a nested class, outermost first; their type parameters are in scope
    // in an inner class, numbered before its own.
    let around = move || {
        let mut names = Vec::new();
        let mut at = 0;
        while let Some(dot) = relative[at..].find('.') {
            let outer = &relative[..at + dot];
            let outer_fq = if package.is_empty() { outer.to_string() } else { format!("{package}.{outer}") };
            match lookup(&outer_fq) {
                Some(c) => names.extend(c.type_params.iter().map(|p| p.name.clone())),
                None => return Vec::new(),
            }
            at += dot + 1;
        }
        names
    };
    // `around` lives as long as this call; the decoder only uses it within.
    let around: &dyn Fn() -> Vec<Box<str>> = &around;
    let mut d = Decoder::new(names);
    d.enclosing = Some(around);
    d.jvm = jvm.then(Vec::new);
    if let Some(buf) = table {
        let (ranges, first_nullable) = scan_table(buf)?;
        d.table = Table { buf, ranges: Cow::Owned(ranges), first_nullable };
    }
    let type_params = d.type_params(&tparams)?;
    let mut out_supertypes = Vec::with_capacity(supertypes.len());
    for s in supertypes {
        out_supertypes.push(d.ty_ref(s)?);
    }
    let owner = Ty::Class {
        fq: fq.clone().into(),
        args: type_params
            .iter()
            .map(|p| TyArg { variance: Variance::Inv, ty: Ty::Param { name: p.name.clone().into(), null: Null::NotNull } })
            .collect(),
        null: Null::NotNull,
        ext_fn: false,
        suspend_fn: false,
        flex_mut: false,
    };
    let mut members = Vec::with_capacity(ctors.len() + functions.len() + properties.len());
    for c in ctors {
        members.push(d.constructor(c, &owner)?);
    }
    for f in functions {
        members.push(d.function(f)?);
    }
    for p in properties {
        members.push(d.property(p)?);
    }
    let mut enum_entries = Vec::with_capacity(entries.len());
    for e in entries {
        let mut r = Reader::new(e);
        while let Some((f, w)) = r.field()? {
            if f == 1 {
                enum_entries.push(d.name(r.int(w)?)?);
            } else {
                r.skip(w)?;
            }
        }
    }
    let mut nested_names = Vec::with_capacity(nested.len());
    for n in nested {
        nested_names.push(d.name(n)?);
    }
    // After visibility and modality: the kind (three bits from bit 6), then inner, data,
    // external, expect, value, fun.
    let kind = match (flags >> 6) & 7 {
        1 => ClassKind::Interface,
        2 => ClassKind::EnumClass,
        3 => ClassKind::EnumEntry,
        4 => ClassKind::AnnotationClass,
        5 => ClassKind::Object,
        6 => ClassKind::CompanionObject,
        _ => ClassKind::Class,
    };
    let mut bits = visibility(flags);
    bits |= match (flags >> 4) & 3 {
        0 => kf::FINAL,
        1 => kf::OPEN,
        2 => kf::ABSTRACT,
        _ => kf::SEALED,
    };
    for (bit, flag) in [(9, kf::INNER), (10, kf::DATA), (13, kf::VALUE), (14, kf::FUN_INTERFACE)] {
        if flags & (1 << bit) != 0 {
            bits |= flag;
        }
    }
    if deprecated {
        bits |= kf::DEPRECATED;
    }
    let class = Class {
        fq,
        kind,
        origin,
        type_params,
        supertypes: out_supertypes,
        members,
        nested: nested_names,
        companion: if companion >= 0 { Some(d.name(companion)?) } else { None },
        enum_entries,
        flags: bits,
    };
    Ok(DecodedClass { class, unresolved: d.unresolved, jvm: d.jvm.unwrap_or_default() })
}

/// A suspend function type is written as the function type it compiles to: `suspend (A) -> R` as
/// `Function2<A, Continuation<R>, Any?>` with the suspend flag. This puts it back as
/// `kotlin.coroutines.SuspendFunction1<A, R>`; a type that does not have that shape is left as it is.
fn unwrap_suspend(fq: &mut Box<str>, args: &mut Vec<TyArg>) {
    let Some(arity) = fq.strip_prefix("kotlin.Function").and_then(|n| n.parse::<usize>().ok()) else { return };
    if arity < 1 || args.len() != arity + 1 {
        return;
    }
    let result = match &mut args[arity - 1].ty {
        Ty::Class { fq, args, .. } if &**fq == "kotlin.coroutines.Continuation" && args.len() == 1 => args.pop().unwrap(),
        _ => return,
    };
    args.truncate(arity - 1);
    // The continuation's argument is `in R`; as a result it is just `R`.
    args.push(TyArg { variance: if result.variance == Variance::Star { Variance::Star } else { Variance::Inv }, ty: result.ty });
    *fq = format!("kotlin.coroutines.SuspendFunction{}", arity - 1).into();
}

/// What a class file's `@kotlin.Metadata` splits into: the string table and the message after it.
fn split_d1<'a>(bytes: &'a [u8], d2: &[&[u8]]) -> Res<(Names, &'a [u8])> {
    let mut r = Reader::new(bytes);
    let types = r.bytes(BYTES)?;
    Ok((Names::jvm(types, d2)?, r.rest()))
}

/// The class a class file's metadata of kind 1 describes.
pub(crate) fn decode_class(d1: &[&[u8]], d2: &[&[u8]], lookup: &dyn Fn(&str) -> Option<Arc<Class>>, jvm: bool) -> Res<DecodedClass> {
    let bytes = decode_bits(d1)?;
    let (names, msg) = split_d1(&bytes, d2)?;
    class(&names, msg, Origin::Kotlin, lookup, jvm)
}

/// Marks the members whose JVM method (`jvm`, in the members' order) is among `deprecated`, whose
/// flag says whether it is so at level `HIDDEN`.
pub(crate) fn mark_deprecated(members: &mut [Callable], jvm: &[Option<JvmSig>], deprecated: &[((String, String), bool)]) {
    if deprecated.is_empty() {
        return;
    }
    for (member, sig) in members.iter_mut().zip(jvm) {
        let method = sig.as_ref().and_then(|sig| super::kotlin_jvm::jvm_method(member, sig));
        if let Some((_, hidden)) = method.and_then(|m| deprecated.iter().find(|(d, _)| *d == m)) {
            member.flags |= if *hidden { cf::DEPRECATED | cf::HIDDEN } else { cf::DEPRECATED };
        }
    }
}

/// What a top-level declaration is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DeclKind {
    Fun,
    Prop,
    Alias,
}

/// A top-level declaration of a `Part`, found but not decoded: its name and where its message is.
pub(crate) struct Decl {
    pub name: Box<str>,
    pub kind: DeclKind,
    range: (u32, u32),
}

/// The top-level declarations of one file (a file facade or a part of a multi-file class), or of
/// one `.kotlin_builtins` file, which has classes too. Kept as the bytes they are; a declaration
/// is decoded when it is asked for by name.
pub(crate) struct Part {
    names: Names,
    bytes: Vec<u8>,
    /// The `Package` message in `bytes`, and its type table.
    package: (u32, u32),
    table: (u32, u32),
    ranges: Vec<(u32, u32)>,
    first_nullable: i32,
    /// For builtins: each `Class` message, by the class's name.
    pub classes: Vec<(Box<str>, (u32, u32))>,
    /// For a class file: its deprecated methods, as `kotlin_jvm::jvm_method` names them, and
    /// whether each is so at level `HIDDEN`.
    pub deprecated: Vec<((String, String), bool)>,
}

/// Where `sub`, a slice of `whole`, is in it.
fn range_in(whole: &[u8], sub: &[u8]) -> (u32, u32) {
    let start = sub.as_ptr() as usize - whole.as_ptr() as usize;
    (start as u32, (start + sub.len()) as u32)
}

impl Part {
    /// From a class file's metadata of kind 2 (file facade) or 5 (multi-file class part).
    pub(crate) fn from_metadata(d1: &[&[u8]], d2: &[&[u8]]) -> Res<Part> {
        let bytes = decode_bits(d1)?;
        let (names, msg) = split_d1(&bytes, d2)?;
        let package = range_in(&bytes, msg);
        Part::new(names, bytes, package, Vec::new())
    }

    /// From a `.kotlin_builtins` file: a version (a count, then that many big-endian ints), then a
    /// `PackageFragment` message with its own string tables.
    pub(crate) fn from_builtins(file: Vec<u8>) -> Res<Part> {
        let int = |at: usize| file.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()) as usize);
        let count = int(0).filter(|&n| n <= 16).ok_or("kotlin builtins: bad version header")?;
        let body = file.get(4 + 4 * count..).ok_or("kotlin builtins: truncated")?;
        let (mut strings, mut qualified, mut package): (&[u8], &[u8], &[u8]) = (&[], &[], &[]);
        let mut class_msgs = Vec::new();
        let mut r = Reader::new(body);
        while let Some((f, w)) = r.field()? {
            match f {
                1 => strings = r.bytes(w)?,
                2 => qualified = r.bytes(w)?,
                3 => package = r.bytes(w)?,
                4 => class_msgs.push(r.bytes(w)?),
                _ => r.skip(w)?,
            }
        }
        let names = Names::tables(strings, qualified)?;
        let mut classes = Vec::with_capacity(class_msgs.len());
        for msg in class_msgs {
            // Only the name for now: field 3 of `Class`.
            let mut r = Reader::new(msg);
            while let Some((f, w)) = r.field()? {
                if f == 3 {
                    classes.push((names.class_fq(r.int(w)?)?, range_in(&file, msg)));
                    break;
                }
                r.skip(w)?;
            }
        }
        // An absent package is an empty message; any empty range of the file stands for it.
        let package = if package.is_empty() { (0, 0) } else { range_in(&file, package) };
        Part::new(names, file, package, classes)
    }

    fn new(names: Names, bytes: Vec<u8>, package: (u32, u32), classes: Vec<(Box<str>, (u32, u32))>) -> Res<Part> {
        let (table, ranges, deprecated) = ((0, 0), Vec::new(), Vec::new());
        let mut part = Part { names, bytes, package, table, ranges, first_nullable: -1, classes, deprecated };
        let msg = &part.bytes[package.0 as usize..package.1 as usize];
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            if f == 30 {
                let table = r.bytes(w)?;
                let (ranges, first_nullable) = scan_table(table)?;
                let at = range_in(&part.bytes, table);
                (part.table, part.ranges, part.first_nullable) = (at, ranges, first_nullable);
                break;
            }
            r.skip(w)?;
        }
        Ok(part)
    }

    /// The top-level declarations, by a pass over the `Package` message that reads only names.
    pub(crate) fn decls(&self) -> Res<Vec<Decl>> {
        let msg = &self.bytes[self.package.0 as usize..self.package.1 as usize];
        let mut out = Vec::new();
        let mut r = Reader::new(msg);
        while let Some((f, w)) = r.field()? {
            let kind = match f {
                3 => DeclKind::Fun,
                4 => DeclKind::Prop,
                5 => DeclKind::Alias,
                _ => {
                    r.skip(w)?;
                    continue;
                }
            };
            let decl = r.bytes(w)?;
            // `name` is field 2 of all three messages.
            let mut m = Reader::new(decl);
            while let Some((f, w)) = m.field()? {
                if f == 2 {
                    let name = self.names.string(m.int(w)?)?.into();
                    out.push(Decl { name, kind, range: range_in(&self.bytes, decl) });
                    break;
                }
                m.skip(w)?;
            }
        }
        Ok(out)
    }

    fn decoder(&self) -> Decoder<'_> {
        let mut d = Decoder::new(&self.names);
        d.table = Table {
            buf: &self.bytes[self.table.0 as usize..self.table.1 as usize],
            ranges: Cow::Borrowed(&self.ranges),
            first_nullable: self.first_nullable,
        };
        d
    }

    /// The function or property `decl` (one of `decls`) is.
    pub(crate) fn callable(&self, decl: &Decl) -> Res<Callable> {
        self.callable_jvm(decl, false).map(|(c, _)| c)
    }

    /// The same and, if `jvm`, the JVM method the metadata says it compiles to.
    pub(crate) fn callable_jvm(&self, decl: &Decl, jvm: bool) -> Res<(Callable, Option<JvmSig>)> {
        let msg = &self.bytes[decl.range.0 as usize..decl.range.1 as usize];
        let mut d = self.decoder();
        // The JVM method is wanted too when some method of the file is deprecated: is it this one?
        d.jvm = (jvm || !self.deprecated.is_empty()).then(Vec::new);
        let mut callable = match decl.kind {
            DeclKind::Fun => d.function(msg)?,
            DeclKind::Prop => d.property(msg)?,
            DeclKind::Alias => return Err("kotlin metadata: a type alias is not a callable"),
        };
        let sig = d.jvm.and_then(|mut list| list.pop()).flatten();
        mark_deprecated(std::slice::from_mut(&mut callable), std::slice::from_ref(&sig), &self.deprecated);
        Ok((callable, sig))
    }

    /// The type alias `decl` is, in `package`.
    pub(crate) fn alias(&self, decl: &Decl, package: &str) -> Res<TypeAlias> {
        let msg = &self.bytes[decl.range.0 as usize..decl.range.1 as usize];
        self.decoder().type_alias(msg, package)
    }

    /// The builtin class whose message is at `range` (one of `classes`).
    pub(crate) fn class(&self, range: (u32, u32), lookup: &dyn Fn(&str) -> Option<Arc<Class>>) -> Res<DecodedClass> {
        let msg = &self.bytes[range.0 as usize..range.1 as usize];
        class(&self.names, msg, Origin::Builtin, lookup, false)
    }
}

/// What a `.kotlin_module` file lists: packages, and for each the classes with its declarations.
pub(crate) type ModulePackages = Vec<(Box<str>, Vec<Box<str>>)>;

/// A `.kotlin_module` file: for each package, the internal names (`kotlin/text/StringsKt`) of the
/// classes that hold its top-level declarations: file facades and parts of multi-file classes.
pub(crate) fn parse_module(file: &[u8]) -> Res<ModulePackages> {
    // A version (a count and that many big-endian ints) and, since 1.4, an int of flags.
    let int = |at: usize| file.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()) as usize);
    let count = int(0).filter(|&n| n <= 16).ok_or("kotlin module: bad version header")?;
    let version = (int(4).unwrap_or(0), int(8).unwrap_or(0));
    let mut at = 4 + 4 * count;
    if count >= 2 && version >= (1, 4) {
        at += 4;
    }
    let body = file.get(at..).ok_or("kotlin module: truncated")?;
    let text = |b: &[u8]| std::str::from_utf8(b).map(Box::<str>::from).map_err(|_| "kotlin module: name is not UTF-8");
    let mut packages = Vec::new();
    // Packages name a JVM package by its index in this list, which follows them in the file.
    let mut jvm_packages: Vec<Box<str>> = Vec::new();
    let mut pending: Vec<(usize, Vec<Box<str>>, Vec<i32>)> = Vec::new();
    let mut r = Reader::new(body);
    while let Some((f, w)) = r.field()? {
        match f {
            1 => {
                let mut package: Box<str> = "".into();
                let mut names = Vec::new();
                // Classes whose JVM package is not the Kotlin one (`@JvmPackageName`), and for
                // each the index of its JVM package.
                let (mut moved, mut moved_ids) = (Vec::new(), Vec::new());
                let mut m = Reader::new(r.bytes(w)?);
                while let Some((f, w)) = m.field()? {
                    match f {
                        1 => package = text(m.bytes(w)?)?,
                        2 => names.push(text(m.bytes(w)?)?),
                        5 => moved.push(text(m.bytes(w)?)?),
                        6 => m.ints(w, &mut moved_ids)?,
                        _ => m.skip(w)?,
                    }
                }
                let dir = package.replace('.', "/");
                let internal: Vec<Box<str>> =
                    names.iter().map(|n| if dir.is_empty() { n.clone() } else { format!("{dir}/{n}").into() }).collect();
                if !moved.is_empty() {
                    pending.push((packages.len(), moved, moved_ids));
                }
                packages.push((package, internal));
            }
            3 => jvm_packages.push(text(r.bytes(w)?)?),
            _ => r.skip(w)?,
        }
    }
    for (at, moved, ids) in pending {
        for (i, name) in moved.into_iter().enumerate() {
            // A missing index means the same as the last one given.
            let Some(&id) = ids.get(i).or(ids.last()) else { continue };
            let Some(jvm) = jvm_packages.get(id as usize) else { continue };
            let dir = jvm.replace('.', "/");
            packages[at].1.push(if dir.is_empty() { name } else { format!("{dir}/{name}").into() });
        }
    }
    Ok(packages)
}
