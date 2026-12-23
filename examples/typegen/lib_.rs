//! The library: members of PSI elements, strings, collections, and what each is in Rust.
use super::emit::*;
use greenlight::rulesrc::ir::*;

impl R { pub fn elem(&self) -> R { match self { R::List(x, _) | R::Set(x, _) | R::Seq(x) => (**x).clone(), R::Map(a, b, _) => R::Pair(a.clone(), b.clone()), R::Str(_) => R::Char, R::X("IntRange") => R::Int, _ => R::Open } } }
fn parse(s: &str) -> R {
    let s = s.trim(); if let Some(x) = s.strip_prefix("Option<").and_then(|x| x.strip_suffix('>')) { return opt(parse(x)); } if let Some(x) = s.strip_prefix("Vec<").and_then(|x| x.strip_suffix('>')) { return list(parse(x)); }
    let b = s.trim_end_matches("<'f>"); match b { "bool" => R::Bool, "i32" => R::Int, "&'f str" => R::Str(O::F), "&'static str" => R::Str(O::S), "String" => R::Str(O::O), "FqName" => R::X("FqName"), "Name" => R::X("Name"), "ImportPath" => R::X("ImportPath"), "TextRange" => R::X("TextRange"), "KtToken" => R::X("KtToken"), "()" => R::Unit, c => node(c) }
}
/// Kotlin member of a string, its arguments (`s` string or char, `i` Int), the Rust method, its result (`=`: like the receiver).
const STR: &[(&str, &str, &str, &str)] = &[
    ("startsWith", "s", "starts_with", "b"), ("endsWith", "s", "ends_with", "b"), ("contains", "s", "contains", "b"), ("isEmpty", "", "is_empty", "b"), ("isNotEmpty", "", "is_not_empty", "b"), ("isBlank", "", "is_blank", "b"), ("isNotBlank", "", "is_not_blank", "b"),
    ("length", "", "length", "i"), ("indexOf", "s", "index_of", "i"), ("lastIndexOf", "s", "last_index_of", "i"),
    ("substringBefore", "s", "substring_before", "="), ("substringAfter", "s", "substring_after", "="), ("substringBeforeLast", "s", "substring_before_last", "="), ("substringAfterLast", "s", "substring_after_last", "="), ("removePrefix", "s", "remove_prefix", "="), ("removeSuffix", "s", "remove_suffix", "="), ("removeSurrounding", "s", "remove_surrounding", "="),
    ("trim", "", "trimmed", "="), ("trimStart", "", "trimmed_start", "="), ("trimEnd", "", "trimmed_end", "="), ("take", "i", "take", "="), ("drop", "i", "drop", "="), ("dropLast", "i", "drop_last", "="), ("substring", "ii", "substring", "="), ("substring", "i", "substring_from", "="),
    ("lowercase", "", "lowercase", "S"), ("uppercase", "", "uppercase", "S"), ("toLowerCase", "", "lowercase", "S"), ("toUpperCase", "", "uppercase", "S"), ("replace", "ss", "replace", "S"), ("replaceFirst", "ss", "replace_first", "S"), ("trimMargin", "", "trim_margin", "S"), ("trimIndent", "", "trim_indent", "S"),
    ("split", "s", "split_to_list", "L"), ("lines", "", "lines_list", "L"), ("lineSequence", "", "lines_list", "Q"), ("toIntOrNull", "", "to_int_or_null", "?i"), ("first", "", "first", "c"), ("last", "", "last", "c"), ("firstOrNull", "", "first_or_null", "?c"), ("lastOrNull", "", "last_or_null", "?c"), ("get", "i", "char_at", "c"), ("getOrNull", "i", "char_or_null", "?c"), ("toList", "", "chars_list", "C"),
];

impl<'a> Gen<'a> {
    fn lit_true(&self, x: ExprId) -> bool { matches!(self.p.expr(x), Expr::Lit(Lit::Bool(true))) }
    fn is_fn(&self, x: ExprId) -> bool { match self.p.expr(x) { Expr::Lambda(_) => true, Expr::CallableRef(RefTarget::Class(_)) => false, Expr::CallableRef(_) => true, Expr::Local(v) => matches!(self.frames.get(self.frames.len() - 1 - v.depth as usize).and_then(|f| f.vars.get(&v.slot)), Some(Var { t: R::Fn(..), .. })), _ => false } }
    /// A string argument; a Char as a one-character string.
    fn text_arg(&mut self, x: ExprId) -> Res<String> {
        if let Expr::Lit(Lit::Char(c)) = self.p.expr(x) { return char::from_u32(*c as u32).map(|c| lit(&c.to_string())).ok_or("a lone surrogate".into()); }
        let y = self.expr0(x, None)?; let y = if let R::Opt(_) = y.t { self.unwrap(y) } else { y };
        if y.t == R::Char { return Ok(format!("&{}.to_string()", y.r())); } self.sref(y)
    }
    fn psi_arg(&mut self, targs: &[Ty], x: ExprId) -> Res<String> { match targs.first() { Some(Ty { class: ClassRef::Psi(c), .. }) => Ok(c.name().to_string()), Some(_) => Err("a type argument that is not PSI".into()), None => { let k = self.known(x, O::O).map(|k| match k.inner() { R::List(t, _) | R::Seq(t) => (**t).clone(), t => t.clone() }); match k { Some(R::Node(c)) => Ok(c.to_string()), _ => Err("a type argument it cannot infer".into()) } } } }

    pub fn member(&mut self, x: ExprId, r: E, name: &str, args: &[Arg], targs: &[Ty], want: Option<&R>) -> Res<E> {
        if r.t == R::Never { return Ok(r); }
        // Named arguments, in the order the library declares them.
        let sorted: Vec<Arg>; let args = if name != "joinToString" && args.iter().any(|a| a.name.is_some()) {
            let ps = self.table.named(name).iter().map(|&r| self.row(r).params).find(|ps| args.iter().all(|a| a.name.is_none_or(|n| ps.contains(&self.p.sym(n))))).ok_or(format!("named arguments of {name}()"))?;
            let v = Self::place(ps, args, self.p)?; if v.len() != args.len() || v.iter().any(|x| x.is_none()) { return Err(format!("named arguments of {name}()")); } sorted = v.into_iter().map(|x| arg_(x.unwrap())).collect(); &sorted[..] } else { args };
        let a: Vec<ExprId> = args.iter().map(|a| a.value).collect();
        // What works on any value, null included.
        match (name, a.len()) {
            ("let" | "run" | "also" | "apply", 1) => {
                if name == "run" || name == "apply" { return Err(format!("{name}()")); }
                let Expr::Lambda(f) = self.p.expr(a[0]) else { if name == "let" { let (f, t) = self.fnarg(a[0], &[r.t.clone()], None)?; if let Some(g) = f.strip_prefix('&') { return Ok(e(format!("{g}({})", r.s), t)); } let b = f.split_once("| ").map(|x| x.1.to_string()).unwrap_or_default(); return if r.place { Ok(e(replace_word(&b, "it", &r.s), t)) } else { Err("let with a callable reference".into()) }; } return Err("also()".into()) };
                let f = *f; let r = self.hold(r); let (pat, vars) = self.lambda_params(f, &[r.t.clone()])?;
                if name == "also" { let mut b = String::new(); self.inline_stmt(f, vars, &mut b)?; return Ok(e(format!("{{\nlet {pat} = {};\n{b}{pat}\n}}", r.s), r.t).prec(0)); }
                let y = self.inline(f, vars, want)?; let b = y.s.strip_prefix("{\n").and_then(|s| s.strip_suffix('}')).unwrap_or(&y.s).to_string(); let y2 = if y.t.has_borrow() { return Err("let with a borrowed result".into()) } else { y.t };
                return Ok(e(format!("{{\nlet {pat} = {};\n{b}}}", r.s), y2).prec(0));
            }
            ("takeIf" | "takeUnless", 1) => { let r = self.hold(r); let (f, _) = self.fnarg(a[0], &[r.t.clone()], Some(&R::Bool))?; let mut y = e(format!("{}.{}({f})", r.r(), snake(name)), opt(r.t.clone())); y.tmp = r.tmp; return Ok(y); }
            ("to", 1) => { if let Some(R::Pair(p, q)) = want { let (l, v) = (self.coerce(r, p)?, self.expr(a[0], Some(q))); return Ok(e(format!("({}, {})", l.s, v.s), R::Pair(p.clone(), q.clone()))); } let v = self.expr0(a[0], None)?; let (l, v) = (self.keep(r)?, self.keep(v)?); return Ok(e(format!("({}, {})", l.s, v.s), R::Pair(Box::new(l.t), Box::new(v.t)))); }
            ("toString", 0) => { let mut q = Vec::new(); if let R::Str(_) = r.t { return Ok(r); } self.shown(r, &mut q)?; let mut y = render(&q); if matches!(y.t, R::Str(O::S)) { y.t = R::Str(O::S) } return Ok(y); }
            ("equals", 1) => { let v = self.expr0(a[0], None)?; return self.equal(r, v); }
            ("equals", 2) => { let ic = self.lit_true(a[1]); let v = self.expr0(a[0], None)?; if !ic { return self.equal(r, v); } let v = self.sref(v)?; return Ok(if let R::Opt(_) = r.t { e(format!("{}.is_some_and(|it| it.equals_ignore_case({v}))", r.r()), R::Bool) } else { e(format!("{}.equals_ignore_case({v})", r.r()), R::Bool) }); }
            ("orEmpty", 0) => { let q = self.p.pos(x); let k = match r.t.inner() { R::Str(_) => "S", R::List(..) | R::Set(..) => "L", _ => "?" }; self.oracle.insert(format!("{}:{}:{}\t{k}", self.p.files[q.file as usize].rsplit('/').next().unwrap_or(""), q.line, q.col)); return Ok(match r.t.clone() { R::Opt(i) => match &*i { R::Str(O::O) if r.place => { let y = self.coerce(r, &opt(R::Str(O::B)))?; e(format!("{}.or_empty()", y.r()), R::Str(O::B)) } R::Str(o @ (O::F | O::B | O::S)) => { let mut y = e(format!("{}.or_empty()", r.r()), R::Str(*o)); y.tmp = r.tmp; y } _ => { let r = if r.place && !r.t.copy() { e(format!("{}.clone()", r.r()), r.t) } else { r }; e(format!("{}.unwrap_or_default()", r.r()), *i) } }, _ => r }) }
            ("isNullOrEmpty" | "isNullOrBlank", 0) => { let m = if name == "isNullOrEmpty" { "is_empty" } else { "is_blank" }; let R::Opt(i) = &r.t else { return Ok(e(format!("{}.{m}()", r.r()), R::Bool)) }; let o = matches!(**i, R::Str(O::O) | R::List(..) | R::Set(..)) && r.place; return Ok(e(format!("{}{}.is_none_or(|it| it.{m}())", r.r(), if o { ".as_ref()" } else { "" }), R::Bool)); }
            ("javaClass", 0) | ("class", 0) => { if let R::Node(_) = r.t { let mut y = e(r.s, R::X("Class")); y.p = r.p; return Ok(y); } return Err("javaClass".into()); }
            _ => {}
        }
        let r = if let R::Opt(_) = r.t { if name == "contains" || name == "plus" { return Err(format!("{name}() on a nullable value")); } self.throws += 1; self.unwrap(r) } else { r };
        let rt = r.t.clone(); let s = r.r();
        let known = |g: &Self| Err::<E, String>(format!("{}.{name}{}", match &rt { R::Node(c) => c.to_string(), R::Str(_) => "String".into(), R::List(..) => "List".into(), R::Set(..) => "Set".into(), R::Map(..) => "Map".into(), R::Seq(_) => "Sequence".into(), R::Rule => "Rule".into(), t => g.rs(t, "") }, if a.is_empty() { "" } else { "()" }));
        match &rt {
            R::Rule => if name == "report" { self.host_call(name, args) } else if a.is_empty() { self.own_get(name) } else { known(self) },
            R::Class(c) => match name { "simpleName" => Ok(e(lit(c), R::Str(O::S))), "java" => Ok(r), _ => known(self) },
            R::X("Class") => match name { "simpleName" => Ok(e(format!("{s}.simple_name()"), R::Str(O::S))), _ => known(self) },
            R::Issue(_) => match name { "id" | "description" => { let mut y = e(format!("{s}.{name}"), R::Str(O::O)); y.place = true; Ok(y) } _ => known(self) },
            R::Config => match name { "valueOrDefault" if self.frames[0].ctor && a.len() == 2 => { let n = self.text_arg(a[0])?; let d = self.expr0(a[1], None)?; self.option_of(&n, d) } _ => known(self) },
            R::Pair(p, q) => { let (i, t) = match name { "first" | "key" | "component1" => (0, p), "second" | "value" | "component2" => (1, q), _ => return known(self) }; let mut y = e(format!("{s}.{i}"), (**t).clone()); y.place = true; Ok(y) }
            R::Proj(c) if self.is_struct(*c) => { let fs = self.struct_fields(*c)?; let Some((n, t)) = fs.into_iter().find(|f| f.0 == name).filter(|_| a.is_empty()) else { return known(self) }; let mut y = e(format!("{s}.{}", snake(&n)), t); y.place = true; Ok(y) }
            R::Proj(c) => { let c = *c; let p = self.p; let k = &p.classes[c as usize]; let Some(j) = k.ctor_params.iter().position(|q| p.sym(q.name) == name).filter(|_| a.is_empty()) else { return known(self) };
                let t = match self.enum_props.iter().find(|q| q.0 == c && q.1 == name) { Some(q) => q.2.clone(), None => { let fr = std::mem::take(&mut self.frames); let gc = self.gclass.replace(c); self.frames.push(Frame { fun: None, vars: Default::default(), this: false, ext: None, jump: Jump::Fun, ret: None, rets: vec![], ctor: false }); let (t, _) = self.probe(|g| { let mut t = R::Never; for x in k.entries.iter() { let a = x.args.get(j).ok_or("an enum entry's argument".to_string())?; let y = g.expr0(a.value, None)?; t = g.join(&t, &y.t, None)?; } Ok::<R, String>(t) }); self.frames = fr; self.gclass = gc; let t = t?; let t = match t { R::List(x, O::B) => list(*x), R::List(x, O::S) => R::Set(x, O::O), t => t.owned_text() }; self.enum_props.push((c, name.into(), t.clone())); t } };
                Ok(e(format!("{s}.{}()", snake(name)), t)) }
            R::Int => match (name, &a[..]) { ("coerceAtLeast" | "coerceAtMost", [v]) => { let v = self.expr(*v, Some(&R::Int)); Ok(e(format!("{s}.{}({})", if name == "coerceAtLeast" { "max" } else { "min" }, v.s), R::Int)) } _ => known(self) },
            R::Char => Ok(match (name, a.len()) { ("isUpperCase" | "isLowerCase" | "isLetter" | "isDigit" | "isLetterOrDigit" | "isWhitespace", 0) => e(format!("{s}.{}()", snake(name)), R::Bool), ("lowercase" | "uppercase", 0) => e(format!("{s}.{name}()"), R::Str(O::O)), ("lowercaseChar" | "uppercaseChar", 0) => e(format!("{s}.{}()", snake(name)), R::Char), _ => return known(self) }),
            R::Regex(_) => Ok(match (name, a.len()) {
                ("containsMatchIn" | "matches" | "find" | "matchEntire" | "findAll", 1) => { let v = self.text_arg(a[0])?; match name { "containsMatchIn" => e(format!("{s}.contains_match_in({v})"), R::Bool), "matches" => e(format!("{s}.matches({v})"), R::Bool), "find" => e(format!("{s}.find({v})"), opt(R::Match(O::O))), "findAll" => e(format!("{s}.find_all({v}).as_sequence()"), R::Seq(Box::new(R::Match(O::O)))), _ => return known(self) } }
                ("replace", 2) if !self.is_fn(a[1]) => { let (v, w) = (self.text_arg(a[0])?, self.text_arg(a[1])?); e(format!("{s}.replace({v}, {w})"), R::Str(O::O)) }
                _ => return known(self) }),
            R::Match(_) => Ok(match name { "value" => { let mut y = e(format!("{s}.value()"), R::Str(O::B)); y.tmp = !r.place; y } "range" => e(format!("{s}.range()"), R::X("IntRange")), _ => return known(self) }),
            R::X(h) => Ok(match (*h, name, a.len()) {
                ("FqName", "asString", 0) | ("Name", "asString" | "identifier", 0) => e(format!("{s}.as_string()"), R::Str(O::F)), ("FqName", "shortName", 0) => e(format!("{s}.short_name()"), R::X("Name")), ("FqName", "parent", 0) => e(format!("{s}.parent()"), R::X("FqName")), ("FqName", "isRoot", 0) => e(format!("{s}.is_root()"), R::Bool),
                ("ImportPath", "pathStr", 0) => e(format!("{s}.path_str()"), R::Str(O::O)), ("ImportPath", "fqName", 0) => e(format!("{s}.fq_name()"), R::X("FqName")), ("ImportPath", "isAllUnder", 0) => e(format!("{s}.is_all_under()"), R::Bool), ("ImportPath", "alias", 0) => e(format!("{s}.alias()"), opt(R::X("Name"))),
                ("TextRange", "startOffset" | "endOffset" | "length", 0) => e(format!("{s}.{}()", snake(name)), R::Int), ("TextRange", "isEmpty", 0) => e(format!("{s}.is_empty()"), R::Bool), ("TextRange", "contains", 1) => { let v = self.expr0(a[0], None)?; return self.contains(r, v); }
                ("IntRange", "first" | "last", 0) => e(format!("{s}.{name}()"), R::Int), ("IntRange", "isEmpty", 0) => e(format!("{s}.is_empty()"), R::Bool), ("IntRange", "contains", 1) => { let v = self.expr0(a[0], None)?; return self.contains(r, v); }
                ("IntRange", _, _) => { let l = e(format!("{s}.to_list()"), list(R::Int)); return self.member(x, l, name, args, targs, want); }
                _ => return known(self) }),
            R::Str(o) => {
                let like = |t: String| { let mut y = e(t, match o { O::F | O::S => R::Str(O::F), _ => R::Str(O::B) }); y.tmp = r.tmp || (*o == O::O && !r.place); y };
                if *o == O::M && (name == "append" || name == "appendLine") && a.len() <= 1 { let mut q = Vec::new(); if let Some(&v) = a.first() { let v = self.expr0(v, None)?; self.shown(v, &mut q)?; } if name == "appendLine" { q.push(Part::Lit("\n".into())) } let l = render(&q); let l = self.sref(l)?; return Ok(e(format!("{s}.push_str({l})"), R::Unit)); }
                // `ignoreCase`
                if a.len() == 2 && ["startsWith", "endsWith", "contains"].contains(&name) { let v = self.text_arg(a[0])?; if !matches!(self.p.expr(a[1]), Expr::Lit(Lit::Bool(_))) { return Err("ignoreCase that is not a literal".into()); } return Ok(e(format!("{s}.{}{}({v})", snake(name), if self.lit_true(a[1]) { "_ignore_case" } else { "" }), R::Bool)); }
                if a.len() == 1 && ["matches", "contains", "startsWith"].contains(&name) { let (t, _) = self.probe(|g| g.expr0(a[0], None)); if let R::Regex(_) = t?.t { let y = self.expr0(a[0], None)?; if name == "startsWith" { return known(self); } let v = self.sref(r)?; return Ok(e(format!("{}.{}({v})", y.r(), if name == "matches" { "matches" } else { "contains_match_in" }), R::Bool)); } }
                if name == "replace" && a.len() == 2 { let (t, _) = self.probe(|g| g.expr0(a[0], None)); if let R::Regex(_) = t?.t { let y = self.expr0(a[0], None)?; let w = self.text_arg(a[1])?; let v = self.sref(r)?; return Ok(e(format!("{}.replace({v}, {w})", y.r()), R::Str(O::O))); } }
                if name == "toRegex" && a.is_empty() { let v = self.sref(r)?; return Ok(e(format!("Regex::new({v})"), R::Regex(O::O))); }
                if name == "filter" && a.len() == 1 { let (f, _) = self.fnarg(a[0], &[R::Char], Some(&R::Bool))?; return Ok(e(format!("{s}.filter_chars({f})"), R::Str(O::O))); }
                if name == "ifEmpty" && a.len() == 1 { let r = if ident_(r.s.trim_start_matches('&')) { self.hold(r) } else { r }; let tm = !r.place && r.t == R::Str(O::O); let mut it = r.clone(); it.s = it.s.trim_start_matches('&').to_string(); it.place = true; let Expr::Lambda(f) = self.p.expr(a[0]) else { return known(self) }; let y = self.inline(*f, Default::default(), Some(&R::Str(O::B)))?; let b = y.s.trim_start_matches('{').trim_end_matches('}').trim().to_string(); if !b.starts_with('"') { return known(self); } let mut y = e(format!("{}.if_empty({b})", it.r()), R::Str(O::B)); y.tmp = tm; return Ok(y); }
                if name == "substringAfter" && a.len() == 2 { let (v, w) = (self.text_arg(a[0])?, self.text_arg(a[1])?); return Ok(e(format!("{s}.substring_after_or({v}, {w})"), R::Str(O::B))); }
                if name == "filterNot" && a.len() == 1 { let (f, _) = self.fnarg(a[0], &[R::Char], Some(&R::Bool))?; return Ok(e(format!("{s}.filter_not_chars({f})"), R::Str(O::O))); }
                if name == "trim" && !a.is_empty() && !a.iter().any(|&x| self.is_fn(x)) { let mut v = Vec::new(); for &x in &a { v.push(self.expr(x, Some(&R::Char)).s) } return Ok(like(format!("{s}.trim_chars(&[{}])", v.join(", ")))); }
                if name == "replaceFirstChar" && a.len() == 1 { let (_, u) = self.probe(|g| g.fnarg(a[0], &[R::Char], None)).0?; let (f, _) = if u == R::Char { let (f, u) = self.fnarg(a[0], &[R::Char], None)?; let (h, b) = f.split_once("| ").ok_or("replaceFirstChar")?; (format!("{h}| {b}.to_string()"), u) } else { self.fnarg(a[0], &[R::Char], Some(&R::Str(O::O)))? }; return Ok(e(format!("{s}.replace_first_char({f})"), R::Str(O::O))); }
                if name == "isAncestor" { return known(self); }
                if args.iter().all(|x| x.name.is_none()) && !a.iter().any(|&x| self.is_fn(x)) { if let Some((_, k, m, ret)) = STR.iter().find(|t| t.0 == name && t.1.len() == a.len()) {
                    let mut v = Vec::new(); for (c, &x) in k.chars().zip(&a) { v.push(if c == 's' { self.text_arg(x)? } else { self.expr(x, Some(&R::Int)).s }) }
                    let t = format!("{s}.{m}({})", v.join(", ")); return Ok(match *ret { "=" => like(t), "b" => e(t, R::Bool), "i" => e(t, R::Int), "S" => e(t, R::Str(O::O)), "L" => e(t, list(R::Str(O::O))), "Q" => e(format!("{t}.as_sequence()"), R::Seq(Box::new(R::Str(O::O)))), "?i" => e(t, opt(R::Int)), "c" => e(t, R::Char), "?c" => e(t, opt(R::Char)), _ => e(t, list(R::Char)) });
                } }
                if ["any", "all", "none", "count", "map", "mapNotNull", "indexOfFirst", "find", "firstOrNull", "first", "last", "lastOrNull", "toSet", "filterIndexed", "single", "singleOrNull", "forEach"].contains(&name) { let l = e(format!("{s}.chars_list()"), list(R::Char)); return self.member(x, l, name, args, targs, want); }
                known(self)
            }
            R::Node(c) => { let c = c.clone(); self.psi_member(x, r, &c, name, args, targs) }
            R::List(..) | R::Set(..) | R::Map(..) | R::Seq(_) => self.coll_member(x, r, name, args, targs, want),
            _ => known(self),
        }
    }
    /// A value a pair or a collection keeps.
    fn keep(&mut self, y: E) -> Res<E> { let t = if y.t.has_borrow() || (y.place && !y.t.copy()) { y.t.owned() } else { y.t.clone() }; if t == R::Null { return Err("a null of unknown type".into()); } self.coerce(y, &t) }

    fn psi_member(&mut self, x: ExprId, r: E, c: &str, name: &str, args: &[Arg], targs: &[Ty]) -> Res<E> {
        let s = r.r(); let a: Vec<ExprId> = args.iter().map(|a| a.value).collect();
        if a.is_empty() {
            let look = |g: &Self, n: &str| g.tb.members.get(&(c.to_string(), n.to_string())).or_else(|| g.tb.members.get(&("PsiElement".to_string(), n.to_string()))).cloned();
            let mut n = look(self, name);
            if n.is_none() { if let Some(b) = name.strip_prefix("get") { let mut q = b.chars(); let d: String = q.next().map(|c| c.to_lowercase().to_string()).unwrap_or_default() + q.as_str(); n = look(self, &d) } }
            if n.is_none() { let mut q = name.chars(); let d: String = "get".to_string() + &q.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default() + q.as_str(); n = look(self, &d) }
            if let Some((m, t)) = n { let t = parse(&t); return Ok(if name == "parents" || name == "parentsWithSelf" { let R::List(t, _) = t else { unreachable!() }; e(format!("{s}.{m}().as_sequence()"), R::Seq(t)) } else { e(format!("{s}.{m}()"), t) }); }
            if name == "isOverride" { return Ok(e(format!("{s}.has_modifier(KtTokens::OVERRIDE_KEYWORD)"), R::Bool)); }
            if (c, name) == ("KtNullableType", "typeArgumentsAsTypes") { return Ok(e(format!("{s}.type_arguments_as_types()"), list(node("KtTypeReference")))); }
            if (c, name) == ("KtDeclaration", "name") { return Ok(e(format!("{s}.declared_name()"), opt(R::Str(O::F)))); }
            if (c, name) == ("KtFileAnnotationList", "annotationEntries") { return Ok(e(format!("{s}.annotation_entries()"), list(node("KtAnnotationEntry")))); }
            if name == "modifiedText" { return Ok(e(format!("{s}.modified_text()"), opt(R::Str(O::F)))); }
        }
        let g = |g: &mut Self| g.psi_arg(targs, x);
        Ok(match (name, a.len()) {
            ("getStrictParentOfType" | "getNonStrictParentOfType", 0) => { let k = g(self)?; e(format!("{s}.{}::<{k}>()", snake(name)), opt(node(&k))) }
            ("getParentOfType", 1) => { let k = g(self)?; let v = self.expr(a[0], Some(&R::Bool)); e(format!("{s}.get_parent_of_type::<{k}>({})", v.s), opt(node(&k))) }
            ("collectDescendantsOfType", 0) => { let k = g(self)?; e(format!("{s}.collect_descendants_of_type::<{k}>()"), list(node(&k))) }
            ("collectDescendantsOfType" | "findDescendantOfType" | "anyDescendantOfType", 0 | 1) => { let k = g(self)?; let f = if a.is_empty() { "|_| true".into() } else { self.fnarg(a[0], &[node(&k)], Some(&R::Bool))?.0 }; let (m, t) = match name { "collectDescendantsOfType" => ("collect_descendants_where", list(node(&k))), "findDescendantOfType" => ("find_descendant_of_type", opt(node(&k))), _ => ("any_descendant_of_type", R::Bool) }; e(format!("{s}.{m}::<{k}>({f})"), t) }
            ("getChildrenOfType", 0) => { let k = g(self)?; e(format!("{s}.get_children_of_type::<{k}>()"), list(node(&k))) }
            ("getChildOfType", 0) => { let k = g(self)?; e(format!("{s}.get_children_of_type::<{k}>().first_or_null()"), opt(node(&k))) }
            ("hasModifier", 1) => { let v = self.expr(a[0], Some(&R::X("KtToken"))); e(format!("{s}.has_modifier({})", v.s), R::Bool) }
            ("isAncestor", 1 | 2) => { let v = self.expr0(a[0], None)?; let v = self.unwrap(v); let st = if a.len() == 2 { self.expr(a[1], Some(&R::Bool)).s } else { "false".into() }; e(format!("{s}.is_ancestor({}, {st})", v.s), R::Bool) }
            ("findElementAt", 1) if c == "KtFile" => { let v = self.expr(a[0], Some(&R::Int)); e(format!("{s}.find_element_at({})", v.s), opt(node("PsiElement"))) }
            ("textContains", 1) => { let v = self.text_arg(a[0])?; e(format!("{s}.text().contains({v})"), R::Bool) }
            ("textMatches", 1) => { let v = self.text_arg(a[0])?; e(format!("{s}.text() == {v}"), R::Bool).prec(4) }
            _ => return Err(format!("{c}.{name}{}", if a.is_empty() { "" } else { "()" })),
        })
    }

    fn coll_member(&mut self, x: ExprId, r: E, name: &str, args: &[Arg], targs: &[Ty], want: Option<&R>) -> Res<E> {
        let s = r.r(); let a: Vec<ExprId> = args.iter().map(|a| a.value).collect(); let rt = r.t.clone(); let seq = matches!(rt, R::Seq(_)); let map = matches!(rt, R::Map(..)); let t = rt.elem();
        let kind = if seq { "Sequence" } else if map { "Map" } else if let R::Set(..) = rt { "Set" } else { "List" };
        let no = || Err::<E, String>(format!("{kind}.{name}{}", if a.is_empty() { "" } else { "()" }));
        let f = a.first().is_some_and(|&x| self.is_fn(x)); let one = a.len() == 1;
        let pred = |g: &mut Self| g.fnarg(a[0], std::slice::from_ref(&t), Some(&R::Bool)).map(|x| x.0);
        let same = |s: String| e(s, if seq { rt.clone() } else { list(t.clone()) });
        let ot = opt(t.clone());
        if map { match (name, a.len()) {
            ("get", 1) => { let R::Map(k, v, _) = &rt else { unreachable!() }; let k = self.key(a[0], k)?; return Ok(e(format!("{s}.value_of({k})"), opt((**v).clone()))); }
            ("getValue", 1) => { let R::Map(k, v, _) = &rt else { unreachable!() }; let k = self.key(a[0], k)?; return Ok(e(format!("{s}.get_value({k})"), (**v).clone())); }
            ("containsKey" | "contains", 1) => { let R::Map(k, ..) = &rt else { unreachable!() }; let k = self.key(a[0], k)?; return Ok(e(format!("{s}.contains_key({k})"), R::Bool)); }
            ("keys", 0) => { let R::Map(k, ..) = &rt else { unreachable!() }; return Ok(e(format!("{s}.keys()"), R::Set(k.clone(), O::O))); }
            ("values", 0) => { let R::Map(_, v, _) = &rt else { unreachable!() }; return Ok(e(format!("{s}.values()"), list((**v).clone()))); }
            ("entries" | "toList", 0) => return Ok(e(format!("{s}.to_vec()"), list(t))),
            ("filter", 1) => { let ps = [t.clone()]; let (g, _) = self.fnarg(a[0], &ps, Some(&R::Bool))?; return Ok(e(format!("map_of({s}.filter({g}))"), rt.owned())); }
            ("put" | "set", 2) => { let R::Map(k, v, _) = rt.clone() else { unreachable!() }; let (k, w) = (self.expr(a[0], Some(&k)), self.expr(a[1], Some(&v))); return Ok(e(format!("{s}.put({}, {})", k.s, w.s), opt(*v))); }
            ("clear", 0) => return Ok(e(format!("{s}.clear()"), R::Unit)),
            ("isEmpty" | "isNotEmpty" | "size" | "any" | "all" | "none" | "count" | "map" | "mapNotNull" | "flatMap", _) => {}
            _ => return no(),
        } }
        Ok(match (name, a.len()) {
            ("isEmpty", 0) if !seq => e(format!("{s}.is_empty()"), R::Bool), ("isNotEmpty", 0) if !seq => e(format!("{s}.is_not_empty()"), R::Bool), ("size", 0) if !seq => e(format!("{s}.size()"), R::Int), ("count", 0) => e(format!("{s}.size()"), R::Int),
            ("any", 0) => if seq { e(format!("{s}.any(|_| true)"), R::Bool) } else { e(format!("{s}.is_not_empty()"), R::Bool) }, ("none", 0) => if seq { e(format!("{s}.none(|_| true)"), R::Bool) } else { e(format!("{s}.is_empty()"), R::Bool) },
            ("lastIndex", 0) => e(format!("{s}.size() - 1"), R::Int).prec(5), ("indices", 0) => e(format!("until(0, {s}.size())"), R::X("IntRange")),
            ("any" | "all" | "none", 1) => { let g = pred(self)?; e(format!("{s}.{name}({g})"), R::Bool) }
            ("count" | "indexOfFirst", 1) if f => { let g = pred(self)?; e(format!("{s}.{}({g})", snake(name)), R::Int) }
            ("filter", 1) => { let g = pred(self)?; same(format!("{s}.filter({g})")) } ("filterNot", 1) => { let g = pred(self)?; same(format!("{s}.filter_not({g})")) } ("takeWhile", 1) if seq => { let g = pred(self)?; same(format!("{s}.take_while({g})")) }
            ("find" | "firstOrNull", 1) if f => { let g = pred(self)?; e(format!("{s}.find({g})"), ot) } ("findLast" | "lastOrNull", 1) if f && !seq => { let g = pred(self)?; e(format!("{s}.find_last({g})"), ot) } ("singleOrNull", 1) if f && !seq => { let g = pred(self)?; e(format!("{s}.find_single({g})"), ot) } ("first", 1) if f && !seq => { let g = pred(self)?; e(format!("{s}.first_where({g})"), t) }
            ("firstOrNull", 0) => e(format!("{s}.first_or_null()"), ot), ("lastOrNull", 0) => e(format!("{s}.last_or_null()"), ot), ("first", 0) => e(format!("{s}.first_or_throw()"), t), ("last", 0) if !seq => e(format!("{s}.last_or_throw()"), t), ("single", 0) if !seq => e(format!("{s}.single()"), t), ("singleOrNull", 0) if !seq => e(format!("{s}.single_or_null()"), ot),
            ("get", 1) if !seq => { let i = self.expr(a[0], Some(&R::Int)); e(format!("{s}.at({})", i.s), t) } ("getOrNull" | "elementAtOrNull", 1) if !seq => { let i = self.expr(a[0], Some(&R::Int)); e(format!("{s}.get_or_null({})", i.s), ot) }
            ("contains", 1) => { let v = self.expr0(a[0], None)?; return self.contains(r, v); }
            ("indexOf", 1) if !seq => { let v = self.key(a[0], &t)?; e(format!("{s}.index_of({v})"), R::Int) }
            ("map", 1) => { let (g, u) = self.fnarg(a[0], &[t], None)?; if u == R::Unit { return no(); } let u = if u == R::Null { return no() } else { u }; e(format!("{s}.map({g})"), if seq { R::Seq(Box::new(u)) } else { list(u) }) }
            ("mapNotNull" | "firstNotNullOfOrNull", 1) => { let (_, u) = self.probe(|q| q.fnarg(a[0], &[t.clone()], None)).0?; let u = opt(u); let (g, _) = self.fnarg(a[0], &[t], Some(&u))?; if name == "mapNotNull" { let u = u.inner().clone(); e(format!("{s}.map_not_null({g})"), if seq { R::Seq(Box::new(u)) } else { list(u) }) } else { e(format!("{s}.first_not_null_of_or_null({g})"), u) } }
            ("flatMap", 1) if !seq => { let (_, u) = self.probe(|q| q.fnarg(a[0], &[t.clone()], None)).0?; let R::List(u, _) = u else { return no() }; let u = list(*u); let (g, _) = self.fnarg(a[0], &[t], Some(&u))?; e(format!("{s}.flat_map({g})"), u) }
            ("maxOfOrNull", 1) => { let (g, _) = self.fnarg(a[0], &[t], Some(&R::Int))?; e(format!("{s}.max_of_or_null({g})"), opt(R::Int)) } ("sumOf" | "sumBy", 1) if !seq => { let (g, _) = self.fnarg(a[0], &[t], Some(&R::Int))?; e(format!("{s}.sum_of({g})"), R::Int) }
            ("associate", 1) => { let (g, u) = self.fnarg(a[0], &[t], None)?; let R::Pair(k, v) = u else { return no() }; e(format!("{s}.associate({g})"), R::Map(k, v, O::O)) }
            ("toMap", 0) if !seq => { let R::Pair(k, v) = t else { return no() }; e(format!("map_of({})", if r.place { format!("{s}.to_list()") } else { s }), R::Map(k, v, O::O)) }
            ("filterIsInstance", 0) => { let k = self.psi_arg(targs, x)?; if !matches!(t, R::Node(_)) { return no(); } e(format!("{s}.filter_is_instance::<{k}>()"), if seq { R::Seq(node(&k).into()) } else { list(node(&k)) }) }
            ("filterIsInstance", 1) => { let Expr::Get { recv: Recv::Expr(y), .. } = self.p.expr(a[0]) else { return no() }; let Expr::CallableRef(RefTarget::Class(ClassRef::Psi(k))) = self.p.expr(*y) else { return no() }; let k = k.name(); e(format!("{s}.filter_is_instance::<{k}>()"), if seq { R::Seq(node(k).into()) } else { list(node(k)) }) }
            ("filterNotNull", 0) if !seq => { let R::Opt(u) = t else { return Ok(r) }; e(format!("{s}.filter_not_null()"), list(*u)) } ("filterNotNull", 0) => { let R::Opt(u) = t else { return Ok(r) }; e(format!("{s}.map_not_null(|it| it)"), R::Seq(u)) }
            ("flatten", 0) if !seq => match t { R::List(u, _) => e(format!("{s}.flatten()"), list(*u)), R::Set(u, _) => e(format!("{s}.map(|it| it.to_list()).flatten()"), list(*u)), _ => return no() },
            ("withIndex", 0) if !seq => e(format!("{s}.with_index()"), list(R::Pair(Box::new(R::Int), Box::new(t)))),
            ("take" | "drop" | "dropLast", 1) if !(seq && name == "dropLast") => { let i = self.expr(a[0], Some(&R::Int)); same(format!("{s}.{}({})", snake(name), i.s)) }
            ("reversed" | "asReversed", 0) if !seq => same(format!("{s}.reversed()")), ("sorted", 0) if !seq && matches!(t, R::Str(_) | R::Int) => same(format!("{s}.sorted()")), ("distinct", 0) if !seq => same(format!("{s}.distinct()")),
            ("toList" | "toMutableList", 0) => e(format!("{s}.to_list()"), list(t)), ("toSet" | "toMutableSet" | "toHashSet", 0) => e(format!("{s}.to_set()"), R::Set(Box::new(t), O::O)), ("asSequence", 0) => if seq { r } else { e(format!("{s}.as_sequence()"), R::Seq(Box::new(t))) }, ("asIterable" | "asList", 0) if !seq => r,
            ("plus", 1) if !seq => {
                let v = self.expr0(a[0], None)?; let set = matches!(rt, R::Set(..) | R::List(_, O::S));
                let y = if matches!(v.t, R::List(..) | R::Set(..)) { let j = self.join(&t, &v.t.elem(), None)?; let v = self.coerce(v, &R::List(Box::new(j.clone()), O::B)).or_else(|_| Err::<E, String>("plus of two types".into()))?; let l = self.coerce(r, &list(j.clone())); let l = l?; e(format!("{}.plus({})", l.r(), v.s), list(j)) } else { let j = self.join(&t, &v.t, None)?; let v = self.coerce(v, &j)?; let l = self.coerce(r, &R::List(Box::new(j.clone()), O::B)).map(|l| l.s.trim_start_matches('&').to_string()); e(format!("{}.plus_element({})", l?, v.s), list(j)) };
                if set { let R::List(j, _) = y.t.clone() else { unreachable!() }; e(format!("{}.to_set()", y.r()), R::Set(j, O::O)) } else { y }
            }
            ("minus", 1) if !seq => { let v = self.expr0(a[0], None)?; if !matches!(v.t, R::List(..) | R::Set(..)) || !matches!(t, R::Str(_)) { return no(); } let same_ = v.t.elem() == t; if !same_ && !matches!((&t, v.t.elem()), (R::Str(_), R::Str(_))) { return no(); } let v = self.hold(v); let k = self.sref(e("it", t.clone()))?; e(format!("{s}.filter(|it| !{}.has({k})){}", v.r().trim_start_matches('&'), if matches!(rt, R::Set(..)) { ".to_set()" } else { "" }), rt.owned_text()) }
            ("joinToString", _) => {
                let ps = ["separator", "prefix", "postfix", "limit", "truncated", "transform"]; let mut v: [Option<ExprId>; 6] = [None; 6];
                for (i, q) in args.iter().enumerate() { let k = match q.name { Some(n) => ps.iter().position(|p| *p == self.p.sym(n)).ok_or("joinToString")?, None if self.is_fn(q.value) => 5, None => i }; v[k] = Some(q.value) }
                if v[3].is_some() || v[4].is_some() { return Err("joinToString with a limit".into()); }
                let sep = match v[0] { Some(q) => self.text_arg(q)?, None => "\", \"".into() }; let mut src = s.clone();
                if let Some(q) = v[5] { let (g, u) = self.fnarg(q, &[t.clone()], None)?; if !matches!(u, R::Str(_) | R::Int) { return no(); } src = format!("{s}.map({g})") } else if !matches!(t, R::Str(_) | R::Int | R::Char) { return no(); }
                let y = e(format!("{src}.join_to_string({sep})"), R::Str(O::O)); if v[1].is_none() && v[2].is_none() { return Ok(y); }
                let mut q = Vec::new(); if let Some(z) = v[1] { let z = self.expr0(z, None)?; self.shown(z, &mut q)? } self.shown(y, &mut q)?; if let Some(z) = v[2] { let z = self.expr0(z, None)?; self.shown(z, &mut q)? } render(&q)
            }
            ("add" | "remove", 1) if !seq => { if name == "remove" && !matches!(rt, R::Set(..)) { return no(); } let v = self.expr(a[0], Some(&t)); e(format!("{s}.{name}({})", v.s), R::Bool) }
            ("addAll", 1) if !seq => { let v = self.expr0(a[0], None)?; let v = if let R::Seq(u) = &v.t { e(format!("{}.to_list()", v.r()), list((**u).clone())) } else { v }; let v = self.coerce(v, &list(t))?; e(format!("{s}.add_all({})", v.s), R::Bool) }
            ("clear", 0) if !seq => e(format!("{s}.clear()"), R::Unit), ("removeAt", 1) if !seq => { let v = self.expr(a[0], Some(&R::Int)); e(format!("{s}.remove_at({})", v.s), t) } ("removeLast", 0) if !seq => e(format!("{s}.remove_last()"), t), ("removeLastOrNull", 0) if !seq => e(format!("{s}.remove_last_or_null()"), ot),
            ("ifEmpty", 1) => { let _ = want; return no() }
            ("union", 1) if matches!(rt, R::Set(..)) => { let v = self.expr(a[0], Some(&R::List(Box::new(t.clone()), O::B))); e(format!("{s}.union({})", v.s), R::Set(Box::new(t), O::O)) }
            _ => return no(),
        })
    }
    /// A value looked up: strings by reference.
    fn key(&mut self, x: ExprId, k: &R) -> Res<String> { let v = self.expr0(x, None)?; if matches!((k, v.t.inner()), (R::Str(_), R::Str(_))) { if let R::Opt(_) = v.t { return Err("a nullable key".into()); } self.sref(v) } else { Ok(self.coerce(v, k)?.s) } }
}
fn arg_(v: ExprId) -> Arg { Arg { name: None, value: v, spread: false } }
fn ident_(s: &str) -> bool { s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') }
fn replace_word(t: &str, w: &str, by: &str) -> String { let mut o = String::new(); let mut i = 0; let id = |c: char| c.is_alphanumeric() || c == '_'; while let Some(k) = t[i..].find(w) { let a = i + k; let b = a + w.len(); o.push_str(&t[i..a]); if !t[..a].chars().next_back().is_some_and(id) && !t[b..].chars().next().is_some_and(id) { o.push_str(by) } else { o.push_str(w) } i = b; } o.push_str(&t[i..]); o }
