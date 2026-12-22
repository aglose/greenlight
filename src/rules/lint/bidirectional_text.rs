//! lint's `BidirectionalTextDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/BidirectionalTextDetector.kt`.
//! Issues:
//! - BidiSpoofing: Bidirectional text spoofing (kotlin-syntactic)
//!
//! lint looks at every comment of a Java or Kotlin file (`UFile.allCommentsInFile`) and at every
//! string literal UAST visits, and reports one whose text leaves a bidirectional embedding,
//! override or isolate open at its end (or before a line break). Ported for Kotlin; Java sources
//! are not parsed by greenlight.
//!
//! What lint sees, and so what this port reproduces:
//! - Comments: line and block comments; not KDoc (a `KDoc` is not among `allCommentsInFile`).
//! - Strings: each `ULiteralExpression` of Kotlin UAST is one *token* of a string template, not
//!   the whole template: the lexer cuts the literal text at every line break, `"` and `\` of a raw
//!   string and at every lone `$`, so `"""a<LRI>` / `b"""` (a line break between) are two literals. Each is reported at its
//!   own start.
//! - Annotation arguments on a member or top-level property are visited only when the annotation
//!   lands on the JVM field or an accessor (`UElementVisitor.visitField` revisits only the
//!   annotations with no use site or `@property:`, and then only as `UAnnotation`s, not their
//!   arguments). Which of the two an annotation with no use site lands on depends on its
//!   declaration's `@Target`, which is not in the source; those are left out.
//! - UAST visits some code twice (see [`uast_visits`]), and lint reports it twice.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static BIDI_SPOOFING: RuleMeta = RuleMeta {
    id: "BidiSpoofing",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&BIDI_SPOOFING];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::StringTemplate]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        let (s, e) = f.span(n);
        // Every character the check counts is U+202A..U+202E or U+2066..U+2069: E2 80/81 xx.
        if !f.src[s as usize..e as usize].contains(&0xE2) {
            return;
        }
        // Each literal token of a template (`LiteralStringEntry`: the lexer ends one at a line
        // break, `"` and `\` of a raw string and at a lone `$`) is a literal of its own in UAST,
        // reported at its start. Escapes and `$name` hold no bidirectional character.
        let mut pieces: Vec<u32> = Vec::new();
        for c in f.tree.children(n) {
            if f.tree.k(c) == K::LiteralStringEntry {
                let (cs, ce) = f.span(c);
                if unterminated(&f.src[cs as usize..ce as usize]) {
                    pieces.push(cs);
                }
            }
        }
        if pieces.is_empty() {
            return;
        }
        let times = uast_times(f, n);
        for off in pieces {
            for _ in 0..times {
                out.report(&BIDI_SPOOFING, n, off, "String contains misleading Unicode bidirectional text");
            }
        }
    }

    fn wants_kt_file(&self) -> bool {
        true
    }

    fn kt_file(&self, f: &KtFile, out: &mut Sink) {
        for c in &f.lexed.comments {
            if c.kind == CommentKind::KDoc {
                continue;
            }
            let mut text = &f.src[c.start as usize..c.end as usize];
            // lint reads the file with its line breaks made `\n`: a line comment's trailing `\r`
            // is not part of its text.
            if c.kind == CommentKind::Line && text.last() == Some(&b'\r') {
                text = &text[..text.len() - 1];
            }
            if text.contains(&0xE2) && unterminated(text) {
                let node = comment_owner(f, c.start);
                out.report(&BIDI_SPOOFING, node, c.start, "Comment contains misleading Unicode bidirectional text");
            }
        }
    }
}

/// `containsUnterminatedBidiSegment`, over UTF-8.
fn unterminated(s: &[u8]) -> bool {
    let (mut embedding, mut isolate) = (0u32, 0u32);
    let mut i = 0;
    while i < s.len() {
        let b = s[i];
        match b {
            b'\n' | b'\r' | 0x0B | 0x0C => {
                embedding = 0;
                isolate = 0;
            }
            // U+0085 NEL
            0xC2 if s.get(i + 1) == Some(&0x85) => {
                embedding = 0;
                isolate = 0;
                i += 1;
            }
            0xE2 if i + 2 < s.len() => {
                match (s[i + 1], s[i + 2]) {
                    // LS, PS
                    (0x80, 0xA8) | (0x80, 0xA9) => {
                        embedding = 0;
                        isolate = 0;
                    }
                    // LRE, RLE, LRO, RLO
                    (0x80, 0xAA) | (0x80, 0xAB) | (0x80, 0xAD) | (0x80, 0xAE) => embedding += 1,
                    // PDF
                    (0x80, 0xAC) => embedding = embedding.saturating_sub(1),
                    // LRI, RLI, FSI
                    (0x81, 0xA6) | (0x81, 0xA7) | (0x81, 0xA8) => isolate += 1,
                    // PDI
                    (0x81, 0xA9) => isolate = isolate.saturating_sub(1),
                    _ => {}
                }
                i += 2;
            }
            _ => {}
        }
        i += 1;
    }
    embedding + isolate > 0
}

/// The innermost node whose span holds a comment, for suppression (`u32::MAX` at the top).
fn comment_owner(f: &KtFile, off: u32) -> u32 {
    let mut n = 0u32;
    if f.tree.len() == 0 {
        return u32::MAX;
    }
    'down: loop {
        for c in f.tree.children(n) {
            let (s, e) = f.span(c);
            if s <= off && off < e {
                n = c;
                continue 'down;
            }
        }
        return n;
    }
}

/// How many times lint's UAST walk reaches the expression `n`: 0 where UAST does not go, else
/// [`uast_visits`] times the number of JVM elements an annotation around `n` lands on.
///
/// Not in the UAST tree: annotations on a type, a type alias or a type parameter, and a value
/// class's `init` blocks. The arguments of an annotation on a property are visited once for each
/// JVM element UAST visits that the annotation lands on: the field or an accessor (`@field:`,
/// `@get:`, …), a constructor parameter (`@param:`), not the Kotlin property (`@property:`). With
/// no use site the annotation class's `@Target` decides (Kotlin 2's rule: a constructor's
/// `val` parameter gets the parameter target if applicable and also the property, or the field
/// when only that applies); when the class is not declared in this file greenlight cannot tell, and
/// counts 0 (never reporting what lint may not).
pub(super) fn uast_times(f: &KtFile, n: u32) -> u32 {
    match annotation_visits(f, n) {
        0 => 0,
        a => a * uast_visits(f, n),
    }
}

fn annotation_visits(f: &KtFile, n: u32) -> u32 {
    // The outermost annotation entry (or `@[…]` group) the node is in, and the outermost entry.
    let mut ann = None;
    let mut entry = None;
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::AnnotationEntry => {
                ann = Some(a);
                entry = Some(a);
            }
            K::Annotation => ann = Some(a),
            K::TypeReference if ann.is_some() => return 0,
            _ => {}
        }
        p = f.tree.parent_of(a);
    }
    let Some(ann) = ann else {
        // The `init` blocks of a value class are not in UAST.
        let init = f.tree.ancestor(n, &[K::ClassInitializer]);
        let class = init.and_then(|i| f.tree.parent_of(i)).and_then(|b| f.tree.parent_of(b));
        return u32::from(!class.is_some_and(|c| f.tree.k(c) == K::Class && f.has_modifier(c, Soft::Value)));
    };
    let Some(list) = f.tree.parent_of(ann) else { return 1 };
    if f.tree.k(list) != K::ModifierList {
        // A file annotation, an annotated expression.
        return 1;
    }
    let Some(decl) = f.tree.parent_of(list) else { return 1 };
    let target = use_site(f, ann);
    let ctor_property = f.tree.k(decl) == K::ValueParameter
        && (f.own_token(decl, T::Val).is_some() || f.own_token(decl, T::Var).is_some())
        && f.tree.parent_of(decl).and_then(|l| f.tree.parent_of(l)).is_some_and(|c| f.tree.k(c) == K::PrimaryConstructor);
    match f.tree.k(decl) {
        K::TypeAlias | K::TypeParameter => 0,
        K::Property | K::ValueParameter if (f.tree.k(decl) == K::Property && !is_local(f, decl)) || ctor_property => match target {
            Some(Soft::Property) => 0,
            Some(_) => 1,
            None => {
                let Some(t) = entry.and_then(|e| annotation_targets(f, e)) else { return 0 };
                let field = u32::from(t & PROPERTY == 0 && t & FIELD != 0);
                if ctor_property {
                    u32::from(t & PARAM != 0) + field
                } else {
                    field
                }
            }
        },
        K::ValueParameter => u32::from(target != Some(Soft::Property)),
        _ => 1,
    }
}

const PARAM: u8 = 1;
const PROPERTY: u8 = 2;
const FIELD: u8 = 4;

/// The targets (of `PARAM`, `PROPERTY`, `FIELD`) of the annotation class an entry names, when that
/// class is declared at the top of this file: its `@Target`, or Kotlin's default targets.
fn annotation_targets(f: &KtFile, entry: u32) -> Option<u8> {
    let ty = f.tree.child(entry, K::TypeReference).and_then(|t| f.tree.child(t, K::UserType))?;
    if f.tree.child(ty, K::UserType).is_some() {
        return None;
    }
    let name = f.text(ty);
    if imported(f, name).is_some() {
        return None;
    }
    let class = f.tree.children(0).find(|&d| f.tree.k(d) == K::Class && f.name(d) == Some(name))?;
    if !f.has_modifier(class, Soft::Annotation) {
        return None;
    }
    let Some(list) = f.tree.child(class, K::ModifierList) else { return Some(PARAM | PROPERTY | FIELD) };
    let target = f.tree.children(list).find(|&e| {
        f.tree.k(e) == K::AnnotationEntry
            && f.tree.child(e, K::TypeReference).is_some_and(|t| f.text(t) == b"Target")
            && imported(f, b"Target").is_none_or(|p| p == b"kotlin.annotation.Target")
    });
    let Some(target) = target else { return Some(PARAM | PROPERTY | FIELD) };
    let mut t = 0;
    for a in value_args(f, target) {
        let e = arg_expression(f, a)?;
        let last = match f.tree.k(e) {
            K::NameRef => e,
            K::DotQualified => f.tree.last_child(e)?,
            _ => return None,
        };
        t |= match f.text(last) {
            b"VALUE_PARAMETER" => PARAM,
            b"PROPERTY" => PROPERTY,
            b"FIELD" => FIELD,
            _ => 0,
        };
    }
    Some(t)
}

/// The use-site target of an annotation entry or `@[…]` group: `field` of `@field:Ann`.
pub(super) fn use_site(f: &KtFile, ann: u32) -> Option<Soft> {
    let r = f.tok_range(ann);
    if r.end - r.start < 3 || f.tok(r.start).kind != T::At {
        return None;
    }
    let name = f.tok(r.start + 1);
    if f.tok(r.start + 2).kind != T::Colon {
        return None;
    }
    match name.soft() {
        s @ (Soft::Field | Soft::Get | Soft::Set | Soft::Setparam | Soft::Delegate | Soft::Property | Soft::Param | Soft::File | Soft::Receiver) => Some(s),
        _ => None,
    }
}

/// How many times lint's UAST walk visits the code at `n`. Kotlin UAST hands some source twice:
/// - the default value of a primary constructor's `val`/`var` parameter (once as the
///   parameter's default, once as the property's initializer), except in value and annotation
///   classes;
/// - the superclass constructor call and the `init` blocks of a class whose primary constructor
///   has parameters that all have defaults: the JVM class gets a second, parameterless
///   constructor, and UAST gives each constructor the same body. Not for a private constructor,
///   an inner, sealed, enum, annotation, value or `expect` class, nor with `@JvmOverloads`
///   (whose overloads lint skips);
/// - the superclass constructor call of an object literal.
///
/// And some not at all: the guard of a `when` branch, and what a call has for a callee where that is
/// not a name (`of(a)(b)`, `{ … }()`), with the receiver in front of it, and a class that is the last
/// statement of a `when` branch's block.
///
/// Every finding of a check that walks UAST is made as many times.
pub(super) fn uast_visits(f: &KtFile, n: u32) -> u32 {
    let mut times = 1;
    let mut child = n;
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::ValueParameter => {
                // In the default value (not the annotations, name or type)?
                if !matches!(f.tree.k(child), K::ModifierList | K::Name | K::TypeReference)
                    && (f.own_token(a, T::Val).is_some() || f.own_token(a, T::Var).is_some())
                {
                    if let Some(class) = f.tree.parent_of(a).and_then(|l| f.tree.parent_of(l)).filter(|&c| f.tree.k(c) == K::PrimaryConstructor).and_then(|c| f.tree.parent_of(c)) {
                        if !f.has_modifier(class, Soft::Value) && !f.has_modifier(class, Soft::Annotation) && !f.has_modifier(class, Soft::Expect) {
                            times *= 2;
                        }
                    }
                }
            }
            K::ClassInitializer => {
                if let Some(class) = f.tree.parent_of(a).and_then(|b| f.tree.parent_of(b)) {
                    if f.tree.k(class) == K::Class && has_no_arg_twin(f, class) {
                        times *= 2;
                    }
                }
            }
            K::SuperTypeCallEntry if f.tree.k(child) == K::ValueArgumentList => {
                if let Some(decl) = f.tree.parent_of(a).and_then(|l| f.tree.parent_of(l)) {
                    match f.tree.k(decl) {
                        K::Class if has_no_arg_twin(f, decl) => times *= 2,
                        K::ObjectDeclaration if f.tree.parent_of(decl).is_some_and(|l| f.tree.k(l) == K::ObjectLiteral) => times *= 2,
                        _ => {}
                    }
                }
            }
            K::WhenGuard => return 0,
            K::Class if ends_when_branch(f, a) => return 0,
            K::Call if f.tree.first_child(a) == Some(child) && f.tree.k(child) != K::NameRef => return 0,
            K::DotQualified | K::SafeQualified if f.tree.first_child(a) == Some(child) => {
                let selector = f.tree.last_child(a).filter(|&s| s != child && f.tree.k(s) == K::Call);
                if selector.and_then(|s| f.tree.first_child(s)).is_some_and(|c| f.tree.k(c) != K::NameRef) {
                    return 0;
                }
            }
            _ => {}
        }
        child = a;
        p = f.tree.parent_of(a);
    }
    times
}

/// Whether a declaration is the last statement of the block of a `when` branch. UAST has a `yield` of
/// that statement's value there, and nothing for a class.
pub(super) fn ends_when_branch(f: &KtFile, decl: u32) -> bool {
    let block = f.tree.parent_of(decl).filter(|&b| f.tree.k(b) == K::Block && f.tree.last_child(b) == Some(decl));
    block.and_then(|b| f.tree.parent_of(b)).is_some_and(|e| f.tree.k(e) == K::WhenEntry)
}

/// Whether the JVM class has a parameterless constructor beside the primary one, made because
/// every parameter of the primary constructor has a default value.
pub(super) fn has_no_arg_twin(f: &KtFile, class: u32) -> bool {
    let Some(ctor) = f.tree.child(class, K::PrimaryConstructor) else { return false };
    let Some(params) = f.tree.child(ctor, K::ValueParameterList) else { return false };
    let mut any = false;
    for p in f.tree.children(params) {
        if f.tree.k(p) != K::ValueParameter {
            continue;
        }
        any = true;
        if f.own_token(p, T::Eq).is_none() {
            return false;
        }
    }
    if !any || f.has_modifier(ctor, Soft::Private) || f.has_annotation(ctor, &[b"JvmOverloads"]) {
        return false;
    }
    !(f.has_modifier(class, Soft::Inner)
        || f.has_modifier(class, Soft::Sealed)
        || f.has_modifier(class, Soft::Enum)
        || f.has_modifier(class, Soft::Annotation)
        || f.has_modifier(class, Soft::Value)
        || f.has_modifier(class, Soft::Expect)
        || f.own_token(class, T::Interface).is_some())
}
