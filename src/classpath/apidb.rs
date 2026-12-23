//! lint's API database: since which API level each class, method and field of the Android SDK
//! exists, and when it was deprecated or removed.
//!
//! The SDK ships it as `platforms/android-NN/data/api-versions.xml`, five megabytes that list
//! each class with its superclasses, interfaces, fields and methods, each with `since`,
//! `deprecated` and `removed` where they differ from the class's. lint does not read that file
//! on every run: it compiles it once into a binary file in which every class has its inherited
//! members worked out, and looks things up there (`ApiLookup`, `ApiDatabase`, `ApiClass`). This
//! is the same, in a format of greenlight's own.
//!
//! What a lookup says is what lint's says:
//!
//! - a member's level is the lowest of the class's own and what each superclass and interface
//!   gives, where a supertype counts no earlier than it became one (`ApiClass.getMethodSince`);
//!   constructors are not inherited;
//! - a member whose levels are all the class's own is not kept (`ApiClass.STRIP_MEMBERS`), so
//!   for it, and for a member the database has never heard of, the answer is the class's level
//!   and no deprecation or removal;
//! - a method is known by its name and its parameters' descriptors, not its result;
//! - names compare with `/`, `$` and `.` alike.
//!
//! The compiled file is `api-<hash>.bin` in the cache directory, for one `api-versions.xml` (its
//! path, size and time) and one build of greenlight. It starts with a few kilobytes that are read
//! when the database is first asked something (the extension SDKs, the packages, a table of
//! 256 buckets); a class is then two small reads, its bucket and its own record, each with a
//! checksum, and a member a search by halves in the class's table of members, twenty bytes a
//! step, each entry with a check of its own (a class asked about often has its table read
//! whole). Without a cache directory the XML is compiled in memory on the first question, once for
//! all the databases of a process, and answered from the same bytes by the same code. A run that
//! asks nothing reads nothing.

use super::hash;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

const MAGIC: &[u8; 8] = b"dittoapi";
/// Changes with the layout of the file or with what is worked out for it.
const FORMAT: u64 = 3;
/// The fixed fields before the key.
const HEADER: usize = 64;
const BUCKETS: usize = 256;
/// One entry of the class index: the hash of the name, where its record is, how long.
const ENTRY: usize = 16;
/// One member of a class: the hash of its key, its levels, a check of both.
const MEMBER: usize = 20;
/// After this many members of a class were searched for in the file, its table is read whole.
const PROBED: usize = 4;

/// A member's levels and `sdks` as one number.
fn pack(since: u16, deprecated: u16, removed: u16, sdks: u16) -> u64 {
    since as u64 | (deprecated as u64) << 16 | (removed as u64) << 32 | (sdks as u64) << 48
}

/// The check of a member's entry: of its key's hash and its levels.
fn member_check(key: u64, levels: u64) -> u32 {
    let mut both = [0u8; 16];
    both[..8].copy_from_slice(&key.to_le_bytes());
    both[8..].copy_from_slice(&levels.to_le_bytes());
    hash(&both) as u32
}

/// A member's entry as (hash of the key, levels); `None` if its check fails.
fn member_entry(e: &[u8]) -> Option<(u64, u64)> {
    let (key, levels) = (u64_at(e, 0), u64_at(e, 8));
    (member_check(key, levels) == u32_at(e, 16)).then_some((key, levels))
}
/// The newest `<api version>` lint 9.6 reads (`ApiParser.MAX_SUPPORTED_VERSION`).
const MAX_SUPPORTED_VERSION: u32 = 4;

/// An API level with its minor part: `36.1` is `ApiVersion(36 << 8 | 1)`, as lint packs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ApiVersion(pub u16);

impl ApiVersion {
    pub fn new(major: u16, minor: u16) -> ApiVersion {
        ApiVersion(major << 8 | (minor & 0xff))
    }

    pub fn major(self) -> u16 {
        self.0 >> 8
    }

    pub fn minor(self) -> u16 {
        self.0 & 0xff
    }

    /// `ApiParser.toVersionInt`: `"35"`, `"36.1"`, `"37.0"`.
    pub fn parse(text: &str) -> Option<ApiVersion> {
        match text.split_once('.') {
            None => Some(ApiVersion::new(text.parse().ok()?, 0)),
            Some((major, minor)) => Some(ApiVersion::new(major.parse().ok()?, if text.ends_with(".0") { 0 } else { minor.parse().ok()? })),
        }
    }
}

impl std::fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.minor() {
            0 => write!(f, "{}", self.major()),
            m => write!(f, "{}.{}", self.major(), m),
        }
    }
}

/// What the database says of a class, a method or a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiInfo {
    /// The API level it exists since.
    pub since: ApiVersion,
    /// For an API that is also in SDK extensions: where, as the file says it
    /// (`"1000000:4,0:34"`: extension SDK 1000000 version 4, or Android (0) level 34).
    pub sdks: Option<Arc<str>>,
    pub deprecated: Option<ApiVersion>,
    pub removed: Option<ApiVersion>,
}

/// An `<sdk>` of the file: an extension SDK an API may be in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionSdk {
    pub id: u32,
    pub short_name: Box<str>,
    pub name: Box<str>,
    /// The field that names it, with dots: `android.os.Build.VERSION_CODES.R`.
    pub reference: Option<Box<str>>,
}

/// `/` and `$` as `.`: lint compares names so (`ApiLookup.normalizeSeparator`).
fn normalized(name: &str) -> String {
    name.replace(['/', '$'], ".")
}

// ---------------------------------------------------------------------------------------------
// Bytes.

fn put_u(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn put_s(out: &mut Vec<u8>, s: &str) {
    put_u(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

/// Reads what `put_u` and `put_s` wrote; anything that does not fit sets `bad`.
struct Rd<'a> {
    b: &'a [u8],
    at: usize,
    bad: bool,
}

impl<'a> Rd<'a> {
    fn new(b: &'a [u8]) -> Rd<'a> {
        Rd { b, at: 0, bad: false }
    }

    fn u(&mut self) -> u64 {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let Some(&byte) = self.b.get(self.at).filter(|_| shift < 64 && !self.bad) else {
                self.bad = true;
                return 0;
            };
            self.at += 1;
            v |= ((byte & 0x7f) as u64) << shift;
            if byte < 0x80 {
                return v;
            }
            shift += 7;
        }
    }

    /// A count of things of at least a byte each.
    fn len(&mut self) -> usize {
        let n = self.u();
        if n > (self.b.len() - self.at.min(self.b.len())) as u64 {
            self.bad = true;
            return 0;
        }
        n as usize
    }

    fn s(&mut self) -> &'a str {
        let n = self.len();
        match self.b.get(self.at..self.at + n).and_then(|s| std::str::from_utf8(s).ok()) {
            Some(s) if !self.bad => {
                self.at += n;
                s
            }
            _ => {
                self.bad = true;
                ""
            }
        }
    }

    fn version(&mut self) -> u16 {
        let v = self.u();
        if v > u16::MAX as u64 {
            self.bad = true;
        }
        v as u16
    }

    fn ok(&self) -> bool {
        !self.bad && self.at == self.b.len()
    }
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

// ---------------------------------------------------------------------------------------------
// The XML, and what follows from it.

type Id = u32;

#[derive(Default)]
struct RawClass {
    name: String,
    since: u16,
    deprecated: u16,
    removed: u16,
    sdks: Option<Id>,
    /// Superclasses, then interfaces: the name and since when.
    supers: Vec<(String, u16)>,
    interfaces_from: usize,
    methods: HashMap<Id, u16>,
    fields: HashMap<Id, u16>,
    /// `ApiClass.mMemberSdks`: what a member's own `sdks` is (the class's if it states none).
    member_sdks: HashMap<Id, Option<Id>>,
    member_deprecated: HashMap<Id, u16>,
    /// `ApiClass.mElementsRemovedIn`: members, and supertypes by name.
    member_removed: HashMap<Id, u16>,
    super_removed: HashMap<String, u16>,
}

/// Names seen, each once.
#[derive(Default)]
struct Interner {
    ids: HashMap<Box<str>, Id>,
    names: Vec<Box<str>>,
}

impl Interner {
    fn id(&mut self, s: &str) -> Id {
        if let Some(&id) = self.ids.get(s) {
            return id;
        }
        let id = self.names.len() as Id;
        self.names.push(s.into());
        self.ids.insert(s.into(), id);
        id
    }
}

struct Parsed {
    classes: Vec<RawClass>,
    by_name: HashMap<String, usize>,
    names: Interner,
    sdks: Vec<ExtensionSdk>,
}

/// The value of attribute `name` in a start tag's text, with `&lt;`, `&gt;` and `&amp;` decoded.
fn attr<'a>(tag: &'a str, name: &str) -> Option<std::borrow::Cow<'a, str>> {
    let mut rest = tag;
    loop {
        let at = rest.find(name)?;
        let after = &rest[at + name.len()..];
        if rest[..at].ends_with(|c: char| c.is_ascii_whitespace()) && after.starts_with("=\"") {
            let v = &after[2..];
            let v = &v[..v.find('"')?];
            return Some(if v.contains('&') {
                std::borrow::Cow::Owned(v.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&"))
            } else {
                std::borrow::Cow::Borrowed(v)
            });
        }
        rest = after;
    }
}

fn version_attr(tag: &str, name: &str, default: u16) -> Option<u16> {
    match attr(tag, name) {
        Some(v) => ApiVersion::parse(&v).map(|v| v.0),
        None => Some(default),
    }
}

/// Reads `api-versions.xml` as `ApiParser` does. `None` for a file that is not one, or of a
/// version lint 9.6 refuses.
fn parse(xml: &str) -> Option<Parsed> {
    let mut p = Parsed { classes: Vec::new(), by_name: HashMap::new(), names: Interner::default(), sdks: Vec::new() };
    let mut seen_api = false;
    let mut rest = xml;
    while let Some(open) = rest.find('<') {
        rest = &rest[open + 1..];
        // The tag ends at the first `>` outside a value (a constructor is `&lt;init>`).
        let mut quoted = false;
        let end = rest.bytes().position(|b| {
            quoted ^= b == b'"';
            b == b'>' && !quoted
        })?;
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        let word_end = tag.find(|c: char| c.is_ascii_whitespace() || c == '/').unwrap_or(tag.len());
        match &tag[..word_end] {
            "method" | "field" => {
                let method = tag.starts_with('m');
                let c = p.classes.last_mut()?;
                let name = attr(tag, "name")?;
                let sdks = match attr(tag, "sdks") {
                    Some(s) => Some(p.names.id(&s)),
                    None => c.sdks,
                };
                let mut since = version_attr(tag, "since", c.since)?;
                let deprecated = version_attr(tag, "deprecated", c.deprecated)?;
                let removed = version_attr(tag, "removed", c.removed)?;
                let id = if method {
                    // Without the result's type: an override that narrows it is the same method.
                    let key = name.find(')').map_or(&*name, |i| &name[..=i]);
                    let id = p.names.id(key);
                    c.methods.insert(id, since);
                    id
                } else {
                    // lint's corrections (issue 73514594).
                    if since == 28 << 8 && (name == "navigationBarDividerColor" || (name == "windowLightNavigationBar" && c.name == "android/R$attr")) {
                        since = 27 << 8;
                    }
                    let id = p.names.id(&name);
                    c.fields.insert(id, since);
                    id
                };
                c.member_sdks.insert(id, sdks);
                if deprecated > 0 {
                    c.member_deprecated.insert(id, deprecated);
                }
                if removed > 0 {
                    c.member_removed.insert(id, removed);
                }
            }
            "extends" | "implements" => {
                let c = p.classes.last_mut()?;
                let name = attr(tag, "name")?.into_owned();
                let since = version_attr(tag, "since", c.since)?;
                let removed = version_attr(tag, "removed", c.removed)?;
                if c.supers.iter().any(|(n, _)| *n == name) {
                    continue;
                }
                if removed > 0 {
                    c.super_removed.insert(name.clone(), removed);
                }
                if tag.starts_with('e') {
                    c.supers.insert(c.interfaces_from, (name, since));
                    c.interfaces_from += 1;
                } else {
                    c.supers.push((name, since));
                }
            }
            "class" => {
                let name = attr(tag, "name")?.into_owned();
                let mut since = version_attr(tag, "since", 1 << 8)?;
                // lint's correction (b/206996004).
                if name == "android/os/ext/SdkExtensions" && since == 33 << 8 {
                    since = 30 << 8;
                }
                let c = RawClass {
                    since,
                    deprecated: version_attr(tag, "deprecated", 0)?,
                    removed: version_attr(tag, "removed", 0)?,
                    sdks: attr(tag, "sdks").map(|s| p.names.id(&s)),
                    name: name.clone(),
                    ..RawClass::default()
                };
                p.by_name.insert(name, p.classes.len());
                p.classes.push(c);
            }
            "sdk" => {
                let id = attr(tag, "id")?;
                let id = match id.strip_prefix("0x") {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => id.parse().ok()?,
                };
                p.sdks.push(ExtensionSdk {
                    id,
                    short_name: attr(tag, "shortname").unwrap_or_default().into(),
                    name: attr(tag, "name").unwrap_or_default().into(),
                    reference: attr(tag, "reference").map(|r| normalized(&r).into()),
                });
            }
            "api" => {
                seen_api = true;
                if let Some(v) = attr(tag, "version") {
                    let major: u32 = v.split('.').next()?.parse().ok()?;
                    if major > MAX_SUPPORTED_VERSION {
                        return None;
                    }
                }
            }
            _ => {}
        }
    }
    seen_api.then_some(p)
}

/// What is worked out for one class: every member it has, inherited ones too.
#[derive(Default)]
struct Flat {
    /// A member's level (`getMethodSince`, `getFieldSince`), and whether it is a method.
    since: HashMap<Id, (u16, bool)>,
    /// `mMemberSdks` after the lookups: a member's own `sdks`, or the one made up for it.
    sdks: HashMap<Id, Option<Id>>,
    /// `getMemberRemovedInInternal`, as far as asked.
    removed: HashMap<Id, i32>,
}

struct Compiler {
    p: Parsed,
    flat: Vec<Option<Flat>>,
}

impl Compiler {
    fn is_ctor(&self, id: Id) -> bool {
        self.p.names.names[id as usize].starts_with("<init>")
    }

    /// `ApiClass.getMemberSdks`.
    fn member_sdks(&self, c: usize, id: Id) -> Option<Id> {
        match self.flat[c].as_ref().and_then(|f| f.sdks.get(&id)) {
            Some(Some(s)) => Some(*s),
            _ => self.p.classes[c].sdks,
        }
    }

    /// Works out the levels of every member of class `c`, after those of its supertypes.
    fn flatten(&mut self, c: usize, depth: u32) {
        if self.flat[c].is_some() || depth > 64 {
            return;
        }
        // Marks it as begun: a cycle among supertypes must not loop.
        self.flat[c] = Some(Flat::default());
        let supers: Vec<(Option<usize>, u16)> = self.p.classes[c].supers.iter().map(|(n, s)| (self.p.by_name.get(n).copied(), *s)).collect();
        for &(s, _) in &supers {
            if let Some(s) = s {
                self.flatten(s, depth + 1);
            }
        }
        let class = &self.p.classes[c];
        let mut since: HashMap<Id, (u16, bool)> = HashMap::new();
        since.extend(class.methods.iter().map(|(&id, &v)| (id, (v, true))));
        since.extend(class.fields.iter().map(|(&id, &v)| (id, (v, false))));
        let mut from: HashMap<Id, usize> = HashMap::new();
        for &(s, super_since) in &supers {
            let Some(s) = s else { continue };
            let Some(theirs) = self.flat[s].as_ref() else { continue };
            for (&id, &(level, method)) in &theirs.since {
                if method && self.is_ctor(id) {
                    continue;
                }
                let via = level.max(super_since);
                match since.get_mut(&id) {
                    // A field and a method are never one name.
                    Some(mine) if mine.1 == method => {
                        if via < mine.0 {
                            mine.0 = via;
                            from.insert(id, s);
                        }
                    }
                    Some(_) => {}
                    None => {
                        since.insert(id, (via, method));
                        from.insert(id, s);
                    }
                }
            }
        }
        // A member that is newer than its class, in a class that is in extension SDKs, taken
        // from a supertype that is in none: it is in Android alone, since that level.
        let mut sdks = class.member_sdks.clone();
        if class.sdks.is_some() {
            let mut made = Vec::new();
            for (&id, &s) in &from {
                let level = since[&id].0;
                if level > class.since && self.member_sdks(s, id).is_none() {
                    made.push((id, format!("0:{}.{}", level >> 8, level & 0xff)));
                }
            }
            for (id, text) in made {
                let text = self.p.names.id(&text);
                sdks.insert(id, Some(text));
            }
        }
        self.flat[c] = Some(Flat { since, sdks, removed: HashMap::new() });
    }

    /// `ApiClass.getMemberRemovedInInternal`: `i32::MAX` never removed, -1 never there.
    fn removed_internal(&mut self, c: usize, id: Id, depth: u32) -> i32 {
        if let Some(&known) = self.flat[c].as_ref().and_then(|f| f.removed.get(&id)) {
            return known;
        }
        let class = &self.p.classes[c];
        let mut level = class.member_removed.get(&id).map_or(i32::MAX, |&v| v as i32);
        let own = class.methods.contains_key(&id) || class.fields.contains_key(&id);
        let answer = if level == i32::MAX && own {
            if class.removed == 0 { i32::MAX } else { class.removed as i32 }
        } else {
            if level == i32::MAX {
                level = -1;
            }
            let supers: Vec<(Option<usize>, i32)> =
                class.supers.iter().map(|(n, _)| (self.p.by_name.get(n).copied(), class.super_removed.get(n).map_or(i32::MAX, |&v| v as i32))).collect();
            for (s, super_removed) in supers {
                let Some(s) = s else { continue };
                if super_removed > level && depth < 64 {
                    let theirs = self.removed_internal(s, id, depth + 1);
                    if theirs != -1 {
                        level = level.max(super_removed.min(theirs));
                    }
                }
            }
            level
        };
        if let Some(f) = self.flat[c].as_mut() {
            f.removed.insert(id, answer);
        }
        answer
    }

    /// `ApiClass.getMemberRemovedIn`.
    fn member_removed(&mut self, c: usize, id: Id) -> u16 {
        match self.removed_internal(c, id, 0) {
            i32::MAX => self.p.classes[c].removed,
            r if r > 0 => r as u16,
            _ => 0,
        }
    }

    /// `ApiClass.getMemberDeprecatedIn`.
    fn member_deprecated(&self, c: usize, id: Id) -> u16 {
        let class = &self.p.classes[c];
        match (class.member_deprecated.get(&id).copied().unwrap_or(0), class.deprecated) {
            (0, d) => d,
            (m, 0) => m,
            (m, d) => m.min(d),
        }
    }

    /// `ApiClass.getAllInterfaces`: every interface with the level it is one since.
    fn all_interfaces(&self, c: usize) -> Vec<(String, u16)> {
        let mut list: Vec<(String, u16)> = Vec::new();
        if self.p.classes[c].interfaces_from == self.p.classes[c].supers.len() {
            return list;
        }
        let mut processed: HashMap<String, u16> = HashMap::new();
        self.add_interfaces(c, self.p.classes[c].since, &mut list, &mut processed, 0);
        list
    }

    fn add_interfaces(&self, c: usize, since: u16, list: &mut Vec<(String, u16)>, processed: &mut HashMap<String, u16>, depth: u32) {
        let class = &self.p.classes[c];
        processed.insert(class.name.clone(), since);
        let since = since.max(class.since);
        let (superclasses, interfaces) = class.supers.split_at(class.interfaces_from);
        for (group, is_interface) in [(interfaces, true), (superclasses, false)] {
            for (name, level) in group {
                if name == "java/lang/Object" {
                    continue;
                }
                let level = since.max(*level);
                if is_interface {
                    match list.iter_mut().find(|(n, _)| n == name) {
                        Some(found) => found.1 = found.1.min(level),
                        None => list.push((name.clone(), level)),
                    }
                }
                if processed.get(name).is_none_or(|&p| p > level) && depth < 64 {
                    if let Some(&s) = self.p.by_name.get(name) {
                        self.add_interfaces(s, level, list, processed, depth + 1);
                    }
                }
            }
        }
    }
}

/// The compiled file for the XML in `xml`, written for `key`.
fn compile(xml: &str, key: &[u8]) -> Option<Vec<u8>> {
    let p = parse(xml)?;
    let n = p.classes.len();
    let mut c = Compiler { p, flat: (0..n).map(|_| None).collect() };
    for i in 0..n {
        c.flatten(i, 0);
    }
    // The strings an `sdks` can be, numbered from 1 in the file.
    let mut sdk_strings: Vec<Id> = Vec::new();
    let sdk_number = |list: &mut Vec<Id>, id: Option<Id>| -> u64 {
        match id {
            None => 0,
            Some(id) => match list.iter().position(|&s| s == id) {
                Some(at) => at as u64 + 1,
                None => {
                    list.push(id);
                    list.len() as u64
                }
            },
        }
    };
    // Each class: the hash of its name, its record, its table of members.
    let mut records: Vec<(u64, Vec<u8>, Vec<u8>)> = Vec::with_capacity(n);
    let mut packages: Vec<u64> = Vec::new();
    let mut root_pkgs: Vec<u64> = Vec::new();
    let mut class_first_bytes = [0u64; 4];
    let mut class_simple_bloom = [0u64; 128];
    for i in 0..n {
        let (name, since, deprecated, removed, class_sdks) = {
            let k = &c.p.classes[i];
            (normalized(&k.name), k.since, k.deprecated, k.removed, k.sdks)
        };
        let raw_name = c.p.classes[i].name.as_str();
        if let Some((package, _)) = raw_name.rsplit_once('/') {
            packages.push(hash(normalized(package).as_bytes()));
            let root = package.split('/').next().unwrap_or(package);
            root_pkgs.push(hash(root.as_bytes()));
        } else {
            root_pkgs.push(hash(b""));
        }
        let simple = raw_name.rsplit(['/', '$']).next().unwrap_or(raw_name).as_bytes();
        if let Some(&b0) = simple.first() {
            class_first_bytes[(b0 >> 6) as usize] |= 1u64 << (b0 & 63);
        }
        let sh = hash(simple);
        let bit = (sh & 8191) as usize;
        class_simple_bloom[bit >> 6] |= 1u64 << (bit & 63);
        let mut out = Vec::new();
        put_s(&mut out, &name);
        put_u(&mut out, since as u64);
        put_u(&mut out, deprecated as u64);
        put_u(&mut out, removed as u64);
        put_u(&mut out, sdk_number(&mut sdk_strings, class_sdks));
        // The supertypes it has not had from the start: superclasses, then every interface.
        let mut casts: Vec<(String, u16)> = c.p.classes[i].supers[..c.p.classes[i].interfaces_from].iter().filter(|(_, v)| *v > since).cloned().collect();
        casts.extend(c.all_interfaces(i).into_iter().filter(|(_, v)| *v > since));
        put_u(&mut out, casts.len() as u64);
        for (name, level) in &casts {
            put_s(&mut out, &normalized(name));
            put_u(&mut out, *level as u64);
        }
        // The members whose levels are not all the class's.
        let ids: Vec<(Id, u16)> = c.flat[i].as_ref().map(|f| f.since.iter().map(|(&id, &(v, _))| (id, v)).collect()).unwrap_or_default();
        let mut members: Vec<(u64, u64)> = Vec::new();
        for (id, level) in ids {
            let level = level.max(1);
            let member_deprecated = c.member_deprecated(i, id);
            let member_removed = c.member_removed(i, id);
            let sdks = c.member_sdks(i, id);
            if level != since || member_deprecated != deprecated || member_removed != removed || sdks.is_some() {
                let key = hash(normalized(&c.p.names.names[id as usize]).as_bytes());
                members.push((key, pack(level, member_deprecated, member_removed, sdk_number(&mut sdk_strings, sdks) as u16)));
            }
        }
        members.sort_unstable();
        members.dedup_by_key(|m| m.0);
        put_u(&mut out, members.len() as u64);
        let mut table = Vec::with_capacity(members.len() * MEMBER);
        for (key, levels) in &members {
            table.extend_from_slice(&key.to_le_bytes());
            table.extend_from_slice(&levels.to_le_bytes());
            table.extend_from_slice(&member_check(*key, *levels).to_le_bytes());
        }
        records.push((hash(name.as_bytes()), out, table));
    }
    records.sort();
    packages.sort_unstable();
    packages.dedup();
    root_pkgs.sort_unstable();
    root_pkgs.dedup();

    // What is read first: the extension SDKs, the `sdks` strings, the packages, root packages,
    // and compact class simple-name filters (1 KB total so warm loads stay tiny).
    let mut meta = Vec::new();
    put_u(&mut meta, c.p.sdks.len() as u64);
    for s in &c.p.sdks {
        put_u(&mut meta, s.id as u64);
        put_s(&mut meta, &s.short_name);
        put_s(&mut meta, &s.name);
        put_s(&mut meta, s.reference.as_deref().unwrap_or(""));
    }
    put_u(&mut meta, sdk_strings.len() as u64);
    for &id in &sdk_strings {
        put_s(&mut meta, &c.p.names.names[id as usize]);
    }
    put_u(&mut meta, packages.len() as u64);
    for h in &packages {
        meta.extend_from_slice(&h.to_le_bytes());
    }
    put_u(&mut meta, root_pkgs.len() as u64);
    for h in &root_pkgs {
        meta.extend_from_slice(&h.to_le_bytes());
    }
    for w in &class_first_bytes {
        meta.extend_from_slice(&w.to_le_bytes());
    }
    for w in &class_simple_bloom {
        meta.extend_from_slice(&w.to_le_bytes());
    }

    // The index, in buckets by the first byte of the hash; the records follow.
    let index_at = HEADER + key.len() + meta.len() + (BUCKETS + 1) * 4 + BUCKETS * 8;
    let records_at = index_at + n * ENTRY;
    let mut index = Vec::with_capacity(n * ENTRY);
    let mut body = Vec::new();
    let mut starts = vec![0u32; BUCKETS + 1];
    for (h, record, table) in &records {
        starts[(h >> 56) as usize + 1] += 1;
        index.extend_from_slice(&h.to_le_bytes());
        index.extend_from_slice(&((records_at + body.len()) as u32).to_le_bytes());
        // A record is its checksum, then itself; its members follow it.
        index.extend_from_slice(&(record.len() as u32 + 8).to_le_bytes());
        body.extend_from_slice(&hash(record).to_le_bytes());
        body.extend_from_slice(record);
        body.extend_from_slice(table);
    }
    if records_at + body.len() > u32::MAX as usize || sdk_strings.len() >= u16::MAX as usize {
        return None;
    }
    for b in 0..BUCKETS {
        starts[b + 1] += starts[b];
    }
    let mut out = Vec::with_capacity(records_at + body.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&FORMAT.to_le_bytes());
    out.extend_from_slice(&(key.len() as u64).to_le_bytes());
    out.extend_from_slice(&[0u8; 8]);
    out.extend_from_slice(&(n as u64).to_le_bytes());
    out.extend_from_slice(&(meta.len() as u64).to_le_bytes());
    out.extend_from_slice(&((records_at + body.len()) as u64).to_le_bytes());
    out.extend_from_slice(&[0u8; 8]);
    debug_assert_eq!(out.len(), HEADER);
    out.extend_from_slice(key);
    out.extend_from_slice(&meta);
    for s in &starts {
        out.extend_from_slice(&s.to_le_bytes());
    }
    for b in 0..BUCKETS {
        let (from, to) = (starts[b] as usize * ENTRY, starts[b + 1] as usize * ENTRY);
        out.extend_from_slice(&hash(&index[from..to]).to_le_bytes());
    }
    debug_assert_eq!(out.len(), index_at);
    let sum = hash(&out[32..]);
    out[24..32].copy_from_slice(&sum.to_le_bytes());
    out.extend_from_slice(&index);
    out.extend_from_slice(&body);
    Some(out)
}

// ---------------------------------------------------------------------------------------------
// Lookups.

/// Where the compiled bytes are.
enum Bytes {
    Mem(Arc<Vec<u8>>),
    File(Mutex<File>),
}

impl Bytes {
    fn len(&self) -> Option<u64> {
        match self {
            Bytes::Mem(b) => Some(b.len() as u64),
            Bytes::File(f) => f.lock().unwrap_or_else(|e| e.into_inner()).metadata().ok().map(|m| m.len()),
        }
    }

    fn read(&self, at: usize, len: usize, counted: &std::sync::atomic::AtomicU64) -> Option<Vec<u8>> {
        match self {
            Bytes::Mem(b) => b.get(at..at.checked_add(len)?).map(|s| s.to_vec()),
            Bytes::File(f) => {
                let mut f = f.lock().unwrap_or_else(|e| e.into_inner());
                let mut out = vec![0u8; len];
                f.seek(SeekFrom::Start(at as u64)).ok()?;
                f.read_exact(&mut out).ok()?;
                counted.fetch_add(len as u64, std::sync::atomic::Ordering::Relaxed);
                Some(out)
            }
        }
    }
}

/// A class's record, read.
struct ClassRecord {
    since: u16,
    deprecated: u16,
    removed: u16,
    sdks: u32,
    casts: Vec<(Box<str>, u16)>,
    /// Where its members are in the file, and how many: (hash of the key, levels), sorted.
    members_at: usize,
    member_count: usize,
    /// The members searched for in the file so far, and all of them once that was many.
    probed: Mutex<Vec<(u64, Option<u64>)>>,
    table: OnceLock<Option<Vec<(u64, u64)>>>,
}

struct Open {
    bytes: Bytes,
    sdks: Vec<ExtensionSdk>,
    sdk_strings: Vec<Arc<str>>,
    packages: Vec<u64>,
    root_pkgs: Vec<u64>,
    class_first_bytes: [u64; 4],
    class_simple_bloom: [u64; 128],
    /// Where each bucket's entries start (in entries), and each bucket's checksum.
    starts: Vec<u32>,
    sums: Vec<u64>,
    index_at: usize,
    len: usize,
    classes: Vec<RwLock<HashMap<Box<str>, Option<Arc<ClassRecord>>>>>,
}

impl Open {
    /// The first part of a compiled file: `None` if it is not one for `key`, or is damaged.
    fn new(bytes: Bytes, key: &[u8], counted: &std::sync::atomic::AtomicU64) -> Option<Open> {
        let head = bytes.read(0, HEADER, counted)?;
        if &head[..8] != MAGIC || u64_at(&head, 8) != FORMAT || u64_at(&head, 16) != key.len() as u64 {
            return None;
        }
        let (n, meta_len, len) = (u64_at(&head, 32) as usize, u64_at(&head, 40) as usize, u64_at(&head, 48) as usize);
        // A file cut short is no file.
        if meta_len > 1 << 24 || n > 1 << 24 || bytes.len() != Some(len as u64) {
            return None;
        }
        let first_len = key.len() + meta_len + (BUCKETS + 1) * 4 + BUCKETS * 8;
        let first = bytes.read(HEADER, first_len, counted)?;
        let mut summed = head[32..].to_vec();
        summed.extend_from_slice(&first);
        if hash(&summed) != u64_at(&head, 24) || &first[..key.len()] != key {
            return None;
        }
        let meta = &first[key.len()..key.len() + meta_len];
        let mut r = Rd::new(meta);
        let count = r.len();
        let mut sdks = Vec::with_capacity(count);
        for _ in 0..count {
            let id = r.u() as u32;
            let (short_name, name, reference) = (r.s(), r.s(), r.s());
            sdks.push(ExtensionSdk { id, short_name: short_name.into(), name: name.into(), reference: (!reference.is_empty()).then(|| reference.into()) });
        }
        let count = r.len();
        let sdk_strings = (0..count).map(|_| Arc::from(r.s())).collect();
        let read_u64s = |r: &mut Rd<'_>| -> Option<Vec<u64>> {
            let count = r.u() as usize;
            let raw = meta.get(r.at..r.at.checked_add(count.checked_mul(8)?)?)?;
            r.at += raw.len();
            Some(raw.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect())
        };
        let packages = read_u64s(&mut r)?;
        let root_pkgs = read_u64s(&mut r)?;
        let mut class_first_bytes = [0u64; 4];
        let raw_fb = meta.get(r.at..r.at.checked_add(4 * 8)?)?;
        r.at += raw_fb.len();
        for (dst, c) in class_first_bytes.iter_mut().zip(raw_fb.chunks_exact(8)) {
            *dst = u64::from_le_bytes(c.try_into().unwrap());
        }
        let mut class_simple_bloom = [0u64; 128];
        let raw_bl = meta.get(r.at..r.at.checked_add(128 * 8)?)?;
        r.at += raw_bl.len();
        for (dst, c) in class_simple_bloom.iter_mut().zip(raw_bl.chunks_exact(8)) {
            *dst = u64::from_le_bytes(c.try_into().unwrap());
        }
        if !r.ok() {
            return None;
        }
        let tables = &first[key.len() + meta_len..];
        let starts: Vec<u32> = (0..=BUCKETS).map(|i| u32_at(tables, i * 4)).collect();
        let sums = (0..BUCKETS).map(|i| u64_at(tables, (BUCKETS + 1) * 4 + i * 8)).collect();
        if starts[BUCKETS] as usize != n || starts.windows(2).any(|w| w[0] > w[1]) {
            return None;
        }
        Some(Open {
            bytes,
            sdks,
            sdk_strings,
            packages,
            root_pkgs,
            class_first_bytes,
            class_simple_bloom,
            starts,
            sums,
            index_at: HEADER + first_len,
            len,
            classes: (0..16).map(|_| RwLock::default()).collect(),
        })
    }

    fn read_class(&self, name: &str, counted: &std::sync::atomic::AtomicU64) -> Option<ClassRecord> {
        let h = hash(name.as_bytes());
        let b = (h >> 56) as usize;
        let (from, to) = (self.starts[b] as usize, self.starts[b + 1] as usize);
        let bucket = self.bytes.read(self.index_at + from * ENTRY, (to - from) * ENTRY, counted)?;
        if hash(&bucket) != self.sums[b] {
            return None;
        }
        for e in bucket.chunks_exact(ENTRY) {
            if u64_at(e, 0) != h {
                continue;
            }
            let (at, len) = (u32_at(e, 8) as usize, u32_at(e, 12) as usize);
            if len < 8 || at.checked_add(len)? > self.len {
                return None;
            }
            let record = self.bytes.read(at, len, counted)?;
            if hash(&record[8..]) != u64_at(&record, 0) {
                return None;
            }
            let mut r = Rd::new(&record[8..]);
            // Two names of one hash: the record says whose it is.
            if r.s() != name {
                continue;
            }
            let (since, deprecated, removed, sdks) = (r.version(), r.version(), r.version(), r.u() as u32);
            let count = r.len();
            let casts = (0..count).map(|_| (r.s().into(), r.version())).collect();
            let member_count = r.u() as usize;
            let members_at = at + len;
            if !r.ok() || sdks as usize > self.sdk_strings.len() || members_at.checked_add(member_count.checked_mul(MEMBER)?)? > self.len {
                return None;
            }
            return Some(ClassRecord { since, deprecated, removed, sdks, casts, members_at, member_count, probed: Mutex::default(), table: OnceLock::new() });
        }
        None
    }

    fn class(&self, owner: &str, counted: &std::sync::atomic::AtomicU64) -> Option<Arc<ClassRecord>> {
        let name = normalized(owner);
        let shard = &self.classes[(hash(name.as_bytes()) >> 60) as usize];
        if let Some(known) = shard.read().unwrap_or_else(|e| e.into_inner()).get(&*name) {
            return known.clone();
        }
        let found = self.read_class(&name, counted).map(Arc::new);
        shard.write().unwrap_or_else(|e| e.into_inner()).entry(name.into()).or_insert(found).clone()
    }

    fn info(&self, since: u16, deprecated: u16, removed: u16, sdks: u32) -> ApiInfo {
        let version = |v: u16| (v > 0).then_some(ApiVersion(v));
        ApiInfo { since: ApiVersion(since), sdks: (sdks > 0).then(|| self.sdk_strings[sdks as usize - 1].clone()), deprecated: version(deprecated), removed: version(removed) }
    }

    /// The levels of the member of `c` whose key hashes to `key`: `Ok(None)` if the class lists
    /// none, `Err` if the file cannot say.
    fn member_levels(&self, c: &ClassRecord, key: u64, counted: &std::sync::atomic::AtomicU64) -> Result<Option<u64>, ()> {
        if c.member_count == 0 {
            return Ok(None);
        }
        let many = {
            let probed = c.probed.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(&(_, found)) = probed.iter().find(|(k, _)| *k == key) {
                return Ok(found);
            }
            probed.len() >= PROBED
        };
        if many || c.table.get().is_some() {
            let table = c.table.get_or_init(|| {
                let raw = self.bytes.read(c.members_at, c.member_count * MEMBER, counted)?;
                raw.chunks_exact(MEMBER).map(member_entry).collect()
            });
            let table = table.as_ref().ok_or(())?;
            return Ok(table.binary_search_by_key(&key, |m| m.0).ok().map(|at| table[at].1));
        }
        // By halves, in the file.
        let (mut lo, mut hi) = (0, c.member_count);
        let mut found = None;
        while lo < hi {
            let mid = (lo + hi) / 2;
            let entry = self.bytes.read(c.members_at + mid * MEMBER, MEMBER, counted).ok_or(())?;
            let (k, levels) = member_entry(&entry).ok_or(())?;
            match k.cmp(&key) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => {
                    found = Some(levels);
                    break;
                }
            }
        }
        c.probed.lock().unwrap_or_else(|e| e.into_inner()).push((key, found));
        Ok(found)
    }

    fn member(&self, owner: &str, key: &str, counted: &std::sync::atomic::AtomicU64) -> Option<ApiInfo> {
        let c = self.class(owner, counted)?;
        Some(match self.member_levels(&c, hash(key.as_bytes()), counted).ok()? {
            Some(m) => {
                let sdks = (m >> 48) as u32;
                if sdks as usize > self.sdk_strings.len() {
                    return None;
                }
                self.info(m as u16, (m >> 16) as u16, (m >> 32) as u16, sdks)
            }
            // Not kept, or never heard of: the class's level, and no more is known.
            None => self.info(c.since, 0, 0, c.sdks),
        })
    }
}

/// lint's API database for one `api-versions.xml`. Nothing is read until something is asked.
pub struct ApiDb {
    xml: PathBuf,
    cache_dir: Option<PathBuf>,
    open: OnceLock<Option<Open>>,
    /// Bytes read from a compiled file, and whether this database compiled the XML.
    read: std::sync::atomic::AtomicU64,
    compiled: std::sync::atomic::AtomicBool,
}

impl ApiDb {
    /// The database of `xml` (an `api-versions.xml`), compiled into `cache_dir` if there is one.
    pub fn new(xml: &Path, cache_dir: Option<&Path>) -> ApiDb {
        ApiDb { xml: xml.to_path_buf(), cache_dir: cache_dir.map(Path::to_path_buf), open: OnceLock::new(), read: Default::default(), compiled: Default::default() }
    }

    /// The database of the SDK platform whose `android.jar` is on the classpath (the first, if
    /// there are several): `data/api-versions.xml` beside it. `None` when no entry is an
    /// `android.jar`; whether the file is there is found out when it is first asked.
    pub fn for_classpath(entries: &[PathBuf], cache_dir: Option<&Path>) -> Option<ApiDb> {
        let jar = entries.iter().find(|e| e.file_name().is_some_and(|n| n == "android.jar"))?;
        Some(ApiDb::new(&jar.parent()?.join("data").join("api-versions.xml"), cache_dir))
    }

    fn compile_now(&self, key: &[u8]) -> Option<Vec<u8>> {
        let xml = std::fs::read(&self.xml).ok()?;
        self.compiled.store(true, std::sync::atomic::Ordering::Relaxed);
        compile(&String::from_utf8_lossy(&xml), key)
    }

    /// The XML compiled in memory, for a run that keeps nothing. The last one made stays, for the
    /// other databases of this process, as long as the file is what it was made from. (A file
    /// written just before could change and look the same: that one is not kept.)
    fn compile_in_memory(&self) -> Option<Arc<Vec<u8>>> {
        use super::cached::{now_secs, FileStamp};
        type Made = (PathBuf, FileStamp, Arc<Vec<u8>>);
        static LAST: Mutex<Option<Made>> = Mutex::new(None);
        // Held while one is made, so that it is made once.
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        // Without a stamp (a file dated before 1970, say) nothing tells whether it changed.
        let Some(stamp) = FileStamp::of(&self.xml) else { return self.compile_now(b"").map(Arc::new) };
        if let Some((xml, of, image)) = &*last {
            if *xml == self.xml && *of == stamp {
                return Some(image.clone());
            }
        }
        let read_at = now_secs();
        let image = Arc::new(self.compile_now(b"")?);
        if !stamp.is_racy(read_at) {
            *last = Some((self.xml.clone(), stamp, image.clone()));
        }
        Some(image)
    }

    fn open(&self) -> Option<&Open> {
        self.open
            .get_or_init(|| {
                let Some(dir) = &self.cache_dir else { return Open::new(Bytes::Mem(self.compile_in_memory()?), b"", &self.read) };
                // The file is for this XML's verified content and this build of the program,
                // relocatable across SDK homes while keeping a cheap local fast-path.
                let digest = super::cached::single_file_verified_digest(dir, "api", &self.xml)?;
                let key = format!("{}\nsha256:{}\n", super::cached::build_id(), super::sha256::hex(&digest)).into_bytes();
                let path = dir.join(format!("api-{:016x}.bin", hash(&key)));
                if let Some(open) = File::open(&path).ok().and_then(|f| Open::new(Bytes::File(Mutex::new(f)), &key, &self.read)) {
                    return Some(open);
                }
                let image = self.compile_now(&key)?;
                // Written beside its place, then renamed into it: never half a file.
                if std::fs::create_dir_all(dir).is_ok() {
                    let mut tmp = path.as_os_str().to_owned();
                    tmp.push(format!(".{}.tmp", std::process::id()));
                    let tmp = PathBuf::from(tmp);
                    if File::create(&tmp).and_then(|mut f| f.write_all(&image)).and_then(|_| std::fs::rename(&tmp, &path)).is_err() {
                        let _ = std::fs::remove_file(&tmp);
                    }
                }
                Open::new(Bytes::Mem(Arc::new(image)), &key, &self.read)
            })
            .as_ref()
    }

    /// Whether there is a database to ask: the XML is there and reads.
    pub fn available(&self) -> bool {
        self.open().is_some()
    }

    /// A class, by any spelling of its name (`android/app/Notification$Builder`,
    /// `android.app.Notification.Builder`). `None`: not in the database (`ApiLookup` answers
    /// "unknown" then).
    pub fn class(&self, owner: &str) -> Option<ApiInfo> {
        let open = self.open()?;
        let c = open.class(owner, &self.read)?;
        Some(open.info(c.since, c.deprecated, c.removed, c.sdks))
    }

    /// A method of `owner` by name and descriptor (`"(Ljava/lang/String;I)V"`; the result's type
    /// does not count), a constructor as `<init>`. `None` if the class is not in the database;
    /// for a method the database does not list, the class's level and no deprecation or removal.
    pub fn method(&self, owner: &str, name: &str, desc: &str) -> Option<ApiInfo> {
        let args = desc.rfind(')').map_or(desc, |i| &desc[..=i]);
        self.open()?.member(owner, &normalized(&format!("{name}{args}")), &self.read)
    }

    /// A field of `owner`; as `method`.
    pub fn field(&self, owner: &str, name: &str) -> Option<ApiInfo> {
        self.open()?.member(owner, &normalized(name), &self.read)
    }

    /// Since when a `from` can be cast to `to` (`ApiLookup.getValidCastVersions`): the level
    /// `to` became a supertype of `from` at, if that was after `from` itself; else `from`'s own
    /// level. `None` if either is not in the database. (Neither deprecation nor removal.)
    pub fn valid_cast(&self, from: &str, to: &str) -> Option<ApiInfo> {
        let open = self.open()?;
        let c = open.class(from, &self.read)?;
        open.class(to, &self.read)?;
        let to = normalized(to);
        Some(match c.casts.iter().find(|(n, _)| **n == *to) {
            Some((_, level)) => open.info(*level, 0, 0, 0),
            None => open.info(c.since, 0, 0, c.sdks),
        })
    }

    /// Whether the database has classes directly in `package`.
    pub fn has_package(&self, package: &str) -> bool {
        self.open().is_some_and(|o| o.packages.binary_search(&hash(normalized(package).as_bytes())).is_ok())
    }

    /// Whether the database has any class whose top-level package segment matches `fq`'s (e.g.
    /// `"android"`, `"java"`, `"javax"`, `"dalvik"`, `"org"`). Fast O(log 8) pre-filter.
    #[inline]
    pub fn has_root_package(&self, fq: &str) -> bool {
        let root = match fq.split_once('.') {
            Some((r, _)) => r,
            None => "",
        };
        self.open().is_some_and(|o| o.root_pkgs.binary_search(&hash(root.as_bytes())).is_ok())
    }

    /// Whether the database may contain any class (top-level or nested) with this simple name.
    /// Zero false negatives; rejects non-matching first bytes and bloom misses in O(1).
    #[inline]
    pub fn has_class_simple(&self, simple: &str) -> bool {
        let Some(o) = self.open() else { return false };
        let bytes = simple.as_bytes();
        let Some(&b0) = bytes.first() else { return false };
        if (o.class_first_bytes[(b0 >> 6) as usize] & (1u64 << (b0 & 63))) == 0 {
            return false;
        }
        let bit = (hash(bytes) & 8191) as usize;
        (o.class_simple_bloom[bit >> 6] & (1u64 << (bit & 63))) != 0
    }

    /// The extension SDKs the file declares.
    pub fn extension_sdks(&self) -> &[ExtensionSdk] {
        self.open().map_or(&[], |o| &o.sdks)
    }

    /// Bytes read from the compiled file so far, and whether this database compiled the XML: not if
    /// a kept file, or what another database of the process compiled, had the answers.
    pub fn stats(&self) -> (u64, bool) {
        (self.read.load(std::sync::atomic::Ordering::Relaxed), self.compiled.load(std::sync::atomic::Ordering::Relaxed))
    }

    #[cfg(test)]
    pub(crate) fn compile_for_test(xml: &str) -> Option<Vec<u8>> {
        compile(xml, b"")
    }
}
