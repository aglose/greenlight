//! detekt `OutdatedDocumentation` (comments).
//!
//! detekt source: detekt-rules-comments/src/main/kotlin/dev/detekt/rules/comments/OutdatedDocumentation.kt
//! Default options: {"matchTypeParameters": true, "matchDeclarationsOrder": true, "allowParamOnConstructorProperties": false, "exhaustive": true}

use super::undocumented_public_class::{modifiers, report_at_name, M_INTERNAL, M_OVERRIDE, M_PRIVATE};
use crate::kotlin::kdoc;
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "OutdatedDocumentation",
    origin: Origin::Detekt,
    set: "comments",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum DType {
    Param,
    TypedParam,
    Property,
    Any,
}

impl DType {
    /// `DeclarationType.name.toLowerCaseAsciiOnly()`.
    fn display(self) -> &'static str {
        match self {
            DType::Param => "param",
            DType::TypedParam => "typed_param",
            DType::Property => "property",
            DType::Any => "any",
        }
    }
}

type Decl<'a> = (&'a [u8], DType);

pub struct Rule {
    match_type_parameters: bool,
    match_declarations_order: bool,
    allow_param_on_constructor_properties: bool,
    exhaustive: bool,
    alpha5: bool,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { match_type_parameters: true, match_declarations_order: true, allow_param_on_constructor_properties: false, exhaustive: true, alpha5: false };
        r.configure(&RuleConfig::empty());
        r
    }
}

/// The lines of a text as Kotlin's `lineSequence()` splits it: at `\r\n`, `\n` or `\r`.
fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let t = rest?;
        match t.iter().position(|&b| b == b'\n' || b == b'\r') {
            Some(p) => {
                let skip = if t[p] == b'\r' && t.get(p + 1) == Some(&b'\n') { 2 } else { 1 };
                rest = Some(&t[p + skip..]);
                Some(&t[..p])
            }
            None => {
                rest = None;
                Some(t)
            }
        }
    })
}

/// Kotlin's `trim()`: `Char.isWhitespace`, not Rust's notion of white space.
fn trim(t: &[u8]) -> &[u8] {
    std::str::from_utf8(t).map(|s| s.trim_matches(crate::java::kotlin_is_whitespace).as_bytes()).unwrap_or(t)
}

/// detekt's `swallowedTagRegex`, `^@(param|property)\s+\[?([^\s\[\]]+)]?`, on one line: the
/// tag's kind and its subject.
fn swallowed_tag(line: &[u8]) -> Option<Decl<'_>> {
    let (rest, ty) = if let Some(r) = line.strip_prefix(b"@param") {
        (r, DType::Param)
    } else if let Some(r) = line.strip_prefix(b"@property") {
        (r, DType::Property)
    } else {
        return None;
    };
    // Java's `\s`: space, tab, line feed, vertical tab, form feed, carriage return.
    let is_space = |b: u8| matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r');
    let ws = rest.iter().take_while(|&&b| is_space(b)).count();
    if ws == 0 {
        return None;
    }
    let mut rest = &rest[ws..];
    if rest.first() == Some(&b'[') {
        // `\[?` gives the bracket back if no name follows it, and then the name cannot start
        // with it either: no match both ways.
        rest = &rest[1..];
    }
    let n = rest.iter().take_while(|&&b| !is_space(b) && b != b'[' && b != b']').count();
    (n > 0).then(|| (&rest[..n], ty))
}

impl Rule {
    /// `getDocDeclarations`: what the doc comment's `@param` and `@property` tags name, in order.
    fn doc_declarations<'a>(&self, f: &KtFile<'a>, doc: usize, out: &mut Vec<Decl<'a>>) {
        let c = f.lexed.comments[doc];
        kdoc::for_each_tag(f.src, c.start, c.end, |tag| {
            if let Some(subject) = tag.subject {
                if kdoc::is_known_tag(tag.name, b"param") {
                    out.push((subject, DType::Param));
                } else if kdoc::is_known_tag(tag.name, b"property") {
                    out.push((subject, DType::Property));
                }
            }
            if self.alpha5 {
                return;
            }
            // `findSwallowedDeclarations`: a line of the tag's text that itself looks like a
            // `@param` or `@property` tag (the lexer did not make it one: it is inside an
            // unclosed code span, or has no leading asterisk) counts as one, unless it is
            // inside a fenced code block.
            let mut fenced = false;
            for line in lines(tag.text).skip(1) {
                let line = std::str::from_utf8(line).map(|s| s.trim_start_matches(crate::java::kotlin_is_whitespace).as_bytes()).unwrap_or(line);
                let line = trim(line.strip_prefix(b"*").unwrap_or(line));
                if line.starts_with(b"```") {
                    fenced = !fenced;
                    continue;
                }
                if fenced {
                    continue;
                }
                if let Some(d) = swallowed_tag(line) {
                    out.push(d);
                }
            }
        });
    }

    /// `getDeclarationsForValueParameters`, for a primary (`primary`) or secondary constructor.
    /// An `override` parameter is skipped unless `overrides` (detekt 2.0.0-alpha.5 keeps it).
    fn constructor_declarations<'a>(&self, f: &KtFile<'a>, ctor: u32, primary: bool, overrides: bool, out: &mut Vec<Decl<'a>>) {
        for p in value_params(f, ctor) {
            let m = modifiers(f, p);
            if !overrides && m & M_OVERRIDE != 0 {
                continue;
            }
            let Some(name) = f.name(p) else { continue };
            let property = primary && m & M_PRIVATE == 0 && (f.own_token(p, T::Val).is_some() || f.own_token(p, T::Var).is_some());
            let ty = if !property {
                DType::Param
            } else if self.allow_param_on_constructor_properties {
                DType::Any
            } else {
                DType::Property
            };
            out.push((name, ty));
        }
    }

    fn type_parameters<'a>(&self, f: &KtFile<'a>, decl: u32, out: &mut Vec<Decl<'a>>) {
        if !self.match_type_parameters {
            return;
        }
        if let Some(list) = f.tree.child(decl, K::TypeParameterList) {
            for tp in f.tree.children(list) {
                if f.tree.k(tp) == K::TypeParameter {
                    if let Some(name) = f.name(tp) {
                        out.push((name, DType::TypedParam));
                    }
                }
            }
        }
    }

    /// `getDeclarationsMismatches`: one message per problem.
    fn mismatches(&self, doc: &[Decl], element: &[Decl], mut report: impl FnMut(String)) {
        let in_element = |d: &Decl| element.iter().any(|e| e.0 == d.0);
        let in_doc = |e: &Decl| doc.iter().any(|d| d.0 == e.0);
        for d in doc.iter().filter(|d| !in_element(d)) {
            report(format!("@{} {} doesn't have corresponding public declaration.", d.1.display(), String::from_utf8_lossy(d.0)));
        }
        if self.exhaustive {
            for e in element.iter().filter(|e| !in_doc(e)) {
                report(format!("Documentation of {} is missing.", String::from_utf8_lossy(e.0)));
            }
        }
        let mut doc_present: Vec<&Decl> = doc.iter().filter(|d| in_element(d)).collect();
        let mut element_present: Vec<&Decl> = element.iter().filter(|e| in_doc(e)).collect();
        if !self.match_declarations_order {
            doc_present.sort_by(|a, b| a.0.cmp(b.0));
            element_present.sort_by(|a, b| a.0.cmp(b.0));
        }
        // `zip` stops at the shorter list.
        let pairs = doc_present.iter().zip(element_present.iter());
        if !pairs.clone().all(|(d, e)| d.0 == e.0) {
            report("Documentation elements order is mismatched with declaration.".to_string());
            return;
        }
        for (d, e) in pairs {
            let matches = e.1 == DType::Any || if d.1 == DType::Param { matches!(e.1, DType::Param | DType::TypedParam) } else { d.1 == e.1 };
            if !matches {
                report(format!(
                    "@{} {} type doesn't match corresponding declaration of type {}.",
                    d.1.display(),
                    String::from_utf8_lossy(d.0),
                    e.1.display()
                ));
            }
        }
    }
}

/// detekt 2.0.0-alpha.5's rule, before it was rewritten to report every mismatch on its own: one
/// finding for a declaration, naming the first kind of mismatch found. A type parameter is a
/// plain `@param`, an `override` constructor property is a declaration like any other, and a
/// tag the lexer swallowed is not looked for.
impl Rule {
    /// `findMismatchReason`.
    fn alpha5_reason(&self, doc: &[Decl], element: &[Decl]) -> Option<String> {
        let matches = |d: &Decl, e: &Decl| e.0 == d.0 && (e.1 == DType::Any || e.1 == d.1);
        let names = |ds: &[&Decl]| ds.iter().map(|d| format!("'{}'", String::from_utf8_lossy(d.0))).collect::<Vec<_>>().join(", ");
        let invalid: Vec<&Decl> = doc.iter().filter(|d| !element.iter().any(|e| matches(d, e))).collect();
        if !invalid.is_empty() {
            return Some(format!("documented parameters {} are not present in the declaration", names(&invalid)));
        }
        if self.match_declarations_order {
            // `indexOfFirst`, then `zipWithNext().any { (a, b) -> a >= b }`. Every documented
            // name has a match here, so no index is -1.
            let index: Vec<usize> = doc.iter().filter_map(|d| element.iter().position(|e| matches(d, e))).collect();
            if index.windows(2).any(|w| w[0] >= w[1]) {
                return Some("order of documented parameters does not match the declaration order".to_string());
            }
        }
        if self.exhaustive && doc.len() != element.len() {
            let undocumented: Vec<&Decl> = element.iter().filter(|e| !doc.iter().any(|d| matches(d, e))).collect();
            if !undocumented.is_empty() {
                return Some(format!("parameters {} are not documented", names(&undocumented)));
            }
        }
        None
    }

    fn alpha5_node<'a>(&self, f: &KtFile<'a>, n: u32, doc: &[Decl<'a>], out: &mut Sink) {
        let tree = f.tree;
        let mut element: Vec<Decl<'a>> = Vec::new();
        // `toParamOrNull`: a type parameter is documented with `@param`.
        let type_parameters = |element: &mut Vec<Decl<'a>>| {
            self.type_parameters(f, n, element);
            for e in element.iter_mut() {
                e.1 = DType::Param;
            }
        };
        let mut owner = n;
        let reason = match tree.k(n) {
            K::Fun => {
                type_parameters(&mut element);
                element.extend(value_params(f, n).filter_map(|p| f.name(p)).map(|name| (name, DType::Param)));
                self.alpha5_reason(doc, &element)
            }
            K::SecondaryConstructor => {
                // `KtConstructor.getName()` is the name of the class it is in.
                if let Some(class) = tree.parent_of(n).and_then(|b| if tree.k(b) == K::ClassBody { tree.parent_of(b) } else { Some(b) }) {
                    owner = class;
                }
                self.constructor_declarations(f, n, false, true, &mut element);
                self.alpha5_reason(doc, &element)
            }
            _ => {
                type_parameters(&mut element);
                let ctor = tree.child(n, K::PrimaryConstructor);
                if let Some(ctor) = ctor {
                    self.constructor_declarations(f, ctor, true, true, &mut element);
                }
                let reason = self.alpha5_reason(doc, &element);
                // A constructor that is not part of the public API: reported only when the
                // comment is outdated without its parameters too (with the reason found first).
                if reason.is_some() && ctor.is_some_and(|c| modifiers(f, c) & (M_INTERNAL | M_PRIVATE) != 0) {
                    element.retain(|e| e.1 != DType::Param);
                    if self.alpha5_reason(doc, &element).is_none() {
                        return;
                    }
                }
                reason
            }
        };
        if let Some(reason) = reason {
            // `nameAsSafeName`
            let name = f.name(owner).map_or("<no name provided>".into(), String::from_utf8_lossy);
            report_at_name(f, n, out, format!("Documentation of {name} is outdated: {reason}"));
        }
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.match_type_parameters = cfg.bool("matchTypeParameters", true);
        self.match_declarations_order = cfg.bool("matchDeclarationsOrder", true);
        self.allow_param_on_constructor_properties = cfg.bool("allowParamOnConstructorProperties", false);
        self.exhaustive = cfg.bool("exhaustive", true);
        self.alpha5 = cfg.detekt_version.is_pre_alpha7();
    }

    // `visitClass` is also called for enum entries (`KtEnumEntry` is a `KtClass`).
    fn kinds(&self) -> &'static [K] {
        &[K::Class, K::EnumEntry, K::SecondaryConstructor, K::Fun]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        let Some(ci) = doc_comment(f, n) else { return };
        // Nothing to compare unless the comment has a `@param` or `@property` (the tag names
        // are matched whatever their case).
        let c = f.lexed.comments[ci];
        let text = &f.src[c.start as usize..c.end as usize];
        if !text.windows(2).any(|w| w[0] == b'@' && (w[1] | 0x20) == b'p') {
            return;
        }
        let mut doc: Vec<Decl> = Vec::new();
        self.doc_declarations(f, ci, &mut doc);
        if doc.is_empty() {
            return;
        }
        if self.alpha5 {
            return self.alpha5_node(f, n, &doc, out);
        }

        let tree = f.tree;
        let mut element: Vec<Decl> = Vec::new();
        match tree.k(n) {
            K::Fun => {
                self.type_parameters(f, n, &mut element);
                element.extend(value_params(f, n).filter_map(|p| f.name(p)).map(|name| (name, DType::Param)));
            }
            K::SecondaryConstructor => self.constructor_declarations(f, n, false, false, &mut element),
            _ => {
                let ctor = tree.child(n, K::PrimaryConstructor);
                if let Some(ctor) = ctor {
                    // A documented name that is an `override` constructor property is ignored.
                    doc.retain(|d| !value_params(f, ctor).any(|p| f.name(p) == Some(d.0) && modifiers(f, p) & M_OVERRIDE != 0));
                    if doc.is_empty() {
                        return;
                    }
                }
                self.type_parameters(f, n, &mut element);
                if let Some(ctor) = ctor {
                    self.constructor_declarations(f, ctor, true, false, &mut element);
                }
                // Only properties can be documented when the constructor is not part of the
                // public API (or there is none).
                if ctor.map_or(true, |c| modifiers(f, c) & (M_INTERNAL | M_PRIVATE) != 0) {
                    element.retain(|e| e.1 != DType::Param);
                }
            }
        }
        self.mismatches(&doc, &element, |msg| report_at_name(f, n, out, msg));
    }
}

#[cfg(test)]
mod tests {
    /// Differential test against the compiler's own `KDocLexer`: `KDOC_CASES` names a file of
    /// doc comments separated by lines of `\u{1}`, `KDOC_DUMP` the file to write the tokens to.
    #[test]
    fn dump_kdoc_tokens() {
        let (Ok(cases), Ok(dump)) = (std::env::var("KDOC_CASES"), std::env::var("KDOC_DUMP")) else { println!("kdoc cases: skipped (KDOC_CASES and KDOC_DUMP, files made with a JVM, are not set)"); return };
        let src = std::fs::read(cases).unwrap();
        let mut out = String::new();
        for (i, case) in src.split(|&b| b == 1).enumerate() {
            out.push_str(&format!("# {i}\n"));
            crate::kotlin::kdoc::dump(case, &mut out);
        }
        std::fs::write(dump, out).unwrap();
    }
}
