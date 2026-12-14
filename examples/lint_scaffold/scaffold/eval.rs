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
    /// `Name::class.java`: the name, and the class it is in the given sources, if it is.
    Class(String, Result<(usize, u32), String>),
    /// `Implementation(Name::class.java, scopes…)`.
    Implementation(super::model::Implementation),
}

/// The enum-like lint types whose constants are read by name.
pub const ENUM_TYPES: &[&str] = &["Category", "Severity", "Scope", "ResourceFolderType"];

const LIST_FNS: &[&str] = &["listOf", "setOf", "mutableListOf", "arrayListOf", "mutableSetOf", "linkedSetOf", "arrayOf", "emptyList", "emptySet"];

pub struct Evaluator<'a> {
    pub files: &'a [SourceFile],
    meta: Vec<FileMeta>,
    visiting: Vec<(usize, u32)>,
}

/// One segment of a dotted name.
#[derive(Clone, Debug)]
pub struct Seg {
    pub name: String,
}

impl<'a> Evaluator<'a> {
    pub fn new(files: &'a [SourceFile]) -> Self {
        Evaluator { files, meta: files.iter().map(|sf| file_meta(&sf.file())).collect(), visiting: Vec::new() }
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
                // `Name::class.java` or `org.jetbrains.uast.UClass::class.java`
                K::NameRef if f.tree.k(recv) == K::ClassLiteral && f.text_str(sel) == "java" => {
                    if let Some(c) = f.tree.first_child(recv) {
                        if f.tree.k(c) == K::NameRef {
                            let name = f.text_str(c).to_string();
                            let target = self.find_class(fi, c, &name);
                            return Ok(Value::Class(name, target));
                        }
                        if let Some(segs) = self.path(fi, c) {
                            let parts: Vec<&str> = segs.iter().map(|s| s.name.as_str()).collect();
                            if parts.len() == 4 && parts[..3] == ["org", "jetbrains", "uast"] {
                                let fq = parts.join(".");
                                return Ok(Value::Class(fq, Err("external UAST type".into())));
                            }
                        }
                    }
                    return Err(self.unres(fi, n, "class literal of a qualified or generic type"));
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
        // Explicit import of a lint enum constant used as a bare name (`import ...Category.CORRECTNESS`).
        if segs.len() == 1 {
            if let Some((ty, member)) = self.imported_enum(fi, n) {
                return Ok(Value::Enum(ty, member));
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
        let (class, class_target) = match self.eval(fi, first)? {
            Value::Class(c, t) => (c, t),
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
        Ok(Value::Implementation(super::model::Implementation { class, class_target, scopes }))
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
    //
    // Kotlin resolves a simple name from the inside out: the members of the enclosing classes
    // (their own, then what they inherit), then the file's explicit imports, then the declarations
    // of the file's own package, then star imports. A name is read only when that walk ends at one
    // declaration in the given sources; a name that may be inherited, imported from somewhere that
    // is not among the sources, or claimed by two declarations of the same rank is unresolved.

    /// The property a dotted name refers to, from the place it is written.
    pub fn resolve_prop(&self, fi: usize, at: u32, segs: &[Seg]) -> Result<(usize, u32), String> {
        let names: Vec<&str> = segs.iter().map(|s| s.name.as_str()).collect();
        let last = names.len() - 1;
        if last == 0 {
            let name = names[0];
            if let Some(p) = self.scoped_prop(fi, at, name)? {
                return Ok(p);
            }
            return self.toplevel(fi, name, Want::Prop)?.ok_or_else(|| format!("`{name}` is not defined in the given sources"));
        }
        // `Owner.NAME`, `Owner.Companion.NAME`, `pkg.Owner.NAME`, `Outer.Inner.NAME`.
        let first = names[0];
        let owner = if first == "Companion" {
            self.enclosing_companion(fi, at).ok_or("`Companion` outside a class with a companion object")?
        } else {
            match self.class_in_scope(fi, at, first)? {
                Some(o) => o,
                None => {
                    // Not a class in scope: a package prefix, which must match a package exactly.
                    let hits = self.lookup_path(&names[..], Want::Prop);
                    return match hits.len() {
                        1 => Ok(hits[0]),
                        0 => Err(format!("`{}` is not defined in the given sources", names[..last].join("."))),
                        _ => Err(format!("`{}` is defined more than once in the given sources", names.join("."))),
                    };
                }
            }
        };
        let owner = self.walk_nested(owner, first, &names[1..last])?;
        let name = names[last];
        self.member_prop(owner.0, owner.1, name).map(|p| (owner.0, p)).ok_or_else(|| format!("`{}` has no property `{name}` in the given sources", names[last - 1]))
    }

    /// The companion object of the class a node is in (or the one it is in).
    fn enclosing_companion(&self, fi: usize, at: u32) -> Option<(usize, u32)> {
        let f = self.files[fi].file();
        for n in self.enclosing(fi, at) {
            if f.has_modifier(n, Soft::Companion) {
                return Some((fi, n));
            }
            if let Some(c) = self.companion(fi, n) {
                return Some((fi, c));
            }
        }
        None
    }

    /// A class or object by simple name, from the place it is written.
    pub fn find_class(&self, fi: usize, at: u32, name: &str) -> Result<(usize, u32), String> {
        self.class_in_scope(fi, at, name)?.ok_or_else(|| format!("`{name}` is not defined in the given sources"))
    }

    /// The classes and objects a node is inside, innermost first.
    fn enclosing(&self, fi: usize, at: u32) -> Vec<u32> {
        let f = self.files[fi].file();
        let mut out = Vec::new();
        let mut cur = Some(at);
        while let Some(n) = cur {
            if matches!(f.tree.k(n), K::Class | K::ObjectDeclaration) {
                out.push(n);
            }
            cur = f.tree.parent_of(n);
        }
        out
    }

    /// The first supertype of a class that is not a lint base type, or one that is delegated to:
    /// what it brings into scope is not followed.
    fn foreign_super(&self, fi: usize, class: u32) -> Option<String> {
        let f = self.files[fi].file();
        supertypes(&f, class).into_iter().find(|s| s.is_delegated || !LINT_BASES.contains(&s.name.as_str())).map(|s| s.name)
    }

    fn inherited(&self, fi: usize, class: u32, name: &str, sup: &str) -> String {
        let f = self.files[fi].file();
        let owner = f.name(class).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_else(|| "a companion object".into());
        format!("`{name}` is not in `{owner}` itself, which has the supertype `{sup}` whose members it could be: inherited scope not followed")
    }

    /// A property by simple name in the enclosing classes (their companions too): `Ok(None)` when
    /// no enclosing class has it and none could inherit it.
    fn scoped_prop(&self, fi: usize, at: u32, name: &str) -> Result<Option<(usize, u32)>, String> {
        for n in self.enclosing(fi, at) {
            if let Some(p) = self.own_prop(fi, n, name) {
                return Ok(Some((fi, p)));
            }
            if let Some(sup) = self.foreign_super(fi, n) {
                return Err(self.inherited(fi, n, name, &sup));
            }
            if let Some(c) = self.companion(fi, n) {
                if let Some(p) = self.own_prop(fi, c, name) {
                    return Ok(Some((fi, p)));
                }
                if let Some(sup) = self.foreign_super(fi, c) {
                    return Err(self.inherited(fi, c, name, &sup));
                }
            }
        }
        Ok(None)
    }

    /// A class or object by simple name: a nested one of an enclosing class, else a top-level one
    /// by the rules for imports and packages.
    fn class_in_scope(&self, fi: usize, at: u32, name: &str) -> Result<Option<(usize, u32)>, String> {
        let f = self.files[fi].file();
        let encl = self.enclosing(fi, at);
        // The class itself is named from outside it: its own supertypes do not hide it.
        let self_named = encl.iter().any(|&n| f.name(n) == Some(name.as_bytes()));
        for &n in &encl {
            if let Some(c) = self.nested_class(fi, n, name).or_else(|| self.companion(fi, n).and_then(|c| self.nested_class(fi, c, name))) {
                return Ok(Some(c));
            }
            if !self_named {
                if let Some(sup) = self.foreign_super(fi, n) {
                    return Err(self.inherited(fi, n, name, &sup));
                }
            }
        }
        self.toplevel(fi, name, Want::Class)
    }

    /// A top-level class or property by simple name, as `fi`'s imports and package see it: an
    /// explicit import first (an `as` alias is the name, the original is not), then the file's
    /// package, then star imports. `Ok(None)` when none of them has it.
    fn toplevel(&self, fi: usize, name: &str, want: Want) -> Result<Option<(usize, u32)>, String> {
        let m = &self.meta[fi];
        let explicit: Vec<&Import> = m.imports.iter().filter(|i| !i.star && i.local() == name).collect();
        if !explicit.is_empty() {
            let mut hits: Vec<(usize, u32)> = Vec::new();
            for i in &explicit {
                hits.extend(self.lookup_path(&i.path[..], want));
            }
            hits.sort();
            hits.dedup();
            return match hits.len() {
                1 => Ok(Some(hits[0])),
                0 => {
                    let path = explicit[0].path.join(".");
                    let elsewhere = (0..self.files.len()).any(|i| !self.package_decls_named(i, name, want).is_empty());
                    Err(if elsewhere { format!("`{name}` is imported from `{path}`, which is not in the given sources (a `{name}` in another package is not it)") } else { format!("`{name}` is not defined in the given sources") })
                }
                _ => Err(format!("`{name}` is imported from more than one place in the given sources")),
            };
        }
        let same = self.package_decls(&m.package, name, want);
        match same.len() {
            1 => return Ok(Some(same[0])),
            0 => {}
            _ => return Err(format!("`{name}` is defined more than once in the package `{}` of the given sources", m.package)),
        }
        let mut stars: Vec<(usize, u32)> = Vec::new();
        for i in m.imports.iter().filter(|i| i.star) {
            stars.extend(self.package_decls(&i.path.join("."), name, want));
        }
        stars.sort();
        stars.dedup();
        match stars.len() {
            0 => Ok(None),
            1 => Ok(Some(stars[0])),
            _ => Err(format!("`{name}` is defined in more than one package the file star-imports")),
        }
    }

    /// Top-level declarations of `name` (classes and objects, or properties) in a package.
    fn package_decls(&self, pkg: &str, name: &str, want: Want) -> Vec<(usize, u32)> {
        let mut out = Vec::new();
        for (i, m) in self.meta.iter().enumerate() {
            if m.package == pkg {
                out.extend(self.package_decls_named(i, name, want));
            }
        }
        out
    }

    fn package_decls_named(&self, fi: usize, name: &str, want: Want) -> Vec<(usize, u32)> {
        let m = &self.meta[fi];
        let list = if want == Want::Class { &m.classes } else { &m.props };
        list.iter().filter(|(n, _)| n == name).map(|&(_, node)| (fi, node)).collect()
    }

    /// What a fully written name (`pkg.Owner.Inner.NAME`, `pkg.NAME`) refers to: the package is
    /// the leading segments exactly, then a top-level class, the nested ones, and the member.
    fn lookup_path(&self, segs: &[impl AsRef<str>], want: Want) -> Vec<(usize, u32)> {
        let segs: Vec<&str> = segs.iter().map(|s| s.as_ref()).collect();
        let k = segs.len();
        let mut out = Vec::new();
        for j in 0..k {
            let pkg = segs[..j].join(".");
            if j == k - 1 {
                out.extend(self.package_decls(&pkg, segs[j], want));
                continue;
            }
            for owner in self.package_decls(&pkg, segs[j], Want::Class) {
                let Ok(o) = self.walk_nested(owner, segs[j], &segs[j + 1..k - 1]) else { continue };
                let hit = match want {
                    Want::Prop => self.member_prop(o.0, o.1, segs[k - 1]).map(|p| (o.0, p)),
                    Want::Class => self.nested_class(o.0, o.1, segs[k - 1]),
                };
                out.extend(hit);
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Down through nested classes and `Companion`s.
    fn walk_nested(&self, mut owner: (usize, u32), owner_name: &str, names: &[&str]) -> Result<(usize, u32), String> {
        let mut at_name = owner_name;
        for &s in names {
            if s == "Companion" {
                if let Some(c) = self.companion(owner.0, owner.1) {
                    owner = (owner.0, c);
                    at_name = s;
                    continue;
                }
            }
            owner = self.nested_class(owner.0, owner.1, s).ok_or_else(|| format!("`{at_name}` has no nested `{s}` in the given sources"))?;
            at_name = s;
        }
        Ok(owner)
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

    /// A property declared in a class or object body.
    fn own_prop(&self, fi: usize, class: u32, name: &str) -> Option<u32> {
        let f = self.files[fi].file();
        let body = f.tree.child(class, K::ClassBody)?;
        f.tree.children(body).find(|&c| f.tree.k(c) == K::Property && f.name(c) == Some(name.as_bytes()))
    }

    /// A property of a class or object body, or of its companion.
    fn member_prop(&self, fi: usize, class: u32, name: &str) -> Option<u32> {
        self.own_prop(fi, class, name).or_else(|| self.companion(fi, class).and_then(|c| self.own_prop(fi, c, name)))
    }

    /// If `n` is a bare name that an explicit import in `fi` binds to a known Android Lint enum
    /// constant (`com.android.tools.lint.detector.api.Category.CORRECTNESS`, `...Severity.ERROR`,
    /// `...Scope.*`, `com.android.resources.ResourceFolderType.*`), returns `(enum_type, member)`.
    /// Shadowing by an enclosing class member or inherited scope takes precedence (returns `None`).
    pub fn imported_enum(&self, fi: usize, n: u32) -> Option<(String, String)> {
        let f = self.files[fi].file();
        if f.tree.k(n) != K::NameRef {
            return None;
        }
        let name = f.text_str(n);
        if !matches!(self.scoped_prop(fi, n, name), Ok(None)) {
            return None;
        }
        let explicit: Vec<&Import> = self.meta[fi].imports.iter().filter(|i| !i.star && i.local() == name).collect();
        if explicit.len() != 1 {
            return None;
        }
        lint_enum_path(&explicit[0].path).map(|(ty, member)| (ty.to_string(), member))
    }

    /// Whether a simple class name in `fi` is explicitly imported from a package other than
    /// `org.jetbrains.uast` or declared locally in the given sources (so it is not a UAST type).
    pub fn is_non_uast_type(&self, fi: usize, at: u32, name: &str) -> bool {
        if self.find_class(fi, at, name).is_ok() {
            return true;
        }
        let explicit: Vec<&Import> = self.meta[fi].imports.iter().filter(|i| !i.star && i.local() == name).collect();
        if !explicit.is_empty() {
            return explicit.iter().any(|i| {
                let p: Vec<&str> = i.path.iter().map(String::as_str).collect();
                !(p.len() == 4 && p[..3] == ["org", "jetbrains", "uast"])
            });
        }
        false
    }
}

fn lint_enum_path(path: &[String]) -> Option<(&'static str, String)> {
    let p: Vec<&str> = path.iter().map(String::as_str).collect();
    match p.as_slice() {
        ["com", "android", "tools", "lint", "detector", "api", "Category", member] => Some(("Category", (*member).to_string())),
        ["com", "android", "tools", "lint", "detector", "api", "Category", "Companion", member] => Some(("Category", (*member).to_string())),
        ["com", "android", "tools", "lint", "detector", "api", "Severity", member] => Some(("Severity", (*member).to_string())),
        ["com", "android", "tools", "lint", "detector", "api", "Scope", member] => Some(("Scope", (*member).to_string())),
        ["com", "android", "resources", "ResourceFolderType", member] => Some(("ResourceFolderType", (*member).to_string())),
        _ => None,
    }
}

/// What a name is looked up as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Want {
    Class,
    Prop,
}

/// Supertypes that bring nothing into scope that a constant could be: lint's own base classes
/// and scanner interfaces.
const LINT_BASES: &[&str] = &[
    "Detector",
    "ResourceXmlDetector",
    "LayoutDetector",
    "SourceCodeScanner",
    "XmlScanner",
    "ClassScanner",
    "GradleScanner",
    "OtherFileScanner",
    "BinaryResourceScanner",
    "ResourceFolderScanner",
    "TomlScanner",
    "UastScanner",
    "JavaPsiScanner",
    "JavaScanner",
    "IssueRegistry",
];

/// One entry of a class's supertype list.
pub struct Super {
    pub name: String,
    /// The entry in the supertype list.
    pub node: u32,
    /// `Name(…)`: a superclass, as opposed to an interface.
    pub is_call: bool,
    /// `Name by expression`: an interface whose members another object supplies.
    pub is_delegated: bool,
}

pub fn supertypes(f: &KtFile, class: u32) -> Vec<Super> {
    let Some(list) = f.tree.child(class, K::SuperTypeList) else { return Vec::new() };
    f.tree
        .children(list)
        .filter(|&e| matches!(f.tree.k(e), K::SuperTypeCallEntry | K::SuperTypeEntry | K::DelegatedSuperTypeEntry))
        .filter_map(|e| {
            let ty = f.tree.child(e, K::TypeReference)?;
            let text = f.text_str(ty);
            let no_generics = text.split('<').next().unwrap_or(text);
            let last = no_generics.rsplit('.').next().unwrap_or(no_generics).trim().to_string();
            Some(Super { name: last, node: e, is_call: f.tree.k(e) == K::SuperTypeCallEntry, is_delegated: f.tree.k(e) == K::DelegatedSuperTypeEntry })
        })
        .collect()
}

// --- Packages and imports ----------------------------------------------------------------------

struct Import {
    /// The path, a segment each (`a.b.C` is `a`, `b`, `C`; `a.b.*` is `a`, `b`).
    path: Vec<String>,
    alias: Option<String>,
    star: bool,
}

impl Import {
    /// The name the import makes available in its file: the alias, or the last segment.
    fn local(&self) -> &str {
        self.alias.as_deref().unwrap_or_else(|| self.path.last().map_or("", |s| s.as_str()))
    }
}

/// What a file declares at the top level, and the package and imports that decide what its names
/// refer to.
struct FileMeta {
    package: String,
    imports: Vec<Import>,
    classes: Vec<(String, u32)>,
    props: Vec<(String, u32)>,
}

fn file_meta(f: &KtFile) -> FileMeta {
    let mut m = FileMeta { package: package_of(f), imports: Vec::new(), classes: Vec::new(), props: Vec::new() };
    if let Some(list) = f.tree.child(0, K::ImportList) {
        for i in f.tree.children(list) {
            let text = f.text_str(i).trim().trim_start_matches("import").trim().trim_end_matches(';').trim().to_string();
            let tokens: Vec<&str> = text.split_whitespace().collect();
            let (path, alias) = match tokens.as_slice() {
                [p] => (*p, None),
                [p, "as", a] => (*p, Some(a.trim_matches('`').to_string())),
                _ => continue,
            };
            let star = path.ends_with(".*");
            let path = path.trim_end_matches(".*");
            m.imports.push(Import { path: path.split('.').map(|s| s.trim_matches('`').to_string()).collect(), alias, star });
        }
    }
    for c in f.tree.children(0) {
        let Some(name) = f.name(c).map(|b| String::from_utf8_lossy(b).into_owned()) else { continue };
        match f.tree.k(c) {
            K::Class | K::ObjectDeclaration => m.classes.push((name, c)),
            K::Property => m.props.push((name, c)),
            _ => {}
        }
    }
    m
}

fn package_of(f: &KtFile) -> String {
    f.tree.child(0, K::PackageDirective).map(|p| f.text_str(p).trim_start_matches("package").trim().trim_end_matches(';').trim().to_string()).unwrap_or_default()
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
