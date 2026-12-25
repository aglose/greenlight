//! Types: the representation (the library reader's `Ty`), helpers over it, and a parser for a
//! type's source text.

pub use crate::classpath::{Null, Ty, TyArg, Variance};

pub fn cls(fq: &str) -> Ty {
    Ty::Class { fq: fq.into(), args: Vec::new(), null: Null::NotNull, ext_fn: false, suspend_fn: false, flex_mut: false }
}

pub fn cls_args(fq: &str, args: Vec<Ty>) -> Ty {
    Ty::Class { fq: fq.into(), args: args.into_iter().map(|ty| TyArg { variance: Variance::Inv, ty }).collect(), null: Null::NotNull, ext_fn: false, suspend_fn: false, flex_mut: false }
}

/// The class a type names, if it names one.
pub fn fq_of(t: &Ty) -> Option<&str> {
    match t {
        Ty::Class { fq, .. } => Some(fq),
        _ => None,
    }
}

pub fn is_class(t: &Ty, name: &str) -> bool {
    fq_of(t) == Some(name)
}

pub fn with_null(mut t: Ty, n: Null) -> Ty {
    match &mut t {
        Ty::Class { null, .. } | Ty::Param { null, .. } => *null = n,
        Ty::Unknown => {}
    }
    t
}

/// The type made nullable where `nullable`, otherwise unchanged.
pub fn nullable_if(t: Ty, nullable: bool) -> Ty {
    if nullable {
        with_null(t, Null::Nullable)
    } else {
        t
    }
}

/// A function type's parts: (receiver, parameters, result). `kotlin.FunctionN<P1, …, R>`, with
/// the receiver as the first argument when `ext_fn`.
pub fn fn_parts(t: &Ty) -> Option<(Option<&Ty>, Vec<&Ty>, &Ty)> {
    let Ty::Class { fq, args, ext_fn, .. } = t else { return None };
    if !is_fn_class(fq) || args.is_empty() {
        return None;
    }
    let (ret, rest) = args.split_last()?;
    let mut rest: Vec<&Ty> = rest.iter().map(|a| &a.ty).collect();
    let recv = if *ext_fn && !rest.is_empty() { Some(rest.remove(0)) } else { None };
    Some((recv, rest, &ret.ty))
}

pub fn is_fn_class(fq: &str) -> bool {
    for p in ["kotlin.Function", "kotlin.SuspendFunction", "kotlin.coroutines.SuspendFunction", "kotlin.reflect.KFunction", "kotlin.reflect.KSuspendFunction", "kotlin.jvm.functions.Function"] {
        if let Some(n) = fq.strip_prefix(p) {
            if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
                return true;
            }
        }
    }
    false
}

/// A substitution of type parameters by name.
pub type Env = Vec<(std::sync::Arc<str>, Ty)>;

pub fn subst(t: &Ty, env: &Env) -> Ty {
    if env.is_empty() {
        return t.clone();
    }
    match t {
        Ty::Unknown => Ty::Unknown,
        Ty::Param { name, null } => match env.iter().find(|(n, _)| n == name) {
            Some((_, to)) => match (null, to) {
                (Null::Nullable, _) => with_null(to.clone(), Null::Nullable),
                _ => to.clone(),
            },
            None => t.clone(),
        },
        Ty::Class { args, .. } if args.is_empty() => t.clone(),
        Ty::Class { fq, args, null, ext_fn, suspend_fn, flex_mut } => Ty::Class {
            fq: fq.clone(),
            args: args.iter().map(|a| TyArg { variance: a.variance, ty: subst(&a.ty, env) }).collect(),
            null: *null,
            ext_fn: *ext_fn,
            suspend_fn: *suspend_fn,
            flex_mut: *flex_mut,
        },
    }
}

/// Type parameters nothing bound become unknown: the answer does not depend on them, or is not
/// known.
pub fn erase_params(t: &Ty) -> Ty {
    match t {
        Ty::Param { .. } | Ty::Unknown => Ty::Unknown,
        Ty::Class { fq, args, null, ext_fn, suspend_fn, flex_mut } => Ty::Class {
            fq: fq.clone(),
            args: args.iter().map(|a| TyArg { variance: a.variance, ty: erase_params(&a.ty) }).collect(),
            null: *null,
            ext_fn: *ext_fn,
            suspend_fn: *suspend_fn,
            flex_mut: *flex_mut,
        },
    }
}

/// Substitutes `env` into `t` and replaces any `Ty::Param` that was NOT bound in `env` with
/// `Ty::Unknown`, while preserving caller-scoped `Ty::Param` values substituted in from `env`.
pub fn subst_erase_unbound(t: &Ty, env: &Env) -> Ty {
    match t {
        Ty::Param { name, null } => match env.iter().find(|(n, _)| n == name) {
            Some((_, v)) => {
                if *null == Null::Nullable {
                    with_null(v.clone(), Null::Nullable)
                } else {
                    v.clone()
                }
            }
            None => Ty::Unknown,
        },
        Ty::Unknown => Ty::Unknown,
        Ty::Class { fq, args, null, ext_fn, suspend_fn, flex_mut } => Ty::Class {
            fq: fq.clone(),
            args: args.iter().map(|a| TyArg { variance: a.variance, ty: subst_erase_unbound(&a.ty, env) }).collect(),
            null: *null,
            ext_fn: *ext_fn,
            suspend_fn: *suspend_fn,
            flex_mut: *flex_mut,
        },
    }
}

/// A type as written, before its names are resolved.
#[derive(Debug, Clone, PartialEq)]
pub enum TExpr {
    /// `a.b.C<X>?`: the name's segments, the type arguments of the last with their use-site
    /// variance (`*` is `Variance::Star` with `TExpr::Unknown`), nullable or not.
    User { segs: Vec<String>, args: Vec<(Variance, TExpr)>, null: bool },
    Fun { recv: Option<Box<TExpr>>, params: Vec<TExpr>, ret: Box<TExpr>, null: bool, suspend: bool },
    /// `*`, `dynamic`, or something this parser does not read.
    Unknown,
}

pub fn parse_type(src: &str) -> TExpr {
    let mut p = P { s: src.as_bytes(), i: 0 };
    let t = p.ty();
    p.ws();
    if p.i < p.s.len() {
        return TExpr::Unknown;
    }
    t
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        loop {
            while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
                self.i += 1;
            }
            if self.s[self.i..].starts_with(b"//") {
                while self.i < self.s.len() && self.s[self.i] != b'\n' {
                    self.i += 1;
                }
            } else if self.s[self.i..].starts_with(b"/*") {
                match self.s[self.i + 2..].windows(2).position(|w| w == b"*/") {
                    Some(e) => self.i += e + 4,
                    None => self.i = self.s.len(),
                }
            } else {
                return;
            }
        }
    }

    fn peek(&mut self) -> u8 {
        self.ws();
        self.s.get(self.i).copied().unwrap_or(0)
    }

    fn eat(&mut self, t: &[u8]) -> bool {
        self.ws();
        if self.s[self.i..].starts_with(t) {
            self.i += t.len();
            true
        } else {
            false
        }
    }

    fn ident(&mut self) -> Option<String> {
        self.ws();
        if self.s.get(self.i) == Some(&b'`') {
            let start = self.i + 1;
            let end = self.s[start..].iter().position(|&b| b == b'`')? + start;
            self.i = end + 1;
            return Some(String::from_utf8_lossy(&self.s[start..end]).into_owned());
        }
        let start = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_' || self.s[self.i] >= 0x80) {
            self.i += 1;
        }
        if self.i == start {
            None
        } else {
            Some(String::from_utf8_lossy(&self.s[start..self.i]).into_owned())
        }
    }

    /// A word, if it is next and stands alone (`suspend`, `in`, `out`).
    fn keyword(&mut self, w: &[u8]) -> bool {
        self.ws();
        let end = self.i + w.len();
        if self.s[self.i..].starts_with(w) && !self.s.get(end).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') {
            self.i = end;
            true
        } else {
            false
        }
    }

    fn balanced(&mut self, open: u8, close: u8) {
        let mut depth = 0;
        while self.i < self.s.len() {
            let b = self.s[self.i];
            self.i += 1;
            if b == open {
                depth += 1;
            } else if b == close {
                depth -= 1;
                if depth == 0 {
                    return;
                }
            }
        }
    }

    fn ty(&mut self) -> TExpr {
        // Annotations and modifiers before the type.
        let mut suspend = false;
        // `@ExtensionFunctionType Function1<A, B>` is `A.() -> B`: left unknown.
        let mut extends = false;
        loop {
            if self.peek() == b'@' {
                self.i += 1;
                while let Some(name) = self.ident() {
                    extends |= name == "ExtensionFunctionType";
                    if self.s.get(self.i) != Some(&b'.') {
                        break;
                    }
                    self.i += 1;
                }
                if self.s.get(self.i) == Some(&b':') {
                    // A use-site target: `@receiver:Ann`.
                    self.i += 1;
                    while self.ident().is_some() && self.s.get(self.i) == Some(&b'.') {
                        self.i += 1;
                    }
                }
                if self.s.get(self.i) == Some(&b'(') {
                    self.balanced(b'(', b')');
                }
            } else if self.keyword(b"suspend") {
                suspend = true;
            } else {
                break;
            }
        }
        let mut t = self.primary(suspend);
        // `T & Any`: T, not null.
        if self.peek() == b'&' {
            self.i += 1;
            let _ = self.ty();
            if let TExpr::User { null, .. } = &mut t {
                *null = false;
            }
        }
        if extends {
            return TExpr::Unknown;
        }
        t
    }

    fn paren_list(&mut self) -> Vec<TExpr> {
        // After `(`: `[name :] type`, comma separated, up to `)`.
        let mut items = Vec::new();
        loop {
            if self.eat(b")") {
                break;
            }
            let save = self.i;
            if self.ident().is_some() && self.peek() == b':' && self.s.get(self.i + 1) != Some(&b':') {
                self.i += 1;
            } else {
                self.i = save;
            }
            items.push(self.ty());
            if !self.eat(b",") {
                if !self.eat(b")") {
                    self.i = self.s.len();
                    return vec![TExpr::Unknown];
                }
                break;
            }
        }
        items
    }

    fn nullable(&mut self) -> bool {
        let mut null = false;
        while self.peek() == b'?' && self.s.get(self.i + 1) != Some(&b'.') || (self.peek() == b'?' && self.s.get(self.i + 1) == Some(&b'.') && self.s.get(self.i + 2) == Some(&b'(')) {
            self.i += 1;
            null = true;
        }
        null
    }

    fn primary(&mut self, suspend: bool) -> TExpr {
        if self.eat(b"(") {
            let mut items = self.paren_list();
            if self.eat(b"->") {
                let ret = self.ty();
                return TExpr::Fun { recv: None, params: items, ret: Box::new(ret), null: false, suspend };
            }
            // A type in parentheses: `(A)`, `((A) -> B)?`.
            if items.len() != 1 {
                return TExpr::Unknown;
            }
            let mut inner = items.pop().unwrap();
            let null = self.nullable();
            match &mut inner {
                TExpr::User { null: n, .. } | TExpr::Fun { null: n, .. } => *n |= null,
                TExpr::Unknown => {}
            }
            if self.peek() == b'.' {
                // `(A).(B) -> C`: a receiver in parentheses.
                self.i += 1;
                if self.eat(b"(") {
                    let params = self.paren_list();
                    if self.eat(b"->") {
                        let ret = self.ty();
                        return TExpr::Fun { recv: Some(Box::new(inner)), params, ret: Box::new(ret), null: false, suspend };
                    }
                }
                return TExpr::Unknown;
            }
            return inner;
        }
        if self.peek() == b'*' {
            self.i += 1;
            return TExpr::Unknown;
        }
        let mut segs = Vec::new();
        let mut args = Vec::new();
        loop {
            let Some(id) = self.ident() else { return TExpr::Unknown };
            if id == "dynamic" && segs.is_empty() {
                return TExpr::Unknown;
            }
            segs.push(id);
            args.clear();
            if self.peek() == b'<' {
                self.i += 1;
                loop {
                    if self.eat(b">") {
                        break;
                    }
                    if self.eat(b"*") {
                        args.push((Variance::Star, TExpr::Unknown));
                    } else {
                        let v = if self.keyword(b"in") {
                            Variance::In
                        } else if self.keyword(b"out") {
                            Variance::Out
                        } else {
                            Variance::Inv
                        };
                        args.push((v, self.ty()));
                    }
                    if !self.eat(b",") {
                        if !self.eat(b">") {
                            return TExpr::Unknown;
                        }
                        break;
                    }
                }
            }
            let null = self.nullable();
            if self.peek() == b'.' {
                self.i += 1;
                if self.eat(b"(") {
                    // `A.(B) -> C`.
                    let recv = TExpr::User { segs, args, null };
                    let params = self.paren_list();
                    if !self.eat(b"->") {
                        return TExpr::Unknown;
                    }
                    let ret = self.ty();
                    return TExpr::Fun { recv: Some(Box::new(recv)), params, ret: Box::new(ret), null: false, suspend };
                }
                if null {
                    return TExpr::Unknown;
                }
                continue;
            }
            return TExpr::User { segs, args, null };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(name: &str) -> TExpr {
        TExpr::User { segs: name.split('.').map(String::from).collect(), args: vec![], null: false }
    }

    #[test]
    fn parses_types() {
        assert_eq!(parse_type("Int"), user("Int"));
        assert_eq!(parse_type("a.b.C?"), TExpr::User { segs: vec!["a".into(), "b".into(), "C".into()], args: vec![], null: true });
        assert_eq!(parse_type("List<out String>"), TExpr::User { segs: vec!["List".into()], args: vec![(Variance::Out, user("String"))], null: false });
        assert_eq!(parse_type("Map<K, *>"), TExpr::User { segs: vec!["Map".into()], args: vec![(Variance::Inv, user("K")), (Variance::Star, TExpr::Unknown)], null: false });
        assert_eq!(parse_type("Array<in Int>"), TExpr::User { segs: vec!["Array".into()], args: vec![(Variance::In, user("Int"))], null: false });
        assert_eq!(parse_type("(Int, b: String) -> Unit"), TExpr::Fun { recv: None, params: vec![user("Int"), user("String")], ret: Box::new(user("Unit")), null: false, suspend: false });
        assert_eq!(parse_type("suspend T.() -> R"), TExpr::Fun { recv: Some(Box::new(user("T"))), params: vec![], ret: Box::new(user("R")), null: false, suspend: true });
        assert_eq!(parse_type("((Int) -> Unit)?"), TExpr::Fun { recv: None, params: vec![user("Int")], ret: Box::new(user("Unit")), null: true, suspend: false });
        assert_eq!(parse_type("@Composable () -> Unit"), TExpr::Fun { recv: None, params: vec![], ret: Box::new(user("Unit")), null: false, suspend: false });
        assert_eq!(parse_type("A?.(B) -> C"), TExpr::Fun { recv: Some(Box::new(TExpr::User { segs: vec!["A".into()], args: vec![], null: true })), params: vec![user("B")], ret: Box::new(user("C")), null: false, suspend: false });
        assert_eq!(parse_type("T & Any"), user("T"));
        assert_eq!(parse_type("dynamic"), TExpr::Unknown);
    }
}
