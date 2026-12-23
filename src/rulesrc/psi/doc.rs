//! The inside of a doc comment, as the compiler's PSI has it: `KDocParser`'s sections
//! (`KDOC_SECTION`) and tags (`KDOC_TAG`) over `KDocLexer`'s tokens (`kotlin::kdoc`), and each
//! `KDOC_MARKDOWN_LINK` parsed by `KDocLinkParser` into `[`, nested `KDOC_NAME`s and `]`.
//! Owner: P-psi. Checked against the compilers on `tests/fixtures/rulesrc/walk/kdoc_forms` and
//! the real files of the walk corpus.
//!
//! `PsiBuilder` skips white space: a composite starts at its first token that is not white
//! space and ends after its last one (an empty one sits after the white space before the token
//! that closes it).
//!
//! detekt 1.23.8's compiler (Kotlin 2.0) lexes doc comments differently from 2.x's in places:
//! no code spans (`` `x` `` is text, and a `[link]` inside one is a link), no `KDOC_LPAR` /
//! `KDOC_RPAR` (parentheses are text), `[text](url)` one `KDOC_MARKDOWN_INLINE_LINK` token,
//! indented code blocks and fences recognised differently. `kotlin::kdoc::tokens_v1` ports that
//! lexer (checked token for token against 1.23.8's on real comments and fuzzed ones); the 1.x
//! tree is built from it, with parentheses merged into the text, unless `kdoc::v1_lexable`
//! refuses the comment (a code fence on its last line). For such a comment the file is not
//! modelled (it is skipped, as one with errors is).

use super::tokens::{self, kt, ElementType, Holder};
use crate::kotlin::kdoc::{self, Kind as KT, Token};
use crate::rulesrc::spec::ApiGen;

/// An element of a doc comment's subtree.
pub(super) struct Sub {
    pub ty: ElementType,
    pub start: u32,
    pub end: u32,
    pub kids: Vec<Sub>,
}

impl Sub {
    fn leaf(ty: ElementType, start: u32, end: u32) -> Sub {
        Sub { ty, start, end, kids: Vec::new() }
    }
}

fn kd(field: &str) -> ElementType {
    tokens::by_field(Holder::KDocTokens, field).unwrap_or_else(|| panic!("no KDocTokens.{field}"))
}

fn composite(debug: &str) -> ElementType {
    tokens::composite(debug).unwrap_or_else(|| panic!("no element type {debug}"))
}

/// The children of the `KDoc` element of the comment at `start..end`. `None`: not modelled for
/// this compiler.
pub(super) fn tree(src: &[u8], start: u32, end: u32, gen: ApiGen) -> Option<Vec<Sub>> {
    if gen == ApiGen::V1 && !kdoc::v1_lexable(src, start, end) {
        return None;
    }
    let mut toks: Vec<Token> = if gen == ApiGen::V1 { kdoc::tokens_v1(src, start, end, |t| t.to_vec()) } else { kdoc::tokens(src, start, end, |t| t.to_vec()) };
    // 2.x: a bad character (a line of a code span without a leading asterisk) is a
    // `BAD_CHARACTER` leaf of the section, and the compiler accepts the file
    // (`walk/v1_kdoc_fences`'s 2.x golden). 1.x: not modelled.
    if gen == ApiGen::V1 && toks.iter().any(|t| t.kind == KT::Bad) {
        return None;
    }
    if gen == ApiGen::V1 {
        toks = v1_tokens(&toks);
    }
    Some(Parser { src, toks: &toks }.parse())
}

/// 1.x: parentheses are text, and runs of text are one token.
fn v1_tokens(toks: &[Token]) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(toks.len());
    for t in toks {
        let mut t = *t;
        if matches!(t.kind, KT::LPar | KT::RPar) {
            t.kind = KT::Text;
        }
        match out.last_mut() {
            Some(l) if l.kind == KT::Text && t.kind == KT::Text && l.end == t.start => l.end = t.end,
            _ => out.push(t),
        }
    }
    out
}

/// A composite over tokens `lo..hi` (indices; white space at both ends excluded).
#[derive(Clone, Copy)]
struct Span {
    lo: usize,
    hi: usize,
    ty: ElementType,
    rank: u8,
}

struct Parser<'a> {
    src: &'a [u8],
    toks: &'a [Token],
}

impl Parser<'_> {
    fn ws(&self, i: usize) -> bool {
        self.toks[i].kind == KT::WhiteSpace
    }

    /// The first token at or after `i` that is not white space (`getTokenType`).
    fn skip(&self, mut i: usize) -> usize {
        while i < self.toks.len() && self.ws(i) {
            i += 1;
        }
        i
    }

    /// The composite a marker made at `lo` and done at `hi` covers.
    fn span(&self, lo: usize, hi: usize, ty: ElementType, rank: u8) -> Span {
        let lo = self.skip(lo).min(hi.max(lo));
        let mut h = hi;
        while h > lo && self.ws(h - 1) {
            h -= 1;
        }
        Span { lo, hi: h, ty, rank }
    }

    fn kind(&self, i: usize) -> Option<KT> {
        self.toks.get(i).map(|t| t.kind)
    }

    /// `isAtEndOfTag`.
    fn at_end_of_tag(&self, i: usize) -> bool {
        match self.kind(i) {
            Some(KT::End) => true,
            Some(KT::LeadingAsterisk) => {
                let mut j = self.skip(i + 1);
                if self.kind(j) == Some(KT::Text) {
                    j = self.skip(j + 1);
                }
                self.kind(j) == Some(KT::TagName)
            }
            _ => false,
        }
    }

    fn section_start(&self, i: usize) -> bool {
        let t = self.toks[i];
        let name = &self.src[t.start as usize + 1..t.end as usize];
        kdoc::is_section_tag(name)
    }

    /// `KDocParser.parse`.
    fn parse(&self) -> Vec<Sub> {
        let n = self.toks.len();
        let section = composite("KDOC_SECTION");
        let tag = composite("KDOC_TAG");
        let mut spans = Vec::new();
        let mut i = 0;
        if self.kind(0) == Some(KT::Start) {
            i = 1;
        }
        let mut sec: Option<usize> = Some(i);
        i = self.skip(i);
        while i < n {
            match self.toks[i].kind {
                KT::TagName => {
                    if self.section_start(i) {
                        if let Some(s) = sec {
                            spans.push(self.span(s, i, section, 0));
                        }
                        sec = Some(i);
                    }
                    let t0 = i;
                    i = self.skip(i + 1);
                    while i < n && !self.at_end_of_tag(i) {
                        i = self.skip(i + 1);
                    }
                    spans.push(self.span(t0, i, tag, 1));
                    continue;
                }
                KT::End => {
                    if let Some(s) = sec.take() {
                        spans.push(self.span(s, i, section, 0));
                    }
                }
                _ => {}
            }
            i = self.skip(i + 1);
        }
        if let Some(s) = sec {
            spans.push(self.span(s, n, section, 0));
        }
        spans.sort_by(|a, b| a.lo.cmp(&b.lo).then(b.hi.cmp(&a.hi)).then(a.rank.cmp(&b.rank)));
        let mut out = Vec::new();
        let mut si = 0;
        self.emit(0, n, &spans, &mut si, &mut out);
        out
    }

    /// The elements of tokens `lo..hi`, the composites of `spans[*si..]` that start there
    /// included.
    fn emit(&self, lo: usize, hi: usize, spans: &[Span], si: &mut usize, out: &mut Vec<Sub>) {
        let mut k = lo;
        loop {
            while *si < spans.len() && spans[*si].lo == k && spans[*si].hi <= hi {
                let s = spans[*si];
                *si += 1;
                let pos = self.toks.get(s.lo).map_or_else(|| self.toks.last().map_or(0, |t| t.end), |t| t.start);
                let mut c = Sub { ty: s.ty, start: pos, end: pos, kids: Vec::new() };
                self.emit(s.lo, s.hi, spans, si, &mut c.kids);
                if let (Some(f), Some(l)) = (c.kids.first(), c.kids.last()) {
                    c.start = f.start;
                    c.end = l.end;
                }
                out.push(c);
                k = s.hi;
            }
            if k >= hi {
                break;
            }
            out.push(self.token(k));
            k += 1;
        }
    }

    fn token(&self, i: usize) -> Sub {
        let t = self.toks[i];
        let field = match t.kind {
            KT::Start => "START",
            KT::End => "END",
            KT::LeadingAsterisk => "LEADING_ASTERISK",
            KT::Text => "TEXT",
            KT::CodeBlockText => "CODE_BLOCK_TEXT",
            KT::CodeSpanText => "CODE_SPAN_TEXT",
            KT::TagName => "TAG_NAME",
            KT::InlineLink => "MARKDOWN_INLINE_LINK",
            KT::EscapedChar => "MARKDOWN_ESCAPED_CHAR",
            KT::LPar => "KDOC_LPAR",
            KT::RPar => "KDOC_RPAR",
            KT::WhiteSpace => return Sub::leaf(kt("WHITE_SPACE"), t.start, t.end),
            KT::Link => return self.link(t.start, t.end),
            KT::Bad => return Sub::leaf(tokens::by_field(Holder::TokenType, "BAD_CHARACTER").unwrap_or(ElementType::UNKNOWN), t.start, t.end),
        };
        Sub::leaf(kd(field), t.start, t.end)
    }

    /// `KDocLinkParser`: `[`? qualified name `]`?, the name a chain of `KDOC_NAME`s.
    fn link(&self, start: u32, end: u32) -> Sub {
        let text = &self.src[start as usize..end as usize];
        let mut kids = Vec::new();
        let bracketed = text.first() == Some(&b'[') && text.len() >= 2 && text[text.len() - 1] == b']';
        let (mut s, e) = if bracketed { (start + 1, end - 1) } else { (start, end) };
        if bracketed {
            kids.push(Sub::leaf(kt("LBRACKET"), start, start + 1));
        }
        let name = composite("KDOC_NAME");
        let mut cur: Option<Sub> = None;
        while s < e {
            let n = ident_len(&self.src[s as usize..e as usize]);
            let id = Sub::leaf(ident_type(&self.src[s as usize..s as usize + n]), s, s + n as u32);
            let mut node = Sub { ty: name, start: s, end: s + n as u32, kids: Vec::new() };
            if let Some(prev) = cur.take() {
                node.start = prev.start;
                let dot = prev.end;
                node.kids.push(prev);
                node.kids.push(Sub::leaf(kt("DOT"), dot, dot + 1));
            }
            node.kids.push(id);
            cur = Some(node);
            s += n as u32;
            if self.src.get(s as usize) == Some(&b'.') && s < e {
                s += 1;
            } else {
                break;
            }
        }
        if let Some(c) = cur {
            kids.push(c);
        }
        if bracketed {
            kids.push(Sub::leaf(kt("RBRACKET"), end - 1, end));
        }
        Sub { ty: composite("KDOC_MARKDOWN_LINK"), start, end, kids }
    }
}

/// The length of the identifier at the start of a link's name: `` `...` `` or up to a dot.
fn ident_len(s: &[u8]) -> usize {
    if s.first() == Some(&b'`') {
        return s[1..].iter().position(|&b| b == b'`').map_or(s.len(), |p| p + 2);
    }
    s.iter().position(|&b| b == b'.').unwrap_or(s.len())
}

/// What the Kotlin lexer makes of a name: a hard keyword's token, else `IDENTIFIER`.
fn ident_type(s: &[u8]) -> ElementType {
    if s.first() != Some(&b'`') {
        if let Some(k) = std::str::from_utf8(s).ok().and_then(tokens::keyword) {
            if !k.info().soft {
                return k;
            }
        }
    }
    kt("IDENTIFIER")
}
