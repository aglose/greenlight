//! What Android means by a resource, a folder configuration and a reference; what a Kotlin file
//! imports; and the facts every project check shares.
//!
//! greenlight has no compiler and no classpath. Where lint resolves a call to its declaration, a
//! greenlight check goes by what the file itself says: its package, its imports, the names it uses.
//! `refers_to` is that question; a check built on it is right wherever the code is written the
//! usual way (imported, unqualified or fully qualified), and says so in its notes where it is not.

use crate::kotlin::{KtFile, K, T};
use crate::project::{class_flags, core, res_flags};
use crate::rules::{Sink, XmlKind, CORE};
use crate::xml::XmlFile;

// --- resource folders -------------------------------------------------------------------------

/// The type and configuration of a resource folder name: `values-es-rMX` is (`values`, `es-rMX`).
pub fn split_folder(folder: &str) -> (&str, &str) {
    match folder.find('-') {
        Some(i) => (&folder[..i], &folder[i + 1..]),
        None => (folder, ""),
    }
}

/// The locale of a folder configuration, as lint names it: `es`, `es-rMX`, `b+sr+Latn`; `None`
/// when the configuration has no language qualifier (`night`, `v21`, `land`).
pub fn locale_of(config: &str) -> Option<&str> {
    if config.is_empty() {
        return None;
    }
    if let Some(rest) = config.strip_prefix("b+") {
        let end = rest.find('-').map(|i| i + 2).unwrap_or(config.len());
        return Some(&config[..end]);
    }
    let mut parts = config.split('-');
    let mut first = parts.next()?;
    let mut start = 0;
    // An optional mobile country/network code comes before the language.
    while first.starts_with("mcc") || first.starts_with("mnc") {
        start += first.len() + 1;
        first = parts.next()?;
    }
    // `car` is a UI mode, not a language; every other two- or three-letter qualifier is one.
    let is_lang = (first.len() == 2 || first.len() == 3) && first.bytes().all(|b| b.is_ascii_lowercase()) && first != "car";
    if !is_lang {
        return None;
    }
    let mut end = start + first.len();
    if let Some(region) = parts.next() {
        let b = region.as_bytes();
        if b.len() == 3 && b[0] == b'r' && b[1..].iter().all(|c| c.is_ascii_uppercase()) {
            end += 1 + region.len();
        }
    }
    Some(&config[start..end])
}

/// The language of a locale: `es` of `es-rMX`, `sr` of `b+sr+Latn`.
pub fn language_of(locale: &str) -> &str {
    if let Some(rest) = locale.strip_prefix("b+") {
        return rest.split('+').next().unwrap_or(rest);
    }
    locale.split('-').next().unwrap_or(locale)
}

/// The resource type a folder holds (`drawable` for `drawable-hdpi`), as lint's `ResourceFolderType`
/// names it.
pub fn xml_kind_of(folder_type: &str) -> XmlKind {
    match folder_type {
        "layout" => XmlKind::Layout,
        "values" => XmlKind::Values,
        "drawable" => XmlKind::Drawable,
        "mipmap" => XmlKind::Mipmap,
        "menu" => XmlKind::Menu,
        "xml" => XmlKind::Xml,
        "navigation" => XmlKind::Navigation,
        "color" => XmlKind::Color,
        "anim" => XmlKind::Anim,
        "animator" => XmlKind::Animator,
        "transition" => XmlKind::Transition,
        "font" => XmlKind::Font,
        "raw" => XmlKind::Raw,
        "interpolator" => XmlKind::Interpolator,
        _ => XmlKind::Other,
    }
}

/// The name of the resource a file defines, from its file name (`SdkUtils.fileNameToResourceName`):
/// everything before the last dot, or before `.9.png`; `a.b.png` is the resource `a.b`.
pub fn resource_name(file_name: &str) -> &str {
    // `SdkUtils.fileNameToResourceName`: up to `.9.png`, else up to the last dot; a name whose
    // only dot is its first character, and `.9.png` itself, are kept whole.
    match file_name.rfind('.') {
        None | Some(0) => file_name,
        Some(_) if file_name.ends_with(".9.png") => {
            if file_name.len() > 6 {
                &file_name[..file_name.len() - 6]
            } else {
                file_name
            }
        }
        Some(dot) => &file_name[..dot],
    }
}

/// The resource type an element of a values file defines (`string-array` defines an `array`),
/// or `None` for elements that define nothing (`eat-comment`, `public`, `skip`).
pub fn value_type<'a>(f: &XmlFile<'a>, e: u32) -> Option<&'a [u8]> {
    let name = f.name(e);
    Some(match name {
        b"string" | b"plurals" | b"color" | b"dimen" | b"bool" | b"integer" | b"style" | b"attr" | b"id" | b"drawable" | b"fraction" | b"font"
        | b"layout" | b"menu" | b"anim" | b"animator" | b"mipmap" | b"raw" | b"xml" | b"transition" | b"interpolator" | b"navigation" => name,
        b"string-array" | b"integer-array" | b"array" => b"array",
        b"declare-styleable" => b"styleable",
        b"item" => f.attr_str(e, b"type")?,
        _ => return None,
    })
}

// --- resource references ----------------------------------------------------------------------

/// A reference to a resource as written in XML: `@string/app_name`, `@+id/title`,
/// `@android:color/white`, `?attr/colorPrimary`, `?colorPrimary`, `?android:attr/textColor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResRef<'a> {
    /// `?…`: a theme attribute.
    pub theme: bool,
    /// `@+…`: creates the id if it does not exist.
    pub create: bool,
    /// The package before the colon (`android`), or empty.
    pub package: &'a [u8],
    pub ty: &'a [u8],
    pub name: &'a [u8],
}

impl ResRef<'_> {
    pub fn is_framework(&self) -> bool {
        self.package == b"android"
    }
}

/// A resource reference as lint's `ResourceUrl.parse` reads one: `@type/name`, `@+id/name`,
/// `@pkg:type/name`, `@*pkg:type/name`, `?attr/name`, `?name`. Its quirks are kept: the type and
/// the package are looked for in either order (`@string/a:b` is package `a`, name `b`), the name is
/// whatever follows (not validated), and the type must be one lint knows (`@foo/x` is `None`, as
/// are `@null`, `@empty` and data binding expressions).
pub fn parse_ref(v: &[u8]) -> Option<ResRef<'_>> {
    let n = v.len();
    let (mut i, theme, create) = match *v.first()? {
        b'?' => (1, true, false),
        b'@' => {
            if n == 1 {
                return None;
            }
            if v[1] == b'+' {
                (2, false, true)
            } else {
                (1, false, false)
            }
        }
        _ => return None,
    };
    if i == n {
        return None;
    }
    if v[i] == b'*' {
        i += 1;
    }
    const NONE: usize = usize::MAX;
    let mut token = i;
    let (mut type_begin, mut type_end) = (NONE, NONE);
    let (mut ns_begin, mut ns_end) = (NONE, NONE);
    while (type_begin == NONE || ns_begin == NONE) && i < n {
        match v[i] {
            b'/' if type_begin == NONE => {
                type_begin = token;
                type_end = i;
                token = i + 1;
            }
            b':' if ns_begin == NONE => {
                ns_begin = token;
                ns_end = i;
                if ns_begin == ns_end {
                    return None;
                }
                token = i + 1;
            }
            b'[' => {
                let mut c = b'[';
                while c != b']' && i < n - 1 {
                    i += 1;
                    c = v[i];
                }
            }
            _ => {}
        }
        i += 1;
    }
    if n <= token {
        return None;
    }
    let ty: &[u8] = if type_begin != NONE && type_end > type_begin {
        let t = &v[type_begin..type_end];
        if !is_url_type(t) {
            return None;
        }
        t
    } else if theme {
        b"attr"
    } else {
        return None;
    };
    let package = if ns_begin != NONE && ns_begin < ns_end { &v[ns_begin..ns_end] } else { &v[..0] };
    Some(ResRef { theme, create, package, ty, name: &v[token..] })
}

/// `ResourceType.fromXmlValue` accepts it: a type of `R` other than `styleable`, or one of the
/// pseudo types `sample`, `_aapt`, `overlayable`, `macro`.
fn is_url_type(t: &[u8]) -> bool {
    matches!(
        t,
        b"anim" | b"animator" | b"array" | b"attr" | b"bool" | b"color" | b"dimen" | b"drawable" | b"font" | b"fraction" | b"id" | b"integer"
            | b"interpolator" | b"layout" | b"menu" | b"mipmap" | b"navigation" | b"plurals" | b"raw" | b"string" | b"style" | b"transition"
            | b"xml" | b"sample" | b"_aapt" | b"overlayable" | b"macro"
    )
}

/// A resource name as it appears as a field of `R`: `.`, `-` and `:` become `_`.
pub fn field_name(name: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    if name.iter().any(|&b| b == b'.' || b == b'-' || b == b':') {
        std::borrow::Cow::Owned(name.iter().map(|&b| if b == b'.' || b == b'-' || b == b':' { b'_' } else { b }).collect())
    } else {
        std::borrow::Cow::Borrowed(name)
    }
}

// --- what a Kotlin file imports ---------------------------------------------------------------

/// The file's package name (empty if it declares none).
pub fn package_name<'a>(f: &KtFile<'a>) -> &'a [u8] {
    let Some(p) = f.tree.child(0, K::PackageDirective) else { return b"" };
    // From after the `package` keyword (modifiers or annotations may come before it in invalid
    // code) to the last token that is not the `;` the compiler's directive takes in.
    let r = f.tok_range(p);
    let Some(kw) = r.clone().find(|&i| f.tok(i).kind == T::Package) else { return b"" };
    let mut end = r.end;
    while end > kw + 1 && f.tok(end - 1).kind == T::Semi {
        end -= 1;
    }
    if end <= kw + 1 {
        return b"";
    }
    &f.src[f.tok(kw + 1).start as usize..f.tok(end - 1).end as usize]
}

#[derive(Clone, Copy, Debug)]
pub struct Import<'a> {
    pub node: u32,
    /// The imported name without `import`, `.*` or alias: `android.util.Log`.
    pub path: &'a [u8],
    pub alias: Option<&'a [u8]>,
    /// `import a.b.*`.
    pub star: bool,
}

impl<'a> Import<'a> {
    /// The last segment of the path: `Log` of `android.util.Log`.
    pub fn last(&self) -> &'a [u8] {
        match self.path.iter().rposition(|&b| b == b'.') {
            Some(i) => &self.path[i + 1..],
            None => self.path,
        }
    }

    /// The name the import brings into the file: its alias, else its last segment.
    pub fn local_name(&self) -> &'a [u8] {
        self.alias.unwrap_or_else(|| self.last())
    }
}

pub fn imports<'a, 'f>(f: &'f KtFile<'a>) -> impl Iterator<Item = Import<'a>> + 'f {
    let src: &'a [u8] = f.src;
    f.import_table().iter().map(move |s| Import {
        node: s.node,
        path: &src[s.path.0 as usize..s.path.1 as usize],
        alias: s.alias.map(|(a, b)| &src[a as usize..b as usize]),
        star: s.star,
    })
}

/// An `Import` as byte offsets into the file's source, so that `KtFile` can keep the table
/// without a lifetime to be invariant in.
#[derive(Clone, Copy, Debug)]
pub struct ImportSpan {
    node: u32,
    path: (u32, u32),
    alias: Option<(u32, u32)>,
    star: bool,
}

/// Cached imports of a file: the ordered spans plus O(1) hash indices for `imported`,
/// `resolves_to`, `has_import`, and `imports_from`.
pub struct ImportTable {
    pub(crate) spans: Vec<ImportSpan>,
    /// `name_hash(local_name)` -> first matching index in `spans`, or `u32::MAX` on hash collision.
    by_name: crate::sem::fx::FxMap<u64, u32>,
    /// Byte spans of star-import paths (`import a.b.*` -> `a.b`).
    stars: Vec<(u32, u32)>,
    /// Byte spans of paths hidden by an aliased import (`import a.Foo as Bar` -> `a.Foo`).
    aliased_paths: Vec<(u32, u32)>,
}

/// The file's import directives, read from its tree (`KtFile::import_table` keeps them).
pub fn read_imports(f: &KtFile) -> ImportTable {
    let base = f.src.as_ptr() as usize;
    let at = |s: &[u8]| {
        let start = s.as_ptr() as usize - base;
        (start as u32, (start + s.len()) as u32)
    };
    let mut spans: Vec<ImportSpan> = Vec::new();
    let mut by_name: crate::sem::fx::FxMap<u64, u32> = crate::sem::fx::FxMap::default();
    let mut stars: Vec<(u32, u32)> = Vec::new();
    let mut aliased_paths: Vec<(u32, u32)> = Vec::new();
    for i in imports_uncached(f) {
        let idx = spans.len() as u32;
        let path_span = at(i.path);
        if i.star {
            stars.push(path_span);
        } else {
            if i.alias.is_some() {
                aliased_paths.push(path_span);
            }
            let h = crate::rules::name_hash(i.local_name());
            match by_name.entry(h) {
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(idx);
                }
                std::collections::hash_map::Entry::Occupied(mut e) => {
                    // Only mark collision if a DIFFERENT local name shares the same 64-bit hash;
                    // duplicate imports of the same local name keep the first one (matching `find`).
                    let prev = *e.get();
                    if prev != u32::MAX {
                        let ps = spans[prev as usize];
                        let prev_local = match ps.alias {
                            Some((a, b)) => &f.src[a as usize..b as usize],
                            None => {
                                let p = &f.src[ps.path.0 as usize..ps.path.1 as usize];
                                match p.iter().rposition(|&b| b == b'.') {
                                    Some(k) => &p[k + 1..],
                                    None => p,
                                }
                            }
                        };
                        if prev_local != i.local_name() {
                            *e.get_mut() = u32::MAX;
                        }
                    }
                }
            }
        }
        spans.push(ImportSpan { node: i.node, path: path_span, alias: i.alias.map(at), star: i.star });
    }
    ImportTable { spans, by_name, stars, aliased_paths }
}

impl ImportTable {
    #[inline]
    pub(crate) fn lookup<'a>(&self, src: &'a [u8], simple: &[u8]) -> Option<&'a [u8]> {
        let &idx = self.by_name.get(&crate::rules::name_hash(simple))?;
        if idx != u32::MAX {
            let s = self.spans[idx as usize];
            let local = match s.alias {
                Some((a, b)) => &src[a as usize..b as usize],
                None => {
                    let p = &src[s.path.0 as usize..s.path.1 as usize];
                    match p.iter().rposition(|&b| b == b'.') {
                        Some(k) => &p[k + 1..],
                        None => p,
                    }
                }
            };
            return (local == simple).then(|| &src[s.path.0 as usize..s.path.1 as usize]);
        }
        for s in &self.spans {
            if s.star {
                continue;
            }
            let local = match s.alias {
                Some((a, b)) => &src[a as usize..b as usize],
                None => {
                    let p = &src[s.path.0 as usize..s.path.1 as usize];
                    match p.iter().rposition(|&b| b == b'.') {
                        Some(k) => &p[k + 1..],
                        None => p,
                    }
                }
            };
            if local == simple {
                return Some(&src[s.path.0 as usize..s.path.1 as usize]);
            }
        }
        None
    }
}

fn imports_uncached<'a, 'f>(f: &'f KtFile<'a>) -> impl Iterator<Item = Import<'a>> + 'f {
    let list = f.tree.child(0, K::ImportList);
    let range = match list {
        Some(l) => f.tree.descendants(l),
        None => 0..0,
    };
    let src: &'a [u8] = f.src;
    range.filter(move |&n| f.tree.k(n) == K::ImportDirective).filter_map(move |n| {
        let r = f.tok_range(n);
        // import a . b . C [. *] [as D]
        let mut i = r.start + 1;
        if i >= r.end {
            return None;
        }
        let start = f.tok(i).start;
        let mut end = f.tok(i).end;
        let mut star = false;
        let mut alias = None;
        i += 1;
        while i < r.end {
            let t = f.tok(i);
            match t.kind {
                T::Dot => {}
                // The compiler's directive takes in a `;` that ends it.
                T::Semi => break,
                T::Mul => star = true,
                T::As => {
                    if i + 1 < r.end {
                        alias = Some(f.tok_text(i + 1));
                    }
                    break;
                }
                _ => end = t.end,
            }
            i += 1;
        }
        Some(Import { node: n, path: &src[start as usize..end as usize], alias, star })
    })
}

/// The fully qualified name an unqualified name stands for, going by the file's explicit imports.
#[inline]
pub fn imported<'a>(f: &KtFile<'a>, simple: &[u8]) -> Option<&'a [u8]> {
    f.import_index().lookup(f.src, simple)
}

/// The packages every Kotlin file imports with `*` on the JVM (`JvmPlatformAnalyzerServices`):
/// `java.lang.*` with the lowest priority of all, the others below star imports for functions
/// and values (and below them for types too, except `BUILTIN_CLASSIFIERS`).
pub const DEFAULT_IMPORTS: &[&str] = &[
    "kotlin",
    "kotlin.annotation",
    "kotlin.collections",
    "kotlin.comparisons",
    "kotlin.io",
    "kotlin.ranges",
    "kotlin.sequences",
    "kotlin.text",
    "kotlin.jvm",
    "java.lang",
];

/// The compiler's built-in classifiers. As a type, such a name means the built-in even where a
/// `*` import brings in a class of the same name (measured with kotlinc 2.4: `import foo.*` with a
/// `foo.IntRange` leaves `IntRange` `kotlin.ranges.IntRange`, while a `foo.Pair` wins over
/// `kotlin.Pair`).
pub(crate) const BUILTIN_CLASSIFIERS: &[(&str, &str)] = &[
    ("Annotation", "kotlin"), ("AnnotationRetention", "kotlin.annotation"), ("AnnotationTarget", "kotlin.annotation"), ("Any", "kotlin"),
    ("Array", "kotlin"), ("Boolean", "kotlin"), ("BooleanArray", "kotlin"), ("BooleanIterator", "kotlin.collections"), ("Byte", "kotlin"),
    ("ByteArray", "kotlin"), ("ByteIterator", "kotlin.collections"), ("Char", "kotlin"), ("CharArray", "kotlin"),
    ("CharIterator", "kotlin.collections"), ("CharProgression", "kotlin.ranges"), ("CharRange", "kotlin.ranges"), ("CharSequence", "kotlin"),
    ("Cloneable", "kotlin"), ("ClosedRange", "kotlin.ranges"), ("Collection", "kotlin.collections"), ("Comparable", "kotlin"),
    ("ContextFunctionTypeParams", "kotlin"), ("Deprecated", "kotlin"), ("DeprecatedSinceKotlin", "kotlin"), ("DeprecationLevel", "kotlin"),
    ("Double", "kotlin"), ("DoubleArray", "kotlin"), ("DoubleIterator", "kotlin.collections"), ("DslMarker", "kotlin"), ("Enum", "kotlin"),
    ("ExperimentalStdlibApi", "kotlin"), ("ExperimentalSubclassOptIn", "kotlin"), ("ExtensionFunctionType", "kotlin"), ("Float", "kotlin"),
    ("FloatArray", "kotlin"), ("FloatIterator", "kotlin.collections"), ("Function", "kotlin"), ("IgnorableReturnValue", "kotlin"), ("Int", "kotlin"),
    ("IntArray", "kotlin"), ("IntIterator", "kotlin.collections"), ("IntProgression", "kotlin.ranges"), ("IntRange", "kotlin.ranges"),
    ("Iterable", "kotlin.collections"), ("Iterator", "kotlin.collections"), ("List", "kotlin.collections"), ("ListIterator", "kotlin.collections"),
    ("Long", "kotlin"), ("LongArray", "kotlin"), ("LongIterator", "kotlin.collections"), ("LongProgression", "kotlin.ranges"),
    ("LongRange", "kotlin.ranges"), ("Map", "kotlin.collections"), ("MustBeDocumented", "kotlin.annotation"), ("MustUseReturnValues", "kotlin"),
    ("MutableCollection", "kotlin.collections"), ("MutableIterable", "kotlin.collections"), ("MutableIterator", "kotlin.collections"),
    ("MutableList", "kotlin.collections"), ("MutableListIterator", "kotlin.collections"), ("MutableMap", "kotlin.collections"),
    ("MutableSet", "kotlin.collections"), ("Number", "kotlin"), ("OpenEndRange", "kotlin.ranges"), ("OptIn", "kotlin"), ("ParameterName", "kotlin"),
    ("PublishedApi", "kotlin"), ("Repeatable", "kotlin.annotation"), ("ReplaceWith", "kotlin"), ("RequiresOptIn", "kotlin"),
    ("Retention", "kotlin.annotation"), ("Set", "kotlin.collections"), ("Short", "kotlin"), ("ShortArray", "kotlin"),
    ("ShortIterator", "kotlin.collections"), ("SinceKotlin", "kotlin"), ("String", "kotlin"), ("SubclassOptInRequired", "kotlin"),
    ("Suppress", "kotlin"), ("Target", "kotlin.annotation"), ("Throwable", "kotlin"), ("Unit", "kotlin"), ("UnsafeVariance", "kotlin"),
];

fn split_fq(fq: &[u8]) -> (&[u8], &[u8]) {
    match fq.iter().rposition(|&b| b == b'.') {
        Some(i) => (&fq[..i], &fq[i + 1..]),
        None => (&fq[..0], fq),
    }
}

/// How the compiler resolves a simple name at a file's top level, highest priority first:
/// explicit imports (by name or alias), declarations of the file's own package, star imports,
/// then the default imports; for a type, built-in classifiers come before star imports. An
/// aliased import of a declaration hides its own simple name from everything but explicit imports
/// (`import a.Foo as Bar`: `Foo` is no longer `a.Foo`, not even in package `a` or through
/// `import a.*`). greenlight cannot know what other packages declare, so a star import of another
/// package, or the file's package, is taken not to declare the name.
fn resolves_to(f: &KtFile, simple: &[u8], fq: &str, as_type: bool) -> bool {
    let fq_bytes = fq.as_bytes();
    let (pkg, last) = split_fq(fq_bytes);
    let table = f.import_index();
    let src = f.src;
    if let Some(path) = table.lookup(src, simple) {
        return path == fq_bytes;
    }
    if simple != last {
        return false;
    }
    if !table.aliased_paths.is_empty()
        && table.aliased_paths.iter().any(|&(a, b)| &src[a as usize..b as usize] == fq_bytes)
    {
        return false;
    }
    if package_name(f) == pkg {
        return true;
    }
    if as_type {
        // A built-in name is the built-in, whatever a star import brings.
        if let Ok(simple_str) = std::str::from_utf8(simple) {
            if let Some(&(_, p)) = BUILTIN_CLASSIFIERS.iter().find(|(n, _)| *n == simple_str) {
                return p.as_bytes() == pkg;
            }
        }
    }
    table.stars.iter().any(|&(a, b)| &src[a as usize..b as usize] == pkg)
        || DEFAULT_IMPORTS.iter().any(|d| d.as_bytes() == pkg)
}

/// Whether the unqualified name `simple`, used in this file as a function, a property or a
/// constructor call, can be the declaration with the fully qualified name `fq`
/// (`android.util.Log`): see `resolves_to` for the order. An explicit import of the same simple
/// name from elsewhere rules it out.
pub fn refers_to(f: &KtFile, simple: &[u8], fq: &str) -> bool {
    resolves_to(f, simple, fq, false)
}

/// `refers_to` for a name used as a type (a type reference, a supertype, an annotation), where the
/// compiler's built-in classifiers win over star imports.
pub fn refers_to_type(f: &KtFile, simple: &[u8], fq: &str) -> bool {
    resolves_to(f, simple, fq, true)
}

/// Whether the file imports this fully qualified name, by name or through a `*` import of its
/// package, or (for a declaration in one of `DEFAULT_IMPORTS`) without importing it at all.
pub fn has_import(f: &KtFile, fq: &str) -> bool {
    let fqb = fq.as_bytes();
    let (pkg, last) = split_fq(fqb);
    let table = f.import_index();
    let src = f.src;
    if table.lookup(src, last) == Some(fqb) {
        return true;
    }
    if !table.aliased_paths.is_empty()
        && table.aliased_paths.iter().any(|&(a, b)| &src[a as usize..b as usize] == fqb)
    {
        return true;
    }
    // Fallback if two non-star imports had the same local name `last` (rare: shadowed earlier).
    if table.spans.iter().any(|s| !s.star && &src[s.path.0 as usize..s.path.1 as usize] == fqb) {
        return true;
    }
    table.stars.iter().any(|&(a, b)| &src[a as usize..b as usize] == pkg)
        || DEFAULT_IMPORTS.iter().any(|d| d.as_bytes() == pkg)
}

/// Whether any import of the file starts with this package prefix (`androidx.compose.`).
pub fn imports_from(f: &KtFile, prefix: &str) -> bool {
    let pb = prefix.as_bytes();
    let src = f.src;
    f.import_table().iter().any(|s| src[s.path.0 as usize..s.path.1 as usize].starts_with(pb))
}

// --- the shared facts -------------------------------------------------------------------------

/// The quantity bit of a `<plurals>` item, for `res_flags::QUANTITY_SHIFT`.
pub fn quantity_bit(q: &[u8]) -> u64 {
    let i = match q {
        b"zero" => 0,
        b"one" => 1,
        b"two" => 2,
        b"few" => 3,
        b"many" => 4,
        b"other" => 5,
        _ => return 0,
    };
    1 << (res_flags::QUANTITY_SHIFT + i)
}

pub const QUANTITIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// The resources an XML file defines and uses.
pub(crate) fn collect_xml(f: &XmlFile, out: &mut Sink) {
    let (folder_type, config) = split_folder(f.folder());
    let in_res = f.kind != XmlKind::Manifest;
    if in_res && f.kind != XmlKind::Values {
        // The file itself is a resource.
        let file_name = f.path.rsplit('/').next().unwrap_or(f.path);
        out.fact_as(CORE, core::RES_DEF, u32::MAX, 0, folder_type.as_bytes(), resource_name(file_name).as_bytes(), config.as_bytes(), res_flags::FILE);
    }
    let values = f.kind == XmlKind::Values;
    for e in f.elems() {
        let el = f.elem(e);
        if values && el.depth == 1 {
            if let (Some(ty), Some(name)) = (value_type(f, e), f.attr(e, b"name")) {
                let mut flags = 0;
                if f.attr_str(e, b"translatable") == Some(b"false") {
                    flags |= res_flags::NOT_TRANSLATABLE;
                }
                if ty == b"plurals" {
                    for item in f.children(e) {
                        if let Some(q) = f.attr_str(item, b"quantity") {
                            flags |= quantity_bit(q);
                        }
                    }
                }
                out.fact_as(CORE, core::RES_DEF, e, name.name_start, ty, &f.value(name), config.as_bytes(), flags);
                if ty == b"styleable" {
                    for item in f.children(e) {
                        if f.name(item) == b"attr" {
                            if let Some(n) = f.attr(item, b"name") {
                                let v = f.value(n);
                                let v: &[u8] = &v;
                                if !v.starts_with(b"android:") {
                                    out.fact_as(CORE, core::RES_DEF, item, n.name_start, b"attr", v, config.as_bytes(), 0);
                                }
                            }
                        }
                    }
                }
                if ty == b"style" {
                    if let Some(parent) = f.value_of(e, b"parent") {
                        let parent: &[u8] = &parent;
                        let p = parent.strip_prefix(b"@style/").unwrap_or(parent);
                        if !p.is_empty() && !p.starts_with(b"@") && !p.starts_with(b"android:") && !p.starts_with(b"?") {
                            out.fact_as(CORE, core::RES_REF, e, el.start, b"style", p, b"", 0);
                        }
                    }
                }
            }
        }
        for a in f.attrs(e) {
            let raw = f.attr_value(a);
            if raw.len() > 1 && (raw[0] == b'@' || raw[0] == b'?' || raw[0] == b'&') {
                let v = f.value(a);
                if let Some(r) = parse_ref(&v) {
                    // Only ids are created by `@+`; `@+string/x` refers to the string.
                    if r.create && r.ty == b"id" {
                        out.fact_as(CORE, core::RES_DEF, e, a.name_start, r.ty, r.name, config.as_bytes(), res_flags::INLINE_ID);
                    } else {
                        out.fact_as(CORE, core::RES_REF, e, a.value_start, r.ty, r.name, b"", r.is_framework() as u64);
                    }
                }
            }
        }
        if !el.has_child_elems && el.content_end > el.open_end {
            let content = f.text_content(e);
            let t = java_trim(&content);
            if t.len() > 1 && (t[0] == b'@' || t[0] == b'?') {
                if let Some(r) = parse_ref(t) {
                    out.fact_as(CORE, core::RES_REF, e, el.open_end, r.ty, r.name, b"", r.is_framework() as u64);
                }
            }
        }
    }
}

/// Java's `String.trim()`: everything up to and including U+0020 goes from both ends.
pub fn java_trim(mut t: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = t {
        if *first <= b' ' {
            t = rest;
        } else {
            break;
        }
    }
    while let [rest @ .., last] = t {
        if *last <= b' ' {
            t = rest;
        } else {
            break;
        }
    }
    t
}

/// What a Gradle build script says about its module, as `GRADLE_*` facts: the plugins it applies
/// (`id("…")`, `alias(libs.plugins.…)`, `kotlin("…")` inside `plugins { }`), the modules it
/// depends on (`project(":x")`, `projects.x.y`), literal SDK levels (`minSdk = 24`,
/// `minSdkVersion(24)`, `targetSdk`, `compileSdk`), the `resourceConfigurations`, whether it
/// moves a manifest and whether a library has resources, read from the syntax tree.
pub(crate) fn collect_gradle(f: &KtFile, out: &mut Sink) {
    let tree = f.tree;
    let in_block = |n: u32, name: &[u8]| -> bool {
        // Inside the lambda of a call named `name` (`plugins { … }`).
        let mut p = tree.parent_of(n);
        while let Some(a) = p {
            if tree.k(a) == K::Call && crate::rules::psi::callee_name(f, a) == Some(name) && tree.child(a, K::LambdaArgument).is_some() {
                return true;
            }
            p = tree.parent_of(a);
        }
        false
    };
    let first_string = |call: u32| -> Option<&[u8]> {
        let arg = crate::rules::psi::value_args(f, call).next()?;
        let e = crate::rules::psi::arg_expression(f, arg)?;
        crate::rules::psi::plain_string(f, e)
    };
    let int_of = |e: u32| -> Option<u64> {
        let e = crate::rules::psi::deparenthesize(f, e);
        if tree.k(e) != K::IntConst {
            return None;
        }
        std::str::from_utf8(f.text(e)).ok()?.replace('_', "").parse().ok()
    };
    const SDKS: [(&[u8], &[u8]); 6] =
        [(b"minSdk", b"minSdk"), (b"minSdkVersion", b"minSdk"), (b"targetSdk", b"targetSdk"), (b"targetSdkVersion", b"targetSdk"), (b"compileSdk", b"compileSdk"), (b"compileSdkVersion", b"compileSdk")];
    for n in 0..tree.len() {
        match tree.k(n) {
            K::Call => {
                let Some(name) = crate::rules::psi::callee_name(f, n) else { continue };
                match name {
                    b"id" | b"kotlin" | b"alias" if in_block(n, b"plugins") && !applied_false(f, n) => {
                        if name == b"alias" {
                            if let Some(arg) = crate::rules::psi::value_args(f, n).next() {
                                if let Some(e) = crate::rules::psi::arg_expression(f, arg) {
                                    out.fact_as(CORE, core::GRADLE_PLUGIN, n, f.span(n).0, f.text(e), b"", b"", 0);
                                }
                            }
                        } else if let Some(id) = first_string(n) {
                            if name == b"kotlin" {
                                let mut full = b"org.jetbrains.kotlin.".to_vec();
                                full.extend_from_slice(id);
                                out.fact_as(CORE, core::GRADLE_PLUGIN, n, f.span(n).0, &full, b"", b"", 0);
                            } else {
                                out.fact_as(CORE, core::GRADLE_PLUGIN, n, f.span(n).0, id, b"", b"", 0);
                            }
                        }
                    }
                    b"proguardFiles" | b"proguardFile" | b"setProguardFiles" | b"consumerProguardFiles" | b"consumerProguardFile" | b"setConsumerProguardFiles" => {
                        if !in_debug_variant(f, n) {
                            continue;
                        }
                        let flag: &[u8] = if name.starts_with(b"consumer") || name == b"setConsumerProguardFiles" { b"consumer" } else { b"" };
                        let mut paths = Vec::new();
                        for arg in crate::rules::psi::value_args(f, n) {
                            if let Some(e) = crate::rules::psi::arg_expression(f, arg) {
                                proguard_paths(f, e, &mut paths);
                            }
                        }
                        for p in paths {
                            out.fact_as(CORE, core::GRADLE_PROGUARD, n, f.span(n).0, p, flag, b"", 0);
                        }
                    }
                    b"project" => {
                        // configuration(project(":x")) inside `dependencies { }`.
                        let Some(path) = first_string(n) else { continue };
                        if !in_block(n, b"dependencies") {
                            continue;
                        }
                        let conf = enclosing_call_name(f, n).unwrap_or(b"");
                        out.fact_as(CORE, core::GRADLE_DEPENDENCY, n, f.span(n).0, conf, path, b"", 0);
                    }
                    b"resConfig" | b"resConfigs" => res_configs(f, n, true, out),
                    _ => {
                        if let Some(&(_, key)) = SDKS.iter().find(|(k, _)| *k == name) {
                            if let Some(arg) = crate::rules::psi::value_args(f, n).next() {
                                if let Some(v) = crate::rules::psi::arg_expression(f, arg).and_then(int_of) {
                                    out.fact_as(CORE, core::GRADLE_SDK, n, f.span(n).0, key, b"", b"", v);
                                }
                            }
                        }
                    }
                }
            }
            K::Binary => {
                // minSdk = 24
                if f.op_kind(n) != T::Eq {
                    continue;
                }
                let (Some(l), Some(r)) = (tree.first_child(n), tree.last_child(n)) else { continue };
                let target = f.text(l);
                if let Some(&(_, key)) = SDKS.iter().find(|(k, _)| *k == target) {
                    if let Some(v) = int_of(r) {
                        out.fact_as(CORE, core::GRADLE_SDK, n, f.span(n).0, key, b"", b"", v);
                    } else if let Some(alias) = catalog_version_ref(f.text(r)) {
                        // `libs.versions.x.get().toInt()`: resolved through the version catalog.
                        out.fact_as(CORE, core::GRADLE_SDK, n, f.span(n).0, key, alias, b"", u64::MAX);
                    }
                }
            }
            K::NameRef if f.text(n) == b"resourceConfigurations" => res_configs(f, n, false, out),
            K::NameRef if matches!(f.text(n), b"srcFile" | b"setRoot") => {
                let scope: &[u8] = if configures_others(f, n) { b"others" } else { b"" };
                out.fact_as(CORE, core::GRADLE_MANIFEST_MOVED, n, f.span(n).0, scope, b"", b"", 0);
            }
            // `androidResources { enable = false }` (and `androidResources.enable`), `buildFeatures {
            // androidResources = false }`.
            K::NameRef if matches!(f.text(n), b"enable" | b"androidResources") => {
                let named = tree.parent_of(n).filter(|&p| tree.k(p) == K::DotQualified && tree.last_child(p) == Some(n)).unwrap_or(n);
                let Some(set) = tree.parent_of(named).filter(|&p| tree.k(p) == K::Binary && f.op_kind(p) == T::Eq && tree.first_child(p) == Some(named)) else { continue };
                if f.text(n) == b"enable" && !reached_by(f, n).iter().any(|&x| f.text(x) == b"androidResources") {
                    continue;
                }
                let on = tree.last_child(set).is_some_and(|v| f.text(v) == b"true");
                let scope: &[u8] = if configures_others(f, n) { b"others" } else { b"" };
                out.fact_as(CORE, core::GRADLE_ANDROID_RESOURCES, n, f.span(n).0, scope, b"", b"", u64::from(on));
            }
            // A declaration of the script's own by that name: what a use of it means is not followed.
            K::Name if matches!(f.text(n), b"resourceConfigurations" | b"resConfigs" | b"resConfig") => {
                out.fact_as(CORE, core::GRADLE_RES_CONFIG, n, f.span(n).0, b"", b"", b"", core::RES_CONFIG_TAKES);
            }
            K::DotQualified => {
                // implementation(projects.core.ui): the type-safe project accessor.
                if tree.parent_of(n).map(|p| tree.k(p)) == Some(K::DotQualified) {
                    continue;
                }
                let text = f.text(n);
                let Some(rest) = text.strip_prefix(b"projects.") else { continue };
                if rest.iter().any(|&b| !(b.is_ascii_alphanumeric() || b == b'.' || b == b'_')) || !in_block(n, b"dependencies") {
                    continue;
                }
                let conf = enclosing_call_name(f, n).unwrap_or(b"");
                // `projects.coreUi` is `:core-ui`: camel case back to kebab case.
                let mut path = Vec::with_capacity(rest.len() + 4);
                for seg in rest.split(|&b| b == b'.') {
                    path.push(b':');
                    for &b in seg {
                        if b.is_ascii_uppercase() {
                            path.push(b'-');
                            path.push(b.to_ascii_lowercase());
                        } else {
                            path.push(b);
                        }
                    }
                }
                out.fact_as(CORE, core::GRADLE_DEPENDENCY, n, f.span(n).0, conf, &path, b"", 0);
            }
            _ => {}
        }
    }
}

/// Whether a call in a build script configures the debug variant: its nearest enclosing
/// configuration block (a call with a trailing lambda) is `defaultConfig { }` or the `debug`
/// build type (`debug { }`, `getByName("debug") { }`, `named("debug") { }`).
fn in_debug_variant(f: &KtFile, call: u32) -> bool {
    let tree = f.tree;
    let mut p = tree.parent_of(call);
    while let Some(a) = p {
        if tree.k(a) == K::Call && tree.child(a, K::LambdaArgument).is_some() {
            return match crate::rules::psi::callee_name(f, a) {
                Some(b"defaultConfig" | b"debug") => true,
                Some(b"getByName" | b"named" | b"maybeCreate" | b"create" | b"register") => crate::rules::psi::value_args(f, a)
                    .next()
                    .and_then(|arg| crate::rules::psi::arg_expression(f, arg))
                    .and_then(|e| crate::rules::psi::plain_string(f, e))
                    == Some(b"debug".as_slice()),
                _ => false,
            };
        }
        p = tree.parent_of(a);
    }
    false
}

/// The names a build script's node is reached by: those of the receivers, calls and arguments around
/// it (`android`, `defaultConfig`; `configure`, `subprojects`), not of the statements beside it.
fn reached_by(f: &KtFile, n: u32) -> Vec<u32> {
    let tree = f.tree;
    let mut names = Vec::new();
    let mut at = n;
    while let Some(p) = tree.parent_of(at) {
        if !matches!(tree.k(p), K::Block | K::File) {
            names.extend((p + 1..at).filter(|&x| tree.k(x) == K::NameRef));
        }
        at = p;
    }
    names
}

/// Whether what a build script does there may be done to another project than the script's own
/// (`subprojects { }`, `project(":x") { }`, a function of an `ApplicationExtension`, whose may be
/// any).
fn configures_others(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    let mut at = n;
    while let Some(p) = tree.parent_of(at) {
        // The receiver and the parameters of a function or a lambda, the type of a function value.
        if matches!(tree.k(p), K::Fun | K::Property | K::FunctionLiteral) && (p + 1..at).any(|x| tree.k(x) == K::TypeReference) {
            return true;
        }
        at = p;
    }
    reached_by(f, n).into_iter().any(|x| {
        let parent = tree.parent_of(x);
        match f.text(x) {
            b"subprojects" | b"allprojects" | b"rootProject" | b"childProjects" | b"findProject" | b"evaluationDependsOn" => true,
            // Not `project.extensions`, the script's own.
            b"project" => parent.is_some_and(|p| tree.k(p) == K::Call),
            // `other.extensions`.
            b"extensions" => parent.filter(|&p| tree.k(p) == K::DotQualified).and_then(|p| tree.first_child(p)).is_some_and(|r| r != x && !matches!(f.text(r), b"project" | b"this")),
            _ => false,
        }
    })
}

/// `resourceConfigurations`, wherever a build script names it, or a call of `resConfigs(…)` /
/// `resConfig(…)` (`call`): what it does to the set, as `GRADLE_RES_CONFIG` facts.
fn res_configs<'a>(f: &KtFile<'a>, n: u32, call: bool, out: &mut Sink) {
    use crate::rules::psi::{arg_expression, callee_name, value_args};
    let tree = f.tree;
    // `a.b.resourceConfigurations`: with its receiver.
    let receiver = |n: u32| tree.parent_of(n).filter(|&p| tree.k(p) == K::DotQualified && tree.last_child(p) == Some(n));
    let named = receiver(n).unwrap_or(n);
    let mut values: Vec<&'a [u8]> = Vec::new();
    let mut unread = false;
    let mut takes = false;
    let mut removes = false;
    let parent = tree.parent_of(named);
    let added = |call: u32, values: &mut Vec<_>| value_args(f, call).filter_map(|a| arg_expression(f, a)).fold(true, |all, e| res_config_values(f, e, values) && all);
    if call {
        unread = !added(n, &mut values);
    } else if let Some(p) = parent.filter(|&p| tree.k(p) == K::Binary && tree.first_child(p) == Some(named) && f.op_kind(p) == T::PlusEq) {
        unread = !tree.last_child(p).is_some_and(|e| res_config_values(f, e, &mut values));
    } else if let Some(c) = parent
        .filter(|&p| tree.k(p) == K::DotQualified && tree.first_child(p) == Some(named))
        .and_then(|p| tree.last_child(p))
        .filter(|&c| tree.k(c) == K::Call && matches!(callee_name(f, c), Some(b"add" | b"addAll")))
    {
        unread = !added(c, &mut values);
    } else {
        // `-=`, `clear()`, …, or a use that is not followed.
        takes = true;
        removes = parent.is_some_and(|p| match tree.k(p) {
            K::Binary => tree.first_child(p) == Some(named) && f.op_kind(p) == T::MinusEq,
            K::DotQualified => tree.first_child(p) == Some(named) && tree.last_child(p).is_some_and(|c| tree.k(c) == K::Call && matches!(callee_name(f, c), Some(b"clear" | b"remove" | b"removeAll"))),
            _ => false,
        });
    }

    // Whose it is: the receiver and the blocks around it, innermost first.
    let mut path: Vec<&'a [u8]> = Vec::new();
    let mut certain = true;
    let receivers = |of: u32, path: &mut Vec<&'a [u8]>| -> u32 {
        let Some(q) = receiver(of) else { return of };
        let mut r = tree.first_child(q);
        while let Some(x) = r {
            match tree.k(x) {
                K::DotQualified => {
                    path.extend(tree.last_child(x).map(|l| f.text(l)));
                    r = tree.first_child(x);
                    continue;
                }
                K::NameRef => path.push(f.text(x)),
                K::This if path.is_empty() => {}
                _ => path.push(b""),
            }
            break;
        }
        q
    };
    let mut at = receivers(n, &mut path);
    let own_receiver = !path.is_empty();
    if tree.parent_of(at).is_some_and(|p| matches!(tree.k(p), K::Binary | K::DotQualified)) && !call {
        at = tree.parent_of(at).unwrap_or(at);
    }
    while let Some(p) = tree.parent_of(at) {
        at = p;
        match tree.k(p) {
            K::Block | K::FunctionLiteral | K::Lambda | K::LambdaArgument | K::Annotated | K::ScriptInitializer | K::Script | K::File => {}
            K::Call => {
                path.push(callee_name(f, p).unwrap_or(b""));
                // `if (…) return@android` ahead of it.
                certain &= !(p..n).any(|x| tree.k(x) == K::Return);
                at = receivers(p, &mut path);
            }
            _ => certain = false,
        }
    }
    let others = configures_others(f, n);
    if let (true, false, false, [b"create" | b"register" | b"getByName" | b"named" | b"maybeCreate" | b"all" | b"configureEach", b"productFlavors", b"android"]) = (takes, others, own_receiver, path.as_slice()) {
        // The flavor's own set, not the one every variant has.
        if removes {
            return;
        }
        (unread, takes) = (true, false);
    }
    let scope: &[u8] = if others {
        b"others"
    } else if certain && path == [b"defaultConfig".as_slice(), b"android"] {
        b"default"
    } else {
        b""
    };
    let off = f.span(n).0;
    for v in values {
        out.fact_as(CORE, core::GRADLE_RES_CONFIG, n, off, scope, v, b"", core::RES_CONFIG_ADDS);
    }
    if unread || takes {
        out.fact_as(CORE, core::GRADLE_RES_CONFIG, n, off, scope, b"", b"", if takes { core::RES_CONFIG_TAKES } else { core::RES_CONFIG_UNREAD });
    }
}

/// The literal strings of a value added to `resourceConfigurations` (`"hdpi"`, `listOf("en",
/// "hdpi")`), and whether they are all there is to it.
fn res_config_values<'a>(f: &KtFile<'a>, e: u32, out: &mut Vec<&'a [u8]>) -> bool {
    use crate::rules::psi::{arg_expression, callee_name, deparenthesize, plain_string, value_args};
    let e = deparenthesize(f, e);
    if let Some(s) = plain_string(f, e) {
        out.push(s);
        return true;
    }
    if f.tree.k(e) != K::Call || !matches!(callee_name(f, e), Some(b"listOf" | b"setOf" | b"arrayOf" | b"mutableListOf" | b"mutableSetOf")) {
        return false;
    }
    let mut all = true;
    for x in value_args(f, e).filter_map(|a| arg_expression(f, a)) {
        all &= res_config_values(f, x, out);
    }
    all
}

/// The literal paths an argument of `proguardFiles(…)` names: `"x.pro"`, `file("x.pro")`, and
/// those inside `listOf(…)` / `arrayOf(…)` / `setOf(…)`. `getDefaultProguardFile(…)` names a
/// file of the SDK, not of the project.
fn proguard_paths<'a>(f: &KtFile<'a>, e: u32, out: &mut Vec<&'a [u8]>) {
    let e = crate::rules::psi::deparenthesize(f, e);
    if let Some(s) = crate::rules::psi::plain_string(f, e) {
        out.push(s);
        return;
    }
    if f.tree.k(e) != K::Call {
        return;
    }
    match crate::rules::psi::callee_name(f, e) {
        Some(b"file" | b"listOf" | b"arrayOf" | b"setOf" | b"mutableListOf") => {
            for arg in crate::rules::psi::value_args(f, e) {
                if let Some(x) = crate::rules::psi::arg_expression(f, arg) {
                    proguard_paths(f, x, out);
                }
            }
        }
        _ => {}
    }
}

/// The catalog accessor of `libs.versions.x.y.get().toInt()` (`x.y`), if that is the text.
pub(crate) fn catalog_version_ref(text: &[u8]) -> Option<&[u8]> {
    let rest = text.strip_prefix(b"libs.versions.")?;
    let rest = rest.strip_suffix(b".get().toInt()").or_else(|| rest.strip_suffix(b".get().toInteger()"))?;
    rest.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_').then_some(rest)
}

/// `id("x") apply false` (also behind `version "1.0"`): declared, not applied to this module.
fn applied_false(f: &KtFile, call: u32) -> bool {
    let mut n = call;
    while let Some(p) = f.tree.parent_of(n) {
        if f.tree.k(p) != K::Binary {
            return false;
        }
        if f.op_text(p) == b"apply" && f.tree.last_child(p).is_some_and(|r| f.text(r) == b"false") {
            return true;
        }
        n = p;
    }
    false
}

/// The name of the call whose argument a node is (`implementation` of
/// `implementation(project(":x"))`).
fn enclosing_call_name<'a>(f: &KtFile<'a>, n: u32) -> Option<&'a [u8]> {
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Call => return crate::rules::psi::callee_name(f, a),
            K::ValueArgument | K::ValueArgumentList | K::DotQualified => p = f.tree.parent_of(a),
            _ => return None,
        }
    }
    None
}

/// The resources a Kotlin file uses, the names it mentions after a dot, the classes it declares
/// and the names of everything it declares (`Project::declares`).
pub(crate) fn collect_kt(f: &KtFile, out: &mut Sink) {
    let toks = f.toks();
    let n = toks.len();
    let mut i = 1;
    while i < n {
        let t = toks[i];
        if t.kind == T::Ident && toks[i - 1].kind == T::Dot {
            let text = t.text(f.src);
            out.mention(text);
            // R . type . name
            if i >= 4 && toks[i - 2].kind == T::Ident && toks[i - 3].kind == T::Dot && toks[i - 4].kind == T::Ident && toks[i - 4].text(f.src) == b"R" {
                let framework = i >= 6 && toks[i - 5].kind == T::Dot && toks[i - 6].text(f.src) == b"android";
                out.fact_as(CORE, core::RES_REF, u32::MAX, toks[i - 4].start, toks[i - 2].text(f.src), text, b"", framework as u64);
            }
        }
        i += 1;
    }
    let tree = f.tree;
    let pkg = package_name(f);
    let mut fq: Vec<u8> = Vec::new();
    let mut supers: Vec<u8> = Vec::new();
    for c in 0..tree.len() {
        let k = tree.k(c);
        if matches!(k, K::Fun | K::Property | K::ValueParameter | K::TypeAlias | K::EnumEntry | K::DestructuringEntry | K::Class | K::ObjectDeclaration) {
            if let Some(name) = f.name(c) {
                out.declare(name, k == K::Fun);
            }
        }
        if k != K::Class && k != K::ObjectDeclaration {
            continue;
        }
        let Some(name) = f.name(c) else { continue };
        // The names of the classes around it, outermost first; none if it is local to a function.
        let mut outer: [u32; 8] = [0; 8];
        let mut depth = 0;
        let mut local = false;
        let mut p = tree.parent_of(c);
        while let Some(a) = p {
            match tree.k(a) {
                K::Class | K::ObjectDeclaration => {
                    if depth < outer.len() {
                        outer[depth] = a;
                        depth += 1;
                    }
                }
                K::ClassBody | K::File => {}
                _ => {
                    local = true;
                    break;
                }
            }
            p = tree.parent_of(a);
        }
        if local {
            continue;
        }
        fq.clear();
        fq.extend_from_slice(pkg);
        for &o in outer[..depth].iter().rev() {
            if !fq.is_empty() {
                fq.push(b'.');
            }
            fq.extend_from_slice(f.name(o).unwrap_or(b"Companion"));
        }
        if !fq.is_empty() {
            fq.push(b'.');
        }
        fq.extend_from_slice(name);
        supers.clear();
        if let Some(list) = tree.child(c, K::SuperTypeList) {
            for entry in tree.children(list) {
                // The last user type inside the entry's type reference names the supertype.
                let mut simple: &[u8] = b"";
                for d in tree.descendants(entry) {
                    if tree.k(d) == K::UserType {
                        // A user type's own name is its last identifier before any type arguments.
                        let r = f.tok_range(d);
                        for ti in r {
                            let tk = f.tok(ti);
                            if tk.kind == T::Lt {
                                break;
                            }
                            if tk.kind == T::Ident {
                                simple = tk.text(f.src);
                            }
                        }
                        break;
                    }
                    if matches!(tree.k(d), K::ValueArgumentList | K::TypeArgumentList) {
                        break;
                    }
                }
                if !simple.is_empty() {
                    if !supers.is_empty() {
                        supers.push(b',');
                    }
                    supers.extend_from_slice(simple);
                }
            }
        }
        let mut flags = 0;
        if k == K::ObjectDeclaration {
            flags |= class_flags::OBJECT;
        }
        if crate::rules::psi::is_interface(f, c) {
            flags |= class_flags::INTERFACE;
        }
        if f.has_modifier(c, crate::kotlin::Soft::Abstract) {
            flags |= class_flags::ABSTRACT;
        }
        if f.has_modifier(c, crate::kotlin::Soft::Private) {
            flags |= class_flags::PRIVATE;
        }
        if f.has_modifier(c, crate::kotlin::Soft::Inner) {
            flags |= class_flags::INNER;
        }
        if depth > 0 {
            flags |= class_flags::NESTED;
        }
        let off = f.name_node(c).map(|nn| f.span(nn).0).unwrap_or(f.span(c).0);
        out.fact_as(CORE, core::CLASS, c, off, &fq, name, &supers, flags);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refs() {
        let r = parse_ref(b"@string/app_name").unwrap();
        assert_eq!((r.ty, r.name, r.theme, r.create), (&b"string"[..], &b"app_name"[..], false, false));
        let r = parse_ref(b"@+id/title").unwrap();
        assert!(r.create);
        let r = parse_ref(b"@android:color/white").unwrap();
        assert!(r.is_framework());
        let r = parse_ref(b"?colorPrimary").unwrap();
        assert_eq!((r.ty, r.name, r.theme), (&b"attr"[..], &b"colorPrimary"[..], true));
        let r = parse_ref(b"?android:attr/textColor").unwrap();
        assert!(r.is_framework() && r.theme);
        assert!(parse_ref(b"@null").is_none());
        assert!(parse_ref(b"plain").is_none());
    }

    #[test]
    fn resource_urls_as_lint_parses_them() {
        // ResourceUrl.parse: type and package in either order, unknown types rejected.
        let r = parse_ref(b"@string/a:b").unwrap();
        assert_eq!((r.package, r.ty, r.name), (&b"a"[..], &b"string"[..], &b"b"[..]));
        let r = parse_ref(b"@*android:string/ok").unwrap();
        assert_eq!((r.package, r.ty, r.name), (&b"android"[..], &b"string"[..], &b"ok"[..]));
        assert!(parse_ref(b"@foo/bar").is_none());
        assert!(parse_ref(b"@styleable/x").is_none());
        assert!(parse_ref(b"@empty").is_none());
        assert_eq!(parse_ref(b"@string/a.b").unwrap().name, b"a.b");
        assert!(parse_ref(b"@+string/x").unwrap().create);
    }

    #[test]
    fn file_resource_names() {
        assert_eq!(resource_name("a.b.png"), "a.b");
        assert_eq!(resource_name("patch.9.png"), "patch");
        assert_eq!(resource_name(".DS_Store"), ".DS_Store");
        assert_eq!(resource_name("main.xml"), "main");
    }

    fn with_file(src: &str, f: impl FnOnce(&KtFile)) {
        let mut ws = crate::kotlin::KtWorkspace::default();
        ws.parse(src.as_bytes());
        let kf = KtFile::new("A.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        f(&kf);
    }

    #[test]
    fn import_resolution_order() {
        // Default imports.
        with_file("package p\nval x = 1\n", |f| {
            assert!(refers_to(f, b"println", "kotlin.io.println"));
            assert!(refers_to_type(f, b"IntRange", "kotlin.ranges.IntRange"));
            assert!(has_import(f, "kotlin.collections.listOf"));
        });
        // A star import wins over a default import for functions and constructors, not for a
        // built-in type (measured with kotlinc 2.4).
        with_file("package p\nimport foo.*\n", |f| {
            assert!(refers_to(f, b"Pair", "foo.Pair"));
            assert!(refers_to_type(f, b"Pair", "foo.Pair"));
            assert!(!refers_to_type(f, b"IntRange", "foo.IntRange"));
            assert!(refers_to_type(f, b"IntRange", "kotlin.ranges.IntRange"));
        });
        // An alias hides the declaration's own name from star, default and package scopes.
        with_file("package a\nimport a.Foo as Bar\nimport kotlin.text.Regex as R\nimport a.*\n", |f| {
            assert!(!refers_to(f, b"Foo", "a.Foo"));
            assert!(refers_to(f, b"Bar", "a.Foo"));
            assert!(!refers_to(f, b"Regex", "kotlin.text.Regex"));
        });
        // An explicit import of the same simple name from elsewhere rules it out.
        with_file("package p\nimport x.println\n", |f| assert!(!refers_to(f, b"println", "kotlin.io.println")));
    }

    #[test]
    fn locales() {
        assert_eq!(locale_of("es"), Some("es"));
        assert_eq!(locale_of("es-rMX"), Some("es-rMX"));
        assert_eq!(locale_of("es-rMX-night"), Some("es-rMX"));
        assert_eq!(locale_of("b+sr+Latn"), Some("b+sr+Latn"));
        assert_eq!(locale_of("night"), None);
        assert_eq!(locale_of("v21"), None);
        assert_eq!(locale_of("land"), None);
        assert_eq!(locale_of("mcc310-en"), Some("en"));
        assert_eq!(language_of("es-rMX"), "es");
        assert_eq!(language_of("b+sr+Latn"), "sr");
        assert_eq!(split_folder("values-es-rMX"), ("values", "es-rMX"));
    }
}
