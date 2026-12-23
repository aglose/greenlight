//! Kotlin rule module -> Rust: types, expressions, conditions.
use super::types::{whole, Types};
use greenlight::classpath::{Null, Ty as KTy};
use greenlight::kotlin::{KtFile, K};
use greenlight::rulesrc::admit;
use greenlight::rulesrc::allow::{RowId, Table};
use greenlight::rulesrc::ir::*;
use greenlight::rulesrc::lower::Lowered;
use greenlight::rulesrc::psi::{classes, PsiClass};
use greenlight::rulesrc::spec::ApiGen;
use greenlight::sem::{flow::Nn, stub, Cache, Sem};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// Who owns a string or a collection: a literal, the file, someone else for now, the value itself, a `&mut`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum O { S, F, B, O, M }

/// A Rust type of the output.
#[derive(Clone, PartialEq, Debug)]
pub enum R {
    Unit, Never, Bool, Int, Long, Char, Null, Open, Str(O), Node(Rc<str>), Opt(Box<R>), List(Box<R>, O), Set(Box<R>, O), Map(Box<R>, Box<R>, O), Seq(Box<R>), Pair(Box<R>, Box<R>),
    X(&'static str), Regex(O), Match(O), Entity, Finding, Issue(O), Config, Rule, Proj(ClassId), Fn(Vec<R>, Box<R>), Class(Rc<str>), Debt,
}
pub fn node(c: &str) -> R { R::Node(c.into()) }
pub fn opt(r: R) -> R { if matches!(r, R::Opt(_)) { r } else { R::Opt(Box::new(r)) } }
pub fn list(r: R) -> R { R::List(Box::new(r), O::O) }
// The classes printed as structs: not `Copy`.
thread_local! { pub static STRUCTS: std::cell::RefCell<HashSet<ClassId>> = Default::default(); }
impl R {
    pub fn copy(&self) -> bool {
        match self { R::Str(O::O) | R::Regex(O::O) | R::Match(O::O) | R::Issue(O::O) | R::Entity | R::Finding | R::Seq(_) | R::Fn(..) => false, R::Proj(c) => !STRUCTS.with(|s| s.borrow().contains(c)), R::List(_, o) | R::Set(_, o) | R::Map(_, _, o) => matches!(o, O::B | O::S), R::Opt(x) => x.copy(), R::Pair(a, b) => a.copy() && b.copy(), _ => true }
    }
    pub fn inner(&self) -> &R { if let R::Opt(x) = self { x } else { self } }
    fn life(&self) -> bool { match self { R::Str(O::F) | R::Node(_) | R::X("FqName" | "Name" | "ImportPath") => true, R::Opt(x) | R::List(x, _) | R::Set(x, _) | R::Seq(x) => x.life(), R::Pair(a, b) | R::Map(a, b, _) => a.life() || b.life(), _ => false } }
    /// Strings owned, collections owned: what a field or a result holds.
    pub fn owned(&self) -> R {
        match self { R::Str(O::S) => R::Str(O::S), R::Str(_) => R::Str(O::O), R::Regex(_) => R::Regex(O::O), R::Match(_) => R::Match(O::O), R::Issue(_) => R::Issue(O::O), R::Opt(x) => opt(x.owned()), R::List(x, _) => R::List(Box::new(x.owned()), O::O), R::Set(x, _) => R::Set(Box::new(x.owned()), O::O), R::Map(k, v, _) => R::Map(Box::new(k.owned()), Box::new(v.owned()), O::O), R::Pair(a, b) => R::Pair(Box::new(a.owned()), Box::new(b.owned())), r => r.clone() }
    }
    fn has(&self, f: &dyn Fn(&R) -> bool) -> bool { f(self) || match self { R::Opt(x) | R::List(x, _) | R::Set(x, _) | R::Seq(x) => x.has(f), R::Pair(a, b) | R::Map(a, b, _) => a.has(f) || b.has(f), _ => false } }
}

#[derive(Clone, Debug)]
pub enum Part { Lit(String), Arg(String) }
/// A printed expression.
#[derive(Clone, Debug)]
pub struct E { pub s: String, pub t: R, pub p: u8, pub place: bool, pub tmp: bool, pub chain: Option<(String, String, String)>, pub parts: Option<Vec<Part>> }
pub fn e(s: impl Into<String>, t: R) -> E { E { s: s.into(), t, p: 10, place: false, tmp: false, chain: None, parts: None } }
impl E {


    /// As a receiver.
    pub fn r(&self) -> String { if self.p < 10 { format!("({})", self.s) } else { self.s.clone() } }
    pub fn min(&self, p: u8) -> String { if self.p < p { format!("({})", self.s) } else { self.s.clone() } }
}
pub type Res<T> = Result<T, String>;

#[derive(Clone, Debug)]
pub struct Var { pub name: String, pub t: R }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Jump { Fun, Closure, Loop, Inline }
#[derive(Clone, Debug)]
pub struct Frame { pub fun: Option<FunId>, pub vars: HashMap<u16, Var>, pub this: bool, pub ext: Option<Var>, pub jump: Jump, pub ret: Option<R>, pub rets: Vec<R>, pub ctor: bool }

pub enum A { Ex(ExprId), E(E) }

pub struct Tables { pub members: HashMap<(String, String), (String, String)>, pub hooks: HashMap<String, (String, String)>, pub classes: HashSet<String> }

pub struct Gen<'a> {
    pub p: &'a Program, pub lo: &'a Lowered, pub kfs: &'a [KtFile<'a>], pub types: &'a Types, pub w: &'a stub::World, pub tb: &'a Tables, pub table: &'static Table, pub gen: ApiGen,
    pub class: ClassId, pub frames: Vec<Frame>, pub holes: Vec<(String, Pos, String)>, pub used_fields: BTreeSet<String>, pub fields: BTreeMap<String, R>,
    pub queue: Vec<FunId>, pub globals: Vec<(String, GlobalKey)>, pub enums: Vec<ClassId>, pub seen: HashSet<FunId>, pub rets: HashMap<FunId, R>, pub busy: Vec<FunId>, pub gtypes: HashMap<GlobalKey, R>,
    pub names: HashMap<FunId, String>, pub taken: HashMap<String, FunId>, pub gnames: HashMap<GlobalKey, String>, pub assigned: HashSet<(FunId, u16)>, pub throws: usize, pub mism: usize, pub sigs: HashMap<FunId, Rc<Sig>>, pub mutated: HashSet<(FunId, u16)>, pub loops: Vec<(FunId, u16)>, pub cspans: Vec<Vec<(usize, usize)>>, pub used_comments: HashSet<(u32, usize)>, pub ctor_reads: BTreeSet<String>, pub gclass: Option<ClassId>, pub gparts: HashMap<String, Vec<Part>>, pub extra: Vec<(String, R, String)>, pub oracle: BTreeSet<String>, pub enum_props: Vec<(ClassId, String, R)>, pub ctor_vals: HashMap<String, R>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GlobalKey { G(GlobalId), Obj(ClassId, u16) }
pub struct Sig { pub ext: Option<R>, pub params: Vec<R>, pub ret: Option<R> }

pub fn snake(s: &str) -> String {
    let c: Vec<char> = s.trim_matches('`').chars().collect();
    let mut o = String::new();
    for (i, &x) in c.iter().enumerate() {
        if x.is_uppercase() {
            if i > 0 && (!c[i - 1].is_uppercase() || c.get(i + 1).is_some_and(|n| n.is_lowercase())) && !o.ends_with('_') { o.push('_'); }
            o.extend(x.to_lowercase());
        } else if x.is_alphanumeric() || x == '_' { o.push(x) } else { o.push('_') }
    }
    match o.as_str() { "if" | "else" | "for" | "while" | "break" | "continue" | "return" | "true" | "false" | "box" | "as" | "async" | "await" | "const" | "crate" | "dyn" | "enum" | "extern" | "mut" | "pub" | "struct" | "trait" | "unsafe" | "abstract" | "become" | "do" | "final" | "gen" | "macro" | "override" | "priv" | "try" | "typeof" | "unsized" | "virtual" | "yield" | "type" | "match" | "fn" | "ref" | "use" | "mod" | "impl" | "move" | "loop" | "let" | "in" | "self" | "super" | "where" | "static" | "cx" | "_" | "" => o + "_", _ => o }
}
pub fn upper(s: &str) -> String { snake(s).to_uppercase().trim_end_matches('_').to_string() }

/// A Rust string literal.
pub fn lit(s: &str) -> String {
    if s.contains(['\\', '"']) && !s.chars().any(|c| c.is_control()) { let h = if s.contains("\"#") { "##" } else if s.contains('"') { "#" } else { "" }; return format!("r{h}\"{s}\"{h}"); }
    format!("\"{}\"", esc(s))
}
fn esc(s: &str) -> String { let mut o = String::new(); for c in s.chars() { match c { '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), '\t' => o.push_str("\\t"), '\r' => o.push_str("\\r"), c if c.is_control() => o.push_str(&format!("\\u{{{:x}}}", c as u32)), c => o.push(c) } } o }
pub fn word(text: &str, w: &str) -> bool {
    let id = |c: char| c.is_alphanumeric() || c == '_';
    let mut i = 0;
    while let Some(k) = text[i..].find(w) { let a = i + k; let b = a + w.len(); if !text[..a].chars().next_back().is_some_and(id) && !text[b..].chars().next().is_some_and(id) { return true; } i = b; }
    false
}
fn ident(s: &str) -> bool { !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_') && !s.starts_with(|c: char| c.is_numeric()) }

/// `"…"` or `format!("…", args)` of parts.
pub fn render(parts: &[Part]) -> E {
    let mut m: Vec<Part> = Vec::new();
    for q in parts { match (m.last_mut(), q) { (Some(Part::Lit(a)), Part::Lit(b)) => { a.push('\u{1}'); a.push_str(b) } _ => m.push(q.clone()) } }
    // `\u{1}`: where the Kotlin source breaks a concatenation; a long literal breaks there too.
    let total: usize = m.iter().map(|q| match q { Part::Lit(s) => s.len(), Part::Arg(a) => a.len() }).sum();
    let brk = |s: &str, f: bool| -> String { let mut o = String::new(); for (i, x) in s.split('\u{1}').enumerate() { let x = esc(x); let x = if f { x.replace('{', "{{").replace('}', "}}") } else { x }; if i > 0 && total > 100 && !x.starts_with(char::is_whitespace) && !x.is_empty() { o.push_str("\\\n") } o.push_str(&x) } o };
    if m.iter().all(|q| matches!(q, Part::Lit(_))) {
        let s: String = m.iter().map(|q| if let Part::Lit(s) = q { s.as_str() } else { "" }).collect();
        let c = if total > 100 { format!("\"{}\"", brk(&s, false)) } else { lit(&s.replace('\u{1}', "")) };
        let mut x = e(c, R::Str(O::S)); x.parts = Some(parts.to_vec()); return x;
    }
    let (mut f, mut args) = (String::new(), String::new());
    for q in &m { match q { Part::Lit(s) => f.push_str(&brk(s, true)), Part::Arg(a) if ident(a) => f.push_str(&format!("{{{a}}}")), Part::Arg(a) => { f.push_str("{}"); args.push_str(", "); args.push_str(a) } } }
    let mut x = e(format!("format!(\"{f}\"{args})"), R::Str(O::O)); x.parts = Some(parts.to_vec()); x
}

impl<'a> Gen<'a> {
    pub fn is_sub(&self, a: &str, b: &str) -> bool { a == b || b == "PsiElement" || match (classes::by_name(a), classes::by_name(b)) { (Some(x), Some(y)) => classes::is_subclass(self.gen, x, y), _ => false } }
    pub fn rs(&self, r: &R, lt: &str) -> String {
        let t = |r: &R| self.rs(r, lt);
        match r {
            R::Unit => "()".into(), R::Never => "!".into(), R::Bool => "bool".into(), R::Int => "i32".into(), R::Long => "i64".into(), R::Char => "Char".into(), R::Null | R::Open => "_".into(),
            R::Str(O::S) => "&'static str".into(), R::Str(O::F) => if lt.is_empty() { "&str".into() } else { format!("&{lt} str") }, R::Str(O::O) => "String".into(), R::Str(_) => "&str".into(),
            R::Node(c) => if lt.is_empty() { c.to_string() } else { format!("{c}<{lt}>") },
            R::Opt(x) => format!("Option<{}>", t(x)),
            R::List(x, O::S) => format!("&'static [{}]", t(x)), R::List(x, O::B) => format!("&[{}]", t(x)), R::List(x, O::M) => format!("&mut Vec<{}>", t(x)), R::List(x, _) => format!("Vec<{}>", t(x)),
            R::Set(x, o) => format!("{}LinkedSet<{}>", match o { O::B => "&", O::M => "&mut ", _ => "" }, t(x)), R::Map(k, v, o) => format!("{}LinkedMap<{}, {}>", match o { O::B => "&", O::M => "&mut ", _ => "" }, t(k), t(v)),
            R::Seq(x) => format!("Sequence<{}, {}>", if lt.is_empty() { "'_" } else { lt }, t(x)), R::Pair(a, b) => format!("({}, {})", t(a), t(b)),
            R::X(n @ ("FqName" | "Name" | "ImportPath")) => if lt.is_empty() { n.to_string() } else { format!("{n}<{lt}>") }, R::X(n) => n.to_string(),
            R::Regex(O::O) => "Regex".into(), R::Regex(_) => "&Regex".into(), R::Match(O::O) => "MatchResult".into(), R::Match(_) => "&MatchResult".into(), R::Entity => "Entity".into(), R::Finding => "Finding".into(), R::Issue(O::O) => "Issue".into(), R::Issue(_) => "&Issue".into(), R::Config => "&Config".into(), R::Rule => "Rule".into(), R::Debt => "()".into(),
            R::Proj(c) => format!("{}{}", self.p.sym(self.p.classes[*c as usize].name), if !lt.is_empty() && self.struct_life(*c) { format!("<{lt}>") } else { String::new() }), R::Fn(a, b) => format!("impl Fn({}){}", a.iter().map(|x| self.rs(x, "")).collect::<Vec<_>>().join(", "), if **b == R::Unit { String::new() } else { format!(" -> {}", self.rs(b, "")) }), R::Class(c) => c.to_string(),
        }
    }
    /// The resolver's type as ours; strings and collections get owner `o`.
    pub fn from_ty(&self, t: &KTy, o: O) -> Res<R> {
        let KTy::Class { fq, args, null, .. } = t else { return Err("a type the resolver leaves open".into()) };
        let arg = |i: usize| -> Res<Box<R>> { match args.get(i) { Some(a) => self.from_ty(&a.ty, O::O).map(Box::new), None => Ok(Box::new(R::Open)) } };
        let short = fq.rsplit('.').next().unwrap_or(fq);
        let r = match &**fq {
            "kotlin.String" | "java.lang.String" | "kotlin.CharSequence" => R::Str(o), "kotlin.Boolean" | "java.lang.Boolean" => R::Bool, "kotlin.Int" | "java.lang.Integer" => R::Int, "kotlin.Long" => R::Long, "kotlin.Char" => R::Char, "kotlin.Unit" => R::Unit, "kotlin.Nothing" => if *null == Null::Nullable { return Ok(R::Null) } else { return Ok(R::Never) },
            "kotlin.collections.List" | "kotlin.collections.Collection" | "kotlin.collections.Iterable" | "java.util.List" | "java.util.Collection" => R::List(arg(0)?, o), "kotlin.collections.MutableList" | "kotlin.collections.MutableCollection" | "java.util.ArrayList" => R::List(arg(0)?, if o == O::B { O::M } else { o }), "kotlin.Array" => R::List(arg(0)?, o),
            "kotlin.collections.Set" => R::Set(arg(0)?, o), "kotlin.collections.MutableSet" | "java.util.LinkedHashSet" => R::Set(arg(0)?, if o == O::B { O::M } else { o }), "kotlin.collections.Map" => R::Map(arg(0)?, arg(1)?, o), "kotlin.collections.MutableMap" => R::Map(arg(0)?, arg(1)?, if o == O::B { O::M } else { o }),
            "kotlin.sequences.Sequence" => R::Seq(arg(0)?), "kotlin.Pair" | "kotlin.collections.Map.Entry" => R::Pair(arg(0)?, arg(1)?), "kotlin.text.Regex" => R::Regex(o), "kotlin.text.MatchResult" => R::Match(o), "kotlin.ranges.IntRange" => R::X("IntRange"),
            "org.jetbrains.kotlin.name.FqName" => R::X("FqName"), "org.jetbrains.kotlin.name.Name" => R::X("Name"), "org.jetbrains.kotlin.resolve.ImportPath" => R::X("ImportPath"), "com.intellij.openapi.util.TextRange" | "org.jetbrains.kotlin.com.intellij.openapi.util.TextRange" => R::X("TextRange"),
            "org.jetbrains.kotlin.lexer.KtModifierKeywordToken" | "org.jetbrains.kotlin.lexer.KtToken" | "org.jetbrains.kotlin.lexer.KtSingleValueToken" | "org.jetbrains.kotlin.lexer.KtKeywordToken" | "org.jetbrains.kotlin.com.intellij.psi.tree.IElementType" | "com.intellij.psi.tree.IElementType" => R::X("KtToken"),
            "io.gitlab.arturbosch.detekt.api.Config" | "dev.detekt.api.Config" => R::Config, "io.gitlab.arturbosch.detekt.api.Entity" | "dev.detekt.api.Entity" => R::Entity, "io.gitlab.arturbosch.detekt.api.Issue" => R::Issue(o), "io.gitlab.arturbosch.detekt.api.Rule" | "dev.detekt.api.Rule" => R::Rule, "io.gitlab.arturbosch.detekt.api.CodeSmell" | "io.gitlab.arturbosch.detekt.api.Finding" | "dev.detekt.api.Finding" => R::Finding,
            f if greenlight::sem::ty::is_fn_class(f) => { let Some((None, ps, r)) = greenlight::sem::ty::fn_parts(t) else { return Err("a function type with receiver".into()) }; R::Fn(ps.iter().map(|x| self.from_ty(x, O::B)).collect::<Res<_>>()?, Box::new(self.from_ty(r, O::O)?)) }
            "org.jetbrains.kotlin.psi.ValueArgument" => node("KtValueArgument"),
            f if f.contains(".psi.") || f.contains(".kdoc.") => { if classes::by_name(short).is_some() { node(short) } else { return Err(format!("PSI class {short} has no facade")) } }
            f => match self.p.class_by_fq(f) { Some(c) => self.proj_class(c)?, None => return Err(format!("type {short}")) },
        };
        Ok(if *null == Null::Nullable { opt(r) } else { r })
    }
    pub fn proj_class(&self, c: ClassId) -> Res<R> {
        let k = &self.p.classes[c as usize];
        if self.chain().contains(&c) { return Ok(R::Rule); }
        if k.kind == ClassKind::Enum && k.entries.iter().all(|x| x.class.is_none()) { return Ok(R::Proj(c)); }
        if self.is_struct(c) { return Ok(R::Proj(c)); }
        Err(if k.kind == ClassKind::Enum { "an enum with constructor arguments".into() } else { "a project class instance".into() })
    }
    /// A class that only holds what its constructor gets.
    pub fn is_struct(&self, c: ClassId) -> bool { let k = &self.p.classes[c as usize]; k.kind == ClassKind::Class && k.superclass.is_none() && k.interfaces.is_empty() && k.fields.len() == k.ctor_params.len() && !k.fields.iter().any(|f| f.mutable) && k.methods.is_empty() }
    pub fn struct_fields(&self, c: ClassId) -> Res<Vec<(String, R)>> { let p = self.p; let k = &p.classes[c as usize]; let mut v = Vec::new(); for q in k.ctor_params.iter() { let n = p.sym(q.name); let t = self.field_type(c, n).ok_or(format!("the type of a class's `{n}`"))?; if t.has_borrow() { return Err("a class that borrows".into()); } v.push((n.to_string(), t)) } Ok(v) }
    pub fn struct_life(&self, c: ClassId) -> bool { self.is_struct(c) && self.struct_fields(c).is_ok_and(|v| v.iter().any(|f| f.1.has_node())) }
    /// What the resolver says of an expression.
    pub fn known(&self, x: ExprId, o: O) -> Option<R> { let (t, nn, _) = self.types.get(&x)?; let r = self.from_ty(t, o).ok()?; Some(match nn { Nn::Nullable => opt(r), Nn::NotNull => r.inner().clone(), _ => r }) }
    pub fn type_ref(&self, file: u32, n: u32, o: O) -> Res<R> {
        let mut c = Cache::default(); let mut s = Sem::new(&self.kfs[file as usize], self.w, self.w.file_stub(file).unwrap(), &mut c);
        let t = s.type_of_ref(n); self.from_ty(&t, o).map_err(|m| format!("{m} (`{}`)", self.kfs[file as usize].text_str(n)))
    }
    pub fn sig(&mut self, f: FunId) -> Res<Rc<Sig>> {
        if let Some(s) = self.sigs.get(&f) { return Ok(s.clone()); }
        let fm = &self.p.funs[f as usize];
        let &(file, n) = self.lo.fun_nodes.get(&f).ok_or("a function without a declaration")?;
        let kf = &self.kfs[file as usize];
        let t = kf.tree;
        let mut decl = n; if t.k(n) == K::PropertyAccessor { decl = t.parent_of(n).unwrap(); }
        let (mut ext, mut ret, mut named) = (None, None, false);
        for c in t.children(decl) { match t.k(c) { K::Name => named = true, K::ValueParameterList => named = true, K::TypeReference if !named => ext = Some(c), K::TypeReference => ret = Some(c), _ => {} } }
        if ext.is_some() && fm.receiver.is_none() { if ret.is_none() && t.child(decl, K::Name).is_none() { ret = ext; } ext = None; }
        let ext = match ext { Some(c) => Some(self.type_ref(file, c, O::B)?), None => None };
        let ret = match ret { Some(c) => Some(self.type_ref(file, c, O::O)?), None => None };
        let mut params = Vec::new();
        if fm.kind != FunKind::Getter { if let Some(l) = t.child(decl, K::ValueParameterList) { for v in t.children(l).filter(|&v| t.k(v) == K::ValueParameter) { let r = t.child(v, K::TypeReference).ok_or("a parameter without a type")?; if kf.has_modifier(v, greenlight::kotlin::Soft::Vararg) { return Err("a vararg parameter".into()); } params.push(self.type_ref(file, r, O::B)?); } } }
        let s = Rc::new(Sig { ext, params, ret }); self.sigs.insert(f, s.clone()); Ok(s)
    }

    // --- places --------------------------------------------------------------------------------------

    pub fn text(&self, x: ExprId) -> String { let (f, n) = self.lo.nodes[x as usize]; let k = &self.kfs[f as usize]; let s: String = k.text_str(whole(k, n)).split_whitespace().collect::<Vec<_>>().join(" "); if s.chars().count() > 90 { s.chars().take(87).collect::<String>() + "..." } else { s } }
    pub fn hole(&mut self, x: ExprId, why: String) -> E { let t = self.text(x); let pos = self.p.pos(x); self.holes.push((why.clone(), pos, t.clone())); e(format!("todo_convert!({}, {})", lit(&why), lit(&t)), self.known(x, O::O).unwrap_or(R::Never)) }

    // --- conversions ---------------------------------------------------------------------------------

    pub fn coerce(&mut self, x: E, w: &R) -> Res<E> {
        if x.t == R::Never || *w == R::Open { return Ok(x); }
        if x.t == *w && matches!(w, R::List(_, O::M) | R::Set(_, O::M) | R::Map(_, _, O::M)) { return Ok(x); }
        if x.t == *w { return Ok(if x.place && !w.copy() { e(format!("{}.clone()", x.r()), w.clone()) } else { x }); }
        let q = |s: String, w: &R| Ok(e(s, w.clone()));
        match (&x.t, w) {
            (_, R::Unit) => Ok(x),
            (R::Null, R::Opt(_)) => q("None".into(), w),
            (R::Str(O::S), R::Str(O::F)) | (R::Str(O::S | O::F), R::Str(O::B)) => { let mut y = x; y.t = w.clone(); Ok(y) }
            (R::Str(O::O), R::Str(O::B)) => q(format!("&{}", x.min(8)), w),
            (R::Str(_), R::Str(O::O)) => q(format!("{}.to_string()", x.r()), w),
            (R::Regex(O::O), R::Regex(_)) | (R::Match(O::O), R::Match(_)) | (R::Issue(O::O), R::Issue(_)) => q(format!("&{}", x.min(8)), w),
            (R::Match(_), R::Match(O::O)) | (R::Issue(_), R::Issue(O::O)) => q(format!("{}.clone()", x.r()), w),
            (R::Node(a), R::Node(b)) if a == b => Ok(x),
            (R::Node(a), R::Node(b)) if self.is_sub(a, b) => q(format!("{b}::from({})", x.s), w),
            (R::Opt(a), R::Opt(b)) => {
                if **a == R::Null || **a == R::Open { return Ok(x); }
                match (&**a, &**b) {
                    (R::Node(c), R::Node(d)) if self.is_sub(c, d) => q(format!("{}.map({d}::from)", x.r()), w),
                    (R::Str(O::S | O::F), R::Str(O::B | O::F)) if **b == R::Str(O::B) || **a == R::Str(O::S) => { let mut y = x.clone(); y.t = w.clone(); Ok(y) }
                    (R::Str(O::O), R::Str(O::B)) | (R::List(_, O::O), R::List(_, O::B)) => { let mut y = e(format!("{}.as_deref()", x.r()), w.clone()); y.tmp = !x.place; Ok(y) }
                    (R::Set(a, O::O), R::Set(b, O::B)) if a == b => q(format!("{}.as_ref()", x.r()), w),
                    (R::Str(_), R::Str(O::O)) => q(format!("{}.map(str::to_string)", x.r()), w),
                    (a, b) => { let y = self.coerce(e("it", a.clone()), &b.clone())?; if y.s == "it" { let mut z = x.clone(); z.t = w.clone(); return Ok(z); } q(format!("{}.map(|it| {})", x.r(), y.s), w) }
                }
            }
            (_, R::Opt(b)) => { let y = self.coerce(x, &b.clone())?; q(format!("Some({})", y.s), w) }
            // A platform type or a smart cast: Kotlin throws here too if it is null.
            (R::Opt(_), _) => { self.throws += 1; let y = self.unwrap(x); self.coerce(y, w) }
            (R::List(a, _), R::List(b, _)) | (R::Set(a, _), R::Set(b, _)) if **a == R::Open || a == b => match (&x.t, w) {
                (R::List(_, O::O) | R::Set(_, O::O), R::List(_, O::B) | R::Set(_, O::B)) => q(format!("&{}", x.min(8)), w), (R::List(_, O::O) | R::Set(_, O::O), R::List(_, O::M) | R::Set(_, O::M)) if x.place => q(format!("&mut {}", x.min(8)), w), (R::List(_, O::M) | R::Set(_, O::M), R::List(_, O::B | O::M) | R::Set(_, O::B | O::M)) => Ok(x), (R::List(_, O::S), R::List(_, O::B)) => { let mut y = x; y.t = w.clone(); Ok(y) }
                (R::List(..), R::List(_, O::O)) if matches!(x.t, R::List(_, O::O)) => Ok(x), (R::Set(..), R::Set(_, O::O)) if matches!(x.t, R::Set(_, O::O)) => Ok(x), (R::List(..), R::List(_, O::O)) => q(format!("{}.to_vec()", x.r()), w), (R::Set(..), R::Set(_, O::O)) => q(format!("{}.clone()", x.r()), w), _ => Err(format!("{:?} where {:?} is needed", x.t, w)) },
            (R::Map(a, c, _), R::Map(b, d, o)) if **a == R::Open || (a == b && c == d) => match o { O::B => q(format!("&{}", x.min(8)), w), O::M => q(format!("&mut {}", x.min(8)), w), _ => Ok(x) },
            (R::List(a, _), R::List(b, o)) | (R::Set(a, _), R::Set(b, o)) => match (&**a, &**b) {
                (R::Str(_), R::Str(O::O)) => { let y = e(format!("{}.strings()", x.r()), if matches!(x.t, R::List(..)) { R::List(b.clone(), O::O) } else { R::Set(b.clone(), O::O) }); if *o == O::O { Ok(y) } else { q(format!("&{}", y.s), w) } }
                (R::Str(O::S), R::Str(O::F | O::B)) | (R::Str(O::F), R::Str(O::B)) => { let y = e(x.s.clone(), if let R::List(..) = x.t { R::List(b.clone(), match &x.t { R::List(_, o) => *o, _ => O::O }) } else { R::Set(b.clone(), match &x.t { R::Set(_, o) => *o, _ => O::O }) }); let mut y = y; y.p = x.p; y.place = x.place; self.coerce(y, w) }
                (R::Node(c), R::Node(d)) if self.is_sub(c, d) && matches!(x.t, R::List(..)) => { let y = e(format!("{}.map({d}::from)", x.r()), R::List(b.clone(), O::O)); if *o == O::O { Ok(y) } else { q(format!("&{}", y.s), w) } }
                _ => Err(format!("a list of {} where one of {} is needed", self.rs(a, ""), self.rs(b, ""))) },
            (R::Set(a, _), R::List(..)) => { let y = e(format!("{}.to_list()", x.r()), list((**a).clone())); self.coerce(y, w) }
            (R::List(a, O::B | O::S), R::Set(b, _)) if a == b || matches!((&**a, &**b), (R::Str(_), R::Str(O::O))) => { let y = e(format!("{}.to_set()", x.r()), R::Set(a.clone(), O::O)); self.coerce(y, w) }
            (R::List(a, _), R::Seq(b)) if a == b => q(format!("{}.as_sequence()", x.r()), w),
            (R::Seq(a), R::Seq(b)) => match (&**a, &**b) { (R::Node(c), R::Node(d)) if self.is_sub(c, d) => q(format!("{}.map({d}::from)", x.r()), w), _ => Err("a sequence of another type".into()) },
            (R::Pair(a, b), R::Pair(c, d)) if ident(&x.s) || x.place => { let (l, r) = (self.coerce(e(format!("{}.0", x.r()), (**a).clone()), &c.clone())?, self.coerce(e(format!("{}.1", x.r()), (**b).clone()), &d.clone())?); q(format!("({}, {})", l.s, r.s), w) }
            (a, b) => Err(format!("{} where {} is needed", self.rs(a, ""), self.rs(b, ""))),
        }
    }
    /// An option to look into without taking it.
    pub fn lend(&mut self, v: E) -> Res<E> { if !v.place || v.t.copy() { return Ok(v); } match v.t.inner() { R::Str(O::O) => self.coerce(v, &opt(R::Str(O::B))), R::List(a, O::O) => { let t = opt(R::List(a.clone(), O::B)); self.coerce(v, &t) } _ => { let t = v.t.clone(); Ok(e(format!("{}.clone()", v.r()), t)) } } }
    /// The value of an option Kotlin knows to be there.
    pub fn unwrap(&mut self, x: E) -> E {
        let R::Opt(t) = x.t.clone() else { return x };
        let (s, t) = match (&*t, x.place) { (R::Str(O::O), true) => (format!("{}.as_deref()", x.r()), R::Str(O::B)), (R::List(a, O::O), true) => (format!("{}.as_deref()", x.r()), R::List(a.clone(), O::B)), (_, true) if !t.copy() => (format!("{}.clone()", x.r()), (*t).clone()), _ => (x.r(), (*t).clone()) };
        let mut y = e(format!("{s}.or_throw()"), t); y.tmp = x.tmp; y
    }
    pub fn join(&mut self, a: &R, b: &R, hint: Option<R>) -> Res<R> {
        if a == b { return Ok(a.clone()); }
        Ok(match (a, b) {
            (R::Never, x) | (x, R::Never) => x.clone(), (R::Open, x) | (x, R::Open) => x.clone(), (R::Null, x) | (x, R::Null) => opt(x.clone()),
            (R::Opt(x), R::Opt(y)) => opt(self.join(x, y, hint.map(|h| h.inner().clone()))?), (R::Opt(x), y) | (y, R::Opt(x)) => opt(self.join(x, y, hint.map(|h| h.inner().clone()))?),
            (R::Str(x), R::Str(y)) => R::Str(match (x, y) { (O::O, _) | (_, O::O) => O::O, (O::B | O::M, _) | (_, O::B | O::M) => O::B, _ => O::F }),
            (R::Node(x), R::Node(y)) => if self.is_sub(x, y) { b.clone() } else if self.is_sub(y, x) { a.clone() } else { match hint { Some(R::Node(h)) if self.is_sub(x, &h) && self.is_sub(y, &h) => R::Node(h), _ => match ["KtNamedDeclaration", "KtDeclaration", "KtExpression", "KtElement", "PsiElement"].into_iter().find(|h| self.is_sub(x, h) && self.is_sub(y, h)) { Some(h) => node(h), None => return Err(format!("branches of {x} and {y}")) } } },
            (R::List(x, _), R::List(y, _)) => R::List(Box::new(self.join(x, y, None)?), O::O), (R::Set(x, _), R::Set(y, _)) => R::Set(Box::new(self.join(x, y, None)?), O::O), (R::Map(x, u, _), R::Map(y, v, _)) => R::Map(Box::new(self.join(x, y, None)?), Box::new(self.join(u, v, None)?), O::O), (R::Pair(x, u), R::Pair(y, v)) => R::Pair(Box::new(self.join(x, y, None)?), Box::new(self.join(u, v, None)?)),
            (R::List(x, O::B | O::S), R::Set(y, _)) | (R::Set(y, _), R::List(x, O::B | O::S)) => R::Set(Box::new(self.join(x, y, None)?), O::O),
            (R::Unit, _) | (_, R::Unit) => R::Unit,
            _ => return Err(format!("branches of {} and {}", self.rs(a, ""), self.rs(b, ""))),
        })
    }

    // --- the environment ------------------------------------------------------------------------------

    pub fn save(&self) -> Vec<(HashMap<u16, Var>, Option<Var>)> { self.frames.iter().map(|f| (f.vars.clone(), f.ext.clone())).collect() }
    pub fn load(&mut self, s: Vec<(HashMap<u16, Var>, Option<Var>)>) { self.frames.truncate(s.len()); for (f, (v, x)) in self.frames.iter_mut().zip(s) { f.vars = v; f.ext = x; } }
    /// Emit without keeping what it recorded.
    pub fn probe<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> (T, bool) { let s = self.save(); let (h, t, m) = (self.holes.len(), self.throws, self.mism); let r = f(self); let bad = self.holes.len() > h; self.holes.truncate(h); self.throws = t; self.mism = m; self.load(s); (r, bad) }
    fn frame(&self, d: u16) -> usize { self.frames.len() - 1 - d as usize }
    pub fn fresh(&self, n: &str) -> String { let s = snake(n); if self.taken.contains_key(&s) || s == "config" && !self.frames.last().is_some_and(|f| f.ctor) { s + "_" } else { s } }
    /// The variable a condition can narrow: a local that is not reassigned, or `this` of an extension.
    pub fn narrow(&self, x: ExprId) -> Option<(usize, Option<u16>, Var)> {
        match self.p.expr(x) {
            Expr::Local(v) => { let i = self.frame(v.depth); let var = self.frames[i].vars.get(&v.slot)?; if self.frames[i].fun.is_some_and(|f| self.assigned.contains(&(f, v.slot))) || !ident(&var.name) { return None; } Some((i, Some(v.slot), var.clone())) }
            Expr::This(ThisRef { depth, slot: RecvSlot::Extension }) => { let i = self.frame(*depth); Some((i, None, self.frames[i].ext.clone()?)) }
            _ => None,
        }
    }
    pub fn rebind(&mut self, at: (usize, Option<u16>, Var), t: R) { let v = Var { name: at.2.name, t }; match at.1 { Some(s) => { self.frames[at.0].vars.insert(s, v); } None => self.frames[at.0].ext = Some(v) } }
    /// `x is T`, `x != null` on such a variable: (variable, `Some(x)` source, plain test, its type then).
    fn fact(&mut self, x: ExprId, positive: bool) -> Option<((usize, Option<u16>, Var), String, String, R)> {
        match self.p.expr(x) {
            Expr::Unary { op: UnOp::Not, e } => self.fact(*e, !positive),
            Expr::Is { e: v, ty, negated } if *negated != positive => {
                let at = self.narrow(*v)?; let ClassRef::Psi(c) = ty.class else { return None }; if ty.nullable { return None; }
                let c = self.cname(c); let n = at.2.name.clone();
                Some(match &at.2.t { R::Node(_) => (at, format!("{n}.as_::<{c}>()"), format!("{}{n}.is::<{c}>()", if positive { "" } else { "!" }), node(&c)), R::Opt(i) if matches!(**i, R::Node(_)) => (at, format!("{n}.and_then(|it| it.as_::<{c}>())"), format!("{n}.{}(|it| {}it.is::<{c}>())", if positive { "is_some_and" } else { "is_none_or" }, if positive { "" } else { "!" }), node(&c)), _ => return None })
            }
            Expr::Binary { op: op @ (BinOp::Ne | BinOp::Eq | BinOp::Same | BinOp::NotSame), l, r } if matches!(op, BinOp::Ne | BinOp::NotSame) == positive => {
                let v = if matches!(self.p.expr(*r), Expr::Lit(Lit::Null)) { *l } else if matches!(self.p.expr(*l), Expr::Lit(Lit::Null)) { *r } else { return None };
                let at = self.narrow(v)?; let R::Opt(i) = &at.2.t else { return None }; let n = at.2.name.clone(); let i = (**i).clone();
                let (s, t) = match &i { R::Str(O::O) => (format!("{n}.as_deref()"), R::Str(O::B)), R::List(a, O::O) => (format!("{n}.as_deref()"), R::List(a.clone(), O::B)), t if t.copy() => (n.clone(), t.clone()), t => (format!("{n}.clone()"), t.clone()) };
                Some((at, s, format!("{n}.{}()", if positive { "is_some" } else { "is_none" }), t))
            }
            _ => None,
        }
    }
    pub fn cname(&self, c: PsiClass) -> String { c.name().to_string() }
    fn flat(&self, x: ExprId, and: bool, out: &mut Vec<ExprId>) { match self.p.expr(x) { Expr::Logic { and: a, l, r } if *a == and => { self.flat(*l, and, out); self.flat(*r, and, out) } _ => out.push(x) } }

    /// The conditions of an `if`, as `let` chain parts: (test, binding if its name is used later).
    pub fn cond(&mut self, x: ExprId, positive: bool) -> Vec<(String, Option<(String, String)>)> {
        let mut v = Vec::new(); if positive { self.flat(x, true, &mut v) } else { v.push(x) }
        let n = v.len();
        v.into_iter().map(|c| match self.fact(c, positive) {
            Some((at, src, plain, t)) => { let name = at.2.name.clone(); self.rebind(at, t); (plain, Some((name.clone(), format!("let Some({name}) = {src}")))) }
            None => { let y = self.expr(c, Some(&R::Bool)); let y = if positive { y } else { self.not(y) }; (if n > 1 { y.min(3) } else { y.s }, None) }
        }).collect()
    }
    /// The condition's text, binding only the names `rest` uses.
    pub fn cond_text(c: &[(String, Option<(String, String)>)], rest: &str) -> String {
        let mut out: Vec<String> = Vec::new(); let mut after = rest.to_string();
        for (plain, b) in c.iter().rev() { let t = match b { Some((n, l)) if word(&after, n) => l.clone(), _ => plain.clone() }; after = format!("{t} {after}"); out.push(t); }
        out.reverse(); out.join(" && ")
    }
    pub fn not(&self, y: E) -> E {
        if let Some(x) = y.s.strip_prefix('!').filter(|_| y.p == 8) { return e(x, R::Bool); }
        for (a, b) in [(".is_some()", ".is_none()"), (".is_none()", ".is_some()"), (".is_empty()", ".is_not_empty()"), (".is_not_empty()", ".is_empty()")] { if y.p == 10 { if let Some(x) = y.s.strip_suffix(a) { return e(format!("{x}{b}"), R::Bool); } } }
        if y.p == 4 { for (a, b) in [(" == ", " != "), (" != ", " == ")] { if y.s.matches(a).count() == 1 && !y.s.contains(b) { return e(y.s.replacen(a, b, 1), R::Bool).prec(4); } } }
        e(format!("!{}", y.min(8)), R::Bool).prec(8)
    }
    fn logic(&mut self, x: ExprId, and: bool) -> E {
        let mut v = Vec::new(); self.flat(x, and, &mut v); let s = self.save(); let y = self.logic_at(&v, and); self.load(s); y
    }
    fn logic_at(&mut self, v: &[ExprId], and: bool) -> E {
        if v.len() > 1 { if let Some((at, src, _, t)) = self.fact(v[0], and) { let name = at.2.name.clone(); let s = self.save(); self.rebind(at, t); let (rest, _) = self.probe(|g| g.logic_at(&v[1..], and)); if word(&rest.s, &name) { let rest = self.logic_at(&v[1..], and); return e(format!("{src}.{}(|{name}| {})", if and { "is_some_and" } else { "is_none_or" }, rest.s), R::Bool); } self.load(s); } }
        let h = if let Some((_, _, plain, _)) = self.fact(v[0], and) { e(plain, R::Bool).prec(8) } else { self.expr(v[0], Some(&R::Bool)) };
        if v.len() == 1 { return h; }
        let (pr, op) = if and { (3, "&&") } else { (2, "||") };
        let r = self.logic_at(&v[1..], and); e(format!("{} {op} {}", h.min(pr + 1), r.min(pr)), R::Bool).prec(pr)
    }

    // --- expressions ----------------------------------------------------------------------------------

    pub fn expr(&mut self, x: ExprId, want: Option<&R>) -> E {
        let h = self.holes.len();
        let r = self.expr0(x, want).and_then(|y| match want { Some(w) => self.coerce(y, w), None => Ok(y) });
        match r { Ok(y) => y, Err(why) => { self.holes.truncate(h); self.hole(x, why) } }
    }
    /// A local or field as the resolver narrows it at this use.
    fn at_use(&mut self, x: ExprId, mut y: E) -> E {
        
        let k = self.known(x, O::B).map(|k| k.inner().clone()); let sc = self.p.static_class.get(&x).and_then(|c| if let ClassRef::Psi(c) = c { Some(node(c.name())) } else { None });
        for k in [k, sc].into_iter().flatten() {
            let (a, b) = match (y.t.inner().clone(), &k) { (R::Node(a), R::Node(b)) => (a, b.clone()), _ => continue };
            if a != b && self.is_sub(&b, &a) { let o = matches!(y.t, R::Opt(_)); y = e(if o { format!("{}.map(|it| it.cast::<{b}>())", y.r()) } else { format!("{}.cast::<{b}>()", y.r()) }, if o { opt(R::Node(b)) } else { R::Node(b) }); }
        }
        y
    }
    fn jumps(&self, x: ExprId) -> bool { match self.p.expr(x) { Expr::Return { .. } | Expr::Throw(_) | Expr::Break(_) | Expr::Continue(_) => true, Expr::Block(v) => v.last().is_some_and(|&x| self.jumps(x)), _ => self.run_of(x).is_some_and(|f| matches!(self.p.funs[f as usize].body, Body::Expr(b) if self.jumps(b))) } }
    /// `run { … }` without a receiver.
    pub fn run_of(&self, x: ExprId) -> Option<FunId> { let Expr::Call { callee, recv, args, .. } = self.p.expr(x) else { return None }; let n = match callee { Callee::Method(m) => self.p.sym(*m), Callee::Builtin(r) => self.table.row(*r).name, _ => return None }; if n != "run" || !matches!(recv, Recv::None | Recv::This(ThisRef { slot: RecvSlot::Dispatch, .. })) || args.len() != 1 { return None; } if let Expr::Lambda(f) = self.p.expr(args[0].value) { Some(*f) } else { None } }
    /// Does an expression leave the closure it would be printed in?
    pub fn leaves(&self, x: ExprId) -> bool { if self.jumps(x) { return true; } let mut k = Vec::new(); admit::expr_children(self.p, x, &mut k); if let Expr::Lambda(f) = self.p.expr(x) { if let Body::Expr(b) = self.p.funs[*f as usize].body { return self.leaves_fun(b); } } k.into_iter().any(|c| self.leaves(c)) }
    fn leaves_fun(&self, x: ExprId) -> bool { if matches!(self.p.expr(x), Expr::Return { target: ReturnTarget::Fun(_), .. } | Expr::Break(_) | Expr::Continue(_)) { return true; } let mut k = Vec::new(); admit::expr_children(self.p, x, &mut k); if let Expr::Lambda(f) = self.p.expr(x) { if let Body::Expr(b) = self.p.funs[*f as usize].body { k.push(b) } } k.into_iter().any(|c| self.leaves_fun(c)) }

    pub fn expr0(&mut self, x: ExprId, want: Option<&R>) -> Res<E> {
        let p = self.p;
        Ok(match p.expr(x) {
            Expr::Lit(l) => match l { Lit::Int(i) => e(i.to_string(), R::Int).prec(if *i < 0 { 8 } else { 10 }), Lit::Long(i) => e(i.to_string(), R::Long), Lit::Double(_) => return Err("a floating-point value".into()), Lit::Bool(b) => e(b.to_string(), R::Bool), Lit::Char(c) => match char::from_u32(*c as u32) { Some(c) => e(format!("Char::of({c:?})"), R::Char), None => return Err("a lone surrogate".into()) }, Lit::Str(s) => render(&[Part::Lit(p.sym(*s).to_string())]), Lit::Null => e("None", R::Null), Lit::Unit => e("()", R::Unit) },
            Expr::Template(ps) => {
                let mut out = Vec::new();
                for q in ps.iter() { match q { TemplatePart::Str(s) => out.push(Part::Lit(p.sym(*s).to_string())), TemplatePart::Expr(y) => { let v = self.expr0(*y, None)?; self.shown(v, &mut out)? } } }
                render(&out)
            }
            Expr::Local(v) => { let i = self.frame(v.depth); let var = self.frames[i].vars.get(&v.slot).ok_or("a local it does not know")?.clone(); let y = if ident(&var.name) { e(var.name, var.t).at() } else { e(var.name, var.t) }; self.at_use(x, y) }
            Expr::DelegatedLocal(_) => return Err("a delegated local".into()),
            Expr::This(t) => { let i = self.frame(t.depth); if t.slot == RecvSlot::Extension { let v = self.frames[i].ext.clone().ok_or("`this` of a scope function")?; self.at_use(x, e(v.name, v.t).at()) } else { e("self", R::Rule) } }
            Expr::Field { this, .. } => { let _ = this; return Err("a backing field".into()) }
            Expr::Get { recv, name, safe } => self.get(x, recv, p.sym(*name), *safe)?,
            Expr::Global(g) => { if let Some(f) = p.globals[*g as usize].getter { return self.call_fun(f, None, Vec::new(), false); } self.global(GlobalKey::G(*g))? }
            Expr::Object(_) => return Err("an object as a value".into()),
            Expr::EnumEntry { class, ordinal } => { let t = self.proj_class(*class)?; if !self.enums.contains(class) { self.enums.push(*class) } let c = &p.classes[*class as usize]; e(format!("{}::{}", p.sym(c.name), pascal(p.sym(c.entries[*ordinal as usize].name))), t) }
            Expr::Constant(r) => { let r = self.table.row(*r); let o = format!("{:?}", r.owner); if o.contains("KtTokens") { e(format!("KtTokens::{}", r.name), R::X("KtToken")) } else if o.contains("KtNodeTypes") { e(format!("KtNodeTypes::{}", r.name), R::X("KtToken")) } else if o.contains("Debt") || o.contains("Severity") { e("()", R::Debt) } else if o.contains("RegexOption") { e(match r.name { "IGNORE_CASE" => "0x42", "MULTILINE" => "0x08", "DOT_MATCHES_ALL" => "0x20", _ => return Err(format!("RegexOption.{}", r.name)) }, R::X("RegexOption")) } else { return Err(format!("constant {}", r.name)) } }
            Expr::Call { callee, recv, safe, args, type_args } => self.call(x, callee, recv, *safe, args, type_args, want)?,
            Expr::Lambda(_) => return Err("a lambda kept as a value".into()),
            Expr::CallableRef(RefTarget::Class(ClassRef::Psi(c))) => e(c.name(), R::Class(c.name().into())),
            Expr::CallableRef(_) => return Err("a callable reference kept as a value".into()),
            Expr::Block(v) if v.len() == 1 && !super::stmt::is_stmt(p.expr(v[0])) => self.expr0(v[0], want)?,
            Expr::Block(_) | Expr::If { .. } | Expr::When(_) => {
                let mut o = String::new(); let s = self.save(); let t = self.value(x, want, &mut o)?; self.load(s);
                let blk = matches!(p.expr(x), Expr::Block(_)) || o.starts_with("let ") || o.starts_with("//"); let mut y = e(if blk { format!("{{\n{o}}}") } else { o }, t).prec(0); y.s = y.s.trim_end().to_string(); y
            }
            Expr::Binary { op, l, r } => self.binary(x, *op, *l, *r)?,
            Expr::Logic { and, .. } => self.logic(x, *and),
            Expr::Unary { op: UnOp::Not, e: y } => { if let Some((_, _, plain, _)) = self.fact(*y, false) { return Ok(e(plain, R::Bool)); } let y = self.expr(*y, Some(&R::Bool)); self.not(y) }
            Expr::Unary { op, e: y } => { let y = self.expr(*y, Some(&R::Int)); if *op == UnOp::Neg { e(format!("-{}", y.min(8)), R::Int).prec(8) } else { y } }
            Expr::Elvis { l, r } => self.elvis(x, *l, *r, want)?,
            Expr::NotNull(y) => { let y = self.expr0(*y, None)?; self.unwrap(y) }
            Expr::Is { e: y, ty, negated } => { let v = self.expr0(*y, None)?; self.is(v, ty, *negated)? }
            Expr::As { e: y, ty, safe } => {
                let v = self.expr0(*y, None)?; let ClassRef::Psi(c) = ty.class else { return Err("a cast to a class that is not PSI".into()) }; let c = c.name(); let tn = opt(node(c));
                let o = match &v.t { R::Opt(i) if matches!(**i, R::Node(_)) => true, R::Node(_) => false, t => return Err(format!("a cast of {}", self.rs(t, ""))) };
                if *safe { if o { e(format!("{}.and_then(|it| it.as_::<{c}>())", v.r()), tn) } else { e(format!("{}.as_::<{c}>()", v.r()), tn) } } else if ty.nullable { if o { e(format!("{}.map(|it| it.cast::<{c}>())", v.r()), tn) } else { e(format!("Some({}.cast::<{c}>())", v.r()), tn) } } else { let v = self.unwrap(v); e(format!("{}.cast::<{c}>()", v.r()), node(c)) }
            }
            Expr::Index { recv, index } => { let r = self.expr0(*recv, None)?; self.member(x, r, "get", &index.iter().map(|&i| Arg { name: None, value: i, spread: false }).collect::<Vec<_>>(), &[], None)? }
            Expr::Return { target, value } => self.ret(*target, *value)?,
            Expr::Break(l) => { self.in_loop(l)?; e("break", R::Never).prec(0) }
            Expr::Continue(l) => { self.in_loop(l)?; e("continue", R::Never).prec(0) }
            Expr::Throw(_) => return Err("throw".into()),
            _ => { let mut o = String::new(); self.stmt(x, &mut o); e(format!("{{ {} }}", o.trim_end()), R::Unit).prec(0) }
        })
    }
    fn is(&mut self, v: E, ty: &Ty, neg: bool) -> Res<E> {
        let ClassRef::Psi(c) = ty.class else { return Err("`is` of a class that is not PSI".into()) }; let c = c.name();
        let y = match &v.t { R::Node(_) => e(format!("{}.is::<{c}>()", v.r()), R::Bool), R::Opt(i) if matches!(**i, R::Node(_)) && !ty.nullable => e(format!("{}.is_some_and(|it| it.is::<{c}>())", v.r()), R::Bool), t => return Err(format!("`is` on {}", self.rs(t, ""))) };
        Ok(if neg { self.not(y) } else { y })
    }
    /// The innermost jumps go to this frame's loops only if no closure is in between.
    fn in_loop(&mut self, l: &LoopRef) -> Res<()> {
        for f in self.frames.iter().rev() { if f.fun == Some(l.owner) { break; } if f.jump == Jump::Closure { return Err("break or continue out of a lambda".into()); } }
        if self.loops.last().is_some_and(|x| *x == (l.owner, l.id) || x.0 == 0 && x.1 == l.id) { Ok(()) } else { Err("a jump to an outer loop".into()) }
    }
    fn ret(&mut self, target: ReturnTarget, value: Option<ExprId>) -> Res<E> {
        let (f, lam) = match target { ReturnTarget::Fun(f) => (f, false), ReturnTarget::Lambda(f) => (f, true) };
        let mut i = self.frames.len();
        loop {
            if i == 0 { return Err("a return it cannot place".into()); }
            i -= 1;
            if self.frames[i].fun == Some(f) { break; }
            if self.frames[i].jump == Jump::Closure { return Err("return out of a lambda".into()); }
        }
        match self.frames[i].jump {
            Jump::Loop => if self.loops.last() == Some(&(f, u16::MAX)) { Ok(e("continue", R::Never).prec(0)) } else { Err("a jump to an outer loop".into()) },
            Jump::Inline if lam => Err("a labelled return out of a scope function".into()),
            _ => {
                let Some(v) = value else { return Ok(e("return", R::Never).prec(0)) };
                match self.frames[i].ret.clone() {
                    Some(R::Unit) => { if matches!(self.p.expr(v), Expr::Lit(Lit::Unit)) { return Ok(e("return", R::Never).prec(0)); } let y = self.expr(v, None); if y.t == R::Unit { Ok(e(format!("return {}", y.s), R::Never).prec(0)) } else { Err("a value returned from a Unit function".into()) } }
                    Some(t) => { let y = self.expr(v, Some(&t)); Ok(e(format!("return {}", if y.place && ident(&y.s) { y.s.clone() } else { y.s }), R::Never).prec(0)) }
                    None => { let y = self.expr0(v, None)?; self.frames[i].rets.push(y.t.clone()); Ok(e(format!("return {}", y.s), R::Never).prec(0)) }
                }
            }
        }
    }
    /// A value inside a string.
    pub fn shown(&mut self, v: E, out: &mut Vec<Part>) -> Res<()> {
        if let (Some(q), R::Str(_)) = (&v.parts, &v.t) { out.extend(q.clone()); return Ok(()); }
        match &v.t {
            R::Str(_) | R::Int | R::Long | R::Bool | R::Char | R::X("FqName" | "Name") => out.push(Part::Arg(v.s)),
            R::Opt(i) if matches!(**i, R::Str(_) | R::Int | R::Long | R::Bool | R::Char | R::X("FqName" | "Name")) => out.push(Part::Arg(if v.place && !v.t.copy() { format!("or_null({}.as_ref())", v.r()) } else { format!("or_null({})", v.s) })),
            R::X("ImportPath") => out.push(Part::Arg(format!("{}.path_str()", v.r()))),
            R::Null => out.push(Part::Lit("null".into())),
            R::Regex(_) => out.push(Part::Arg(format!("{}.pattern()", v.r()))),
            t => return Err(format!("the text of {}", self.rs(t, ""))),
        }
        Ok(())
    }
    fn binary(&mut self, x: ExprId, op: BinOp, l: ExprId, r: ExprId) -> Res<E> {
        if let BinOp::Eq | BinOp::Ne | BinOp::Same | BinOp::NotSame = op {
            let ne = matches!(op, BinOp::Ne | BinOp::NotSame);
            let (a, b) = (self.expr0(l, None)?, self.expr0(r, None)?);
            let y = self.equal(a, b)?; return Ok(if ne { self.not(y) } else { y });
        }
        if let BinOp::In | BinOp::NotIn = op {
            let c = self.expr0(r, None)?; let v = self.expr0(l, None)?; let y = self.contains(c, v)?; return Ok(if op == BinOp::NotIn { self.not(y) } else { y });
        }
        let a = self.expr0(l, None)?;
        if let (BinOp::Add, R::Str(_) | R::Char) = (op, &a.t) { let b = self.expr0(r, None)?; if matches!(a.t, R::Str(_)) || matches!(b.t, R::Str(_)) { let mut q = Vec::new(); self.shown(a, &mut q)?; self.shown(b, &mut q)?; return Ok(render(&q)); } return Err("Char arithmetic".into()); }
        if let (BinOp::Add, R::Opt(i)) = (op, &a.t) { if matches!(**i, R::Str(_)) && self.types.get(&l).is_some_and(|t| t.1 == Nn::Nullable) { let b = self.expr0(r, None)?; let mut q = Vec::new(); self.shown(a, &mut q)?; self.shown(b, &mut q)?; return Ok(render(&q)); } }
        if let (BinOp::Add | BinOp::Sub, R::List(..) | R::Set(..) | R::Map(..) | R::Seq(_)) = (op, &a.t) { return self.member(x, a, if op == BinOp::Add { "plus" } else { "minus" }, &[Arg { name: None, value: r, spread: false }], &[], None); }
        if let BinOp::RangeTo | BinOp::RangeUntil = op { let a = self.coerce(a, &R::Int)?; let b = self.expr(r, Some(&R::Int)); return Ok(e(format!("{}({}, {})", if op == BinOp::RangeTo { "range" } else { "until" }, a.s, b.s), R::X("IntRange"))); }
        let a = if let R::Opt(_) = a.t { self.throws += 1; self.unwrap(a) } else { a };
        let t = a.t.clone(); let (pr, s, cmp) = match op { BinOp::Add => (5, "+", false), BinOp::Sub => (5, "-", false), BinOp::Mul => (6, "*", false), BinOp::Div => (6, "/", false), BinOp::Rem => (6, "%", false), BinOp::Lt => (4, "<", true), BinOp::Le => (4, "<=", true), BinOp::Gt => (4, ">", true), BinOp::Ge => (4, ">=", true), _ => unreachable!() };
        if !matches!(t, R::Int | R::Long) && !(cmp && t == R::Char) { return Err(format!("operator {s} on {}", self.rs(&t, ""))); }
        let b = self.expr(r, Some(&t));
        Ok(e(format!("{} {s} {}", a.min(if cmp { 5 } else { pr }), b.min(pr + 1)), if cmp { R::Bool } else { t }).prec(pr))
    }
    pub fn equal(&mut self, a: E, b: E) -> Res<E> {
        let cmp = |a: String, b: String| Ok(e(format!("{a} == {b}"), R::Bool).prec(4));
        if a.t == R::Null { return self.equal(b, a); }
        if b.t == R::Null { return Ok(if let R::Opt(_) = a.t { e(format!("{}.is_none()", a.r()), R::Bool) } else { e("false", R::Bool) }); }
        if b.t == R::Bool && (b.s == "true" || b.s == "false") {
            if a.t == R::Bool { return Ok(if b.s == "true" { a } else { self.not(a) }); }
            if let (true, Some((r, n, i))) = (b.s == "true", &a.chain) { return Ok(e(format!("{r}.is_some_and(|{n}| {i})"), R::Bool)); }
        }
        let on = |x: &E| match &x.t { R::Opt(i) if **i == R::Str(O::O) => format!("{}.as_deref()", x.r()), _ => x.min(5) };
        match (a.t.clone(), b.t.clone()) {
            (R::Str(_), R::Str(_)) | (R::Int, R::Int) | (R::Bool, R::Bool) | (R::Char, R::Char) | (R::Long, R::Long) | (R::Node(_), R::Node(_)) => cmp(a.min(5), b.min(5)),
            (R::Proj(x), R::Proj(y)) if x == y => cmp(a.min(5), b.min(5)), (R::X(x), R::X(y)) if x == y => cmp(a.min(5), b.min(5)),
            (R::Opt(x), R::Opt(y)) => match (&*x, &*y) { (R::Node(_), R::Node(_)) => Ok(e(format!("same_element({}, {})", a.s, b.s), R::Bool)), (R::Str(_), R::Str(_)) => cmp(on(&a), on(&b)), (x, y) if x == y => cmp(a.min(5), b.min(5)), _ => Err("== of two types".into()) },
            (R::Opt(x), y) => match (&*x, &y) { (R::Node(_), R::Node(_)) => Ok(e(format!("{}.is_some_and(|it| it == {})", a.r(), b.s), R::Bool)), (R::Str(_), R::Str(O::O)) => cmp(on(&a), format!("Some({}.as_str())", b.r())), (R::Str(_), R::Str(_)) => cmp(on(&a), format!("Some({})", b.s)), (x, y) if x == y => cmp(a.min(5), format!("Some({})", b.s)), _ => Err("== of two types".into()) },
            (_, R::Opt(_)) => self.equal(b, a),
            (x, y) if x == y && matches!(x, R::List(..) | R::Set(..) | R::Pair(..)) => cmp(a.min(5), b.min(5)),
            (x, y) => Err(format!("== of {} and {}", self.rs(&x, ""), self.rs(&y, ""))),
        }
    }
    /// A string as `&str` where a method takes one.
    pub fn sref(&mut self, x: E) -> Res<String> { Ok(self.coerce(x, &R::Str(O::B))?.s) }
    pub fn contains(&mut self, c: E, v: E) -> Res<E> {
        if let R::Opt(i) = v.t.clone() { if !matches!(&c.t, R::List(x, _) | R::Set(x, _) if matches!(**x, R::Opt(_))) { let v = self.lend(v)?; let mut it = e("it", v.t.inner().clone()); it.place = true; let y = self.contains(c, it)?; let _ = i; return Ok(e(format!("{}.is_some_and(|it| {})", v.r(), y.s), R::Bool)); } }
        match c.t.clone() {
            R::List(t, _) | R::Set(t, _) | R::Seq(t) => { let a = match (&*t, &v.t) { (R::Str(_), R::Str(_)) => self.sref(v)?, (R::Opt(i), R::Str(_)) if matches!(**i, R::Str(O::F | O::B | O::S)) => format!("Some({})", self.sref(v)?), (R::Node(_), R::Node(_)) => v.s, (R::Pair(a, b), R::Pair(c, d)) if matches!((&**a, &**b, &**c, &**d), (R::Str(_), R::Str(_), R::Str(_), R::Str(_))) => return Err("a pair looked up by value".into()), (a, b) if *a == *b => v.s, (a, b) => return Err(format!("{} looked up in a list of {}", self.rs(b, ""), self.rs(a, ""))) }; Ok(e(format!("{}.has({a})", c.r()), R::Bool)) }
            R::Map(..) => { let a = if matches!(v.t, R::Str(_)) { self.sref(v)? } else { v.s }; Ok(e(format!("{}.contains_key({a})", c.r()), R::Bool)) }
            R::Str(_) => { let a = match v.t { R::Char => format!("&{}.to_string()", v.r()), _ => self.sref(v)? }; Ok(e(format!("{}.contains({a})", c.r()), R::Bool)) }
            R::X("IntRange") => { let v = self.coerce(v, &R::Int)?; Ok(e(format!("{}.has({})", c.r(), v.s), R::Bool)) }
            R::X("TextRange") => Ok(e(format!("{}.{}({})", c.r(), if v.t == R::Int { "contains_offset" } else { "contains_range" }, v.s), R::Bool)),
            t => Err(format!("`in` on {}", self.rs(&t, ""))),
        }
    }
    fn elvis(&mut self, x: ExprId, l: ExprId, r: ExprId, want: Option<&R>) -> Res<E> {
        let a = self.expr0(l, None)?;
        let R::Opt(i) = a.t.clone() else { return Ok(a) };
        if self.jumps(r) {
            if self.question(r) { return Ok(e(format!("{}?", a.r()), (*i).clone())); }
            let j = self.jump_block(r); let v = if a.place && !a.t.copy() { format!("{}.clone()", a.r()) } else { a.s };
            return Ok(e(format!("match {v} {{ Some(it) => it, None => {j} }}"), (*i).clone()).prec(0));
        }
        let b0 = self.expr0(r, None)?;
        if let (R::Bool, Some((c, n, y))) = (&*i, &a.chain) { if b0.s == "false" { return Ok(e(format!("{c}.is_some_and(|{n}| {y})"), R::Bool)); } if b0.s == "true" { return Ok(e(format!("{c}.is_none_or(|{n}| {y})"), R::Bool)); } }
        let hint = want.cloned().or_else(|| self.known(x, O::O));
        let j = self.join(&i, &b0.t, hint.map(|h| h.inner().clone()))?;
        let (a, i) = if matches!((&*i, a.place), (R::Str(O::O), true)) && !matches!(j.inner(), R::Str(O::O)) { (self.coerce(a, &opt(R::Str(O::B)))?, R::Str(O::B)) } else { (a, (*i).clone()) };
        let bo = matches!(b0.t, R::Opt(_));
        let ji = j.inner().clone();
        let a = if a.t == opt(ji.clone()) { if a.place && !a.t.copy() { e(format!("{}.clone()", a.r()), a.t) } else { a } } else { self.coerce(a, &opt(ji.clone()))? };
        let _ = i;
        let b = self.expr(r, Some(&j));
        if bo { let simple = b.place || b.s.len() < 12 && ident(&b.s); return Ok(e(if simple { format!("{}.or({})", a.r(), b.s) } else { format!("{}.or_else(|| {})", a.r(), b.s) }, j)); }
        if b.s == "\"\"" { return Ok(e(format!("{}.or_empty()", a.r()), j)); }
        let simple = b.place && ident(&b.s) || b.s.starts_with('"') || matches!(b.s.as_str(), "true" | "false") || b.s.parse::<i32>().is_ok() || b.s.strip_suffix(')').and_then(|s| s.split_once("::from(")).is_some_and(|x| ident(x.1));
        Ok(e(if simple { format!("{}.unwrap_or({})", a.r(), b.s) } else { format!("{}.unwrap_or_else(|| {})", a.r(), b.s) }, ji))
    }
    /// `?: return null` of a function whose result is an option.
    pub fn question(&self, r: ExprId) -> bool {
        let mut r = r; if let Expr::Block(v) = self.p.expr(r) { if v.len() != 1 { return false; } r = v[0]; }
        let Expr::Return { target: ReturnTarget::Fun(f), value: Some(v) } = self.p.expr(r) else { return false };
        matches!(self.p.expr(*v), Expr::Lit(Lit::Null)) && self.frames.iter().rev().take_while(|x| x.fun != Some(*f)).all(|x| x.jump != Jump::Closure) && self.frames.iter().rev().find(|x| x.fun == Some(*f)).is_some_and(|x| x.jump == Jump::Fun)
    }
    /// The block a missing value runs: it does not come back.
    pub fn jump_block(&mut self, r: ExprId) -> String {
        let r = if let Some(f) = self.run_of(r) { let f = &f; { let Body::Expr(b) = self.p.funs[*f as usize].body else { return "{}".into() }; self.frames.push(Frame { fun: Some(*f), vars: HashMap::new(), this: false, ext: None, jump: Jump::Inline, ret: None, rets: vec![], ctor: false }); let mut o = String::new(); self.stmt(b, &mut o); self.frames.pop(); return format!("{{\n{o}}}"); } } else { r };
        let s = self.save(); let mut o = String::new(); match self.p.expr(r) { Expr::Block(v) => { for &x in v.iter() { self.stmt(x, &mut o) } } _ => self.stmt(r, &mut o) } self.load(s);
        format!("{{ {} }}", o.trim_end())
    }
    pub fn row(&self, r: RowId) -> &'static greenlight::rulesrc::allow::Row { self.table.row(r) }
}
pub fn pascal(s: &str) -> String { if s.chars().any(|c| c.is_lowercase()) { let mut c = s.chars(); c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() } else { s.split('_').map(|w| { let mut c = w.chars(); c.next().map(|x| x.to_string() + &c.as_str().to_lowercase()).unwrap_or_default() }).collect() } }
