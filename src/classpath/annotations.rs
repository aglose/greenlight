//! Annotations on library declarations, for the checks that are driven by them.
//!
//! `Class` says what a library class is to Kotlin. A lint check asks more: which annotations a
//! class, a method, a field or a parameter carries, with their values (`@CheckResult`,
//! `@IntRange(from = 0)`, `@RestrictTo(LIBRARY_GROUP)`), which JVM method a declaration is (the
//! API database is keyed by name and descriptor), and what a constant's value is. There are two
//! sources:
//!
//! - the class file: `RuntimeVisibleAnnotations` and `RuntimeInvisibleAnnotations` on the class,
//!   its fields and methods, and the two `…ParameterAnnotations`. androidx's annotations have
//!   class retention, so they are in the invisible ones;
//! - external annotations: `annotations.zip`, one `annotations.xml` per package, as the Android
//!   SDK ships beside `android.jar` (`data/annotations.zip`) and an aar carries inside. They
//!   hold what the class files cannot: `@IntDef` and `@StringDef` have source retention, and
//!   `android.jar` is compiled from stubs without androidx's annotations.
//!
//! `ClassAnns` is both, for one class, laid out along `Class::members` so that a member the
//! resolver found is looked up by its place. For a class Kotlin compiled the JVM method of each
//! member is the one its metadata states (`kotlin_jvm::jvm_method`); where that cannot be said
//! the member has no entry, which a check must read as unknown.
//!
//! Not read: type annotations (`RuntimeInvisibleTypeAnnotations`) and the annotations of a
//! Kotlin property itself, which the compiler puts on a synthetic `name$annotations` method (a
//! property's entry is its getter).

use super::classfile::{descriptor_name, mutf8, Annotated, ClassFile};
use super::kotlin_metadata::{self, JvmSig};
use super::zip::{Store, Zip, ZipScratch};
use super::{kotlin_jvm, ByName, Callable, CallableKind, Jars, Res};
use crate::sem::fx::FxMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Where an annotation was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnSource {
    /// `RuntimeVisibleAnnotations`: runtime retention.
    Visible,
    /// `RuntimeInvisibleAnnotations`: class (binary) retention.
    Invisible,
    /// An `annotations.xml` of an `annotations.zip`.
    External,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AnnValue {
    Bool(bool),
    /// `byte`, `short`, `int` and `long`.
    Int(i64),
    Char(u16),
    /// `float` and `double`.
    Float(f64),
    Str(Box<str>),
    /// An enum constant: its class (`androidx.annotation.RestrictTo.Scope`) and its name.
    Enum(Box<str>, Box<str>),
    /// A class literal, as Java writes the type (`java.lang.String`, `int[]`).
    Class(Box<str>),
    Ann(Box<Ann>),
    Array(Vec<AnnValue>),
    /// In an external annotation: a constant by name (`android.view.View.VISIBLE`), as the file
    /// has it. Its value is the field's (`MemberAnns::constant`).
    Ref(Box<str>),
    /// In an external annotation: an expression that is none of the above, as written.
    Expr(Box<str>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ann {
    /// The annotation's class, nested classes with dots: `androidx.annotation.IntRange`.
    pub fq: Box<str>,
    /// The values the use states, in its order. An element left out has the default
    /// (`ClassAnns::defaults` of the annotation's own class).
    pub values: Vec<(Box<str>, AnnValue)>,
    pub source: AnnSource,
}

impl Ann {
    pub fn value(&self, name: &str) -> Option<&AnnValue> {
        self.values.iter().find(|(n, _)| &**n == name).map(|(_, v)| v)
    }
}

/// A field's constant value.
#[derive(Debug, Clone, PartialEq)]
pub enum Const {
    /// `boolean` (0 or 1), `byte`, `char`, `short`, `int`, `long`: the descriptor says which.
    Int(i64),
    Float(f64),
    Str(Box<str>),
}

/// One field or method of a class file.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberAnns {
    /// The JVM name (`<init>` for a constructor, `getName` for a Kotlin property's getter).
    pub name: Box<str>,
    /// The JVM descriptor: `(Ljava/lang/String;I)V`, or a field's type.
    pub desc: Box<str>,
    /// The JVM access flags.
    pub access: u16,
    pub anns: Vec<Ann>,
    /// A method's parameters' annotations, one list per parameter of the descriptor (which may
    /// start with parameters the declaration does not have: an extension's receiver, an inner
    /// class's outer instance; and end with one: a suspend function's continuation).
    pub params: Vec<Vec<Ann>>,
    /// A constant field's value.
    pub constant: Option<Const>,
}

impl MemberAnns {
    pub fn is_method(&self) -> bool {
        self.desc.starts_with('(')
    }
}

/// What a class file and the external annotations say of one class.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassAnns {
    /// The class file's name: `android/view/View$OnClickListener`.
    pub internal: Box<str>,
    pub access: u16,
    /// The superclass and the interfaces, as internal names.
    pub super_class: Option<Box<str>>,
    pub interfaces: Vec<Box<str>>,
    pub anns: Vec<Ann>,
    /// One for each of `Class::members`, in their order: the field or method the member is.
    /// `None` where that cannot be said (then nothing is known of its annotations).
    pub members: Vec<Option<MemberAnns>>,
    /// For an annotation interface: its elements' defaults.
    pub defaults: Vec<(Box<str>, AnnValue)>,
}

/// A top-level Kotlin function or property: the class file it is in, and itself there.
#[derive(Debug, Clone, PartialEq)]
pub struct TopAnns {
    /// The file facade or multi-file part: `kotlin/collections/CollectionsKt___CollectionsKt`.
    pub facade: Box<str>,
    /// The annotations of that class file: those written on the source file (`@file:`).
    pub file: Vec<Ann>,
    pub member: MemberAnns,
}

const ACC_VARARGS: u16 = 0x0080;

/// A member of a class file as it is kept.
fn kept(m: &Annotated) -> MemberAnns {
    MemberAnns {
        name: mutf8(m.name).into(),
        desc: mutf8(m.desc).into(),
        access: m.access,
        anns: m.anns.clone(),
        params: m.params.clone(),
        constant: m.constant.clone(),
    }
}

/// The method among `raw` that a Kotlin member compiles to, by what its metadata says.
fn kotlin_member<'r, 'a>(raw: &'r [Annotated<'a>], member: &Callable, sig: Option<&JvmSig>) -> Option<&'r Annotated<'a>> {
    let (name, desc) = kotlin_jvm::jvm_method(member, sig?)?;
    let mut found = raw.iter().filter(|m| m.method && *mutf8(m.name) == *name && kotlin_jvm::normalized(&mutf8(m.desc)) == desc);
    let first = found.next()?;
    // Two methods whose descriptors differ only in `/` against `$`: not told apart here.
    found.next().is_none().then_some(first)
}

// ---------------------------------------------------------------------------------------------
// External annotations.

/// What an item of an `annotations.xml` is about.
#[derive(Debug, Clone, PartialEq)]
enum ExtTarget {
    Class,
    Field(Box<str>),
    /// A method by name (a constructor by its class's simple name) and its parameters' erased
    /// types as Java writes them, joined by commas: `java.lang.String,int...`.
    Method { name: Box<str>, params: Box<str>, ctor: bool },
}

#[derive(Debug, Clone, PartialEq)]
struct ExtItem {
    target: ExtTarget,
    /// The parameter the annotations are on, if not the method itself.
    param: Option<u32>,
    anns: Vec<Ann>,
}

/// The items of one `annotations.xml`, by the class each is about (with dots, nested too).
#[derive(Default)]
pub(crate) struct ExtPackage {
    classes: ByName<Vec<ExtItem>>,
}

#[cfg(test)]
impl ExtPackage {
    /// Every item as text, sorted: the class, what of it, the parameter, the annotations.
    pub(crate) fn debug_items(&self) -> Vec<(String, String, Option<u32>, Vec<String>)> {
        let mut out = Vec::new();
        for (class, items) in &self.classes {
            for item in items {
                let target = match &item.target {
                    ExtTarget::Class => "Class".to_string(),
                    ExtTarget::Field(name) => format!("Field({name})"),
                    ExtTarget::Method { name, params, ctor } => format!("Method({name}|{params}|{ctor})"),
                };
                let anns = item.anns.iter().map(|a| format!("{}({})", a.fq, a.values.iter().map(|(n, v)| format!("{n}={v:?}")).collect::<Vec<_>>().join(","))).collect();
                out.push((class.to_string(), target, item.param, anns));
            }
        }
        out.sort();
        out
    }
}

/// An `annotations.zip`: the archive, and its `annotations.xml` entries by directory.
pub(crate) struct ExtZip {
    zip: Zip,
    dirs: ByName<u32>,
}

impl ExtZip {
    fn new(zip: Zip) -> ExtZip {
        let mut dirs = ByName::default();
        for (at, name) in zip.entries() {
            if let Some(dir) = name.strip_suffix(b"/annotations.xml") {
                if let Ok(dir) = std::str::from_utf8(dir) {
                    dirs.insert(dir.into(), at);
                }
            }
        }
        ExtZip { zip, dirs }
    }

    fn open(path: &Path) -> Option<ExtZip> {
        let file = std::fs::File::open(path).ok()?;
        let len = file.metadata().ok()?.len();
        Some(ExtZip::new(Zip::open(Store::File(file, len)).ok()?))
    }
}

/// Where the external annotations of a classpath entry are, if it has any beside it: the SDK's
/// `data/annotations.zip` next to `android.jar`.
pub(crate) fn sdk_annotations_zip(entry: &Path) -> Option<PathBuf> {
    if entry.file_name()?.to_str()? != "android.jar" {
        return None;
    }
    Some(entry.parent()?.join("data").join("annotations.zip"))
}

/// Decodes the five predefined entities and numeric references of an attribute's value.
fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';') else { break };
        let name = &rest[1..end];
        let ch = match name {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => name
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The value of attribute `name` in the text of a start tag.
fn attr(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    loop {
        let at = rest.find(name)?;
        let before_ok = rest[..at].ends_with(|c: char| c.is_ascii_whitespace());
        let after = rest[at + name.len()..].trim_start();
        if before_ok && after.starts_with('=') {
            let v = after[1..].trim_start();
            let quote = v.chars().next().filter(|&q| q == '"' || q == '\'')?;
            let end = v[1..].find(quote)?;
            return Some(unescape(&v[1..1 + end]));
        }
        rest = &rest[at + name.len()..];
    }
}

/// `text` without its type arguments: `java.util.Map<K,V>[]` is `java.util.Map[]`.
fn erase_generics(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0u32;
    for c in text.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// What the `name` of an `<item>` says: the class, and what of it.
fn parse_item_name(name: &str) -> Option<(Box<str>, ExtTarget, Option<u32>)> {
    let name = name.trim();
    let Some((class, rest)) = name.split_once(' ') else {
        // A class alone.
        return (name.contains('.') && !name.contains('(')).then(|| (name.into(), ExtTarget::Class, None));
    };
    let rest = rest.trim();
    let Some(open) = rest.find('(') else {
        return (!rest.contains(' ')).then(|| (class.into(), ExtTarget::Field(rest.into()), None));
    };
    let close = rest.rfind(')')?;
    if close < open {
        return None;
    }
    // After the list: nothing, or the number of the parameter annotated.
    let tail = rest[close + 1..].trim();
    let param = if tail.is_empty() { None } else { Some(tail.parse::<u32>().ok()?) };
    // Before it: the result's type (which may have spaces in its type arguments), then the
    // name. A constructor has no type and its class's simple name.
    let head = erase_generics(&rest[..open]);
    let head = head.trim();
    let (ty, method) = match head.rsplit_once(' ') {
        Some((ty, m)) => (Some(ty.trim()), m),
        None => (None, head),
    };
    if method.is_empty() {
        return None;
    }
    let simple = class.rsplit('.').next().unwrap_or(class);
    let ctor = ty.is_none();
    if ctor && method != simple {
        return None;
    }
    let params: String = erase_generics(&rest[open + 1..close]).split(',').map(str::trim).collect::<Vec<_>>().join(",");
    Some((class.into(), ExtTarget::Method { name: method.into(), params: params.into(), ctor }, param))
}

/// A value of an external annotation, which is written as a Java expression.
fn parse_ext_value(text: &str) -> AnnValue {
    let t = text.trim();
    if let Some(inner) = t.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
        // The items, split at the commas outside strings.
        let mut items = Vec::new();
        let (mut start, mut in_str, mut escaped) = (0, false, false);
        for (i, c) in inner.char_indices() {
            match c {
                _ if escaped => escaped = false,
                '\\' if in_str => escaped = true,
                '"' => in_str = !in_str,
                ',' if !in_str => {
                    items.push(parse_ext_value(&inner[start..i]));
                    start = i + 1;
                }
                _ => {}
            }
        }
        if !inner[start..].trim().is_empty() {
            items.push(parse_ext_value(&inner[start..]));
        }
        return AnnValue::Array(items);
    }
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        let mut out = String::new();
        let mut chars = t[1..t.len() - 1].chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('b') => out.push('\u{8}'),
                Some('f') => out.push('\u{c}'),
                Some('0') => out.push('\0'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        Some(c) => out.push(c),
                        None => return AnnValue::Expr(t.into()),
                    }
                }
                Some(c) => out.push(c),
                None => return AnnValue::Expr(t.into()),
            }
        }
        return AnnValue::Str(out.into());
    }
    match t {
        "true" => return AnnValue::Bool(true),
        "false" => return AnnValue::Bool(false),
        _ => {}
    }
    let (neg, digits) = match t.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, t),
    };
    if digits.starts_with(|c: char| c.is_ascii_digit()) || (digits.starts_with('.') && digits.len() > 1) {
        let plain = digits.replace('_', "");
        let int = if let Some(hex) = plain.strip_prefix("0x").or_else(|| plain.strip_prefix("0X")) {
            u64::from_str_radix(hex.trim_end_matches(['l', 'L']), 16).ok().map(|v| v as i64)
        } else {
            plain.trim_end_matches(['l', 'L']).parse::<i64>().ok()
        };
        if let Some(v) = int {
            return AnnValue::Int(if neg { v.wrapping_neg() } else { v });
        }
        if let Ok(v) = plain.trim_end_matches(['f', 'F', 'd', 'D']).parse::<f64>() {
            return AnnValue::Float(if neg { -v } else { v });
        }
        return AnnValue::Expr(t.into());
    }
    let ident = |s: &str| !s.is_empty() && s.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') && !p.starts_with(|c: char| c.is_ascii_digit()));
    if ident(t) {
        return AnnValue::Ref(t.into());
    }
    AnnValue::Expr(t.into())
}

/// Reads an `annotations.xml`. What does not read as an item is left out.
pub(crate) fn parse_external(xml: &str, into: &mut ExtPackage) {
    // The tags, one after the other: `<item name=…>`, `<annotation name=…>` (maybe empty),
    // `<val name=… val=…/>`, and the end tags.
    let mut item: Option<(Box<str>, ExtTarget, Option<u32>, Vec<Ann>)> = None;
    let mut ann: Option<Ann> = None;
    let mut rest = xml;
    while let Some(open) = rest.find('<') {
        rest = &rest[open + 1..];
        if let Some(r) = rest.strip_prefix("!--") {
            rest = r.find("-->").map_or("", |e| &r[e + 3..]);
            continue;
        }
        // The end of the tag: the first `>` outside a quoted value.
        let mut quote = None;
        let mut end = None;
        for (i, c) in rest.char_indices() {
            match (quote, c) {
                (None, '"' | '\'') => quote = Some(c),
                (Some(q), c) if q == c => quote = None,
                (None, '>') => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        let empty = tag.ends_with('/');
        let word = tag.split(|c: char| c.is_ascii_whitespace() || c == '/').next().unwrap_or("");
        match word {
            "item" => {
                item = attr(tag, "name").and_then(|n| parse_item_name(&n)).map(|(c, t, p)| (c, t, p, Vec::new()));
            }
            "annotation" => {
                let Some(name) = attr(tag, "name") else { continue };
                let a = Ann { fq: name.into(), values: Vec::new(), source: AnnSource::External };
                match (empty, &mut item) {
                    (true, Some(it)) => it.3.push(a),
                    (true, None) => {}
                    (false, _) => ann = Some(a),
                }
            }
            "val" => {
                if let (Some(a), Some(v)) = (&mut ann, attr(tag, "val")) {
                    // An element without a name is `value`.
                    let name = attr(tag, "name").unwrap_or_else(|| "value".to_string());
                    a.values.push((name.into(), parse_ext_value(&v)));
                }
            }
            _ if tag.starts_with("/annotation") => {
                if let (Some(a), Some(it)) = (ann.take(), &mut item) {
                    it.3.push(a);
                }
            }
            _ if tag.starts_with("/item") => {
                if let Some((class, target, param, anns)) = item.take() {
                    if !anns.is_empty() {
                        into.classes.entry(class).or_default().push(ExtItem { target, param, anns });
                    }
                }
            }
            _ => {}
        }
    }
}

/// A method's parameters as an external annotation names them: erased types as Java writes
/// them, joined by commas, the last as `T...` for a varargs method.
fn java_params(desc: &str, varargs: bool) -> Option<String> {
    let b = desc.as_bytes();
    if b.first() != Some(&b'(') {
        return None;
    }
    let mut out: Vec<String> = Vec::new();
    let mut i = 1;
    while *b.get(i)? != b')' {
        let start = i;
        while *b.get(i)? == b'[' {
            i += 1;
        }
        if b[i] == b'L' {
            i += b[i..].iter().position(|&c| c == b';')?;
        }
        i += 1;
        out.push(descriptor_name(&b[start..i]));
    }
    if varargs {
        if let Some(last) = out.last_mut() {
            if let Some(element) = last.strip_suffix("[]") {
                *last = format!("{element}...");
            }
        }
    }
    Some(out.join(","))
}

/// Adds what the external annotations say of a class to what its file says.
fn merge_external(anns: &mut ClassAnns, items: &[ExtItem], simple: &str) {
    for item in items {
        let found: Vec<usize> = match &item.target {
            ExtTarget::Class => {
                anns.anns.extend(item.anns.iter().cloned());
                continue;
            }
            ExtTarget::Field(name) => {
                let is = |m: &MemberAnns| !m.is_method() && m.name == *name;
                anns.members.iter().enumerate().filter(|(_, m)| m.as_ref().is_some_and(is)).map(|(i, _)| i).collect()
            }
            ExtTarget::Method { name, params, ctor } => {
                let is = |m: &MemberAnns| {
                    let named = if *ctor { &*m.name == "<init>" && &**name == simple } else { m.name == *name };
                    named && m.is_method() && java_params(&m.desc, m.access & ACC_VARARGS != 0).as_deref() == Some(&**params)
                };
                anns.members.iter().enumerate().filter(|(_, m)| m.as_ref().is_some_and(is)).map(|(i, _)| i).collect()
            }
        };
        // One member, or the item is about something not told apart (or not there).
        let [at] = found[..] else { continue };
        let Some(member) = anns.members[at].as_mut() else { continue };
        match item.param {
            None => member.anns.extend(item.anns.iter().cloned()),
            // The item's parameters are the descriptor's, or it would not have matched (so an
            // inner class's constructor, whose descriptor starts with the outer instance, has
            // no external annotations here).
            Some(p) => {
                if let Some(list) = member.params.get_mut(p as usize) {
                    list.extend(item.anns.iter().cloned());
                }
            }
        }
    }
}

impl Jars {
    /// The `annotations.zip` files of the classpath, opened on the first call: the SDK's beside
    /// each `android.jar`, and the one inside each aar.
    fn external_zips(&self) -> &[ExtZip] {
        self.external.get_or_init(|| {
            let mut out = Vec::new();
            for a in &self.main.archives {
                if let Some(z) = sdk_annotations_zip(&a.path).and_then(|p| ExtZip::open(&p)) {
                    out.push(z);
                }
            }
            for (_, zip, _) in &self.aars {
                let Some(at) = zip.entries().find(|(_, name)| *name == b"annotations.zip").map(|(at, _)| at) else { continue };
                let mut inflated = 0;
                if let Some(z) = zip.read(at, &mut inflated).ok().and_then(|bytes| Zip::open(Store::Mem(bytes)).ok()) {
                    out.push(ExtZip::new(z));
                }
            }
            out
        })
    }

    /// The external annotations of the classes in the directory `dir` (`android/view`), read
    /// from every `annotations.zip` on the first call for it.
    fn external_package(&self, dir: &str) -> Arc<ExtPackage> {
        if let Some(known) = self.external_pkgs.read().unwrap_or_else(|e| e.into_inner()).get(dir) {
            return known.clone();
        }
        let mut pkg = ExtPackage::default();
        for z in self.external_zips() {
            let Some(&at) = z.dirs.get(dir) else { continue };
            let mut inflated = 0;
            if let Ok(bytes) = z.zip.read(at, &mut inflated) {
                parse_external(&String::from_utf8_lossy(&bytes), &mut pkg);
            }
        }
        self.external_pkgs.write().unwrap_or_else(|e| e.into_inner()).entry(dir.into()).or_insert(Arc::new(pkg)).clone()
    }

    /// The bytes of the class file of the class `fq` (as `load_class` finds it).
    pub(crate) fn class_bytes(&self, fq: &str) -> Option<Vec<u8>> {
        let mut name = super::slashed(fq);
        loop {
            if let Some((archive, at)) = self.find(&name) {
                return self.read(archive, at).ok();
            }
            let last = name.iter().rposition(|&b| b == b'/')?;
            name[last] = b'$';
        }
    }

    fn decode_class_anns(&self, bytes: &[u8]) -> Res<Option<ClassAnns>> {
        let file = ClassFile::parse(bytes)?;
        let attrs = file.class_attrs()?;
        let raw = file.annotated_members()?;
        let members: Vec<Option<MemberAnns>> = match &attrs.meta {
            Some(meta) if meta.kind == 1 => {
                let d = kotlin_metadata::decode_class(&meta.d1, &meta.d2, &|fq| self.class(fq), true)?;
                d.class.members.iter().zip(&d.jvm).map(|(m, sig)| kotlin_member(&raw, m, sig.as_ref()).map(kept)).collect()
            }
            // A facade or a synthetic class: not a class anyone names.
            Some(_) => return Ok(None),
            None => {
                let class = file.java_class(&attrs, &|name| self.find(name).is_some())?;
                let order = ClassFile::java_member_order(&raw);
                // The two walks of the file must agree, member for member.
                let same = order.len() == class.members.len()
                    && order.iter().zip(&class.members).all(|(&i, m)| *mutf8(raw[i].name) == *m.name && raw[i].method == (m.kind != CallableKind::JavaField));
                if !same {
                    return Err("class file: members out of step");
                }
                order.iter().map(|&i| Some(kept(&raw[i]))).collect()
            }
        };
        let (super_class, interfaces) = file.supers()?;
        let internal: Box<str> = mutf8(file.name()?).into();
        let mut anns = ClassAnns {
            access: file.access,
            super_class: super_class.map(|s| mutf8(s).into()),
            interfaces: interfaces.into_iter().map(|s| mutf8(s).into()).collect(),
            anns: file.class_annotations()?,
            members,
            defaults: raw.iter().filter_map(|m| Some((mutf8(m.name).into(), m.default.clone()?))).collect(),
            internal,
        };
        // The external annotations of its package, under the class's name with dots.
        let dir = anns.internal.rsplit_once('/').map_or("", |(d, _)| d);
        let ext = self.external_package(dir);
        let dotted = anns.internal.replace(['/', '$'], ".");
        if let Some(items) = ext.classes.get(&*dotted) {
            let simple = dotted.rsplit('.').next().unwrap_or(&dotted).to_string();
            merge_external(&mut anns, items, &simple);
        }
        Ok(Some(anns))
    }

    /// The annotations of the class `fq` (named as for `class`) and of its members, with the
    /// JVM field or method each member is. `None` where `class` gives none, and for a class
    /// whose file does not read.
    pub fn class_anns(&self, fq: &str) -> Option<Arc<ClassAnns>> {
        let shard = &self.class_anns[(super::hash(fq.as_bytes()) >> 58) as usize % super::MEMO_SHARDS];
        if let Some(known) = shard.read().unwrap_or_else(|e| e.into_inner()).get(fq) {
            return known.clone();
        }
        let start = std::time::Instant::now();
        let found = self.class_bytes(fq).and_then(|bytes| match self.decode_class_anns(&bytes) {
            Ok(found) => found.map(Arc::new),
            Err(_) => {
                self.stat_failures.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                None
            }
        });
        self.stat_nanos.fetch_add(start.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        shard.write().unwrap_or_else(|e| e.into_inner()).entry(fq.into()).or_insert(found).clone()
    }

    /// For each of `callables(package, name)`, in their order: the class file it is in and the
    /// method it is there, with its annotations. `None` for one whose method cannot be said
    /// (a property without a getter, a builtin).
    pub fn callable_anns(&self, package: &str, name: &str) -> Arc<[Option<TopAnns>]> {
        let none: Arc<[Option<TopAnns>]> = Arc::from(Vec::new());
        if !self.has_package(package) {
            return none;
        }
        let cell = self.package(package);
        let Some(data) = cell.get() else { return none };
        let Some(slot) = data.names.get(name) else { return none };
        let start = std::time::Instant::now();
        // The class files of the parts concerned, each read once.
        let mut files: Vec<(u32, Option<Vec<u8>>)> = Vec::new();
        let mut out = Vec::with_capacity(slot.decls.len());
        for (part, decl) in slot.decls.iter().filter(|(_, d)| d.kind != kotlin_metadata::DeclKind::Alias) {
            let facade = data.part_names.get(*part as usize).and_then(|n| n.as_deref());
            let found = (|| {
                let facade = facade?;
                let (callable, sig) = data.parts[*part as usize].part().callable_jvm(decl, true).ok()?;
                if !files.iter().any(|(p, _)| p == part) {
                    let bytes = self.find(facade.as_bytes()).and_then(|(archive, at)| self.read(archive, at).ok());
                    files.push((*part, bytes));
                }
                let bytes = files.iter().find(|(p, _)| p == part)?.1.as_ref()?;
                let class_file = ClassFile::parse(bytes).ok()?;
                let raw = class_file.annotated_members().ok()?;
                let member = kept(kotlin_member(&raw, &callable, sig.as_ref())?);
                Some(TopAnns { facade: facade.into(), file: class_file.class_annotations().ok()?, member })
            })();
            out.push(found);
        }
        self.stat_nanos.fetch_add(start.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        Arc::from(out)
    }

    /// The annotations on `package` itself: those of its `package-info` class, in the first
    /// archive that has one.
    pub fn package_anns(&self, package: &str) -> Arc<[Ann]> {
        let dir = super::slashed(package);
        let h = super::hash(&dir);
        let mut wanted = dir;
        if !wanted.is_empty() {
            wanted.push(b'/');
        }
        wanted.extend_from_slice(b"package-info.class");
        for layer in self.layers() {
            for a in layer.with_package(h) {
                let a = &layer.archives[a];
                let Some(at) = a.zip.entries().find(|(_, name)| name.strip_prefix(a.prefix) == Some(&wanted[..])).map(|(at, _)| at) else { continue };
                let anns = self.read(a, at).ok().and_then(|bytes| ClassFile::parse(&bytes).and_then(|f| f.class_annotations()).ok());
                return Arc::from(anns.unwrap_or_default());
            }
        }
        Arc::from(Vec::new())
    }
}

// ---------------------------------------------------------------------------------------------
// Which names carry an annotation at all

/// The names of the library declarations within reach of some annotations: the functions,
/// fields and properties that carry one (themselves or on a parameter; a constructor under its
/// class's name), and every member of a class, of a class nested in it, or of a package that
/// carries one. A check about those annotations need not look at a use of any other name:
/// a declaration that overrides an annotated one has its name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnnotatedNames {
    /// False: not every name could be told, or no list was made. Any name may be in reach then.
    pub complete: bool,
    /// As Kotlin source writes them; sorted.
    pub names: Vec<Box<str>>,
    /// The packages that carry one themselves; sorted.
    pub packages: Vec<Box<str>>,
    /// The qualified names of classes that carry one directly (dot-separated); sorted.
    pub classes: Vec<Box<str>>,
    /// The qualified names of classes and top-level packages whose declarations carry one
    /// (class, method, field, parameter, or facade member); sorted.
    pub owners: Vec<Box<str>>,
    /// `names` as a hash set, made when first asked (`may_have`: the lists run to tens of
    /// thousands of names, and a lint check asks for nearly every name it meets).
    pub(super) lookup: NameLookup,
    pub(super) owner_lookup: NameLookup,
}

/// What `AnnotatedNames` derives from its `names`: never part of what two lists are equal by.
#[derive(Debug, Clone, Default)]
pub struct NameLookup(std::sync::OnceLock<crate::sem::fx::FxSet<Box<str>>>);

impl PartialEq for NameLookup {
    fn eq(&self, _: &NameLookup) -> bool {
        true
    }
}

impl AnnotatedNames {
    /// Whether a declaration of this name may be in reach of the annotations.
    pub fn may_have(&self, name: &str) -> bool {
        !self.complete || self.lookup.0.get_or_init(|| self.names.iter().cloned().collect()).contains(name)
    }

    /// Whether a library class or top-level package `owner` may declare a member carrying one of
    /// the annotations directly (class/package-level annotations are checked separately via
    /// `classes` / `packages`).
    pub fn may_have_owner(&self, owner: &str) -> bool {
        !self.complete || self.owner_lookup.0.get_or_init(|| self.owners.iter().cloned().collect()).contains(owner)
    }
}

/// Whether an annotation of this name is one of `wanted` (qualified names, or simple names
/// without a dot), as lint matches the names a detector registers.
pub fn annotation_named(fq: &str, wanted: &[&str]) -> bool {
    let simple = fq.rsplit('.').next().unwrap_or(fq);
    wanted.iter().any(|w| *w == fq || *w == simple)
}

/// Whether `needle` is in `hay`: by its last byte, a needle's length at a time where that
/// byte is not in it (Horspool's search).
pub(crate) fn contains(hay: &[u8], needle: &[u8]) -> bool {
    let n = needle.len();
    if n == 0 {
        return true;
    }
    let mut skip = [n; 256];
    for (i, &b) in needle[..n - 1].iter().enumerate() {
        skip[b as usize] = n - 1 - i;
    }
    let mut at = 0;
    while at + n <= hay.len() {
        if hay[at..at + n] == *needle {
            return true;
        }
        at += skip[hay[at + n - 1] as usize];
    }
    false
}

/// The names Kotlin source can have for a JVM member whose metadata is not at hand: the name
/// itself, without a mangling suffix (`name-hash`, `name$module`), and as the property an
/// accessor or an annotation holder (`getName$annotations`) is of.
fn source_names(jvm: &str, out: &mut Vec<Box<str>>) {
    let mut bases = vec![jvm];
    if let Some((b, _)) = jvm.split_once('-') {
        bases.push(b);
    }
    if let Some((b, _)) = jvm.split_once('$') {
        bases.push(b);
    }
    for b in bases {
        out.push(b.into());
        for prefix in ["get", "set", "is"] {
            if let Some(rest) = b.strip_prefix(prefix).filter(|r| r.chars().next().is_some_and(|c| c.is_uppercase())) {
                let mut cs = rest.chars();
                let first = cs.next().unwrap();
                out.push(format!("{}{}", first.to_lowercase(), cs.as_str()).into());
                // `getURL` is the property `URL` or `url`.
                out.push(rest.into());
                out.push(rest.to_lowercase().into());
                if prefix == "is" {
                    out.push(b.into());
                }
            }
        }
    }
}

/// A class file with a wanted annotation somewhere in it.
struct Hit {
    internal: String,
    on_class: bool,
    /// The members that carry one, as (name, descriptor).
    members: Vec<(Box<str>, Box<str>)>,
}

/// Incremental constant-pool scanner run as a `.class` entry inflates.
///
#[inline]
fn bloom_bits(simple: &[u8]) -> (usize, usize, usize) {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in simple {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let h2 = h ^ (h >> 24);
    ((h & 255) as usize, ((h >> 8) & 255) as usize, ((h2 >> 16) & 255) as usize)
}

#[inline]
fn bloom_mask(simple: &[u8]) -> [u64; 4] {
    let (b0, b1, b2) = bloom_bits(simple);
    let mut m = [0u64; 4];
    m[b0 >> 6] |= 1u64 << (b0 & 63);
    m[b1 >> 6] |= 1u64 << (b1 & 63);
    m[b2 >> 6] |= 1u64 << (b2 & 63);
    m
}

#[inline]
fn bloom_any(b: &[u64; 4], masks: &[[u64; 4]]) -> bool {
    if (b[0] | b[1] | b[2] | b[3]) == 0 {
        return false;
    }
    masks.iter().any(|m| (b[0] & m[0]) == m[0] && (b[1] & m[1]) == m[1] && (b[2] & m[2]) == m[2] && (b[3] & m[3]) == m[3])
}

/// Annotations on classes, fields, methods, and parameters can only exist if the constant pool
/// contains both one of the `Runtime*Annotations` attribute names and an `L...;` descriptor whose
/// simple name matches a wanted annotation. Once the constant pool finishes without both, inflation
/// stops immediately and the class's bytecode is never decompressed.
struct CpScanner {
    header_done: bool,
    cp_count: usize,
    cp_idx: usize,
    pos: usize,
    has_ann_attr: bool,
    hit_mask: u128,
    bloom: [u64; 4],
    done: bool,
    bad: bool,
}

impl CpScanner {
    fn new() -> Self {
        Self { header_done: false, cp_count: 0, cp_idx: 1, pos: 0, has_ann_attr: false, hit_mask: 0, bloom: [0; 4], done: false, bad: false }
    }

    fn advance(&mut self, buf: &[u8], simple_to_mask: &FxMap<&[u8], u128>, wanted_b0: &[u64; 4]) -> usize {
        if !self.header_done {
            if buf.len() < 10 {
                return 10;
            }
            if buf[0..4] != [0xCA, 0xFE, 0xBA, 0xBE] {
                self.bad = true;
                self.done = true;
                return usize::MAX;
            }
            self.cp_count = u16::from_be_bytes([buf[8], buf[9]]) as usize;
            self.cp_idx = 1;
            self.pos = 10;
            self.header_done = true;
        }
        while self.cp_idx < self.cp_count {
            if self.pos >= buf.len() {
                return (self.pos + 1).max(buf.len() + 256);
            }
            match buf[self.pos] {
                1 => {
                    if self.pos + 3 > buf.len() {
                        return (self.pos + 3).max(buf.len() + 256);
                    }
                    let len = u16::from_be_bytes([buf[self.pos + 1], buf[self.pos + 2]]) as usize;
                    let end = self.pos + 3 + len;
                    if end > buf.len() {
                        return end.max(buf.len() + 256);
                    }
                    let s = &buf[self.pos + 3..end];
                    if !s.is_empty() {
                        let first = s[0];
                        if first == b'L' && s.len() >= 3 && s[s.len() - 1] == b';' {
                            let inner = &s[1..s.len() - 1];
                            let simple = match inner.iter().rposition(|&b| b == b'/' || b == b'$' || b == b'.') {
                                Some(i) => &inner[i + 1..],
                                None => inner,
                            };
                            let (b0, b1, b2) = bloom_bits(simple);
                            self.bloom[b0 >> 6] |= 1u64 << (b0 & 63);
                            self.bloom[b1 >> 6] |= 1u64 << (b1 & 63);
                            self.bloom[b2 >> 6] |= 1u64 << (b2 & 63);
                            if (wanted_b0[b0 >> 6] & (1u64 << (b0 & 63))) != 0 {
                                if let Some(&m) = simple_to_mask.get(simple) {
                                    self.hit_mask |= m;
                                }
                            }
                        } else if !self.has_ann_attr
                            && first == b'R'
                            && matches!(
                                s,
                                b"RuntimeVisibleAnnotations"
                                    | b"RuntimeInvisibleAnnotations"
                                    | b"RuntimeVisibleParameterAnnotations"
                                    | b"RuntimeInvisibleParameterAnnotations"
                            )
                        {
                            self.has_ann_attr = true;
                        }
                    }
                    self.pos = end;
                    self.cp_idx += 1;
                }
                3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => {
                    self.pos += 5;
                    self.cp_idx += 1;
                }
                5 | 6 => {
                    self.pos += 9;
                    self.cp_idx += 2;
                }
                7 | 8 | 16 | 19 | 20 => {
                    self.pos += 3;
                    self.cp_idx += 1;
                }
                15 => {
                    self.pos += 4;
                    self.cp_idx += 1;
                }
                _ => {
                    self.bad = true;
                    self.done = true;
                    return usize::MAX;
                }
            }
        }
        self.done = true;
        if self.has_ann_attr && self.hit_mask != 0 {
            usize::MAX
        } else {
            0
        }
    }
}

impl Jars {
    /// See `AnnotatedNames`. Reads every class file of every archive once (and the external
    /// annotations): the answer is one to keep.
    pub fn annotated_names(&self, wanted: &[&str]) -> AnnotatedNames {
        self.annotated_names_batch(&[wanted]).into_iter().next().unwrap_or_default()
    }

    /// Computes multiple [`AnnotatedNames`] queries in a single decompression pass over every
    /// classpath archive and external-annotations zip. Returns one result per entry in `sets`,
    /// bit-for-bit identical to calling [`Jars::annotated_names`] on each set separately.
    pub fn annotated_names_batch(&self, sets: &[&[&str]]) -> Vec<AnnotatedNames> {
        if sets.is_empty() {
            return Vec::new();
        }
        if sets.len() <= 128 {
            return self.annotated_names_batch_chunk(sets);
        }
        let mut out = Vec::with_capacity(sets.len());
        for chunk in sets.chunks(128) {
            out.extend(self.annotated_names_batch_chunk(chunk));
        }
        out
    }

    fn annotated_names_batch_chunk(&self, sets: &[&[&str]]) -> Vec<AnnotatedNames> {
        let count = sets.len();
        debug_assert!(count <= 128);
        // Map each wanted simple annotation name to the bitmask of sets asking for it.
        let mut simple_to_mask: FxMap<&[u8], u128> = FxMap::default();
        let mut ext_needles: Vec<Vec<&[u8]>> = Vec::with_capacity(count);
        for (si, wanted) in sets.iter().enumerate() {
            let bit = 1u128 << si;
            let mut ext_list = Vec::with_capacity(wanted.len());
            for w in *wanted {
                let simple = w.rsplit('.').next().unwrap_or(w).as_bytes();
                *simple_to_mask.entry(simple).or_insert(0) |= bit;
                ext_list.push(simple);
            }
            ext_needles.push(ext_list);
        }
        let mut query_masks: Vec<[u64; 4]> = Vec::with_capacity(simple_to_mask.len());
        let mut wanted_b0 = [0u64; 4];
        for &simple in simple_to_mask.keys() {
            let (b0, _, _) = bloom_bits(simple);
            wanted_b0[b0 >> 6] |= 1u64 << (b0 & 63);
            query_masks.push(bloom_mask(simple));
        }
        let skip_jmod = sets.iter().all(|wanted| {
            wanted.iter().all(|w| {
                w.contains('.')
                    && !(w.starts_with("java.") || w.starts_with("javax.") || w.starts_with("jdk.") || w.starts_with("sun."))
            })
        });
        let layers: Vec<&super::Layer> = self.layers().collect();
        let mut work = Vec::new();
        // Group `.class` entries by archive so each file-backed archive is read in a single
        // syscall instead of ~2 `pread` syscalls per `.class` entry. Large archives (>512 classes,
        // e.g. `android.jar`) share a lazily loaded `Arc<OnceLock<Option<Vec<u8>>>>` across chunks.
        type BloomSlot = Arc<std::sync::OnceLock<Vec<(u32, [u64; 4])>>>;
        enum RecordTarget {
            None,
            WholeArchive,
            Chunk(BloomSlot),
        }
        enum ScanTask {
            /// Small/medium file-backed archive: worker reads it into a reusable buffer once.
            WholeFile(usize, usize, Vec<u32>, RecordTarget),
            /// Large file-backed archive chunk sharing one in-memory buffer.
            SharedFile(usize, usize, Arc<std::sync::OnceLock<Option<Vec<u8>>>>, Vec<u32>, RecordTarget),
            /// Already in-memory (`Store::Mem`) or tiny archive chunk.
            Direct(usize, usize, Vec<u32>, RecordTarget),
        }
        let mut tasks: Vec<ScanTask> = Vec::new();
        let mut pending_blooms: Vec<(usize, usize, Vec<BloomSlot>)> = Vec::new();
        for (l, layer) in layers.iter().enumerate() {
            for (a, archive) in layer.archives.iter().enumerate() {
                if skip_jmod && archive.prefix == b"classes/" {
                    continue;
                }
                if let Some(blooms) = archive.ann_blooms.get() {
                    work.extend(blooms.iter().map(|&(at, _)| (l, a, at)));
                    let entries: Vec<u32> = blooms.iter().filter(|(_, b)| bloom_any(b, &query_masks)).map(|&(at, _)| at).collect();
                    if entries.is_empty() {
                        continue;
                    }
                    if !archive.zip.is_file() || entries.len() < 8 {
                        for ch in entries.chunks(256) {
                            tasks.push(ScanTask::Direct(l, a, ch.to_vec(), RecordTarget::None));
                        }
                    } else if entries.len() <= 512 {
                        tasks.push(ScanTask::WholeFile(l, a, entries, RecordTarget::None));
                    } else {
                        let shared = Arc::new(std::sync::OnceLock::new());
                        for ch in entries.chunks(256) {
                            tasks.push(ScanTask::SharedFile(l, a, shared.clone(), ch.to_vec(), RecordTarget::None));
                        }
                    }
                    continue;
                }
                let entries: Vec<u32> = archive.zip.entries().filter(|(_, name)| name.ends_with(b".class")).map(|(at, _)| at).collect();
                if entries.is_empty() {
                    let _ = archive.ann_blooms.set(Box::new([]));
                    continue;
                }
                work.extend(entries.iter().map(|&at| (l, a, at)));
                if !archive.zip.is_file() {
                    if entries.len() <= 256 {
                        tasks.push(ScanTask::Direct(l, a, entries, RecordTarget::WholeArchive));
                    } else {
                        let mut slots = Vec::new();
                        for ch in entries.chunks(256) {
                            let slot = Arc::new(std::sync::OnceLock::new());
                            slots.push(slot.clone());
                            tasks.push(ScanTask::Direct(l, a, ch.to_vec(), RecordTarget::Chunk(slot)));
                        }
                        pending_blooms.push((l, a, slots));
                    }
                } else if entries.len() < 8 {
                    tasks.push(ScanTask::Direct(l, a, entries, RecordTarget::WholeArchive));
                } else if entries.len() <= 512 {
                    tasks.push(ScanTask::WholeFile(l, a, entries, RecordTarget::WholeArchive));
                } else {
                    let shared = Arc::new(std::sync::OnceLock::new());
                    let mut slots = Vec::new();
                    for ch in entries.chunks(256) {
                        let slot = Arc::new(std::sync::OnceLock::new());
                        slots.push(slot.clone());
                        tasks.push(ScanTask::SharedFile(l, a, shared.clone(), ch.to_vec(), RecordTarget::Chunk(slot)));
                    }
                    pending_blooms.push((l, a, slots));
                }
            }
        }
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let chunks: Vec<&[(usize, usize, u32)]> = work.chunks(256).collect();
        // Run worker threads pulling from `tasks` so each worker reuses one `jar_buf` and `ZipScratch`.
        let next_task = std::sync::atomic::AtomicUsize::new(0);
        let n_workers = threads.min(tasks.len().max(1));
        let found: Vec<(Vec<Vec<Hit>>, u128)> = std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(n_workers);
            for _ in 0..n_workers {
                let (next_task, tasks, layers, simple_to_mask, wanted_b0) = (&next_task, &tasks, &layers, &simple_to_mask, &wanted_b0);
                handles.push(s.spawn(move || {
                    let mut hits: Vec<Vec<Hit>> = (0..count).map(|_| Vec::new()).collect();
                    let mut failed_mask: u128 = 0;
                    let mut scratch = ZipScratch::default();
                    let mut jar_buf: Vec<u8> = Vec::new();
                    loop {
                        let idx = next_task.fetch_add(1, Ordering::Relaxed);
                        let Some(task) = tasks.get(idx) else { break };
                        let (l, a, entries, whole_opt, rec_target): (usize, usize, &[u32], Option<&[u8]>, &RecordTarget) = match task {
                            ScanTask::WholeFile(l, a, entries, rt) => {
                                let archive = &layers[*l].archives[*a];
                                let ok = archive.zip.read_all_file(&mut jar_buf);
                                (*l, *a, entries.as_slice(), ok.then_some(jar_buf.as_slice()), rt)
                            }
                            ScanTask::SharedFile(l, a, cell, entries, rt) => {
                                let archive = &layers[*l].archives[*a];
                                let buf = cell.get_or_init(|| {
                                    let mut v = Vec::new();
                                    archive.zip.read_all_file(&mut v).then_some(v)
                                });
                                (*l, *a, entries.as_slice(), buf.as_deref(), rt)
                            }
                            ScanTask::Direct(l, a, entries, rt) => (*l, *a, entries.as_slice(), None, rt),
                        };
                        let archive = &layers[l].archives[a];
                        let record = !matches!(rec_target, RecordTarget::None);
                        let mut rec_buf: Vec<(u32, [u64; 4])> = if record { Vec::with_capacity(entries.len()) } else { Vec::new() };
                        for &at in entries {
                            let Some(name) = archive.zip.name(at).strip_prefix(archive.prefix).and_then(|n| n.strip_suffix(b".class")) else {
                                if record {
                                    rec_buf.push((at, [0; 4]));
                                }
                                continue;
                            };
                            let mut scanner = CpScanner::new();
                            let read_res = match whole_opt {
                                Some(whole) => self.read_until_slice(archive, at, whole, &mut scratch, 256, |buf| scanner.advance(buf, simple_to_mask, wanted_b0)),
                                None => self.read_until(archive, at, &mut scratch, 256, |buf| scanner.advance(buf, simple_to_mask, wanted_b0)),
                            };
                            let Ok((bytes, stopped)) = read_res else {
                                failed_mask = if count == 128 { u128::MAX } else { (1u128 << count) - 1 };
                                if record {
                                    rec_buf.push((at, [u64::MAX; 4]));
                                }
                                continue;
                            };
                            if !scanner.done {
                                let _ = scanner.advance(bytes, simple_to_mask, wanted_b0);
                            }
                            if record {
                                let b = if scanner.bad || !scanner.done {
                                    [u64::MAX; 4]
                                } else if !scanner.has_ann_attr {
                                    [0; 4]
                                } else {
                                    scanner.bloom
                                };
                                rec_buf.push((at, b));
                            }
                            if stopped {
                                continue;
                            }
                            let mut mask = if scanner.bad {
                                // Malformed class file: preserve prior failure semantics by checking raw needles.
                                let mut m = 0u128;
                                for (si, wanted) in sets.iter().enumerate() {
                                    if wanted.iter().any(|w| {
                                        let s = w.rsplit('.').next().unwrap_or(w);
                                        let needle = format!("{s};");
                                        contains(bytes, needle.as_bytes())
                                    }) {
                                        m |= 1u128 << si;
                                    }
                                }
                                m
                            } else if scanner.has_ann_attr {
                                scanner.hit_mask
                            } else {
                                0
                            };
                            if mask == 0 {
                                continue;
                            }
                            let parsed = ClassFile::parse(bytes).and_then(|f| Ok((f.class_annotations()?, f.annotated_members()?)));
                            match parsed {
                                Ok((class_anns, annotated_members)) => {
                                    let internal = String::from_utf8_lossy(name);
                                    while mask != 0 {
                                        let si = mask.trailing_zeros() as usize;
                                        mask &= mask - 1;
                                        let wanted = sets[si];
                                        let is_wanted = |a: &Ann| annotation_named(&a.fq, wanted);
                                        let on_class = class_anns.iter().any(is_wanted);
                                        let members: Vec<(Box<str>, Box<str>)> = annotated_members
                                            .iter()
                                            .filter(|m| m.anns.iter().chain(m.params.iter().flatten()).any(is_wanted))
                                            .map(|m| (mutf8(m.name).into(), mutf8(m.desc).into()))
                                            .collect();
                                        if on_class || !members.is_empty() {
                                            hits[si].push(Hit { internal: internal.to_string(), on_class, members });
                                        }
                                    }
                                }
                                Err(_) => {
                                    failed_mask |= mask;
                                }
                            }
                        }
                        match rec_target {
                            RecordTarget::WholeArchive => {
                                let _ = archive.ann_blooms.set(rec_buf.into_boxed_slice());
                            }
                            RecordTarget::Chunk(slot) => {
                                let _ = slot.set(rec_buf);
                            }
                            RecordTarget::None => {}
                        }
                    }
                    (hits, failed_mask)
                }));
            }
            handles.into_iter().map(|h| h.join().expect("annotation worker panicked")).collect()
        });
        for (l, a, slots) in pending_blooms {
            let total: usize = slots.iter().map(|s| s.get().map_or(0, Vec::len)).sum();
            let mut combined = Vec::with_capacity(total);
            for slot in slots {
                if let Some(v) = slot.get() {
                    combined.extend_from_slice(v);
                }
            }
            let _ = layers[l].archives[a].ann_blooms.set(combined.into_boxed_slice());
        }
        drop(tasks);
        let mut outs: Vec<AnnotatedNames> = (0..count).map(|_| AnnotatedNames { complete: true, ..Default::default() }).collect();
        let mut names_per: Vec<Vec<Box<str>>> = (0..count).map(|_| Vec::new()).collect();
        // Classes (internal names) and packages (with slashes) whose every member is in reach.
        let mut whole_per: Vec<Vec<String>> = (0..count).map(|_| Vec::new()).collect();
        let mut packages_per: Vec<Vec<String>> = (0..count).map(|_| Vec::new()).collect();
        let mut owners_per: Vec<Vec<Box<str>>> = (0..count).map(|_| Vec::new()).collect();
        // Group member-bearing hits by internal class name so each class/facade is decoded at most
        // once and resolved in parallel across worker threads.
        let mut member_hits: FxMap<String, Vec<(usize, Vec<(Box<str>, Box<str>)>)>> = FxMap::default();
        for (chunk_hits, failed_mask) in found {
            for (si, hits) in chunk_hits.into_iter().enumerate() {
                if (failed_mask >> si) & 1 != 0 {
                    outs[si].complete = false;
                }
                let whole = &mut whole_per[si];
                let packages = &mut packages_per[si];
                let owners = &mut owners_per[si];
                for hit in hits {
                    let (dir, file) = hit.internal.rsplit_once('/').unwrap_or(("", &hit.internal));
                    if file == "package-info" {
                        if hit.on_class {
                            packages.push(dir.to_string());
                        }
                        continue;
                    }
                    owners.push(hit.internal.replace(['/', '$'], ".").into());
                    if !hit.members.is_empty() {
                        owners.push(dir.replace('/', ".").into());
                    }
                    if hit.on_class {
                        whole.push(hit.internal.clone());
                    }
                    if !hit.members.is_empty() {
                        member_hits.entry(hit.internal).or_default().push((si, hit.members));
                    }
                }
            }
        }
        let simple_of = |internal: &str| -> Box<str> { internal.rsplit(['/', '$']).next().unwrap_or(internal).into() };
        if !member_hits.is_empty() {
            let member_work: Vec<(String, Vec<(usize, Vec<(Box<str>, Box<str>)>)>)> = member_hits.into_iter().collect();
            let prev_serial = self.serial.swap(true, Ordering::Relaxed);
            let resolved = super::parallel(&member_work, threads, |(internal, per_set)| {
                let mut out: Vec<(usize, Vec<Box<str>>)> = Vec::with_capacity(per_set.len());
                let fq = internal.replace(['/', '$'], ".");
                let class_pair = self.class(&fq).and_then(|c| self.class_anns(&fq).map(|a| (c, a)));
                let facade_tops = if class_pair.is_none() {
                    let (dir, _) = internal.rsplit_once('/').unwrap_or(("", internal));
                    let package = dir.replace('/', ".");
                    let in_file: Vec<Box<str>> = match self.has_package(&package).then(|| self.package(&package)).as_ref().and_then(|cell| cell.get()) {
                        Some(data) => data
                            .names
                            .iter()
                            .filter(|(_, slot)| slot.decls.iter().any(|(part, _)| data.part_names.get(*part as usize).and_then(|n| n.as_deref()) == Some(internal.as_str())))
                            .map(|(name, _)| name.clone())
                            .collect(),
                        None => Vec::new(),
                    };
                    let (mut list, mut lost) = (Vec::new(), Vec::new());
                    for name in &in_file {
                        for t in self.callable_anns(&package, name).iter() {
                            match t {
                                Some(t) if *t.facade == *internal => list.push((name.clone(), t.member.name.clone(), t.member.desc.clone())),
                                Some(_) => {}
                                None => lost.push(name.clone()),
                            }
                        }
                    }
                    Some((list, lost))
                } else {
                    None
                };
                for (si, members) in per_set {
                    let mut names: Vec<Box<str>> = Vec::new();
                    let mut covered = vec![false; members.len()];
                    let mut unplaced: Vec<Box<str>> = Vec::new();
                    let at = |name: &str, desc: &str| members.iter().position(|(n, d)| **n == *name && **d == *desc);
                    if let Some((class, anns)) = &class_pair {
                        for (i, c) in class.members.iter().enumerate() {
                            let name = if c.kind == CallableKind::Ctor { simple_of(internal) } else { c.name.clone() };
                            match anns.members.get(i).and_then(|m| m.as_ref()) {
                                Some(m) => {
                                    if let Some(h) = at(&m.name, &m.desc) {
                                        covered[h] = true;
                                        names.push(name);
                                    }
                                }
                                None => unplaced.push(name),
                            }
                        }
                    } else if let Some((list, lost)) = &facade_tops {
                        for (name, method, desc) in list.iter() {
                            if let Some(h) = at(method, desc) {
                                covered[h] = true;
                                names.push(name.clone());
                            }
                        }
                        unplaced.extend(lost.iter().cloned());
                    }
                    let mut left_over = false;
                    for (h, (name, _)) in members.iter().enumerate() {
                        if covered[h] {
                            continue;
                        }
                        left_over = true;
                        if &**name == "<init>" {
                            names.push(simple_of(internal));
                        } else {
                            source_names(name, &mut names);
                        }
                    }
                    if left_over {
                        names.extend(unplaced);
                    }
                    out.push((*si, names));
                }
                out
            });
            self.serial.store(prev_serial, Ordering::Relaxed);
            for batch in resolved {
                for (si, more) in batch {
                    names_per[si].extend(more);
                }
            }
        }
        // The external annotations: read each entry once and distribute to every matching set.
        let mut ext_matched: Vec<usize> = Vec::new();
        let mut ext_scratch = ZipScratch::default();
        for z in self.external_zips() {
            for (dir, &at) in z.dirs.iter() {
                let mut inflated = 0;
                let Ok(bytes) = z.zip.read_into(at, &mut ext_scratch, &mut inflated) else {
                    for out in &mut outs {
                        out.complete = false;
                    }
                    continue;
                };
                ext_matched.clear();
                for (si, set_ext) in ext_needles.iter().enumerate() {
                    if set_ext.iter().any(|n| contains(bytes, n)) {
                        ext_matched.push(si);
                    }
                }
                if ext_matched.is_empty() {
                    continue;
                }
                let mut pkg = ExtPackage::default();
                parse_external(&String::from_utf8_lossy(bytes), &mut pkg);
                for &si in &ext_matched {
                    let wanted = sets[si];
                    let is_wanted = |a: &Ann| annotation_named(&a.fq, wanted);
                    let names = &mut names_per[si];
                    let whole = &mut whole_per[si];
                    let owners = &mut owners_per[si];
                    for (class, items) in &pkg.classes {
                        for item in items.iter().filter(|i| i.anns.iter().any(is_wanted)) {
                            owners.push(class.clone());
                            match &item.target {
                                // A nested class is written with dots there: its file is not known
                                // from the name, so its members are looked for under each reading.
                                ExtTarget::Class => {
                                    let rest = class.strip_prefix(&format!("{}.", dir.replace('/', "."))).unwrap_or(class);
                                    whole.push(format!("{dir}/{}", rest.replace('.', "$")));
                                }
                                ExtTarget::Field(name) => names.push(name.clone()),
                                ExtTarget::Method { name, .. } => names.push(name.clone()),
                            }
                        }
                    }
                }
            }
        }
        // Every member of the classes and packages annotated as a whole, scanned in one pass using
        // O(1) hash maps from package dir / internal class name to matching set bitmask.
        let mut pkg_masks: FxMap<&str, u128> = FxMap::default();
        let mut whole_masks: FxMap<&str, u128> = FxMap::default();
        let active_whole: Vec<usize> = (0..count).filter(|&si| !whole_per[si].is_empty() || !packages_per[si].is_empty()).collect();
        for &si in &active_whole {
            let bit = 1u128 << si;
            for p in &packages_per[si] {
                *pkg_masks.entry(p.as_str()).or_insert(0) |= bit;
            }
            for w in &whole_per[si] {
                *whole_masks.entry(w.as_str()).or_insert(0) |= bit;
            }
        }
        if !active_whole.is_empty() {
            let prev_serial = self.serial.swap(true, Ordering::Relaxed);
            let listed = super::parallel(&chunks, threads, |chunk| {
                let mut names: Vec<Vec<Box<str>>> = (0..count).map(|_| Vec::new()).collect();
                let mut failed_mask: u128 = 0;
                let mut scratch = ZipScratch::default();
                for &(l, a, at) in *chunk {
                    let archive = &layers[l].archives[a];
                    let Some(name_bytes) = archive.zip.name(at).strip_prefix(archive.prefix).and_then(|n| n.strip_suffix(b".class")) else { continue };
                    let Ok(name) = std::str::from_utf8(name_bytes) else { continue };
                    let mut mask = 0u128;
                    if !pkg_masks.is_empty() {
                        let dir = name.rsplit_once('/').map_or("", |(d, _)| d);
                        if let Some(&m) = pkg_masks.get(dir) {
                            mask |= m;
                        }
                    }
                    if !whole_masks.is_empty() {
                        if let Some(&m) = whole_masks.get(name) {
                            mask |= m;
                        }
                        if name.as_bytes().contains(&b'$') {
                            let mut cur = name;
                            while let Some((prefix, _)) = cur.rsplit_once('$') {
                                if let Some(&m) = whole_masks.get(prefix) {
                                    mask |= m;
                                }
                                cur = prefix;
                            }
                        }
                    }
                    if mask == 0 {
                        continue;
                    }
                    let mut entry_names: Vec<Box<str>> = Vec::new();
                    entry_names.push(simple_of(name));
                    if let Some(class) = self.class(&name.replace(['/', '$'], ".")) {
                        entry_names.extend(class.members.iter().filter(|m| m.kind != CallableKind::Ctor).map(|m| m.name.clone()));
                    }
                    // The methods as the class file has them too: accessors, and what a
                    // class without a description (a file's class) declares.
                    let mut entry_failed = false;
                    match self.read_into(archive, at, &mut scratch).and_then(|bytes| ClassFile::parse(bytes)?.member_names()) {
                        Ok(members) => {
                            for raw in members {
                                let m = mutf8(raw);
                                if m != "<init>" && m != "<clinit>" {
                                    source_names(&m, &mut entry_names);
                                }
                            }
                        }
                        Err(_) => entry_failed = true,
                    }
                    let mut m = mask;
                    while m != 0 {
                        let si = m.trailing_zeros() as usize;
                        m &= m - 1;
                        names[si].extend(entry_names.iter().cloned());
                        if entry_failed {
                            failed_mask |= 1u128 << si;
                        }
                    }
                }
                (names, failed_mask)
            });
            self.serial.store(prev_serial, Ordering::Relaxed);
            for (chunk_names, failed_mask) in listed {
                for (si, more) in chunk_names.into_iter().enumerate() {
                    names_per[si].extend(more);
                    if (failed_mask >> si) & 1 != 0 {
                        outs[si].complete = false;
                    }
                }
            }
            for &si in &active_whole {
                for p in &packages_per[si] {
                    names_per[si].extend(self.names_in(&p.replace('/', ".")));
                }
            }
        }
        for si in 0..count {
            let names = &mut names_per[si];
            names.sort_unstable();
            names.dedup();
            outs[si].names = std::mem::take(names);
            outs[si].packages = packages_per[si].iter().map(|p| p.replace('/', ".").into()).collect();
            outs[si].packages.sort_unstable();
            outs[si].packages.dedup();
            outs[si].classes = whole_per[si].iter().map(|w| w.replace(['/', '$'], ".").into()).collect();
            outs[si].classes.sort_unstable();
            outs[si].classes.dedup();
            let owners = &mut owners_per[si];
            owners.sort_unstable();
            owners.dedup();
            outs[si].owners = std::mem::take(owners);
        }
        outs
    }
}
