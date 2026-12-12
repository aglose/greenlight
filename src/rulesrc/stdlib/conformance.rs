//! The conformance harness (tests only).
//!
//! `tests/rulesrc/conformance/stdlib/<group>.kt` is a Kotlin program whose cases are lines
//!
//! ```text
//!     t("startsWith.1") { "abc".startsWith("ab") }
//!     u("orEmpty.null") { (null as String?).orEmpty() }
//! ```
//!
//! `tools/rulesrc/stdlib-conformance.sh` runs each program once with the real Kotlin runtime
//! (`kotlinc`, `java -jar`) and commits its output as `<group>.out`, one `id: rendering` line per
//! `t` case (`!SimpleExceptionName` when it throws). This module parses the same `.kt` lines,
//! evaluates each expression through the builtin table with a minimal fake `Host`, renders the
//! value the way the Kotlin program does, and compares. A `u` case is not run by Kotlin: it
//! asserts that the row refuses (a stop, not a guess) where the JVM answer depends on static
//! types.
//!
//! Every `Verified` stdlib row must be reached by at least one case, or the coverage test fails.

use super::is_builtin_subclass;
use super::util::*;
use crate::rulesrc::allow::{Args, BuiltinClass, Host, MemberKind, Owner, Row, RowId, RowStatus, Source, Table};
use crate::rulesrc::ir::{ClassRef, Pos, Ty};
use crate::rulesrc::psi::{FileCx, PsiId, VisitMethod};
use crate::rulesrc::spec::{ApiGen, Budgets, Stop, StopKind, BUDGETS};
use crate::rulesrc::value::{Closure, Frame, FunVal, KStr, Res, Unwind, Value};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

// ---- syntax ---------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Id(String),
    Int(i64, bool),
    Dbl(f64),
    Str(Vec<u16>),
    Chr(u16),
    Sym(&'static str),
}

const SYMS: &[&str] = &["?.", "?:", "!!", "::", "->", "..", "==", "!=", "<=", ">=", "&&", "||", "+", "-", "*", "/", "%", "!", "=", "<", ">", "(", ")", "{", "}", "[", "]", ",", ".", ";", ":", "?"];

fn lex(src: &str) -> Vec<Tok> {
    let cs: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() {
            let st = i;
            while i < cs.len() && cs[i].is_ascii_digit() {
                i += 1;
            }
            if i + 1 < cs.len() && cs[i] == '.' && cs[i + 1].is_ascii_digit() {
                i += 1;
                while i < cs.len() && cs[i].is_ascii_digit() {
                    i += 1;
                }
                out.push(Tok::Dbl(cs[st..i].iter().collect::<String>().parse().unwrap()));
            } else {
                let n: i64 = cs[st..i].iter().collect::<String>().parse().unwrap();
                if i < cs.len() && cs[i] == 'L' {
                    i += 1;
                    out.push(Tok::Int(n, true));
                } else {
                    out.push(Tok::Int(n, false));
                }
            }
        } else if c.is_alphabetic() || c == '_' {
            let st = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            out.push(Tok::Id(cs[st..i].iter().collect()));
        } else if c == '"' {
            i += 1;
            let mut u: Vec<u16> = Vec::new();
            while cs[i] != '"' {
                if cs[i] == '\\' {
                    i += 1;
                    match cs[i] {
                        'n' => u.push(10),
                        't' => u.push(9),
                        'r' => u.push(13),
                        '\\' => u.push(92),
                        '"' => u.push(34),
                        '$' => u.push(36),
                        '\'' => u.push(39),
                        'u' => {
                            let h: String = cs[i + 1..i + 5].iter().collect();
                            u.push(u16::from_str_radix(&h, 16).unwrap());
                            i += 4;
                        }
                        o => panic!("escape \\{o}"),
                    }
                    i += 1;
                } else {
                    let mut b = [0u16; 2];
                    u.extend_from_slice(cs[i].encode_utf16(&mut b));
                    i += 1;
                }
            }
            i += 1;
            out.push(Tok::Str(u));
        } else if c == '\'' {
            i += 1;
            let u: u16 = if cs[i] == '\\' {
                i += 1;
                let r = match cs[i] {
                    'n' => 10,
                    't' => 9,
                    'r' => 13,
                    '\\' => 92,
                    '\'' => 39,
                    '"' => 34,
                    'u' => {
                        let h: String = cs[i + 1..i + 5].iter().collect();
                        i += 4;
                        u16::from_str_radix(&h, 16).unwrap()
                    }
                    o => panic!("escape \\{o}"),
                };
                i += 1;
                r
            } else {
                let mut b = [0u16; 2];
                let n = cs[i].encode_utf16(&mut b).len();
                assert_eq!(n, 1, "a Char literal is one unit");
                i += 1;
                b[0]
            };
            assert_eq!(cs[i], '\'');
            i += 1;
            out.push(Tok::Chr(u));
        } else {
            let rest: String = cs[i..(i + 2).min(cs.len())].iter().collect();
            let s = SYMS.iter().find(|s| rest.starts_with(**s)).unwrap_or_else(|| panic!("lex: {c:?} in {src}"));
            i += s.chars().count();
            out.push(Tok::Sym(s));
        }
    }
    out
}

#[derive(Debug)]
enum Param {
    Name(String),
    Destructure(Vec<String>),
}

#[derive(Debug)]
struct Lam {
    params: Option<Vec<Param>>,
    body: Vec<Stmt>,
}

#[derive(Debug)]
enum Stmt {
    Val(String, E),
    Expr(E),
}

#[derive(Debug)]
struct Arg {
    name: Option<String>,
    e: E,
}

#[derive(Debug)]
enum E {
    Lit(Value),
    Var(String),
    This,
    Call { recv: Option<Box<E>>, name: String, args: Vec<Arg>, lambda: Option<Rc<Lam>>, safe: bool, targs: Vec<String> },
    Prop { recv: Box<E>, name: String, safe: bool },
    Bin(&'static str, Box<E>, Box<E>),
    In(bool, Box<E>, Box<E>),
    Not(Box<E>),
    Neg(Box<E>),
    Elvis(Box<E>, Box<E>),
    NotNull(Box<E>),
    Index(Box<E>, Box<E>),
    Lambda(Rc<Lam>),
    Ref(Option<String>, String),
    If(Box<E>, Box<E>, Box<E>),
    Cast(Box<E>, String),
}

struct P {
    t: Vec<Tok>,
    i: usize,
}

impl P {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }

    fn at(&self, k: usize) -> Option<&Tok> {
        self.t.get(self.i + k)
    }

    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if *x == s)
    }

    fn is_id(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Id(x)) if x == s)
    }

    fn eat_sym(&mut self, s: &str) -> bool {
        if self.is_sym(s) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, s: &str) {
        assert!(self.eat_sym(s), "expected `{s}` at {:?}", &self.t[self.i.min(self.t.len())..]);
    }

    fn ident(&mut self) -> String {
        match self.t.get(self.i) {
            Some(Tok::Id(x)) => {
                self.i += 1;
                x.clone()
            }
            o => panic!("expected an identifier, found {o:?}"),
        }
    }

    fn stmts(&mut self, end: &str) -> Vec<Stmt> {
        let mut out = Vec::new();
        loop {
            while self.eat_sym(";") {}
            if self.peek().is_none() || self.is_sym(end) {
                break;
            }
            if self.is_id("val") {
                self.i += 1;
                let n = self.ident();
                self.expect("=");
                out.push(Stmt::Val(n, self.expr()));
            } else {
                out.push(Stmt::Expr(self.expr()));
            }
        }
        out
    }

    fn expr(&mut self) -> E {
        self.disj()
    }

    fn disj(&mut self) -> E {
        let mut l = self.conj();
        while self.eat_sym("||") {
            l = E::Bin("||", Box::new(l), Box::new(self.conj()));
        }
        l
    }

    fn conj(&mut self) -> E {
        let mut l = self.equality();
        while self.eat_sym("&&") {
            l = E::Bin("&&", Box::new(l), Box::new(self.equality()));
        }
        l
    }

    fn equality(&mut self) -> E {
        let mut l = self.comparison();
        loop {
            if self.eat_sym("==") {
                l = E::Bin("==", Box::new(l), Box::new(self.comparison()));
            } else if self.eat_sym("!=") {
                l = E::Bin("!=", Box::new(l), Box::new(self.comparison()));
            } else {
                return l;
            }
        }
    }

    fn comparison(&mut self) -> E {
        let mut l = self.named_checks();
        loop {
            let op = ["<=", ">=", "<", ">"].into_iter().find(|s| self.is_sym(s));
            match op {
                Some(op) => {
                    self.i += 1;
                    l = E::Bin(op, Box::new(l), Box::new(self.named_checks()));
                }
                None => return l,
            }
        }
    }

    fn named_checks(&mut self) -> E {
        let mut l = self.elvis();
        loop {
            if self.is_id("in") {
                self.i += 1;
                l = E::In(true, Box::new(l), Box::new(self.elvis()));
            } else if self.is_sym("!") && matches!(self.at(1), Some(Tok::Id(x)) if x == "in") {
                self.i += 2;
                l = E::In(false, Box::new(l), Box::new(self.elvis()));
            } else if self.is_id("as") {
                self.i += 1;
                let ty = self.ident();
                if self.eat_sym("<") {
                    while !self.eat_sym(">") {
                        self.i += 1;
                    }
                }
                self.eat_sym("?");
                l = E::Cast(Box::new(l), ty);
            } else {
                return l;
            }
        }
    }

    fn elvis(&mut self) -> E {
        let mut l = self.infix();
        while self.eat_sym("?:") {
            l = E::Elvis(Box::new(l), Box::new(self.infix()));
        }
        l
    }

    fn infix(&mut self) -> E {
        let mut l = self.range();
        loop {
            match self.peek() {
                Some(Tok::Id(x)) if !["in", "is", "as", "else", "val"].contains(&x.as_str()) => {
                    let name = x.clone();
                    self.i += 1;
                    let r = self.range();
                    l = E::Call { recv: Some(Box::new(l)), name, args: vec![Arg { name: None, e: r }], lambda: None, safe: false, targs: vec![] };
                }
                _ => return l,
            }
        }
    }

    fn range(&mut self) -> E {
        let l = self.additive();
        if self.eat_sym("..") {
            let r = self.additive();
            return E::Call { recv: Some(Box::new(l)), name: "rangeTo".into(), args: vec![Arg { name: None, e: r }], lambda: None, safe: false, targs: vec![] };
        }
        l
    }

    fn additive(&mut self) -> E {
        let mut l = self.multiplicative();
        loop {
            if self.eat_sym("+") {
                l = E::Bin("+", Box::new(l), Box::new(self.multiplicative()));
            } else if self.eat_sym("-") {
                l = E::Bin("-", Box::new(l), Box::new(self.multiplicative()));
            } else {
                return l;
            }
        }
    }

    fn multiplicative(&mut self) -> E {
        let mut l = self.prefix();
        loop {
            let op = ["*", "/", "%"].into_iter().find(|s| self.is_sym(s));
            match op {
                Some(op) => {
                    self.i += 1;
                    l = E::Bin(op, Box::new(l), Box::new(self.prefix()));
                }
                None => return l,
            }
        }
    }

    fn prefix(&mut self) -> E {
        if self.eat_sym("!") {
            return E::Not(Box::new(self.prefix()));
        }
        if self.eat_sym("-") {
            return E::Neg(Box::new(self.prefix()));
        }
        self.postfix()
    }

    fn type_args(&mut self) -> Vec<String> {
        // `<A, B>` directly followed by `(`
        let save = self.i;
        if self.eat_sym("<") {
            let mut names = Vec::new();
            loop {
                match self.peek() {
                    Some(Tok::Id(x)) => {
                        names.push(x.clone());
                        self.i += 1;
                        // nested arguments (`List<Int>`) are skipped: only the outer name matters
                        if self.eat_sym("<") {
                            let mut depth = 1;
                            while depth > 0 && self.peek().is_some() {
                                if self.is_sym("<") {
                                    depth += 1;
                                } else if self.is_sym(">") {
                                    depth -= 1;
                                }
                                self.i += 1;
                            }
                        }
                        self.eat_sym("?");
                    }
                    _ => break,
                }
                if !self.eat_sym(",") {
                    break;
                }
            }
            if self.eat_sym(">") && (self.is_sym("(") || self.is_sym("{")) {
                return names;
            }
        }
        self.i = save;
        vec![]
    }

    fn call_args(&mut self) -> Vec<Arg> {
        let mut out = Vec::new();
        self.expect("(");
        while !self.is_sym(")") {
            let named = matches!((self.at(0), self.at(1)), (Some(Tok::Id(_)), Some(Tok::Sym("="))));
            let name = if named {
                let n = self.ident();
                self.expect("=");
                Some(n)
            } else {
                None
            };
            out.push(Arg { name, e: self.expr() });
            if !self.eat_sym(",") {
                break;
            }
        }
        self.expect(")");
        out
    }

    fn trailing_lambda(&mut self) -> Option<Rc<Lam>> {
        if self.is_sym("{") {
            Some(self.lambda())
        } else {
            None
        }
    }

    fn lambda(&mut self) -> Rc<Lam> {
        self.expect("{");
        // parameters?
        let save = self.i;
        let mut params: Vec<Param> = Vec::new();
        let mut ok = false;
        loop {
            if self.eat_sym("(") {
                let mut ns = Vec::new();
                loop {
                    if !matches!(self.peek(), Some(Tok::Id(_))) {
                        break;
                    }
                    ns.push(self.ident());
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                if !self.eat_sym(")") {
                    break;
                }
                params.push(Param::Destructure(ns));
            } else if let Some(Tok::Id(x)) = self.peek() {
                let x = x.clone();
                self.i += 1;
                params.push(Param::Name(x));
            } else {
                break;
            }
            if self.eat_sym("->") {
                ok = true;
                break;
            }
            if !self.eat_sym(",") {
                break;
            }
        }
        if !ok {
            self.i = save;
            params.clear();
        }
        let body = self.stmts("}");
        self.expect("}");
        Rc::new(Lam { params: if ok { Some(params) } else { None }, body })
    }

    fn postfix(&mut self) -> E {
        let mut e = self.primary();
        loop {
            if self.is_sym(".") || self.is_sym("?.") {
                let safe = self.is_sym("?.");
                self.i += 1;
                let name = self.ident();
                let targs = self.type_args();
                if self.is_sym("(") {
                    let args = self.call_args();
                    let lambda = self.trailing_lambda();
                    e = E::Call { recv: Some(Box::new(e)), name, args, lambda, safe, targs };
                } else if self.is_sym("{") {
                    let lambda = self.trailing_lambda();
                    e = E::Call { recv: Some(Box::new(e)), name, args: vec![], lambda, safe, targs };
                } else {
                    e = E::Prop { recv: Box::new(e), name, safe };
                }
            } else if self.eat_sym("!!") {
                e = E::NotNull(Box::new(e));
            } else if self.is_sym("[") {
                self.i += 1;
                let i = self.expr();
                self.expect("]");
                e = E::Index(Box::new(e), Box::new(i));
            } else {
                return e;
            }
        }
    }

    fn primary(&mut self) -> E {
        match self.t.get(self.i).cloned() {
            Some(Tok::Int(n, l)) => {
                self.i += 1;
                E::Lit(if l { Value::Long(n) } else { Value::Int(n as i32) })
            }
            Some(Tok::Dbl(d)) => {
                self.i += 1;
                E::Lit(Value::Double(d))
            }
            Some(Tok::Str(u)) => {
                self.i += 1;
                E::Lit(Value::Str(KStr::from_units(&u)))
            }
            Some(Tok::Chr(c)) => {
                self.i += 1;
                E::Lit(Value::Char(c))
            }
            Some(Tok::Sym("(")) => {
                self.i += 1;
                let e = self.expr();
                self.expect(")");
                e
            }
            Some(Tok::Sym("{")) => E::Lambda(self.lambda()),
            Some(Tok::Sym("::")) => {
                self.i += 1;
                E::Ref(None, self.ident())
            }
            Some(Tok::Id(x)) => {
                self.i += 1;
                match x.as_str() {
                    "null" => E::Lit(Value::Null),
                    "true" => E::Lit(Value::Bool(true)),
                    "false" => E::Lit(Value::Bool(false)),
                    "this" => E::This,
                    "if" => {
                        self.expect("(");
                        let c = self.expr();
                        self.expect(")");
                        let a = self.expr();
                        let b = if self.is_id("else") {
                            self.i += 1;
                            self.expr()
                        } else {
                            E::Lit(Value::Unit)
                        };
                        E::If(Box::new(c), Box::new(a), Box::new(b))
                    }
                    _ => {
                        if self.eat_sym("::") {
                            return E::Ref(Some(x), self.ident());
                        }
                        let targs = self.type_args();
                        if self.is_sym("(") {
                            let args = self.call_args();
                            let lambda = self.trailing_lambda();
                            E::Call { recv: None, name: x, args, lambda, safe: false, targs }
                        } else if self.is_sym("{") && x.chars().next().is_some_and(|c| c.is_lowercase()) && !["it"].contains(&x.as_str()) && self.looks_like_trailing_lambda() {
                            let lambda = self.trailing_lambda();
                            E::Call { recv: None, name: x, args: vec![], lambda, safe: false, targs }
                        } else {
                            E::Var(x)
                        }
                    }
                }
            }
            o => panic!("unexpected {o:?} in expression"),
        }
    }

    fn looks_like_trailing_lambda(&self) -> bool {
        true
    }
}

fn parse_expr(src: &str) -> Vec<Stmt> {
    let mut p = P { t: lex(src), i: 0 };
    let s = p.stmts("\u{0}");
    assert!(p.peek().is_none(), "trailing tokens in `{src}`: {:?}", &p.t[p.i..]);
    s
}

// ---- the fake host -----------------------------------------------------------------------------

struct Scope {
    vars: RefCell<HashMap<String, Value>>,
    recv: Option<Value>,
    parent: Option<Rc<Scope>>,
}

impl Scope {
    fn get(&self, n: &str) -> Option<Value> {
        if let Some(v) = self.vars.borrow().get(n) {
            return Some(v.clone());
        }
        self.parent.as_ref().and_then(|p| p.get(n))
    }

    fn receiver(&self) -> Option<Value> {
        self.recv.clone().or_else(|| self.parent.as_ref().and_then(|p| p.receiver()))
    }
}

struct Fake {
    lams: Vec<(Rc<Lam>, Rc<Scope>)>,
    steps: u64,
    used: HashSet<RowId>,
    ret_on: Option<i32>,
}

fn builtin_by_name(n: &str) -> Option<BuiltinClass> {
    use BuiltinClass as B;
    Some(match n {
        "Any" => B::Any,
        "Int" => B::Int,
        "Long" => B::Long,
        "Double" => B::Double,
        "Char" => B::Char,
        "Boolean" => B::Boolean,
        "String" => B::String,
        "CharSequence" => B::CharSequence,
        "List" => B::List,
        "MutableList" => B::MutableList,
        "Set" => B::Set,
        "Map" => B::Map,
        "Pair" => B::Pair,
        "Triple" => B::Triple,
        "Regex" => B::Regex,
        "RegexOption" => B::RegexOption,
        "StringBuilder" => B::StringBuilder,
        "Number" => B::Number,
        _ => return None,
    })
}

fn class_of_value(v: &Value) -> ClassRef {
    use BuiltinClass as B;
    ClassRef::Builtin(match v {
        Value::Unit => B::Unit,
        Value::Null => B::Nothing,
        Value::Bool(_) => B::Boolean,
        Value::Int(_) => B::Int,
        Value::Long(_) => B::Long,
        Value::Double(_) => B::Double,
        Value::Char(_) => B::Char,
        Value::Str(_) => B::String,
        Value::List(l) => {
            if l.borrow().read_only {
                B::List
            } else {
                B::MutableList
            }
        }
        Value::Set(s) => {
            if s.borrow().read_only {
                B::Set
            } else {
                B::MutableSet
            }
        }
        Value::Map(m) => {
            if m.borrow().read_only {
                B::Map
            } else {
                B::MutableMap
            }
        }
        Value::Pair(_) => B::Pair,
        Value::Triple(_) => B::Triple,
        Value::Range(_) => B::IntRange,
        Value::Seq(_) => B::Sequence,
        Value::Fun(_) => B::Function,
        Value::Host(o) => return o.class(),
        Value::Class(c) => return *c,
        _ => B::Any,
    })
}

fn units_of(v: &KStr) -> Vec<u16> {
    v.units().into_owned()
}

fn hash_of(v: &Value) -> u64 {
    let mix = |a: u64, b: u64| a.wrapping_mul(1_000_003).wrapping_add(b).rotate_left(7);
    match v {
        Value::Null | Value::Unit => 0,
        Value::Bool(b) => *b as u64 + 1,
        Value::Int(i) => *i as u32 as u64 + 11,
        Value::Long(l) => (*l as u64).wrapping_mul(31) + 13,
        Value::Double(d) => d.to_bits(),
        Value::Char(c) => *c as u64 + 17,
        Value::Str(s) => crate::rulesrc::value::java_string_hash(s) as u32 as u64 + 19,
        Value::List(l) => l.borrow().items.iter().fold(23, |a, x| mix(a, hash_of(x))),
        Value::Set(l) => l.borrow().items.iter().fold(29, |a, x| a.wrapping_add(hash_of(x))),
        Value::Map(m) => {
            let m = m.borrow();
            m.keys.iter().zip(&m.values).fold(31, |a, (k, x)| a.wrapping_add(hash_of(k) ^ hash_of(x).rotate_left(3)))
        }
        Value::Pair(p) => mix(hash_of(&p.0), hash_of(&p.1)),
        Value::Triple(p) => mix(mix(hash_of(&p.0), hash_of(&p.1)), hash_of(&p.2)),
        Value::Range(r) => mix(mix(r.first as u64, r.last as u64), r.step as u64),
        Value::Host(o) => o.host_hash().unwrap_or_else(|| Rc::as_ptr(o) as *const () as u64),
        Value::Psi(i) => *i as u64,
        _ => 7,
    }
}

fn eq_values(a: &Value, b: &Value) -> bool {
    let list_like = |v: &Value| match v {
        Value::List(l) => Some(l.borrow().items.clone()),
        _ => None,
    };
    match (a, b) {
        (Value::List(_), Value::List(_)) => {
            let (x, y) = (list_like(a).unwrap(), list_like(b).unwrap());
            x.len() == y.len() && x.iter().zip(&y).all(|(p, q)| eq_values(p, q))
        }
        (Value::Set(x), Value::Set(y)) => {
            let (x, y) = (x.borrow(), y.borrow());
            x.items.len() == y.items.len() && x.items.iter().all(|p| y.items.iter().any(|q| eq_values(p, q)))
        }
        (Value::Map(x), Value::Map(y)) => {
            let (x, y) = (x.borrow(), y.borrow());
            x.keys.len() == y.keys.len() && x.keys.iter().zip(&x.values).all(|(k, v)| y.keys.iter().position(|q| eq_values(k, q)).is_some_and(|i| eq_values(v, &y.values[i])))
        }
        (Value::Pair(x), Value::Pair(y)) => eq_values(&x.0, &y.0) && eq_values(&x.1, &y.1),
        (Value::Triple(x), Value::Triple(y)) => eq_values(&x.0, &y.0) && eq_values(&x.1, &y.1) && eq_values(&x.2, &y.2),
        (Value::Range(x), Value::Range(y)) => x == y,
        (Value::Host(x), Value::Host(y)) => x.host_eq(&**y).unwrap_or_else(|| Rc::ptr_eq(x, y)),
        _ => a.same(b),
    }
}

fn kotlin_to_string(v: &Value) -> Option<String> {
    Some(match v {
        Value::Unit => "kotlin.Unit".into(),
        Value::List(l) => format!("[{}]", l.borrow().items.iter().map(kotlin_to_string).collect::<Option<Vec<_>>>()?.join(", ")),
        Value::Set(l) => format!("[{}]", l.borrow().items.iter().map(kotlin_to_string).collect::<Option<Vec<_>>>()?.join(", ")),
        Value::Map(m) => {
            let m = m.borrow();
            let mut parts = Vec::new();
            for (k, v) in m.keys.iter().zip(&m.values) {
                parts.push(format!("{}={}", kotlin_to_string(k)?, kotlin_to_string(v)?));
            }
            format!("{{{}}}", parts.join(", "))
        }
        Value::Pair(p) => format!("({}, {})", kotlin_to_string(&p.0)?, kotlin_to_string(&p.1)?),
        Value::Triple(p) => format!("({}, {}, {})", kotlin_to_string(&p.0)?, kotlin_to_string(&p.1)?, kotlin_to_string(&p.2)?),
        Value::Range(r) => {
            if r.step == 1 {
                format!("{}..{}", r.first, r.last)
            } else if r.step == -1 {
                format!("{} downTo {}", r.first, r.last)
            } else {
                format!("{}..{} step {}", r.first, r.last, r.step)
            }
        }
        Value::Host(o) => o.to_kstring()?.to_string_lossy(),
        other => super::prim_string(other)?,
    })
}

impl Fake {
    fn new() -> Fake {
        Fake { lams: Vec::new(), steps: 0, used: HashSet::new(), ret_on: None }
    }

    fn scope(&self, parent: Option<Rc<Scope>>, recv: Option<Value>) -> Rc<Scope> {
        Rc::new(Scope { vars: RefCell::new(HashMap::new()), recv, parent })
    }

    fn mk_lambda(&mut self, lam: &Rc<Lam>, sc: &Rc<Scope>) -> Value {
        let idx = self.lams.len() as u32;
        self.lams.push((lam.clone(), sc.clone()));
        Value::Fun(Rc::new(FunVal::Closure(Closure { fun: idx, env: Rc::new(Frame { slots: RefCell::new(vec![]), this: [None, None], parent: None, id: 0, fun: None }) })))
    }

    fn run_lambda(&mut self, idx: u32, recv: Option<Value>, args: &[Value]) -> Res<Value> {
        let (lam, sc) = self.lams[idx as usize].clone();
        let recv_for_ret = recv.clone();
        let inner = self.scope(Some(sc), recv);
        match &lam.params {
            None => {
                if args.len() == 1 {
                    inner.vars.borrow_mut().insert("it".into(), args[0].clone());
                }
            }
            Some(ps) => {
                assert_eq!(ps.len(), args.len(), "lambda parameters vs call arguments");
                for (p, a) in ps.iter().zip(args) {
                    match p {
                        Param::Name(n) => {
                            inner.vars.borrow_mut().insert(n.clone(), a.clone());
                        }
                        Param::Destructure(ns) => {
                            for (i, n) in ns.iter().enumerate() {
                                let v = self.call_member(a, &format!("component{}", i + 1), &[])?;
                                inner.vars.borrow_mut().insert(n.clone(), v);
                            }
                        }
                    }
                }
            }
        }
        if let Some(n) = self.ret_on {
            // a lambda that performs a non-local return
            let hit = |v: &Value| matches!(v, Value::Int(i) if *i == n);
            if args.first().is_some_and(hit) || recv_for_ret.as_ref().is_some_and(hit) {
                return Err(Unwind::Return { frame: 99, value: Value::Int(n) });
            }
        }
        let mut last = Value::Unit;
        for s in &lam.body {
            last = self.stmt(s, &inner)?;
        }
        Ok(last)
    }

    fn stmt(&mut self, s: &Stmt, sc: &Rc<Scope>) -> Res<Value> {
        match s {
            Stmt::Val(n, e) => {
                let v = self.eval(e, sc)?;
                sc.vars.borrow_mut().insert(n.clone(), v);
                Ok(Value::Unit)
            }
            Stmt::Expr(e) => self.eval(e, sc),
        }
    }

    fn find_member(&self, cls: ClassRef, name: &str, nargs: usize, prop: bool) -> Option<RowId> {
        let t = Table::global();
        let mut best: Option<(RowId, ClassRef)> = None;
        for &id in t.named(name) {
            let r = t.row(id);
            let Owner::Class(owner) = r.owner else { continue };
            if r.source != Source::Stdlib || !r.arity.takes(nargs) || !super::is_sub(cls, owner) {
                continue;
            }
            let is_prop = matches!(r.kind, MemberKind::Property);
            let is_meth = matches!(r.kind, MemberKind::Method);
            let is_static = matches!(r.kind, MemberKind::Static | MemberKind::Constant);
            if (prop && !is_prop && !is_static) || (!prop && !is_meth && !is_static) {
                continue;
            }
            match best {
                Some((_, b)) if !(super::is_sub(owner, b) && owner != b) => {}
                _ => best = Some((id, owner)),
            }
        }
        best.map(|(i, _)| i)
    }

    /// Place arguments: positional, then named by `params`, then a trailing lambda.
    fn place(&self, row: &Row, pos: Vec<Value>, named: Vec<(String, Value)>, lambda: Option<Value>) -> (Vec<Option<Value>>, usize) {
        let mut slots: Vec<Option<Value>> = pos.into_iter().map(Some).collect();
        for (n, v) in named {
            let idx = row.params.iter().position(|p| *p == n).unwrap_or_else(|| panic!("row {} has no parameter {n}", row.name));
            while slots.len() <= idx {
                slots.push(None);
            }
            slots[idx] = Some(v);
        }
        if let Some(l) = lambda {
            let idx = if row.params.is_empty() { slots.len() } else { row.params.len() - 1 };
            while slots.len() <= idx {
                slots.push(None);
            }
            slots[idx] = Some(l);
        }
        let provided = slots.iter().filter(|s| s.is_some()).count();
        (slots, provided)
    }

    fn call_row(&mut self, id: RowId, recv: Option<Value>, slots: &[Option<Value>], targs: &[Ty]) -> Res<Value> {
        let row = Table::global().row(id).clone();
        if row.status != RowStatus::Verified {
            // admission refuses a Refused or Unverified row; the evaluator would stop here
            return Err(Unwind::Stop(Box::new(Stop::unsupported(format!("row {} is not Verified", row.name)))));
        }
        self.used.insert(id);
        let args = Args { recv, args: slots, type_args: targs, at: Pos::default(), data: row.data };
        (row.f)(self, args)
    }

    fn eval_args(&mut self, args: &[Arg], lambda: &Option<Rc<Lam>>, sc: &Rc<Scope>) -> Res<(Vec<Value>, Vec<(String, Value)>, Option<Value>)> {
        let mut pos = Vec::new();
        let mut named = Vec::new();
        for a in args {
            let v = self.eval(&a.e, sc)?;
            match &a.name {
                Some(n) => named.push((n.clone(), v)),
                None => pos.push(v),
            }
        }
        let l = lambda.as_ref().map(|l| self.mk_lambda(l, sc));
        Ok((pos, named, l))
    }

    fn ty_of(&self, n: &str) -> Ty {
        Ty { class: ClassRef::Builtin(builtin_by_name(n).unwrap_or_else(|| panic!("type {n}"))), nullable: false }
    }

    fn call(&mut self, recv: Option<&E>, name: &str, args: &[Arg], lambda: &Option<Rc<Lam>>, safe: bool, targs: &[String], sc: &Rc<Scope>) -> Res<Value> {
        let tys: Vec<Ty> = targs.iter().map(|n| self.ty_of(n)).collect();
        // an explicit receiver, a class name (statics), or none
        let rv: Option<Value> = match recv {
            Some(E::Var(c)) if sc.get(c).is_none() && builtin_by_name(c).is_some() => Some(Value::Class(ClassRef::Builtin(builtin_by_name(c).unwrap()))),
            Some(e) => Some(self.eval(e, sc)?),
            None => None,
        };
        if safe && matches!(rv, Some(Value::Null)) {
            return Ok(Value::Null);
        }
        let (pos, named, l) = self.eval_args(args, lambda, sc)?;
        let nargs = pos.len() + named.len() + l.iter().count();
        match rv {
            Some(Value::Class(c)) => {
                let Some(id) = self.find_static(c, name, nargs) else { return Err(no_row(format!("no static row {name}"))) };
                let row = Table::global().row(id).clone();
                let (slots, _) = self.place(&row, pos, named, l);
                self.call_row(id, None, &slots, &tys)
            }
            Some(r) => {
                let cls = class_of_value(&r);
                let Some(id) = self.find_member(cls, name, nargs, false) else { return Err(no_row(format!("no row for {cls:?}.{name}/{nargs}"))) };
                let row = Table::global().row(id).clone();
                let (slots, _) = self.place(&row, pos, named, l);
                self.call_row(id, Some(r), &slots, &tys)
            }
            None => {
                // a local function value?
                if let Some(f @ Value::Fun(_)) = sc.get(name) {
                    let mut all = pos;
                    all.extend(l);
                    return self.invoke(&f, &all);
                }
                // an implicit receiver member
                if let Some(r) = sc.receiver() {
                    let cls = class_of_value(&r);
                    if let Some(id) = self.find_member(cls, name, nargs, false) {
                        let row = Table::global().row(id).clone();
                        let (slots, _) = self.place(&row, pos, named, l);
                        return self.call_row(id, Some(r), &slots, &tys);
                    }
                }
                let t = Table::global();
                let Some(id) = t.named(name).iter().copied().find(|&id| {
                    let r = t.row(id);
                    r.source == Source::Stdlib && (matches!(r.owner, Owner::TopLevel(_)) || r.kind == MemberKind::Constructor) && r.arity.takes(nargs)
                }) else {
                    return Err(no_row(format!("no top-level row {name}/{nargs}")));
                };
                let row = t.row(id).clone();
                let (slots, _) = self.place(&row, pos, named, l);
                self.call_row(id, None, &slots, &tys)
            }
        }
    }

    fn find_static(&self, c: ClassRef, name: &str, nargs: usize) -> Option<RowId> {
        let t = Table::global();
        t.named(name).iter().copied().find(|&id| {
            let r = t.row(id);
            r.source == Source::Stdlib && r.owner == Owner::Class(c) && matches!(r.kind, MemberKind::Static | MemberKind::Constant) && r.arity.takes(nargs)
        })
    }

    fn to_bool(&self, v: &Value) -> bool {
        match v {
            Value::Bool(b) => *b,
            o => panic!("not a Boolean: {o:?}"),
        }
    }

    fn eval(&mut self, e: &E, sc: &Rc<Scope>) -> Res<Value> {
        match e {
            E::Lit(v) => Ok(v.clone()),
            E::This => Ok(sc.receiver().expect("this")),
            E::Var(n) => {
                if let Some(v) = sc.get(n) {
                    return Ok(v);
                }
                if let Some(r) = sc.receiver() {
                    let cls = class_of_value(&r);
                    if let Some(id) = self.find_member(cls, n, 0, true) {
                        return self.call_row(id, Some(r), &[], &[]);
                    }
                }
                if let Some(c) = builtin_by_name(n) {
                    return Ok(Value::Class(ClassRef::Builtin(c)));
                }
                panic!("unknown name {n}")
            }
            E::Prop { recv, name, safe } => {
                let r = match &**recv {
                    E::Var(c) if sc.get(c).is_none() && builtin_by_name(c).is_some() => Value::Class(ClassRef::Builtin(builtin_by_name(c).unwrap())),
                    other => self.eval(other, sc)?,
                };
                if *safe && r.is_null() {
                    return Ok(Value::Null);
                }
                if let Value::Class(c) = &r {
                    let id = self.find_static(*c, name, 0).unwrap_or_else(|| panic!("no constant {name}"));
                    return self.call_row(id, None, &[], &[]);
                }
                if r.is_null() {
                    return Err(npe(self, name));
                }
                let cls = class_of_value(&r);
                let Some(id) = self.find_member(cls, name, 0, true) else { panic!("no property row for {cls:?}.{name}") };
                self.call_row(id, Some(r), &[], &[])
            }
            E::Call { recv, name, args, lambda, safe, targs } => self.call(recv.as_deref(), name, args, lambda, *safe, targs, sc),
            E::Bin(op, l, r) => self.binop(op, l, r, sc),
            E::In(pos, l, r) => {
                let x = self.eval(l, sc)?;
                let c = self.eval(r, sc)?;
                let cls = class_of_value(&c);
                let Some(id) = self.find_member(cls, "contains", 1, false) else { panic!("no contains for {cls:?}") };
                let slots = [Some(x)];
                let v = self.call_row(id, Some(c), &slots, &[])?;
                Ok(Value::Bool(self.to_bool(&v) == *pos))
            }
            E::Not(x) => {
                let v = self.eval(x, sc)?;
                Ok(Value::Bool(!self.to_bool(&v)))
            }
            E::Neg(x) => Ok(match self.eval(x, sc)? {
                Value::Int(i) => Value::Int(i.wrapping_neg()),
                Value::Long(i) => Value::Long(i.wrapping_neg()),
                Value::Double(d) => Value::Double(-d),
                o => panic!("neg {o:?}"),
            }),
            E::Elvis(a, b) => {
                let v = self.eval(a, sc)?;
                if v.is_null() {
                    self.eval(b, sc)
                } else {
                    Ok(v)
                }
            }
            E::NotNull(x) => {
                let v = self.eval(x, sc)?;
                if v.is_null() {
                    return Err(npe(self, "!!"));
                }
                Ok(v)
            }
            E::Index(a, i) => {
                let r = self.eval(a, sc)?;
                let k = self.eval(i, sc)?;
                let cls = class_of_value(&r);
                let Some(id) = self.find_member(cls, "get", 1, false) else { panic!("no get for {cls:?}") };
                self.call_row(id, Some(r), &[Some(k)], &[])
            }
            E::Lambda(l) => Ok(self.mk_lambda(l, sc)),
            E::Ref(c, n) => {
                let t = Table::global();
                let id = match c {
                    Some(c) => {
                        let cls = ClassRef::Builtin(builtin_by_name(c).unwrap_or_else(|| panic!("class {c}")));
                        t.named(n).iter().copied().find(|&id| t.row(id).source == Source::Stdlib && t.row(id).owner == Owner::Class(cls)).unwrap_or_else(|| panic!("no row {c}::{n}"))
                    }
                    None => t.named(n).iter().copied().find(|&id| t.row(id).source == Source::Stdlib && matches!(t.row(id).owner, Owner::TopLevel(_))).unwrap_or_else(|| panic!("no top-level row ::{n}")),
                };
                Ok(Value::Fun(Rc::new(FunVal::Builtin { id, bound: None })))
            }
            E::If(c, a, b) => {
                let v = self.eval(c, sc)?;
                if self.to_bool(&v) {
                    self.eval(a, sc)
                } else {
                    self.eval(b, sc)
                }
            }
            E::Cast(x, _) => self.eval(x, sc),
        }
    }

    fn binop(&mut self, op: &str, l: &E, r: &E, sc: &Rc<Scope>) -> Res<Value> {
        if op == "&&" || op == "||" {
            let a = self.eval(l, sc)?;
            let a = self.to_bool(&a);
            if (op == "&&" && !a) || (op == "||" && a) {
                return Ok(Value::Bool(a));
            }
            return self.eval(r, sc);
        }
        let a = self.eval(l, sc)?;
        let b = self.eval(r, sc)?;
        match op {
            "==" => return Ok(Value::Bool(eq_values(&a, &b))),
            "!=" => return Ok(Value::Bool(!eq_values(&a, &b))),
            "<" | ">" | "<=" | ">=" => {
                let o = self.compare(&a, &b)?;
                return Ok(Value::Bool(match op {
                    "<" => o == Ordering::Less,
                    ">" => o == Ordering::Greater,
                    "<=" => o != Ordering::Greater,
                    _ => o != Ordering::Less,
                }));
            }
            _ => {}
        }
        let as_f64 = |v: &Value| match v {
            Value::Int(i) => Some(*i as f64),
            Value::Long(i) => Some(*i as f64),
            Value::Double(d) => Some(*d),
            _ => None,
        };
        if matches!(a, Value::Double(_)) || matches!(b, Value::Double(_)) {
            if let (Some(x), Some(y)) = (as_f64(&a), as_f64(&b)) {
                let r = match op {
                    "+" => Some(x + y),
                    "-" => Some(x - y),
                    "*" => Some(x * y),
                    "/" => Some(x / y),
                    _ => None,
                };
                if let Some(r) = r {
                    return Ok(Value::Double(r));
                }
            }
        }
        Ok(match (&a, &b, op) {
            (Value::Int(x), Value::Int(y), "+") => Value::Int(x.wrapping_add(*y)),
            (Value::Int(x), Value::Int(y), "-") => Value::Int(x.wrapping_sub(*y)),
            (Value::Int(x), Value::Int(y), "*") => Value::Int(x.wrapping_mul(*y)),
            (Value::Int(x), Value::Int(y), "/") => {
                if *y == 0 {
                    return Err(exc(self, "ArithmeticException", "/ by zero"));
                }
                Value::Int(x.wrapping_div(*y))
            }
            (Value::Int(x), Value::Int(y), "%") => {
                if *y == 0 {
                    return Err(exc(self, "ArithmeticException", "/ by zero"));
                }
                Value::Int(x.wrapping_rem(*y))
            }
            (Value::Long(x), Value::Long(y), "+") => Value::Long(x.wrapping_add(*y)),
            (Value::Long(x), Value::Long(y), "*") => Value::Long(x.wrapping_mul(*y)),
            (Value::Long(x), Value::Int(y), "+") => Value::Long(x.wrapping_add(*y as i64)),
            (Value::Int(x), Value::Long(y), "+") => Value::Long((*x as i64).wrapping_add(*y)),
            (Value::Double(x), Value::Double(y), "+") => Value::Double(x + y),
            (Value::Double(x), Value::Double(y), "*") => Value::Double(x * y),
            (Value::Str(x), _, "+") => {
                let s = self.to_kstring(&b)?;
                Value::Str(x.concat(&s))
            }
            (Value::Char(c), Value::Int(n), "+") => Value::Char((*c as i32).wrapping_add(*n) as u16),
            (Value::Char(c), Value::Int(n), "-") => Value::Char((*c as i32).wrapping_sub(*n) as u16),
            (Value::Char(c), Value::Char(d), "-") => Value::Int(*c as i32 - *d as i32),
            (_, _, "+") | (_, _, "-") => {
                let name = if op == "+" { "plus" } else { "minus" };
                let cls = class_of_value(&a);
                let Some(id) = self.find_member(cls, name, 1, false) else { panic!("no {name} for {cls:?}") };
                return self.call_row(id, Some(a), &[Some(b)], &[]);
            }
            o => panic!("binop {o:?}"),
        })
    }
}

impl Host for Fake {
    fn gen(&self) -> ApiGen {
        ApiGen::V2
    }

    fn file(&self) -> Option<FileCx<'_>> {
        None
    }

    fn budgets(&self) -> Budgets {
        Budgets { steps: BUDGETS.steps, depth: BUDGETS.depth, size: 100_000 }
    }

    fn invoke(&mut self, f: &Value, args: &[Value]) -> Res<Value> {
        let Value::Fun(rc) = f else { panic!("invoke: not a function: {f:?}") };
        match &**rc {
            FunVal::Closure(c) => self.run_lambda(c.fun, None, args),
            FunVal::Builtin { id, bound } => {
                let row = Table::global().row(*id).clone();
                let has_recv = matches!(row.kind, MemberKind::Method | MemberKind::Property) && matches!(row.owner, Owner::Class(_));
                let (recv, rest): (Option<Value>, Vec<Value>) = match (bound, has_recv) {
                    (Some(b), _) => (Some(b.clone()), args.to_vec()),
                    (None, true) => (Some(args[0].clone()), args[1..].to_vec()),
                    (None, false) => (None, args.to_vec()),
                };
                let slots: Vec<Option<Value>> = rest.into_iter().map(Some).collect();
                self.call_row(*id, recv, &slots, &[])
            }
            _ => panic!("invoke: unsupported function value"),
        }
    }

    fn invoke_with_receiver(&mut self, f: &Value, recv: Value, args: &[Value]) -> Res<Value> {
        let Value::Fun(rc) = f else { panic!("not a function") };
        match &**rc {
            FunVal::Closure(c) => self.run_lambda(c.fun, Some(recv), args),
            _ => panic!("invoke_with_receiver: unsupported"),
        }
    }

    fn call_member(&mut self, recv: &Value, name: &str, args: &[Value]) -> Res<Value> {
        let cls = class_of_value(recv);
        let Some(id) = self.find_member(cls, name, args.len(), false).or_else(|| self.find_member(cls, name, args.len(), true)) else { panic!("call_member: no row {cls:?}.{name}") };
        let slots: Vec<Option<Value>> = args.iter().cloned().map(Some).collect();
        self.call_row(id, Some(recv.clone()), &slots, &[])
    }

    fn get_member(&mut self, recv: &Value, name: &str) -> Res<Value> {
        self.call_member(recv, name, &[])
    }

    fn equals(&mut self, a: &Value, b: &Value) -> Res<bool> {
        Ok(eq_values(a, b))
    }

    fn hash(&mut self, v: &Value) -> Res<u64> {
        Ok(hash_of(v))
    }

    fn to_kstring(&mut self, v: &Value) -> Res<KStr> {
        // A builder can contain an unpaired surrogate. Preserve its UTF-16 units as the evaluator does.
        if let Value::Host(o) = v {
            return o.to_kstring().ok_or_else(|| unsup(self, "toString"));
        }
        match kotlin_to_string(v) {
            Some(s) => Ok(KStr::new(&s)),
            None => match v {
                Value::Str(s) => Ok(s.clone()),
                _ => Err(unsup(self, "toString")),
            },
        }
    }

    fn compare(&mut self, a: &Value, b: &Value) -> Res<Ordering> {
        Ok(match (a, b) {
            (Value::Int(x), Value::Int(y)) => x.cmp(y),
            (Value::Long(x), Value::Long(y)) => x.cmp(y),
            (Value::Long(x), Value::Int(y)) => x.cmp(&(*y as i64)),
            (Value::Int(x), Value::Long(y)) => (*x as i64).cmp(y),
            (Value::Double(x), Value::Double(y)) => x.total_cmp(y),
            (Value::Char(x), Value::Char(y)) => x.cmp(y),
            (Value::Str(x), Value::Str(y)) => x.cmp(y),
            (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
            _ => return Err(unsup(self, "compare")),
        })
    }

    fn class_of(&self, v: &Value) -> ClassRef {
        class_of_value(v)
    }

    fn is_instance(&self, v: &Value, ty: &Ty) -> bool {
        if v.is_null() {
            return ty.nullable;
        }
        match (class_of_value(v), ty.class) {
            (ClassRef::Builtin(a), ClassRef::Builtin(b)) => is_builtin_subclass(a, b),
            (a, b) => a == b,
        }
    }

    fn is_subclass(&self, a: ClassRef, b: ClassRef) -> bool {
        super::is_sub(a, b)
    }

    fn class_name(&self, c: ClassRef) -> String {
        format!("{c:?}")
    }

    fn tick(&mut self, n: u64) -> Res<()> {
        self.steps += n;
        if self.steps > 5_000_000 {
            return Err(self.stop(Stop::new(StopKind::Budget(crate::rulesrc::spec::Budget::Steps), "")));
        }
        Ok(())
    }

    fn stop(&self, s: Stop) -> Unwind {
        Unwind::Stop(Box::new(s))
    }

    fn accept(&mut self, _node: PsiId, _visitor: &Value) -> Res<()> {
        Ok(())
    }

    fn default_visit(&mut self, _m: VisitMethod, _node: PsiId, _visitor: &Value) -> Res<()> {
        Ok(())
    }
}

// ---- rendering (what the Kotlin program's `show` prints) ----------------------------------------

fn esc(u: &[u16]) -> String {
    let mut o = String::new();
    for &c in u {
        match c {
            0x5C => o.push_str("\\\\"),
            0x22 => o.push_str("\\\""),
            0x0A => o.push_str("\\n"),
            0x0D => o.push_str("\\r"),
            0x09 => o.push_str("\\t"),
            0x20..=0x7E => o.push(c as u8 as char),
            _ => o.push_str(&format!("\\u{c:04X}")),
        }
    }
    o
}

fn render(h: &mut Fake, v: &Value) -> Res<String> {
    Ok(match v {
        Value::Null => "null".into(),
        Value::Str(s) => format!("\"{}\"", esc(&units_of(s))),
        Value::Char(c) => format!("'{}'", esc(&[*c])),
        Value::Long(l) => format!("{l}L"),
        Value::Int(i) => i.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Double(d) => super::numbers::double_to_string(*d),
        Value::Unit => "Unit".into(),
        Value::Map(m) => {
            let (ks, vs) = {
                let m = m.borrow();
                (m.keys.clone(), m.values.clone())
            };
            let mut parts = Vec::new();
            for (k, v) in ks.iter().zip(&vs) {
                parts.push(format!("{}={}", render(h, k)?, render(h, v)?));
            }
            format!("map{{{}}}", parts.join(", "))
        }
        Value::Set(s) => {
            let items = s.borrow().items.clone();
            let parts: Res<Vec<String>> = items.iter().map(|x| render(h, x)).collect();
            format!("set[{}]", parts?.join(", "))
        }
        Value::List(_) | Value::Range(_) => {
            let items = elements(h, v)?;
            let parts: Res<Vec<String>> = items.iter().map(|x| render(h, x)).collect();
            format!("[{}]", parts?.join(", "))
        }
        Value::Pair(p) => format!("({}, {})", render(h, &p.0)?, render(h, &p.1)?),
        Value::Triple(p) => format!("({}, {}, {})", render(h, &p.0)?, render(h, &p.1)?, render(h, &p.2)?),
        Value::Seq(_) => "SEQUENCE!".into(),
        Value::Host(o) => {
            if let Some(e) = o.as_any().downcast_ref::<super::EntryVal>() {
                return Ok(format!("entry({}, {})", render(h, &e.key)?, render(h, &e.value)?));
            }
            if let Some(e) = o.as_any().downcast_ref::<super::IndexedVal>() {
                return Ok(format!("iv({}, {})", e.index, render(h, &e.value)?));
            }
            if let Some(m) = o.as_any().downcast_ref::<super::regex::MatchVal>() {
                return Ok(format!("match(\"{}\", {}..{})", esc(&units_of(&m.value)), m.start, m.end - 1));
            }
            if let Some(r) = o.as_any().downcast_ref::<super::regex::RegexVal>() {
                return Ok(format!("regex(\"{}\")", esc(&units_of(&r.pattern))));
            }
            if let Some(s) = o.to_kstring() {
                return Ok(s.to_string_lossy());
            }
            "HOST".into()
        }
        _ => "?".into(),
    })
}

/// Exceptions the Kotlin program reports by their JVM class: a row stops with the family it
/// documents, which must be the class or one of its superclasses.
fn exception_matches(rust: &str, jvm: &str) -> bool {
    if rust == jvm {
        return true;
    }
    let supers: &[(&str, &[&str])] = &[
        ("ArrayIndexOutOfBoundsException", &["IndexOutOfBoundsException"]),
        ("StringIndexOutOfBoundsException", &["IndexOutOfBoundsException"]),
        ("NumberFormatException", &["IllegalArgumentException"]),
        ("PatternSyntaxException", &["IllegalArgumentException"]),
        ("ConcurrentModificationException", &[]),
    ];
    supers.iter().any(|(c, s)| *c == jvm && s.contains(&rust))
}

// ---- running the cases -------------------------------------------------------------------------

struct Case {
    id: String,
    kind: char,
    src: String,
}

fn cases_of(kt: &str) -> Vec<Case> {
    let mut out = Vec::new();
    for line in kt.lines() {
        let l = line.trim();
        let kind = match l.chars().next() {
            Some(c @ ('t' | 'u')) if l[1..].starts_with("(\"") => c,
            _ => continue,
        };
        let rest = &l[3..];
        let end = rest.find("\") { ").unwrap_or_else(|| panic!("bad case line: {l}"));
        let id = rest[..end].to_string();
        let body = rest[end + 5..].strip_suffix(" }").unwrap_or_else(|| panic!("bad case line (no closing brace): {l}"));
        out.push(Case { id, kind, src: body.to_string() });
    }
    out
}

fn dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rulesrc/conformance/stdlib")
}

fn expected_of(out: &str) -> HashMap<String, String> {
    out.lines().filter_map(|l| l.split_once(": ")).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Run every case of a group; returns the failures and the rows reached.
fn run_group(group: &str, used: &mut HashSet<RowId>) -> Vec<String> {
    let kt = std::fs::read_to_string(dir().join(format!("{group}.kt"))).unwrap_or_else(|e| panic!("{group}.kt: {e}"));
    let out = std::fs::read_to_string(dir().join(format!("{group}.out"))).unwrap_or_else(|e| panic!("{group}.out: {e} (run tools/rulesrc/stdlib-conformance.sh)"));
    let exp = expected_of(&out);
    let mut fails = Vec::new();
    let cases = cases_of(&kt);
    assert!(!cases.is_empty(), "{group}: no cases");
    let mut seen = HashSet::new();
    for c in cases {
        assert!(seen.insert(c.id.clone()), "{group}: duplicate case id {}", c.id);
        let mut h = Fake::new();
        let stmts = std::panic::catch_unwind(|| parse_expr(&c.src)).unwrap_or_else(|_| panic!("{group}/{}: cannot parse `{}`", c.id, c.src));
        let sc = h.scope(None, None);
        let mut res: Res<Value> = Ok(Value::Unit);
        for s in &stmts {
            res = h.stmt(s, &sc);
            if res.is_err() {
                break;
            }
        }
        used.extend(h.used.iter().copied());
        let got = match res {
            Ok(v) => {
                // run the rendering on a host that still owns the lambdas
                match render(&mut h, &v) {
                    Ok(s) => s,
                    Err(_) => "RENDER-STOP".into(),
                }
            }
            Err(Unwind::Stop(s)) => match s.kind {
                StopKind::Exception(n) => format!("!{n}"),
                StopKind::Unsupported | StopKind::TypeUnknown => "UNSUPPORTED".into(),
                StopKind::Budget(_) => "BUDGET".into(),
            },
            Err(_) => "CONTROL-FLOW".into(),
        };
        if c.kind == 'u' {
            if got != "UNSUPPORTED" {
                fails.push(format!("{group}/{}: expected a refusal (Unsupported), got {got}", c.id));
            }
            continue;
        }
        let Some(want) = exp.get(&c.id) else {
            fails.push(format!("{group}/{}: no expected output in {group}.out", c.id));
            continue;
        };
        let ok = if let (Some(g), Some(w)) = (got.strip_prefix('!'), want.strip_prefix('!')) { exception_matches(g, w) } else { got == *want };
        if !ok {
            fails.push(format!("{group}/{}: `{}`\n    kotlin: {want}\n    rows:   {got}", c.id, c.src));
        }
    }
    // every expected line has a case
    let ids: HashSet<String> = cases_of(&kt).into_iter().filter(|c| c.kind == 't').map(|c| c.id).collect();
    for k in exp.keys() {
        if !ids.contains(k) {
            fails.push(format!("{group}/{k}: in the .out but not a case of the .kt (stale output)"));
        }
    }
    fails
}

/// What the evaluator does for a call no row answers: it stops (admission refuses the program).
fn no_row(detail: String) -> Unwind {
    Unwind::Stop(Box::new(Stop::unsupported(detail)))
}

fn groups() -> Vec<String> {
    let mut g: Vec<String> = std::fs::read_dir(dir()).map(|d| d.flatten().filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".kt").map(|s| s.to_string()))).collect()).unwrap_or_default();
    g.sort();
    g
}

#[test]
fn every_case_matches_the_real_kotlin_runtime() {
    let mut used = HashSet::new();
    let mut fails = Vec::new();
    let gs = groups();
    assert!(!gs.is_empty(), "no conformance groups");
    for g in &gs {
        fails.extend(run_group(g, &mut used));
    }
    assert!(fails.is_empty(), "{} conformance failures:\n{}", fails.len(), fails.join("\n"));
    let _ = used;
}

#[test]
fn every_verified_row_is_reached_by_a_case() {
    let mut used = HashSet::new();
    for g in groups() {
        run_group(&g, &mut used);
    }
    let t = Table::global();
    let mut missing = Vec::new();
    for (i, r) in t.rows().iter().enumerate() {
        if r.source == Source::Stdlib && r.status == RowStatus::Verified && !used.contains(&(i as RowId)) {
            let owner = match r.owner {
                Owner::Class(c) => format!("{c:?}"),
                Owner::TopLevel(p) => p.to_string(),
            };
            missing.push(format!("{owner}.{}/{}..{}", r.name, r.arity.min, r.arity.max));
        }
    }
    assert!(missing.is_empty(), "{} Verified rows have no conformance case (add one, or set the row Unverified):\n{}", missing.len(), missing.join("\n"));
}

#[test]
fn rows_say_what_they_are() {
    let t = Table::global();
    let mut seen = HashSet::new();
    for r in t.rows().iter().filter(|r| r.source == Source::Stdlib) {
        assert_eq!(r.evidence == crate::rulesrc::allow::Evidence::Conformance, r.status == RowStatus::Verified, "{}: evidence and status disagree", r.name);
        let key = (format!("{:?}", r.owner), r.name, r.arity.min, r.arity.max, matches!(r.kind, MemberKind::Property));
        assert!(seen.insert(key), "duplicate row {} {:?}", r.name, r.owner);
    }
}

/// Rows that call lambdas pass a non-local `return` through unchanged: the harness lambda
/// raises `Unwind::Return` when it is called with (or on) the Int 2.
#[test]
fn inline_rows_pass_unwinds_through() {
    let calls = [
        "listOf(1, 2, 3).forEach { it }",
        "listOf(1, 2, 3).any { it == 3 }",
        "listOf(1, 2, 3).all { it < 3 }",
        "listOf(1, 2, 3).none { it == 3 }",
        "listOf(1, 2, 3).map { it }",
        "listOf(1, 2, 3).mapNotNull { it }",
        "listOf(1, 2, 3).flatMap { listOf(it) }",
        "listOf(1, 2, 3).filter { it < 3 }",
        "listOf(1, 2, 3).filterNot { it > 3 }",
        "listOf(1, 2, 3).first { it == 3 }",
        "listOf(1, 2, 3).firstOrNull { it == 3 }",
        "listOf(1, 2, 3).count { it == 3 }",
        "listOf(1, 2, 3).sumOf { it }",
        "listOf(1, 2, 3).forEachIndexed { i, x -> x }",
        "listOf(1, 2, 3).joinToString { it.toString() }",
        "listOf(1, 2, 3).sortedBy { it }",
        "listOf(1, 2, 3).groupBy { it }",
        "listOf(1, 2, 3).associateBy { it }",
        "listOf(1, 2, 3).partition { it < 3 }",
        "listOf(1, 2, 3).fold(0) { a, x -> x }",
        "listOf(1, 2, 3).takeWhile { it < 3 }",
        "listOf(1, 2, 3).asSequence().map { it }.toList()",
        "listOf(1, 2, 3).asSequence().filter { it < 3 }.toList()",
        "listOf(1, 2, 3).asSequence().takeWhile { it < 3 }.toList()",
        "listOf(1, 2, 3).asSequence().first { it == 3 }",
        "2.let { it }",
        "2.also { it }",
        "2.takeIf { it > 5 }",
        "2.takeUnless { it > 5 }",
        "2.run { this }",
        "2.apply { this }",
        "with(2) { this }",
        "repeat(3) { it }",
    ];
    for src in calls {
        let mut h = Fake::new();
        h.ret_on = Some(2);
        let stmts = parse_expr(src);
        let sc = h.scope(None, None);
        let mut res = Ok(Value::Unit);
        for s in &stmts {
            res = h.stmt(s, &sc);
            if res.is_err() {
                break;
            }
        }
        assert!(matches!(res, Err(Unwind::Return { frame: 99, .. })), "{src}: the Return unwind did not come through ({})", if res.is_ok() { "it returned a value" } else { "another unwind" });
    }
}
