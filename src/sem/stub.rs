//! What each Kotlin file declares, noted while it is parsed (pass one), and the table of all of
//! them (`World`) that pass two resolves names against.
//!
//! A stub keeps a declaration's shape and the source text of its types. Types are resolved when
//! something asks, in the declaring file's own context (its package and imports), because that
//! needs every file's declarations to be known first.

use crate::classpath::{Classpath, Variance};
use crate::kotlin::{KtFile, Soft, K, T};
use crate::rules::android::{imports, package_name};
use crate::rules::psi;
use super::fx::{FxMap, FxSet};
use super::ty::{self, Ty};

pub mod flag {
    pub const PRIVATE: u32 = 1;
    pub const PROTECTED: u32 = 1 << 1;
    pub const INTERNAL: u32 = 1 << 2;
    pub const ABSTRACT: u32 = 1 << 3;
    pub const OPEN: u32 = 1 << 4;
    pub const INNER: u32 = 1 << 5;
    pub const DATA: u32 = 1 << 6;
    pub const SUSPEND: u32 = 1 << 7;
    pub const OPERATOR: u32 = 1 << 8;
    pub const VAR: u32 = 1 << 9;
    pub const CONST: u32 = 1 << 10;
    pub const OVERRIDE: u32 = 1 << 11;
    pub const FUN_INTERFACE: u32 = 1 << 12;
    pub const EXPECT: u32 = 1 << 13;
    pub const ACTUAL: u32 = 1 << 14;
    /// A Java static member (library declarations only).
    pub const STATIC: u32 = 1 << 15;
    /// A primary constructor's `val`/`var` parameter, as a property.
    pub const CTOR_PROP: u32 = 1 << 16;
    /// The `invoke` of a function type, called on a value (`block(…)`): its parameters have no
    /// names a call can use.
    pub const FN_INVOKE: u32 = 1 << 17;
    /// A property with a getter of its own.
    pub const GETTER: u32 = 1 << 18;
    /// A property with a delegate (`by …`).
    pub const DELEGATED: u32 = 1 << 19;
    /// A function with a contract: its body starts with `contract { … }` (for a library
    /// function, its metadata has one).
    pub const CONTRACT: u32 = 1 << 20;
    pub const SEALED: u32 = 1 << 21;
    /// `final` written out (an `override` that is not open).
    pub const FINAL: u32 = 1 << 22;
    /// An `inline` function.
    pub const INLINE: u32 = 1 << 23;
    /// An inline function one of whose parameters is `noinline` or `crossinline`.
    pub const INLINE_MIXED: u32 = 1 << 24;
    /// A Java member whose type or result an annotation the compiler takes as it stands says
    /// is nullable or not null.
    pub const NULL_EXACT: u32 = 1 << 25;
    /// A class one of whose super types is delegated (`: I by x`).
    pub const DELEGATES: u32 = 1 << 26;
    /// A function with context receivers or parameters (`context(…)`), which its parameters
    /// leave out (project declarations only).
    pub const CONTEXT: u32 = 1 << 27;
    /// A `value` (or `inline`) class.
    pub const VALUE: u32 = 1 << 28;
    /// A function annotated `@Deprecated` whose arguments name `HIDDEN`: no call sees it. For a
    /// project declaration read from the text, so an annotation of that simple name from elsewhere
    /// sets it too; it only ever makes such a candidate less sure. For a library one certain (the
    /// classpath's `callable_flags::HIDDEN`).
    pub const HIDDEN: u32 = 1 << 29;
    /// `@Deprecated`: for a project declaration, an annotation of that simple name at any level
    /// (`FileStub::dep` says what it is); for a library one, Java's or Kotlin's (the classpath's
    /// `callable_flags::DEPRECATED`).
    pub const DEPRECATED: u32 = 1 << 30;
    /// `public` written out: an `override` without a visibility has the one of what it overrides
    /// (project declarations only).
    pub const PUBLIC: u32 = 1 << 31;
}

/// A piece of a string constant as written: literal text, or the simple name of a `const val`.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Lit(Box<str>),
    Ref(Box<str>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepLevel {
    Warning,
    Error,
    Hidden,
    /// Not a level the stub can read, a use-site target, or more than one such annotation.
    Unknown,
}

/// A declaration's `@Deprecated`, read from the text: what resolving it needs.
#[derive(Clone, Debug)]
pub struct DepStub {
    /// The annotation's type as written (`Deprecated`, `kotlin.Deprecated`).
    pub ann: Box<str>,
    pub level: DepLevel,
    /// The message, or `None` where it is not a string constant the stub can read.
    pub msg: Option<Vec<Piece>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeclKind {
    Class,
    Interface,
    Object,
    Companion,
    EnumClass,
    EnumEntry,
    AnnotationClass,
    Fun,
    Prop,
    Ctor,
    TypeAlias,
}

impl DeclKind {
    pub fn is_classifier(self) -> bool {
        !matches!(self, DeclKind::Fun | DeclKind::Prop | DeclKind::Ctor | DeclKind::EnumEntry)
    }
}

/// What is known of a declaration's type without resolving anything.
#[derive(Clone, Debug, PartialEq)]
pub enum Hint {
    /// No declared type, and an initializer or body the stub does not read.
    None,
    /// The declared type, as written.
    Text(Box<str>),
    Unit,
    Str,
    Int,
    Long,
    Float,
    Double,
    Bool,
    Char,
    /// `= Name(…)`: the type of a call of this unqualified name.
    CallOf(Box<str>),
}

#[derive(Clone, Debug)]
pub struct ParamStub {
    pub name: Box<str>,
    pub ty: Box<str>,
    pub has_default: bool,
    pub vararg: bool,
    /// `classpath::param_flags` bits.
    pub flags: u8,
}

#[derive(Clone, Debug)]
pub struct Decl {
    pub kind: DeclKind,
    pub name: Box<str>,
    /// For classes, objects and typealiases: the qualified name. Empty otherwise.
    pub fq: Box<str>,
    /// The class this is a member of (an index into the file's `decls`), or `NONE`.
    pub parent: u32,
    pub flags: u32,
    pub type_params: Vec<Box<str>>,
    /// The declaration-site variance of each type parameter (`out T`).
    pub type_param_variance: Vec<Variance>,
    /// The upper bounds of the type parameters as written, inline and in `where`: (parameter,
    /// bound).
    pub type_param_bounds: Vec<(Box<str>, Box<str>)>,
    pub receiver: Option<Box<str>>,
    pub params: Vec<ParamStub>,
    pub ret: Hint,
    pub supers: Vec<Box<str>>,
    /// Bit `i` set: `supers[i]` is delegated (`: I by x`); the first 64 only.
    pub delegated: u64,
    pub children: Vec<u32>,
    /// The declaration's node in its file's tree (the same tree whenever the file is parsed).
    pub node: u32,
    /// For `DeclKind::TypeAlias`: whether its right-hand side is annotated `@Composable`
    /// (`androidx.compose.runtime.Composable`, written out or imported in its file).
    pub composable_alias: bool,
}

pub const NONE: u32 = u32::MAX;

#[derive(Clone, Debug)]
pub struct Imp {
    pub path: Box<str>,
    /// The name it brings into the file: the alias, else the last segment.
    pub name: Box<str>,
    pub star: bool,
    pub aliased: bool,
}

#[derive(Clone, Debug)]
pub struct FileStub {
    /// The engine's number for the file.
    pub file: u32,
    /// The Gradle module index (`project::module_of`), or `NONE` in a flat run.
    pub module: u32,
    pub package: Box<str>,
    pub imports: Vec<Imp>,
    pub decls: Vec<Decl>,
    /// The file's text as the first pass parsed it, kept for the second: reading a file again
    /// costs several times what parsing it does.
    pub src: Vec<u8>,
    /// True for `.kts` / `build.gradle.kts` scripts: kept in `World::file_stub` for script-aware
    /// custom rules, but not registered in global class/top-level lookup tables.
    pub script: bool,
    /// The source set directory the file is in (`shared/src/androidMain`, see
    /// [`source_set_of`]), empty when its path names none: which of a name's declarations the
    /// file sees when the project declares it more than once (`World::classifier_from`).
    pub set: Box<str>,
    /// The source set name alone (`main`, `debug`, `release`, `test`, `androidMain`), empty if none.
    pub source_set: Box<str>,
    /// Whether this file belongs to a test source set (`test`, `androidTest`, `testFixtures`, ...).
    pub is_test: bool,
    /// The `@Deprecated` of the declarations that have one (`flag::DEPRECATED`), by index into
    /// `decls`, in order: few declarations have one, so it is not a field of every `Decl`.
    pub deps: Vec<(u32, DepStub)>,
    /// The string values of top-level `const val`s, as written, by index into `decls`, in order.
    pub consts: Vec<(u32, Box<[Piece]>)>,
}

impl Default for FileStub {
    fn default() -> Self {
        Self { file: 0, module: NONE, package: Box::default(), imports: Vec::new(), decls: Vec::new(), src: Vec::new(), script: false, set: Box::default(), source_set: Box::default(), is_test: false, deps: Vec::new(), consts: Vec::new() }
    }
}

impl FileStub {
    /// The `@Deprecated` of `decls[i]`, if it has one.
    pub fn dep(&self, i: u32) -> Option<&DepStub> {
        self.deps.binary_search_by_key(&i, |e| e.0).ok().map(|k| &self.deps[k].1)
    }

    /// The string value of `decls[i]`, a top-level `const val`, as written.
    pub fn const_str(&self, i: u32) -> Option<&[Piece]> {
        self.consts.binary_search_by_key(&i, |e| e.0).ok().map(|k| &*self.consts[k].1)
    }
}

/// The source set directory of a file's path relative to the root: the path up to and including
/// the directory after its last `src` (`shared/src/androidMain` for
/// `shared/src/androidMain/kotlin/a/B.kt`); empty when there is none.
pub fn source_set_of(rel: &str) -> &str {
    let mut at = None;
    let mut start = 0;
    for (i, seg) in rel.split('/').enumerate() {
        if seg == "src" {
            at = Some((i, start));
        }
        start += seg.len() + 1;
    }
    let Some((i, from)) = at else { return "" };
    let Some(set) = rel.split('/').nth(i + 1) else { return "" };
    // The set must be a directory, not the file itself.
    if rel.split('/').count() <= i + 2 {
        return "";
    }
    &rel[..from + "src/".len() + set.len()]
}

fn text(f: &KtFile, n: u32) -> Box<str> {
    f.text_str(n).into()
}

fn ident(name: &[u8]) -> Box<str> {
    let s = std::str::from_utf8(name).unwrap_or("");
    s.trim_matches('`').into()
}

fn modifiers(f: &KtFile, d: u32) -> u32 {
    let mut fl = 0;
    for (m, bit) in [
        (Soft::Public, flag::PUBLIC),
        (Soft::Private, flag::PRIVATE),
        (Soft::Protected, flag::PROTECTED),
        (Soft::Internal, flag::INTERNAL),
        (Soft::Abstract, flag::ABSTRACT),
        (Soft::Open, flag::OPEN),
        (Soft::Inner, flag::INNER),
        (Soft::Data, flag::DATA),
        (Soft::Suspend, flag::SUSPEND),
        (Soft::Operator, flag::OPERATOR),
        (Soft::Const, flag::CONST),
        (Soft::Override, flag::OVERRIDE),
        (Soft::Expect, flag::EXPECT),
        (Soft::Actual, flag::ACTUAL),
        (Soft::Sealed, flag::SEALED),
        (Soft::Final, flag::FINAL),
    ] {
        if f.has_modifier(d, m) {
            fl |= bit;
        }
    }
    fl
}

fn type_params(f: &KtFile, d: u32) -> Vec<Box<str>> {
    let Some(list) = f.tree.child(d, K::TypeParameterList) else { return Vec::new() };
    f.tree.children(list).filter(|&c| f.tree.k(c) == K::TypeParameter).filter_map(|c| f.name(c)).map(ident).collect()
}

/// The type parameters' variances and bounds, as `Decl` keeps them.
fn type_param_info(f: &KtFile, d: u32, decl: &mut Decl) {
    let Some(list) = f.tree.child(d, K::TypeParameterList) else { return };
    for c in f.tree.children(list).filter(|&c| f.tree.k(c) == K::TypeParameter) {
        let Some(name) = f.name(c) else { continue };
        let v = if f.has_modifier(c, Soft::Out) {
            Variance::Out
        } else if f.tree.child(c, K::ModifierList).is_some_and(|m| f.own_token(m, T::In).is_some()) {
            Variance::In
        } else {
            Variance::Inv
        };
        decl.type_param_variance.push(v);
        if let Some(b) = f.tree.child(c, K::TypeReference) {
            decl.type_param_bounds.push((ident(name), text(f, b)));
        }
    }
    if let Some(cl) = f.tree.child(d, K::TypeConstraintList) {
        for tc in f.tree.children(cl).filter(|&c| f.tree.k(c) == K::TypeConstraint) {
            let (Some(n), Some(b)) = (f.tree.child(tc, K::NameRef), f.tree.child(tc, K::TypeReference)) else { continue };
            decl.type_param_bounds.push((ident(f.text(n)), text(f, b)));
        }
    }
}

fn params(f: &KtFile, d: u32) -> Vec<ParamStub> {
    psi::value_params(f, d)
        .map(|p| ParamStub {
            name: f.name(p).map(ident).unwrap_or_default(),
            ty: f.tree.child(p, K::TypeReference).map(|t| text(f, t)).unwrap_or_default(),
            has_default: f.own_token(p, T::Eq).is_some(),
            vararg: f.has_modifier(p, Soft::Vararg),
            flags: param_flags(f, p),
        })
        .collect()
}

/// A value parameter's `classpath::param_flags`: `noinline`, `crossinline`, and a type annotated
/// `@Composable` (`androidx.compose.runtime.Composable`, written out or imported).
pub fn param_flags(f: &KtFile, p: u32) -> u8 {
    use crate::classpath::param_flags as pf;
    let mut out = 0;
    if f.has_modifier(p, Soft::Noinline) {
        out |= pf::NOINLINE;
    }
    if f.has_modifier(p, Soft::Crossinline) {
        out |= pf::CROSSINLINE;
    }
    if f.tree.child(p, K::TypeReference).is_some_and(|t| is_composable_type(f, t)) {
        out |= pf::COMPOSABLE;
    }
    out
}

/// Whether an annotation entry is Compose's `@Composable` by its name and the file's imports. A
/// class of that name in the file's package or around the entry is not looked for.
pub fn is_composable_entry(f: &KtFile, a: u32) -> bool {
    const COMPOSABLE: &str = "androidx.compose.runtime.Composable";
    let Some(r) = f.tree.child(a, K::TypeReference) else { return false };
    let name = f.text(r);
    name == COMPOSABLE.as_bytes() || crate::rules::android::refers_to_type(f, name, COMPOSABLE)
}

/// The entry that annotates a type reference `@Composable` (on itself, or inside `(…)?`).
pub fn composable_entry_of_type(f: &KtFile, t: u32) -> Option<u32> {
    let tree = f.tree;
    let holder = match tree.child(t, K::NullableType) {
        Some(n) => n,
        None => t,
    };
    let mods = tree.child(holder, K::ModifierList)?;
    tree.children(mods).find(|&a| tree.k(a) == K::AnnotationEntry && is_composable_entry(f, a))
}

/// Whether a type reference is annotated `@Composable` (on itself, or inside `(…)?`).
pub fn is_composable_type(f: &KtFile, t: u32) -> bool {
    composable_entry_of_type(f, t).is_some()
}

/// The type an expression has on its face: a literal, or a call of a plain name.
pub fn hint_of(f: &KtFile, e: u32) -> Hint {
    let e = psi::deparenthesize(f, e);
    match f.tree.k(e) {
        K::StringTemplate => Hint::Str,
        K::BoolConst => Hint::Bool,
        K::CharConst => Hint::Char,
        K::IntConst => int_hint(f.text(e)),
        K::FloatConst => {
            if matches!(f.text(e).last(), Some(b'f' | b'F')) {
                Hint::Float
            } else {
                Hint::Double
            }
        }
        K::Call => match f.tree.first_child(e) {
            Some(c) if f.tree.k(c) == K::NameRef => Hint::CallOf(ident(f.text(c))),
            _ => Hint::None,
        },
        _ => Hint::None,
    }
}

fn int_hint(t: &[u8]) -> Hint {
    let s: String = t.iter().filter(|&&b| b != b'_').map(|&b| (b as char).to_ascii_lowercase()).collect();
    if s.contains('u') {
        return Hint::None;
    }
    if let Some(body) = s.strip_suffix('l') {
        let _ = body;
        return Hint::Long;
    }
    let v = if let Some(h) = s.strip_prefix("0x") {
        u64::from_str_radix(h, 16).ok()
    } else if let Some(b) = s.strip_prefix("0b") {
        u64::from_str_radix(b, 2).ok()
    } else {
        s.parse::<u64>().ok()
    };
    match v {
        Some(v) if v <= i32::MAX as u64 => Hint::Int,
        Some(_) => Hint::Long,
        None => Hint::None,
    }
}

/// Whether a property accessor is a getter with a body (`get() = …`, not a bare `get`).
pub fn is_getter(f: &KtFile, accessor: u32) -> bool {
    let r = f.tok_range(accessor);
    let from = f.tree.child(accessor, K::ModifierList).map_or(r.start, |m| f.tok_range(m).end);
    r.contains(&from) && f.tok_text(from) == b"get" && f.tree.children(accessor).any(|c| psi::is_expression(f.tree.k(c)))
}

/// Whether a function has a contract: its block starts with a call of `contract`, or it uses
/// the `contract [ … ]` syntax.
pub fn has_contract(f: &KtFile, fun: u32) -> bool {
    if f.tree.child(fun, K::ContractEffectList).is_some() {
        return true;
    }
    let Some(first) = psi::body_block(f, fun).and_then(|b| f.tree.first_child(b)) else { return false };
    let call = match f.tree.k(first) {
        K::Call => first,
        K::DotQualified => match f.tree.last_child(first) {
            Some(c) if f.tree.k(c) == K::Call => c,
            _ => return false,
        },
        _ => return false,
    };
    psi::callee_name(f, call) == Some(b"contract")
}

/// The receiver type (before the name) and the declared type (after it) of a function or property.
pub fn receiver_and_type(f: &KtFile, d: u32) -> (Option<u32>, Option<u32>) {
    // An anonymous function has no name: its receiver comes before its parameters
    // (`fun Foo.() {}`).
    let name = f.name_node(d).or_else(|| f.tree.child(d, K::ValueParameterList).filter(|_| f.tree.k(d) == K::Fun));
    let mut recv = None;
    let mut ty = None;
    for c in f.tree.children(d) {
        if f.tree.k(c) == K::TypeReference {
            match name {
                Some(n) if c < n => recv = Some(c),
                _ => {
                    if ty.is_none() {
                        ty = Some(c)
                    }
                }
            }
        }
    }
    (recv, ty)
}

pub fn extract(f: &KtFile, file: u32) -> FileStub {
    let mut s = FileStub { package: ident(package_name(f)), script: f.script, file, ..FileStub::default() };
    for i in imports(f) {
        let path = std::str::from_utf8(i.path).unwrap_or("").replace('`', "");
        // `a . b` with spaces or comments inside is not worth reading exactly: such an import
        // resolves nothing, which leaves the names it brings unknown.
        s.imports.push(Imp { path: path.into(), name: ident(i.local_name()), star: i.star, aliased: i.alias.is_some() });
    }
    members(f, 0, NONE, &mut s);
    // The annotations: one pass over each declaration's.
    for (i, d) in s.decls.iter_mut().enumerate() {
        if f.tree.child(d.node, K::ModifierList).is_none() {
            continue;
        }
        let (dep, hidden) = deprecation(f, d.node);
        if hidden && d.kind == DeclKind::Fun {
            d.flags |= flag::HIDDEN;
        }
        if let Some(dep) = dep {
            d.flags |= flag::DEPRECATED;
            s.deps.push((i as u32, dep));
        }
        if d.kind == DeclKind::Prop && d.flags & flag::CONST != 0 && d.parent == NONE {
            if let Some(pieces) = psi::initializer(f, d.node).and_then(|e| string_pieces(f, e)) {
                s.consts.push((i as u32, pieces.into_boxed_slice()));
            }
        }
    }
    s
}

/// A declaration's annotation named `Deprecated`, as written: its level and message. A use-site
/// target, a second such annotation or `@DeprecatedSinceKotlin` leave the level unknown. And
/// whether one of that name has `HIDDEN` in its text (`flag::HIDDEN`, for a function).
fn deprecation(f: &KtFile, decl: u32) -> (Option<DepStub>, bool) {
    let tree = f.tree;
    let mut out: Option<DepStub> = None;
    let mut unknown = false;
    let mut hidden = false;
    for a in f.annotations(decl) {
        let name = f.annotation_name(a);
        if name == b"Deprecated" && !hidden && f.text(a).windows(6).any(|w| w == b"HIDDEN") {
            hidden = true;
        }
        if name == b"DeprecatedSinceKotlin" {
            unknown = true;
            continue;
        }
        if name != b"Deprecated" {
            continue;
        }
        let Some(ty) = tree.child(a, K::TypeReference) else { continue };
        if out.is_some() || f.span(a).0 + 1 != f.span(ty).0 {
            // A second one, or a use-site target (`@get:Deprecated`).
            unknown = true;
        }
        let (mut msg, mut level) = (None, Some(DepLevel::Warning));
        let mut named = false;
        let mut i = 0usize;
        if let Some(list) = tree.child(a, K::ValueArgumentList) {
            for arg in tree.children(list).filter(|&c| tree.k(c) == K::ValueArgument) {
                let Some(e) = psi::arg_expression(f, arg) else { continue };
                let which: &[u8] = match tree.child(arg, K::ValueArgumentName) {
                    Some(n) => {
                        named = true;
                        f.text(n)
                    }
                    // A positional argument after a named one is not read.
                    None if named => b"",
                    None => {
                        i += 1;
                        match i {
                            1 => b"message",
                            2 => b"replaceWith",
                            3 => b"level",
                            _ => b"",
                        }
                    }
                };
                match which {
                    b"message" => msg = string_pieces(f, e),
                    b"level" => {
                        let t = f.text(e);
                        let last = t.rsplit(|&b| b == b'.').next().unwrap_or(t);
                        let qualified = matches!(t.strip_suffix(last), Some(b"DeprecationLevel." | b"kotlin.DeprecationLevel."));
                        level = match last {
                            b"WARNING" if qualified => Some(DepLevel::Warning),
                            b"ERROR" if qualified => Some(DepLevel::Error),
                            b"HIDDEN" if qualified => Some(DepLevel::Hidden),
                            _ => None,
                        };
                    }
                    b"replaceWith" => {}
                    _ => level = None,
                }
            }
        }
        out = Some(DepStub { ann: text(f, ty), level: level.unwrap_or(DepLevel::Unknown), msg });
    }
    let Some(mut out) = out else { return (None, hidden) };
    if unknown {
        out.level = DepLevel::Unknown;
    }
    (Some(out), hidden)
}

/// A string constant as written: string literals without templates, joined with `+`, and the
/// simple names of constants. `None` for anything else.
pub fn string_pieces(f: &KtFile, e: u32) -> Option<Vec<Piece>> {
    let tree = f.tree;
    let e = psi::deparenthesize(f, e);
    match tree.k(e) {
        K::StringTemplate => {
            let raw = f.text(e).starts_with(b"\"\"\"");
            let mut s = String::new();
            for c in tree.children(e) {
                match tree.k(c) {
                    K::LiteralStringEntry => s.push_str(f.text_str(c)),
                    K::EscapeStringEntry if !raw => s.push(unescape(f.text(c))?),
                    _ => return None,
                }
            }
            Some(vec![Piece::Lit(s.into())])
        }
        K::NameRef => Some(vec![Piece::Ref(ident(f.text(e)))]),
        K::Binary => {
            let op = tree.child(e, K::OperationRef)?;
            if f.text(op) != b"+" {
                return None;
            }
            let mut it = tree.children(e).filter(|&c| c != op);
            let (l, r) = (it.next()?, it.next()?);
            let mut out = string_pieces(f, l)?;
            out.extend(string_pieces(f, r)?);
            Some(out)
        }
        _ => None,
    }
}

/// The character an escape of a string literal stands for.
fn unescape(t: &[u8]) -> Option<char> {
    match t {
        b"\\t" => Some('\t'),
        b"\\b" => Some('\u{8}'),
        b"\\n" => Some('\n'),
        b"\\r" => Some('\r'),
        b"\\'" => Some('\''),
        b"\\\"" => Some('"'),
        b"\\\\" => Some('\\'),
        b"\\$" => Some('$'),
        _ => {
            let hex = t.strip_prefix(b"\\u").filter(|h| h.len() == 4)?;
            char::from_u32(u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?)
        }
    }
}

fn push(s: &mut FileStub, d: Decl) -> u32 {
    let id = s.decls.len() as u32;
    if d.parent != NONE {
        s.decls[d.parent as usize].children.push(id);
    }
    s.decls.push(d);
    id
}

fn members(f: &KtFile, container: u32, parent: u32, s: &mut FileStub) {
    let outer_fq: String = if parent == NONE { s.package.to_string() } else { s.decls[parent as usize].fq.to_string() };
    let qualify = |name: &str| if outer_fq.is_empty() { name.to_string() } else { format!("{outer_fq}.{name}") };
    let blank = |kind: DeclKind, name: Box<str>| Decl {
        kind,
        name,
        fq: "".into(),
        parent,
        flags: 0,
        type_params: Vec::new(),
        type_param_variance: Vec::new(),
        type_param_bounds: Vec::new(),
        receiver: None,
        params: Vec::new(),
        ret: Hint::None,
        supers: Vec::new(),
        delegated: 0,
        children: Vec::new(),
        node: NONE,
        composable_alias: false,
    };
    for c in f.tree.children(container) {
        match f.tree.k(c) {
            K::Class | K::ObjectDeclaration => {
                let is_object = f.tree.k(c) == K::ObjectDeclaration;
                let kind = if is_object {
                    if psi::is_companion(f, c) {
                        DeclKind::Companion
                    } else {
                        DeclKind::Object
                    }
                } else if psi::is_interface(f, c) {
                    DeclKind::Interface
                } else if psi::is_enum(f, c) {
                    DeclKind::EnumClass
                } else if f.has_modifier(c, Soft::Annotation) {
                    DeclKind::AnnotationClass
                } else {
                    DeclKind::Class
                };
                let name = match f.name(c) {
                    Some(n) => ident(n),
                    None if kind == DeclKind::Companion => "Companion".into(),
                    None => continue,
                };
                let mut d = blank(kind, name.clone());
                d.node = c;
                d.fq = qualify(&name).into();
                d.flags = modifiers(f, c);
                // `fun interface`: the parser puts `fun` in the modifier list.
                let fun_kw = f.own_token(c, T::Fun).or_else(|| f.tree.child(c, K::ModifierList).and_then(|m| f.own_token(m, T::Fun)));
                if kind == DeclKind::Interface && fun_kw.is_some() {
                    d.flags |= flag::FUN_INTERFACE;
                }
                if kind == DeclKind::Class && (f.has_modifier(c, Soft::Value) || f.has_modifier(c, Soft::Inline)) {
                    d.flags |= flag::VALUE;
                }
                d.type_params = type_params(f, c);
                type_param_info(f, c, &mut d);
                if let Some(list) = f.tree.child(c, K::SuperTypeList) {
                    for e in f.tree.children(list) {
                        if let Some(t) = f.tree.child(e, K::TypeReference) {
                            if f.tree.k(e) == K::DelegatedSuperTypeEntry && d.supers.len() < 64 {
                                d.delegated |= 1 << d.supers.len();
                            }
                            d.supers.push(text(f, t));
                        }
                        if f.tree.k(e) == K::DelegatedSuperTypeEntry {
                            d.flags |= flag::DELEGATES;
                        }
                    }
                }
                let id = push(s, d);
                if let Some(pc) = f.tree.child(c, K::PrimaryConstructor) {
                    let mut ctor = blank(DeclKind::Ctor, "<init>".into());
                    ctor.parent = id;
                    ctor.node = pc;
                    ctor.flags = modifiers(f, pc);
                    ctor.params = params(f, pc);
                    push(s, ctor);
                    for p in psi::value_params(f, pc) {
                        let var = f.own_token(p, T::Var).is_some();
                        if !var && f.own_token(p, T::Val).is_none() {
                            continue;
                        }
                        let Some(pn) = f.name(p) else { continue };
                        let mut prop = blank(DeclKind::Prop, ident(pn));
                        prop.parent = id;
                        prop.node = p;
                        prop.flags = modifiers(f, p) | flag::CTOR_PROP | if var { flag::VAR } else { 0 };
                        prop.ret = f.tree.child(p, K::TypeReference).map(|t| Hint::Text(text(f, t))).unwrap_or(Hint::None);
                        push(s, prop);
                    }
                }
                if let Some(body) = f.tree.child(c, K::ClassBody) {
                    members(f, body, id, s);
                }
            }
            K::EnumEntry => {
                if let Some(n) = f.name(c) {
                    let mut d = blank(DeclKind::EnumEntry, ident(n));
                    d.node = c;
                    push(s, d);
                }
            }
            K::SecondaryConstructor => {
                let mut d = blank(DeclKind::Ctor, "<init>".into());
                d.node = c;
                d.flags = modifiers(f, c);
                d.params = params(f, c);
                push(s, d);
            }
            K::Fun => {
                let Some(n) = f.name(c) else { continue };
                let mut d = blank(DeclKind::Fun, ident(n));
                d.node = c;
                d.flags = modifiers(f, c);
                d.type_params = type_params(f, c);
                type_param_info(f, c, &mut d);
                d.params = params(f, c);
                let (recv, ty) = receiver_and_type(f, c);
                d.receiver = recv.map(|t| text(f, t));
                if has_contract(f, c) {
                    d.flags |= flag::CONTRACT;
                }
                if f.tree.child(c, K::ModifierList).is_some_and(|m| f.tree.child(m, K::ContextReceiverList).is_some()) {
                    d.flags |= flag::CONTEXT;
                }
                if f.has_modifier(c, Soft::Inline) {
                    d.flags |= flag::INLINE;
                    if psi::value_params(f, c).any(|p| f.has_modifier(p, Soft::Noinline) || f.has_modifier(p, Soft::Crossinline)) {
                        d.flags |= flag::INLINE_MIXED;
                    }
                }
                d.ret = match ty {
                    Some(t) => Hint::Text(text(f, t)),
                    None if psi::body_block(f, c).is_some() => Hint::Unit,
                    None => match psi::body_expression(f, c) {
                        Some(e) => hint_of(f, e),
                        // No body and no type: an abstract or interface function returning Unit.
                        None => Hint::Unit,
                    },
                };
                push(s, d);
            }
            K::Property => {
                let Some(n) = f.name(c) else { continue };
                let mut d = blank(DeclKind::Prop, ident(n));
                d.node = c;
                d.flags = modifiers(f, c) | if f.own_token(c, T::Var).is_some() { flag::VAR } else { 0 };
                if f.tree.child(c, K::PropertyDelegate).is_some() {
                    d.flags |= flag::DELEGATED;
                }
                if f.tree.children(c).any(|a| f.tree.k(a) == K::PropertyAccessor && is_getter(f, a)) {
                    d.flags |= flag::GETTER;
                }
                d.type_params = type_params(f, c);
                let (recv, ty) = receiver_and_type(f, c);
                d.receiver = recv.map(|t| text(f, t));
                d.ret = match ty {
                    Some(t) => Hint::Text(text(f, t)),
                    None if f.tree.child(c, K::PropertyDelegate).is_some() => Hint::None,
                    None => psi::initializer(f, c).map(|e| hint_of(f, e)).unwrap_or(Hint::None),
                };
                push(s, d);
            }
            K::TypeAlias => {
                let Some(n) = f.name(c) else { continue };
                let name = ident(n);
                let mut d = blank(DeclKind::TypeAlias, name.clone());
                d.node = c;
                d.fq = qualify(&name).into();
                d.flags = modifiers(f, c);
                d.type_params = type_params(f, c);
                let rhs = f.tree.child(c, K::TypeReference);
                d.composable_alias = rhs.is_some_and(|t| is_composable_type(f, t));
                d.ret = rhs.map(|t| Hint::Text(text(f, t))).unwrap_or(Hint::None);
                push(s, d);
            }
            _ => {}
        }
    }
}

/// A declaration: the index of its file in `World::files`, and its index in that file's `decls`.
pub type DeclId = (u32, u32);

/// Every declaration of the project's Kotlin sources, and the libraries.
pub struct World {
    pub files: Vec<FileStub>,
    by_file: FxMap<u32, u32>,
    /// Classes, objects and typealiases by qualified name. A unique declaration is stored directly
    /// as `(file_idx, decl_idx)`; a name declared more than once is stored with `file_idx == u32::MAX`
    /// and `decl_idx` indexing into `ambiguous_lists` so every lookup hits one hash table.
    classifiers: FxMap<Box<str>, DeclId>,
    ambiguous_lists: Vec<Vec<DeclId>>,
    /// Top-level functions and properties, by package, then by name.
    top: FxMap<Box<str>, FxMap<Box<str>, Vec<DeclId>>>,
    /// Every package with a declaration, and every prefix of one.
    packages: FxSet<Box<str>>,
    pub cp: Classpath,
    /// Whether a classpath was given. Without one every library name is unknown.
    pub has_cp: bool,
    /// Every name the default imports' packages declare in the libraries. Most names a file
    /// uses are not among them, and asking each package about each would be most of the work.
    default_names: FxSet<Box<str>>,
    /// Each declaration's signature once a worker has resolved it, for all of them.
    sigs: Vec<Vec<std::sync::OnceLock<std::sync::Arc<super::Sig>>>>,
    /// See `nothing_names`.
    nothing: std::sync::OnceLock<NothingNames>,
    /// Names in `DEFAULT_IMPORTS` whose library callables return `Nothing` (e.g. `TODO`, `error`),
    /// cached once per `World` so `lib_may_be_nothing` avoids querying all 10 default packages per identifier.
    default_nothing: std::sync::OnceLock<FxSet<Box<str>>>,
    /// Retained Pass-1 syntax trees indexed by `FileStub::file`, so Pass-2 checks reading
    /// annotations from another project file never need to re-lex or re-parse it.
    pub(crate) parsed: Vec<Option<crate::engine::ParsedKt>>,
    /// Cross-worker L2 shared semantic caches (linearizations, library/project members, defaults),
    /// backed by sharded `RwLock`s so worker threads never recompute the same class/package data.
    pub(super) shared: super::SemShared,
    /// Per-module visibility graph and active variants from `.greenlight/model` (multi-module
    /// Gradle builds only; `None` in flat or single-module runs).
    module_scope: Option<ModuleScope>,
}

/// Compact per-module visibility bitsets + active variant lists built from `.greenlight/model`.
pub struct ModuleScope {
    words: usize,
    enforce_project_vis: bool,
    /// `main_vis[m * words .. (m + 1) * words]`: bit `t` set iff module `m`'s main sources can see module `t`.
    main_vis: Vec<u64>,
    /// `test_vis[m * words .. (m + 1) * words]`: bit `t` set iff module `m`'s test sources can see module `t`.
    test_vis: Vec<u64>,
    /// Per module: active non-test Android variant names (empty for JVM modules or unknown).
    active_variants: Vec<Vec<Box<str>>>,
    /// Per module: optional archive mask for main sources (`None` = union classpath).
    main_libs: Vec<Option<crate::classpath::ArchiveMask>>,
    /// Per module: optional archive mask for test sources (`None` = union classpath).
    test_libs: Vec<Option<crate::classpath::ArchiveMask>>,
}

impl ModuleScope {
    pub fn new(num_modules: usize) -> Self {
        let words = num_modules.div_ceil(64).max(1);
        let mut main_vis = vec![0u64; num_modules * words];
        let mut test_vis = vec![0u64; num_modules * words];
        for m in 0..num_modules {
            let bit = 1u64 << (m & 63);
            main_vis[m * words + (m >> 6)] |= bit;
            test_vis[m * words + (m >> 6)] |= bit;
        }
        Self {
            words,
            enforce_project_vis: true,
            main_vis,
            test_vis,
            active_variants: vec![Vec::new(); num_modules],
            main_libs: vec![None; num_modules],
            test_libs: vec![None; num_modules],
        }
    }

    pub fn set_enforce_project_vis(&mut self, enforce: bool) {
        self.enforce_project_vis = enforce;
    }

    pub fn allow_main(&mut self, from: usize, target: usize) {
        let bit = 1u64 << (target & 63);
        self.main_vis[from * self.words + (target >> 6)] |= bit;
        self.test_vis[from * self.words + (target >> 6)] |= bit;
    }

    pub fn allow_test(&mut self, from: usize, target: usize) {
        let bit = 1u64 << (target & 63);
        self.test_vis[from * self.words + (target >> 6)] |= bit;
    }

    pub fn set_active_variants(&mut self, m: usize, variants: Vec<Box<str>>) {
        self.active_variants[m] = variants;
    }

    pub fn set_main_libs(&mut self, m: usize, mask: crate::classpath::ArchiveMask) {
        if m < self.main_libs.len() {
            self.main_libs[m] = Some(mask);
        }
    }

    pub fn set_test_libs(&mut self, m: usize, mask: crate::classpath::ArchiveMask) {
        if m < self.test_libs.len() {
            self.test_libs[m] = Some(mask);
        }
    }

    pub fn libs_for(&self, m: usize, is_test: bool) -> Option<&crate::classpath::ArchiveMask> {
        if is_test {
            self.test_libs.get(m).and_then(Option::as_ref).or_else(|| self.main_libs.get(m).and_then(Option::as_ref))
        } else {
            self.main_libs.get(m).and_then(Option::as_ref)
        }
    }

    #[inline]
    fn vis_bit(&self, from: usize, is_test: bool, target: usize) -> bool {
        if !self.enforce_project_vis {
            return true;
        }
        let table = if is_test { &self.test_vis } else { &self.main_vis };
        let idx = from * self.words + (target >> 6);
        table.get(idx).is_some_and(|w| (w & (1u64 << (target & 63))) != 0)
    }
}

/// The names of the project's declarations whose type may be `Nothing` (or `Nothing?`), made
/// once per run without resolving anything: what a body must mention for a call or a read in it
/// to be of type `Nothing` (flow typing's dead code).
#[derive(Default)]
pub struct NothingNames {
    /// `Nothing`, and the project's typealiases of it, as written in a type.
    pub types: FxSet<Box<str>>,
    /// Functions and properties declared with such a type, or a function type returning one,
    /// or given a value of a call of such a function (`val x = fail()`).
    pub names: FxSet<Box<str>>,
}

/// Whether a type as written is `Nothing`, `Nothing?`, or a function type returning one, by the
/// names in `types`.
pub fn nothing_text(t: &str, types: &FxSet<Box<str>>) -> bool {
    let mut t = t.trim();
    if let Some(i) = t.rfind("->") {
        t = t[i + 2..].trim();
    }
    let t = t.trim_end_matches([')', '?', ' ']).trim_start_matches(['(', ' ']);
    types.contains(t) || t.rsplit('.').next().is_some_and(|s| types.contains(s))
}

impl World {
    pub fn build(mut files: Vec<FileStub>, cp: Classpath, has_cp: bool) -> World {
        // File order decides nothing below, but keep the table the same from run to run.
        files.sort_by_key(|f| f.file);
        let mut w = World {
            files,
            by_file: FxMap::default(),
            classifiers: FxMap::default(),
            ambiguous_lists: Vec::new(),
            top: FxMap::default(),
            packages: FxSet::default(),
            cp,
            has_cp,
            default_names: FxSet::default(),
            sigs: Vec::new(),
            nothing: std::sync::OnceLock::new(),
            default_nothing: std::sync::OnceLock::new(),
            parsed: Vec::new(),
            shared: super::SemShared::default(),
            module_scope: None,
        };
        for (fi, f) in w.files.iter().enumerate() {
            w.by_file.insert(f.file, fi as u32);
            if f.script {
                continue;
            }
            if !f.decls.is_empty() {
                let mut p: &str = &f.package;
                while !p.is_empty() && w.packages.insert(p.into()) {
                    p = p.rfind('.').map_or("", |i| &p[..i]);
                }
            }
            for (di, d) in f.decls.iter().enumerate() {
                let id = (fi as u32, di as u32);
                if d.kind.is_classifier() {
                    match w.classifiers.get_mut(&d.fq) {
                        Some(slot) if slot.0 == u32::MAX => {
                            w.ambiguous_lists[slot.1 as usize].push(id);
                        }
                        Some(slot) => {
                            let first = *slot;
                            let idx = w.ambiguous_lists.len() as u32;
                            w.ambiguous_lists.push(vec![first, id]);
                            *slot = (u32::MAX, idx);
                        }
                        None => {
                            w.classifiers.insert(d.fq.clone(), id);
                        }
                    }
                } else if d.parent == NONE && matches!(d.kind, DeclKind::Fun | DeclKind::Prop) {
                    w.top.entry(f.package.clone()).or_default().entry(d.name.clone()).or_default().push(id);
                }
            }
        }
        w.sigs = w.files.iter().map(|f| f.decls.iter().map(|_| std::sync::OnceLock::new()).collect()).collect();
        if has_cp {
            for d in crate::rules::android::DEFAULT_IMPORTS {
                w.default_names.extend(w.cp.names_in(d));
            }
        }
        w
    }

    /// Whether a default import's package may declare `name` in the libraries.
    pub fn default_import_may_have(&self, name: &str) -> bool {
        // The classes of function types are in no file.
        self.default_names.contains(name) || name.contains("Function")
    }

    pub fn file_stub(&self, file: u32) -> Option<&FileStub> {
        self.by_file.get(&file).map(|&i| &self.files[i as usize])
    }

    pub fn file_index(&self, file: u32) -> Option<u32> {
        self.by_file.get(&file).copied()
    }

    #[inline]
    pub fn sig_cell(&self, id: DeclId) -> &std::sync::OnceLock<std::sync::Arc<super::Sig>> {
        &self.sigs[id.0 as usize][id.1 as usize]
    }

    #[inline]
    pub fn decl(&self, id: DeclId) -> &Decl {
        &self.files[id.0 as usize].decls[id.1 as usize]
    }

    /// A project class, object or typealias by qualified name, if exactly one is declared.
    #[inline]
    pub fn classifier(&self, fq: &str) -> Option<DeclId> {
        self.classifiers.get(fq).copied().filter(|id| id.0 != u32::MAX)
    }

    /// Whether the project declares some class, object or typealias name more than once (so that
    /// what such a name means depends on the file asking).
    pub fn has_ambiguous(&self) -> bool {
        !self.ambiguous_lists.is_empty()
    }

    /// Whether the project declares this name more than once.
    #[inline]
    pub fn is_ambiguous(&self, fq: &str) -> bool {
        self.classifiers.get(fq).is_some_and(|id| id.0 == u32::MAX)
    }

    /// The project class, object or typealias `fq` as the file `from` (an index into `files`)
    /// sees it. A name declared once is that declaration. A name declared more than once is the
    /// declaration in `from` itself, else the only one in `from`'s source set directory, else the
    /// only one in a source set of the same name (`androidMain` of another module); none when
    /// that does not settle it, as without a file.
    pub fn set_module_scope(&mut self, scope: ModuleScope) {
        self.module_scope = Some(scope);
    }

    /// Per-module library archive mask for a file's `(module, is_test)`, if active.
    #[inline]
    pub fn archive_mask(&self, module: u32, is_test: bool) -> Option<&crate::classpath::ArchiveMask> {
        self.module_scope.as_ref()?.libs_for(module as usize, is_test)
    }

    /// Whether file index `from` (into `self.files`) can see project declarations in `target`.
    /// Always `true` when no multi-module model scope is active.
    #[inline]
    pub fn can_see(&self, from: u32, target: u32) -> bool {
        if from == target {
            return true;
        }
        let Some(scope) = &self.module_scope else { return true };
        let f = &self.files[from as usize];
        let t = &self.files[target as usize];
        if f.module == NONE || t.module == NONE {
            return true;
        }
        if t.is_test {
            return f.is_test && f.module == t.module;
        }
        if !scope.vis_bit(f.module as usize, f.is_test, t.module as usize) {
            return false;
        }
        if !t.source_set.is_empty() && &*t.source_set != "main" {
            let tm = t.module as usize;
            let active = &scope.active_variants[tm];
            if !active.is_empty() {
                if f.module == t.module && f.source_set == t.source_set {
                    return true;
                }
                return active.iter().any(|v| crate::model::variant_builds_set(v, &t.source_set));
            }
        }
        true
    }

    /// Like [`can_see`], taking `from`'s engine file number (`FileStub::file`).
    #[inline]
    pub fn can_see_file(&self, from_file: u32, target: u32) -> bool {
        match self.by_file.get(&from_file) {
            Some(&from_idx) => self.can_see(from_idx, target),
            None => true,
        }
    }

    #[inline]
    pub fn classifier_from(&self, fq: &str, from: Option<u32>) -> Option<DeclId> {
        let id = *self.classifiers.get(fq)?;
        if id.0 != u32::MAX {
            return match from {
                Some(f) if !self.can_see(f, id.0) => None,
                _ => Some(id),
            };
        }
        let all = &self.ambiguous_lists[id.1 as usize];
        let from = from?;
        if let Some(&id) = all.iter().find(|d| d.0 == from) {
            return Some(id);
        }
        if self.module_scope.is_some() {
            let mut vis = all.iter().filter(|d| self.can_see(from, d.0));
            if let (Some(&only_vis), None) = (vis.next(), vis.next()) {
                return Some(only_vis);
            }
        }
        let set = &*self.files[from as usize].set;
        if set.is_empty() {
            return None;
        }
        let only = |same: &dyn Fn(&str) -> bool| {
            let mut hit = all.iter().filter(|d| self.can_see(from, d.0) && same(&self.files[d.0 as usize].set));
            match (hit.next(), hit.next()) {
                (Some(&id), None) => Some(id),
                _ => None,
            }
        };
        fn set_name(s: &str) -> &str {
            s.rsplit('/').next().unwrap_or("")
        }
        only(&|s: &str| s == set)
            .or_else(|| {
                let mine = set_name(set);
                only(&|s: &str| !s.is_empty() && set_name(s) == mine)
            })
            .or_else(|| {
                // KMP `expect` / `actual`: when every visible duplicate is an `expect` or `actual`
                // declaration across distinct KMP source sets (`commonMain`/`commonTest` + target
                // `*Main`/`*Test`), fall back to the single `expect` contract so cross-target and
                // cross-module callers do not collapse to `Unknown`.
                let mut expect_hit: Option<DeclId> = None;
                let mut expect_count = 0usize;
                let mut vis_count = 0usize;
                for &d in all {
                    if !self.can_see(from, d.0) {
                        continue;
                    }
                    vis_count += 1;
                    let fl = self.decl(d).flags;
                    if fl & (flag::EXPECT | flag::ACTUAL) == 0 {
                        return None;
                    }
                    let ss = &*self.files[d.0 as usize].source_set;
                    if fl & flag::EXPECT != 0 {
                        if !ss.starts_with("common") {
                            return None;
                        }
                        expect_hit = Some(d);
                        expect_count += 1;
                    } else if ss.is_empty() || ss.starts_with("common") || !(ss.ends_with("Main") || ss.ends_with("Test")) {
                        return None;
                    }
                }
                if vis_count > 1 && expect_count == 1 { expect_hit } else { None }
            })
    }

    pub fn top_level(&self, package: &str, name: &str) -> &[DeclId] {
        self.top.get(package).and_then(|p| p.get(name)).map_or(&[], |v| v.as_slice())
    }

    pub fn has_project_package(&self, package: &str) -> bool {
        self.packages.contains(package)
    }

    pub fn has_package(&self, package: &str) -> bool {
        self.packages.contains(package) || self.cp.has_package(package)
    }

    /// Runs `op` with a `KtFile` for project file index `fi`, reusing the cached Pass-1 parse tree
    /// when available and falling back to re-parsing `fs.src` otherwise.
    pub fn with_file<R>(&self, fi: u32, cur_file: u32, cur_f: &KtFile, op: impl FnOnce(&KtFile) -> R) -> R {
        let fs = &self.files[fi as usize];
        if fs.file == cur_file {
            return op(cur_f);
        }
        if let Some(pk) = self.parsed.get(fs.file as usize).and_then(|p| p.as_ref()) {
            let f = KtFile::new("", &fs.src, &pk.lexed, &pk.tree);
            return op(&f);
        }
        let mut ws = crate::kotlin::KtWorkspace::default();
        ws.parse(&fs.src);
        let f = KtFile::new("", &fs.src, &ws.lexed, &ws.tree);
        op(&f)
    }

    /// See `NothingNames`. A declaration of another file without a declared type is typed by
    /// the resolver only when it is a call of a plain name (`Hint::CallOf`): those are followed.
    pub fn nothing_names(&self) -> &NothingNames {
        self.nothing.get_or_init(|| {
            let mut out = NothingNames::default();
            out.types.insert("Nothing".into());
            out.types.insert("kotlin.Nothing".into());
            loop {
                let before = (out.types.len(), out.names.len());
                for fs in &self.files {
                    for d in &fs.decls {
                        match (&d.kind, &d.ret) {
                            (DeclKind::TypeAlias, Hint::Text(t)) if nothing_text(t, &out.types) && !t.contains("->") => {
                                out.types.insert(d.name.clone());
                                out.types.insert(d.fq.clone());
                            }
                            (DeclKind::Fun | DeclKind::Prop, Hint::Text(t)) if nothing_text(t, &out.types) => {
                                out.names.insert(d.name.clone());
                            }
                            (DeclKind::Fun | DeclKind::Prop, Hint::CallOf(c)) if !out.names.contains(&d.name) && (out.names.contains(c) || self.lib_may_be_nothing(fs, c)) => {
                                out.names.insert(d.name.clone());
                            }
                            _ => {}
                        }
                    }
                }
                if (out.types.len(), out.names.len()) == before {
                    break;
                }
            }
            out
        })
    }

    /// Names declared in `DEFAULT_IMPORTS` whose library callables may return `Nothing`, cached once.
    fn default_nothing_names(&self) -> &FxSet<Box<str>> {
        self.default_nothing.get_or_init(|| {
            let mut out = FxSet::default();
            if !self.has_cp {
                return out;
            }
            let is_nothing = |t: &Ty| match t {
                Ty::Class { fq, args, .. } => &**fq == "kotlin.Nothing" || ((fq.starts_with("kotlin.Function") || fq.starts_with("kotlin.coroutines.SuspendFunction")) && args.last().is_some_and(|a| ty::is_class(&a.ty, "kotlin.Nothing"))),
                _ => false,
            };
            for p in crate::rules::android::DEFAULT_IMPORTS {
                for name in self.cp.names_in(p) {
                    if self.cp.callables(p, &name).iter().any(|c| is_nothing(&c.ret)) {
                        out.insert(name);
                    }
                }
            }
            out
        })
    }

    /// Whether a top-level function or property of the libraries that a file can call by this
    /// name may be of type `Nothing`: in the default imports' packages, the file's own, those it
    /// imports with `*`, and what it imports by this name. (Members of library classes are not
    /// looked at.)
    pub fn lib_may_be_nothing(&self, fs: &FileStub, name: &str) -> bool {
        if !self.has_cp {
            return false;
        }
        if self.default_nothing_names().contains(name) {
            return true;
        }
        let is_nothing = |t: &Ty| match t {
            Ty::Class { fq, args, .. } => &**fq == "kotlin.Nothing" || ((fq.starts_with("kotlin.Function") || fq.starts_with("kotlin.coroutines.SuspendFunction")) && args.last().is_some_and(|a| ty::is_class(&a.ty, "kotlin.Nothing"))),
            _ => false,
        };
        let has = |package: &str, n: &str| self.cp.has_package(package) && self.cp.callables(package, n).iter().any(|c| is_nothing(&c.ret));
        if has(&fs.package, name) {
            return true;
        }
        fs.imports.iter().any(|imp| {
            if imp.star {
                has(&imp.path, name)
            } else if &*imp.name == name {
                let (p, last) = imp.path.rsplit_once('.').unwrap_or(("", &imp.path));
                has(p, last)
            } else {
                false
            }
        })
    }
}
