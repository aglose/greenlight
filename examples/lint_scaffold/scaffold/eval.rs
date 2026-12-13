//! Reading literals out of Kotlin expressions, with certainty or not at all.
//!
//! What is evaluated: string literals (escapes, raw strings, `$NAME` / `${NAME}` of constants
//! defined in the given sources), `+` of strings, `trimIndent()` and `trimMargin()` as Kotlin's
//! standard library defines them, integers, booleans, `null`, `listOf(…)` and the like, and
//! references to properties (`val` / `const val`, top-level, in an object or a companion, or a
//! member of an enclosing class) defined in the given sources. Anything else is an `Unresolved`
//! with the place and the reason: a constant defined elsewhere, a call, a computed string.

use super::model::{Field, Loc, Unresolved};
use super::source::SourceFile;
use super::text::one_line;
use greenlight::kotlin::{KtFile, Soft, K, T};
use greenlight::rules::psi;

/// A value read from the sources.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Bool(bool),
    Null,
    List(Vec<Value>),
    /// `Category.CORRECTNESS`, `Severity.WARNING`, `Scope.JAVA_FILE`, `ResourceFolderType.LAYOUT`.
    Enum(String, String),
    /// `Name::class.java`.
    Class(String),
    /// `Implementation(Name::class.java, scopes…)`.
    Implementation(super::model::Implementation),
}

/// The enum-like lint types whose constants are read by name.
pub const ENUM_TYPES: &[&str] = &["Category", "Severity", "Scope", "ResourceFolderType"];

const LIST_FNS: &[&str] = &["listOf", "setOf", "mutableListOf", "arrayListOf", "mutableSetOf", "linkedSetOf", "arrayOf", "emptyList", "emptySet"];

pub struct Evaluator<'a> {
    pub files: &'a [SourceFile],
    visiting: Vec<(usize, u32)>,
}

/// One segment of a dotted name.
#[derive(Clone, Debug)]
pub struct Seg {
    pub name: String,
}

impl<'a> Evaluator<'a> {
    pub fn new(files: &'a [SourceFile]) -> Self {
        Evaluator { files, visiting: Vec::new() }
    }

    pub fn loc(&self, fi: usize, n: u32) -> Loc {
        let sf = &self.files[fi];
        let f = sf.file();
        let (line, col) = sf.line_col(f.span(n).0);
        Loc { file: sf.path.clone(), line, col }
    }

    pub fn unres(&self, fi: usize, n: u32, reason: impl Into<String>) -> Unresolved {
        let f = self.files[fi].file();
        Unresolved { loc: self.loc(fi, n), reason: reason.into(), text: one_line(f.text_str(n), 100) }
    }

    /// `a.b.c` as segments, if every part is a plain name.
    pub fn path(&self, fi: usize, n: u32) -> Option<Vec<Seg>> {
        let f = self.files[fi].file();
        match f.tree.k(n) {
            K::NameRef => Some(vec![Seg { name: f.text_str(n).to_string() }]),
            K::DotQualified => {
                let (a, b) = psi::qualified_parts(&f, n)?;
                if f.tree.k(b) != K::NameRef {
                    return None;
                }
                let mut v = self.path(fi, a)?;
                v.push(Seg { name: f.text_str(b).to_string() });
                Some(v)
            }
            _ => None,
        }
    }

    pub fn eval(&mut self, fi: usize, n: u32) -> Field<Value> {
        let files = self.files;
        let f = files[fi].file();
        let n = psi::deparenthesize(&f, n);
        match f.tree.k(n) {
            K::StringTemplate => self.string(fi, n).map(Value::Str),
            K::IntConst => parse_int(f.text_str(n)).map(Value::Int).ok_or_else(|| self.unres(fi, n, "integer literal not understood (suffix, or out of range)")),
            K::BoolConst => Ok(Value::Bool(f.text_str(n) == "true")),
            K::Null => Ok(Value::Null),
            K::Binary => {
                if f.op_text(n) != b"+" {
                    return Err(self.unres(fi, n, format!("operator `{}` is not evaluated", String::from_utf8_lossy(f.op_text(n)))));
                }
                let mut kids = f.tree.children(n);
                let (l, _, r) = (kids.next(), kids.next(), kids.next());
                let (Some(l), Some(r)) = (l, r) else { return Err(self.unres(fi, n, "malformed expression")) };
                let lv = self.eval(fi, l)?;
                let rv = self.eval(fi, r)?;
                match (lv, rv) {
                    (Value::Str(a), Value::Str(b)) => Ok(Value::Str(a + &b)),
                    (Value::Str(a), Value::Int(b)) => Ok(Value::Str(format!("{a}{b}"))),
                    (Value::Str(a), Value::Bool(b)) => Ok(Value::Str(format!("{a}{b}"))),
                    _ => Err(self.unres(fi, n, "`+` of values that are not both strings")),
                }
            }
            K::NameRef | K::DotQualified => self.path_or_call(fi, n),
            K::Call => self.call(fi, n, None),
            _ => Err(self.unres(fi, n, "expression is not a literal the scaffold evaluates")),
        }
    }

    fn path_or_call(&mut self, fi: usize, n: u32) -> Field<Value> {
        let files = self.files;
        let f = files[fi].file();
        if f.tree.k(n) == K::DotQualified {
            let Some((recv, sel)) = psi::qualified_parts(&f, n) else { return Err(self.unres(fi, n, "malformed expression")) };
            match f.tree.k(sel) {
                K::Call => return self.call(fi, sel, Some(recv)),
                // `Name::class.java`
                K::NameRef if f.tree.k(recv) == K::ClassLiteral && f.text_str(sel) == "java" => {
                    let c = f.tree.first_child(recv).filter(|&c| f.tree.k(c) == K::NameRef);
                    return match c {
                        Some(c) => Ok(Value::Class(f.text_str(c).to_string())),
                        None => Err(self.unres(fi, n, "class literal of a qualified or generic type")),
                    };
                }
                _ => {}
            }
        }
        let Some(segs) = self.path(fi, n) else { return Err(self.unres(fi, n, "expression is not a plain name")) };
        // `Category.CORRECTNESS` and the like, also with a package in front.
        if segs.len() >= 2 {
            let ty = &segs[segs.len() - 2].name;
            let package_only = segs[..segs.len() - 2].iter().all(|s| s.name.chars().next().is_some_and(|c| c.is_lowercase()));
            if ENUM_TYPES.contains(&ty.as_str()) && package_only {
                return Ok(Value::Enum(ty.clone(), segs[segs.len() - 1].name.clone()));
            }
        }
        let (pfi, prop) = self.resolve_prop(fi, n, &segs).map_err(|why| self.unres(fi, n, why))?;
        self.eval_property(pfi, prop, fi, n)
    }

    /// The value of a property's initializer; `at` is the reference, for the error's place.
    fn eval_property(&mut self, pfi: usize, prop: u32, from: usize, at: u32) -> Field<Value> {
        let init = self.property_expr(pfi, prop).map_err(|why| self.unres(from, at, why))?;
        if self.visiting.contains(&(pfi, prop)) || self.visiting.len() > 32 {
            return Err(self.unres(from, at, "constant refers to itself"));
        }
        self.visiting.push((pfi, prop));
        let r = self.eval(pfi, init);
        self.visiting.pop();
        r
    }

    /// The expression a property's value is: its initializer, or an expression-bodied getter of a
    /// `val`. A `var`, a delegate and a block getter are not constants.
    pub fn property_expr(&self, pfi: usize, prop: u32) -> Result<u32, String> {
        let f = self.files[pfi].file();
        if f.own_token(prop, T::Val).is_none() {
            return Err("a `var` is not a constant".into());
        }
        if let Some(init) = psi::initializer(&f, prop) {
            return Ok(init);
        }
        if let Some(acc) = f.tree.children(prop).find(|&c| f.tree.k(c) == K::PropertyAccessor) {
            if f.own_token(acc, T::Eq).is_some() && f.text(acc).starts_with(b"get") {
                if let Some(e) = f.tree.last_child(acc).filter(|&c| psi::is_expression(f.tree.k(c))) {
                    return Ok(e);
                }
            }
            // `get() { return … }`: a block of that one statement.
            if let Some(b) = f.tree.children(acc).find(|&c| f.tree.k(c) == K::Block).filter(|_| f.text(acc).starts_with(b"get")) {
                let mut st = f.tree.children(b);
                if let (Some(r), None) = (st.next(), st.next()) {
                    if f.tree.k(r) == K::Return {
                        if let Some(e) = f.tree.last_child(r).filter(|&c| psi::is_expression(f.tree.k(c))) {
                            return Ok(e);
                        }
                    }
                }
            }
        }
        Err("property has no initializer the scaffold reads (delegate, computed getter or abstract)".into())
    }

    fn call(&mut self, fi: usize, call: u32, recv: Option<u32>) -> Field<Value> {
        let files = self.files;
        let f = files[fi].file();
        let Some(callee) = psi::callee_name(&f, call).map(|b| String::from_utf8_lossy(b).into_owned()) else {
            return Err(self.unres(fi, call, "call is not a simple call"));
        };
        let whole = recv.map(|_| f.tree.parent_of(call).unwrap_or(call)).unwrap_or(call);
        let args: Vec<u32> = psi::value_args(&f, call).collect();
        let has_lambda = f.tree.children(call).any(|c| f.tree.k(c) == K::LambdaArgument);
        // `receiver.trimIndent()`, `receiver.trimMargin()`, `receiver.trimMargin("|")`.
        if let (Some(r), "trimIndent" | "trimMargin") = (recv, callee.as_str()) {
            let base = match self.eval(fi, r)? {
                Value::Str(s) => s,
                _ => return Err(self.unres(fi, r, format!("`{callee}` of a value that is not a string"))),
            };
            if has_lambda || args.len() > 1 || (callee == "trimIndent" && !args.is_empty()) {
                return Err(self.unres(fi, whole, format!("`{callee}` with arguments the scaffold does not read")));
            }
            if base.chars().any(|c| !is_ascii_or_plain(c)) {
                return Err(self.unres(fi, r, "string holds whitespace characters outside ASCII, whose `isWhitespace` the scaffold does not mirror"));
            }
            return if callee == "trimIndent" {
                Ok(Value::Str(trim_indent(&base)))
            } else {
                let prefix = match args.first() {
                    None => "|".to_string(),
                    Some(&a) => match psi::arg_expression(&f, a).map(|e| (e, self.eval(fi, e))) {
                        Some((_, Ok(Value::Str(p)))) if !p.trim().is_empty() => p,
                        Some((e, _)) => return Err(self.unres(fi, e, "`trimMargin` prefix is not a literal non-blank string")),
                        None => return Err(self.unres(fi, a, "malformed argument")),
                    },
                };
                Ok(Value::Str(trim_margin(&base, &prefix)))
            };
        }
        if has_lambda {
            return Err(self.unres(fi, whole, format!("call to `{callee}` with a lambda is not evaluated")));
        }
        let recv_path = recv.and_then(|r| self.path(fi, r));
        let recv_name = recv_path.as_ref().map(|p| p.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join("."));
        match (recv_name.as_deref(), callee.as_str()) {
            (None, c) if LIST_FNS.contains(&c) => self.list(fi, &f, &args, whole),
            (Some("EnumSet"), "of") | (Some("Arrays"), "asList") | (Some("Collections"), "singletonList" | "singleton") | (Some("Collections"), "emptyList") => self.list(fi, &f, &args, whole),
            (None, "Implementation") => self.implementation(fi, &f, &args, whole),
            _ => Err(self.unres(fi, whole, format!("call to `{callee}(…)` is not evaluated"))),
        }
    }

    fn list(&mut self, fi: usize, f: &KtFile, args: &[u32], whole: u32) -> Field<Value> {
        let mut out = Vec::new();
        for &a in args {
            if psi::is_named_arg(f, a) || f.text(a).starts_with(b"*") {
                return Err(self.unres(fi, a, "named or spread argument in a list"));
            }
            let Some(e) = psi::arg_expression(f, a) else { return Err(self.unres(fi, whole, "malformed argument")) };
            out.push(self.eval(fi, e)?);
        }
        Ok(Value::List(out))
    }

    fn implementation(&mut self, fi: usize, f: &KtFile, args: &[u32], whole: u32) -> Field<Value> {
        if args.is_empty() || args.iter().any(|&a| psi::is_named_arg(f, a)) {
            return Err(self.unres(fi, whole, "`Implementation` with named or no arguments"));
        }
        let first = psi::arg_expression(f, args[0]).unwrap_or(args[0]);
        let class = match self.eval(fi, first)? {
            Value::Class(c) => c,
            _ => return Err(self.unres(fi, first, "detector is not written `Name::class.java`")),
        };
        let mut scopes = Vec::new();
        for &a in &args[1..] {
            let e = psi::arg_expression(f, a).unwrap_or(a);
            scopes.push(self.eval(fi, e).and_then(|v| match &v {
                Value::Enum(t, n) if t == "Scope" => Ok(vec![n.clone()]),
                Value::List(items) => items
                    .iter()
                    .map(|i| match i {
                        Value::Enum(t, n) if t == "Scope" => Ok(n.clone()),
                        _ => Err(self.unres(fi, e, "scope set holds something other than `Scope.X`")),
                    })
                    .collect(),
                _ => Err(self.unres(fi, e, "scope is not `Scope.X` or a set of them")),
            }));
        }
        Ok(Value::Implementation(super::model::Implementation { class, scopes }))
    }

    /// A string template as the compiler builds it.
    fn string(&mut self, fi: usize, n: u32) -> Field<String> {
        let files = self.files;
        let f = files[fi].file();
        let raw = f.text(n).starts_with(b"\"\"\"");
        let mut out = String::new();
        let mut high: Option<u16> = None;
        for c in f.tree.children(n) {
            let piece = match f.tree.k(c) {
                K::LiteralStringEntry => f.text_str(c).to_string(),
                K::EscapeStringEntry if !raw => match decode_escape(f.text_str(c)) {
                    Some(Esc::Char(ch)) => ch.to_string(),
                    Some(Esc::Unit(u)) => {
                        // A surrogate pair is two escapes in a row.
                        match (high.take(), u) {
                            (Some(h), l) if (0xDC00..0xE000).contains(&l) => {
                                let ch = char::from_u32(0x10000 + (((h as u32) - 0xD800) << 10) + ((l as u32) - 0xDC00)).unwrap();
                                ch.to_string()
                            }
                            (None, h) if (0xD800..0xDC00).contains(&h) => {
                                high = Some(h);
                                String::new()
                            }
                            _ => return Err(self.unres(fi, c, "unpaired surrogate escape")),
                        }
                    }
                    None => return Err(self.unres(fi, c, "escape sequence not understood")),
                },
                K::ShortTemplateEntry | K::LongTemplateEntry => {
                    if high.is_some() {
                        return Err(self.unres(fi, c, "unpaired surrogate escape"));
                    }
                    let Some(e) = f.tree.first_child(c) else { return Err(self.unres(fi, c, "empty template")) };
                    match self.eval(fi, e).map_err(|u| if u.loc == self.loc(fi, e) { self.unres(fi, c, format!("template `{}`: {}", f.text_str(c), u.reason)) } else { u })? {
                        Value::Str(s) => s,
                        Value::Int(i) => i.to_string(),
                        Value::Bool(b) => b.to_string(),
                        _ => return Err(self.unres(fi, c, "template value is not a string, number or boolean")),
                    }
                }
                _ => return Err(self.unres(fi, c, "string entry not understood")),
            };
            if high.is_some() && f.tree.k(c) != K::EscapeStringEntry {
                return Err(self.unres(fi, c, "unpaired surrogate escape"));
            }
            out.push_str(&piece);
        }
        if high.is_some() {
            return Err(self.unres(fi, n, "unpaired surrogate escape"));
        }
        Ok(out)
    }

    // --- Names ------------------------------------------------------------------------------

    /// The property a dotted name refers to, from the place it is written.
    pub fn resolve_prop(&self, fi: usize, at: u32, segs: &[Seg]) -> Result<(usize, u32), String> {
        let files = self.files;
        let f = files[fi].file();
        if segs.len() == 1 {
            let name = &segs[0].name;
            // The enclosing classes and objects, innermost first (a class's companion too).
            let mut cur = Some(at);
            while let Some(n) = cur {
                if matches!(f.tree.k(n), K::Class | K::ObjectDeclaration) {
                    if let Some(p) = self.member_prop(fi, n, name) {
                        return Ok((fi, p));
                    }
                }
                cur = f.tree.parent_of(n);
            }
            let mut found = Vec::new();
            for (i, sf) in files.iter().enumerate() {
                if i != fi && package_of(&sf.file()) != package_of(&f) && !imports(&f, &package_of(&sf.file()), name) {
                    continue;
                }
                let g = sf.file();
                for c in g.tree.children(0) {
                    if g.tree.k(c) == K::Property && g.name(c) == Some(name.as_bytes()) {
                        found.push((i, c));
                    }
                }
            }
            return match found.len() {
                1 => Ok(found[0]),
                0 => Err(format!("`{name}` is not defined in the given sources")),
                _ => Err(format!("`{name}` is defined more than once in the given sources")),
            };
        }
        // `Owner.NAME`, `Owner.Companion.NAME`, `pkg.Owner.NAME`, `Outer.Inner.NAME`.
        let mut i = 0;
        while i + 1 < segs.len() - 1 && segs[i].name.chars().next().is_some_and(|c| c.is_lowercase()) {
            i += 1;
        }
        let owner_name = &segs[i].name;
        let mut owner = if owner_name == "Companion" && i == 0 { self.enclosing_companion(fi, at).ok_or("`Companion` outside a class with a companion object")? } else { self.find_class(fi, owner_name)? };
        for s in &segs[i + 1..segs.len() - 1] {
            if s.name == "Companion" {
                if let Some(c) = self.companion(owner.0, owner.1) {
                    owner = (owner.0, c);
                    continue;
                }
            }
            owner = self.nested_class(owner.0, owner.1, &s.name).ok_or_else(|| format!("`{}` has no nested `{}` in the given sources", owner_name, s.name))?;
        }
        let name = &segs[segs.len() - 1].name;
        self.member_prop(owner.0, owner.1, name).map(|p| (owner.0, p)).ok_or_else(|| format!("`{}` has no property `{name}` in the given sources", segs[segs.len() - 2].name))
    }

    /// The companion object of the class a node is in (or the one it is in).
    fn enclosing_companion(&self, fi: usize, at: u32) -> Option<(usize, u32)> {
        let f = self.files[fi].file();
        let mut cur = Some(at);
        while let Some(n) = cur {
            if matches!(f.tree.k(n), K::Class | K::ObjectDeclaration) {
                if f.has_modifier(n, Soft::Companion) {
                    return Some((fi, n));
                }
                if let Some(c) = self.companion(fi, n) {
                    return Some((fi, c));
                }
            }
            cur = f.tree.parent_of(n);
        }
        None
    }

    /// A class or object by simple name: the one in this file, or the only one.
    pub fn find_class(&self, fi: usize, name: &str) -> Result<(usize, u32), String> {
        let mut all = Vec::new();
        for (i, sf) in self.files.iter().enumerate() {
            let g = sf.file();
            for n in 0..g.tree.len() {
                if matches!(g.tree.k(n), K::Class | K::ObjectDeclaration) && g.name(n) == Some(name.as_bytes()) {
                    all.push((i, n));
                }
            }
        }
        let here: Vec<_> = all.iter().copied().filter(|&(i, _)| i == fi).collect();
        match (all.len(), here.len()) {
            (0, _) => Err(format!("`{name}` is not defined in the given sources")),
            (1, _) => Ok(all[0]),
            (_, 1) => Ok(here[0]),
            _ => Err(format!("`{name}` is defined more than once in the given sources")),
        }
    }

    fn nested_class(&self, fi: usize, owner: u32, name: &str) -> Option<(usize, u32)> {
        let f = self.files[fi].file();
        let body = f.tree.child(owner, K::ClassBody)?;
        f.tree.children(body).find(|&c| matches!(f.tree.k(c), K::Class | K::ObjectDeclaration) && f.name(c) == Some(name.as_bytes())).map(|c| (fi, c))
    }

    fn companion(&self, fi: usize, owner: u32) -> Option<u32> {
        let f = self.files[fi].file();
        let body = f.tree.child(owner, K::ClassBody)?;
        f.tree.children(body).find(|&c| f.tree.k(c) == K::ObjectDeclaration && f.has_modifier(c, Soft::Companion))
    }

    /// A property of a class or object body, or of its companion.
    fn member_prop(&self, fi: usize, class: u32, name: &str) -> Option<u32> {
        let f = self.files[fi].file();
        let find = |owner: u32| {
            let body = f.tree.child(owner, K::ClassBody)?;
            f.tree.children(body).find(|&c| f.tree.k(c) == K::Property && f.name(c) == Some(name.as_bytes()))
        };
        find(class).or_else(|| self.companion(fi, class).and_then(find))
    }
}

fn package_of(f: &KtFile) -> String {
    f.tree.child(0, K::PackageDirective).map(|p| f.text_str(p).trim_start_matches("package").trim().trim_end_matches(';').trim().to_string()).unwrap_or_default()
}

/// Whether `f` has `import <pkg>.<name>` or `import <pkg>.*`.
fn imports(f: &KtFile, pkg: &str, name: &str) -> bool {
    let Some(list) = f.tree.child(0, K::ImportList) else { return false };
    f.tree.children(list).any(|i| {
        let t = f.text_str(i).trim_start_matches("import").trim().trim_end_matches(';').trim().to_string();
        t == format!("{pkg}.{name}") || t == format!("{pkg}.*")
    })
}

fn parse_int(text: &str) -> Option<i64> {
    let t: String = text.chars().filter(|&c| c != '_').collect();
    let t = t.strip_suffix(['L', 'l']).unwrap_or(&t);
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()
    } else if let Some(b) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        i64::from_str_radix(b, 2).ok()
    } else {
        t.parse().ok()
    }
}

enum Esc {
    Char(char),
    /// A `\uXXXX` that is half of a surrogate pair.
    Unit(u16),
}

fn decode_escape(text: &str) -> Option<Esc> {
    let rest = text.strip_prefix('\\')?;
    let mut cs = rest.chars();
    let c = cs.next()?;
    let one = |ch| if cs.as_str().is_empty() { Some(Esc::Char(ch)) } else { None };
    match c {
        't' => one('\t'),
        'b' => one('\u{8}'),
        'n' => one('\n'),
        'r' => one('\r'),
        '\'' => one('\''),
        '"' => one('"'),
        '\\' => one('\\'),
        '$' => one('$'),
        'u' => {
            let hex = cs.as_str();
            if hex.len() != 4 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let u = u16::from_str_radix(hex, 16).ok()?;
            if (0xD800..0xE000).contains(&u) {
                Some(Esc::Unit(u))
            } else {
                char::from_u32(u as u32).map(Esc::Char)
            }
        }
        _ => None,
    }
}

/// Characters for which the scaffold's whitespace test and Kotlin's `Char.isWhitespace` agree.
fn is_ascii_or_plain(c: char) -> bool {
    c.is_ascii() || !(is_kotlin_space(c) || c.is_whitespace())
}

/// Kotlin's `Char.isWhitespace()`: `Character.isWhitespace(c) || Character.isSpaceChar(c)`.
pub fn is_kotlin_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}'..='\u{1f}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

/// `String.lines()`: split at `\r\n`, `\n` and `\r`.
fn lines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let (mut start, mut i) = (0, 0);
    while i < b.len() {
        match b[i] {
            b'\n' => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            b'\r' => {
                out.push(&s[start..i]);
                if b.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&s[start..]);
    out
}

fn is_blank(s: &str) -> bool {
    s.chars().all(is_kotlin_space)
}

fn indent_width(s: &str) -> usize {
    s.chars().take_while(|&c| is_kotlin_space(c)).count()
}

/// `String.reindent` for an empty new indent: the first and last lines go if blank; `cut` maps a
/// line to its new text, or `None` to keep it as it is.
fn reindent(s: &str, cut: impl Fn(&str) -> Option<String>) -> String {
    let ls = lines(s);
    let last = ls.len() - 1;
    let mut out: Vec<String> = Vec::new();
    for (i, l) in ls.iter().enumerate() {
        if (i == 0 || i == last) && is_blank(l) {
            continue;
        }
        out.push(cut(l).unwrap_or_else(|| (*l).to_string()));
    }
    out.join("\n")
}

/// `String.trimIndent()`.
pub fn trim_indent(s: &str) -> String {
    let min = lines(s).into_iter().filter(|l| !is_blank(l)).map(indent_width).min().unwrap_or(0);
    reindent(s, |l| Some(l.chars().skip(min).collect()))
}

/// `String.trimMargin(prefix)`.
pub fn trim_margin(s: &str, prefix: &str) -> String {
    reindent(s, |l| {
        let at = l.char_indices().find(|&(_, c)| !is_kotlin_space(c)).map(|(i, _)| i)?;
        l[at..].strip_prefix(prefix).map(|rest| rest.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_indent_matches_kotlin() {
        assert_eq!(trim_indent("\n    a\n      b\n\n    c\n  "), "a\n  b\n\nc");
        assert_eq!(trim_indent("  x"), "x");
        assert_eq!(trim_indent(""), "");
    }

    #[test]
    fn trim_margin_matches_kotlin() {
        assert_eq!(trim_margin("\n  |a\n  |  b\n  c\n", "|"), "a\n  b\n  c");
    }
}
