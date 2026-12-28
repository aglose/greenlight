//! JVM class files: enough of the format to say what a class declares.
//!
//! A class file is a constant pool (every name and string, referred to by index), the class's
//! flags and supertypes, its fields and methods, and attributes on each of those. A class Kotlin
//! compiled carries `@kotlin.Metadata`, and what it declares is read from that
//! (`kotlin_metadata`); for any other class it is read here from the fields and methods, with
//! their generic signatures, nullability annotations and parameter names where the file has them.
//! Only bytecode checks request method bodies (see `references`).

use super::annotations::{Ann, AnnSource, AnnValue, Const};
use super::java_sig::{count_params, JavaNames, Sig};
use super::{callable_flags as cf, class_flags as kf};
use super::{Callable, CallableKind, Class, ClassKind, Null, Origin, Param, RawMember, Res, Ty, TyArg, Variance};
use std::borrow::Cow;

const ACC_PUBLIC: u16 = 0x0001;
const ACC_PRIVATE: u16 = 0x0002;
const ACC_PROTECTED: u16 = 0x0004;
const ACC_STATIC: u16 = 0x0008;
const ACC_FINAL: u16 = 0x0010;
const ACC_BRIDGE: u16 = 0x0040;
const ACC_VARARGS: u16 = 0x0080;
const ACC_INTERFACE: u16 = 0x0200;
const ACC_ABSTRACT: u16 = 0x0400;
const ACC_SYNTHETIC: u16 = 0x1000;
const ACC_ANNOTATION: u16 = 0x2000;
const ACC_ENUM: u16 = 0x4000;
const ACC_MANDATED: u16 = 0x8000;

/// Appends a string of the constant pool, which is in "modified UTF-8": as UTF-8, but U+0000 is
/// two bytes and a character beyond the BMP is two surrogates of three bytes each.
pub(crate) fn mutf8_push(b: &[u8], out: &mut String) {
    if let Ok(s) = std::str::from_utf8(b) {
        // Valid UTF-8 has neither of the two differences (surrogates are not valid in it).
        out.push_str(s);
        return;
    }
    let mut units = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let at = |k: usize| (b.get(i + k).copied().unwrap_or(0) & 0x3f) as u16;
        if c < 0x80 {
            units.push(c as u16);
            i += 1;
        } else if c & 0xe0 == 0xc0 {
            units.push(((c & 0x1f) as u16) << 6 | at(1));
            i += 2;
        } else {
            units.push(((c & 0x0f) as u16) << 12 | at(1) << 6 | at(2));
            i += 3;
        }
    }
    out.extend(char::decode_utf16(units).map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER)));
}

/// A string of the constant pool as text.
pub(crate) fn mutf8(b: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(b) {
        Ok(s) => Cow::Borrowed(s),
        Err(_) => {
            let mut s = String::new();
            mutf8_push(b, &mut s);
            Cow::Owned(s)
        }
    }
}

/// A position in the file, with big-endian reads that fail past the end.
#[derive(Clone)]
struct Cur<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Cur<'a> {
    #[inline]
    fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        let s = self.d.get(self.p..self.p.wrapping_add(n)).ok_or("class file: truncated")?;
        self.p += n;
        Ok(s)
    }

    #[inline]
    fn u1(&mut self) -> Res<u8> {
        Ok(self.take(1)?[0])
    }

    #[inline]
    fn u2(&mut self) -> Res<u16> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    #[inline]
    fn u4(&mut self) -> Res<u32> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// JVMS 6.5. Switch padding is relative to the start of the Code array.
    fn skip_operands(&mut self, op: u8) -> Res<()> {
        let n = match op {
            0x10 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 1,
            0x11 | 0x14 | 0x84 | 0x99..=0xa8 | 0xbb | 0xbd | 0xc0 | 0xc1 | 0xc6 | 0xc7 => 2,
            0xc5 => 3,
            0xba | 0xc8 | 0xc9 => 4,
            0xc4 => if self.u1()? == 0x84 { 4 } else { 2 }, // wide iinc or load/store/ret
            0xaa | 0xab => {
                self.take((4 - self.p % 4) % 4 + 4)?; // padding and default
                let words = if op == 0xaa {
                    let low = i64::from(self.u4()? as i32);
                    i64::from(self.u4()? as i32) - low + 1
                } else {
                    i64::from(self.u4()? as i32) * 2
                };
                usize::try_from(words * 4).map_err(|_| "class file: invalid switch")?
            }
            0xca.. => return Err("class file: invalid instruction"),
            _ => 0,
        };
        self.take(n)?;
        Ok(())
    }

    /// The attributes that start here (a count, then for each a name, a length and that many
    /// bytes), given to `f` as the name's constant and the bytes.
    fn attributes(&mut self, mut f: impl FnMut(u16, &'a [u8]) -> Res<()>) -> Res<()> {
        for _ in 0..self.u2()? {
            let name = self.u2()?;
            let len = self.u4()? as usize;
            f(name, self.take(len)?)?;
        }
        Ok(())
    }
}

/// A class file, with its constant pool indexed and its members passed over.
pub(crate) struct ClassFile<'a> {
    data: &'a [u8],
    /// Where each constant's tag byte is; 0 for the slots that hold none.
    pool: Vec<u32>,
    pub access: u16,
    this_class: u16,
    super_class: u16,
    /// Where the count of interfaces, of fields and of class attributes are.
    interfaces: usize,
    members: usize,
    attributes: usize,
}

/// `@kotlin.Metadata` as written on a class: the kind (1 class, 2 file facade, 3 synthetic,
/// 4 multi-file facade, 5 multi-file part), and the data, still as constant-pool strings.
pub(crate) struct Meta<'a> {
    pub kind: i32,
    pub d1: Vec<&'a [u8]>,
    pub d2: Vec<&'a [u8]>,
}

/// An entry of `InnerClasses`: a nested class the file mentions, by internal name, with the class
/// it is declared in, its simple name (neither for a local or anonymous class) and its real flags.
pub(crate) struct Inner<'a> {
    pub name: &'a [u8],
    pub outer: Option<&'a [u8]>,
    pub simple: Option<&'a [u8]>,
    pub access: u16,
}

/// What the attributes of the class itself say.
#[derive(Default)]
pub(crate) struct ClassAttrs<'a> {
    pub meta: Option<Meta<'a>>,
    pub signature: Option<&'a [u8]>,
    pub inner: Vec<Inner<'a>>,
    pub deprecated: bool,
    pub sealed: bool,
}

/// What the attributes of a field or method say. Annotation attributes are kept as they are and
/// read when the member's types are known.
#[derive(Default)]
struct MemberAttrs<'a> {
    signature: Option<&'a [u8]>,
    deprecated: bool,
    constant: bool,
    /// What a nullability annotation on the member says of its type or result.
    null: Option<Null>,
    /// That annotation is one the compiler takes as it stands (`null_exact`).
    null_exact: bool,
    /// `Runtime(In)VisibleParameterAnnotations`, `MethodParameters`, `Runtime(In)VisibleTypeAnnotations`.
    param_annotations: [Option<&'a [u8]>; 2],
    method_parameters: Option<&'a [u8]>,
    type_annotations: [Option<&'a [u8]>; 2],
}

/// What an annotation says about nullability, by its simple name: every library has its own
/// `Nullable` and `NonNull`, and the compiler knows them by a list this stands in for.
fn nullness(descriptor: &[u8]) -> Option<Null> {
    let name = descriptor.strip_suffix(b";")?;
    let simple = &name[name.iter().rposition(|&c| c == b'/' || c == b'$').map_or(0, |i| i + 1)..];
    match simple {
        b"Nullable" | b"RecentlyNullable" | b"CheckForNull" | b"NullableDecl" | b"NullableType" => Some(Null::Nullable),
        b"NonNull" | b"NotNull" | b"Nonnull" | b"RecentlyNonNull" | b"NonNullDecl" => Some(Null::NotNull),
        _ => None,
    }
}

/// Whether a nullability annotation is one the compiler takes as it stands: those it knows by
/// their full names and gives a type that is nullable or not, and no platform type with a
/// warning (as it does for `RecentlyNullable`) or nothing at all (an annotation of the same
/// simple name it has never heard of). `plain`: the annotation has no arguments.
fn null_exact(descriptor: &[u8], plain: bool) -> bool {
    let Some(name) = descriptor.strip_prefix(b"L").and_then(|d| d.strip_suffix(b";")) else { return false };
    let Some(at) = name.iter().rposition(|&c| c == b'/') else { return false };
    let (package, simple) = (&name[..at], &name[at + 1..]);
    match package {
        b"org/jetbrains/annotations" => matches!(simple, b"Nullable" | b"NotNull"),
        b"androidx/annotation" | b"android/support/annotation" | b"android/annotation" | b"com/android/annotations" | b"org/eclipse/jdt/annotation"
        | b"org/checkerframework/checker/nullness/qual" | b"io/reactivex/annotations" | b"io/reactivex/rxjava3/annotations" => {
            matches!(simple, b"Nullable" | b"NonNull")
        }
        b"javax/annotation" => matches!(simple, b"Nullable" | b"CheckForNull") || (simple == b"Nonnull" && plain),
        b"edu/umd/cs/findbugs/annotations" => matches!(simple, b"Nullable" | b"CheckForNull" | b"NonNull"),
        b"org/checkerframework/checker/nullness/compatqual" => matches!(simple, b"NullableDecl" | b"NonNullDecl"),
        b"lombok" => simple == b"NonNull",
        _ => false,
    }
}

impl<'a> ClassFile<'a> {
    pub(crate) fn parse(data: &'a [u8]) -> Res<ClassFile<'a>> {
        let mut c = Cur { d: data, p: 0 };
        if c.u4()? != 0xCAFE_BABE {
            return Err("class file: bad magic");
        }
        c.take(4)?;
        let count = c.u2()? as usize;
        let mut pool = vec![0u32; count.max(1)];
        let mut i = 1;
        while i < count {
            pool[i] = c.p as u32;
            let skip = match c.u1()? {
                1 => c.u2()? as usize,
                3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => 4,
                // Long and Double take two slots.
                5 | 6 => {
                    i += 1;
                    8
                }
                7 | 8 | 16 | 19 | 20 => 2,
                15 => 3,
                _ => return Err("class file: unknown constant"),
            };
            c.take(skip)?;
            i += 1;
        }
        let access = c.u2()?;
        let this_class = c.u2()?;
        let super_class = c.u2()?;
        let interfaces = c.p;
        let n = c.u2()? as usize;
        c.take(2 * n)?;
        let members = c.p;
        // Fields, then methods: pass over both; only a class Kotlin did not compile needs them.
        for _ in 0..2 {
            for _ in 0..c.u2()? {
                c.take(6)?;
                c.attributes(|_, _| Ok(()))?;
            }
        }
        Ok(ClassFile { data, pool, access, this_class, super_class, interfaces, members, attributes: c.p })
    }

    fn constant(&self, index: u16, tag: u8) -> Res<Cur<'a>> {
        let at = *self.pool.get(index as usize).ok_or("class file: constant index out of range")? as usize;
        if at == 0 || self.data[at] != tag {
            return Err("class file: constant of the wrong kind");
        }
        Ok(Cur { d: self.data, p: at + 1 })
    }

    /// The bytes of a `CONSTANT_Utf8`.
    fn utf8(&self, index: u16) -> Res<&'a [u8]> {
        let mut c = self.constant(index, 1)?;
        let len = c.u2()? as usize;
        c.take(len)
    }

    /// The internal name a `CONSTANT_Class` holds.
    fn class_name(&self, index: u16) -> Res<&'a [u8]> {
        self.utf8(self.constant(index, 7)?.u2()?)
    }

    fn int(&self, index: u16) -> Res<i32> {
        Ok(self.constant(index, 3)?.u4()? as i32)
    }

    /// The class's internal name: `java/util/Map$Entry`.
    pub(crate) fn name(&self) -> Res<&'a [u8]> {
        self.class_name(self.this_class)
    }

    /// Owners of field/method instructions and class literals, plus object return types.
    /// Keep this separate from declaration resolution so ordinary classpath reads skip Code.
    pub(crate) fn references(&self, mut visit: impl FnMut(&'a [u8])) -> Res<()> {
        let mut c = Cur { d: self.data, p: self.members };
        for _ in 0..c.u2()? {
            c.take(6)?;
            c.attributes(|_, _| Ok(()))?;
        }
        let this = self.name()?;
        for _ in 0..c.u2()? {
            c.take(4)?;
            let desc = self.utf8(c.u2()?)?;
            if let Some(end) = desc.iter().position(|&b| b == b')') {
                if let Some(owner) = desc[end + 1..].strip_prefix(b"L").and_then(|s| s.strip_suffix(b";")) {
                    visit(owner);
                }
            }
            c.attributes(|name, bytes| {
                if self.utf8(name)? != b"Code" {
                    return Ok(());
                }
                let mut attr = Cur { d: bytes, p: 4 }; // max_stack and max_locals
                let len = attr.u4()? as usize;
                let mut code = Cur { d: attr.take(len)?, p: 0 };
                while code.p < len {
                    let op = code.u1()?;
                    match op {
                        0x12 | 0x13 => {
                            let index = if op == 0x12 { u16::from(code.u1()?) } else { code.u2()? };
                            if let Ok(owner) = self.class_name(index) {
                                visit(owner);
                            }
                        }
                        0xb2..=0xb9 => {
                            let index = code.u2()?;
                            let mut member = if op <= 0xb5 { self.constant(index, 9)? } else { self.constant(index, 10).or_else(|_| self.constant(index, 11))? };
                            let owner = self.class_name(member.u2()?)?;
                            if op == 0xb6 && owner == this && self.super_class != 0 {
                                visit(self.class_name(self.super_class)?);
                            } else {
                                visit(owner);
                            }
                            if op == 0xb9 {
                                code.take(2)?;
                            }
                        }
                        _ => code.skip_operands(op)?,
                    }
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// Passes over an annotation's element-value pairs, or with `meta` reads them as those of
    /// `@kotlin.Metadata`.
    fn annotation_values(&self, c: &mut Cur<'a>, mut meta: Option<&mut Meta<'a>>) -> Res<()> {
        for _ in 0..c.u2()? {
            let name = c.u2()?;
            let Some(m) = meta.as_deref_mut() else {
                self.skip_value(c, 0)?;
                continue;
            };
            match self.utf8(name)? {
                b"k" if c.d.get(c.p) == Some(&b'I') => {
                    c.p += 1;
                    m.kind = self.int(c.u2()?)?;
                }
                which @ (b"d1" | b"d2") if c.d.get(c.p) == Some(&b'[') => {
                    c.p += 1;
                    let list = if which == b"d1" { &mut m.d1 } else { &mut m.d2 };
                    for _ in 0..c.u2()? {
                        if c.u1()? != b's' {
                            return Err("class file: kotlin.Metadata data is not strings");
                        }
                        list.push(self.utf8(c.u2()?)?);
                    }
                }
                _ => self.skip_value(c, 0)?,
            }
        }
        Ok(())
    }

    /// Passes over one `element_value`.
    fn skip_value(&self, c: &mut Cur<'a>, depth: u32) -> Res<()> {
        if depth > 32 {
            return Err("class file: annotation nested too deep");
        }
        match c.u1()? {
            b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' | b's' | b'c' => c.take(2).map(|_| ()),
            b'e' => c.take(4).map(|_| ()),
            b'@' => {
                c.take(2)?;
                for _ in 0..c.u2()? {
                    c.take(2)?;
                    self.skip_value(c, depth + 1)?;
                }
                Ok(())
            }
            b'[' => {
                for _ in 0..c.u2()? {
                    self.skip_value(c, depth + 1)?;
                }
                Ok(())
            }
            _ => Err("class file: unknown annotation value"),
        }
    }

    /// The annotations that start at `c` (a count, then each): what they say about nullability,
    /// and whether one is `@Deprecated`.
    fn annotations(&self, c: &mut Cur<'a>, null: &mut Option<Null>, exact: &mut bool, deprecated: &mut bool) -> Res<()> {
        for _ in 0..c.u2()? {
            let ty = self.utf8(c.u2()?)?;
            if ty == b"Ljava/lang/Deprecated;" {
                *deprecated = true;
            } else if null.is_none() {
                *null = nullness(ty);
                // (The count of the annotation's arguments is what comes next.)
                *exact = null.is_some() && null_exact(ty, c.d.get(c.p..c.p + 2) == Some(&[0, 0]));
            }
            self.annotation_values(c, None)?;
        }
        Ok(())
    }

    /// The attributes of the class itself.
    pub(crate) fn class_attrs(&self) -> Res<ClassAttrs<'a>> {
        let mut out = ClassAttrs::default();
        let mut c = Cur { d: self.data, p: self.attributes };
        c.attributes(|name, body| {
            let mut b = Cur { d: body, p: 0 };
            match self.utf8(name)? {
                b"Signature" => out.signature = Some(self.utf8(b.u2()?)?),
                b"Deprecated" => out.deprecated = true,
                b"PermittedSubclasses" => out.sealed = true,
                b"InnerClasses" => {
                    for _ in 0..b.u2()? {
                        let (inner, outer, simple, access) = (b.u2()?, b.u2()?, b.u2()?, b.u2()?);
                        out.inner.push(Inner {
                            name: self.class_name(inner)?,
                            outer: if outer == 0 { None } else { Some(self.class_name(outer)?) },
                            simple: if simple == 0 { None } else { Some(self.utf8(simple)?) },
                            access,
                        });
                    }
                }
                b"RuntimeVisibleAnnotations" => {
                    for _ in 0..b.u2()? {
                        let ty = self.utf8(b.u2()?)?;
                        if ty == b"Lkotlin/Metadata;" {
                            let mut meta = Meta { kind: 1, d1: Vec::new(), d2: Vec::new() };
                            self.annotation_values(&mut b, Some(&mut meta))?;
                            out.meta = Some(meta);
                        } else {
                            out.deprecated |= ty == b"Ljava/lang/Deprecated;";
                            self.annotation_values(&mut b, None)?;
                        }
                    }
                }
                _ => {}
            }
            Ok(())
        })?;
        Ok(out)
    }

    /// The fields (`methods` false) or methods as `(access, name, descriptor, attributes)`.
    fn members(&self, methods: bool, mut f: impl FnMut(u16, &'a [u8], &'a [u8], MemberAttrs<'a>) -> Res<()>) -> Res<()> {
        let mut c = Cur { d: self.data, p: self.members };
        for pass in 0..2 {
            for _ in 0..c.u2()? {
                let (access, name, desc) = (c.u2()?, c.u2()?, c.u2()?);
                if (pass == 1) != methods {
                    c.attributes(|_, _| Ok(()))?;
                    continue;
                }
                let mut a = MemberAttrs::default();
                c.attributes(|name, body| {
                    let mut b = Cur { d: body, p: 0 };
                    match self.utf8(name)? {
                        b"Signature" => a.signature = Some(self.utf8(b.u2()?)?),
                        b"Deprecated" => a.deprecated = true,
                        b"ConstantValue" => a.constant = true,
                        b"RuntimeVisibleAnnotations" | b"RuntimeInvisibleAnnotations" => {
                            self.annotations(&mut b, &mut a.null, &mut a.null_exact, &mut a.deprecated)?
                        }
                        b"RuntimeVisibleParameterAnnotations" => a.param_annotations[0] = Some(body),
                        b"RuntimeInvisibleParameterAnnotations" => a.param_annotations[1] = Some(body),
                        b"MethodParameters" => a.method_parameters = Some(body),
                        b"RuntimeVisibleTypeAnnotations" => a.type_annotations[0] = Some(body),
                        b"RuntimeInvisibleTypeAnnotations" => a.type_annotations[1] = Some(body),
                        _ => {}
                    }
                    Ok(())
                })?;
                f(access, self.utf8(name)?, self.utf8(desc)?, a)?;
            }
        }
        Ok(())
    }

    /// What type annotations (`@Nullable String` where `Nullable` is `TYPE_USE`, as JSpecify's)
    /// say: `on` is given the target (0x13 a field's type, 0x14 a method's result, 0x16 a
    /// parameter's type, with its index) and the nullability, for annotations on the type itself
    /// (not on a type argument or an array's element).
    fn type_annotations(&self, body: &'a [u8], mut on: impl FnMut(u8, usize, Null, bool)) -> Res<()> {
        let mut c = Cur { d: body, p: 0 };
        for _ in 0..c.u2()? {
            let target = c.u1()?;
            let mut index = 0;
            match target {
                0x00 | 0x01 => drop(c.u1()?),
                0x10 | 0x17 => drop(c.u2()?),
                0x11 | 0x12 => drop(c.u2()?),
                0x13..=0x15 => {}
                0x16 => index = c.u1()? as usize,
                _ => return Err("class file: unknown type annotation target"),
            }
            // The path into the type: empty for the type itself; steps of kind 1 go into a
            // nested class type (`Outer.@A Inner`), which is still the type as a whole here.
            let mut whole = true;
            for _ in 0..c.u1()? {
                whole &= c.u1()? == 1;
                c.u1()?;
            }
            let ty = self.utf8(c.u2()?)?;
            let plain = c.d.get(c.p..c.p + 2) == Some(&[0, 0]);
            self.annotation_values(&mut c, None)?;
            if let (true, Some(null)) = (whole, nullness(ty)) {
                on(target, index, null, null_exact(ty, plain));
            }
        }
        Ok(())
    }

    /// The methods with the `Deprecated` attribute, as name, descriptor and whether they are
    /// Kotlin's `@Deprecated` at level `HIDDEN`. The Kotlin compiler puts the attribute on what
    /// is `@Deprecated` (on a deprecated property's accessors).
    pub(crate) fn deprecated_methods(&self) -> Res<Vec<(&'a [u8], &'a [u8], bool)>> {
        let mut out = Vec::new();
        let mut c = Cur { d: self.data, p: self.members };
        for pass in 0..2 {
            for _ in 0..c.u2()? {
                let (_, name, desc) = (c.u2()?, c.u2()?, c.u2()?);
                let (mut deprecated, mut annotations) = (false, None);
                c.attributes(|attribute, body| {
                    if pass == 1 {
                        match self.utf8(attribute)? {
                            b"Deprecated" => deprecated = true,
                            b"RuntimeVisibleAnnotations" => annotations = Some(body),
                            _ => {}
                        }
                    }
                    Ok(())
                })?;
                if deprecated {
                    let hidden = annotations.map_or(Ok(false), |body| self.hidden(body))?;
                    out.push((self.utf8(name)?, self.utf8(desc)?, hidden));
                }
            }
        }
        Ok(out)
    }

    /// Whether the annotations in `body` have `@kotlin.Deprecated(level = DeprecationLevel.HIDDEN)`.
    fn hidden(&self, body: &'a [u8]) -> Res<bool> {
        let mut c = Cur { d: body, p: 0 };
        for _ in 0..c.u2()? {
            let kotlin = self.utf8(c.u2()?)? == b"Lkotlin/Deprecated;";
            for _ in 0..c.u2()? {
                let name = c.u2()?;
                if kotlin && self.utf8(name)? == b"level" && c.d.get(c.p) == Some(&b'e') {
                    c.take(3)?;
                    return Ok(self.utf8(c.u2()?)? == b"HIDDEN");
                }
                self.skip_value(&mut c, 0)?;
            }
        }
        Ok(false)
    }

    /// Every field and method as the file has it, for checking against `javap`.
    pub(crate) fn raw_members(&self) -> Res<Vec<RawMember>> {
        let mut out = Vec::new();
        for method in [false, true] {
            self.members(method, |access, name, desc, _| {
                let kept = access & ACC_SYNTHETIC == 0 && !(method && (access & ACC_BRIDGE != 0 || name == b"<clinit>"));
                out.push(RawMember { name: mutf8(name).into(), descriptor: mutf8(desc).into(), access, method, kept });
                Ok(())
            })?;
        }
        Ok(out)
    }

    /// The class as Kotlin sees a Java class. `exists` says whether a class is on the classpath
    /// (see `JavaNames`).
    pub(crate) fn java_class(&self, attrs: &ClassAttrs<'a>, exists: &dyn Fn(&[u8]) -> bool) -> Res<Class> {
        let names = JavaNames { inner: &attrs.inner, exists };
        let internal = self.name()?;
        let mut fq = String::new();
        names.dotted(internal, &mut fq);
        // A nested class's own flags are in its `InnerClasses` entry (`protected`, `static`).
        let own = attrs.inner.iter().find(|e| e.name == internal);
        let access = own.map_or(self.access, |e| e.access | (self.access & (ACC_INTERFACE | ACC_ABSTRACT | ACC_ANNOTATION | ACC_ENUM)));
        let is_interface = access & ACC_INTERFACE != 0;
        let is_enum = access & ACC_ENUM != 0;
        // A member class that is not static has an instance of its outer class.
        let is_inner = own.is_some_and(|e| e.outer.is_some() && e.access & ACC_STATIC == 0) && !is_interface;
        let kind = if access & ACC_ANNOTATION != 0 {
            ClassKind::AnnotationClass
        } else if is_interface {
            ClassKind::Interface
        } else if is_enum {
            ClassKind::EnumClass
        } else {
            ClassKind::Class
        };

        let from_signature = match attrs.signature {
            Some(s) => Sig::new(s, &names).class_sig().ok(),
            None => None,
        };
        let (type_params, mut supertypes) = match from_signature {
            Some(found) => found,
            None => {
                // No signature (or one that cannot be read): the erased supertypes.
                let mut supers = Vec::new();
                let mut c = Cur { d: self.data, p: self.interfaces };
                let plain = |name: &[u8]| Ty::Class {
                    fq: names.kotlin_fq(name).into(),
                    args: Vec::new(),
                    null: Null::Platform,
                    ext_fn: false,
                    suspend_fn: false,
                    flex_mut: false,
                };
                if self.super_class != 0 {
                    supers.push(plain(self.class_name(self.super_class)?));
                }
                for _ in 0..c.u2()? {
                    supers.push(plain(self.class_name(c.u2()?)?));
                }
                (Vec::new(), supers)
            }
        };
        // An interface's superclass is `Object` in the file; in Kotlin it has only its
        // superinterfaces, or `Any` when it has none.
        if is_interface && supertypes.len() > 1 {
            supertypes.remove(0);
        }
        for s in &mut supertypes {
            if let Ty::Class { null, flex_mut, .. } = s {
                *null = Null::NotNull;
                *flex_mut = false;
            }
        }
        let owner = Ty::Class {
            fq: fq.as_str().into(),
            args: type_params
                .iter()
                .map(|p| TyArg { variance: Variance::Inv, ty: Ty::Param { name: p.name.clone().into(), null: Null::NotNull } })
                .collect(),
            null: Null::NotNull,
            ext_fn: false,
            suspend_fn: false,
            flex_mut: false,
        };

        let mut members = Vec::new();
        let mut enum_entries = Vec::new();
        self.members(false, |access, name, desc, a| {
            if access & ACC_SYNTHETIC != 0 {
                return Ok(());
            }
            if access & ACC_ENUM != 0 {
                enum_entries.push(mutf8(name).into());
                return Ok(());
            }
            let mut ty = match a.signature.map(|s| Sig::new(s, &names).ty()) {
                Some(Ok(ty)) => ty,
                _ => Sig::new(desc, &names).ty()?,
            };
            let mut null = a.null;
            let mut exact = a.null_exact;
            for body in a.type_annotations.into_iter().flatten() {
                self.type_annotations(body, |target, _, n, x| {
                    if target == 0x13 && null.is_none() {
                        null = Some(n);
                        exact = x;
                    }
                })?;
            }
            apply_null(&mut ty, null);
            let mut flags = member_visibility(access);
            if null.is_some() && exact {
                flags |= cf::NULL_EXACT;
            }
            flags |= if access & ACC_FINAL != 0 { cf::FINAL } else { cf::VAR };
            if access & ACC_STATIC != 0 {
                flags |= cf::STATIC;
                if access & ACC_FINAL != 0 && a.constant {
                    flags |= cf::CONST;
                }
            }
            if a.deprecated {
                flags |= cf::DEPRECATED;
            }
            members.push(Callable {
                name: mutf8(name).into(),
                kind: CallableKind::JavaField,
                receiver: None,
                params: Vec::new(),
                ret: ty,
                type_params: Vec::new(),
                flags,
                param_flags: Vec::new(),
            });
            Ok(())
        })?;
        self.members(true, |access, name, desc, a| {
            if access & (ACC_SYNTHETIC | ACC_BRIDGE) != 0 || name == b"<clinit>" {
                return Ok(());
            }
            let is_ctor = name == b"<init>";
            let in_descriptor = count_params(desc);
            let (sig, parsed) = match a.signature.map(|s| (s, Sig::new(s, &names).method_sig())) {
                Some((s, Ok(parsed))) => (s, parsed),
                _ => (desc, Sig::new(desc, &names).method_sig()?),
            };
            let (type_params, mut sig_params, mut ret) = parsed;
            // `MethodParameters`: a name and flags for each parameter of the descriptor.
            let mut declared: Vec<(u16, u16)> = Vec::new();
            if let Some(body) = a.method_parameters {
                let mut c = Cur { d: body, p: 0 };
                for _ in 0..c.u1()? {
                    declared.push((c.u2()?, c.u2()?));
                }
            }
            // A constructor's descriptor may start with parameters the source does not have: the
            // outer instance of an inner class's, the name and ordinal of an enum's. A generic
            // signature leaves them out; otherwise they are dropped here. (Only a constructor's:
            // the parameter of an enum's `valueOf` is marked as implicit too, and is real.)
            if is_ctor && sig_params.len() == in_descriptor {
                let lead = if declared.len() == in_descriptor {
                    declared.iter().take_while(|(_, flags)| flags & (ACC_SYNTHETIC | ACC_MANDATED) != 0).count()
                } else if is_inner {
                    1
                } else if is_enum && desc.starts_with(b"(Ljava/lang/String;I") {
                    2
                } else {
                    0
                };
                sig_params.drain(..lead.min(in_descriptor));
            }
            let count = sig_params.len();
            let lead = in_descriptor.saturating_sub(count);
            let vararg = access & ACC_VARARGS != 0 && sig_params.last().is_some_and(|p| sig.get(p.at) == Some(&b'['));
            let mut params = Vec::with_capacity(count);
            for (i, p) in sig_params.into_iter().enumerate() {
                let name = match declared.get(if declared.len() == count { i } else { lead + i }) {
                    Some(&(name, _)) if name != 0 && (declared.len() == count || declared.len() == in_descriptor) => {
                        mutf8(self.utf8(name)?).into()
                    }
                    _ => format!("p{i}").into(),
                };
                let is_vararg = vararg && i + 1 == count;
                // A vararg parameter is its element type: read the type again without the `[`.
                let ty = if is_vararg { Sig::at(sig, p.at + 1, &names).ty()? } else { p.ty };
                params.push(Param { name, ty, has_default: false, vararg: is_vararg });
            }
            // Nullability of parameters: annotations on the parameter, one list per parameter.
            // Compilers disagree on whether the leading synthetic parameters have a list.
            for body in a.param_annotations.into_iter().flatten() {
                let mut c = Cur { d: body, p: 0 };
                let lists = c.u1()? as usize;
                for at in 0..lists {
                    let (mut null, mut exact, mut deprecated) = (None, false, false);
                    self.annotations(&mut c, &mut null, &mut exact, &mut deprecated)?;
                    let param = (at + count).checked_sub(lists).and_then(|i| params.get_mut(i));
                    if let Some(p) = param.filter(|p| !p.vararg) {
                        apply_null(&mut p.ty, null);
                    }
                }
            }
            let mut ret_null = a.null;
            let mut ret_exact = a.null_exact;
            for body in a.type_annotations.into_iter().flatten() {
                self.type_annotations(body, |target, index, n, x| match target {
                    0x14 => {
                        if ret_null.is_none() {
                            ret_null = Some(n);
                            ret_exact = x;
                        }
                    }
                    0x16 => {
                        if let Some(p) = params.get_mut(index).filter(|p| !p.vararg) {
                            apply_null(&mut p.ty, Some(n));
                        }
                    }
                    _ => {}
                })?;
            }
            if is_ctor {
                ret = owner.clone();
            } else {
                apply_null(&mut ret, ret_null);
            }
            let mut flags = member_visibility(access);
            flags |= if access & ACC_ABSTRACT != 0 {
                cf::ABSTRACT
            } else if is_ctor || access & (ACC_FINAL | ACC_STATIC | ACC_PRIVATE) != 0 {
                cf::FINAL
            } else {
                cf::OPEN
            };
            if access & ACC_STATIC != 0 {
                flags |= cf::STATIC;
            }
            if a.deprecated {
                flags |= cf::DEPRECATED;
            }
            if !is_ctor && ret_null.is_some() && ret_exact {
                flags |= cf::NULL_EXACT;
            }
            members.push(Callable {
                name: mutf8(name).into(),
                kind: if is_ctor { CallableKind::Ctor } else { CallableKind::Fun },
                receiver: None,
                params,
                ret,
                type_params,
                flags,
                param_flags: Vec::new(),
            });
            Ok(())
        })?;

        let mut flags = member_visibility(access);
        flags |= if attrs.sealed {
            kf::SEALED
        } else if access & ACC_ABSTRACT != 0 {
            kf::ABSTRACT
        } else if access & ACC_FINAL != 0 {
            kf::FINAL
        } else {
            kf::OPEN
        };
        if is_inner {
            flags |= kf::INNER;
        }
        if attrs.deprecated {
            flags |= kf::DEPRECATED;
        }
        let nested = attrs
            .inner
            .iter()
            .filter(|e| e.outer == Some(internal) && e.access & ACC_SYNTHETIC == 0)
            .filter_map(|e| e.simple.map(|s| mutf8(s).into()))
            .collect();
        Ok(Class {
            fq: fq.into(),
            kind,
            origin: Origin::Java,
            type_params,
            supertypes,
            members,
            nested,
            companion: None,
            enum_entries,
            flags,
        })
    }
}

/// `public`, `protected`, `private` or none (package-private) as a flag of ours; the values are
/// the same in `class_flags` and `callable_flags`.
fn member_visibility(access: u16) -> u32 {
    if access & ACC_PUBLIC != 0 {
        cf::PUBLIC
    } else if access & ACC_PROTECTED != 0 {
        cf::PROTECTED
    } else if access & ACC_PRIVATE != 0 {
        cf::PRIVATE
    } else {
        cf::PACKAGE_PRIVATE
    }
}

/// Gives a type from Java the nullability an annotation states. A primitive stays not-null.
fn apply_null(ty: &mut Ty, null: Option<Null>) {
    let Some(n) = null else { return };
    match ty {
        Ty::Class { null, .. } | Ty::Param { null, .. } if *null == Null::Platform => *null = n,
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------
// Annotations in full, for the checks that read them (`super::annotations`).

/// A field or method with what is annotated on it, as the file has it.
pub(crate) struct Annotated<'a> {
    pub access: u16,
    pub name: &'a [u8],
    pub desc: &'a [u8],
    pub method: bool,
    pub anns: Vec<Ann>,
    /// For a method: its parameters' annotations, one list per parameter of the descriptor.
    pub params: Vec<Vec<Ann>>,
    /// A field's `ConstantValue`.
    pub constant: Option<Const>,
    /// An annotation interface's element: its default.
    pub default: Option<AnnValue>,
}

/// `Lcom/x/Outer$Inner;` as `com.x.Outer.Inner`; an array or a primitive as Java writes it
/// (`int[]`, `void`).
pub(crate) fn descriptor_name(desc: &[u8]) -> String {
    let dims = desc.iter().take_while(|&&b| b == b'[').count();
    let base = &desc[dims..];
    let mut out = match base.first() {
        Some(b'L') => mutf8(base[1..].strip_suffix(b";").unwrap_or(&base[1..])).replace(['/', '$'], "."),
        Some(b'Z') => "boolean".to_string(),
        Some(b'B') => "byte".to_string(),
        Some(b'C') => "char".to_string(),
        Some(b'S') => "short".to_string(),
        Some(b'I') => "int".to_string(),
        Some(b'J') => "long".to_string(),
        Some(b'F') => "float".to_string(),
        Some(b'D') => "double".to_string(),
        Some(b'V') => "void".to_string(),
        _ => mutf8(base).into_owned(),
    };
    for _ in 0..dims {
        out.push_str("[]");
    }
    out
}

impl<'a> ClassFile<'a> {
    fn long(&self, index: u16) -> Res<i64> {
        let b = self.constant(index, 5)?.take(8)?;
        Ok(i64::from_be_bytes(b.try_into().unwrap()))
    }

    fn float(&self, index: u16) -> Res<f32> {
        Ok(f32::from_bits(self.constant(index, 4)?.u4()?))
    }

    fn double(&self, index: u16) -> Res<f64> {
        let b = self.constant(index, 6)?.take(8)?;
        Ok(f64::from_bits(u64::from_be_bytes(b.try_into().unwrap())))
    }

    /// One `element_value`.
    fn ann_value(&self, c: &mut Cur<'a>, source: AnnSource, depth: u32) -> Res<AnnValue> {
        if depth > 32 {
            return Err("class file: annotation nested too deep");
        }
        Ok(match c.u1()? {
            b'Z' => AnnValue::Bool(self.int(c.u2()?)? != 0),
            b'B' | b'S' | b'I' => AnnValue::Int(self.int(c.u2()?)? as i64),
            b'C' => AnnValue::Char(self.int(c.u2()?)? as u16),
            b'J' => AnnValue::Int(self.long(c.u2()?)?),
            b'F' => AnnValue::Float(self.float(c.u2()?)? as f64),
            b'D' => AnnValue::Float(self.double(c.u2()?)?),
            b's' => AnnValue::Str(mutf8(self.utf8(c.u2()?)?).into()),
            b'e' => {
                let ty = self.utf8(c.u2()?)?;
                AnnValue::Enum(descriptor_name(ty).into(), mutf8(self.utf8(c.u2()?)?).into())
            }
            b'c' => AnnValue::Class(descriptor_name(self.utf8(c.u2()?)?).into()),
            b'@' => AnnValue::Ann(Box::new(self.annotation(c, source, depth + 1)?)),
            b'[' => {
                let n = c.u2()?;
                let mut items = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    items.push(self.ann_value(c, source, depth + 1)?);
                }
                AnnValue::Array(items)
            }
            _ => return Err("class file: unknown annotation value"),
        })
    }

    /// One `annotation`: its type and its element-value pairs.
    fn annotation(&self, c: &mut Cur<'a>, source: AnnSource, depth: u32) -> Res<Ann> {
        let fq = descriptor_name(self.utf8(c.u2()?)?).into();
        let n = c.u2()?;
        let mut values = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let name = mutf8(self.utf8(c.u2()?)?).into();
            values.push((name, self.ann_value(c, source, depth)?));
        }
        Ok(Ann { fq, values, source })
    }

    /// The annotations that start at `c` (a count, then each), added to `out`. `@kotlin.Metadata`
    /// is passed over: it is the class's description, read elsewhere, and large.
    fn annotation_list(&self, c: &mut Cur<'a>, source: AnnSource, out: &mut Vec<Ann>) -> Res<()> {
        for _ in 0..c.u2()? {
            let mut peek = c.clone();
            if self.utf8(peek.u2()?)? == b"Lkotlin/Metadata;" {
                c.take(2)?;
                self.annotation_values(c, None)?;
                continue;
            }
            out.push(self.annotation(c, source, 0)?);
        }
        Ok(())
    }

    /// The annotations on the class itself, those the JVM keeps at run time first.
    pub(crate) fn class_annotations(&self) -> Res<Vec<Ann>> {
        let (mut visible, mut invisible) = (Vec::new(), Vec::new());
        let mut c = Cur { d: self.data, p: self.attributes };
        c.attributes(|name, body| {
            let mut b = Cur { d: body, p: 0 };
            match self.utf8(name)? {
                b"RuntimeVisibleAnnotations" => self.annotation_list(&mut b, AnnSource::Visible, &mut visible)?,
                b"RuntimeInvisibleAnnotations" => self.annotation_list(&mut b, AnnSource::Invisible, &mut invisible)?,
                _ => {}
            }
            Ok(())
        })?;
        visible.append(&mut invisible);
        Ok(visible)
    }

    /// The internal names of the superclass (none for `Object`) and of the interfaces.
    pub(crate) fn supers(&self) -> Res<(Option<&'a [u8]>, Vec<&'a [u8]>)> {
        let superclass = if self.super_class == 0 { None } else { Some(self.class_name(self.super_class)?) };
        let mut c = Cur { d: self.data, p: self.interfaces };
        let mut interfaces = Vec::new();
        for _ in 0..c.u2()? {
            interfaces.push(self.class_name(c.u2()?)?);
        }
        Ok((superclass, interfaces))
    }

    /// The raw names of every field and method in the file, without decoding any attributes.
    pub(crate) fn member_names(&self) -> Res<Vec<&'a [u8]>> {
        let mut out = Vec::new();
        let mut c = Cur { d: self.data, p: self.members };
        for _ in 0..2 {
            let n = c.u2()? as usize;
            out.reserve(n);
            for _ in 0..n {
                c.take(2)?;
                let name = self.utf8(c.u2()?)?;
                c.take(2)?;
                c.attributes(|_, _| Ok(()))?;
                out.push(name);
            }
        }
        Ok(out)
    }

    /// Every field, then every method, in the file's order, with its annotations.
    pub(crate) fn annotated_members(&self) -> Res<Vec<Annotated<'a>>> {
        let mut out = Vec::new();
        let mut c = Cur { d: self.data, p: self.members };
        for pass in 0..2 {
            for _ in 0..c.u2()? {
                let (access, name, desc) = (c.u2()?, self.utf8(c.u2()?)?, self.utf8(c.u2()?)?);
                let method = pass == 1;
                let count = if method { count_params(desc) } else { 0 };
                let (mut visible, mut invisible) = (Vec::new(), Vec::new());
                let mut params: Vec<Vec<Ann>> = vec![Vec::new(); count];
                let mut param_bodies: [Option<&'a [u8]>; 2] = [None, None];
                let (mut constant, mut default) = (None, None);
                c.attributes(|attribute, body| {
                    let mut b = Cur { d: body, p: 0 };
                    match self.utf8(attribute)? {
                        b"RuntimeVisibleAnnotations" => self.annotation_list(&mut b, AnnSource::Visible, &mut visible)?,
                        b"RuntimeInvisibleAnnotations" => self.annotation_list(&mut b, AnnSource::Invisible, &mut invisible)?,
                        b"RuntimeVisibleParameterAnnotations" => param_bodies[0] = Some(body),
                        b"RuntimeInvisibleParameterAnnotations" => param_bodies[1] = Some(body),
                        b"AnnotationDefault" => default = Some(self.ann_value(&mut b, AnnSource::Visible, 0)?),
                        b"ConstantValue" if !method => {
                            let index = b.u2()?;
                            let at = *self.pool.get(index as usize).ok_or("class file: constant index out of range")? as usize;
                            constant = Some(match self.data.get(at) {
                                Some(3) => Const::Int(self.int(index)? as i64),
                                Some(4) => Const::Float(self.float(index)? as f64),
                                Some(5) => Const::Int(self.long(index)?),
                                Some(6) => Const::Float(self.double(index)?),
                                Some(8) => Const::Str(mutf8(self.utf8(self.constant(index, 8)?.u2()?)?).into()),
                                _ => return Err("class file: constant of the wrong kind"),
                            });
                        }
                        _ => {}
                    }
                    Ok(())
                })?;
                // One list per parameter; compilers disagree on whether a constructor's leading
                // synthetic parameters have one, so the lists are counted from the last.
                for (body, source) in param_bodies.into_iter().zip([AnnSource::Visible, AnnSource::Invisible]) {
                    let Some(body) = body else { continue };
                    let mut b = Cur { d: body, p: 0 };
                    let lists = b.u1()? as usize;
                    for at in 0..lists {
                        let mut list = Vec::new();
                        self.annotation_list(&mut b, source, &mut list)?;
                        if let Some(p) = (at + count).checked_sub(lists).and_then(|i| params.get_mut(i)) {
                            p.append(&mut list);
                        }
                    }
                }
                visible.append(&mut invisible);
                out.push(Annotated { access, name, desc, method, anns: visible, params, constant, default });
            }
        }
        Ok(out)
    }

    /// Which of `annotated_members` each member `java_class` gives is, in its order: the same
    /// fields and methods are left out here as there.
    pub(crate) fn java_member_order(members: &[Annotated<'a>]) -> Vec<usize> {
        let mut order = Vec::new();
        for (i, m) in members.iter().enumerate() {
            let kept = if m.method {
                m.access & (ACC_SYNTHETIC | ACC_BRIDGE) == 0 && m.name != b"<clinit>"
            } else {
                m.access & (ACC_SYNTHETIC | ACC_ENUM) == 0
            };
            if kept {
                order.push(i);
            }
        }
        order
    }
}

/// What a class of a lint check jar says about lint issues: the ids `Issue.create` is called
/// with, and every string constant that could be an issue id.
#[derive(Default)]
pub(crate) struct LintClassIds {
    pub issues: Vec<String>,
    pub names: Vec<String>,
}

/// Whether `s` has the shape of a lint issue id: a letter, then letters, digits and `_`.
fn id_shaped(s: &[u8]) -> bool {
    (2..=80).contains(&s.len()) && s[0].is_ascii_alphabetic() && s.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_')
}

/// The length of the instruction at `pc` (`None` past the end or for a malformed switch).
fn insn_len(code: &[u8], pc: usize) -> Option<usize> {
    let op = *code.get(pc)?;
    Some(match op {
        0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 2,
        0x11 | 0x13 | 0x14 | 0x84 | 0x99..=0xa8 | 0xb2..=0xb8 | 0xbb | 0xbd | 0xc0 | 0xc1 | 0xc6 | 0xc7 => 3,
        0xc5 => 4,
        0xb9 | 0xba | 0xc8 | 0xc9 => 5,
        0xc4 => {
            if *code.get(pc + 1)? == 0x84 {
                6
            } else {
                4
            }
        }
        0xaa | 0xab => {
            let base = (pc + 4) & !3;
            let word = |at: usize| -> Option<i32> { code.get(at..at + 4).map(|b| i32::from_be_bytes([b[0], b[1], b[2], b[3]])) };
            if op == 0xaa {
                let (low, high) = (word(base + 4)?, word(base + 8)?);
                let n = usize::try_from(high.checked_sub(low)?).ok()? + 1;
                base + 12 + n * 4 - pc
            } else {
                let n = usize::try_from(word(base + 4)?).ok()?;
                base + 8 + n * 8 - pc
            }
        }
        _ => 1,
    })
}

const ISSUE_CLASS: &[u8] = b"com/android/tools/lint/detector/api/Issue";
const ISSUE_COMPANION: &[u8] = b"com/android/tools/lint/detector/api/Issue$Companion";

impl<'a> ClassFile<'a> {
    /// The text of the `CONSTANT_String` at `index`.
    fn string_at(&self, index: u16) -> Option<&'a [u8]> {
        self.utf8(self.constant(index, 8).ok()?.u2().ok()?).ok()
    }

    /// The owner and name of the field or method reference at `index`.
    fn member_ref(&self, index: u16) -> Option<(&'a [u8], &'a [u8])> {
        let at = *self.pool.get(index as usize)? as usize;
        if at == 0 || !matches!(self.data[at], 9..=11) {
            return None;
        }
        let mut c = Cur { d: self.data, p: at + 1 };
        let owner = self.class_name(c.u2().ok()?).ok()?;
        let mut nt = self.constant(c.u2().ok()?, 12).ok()?;
        Some((owner, self.utf8(nt.u2().ok()?).ok()?))
    }

    /// The issue ids this class creates lint issues with, read from its instructions: the string
    /// loaded right after `Issue.Companion` (Kotlin's `Issue.create(id = "…", …)`), or, in a
    /// method that calls `Issue.create`, a string loaded right before another one with a space in
    /// it (Java's `Issue.create("Id", "Brief description", …)`); and every string constant that
    /// could be an id.
    pub(crate) fn lint_issue_ids(&self) -> LintClassIds {
        let mut out = LintClassIds::default();
        for i in 1..self.pool.len() {
            let at = self.pool[i] as usize;
            if at != 0 && self.data[at] == 8 {
                // A `makeConcatWithConstants` recipe (`"UnsafeOptInUsage\u0001"`) gives the stem
                // of an id built at run time (see `RUNTIME_ISSUE_IDS`).
                let s = self.string_at(i as u16).map(|s| s.strip_suffix(b"\x01").filter(|p| !p.contains(&1)).unwrap_or(s));
                if let Some(s) = s.filter(|s| id_shaped(s)) {
                    out.names.push(String::from_utf8_lossy(s).into_owned());
                }
            }
        }
        let mut c = Cur { d: self.data, p: self.members };
        let mut codes: Vec<&'a [u8]> = Vec::new();
        let read = (|| -> Res<()> {
            for pass in 0..2 {
                for _ in 0..c.u2()? {
                    c.take(6)?;
                    c.attributes(|name, body| {
                        if pass == 1 && self.utf8(name)? == b"Code" && body.len() >= 8 {
                            let len = u32::from_be_bytes([body[4], body[5], body[6], body[7]]) as usize;
                            if let Some(code) = body.get(8..8 + len) {
                                codes.push(code);
                            }
                        }
                        Ok(())
                    })?;
                }
            }
            Ok(())
        })();
        if read.is_err() {
            return out;
        }
        let ldc = |code: &[u8], pc: usize| -> Option<&'a [u8]> {
            match code[pc] {
                0x12 => self.string_at(*code.get(pc + 1)? as u16),
                0x13 => self.string_at(u16::from_be_bytes([*code.get(pc + 1)?, *code.get(pc + 2)?])),
                _ => None,
            }
        };
        let push = |out: &mut LintClassIds, s: &[u8]| {
            let s = String::from_utf8_lossy(s).into_owned();
            if !out.issues.contains(&s) {
                out.issues.push(s);
            }
        };
        for code in codes {
            let mut pcs = Vec::new();
            let mut pc = 0;
            while pc < code.len() {
                pcs.push(pc);
                match insn_len(code, pc) {
                    Some(n) => pc += n,
                    None => break,
                }
            }
            let reference = |pc: usize| code.get(pc + 1..pc + 3).and_then(|b| self.member_ref(u16::from_be_bytes([b[0], b[1]])));
            let creates = pcs
                .iter()
                .any(|&pc| matches!(code[pc], 0xb6 | 0xb8) && reference(pc).is_some_and(|(o, n)| (o == ISSUE_CLASS || o == ISSUE_COMPANION) && n.starts_with(b"create")));
            // The local variables `Issue.Companion` is kept in: newer Kotlin compilers put named
            // arguments in locals first, then load them in order (`aload_0; ldc "Id"; aload_1; …`).
            let mut companion_slots: Vec<u16> = Vec::new();
            let slot_of = |pc: usize, base: u8, short: std::ops::RangeInclusive<u8>| -> Option<u16> {
                let op = code[pc];
                if op == base {
                    code.get(pc + 1).map(|&s| s as u16)
                } else if short.contains(&op) {
                    Some((op - short.start()) as u16)
                } else {
                    None
                }
            };
            for (k, &pc) in pcs.iter().enumerate() {
                let next = pcs.get(k + 1).copied();
                let is_companion = code[pc] == 0xb2 && reference(pc).is_some_and(|(o, n)| o == ISSUE_CLASS && n == b"Companion");
                if is_companion {
                    if let Some(slot) = next.and_then(|n| slot_of(n, 0x3a, 0x4b..=0x4e)) {
                        companion_slots.push(slot);
                    }
                }
                let loads_companion = is_companion || slot_of(pc, 0x19, 0x2a..=0x2d).is_some_and(|s| companion_slots.contains(&s));
                if loads_companion {
                    if let Some(s) = next.and_then(|n| ldc(code, n)).filter(|s| id_shaped(s)) {
                        push(&mut out, s);
                    }
                } else if creates {
                    if let (Some(id), Some(brief)) = (ldc(code, pc).filter(|s| id_shaped(s)), next.and_then(|n| ldc(code, n))) {
                        if brief.contains(&b' ') {
                            push(&mut out, id);
                        }
                    }
                }
            }
        }
        out
    }
}
