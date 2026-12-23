//! Doc comments (KDoc), read as the Kotlin compiler's KDoc lexer and parser read them.
//!
//! A doc comment is not a node of greenlight's tree (comments are in `Lexed::comments`); in PSI it
//! is a `KDoc` element, the first child of the declaration it is bound to or a free-standing
//! element where it is bound to nothing (`rules::psi::psi_kdoc`, `kdoc_owner`, `free_kdocs`, and
//! `doc_comment` for `KtDeclaration.docComment`). Inside, PSI has sections (`KDocSection`: the
//! default one, and one per `@constructor` / `@property` tag), tags (`KDocTag`: a name, a subject
//! for the tags that take one, content) and links (`KDocLink` > `KDocName`). This module answers
//! the questions rules ask of that structure, from the comment's text:
//!
//! - [`tokens`]: the comment's tokens, as `KDocLexer` yields them (white space, text, tag
//!   names, links, code);
//! - [`for_each_tag`]: every `KDocTag` with its name, subject (`getSubjectName`) and text;
//! - [`count_tags_named`]: how many tags of a name its sections have (`findTagsByName`);
//! - [`with_default_section`]: `getDefaultSection()`, where it starts and its `getContent()`;
//! - [`for_each_link`]: every `KDocLink`, with the text between its brackets;
//! - [`is_known_tag`]: `KDocTag.knownTag`, by name (`findByTagName` ignores case).
//!
//! Every function takes the file's text and the comment's `start..end` (a [`Comment`]'s). Lexing
//! is done on demand, into a per-thread buffer, and allocates nothing once that has grown.
//!
//! Underneath is a port of the compiler's `KDoc.flex` / `KDocLexer` (Kotlin 2.4.10, the version
//! detekt 2.0.0-alpha.7 embeds), written for detekt's `comments` rules and checked token for
//! token against the real lexer on 38,338 doc comments (real ones and mutations of them) and on
//! every character of the Basic Multilingual Plane as an identifier letter, and the part of
//! `KDocParser` that decides where a tag ends. detekt reads every file with its line separators
//! converted to `\n`, so here `\r\n` and a lone `\r` are each one line break.
//!
//! The callbacks run while the module's per-thread buffers are borrowed: they must not call back
//! into this module.
//!
//! [`Comment`]: super::Comment

use std::cell::RefCell;

/// A token's kind (`KDocTokens`; `WhiteSpace` and `Bad` are the platform's).
pub type Kind = KT;
/// A token: its kind and where it is in the file.
pub type Token = KTok;

// --------------------------------------------------------------------------------------
// The questions
// --------------------------------------------------------------------------------------

/// The tokens of the doc comment at `start..end` of `src`, as `KDocLexer` yields them (runs of
/// text, code and white space merged), handed to `then`.
pub fn tokens<R>(src: &[u8], start: u32, end: u32, then: impl FnOnce(&[Token]) -> R) -> R {
    with_tokens(src, start, end, then)
}

/// `getAllSections().sumOf { it.findTagsByName(name).size }`: how many tags called `name`
/// (without the `@`; compared as written, case included) the comment has.
pub fn count_tags_named(src: &[u8], start: u32, end: u32, name: &[u8]) -> usize {
    let t = &src[start as usize..end as usize];
    // Every tag's name is in the text after an `@`.
    if !t.windows(name.len() + 1).any(|w| w[0] == b'@' && &w[1..] == name) {
        return 0;
    }
    with_tokens(src, start, end, |toks| toks.iter().filter(|t| t.kind == KT::TagName && &src[t.start as usize + 1..t.end as usize] == name).count())
}

/// One `KDocTag`, as [`for_each_tag`] hands it out.
pub struct Tag<'a> {
    /// `KDocTag.name`: the name without `@`, as written.
    pub name: &'a [u8],
    /// Where the tag (its `@`) starts in the file.
    pub start: u32,
    /// `KDocTag.getSubjectName()`: for a tag that takes a subject (`KDocKnownTag`'s
    /// `isReferenceRequired`: `@param`, `@property`, `@throws`, `@exception`, `@see`,
    /// `@sample`, whatever their case), the link right after the name, brackets removed.
    pub subject: Option<&'a [u8]>,
    /// `KDocTag.text`: from the `@` to the end of the tag's last token.
    pub text: &'a [u8],
    /// Whether the tag starts a section of its own (`@constructor`, `@property`): a
    /// `KDocSection` in PSI, whose tag it is.
    pub starts_section: bool,
}

/// `KDocTag.knownTag`, by name: `KDocKnownTag.findByTagName` upper-cases it first.
pub fn is_known_tag(name: &[u8], known: &[u8]) -> bool {
    name.eq_ignore_ascii_case(known)
}

/// Whether `name` (without `@`) starts a `KDocSection` of its own in `KDocParser` (`@constructor`,
/// `@property`).
pub(crate) fn is_section_tag(name: &[u8]) -> bool {
    known_tag(name).1
}

/// Every `KDocTag` of the comment in source order, a section's own tag (`@property`,
/// `@constructor`) included.
pub fn for_each_tag<'a>(src: &'a [u8], start: u32, end: u32, mut visit: impl FnMut(Tag<'a>)) {
    with_tokens(src, start, end, |toks| {
        let mut i = 0;
        while i < toks.len() {
            if toks[i].kind != KT::TagName {
                i += 1;
                continue;
            }
            let end = tag_end(toks, i);
            let name = &src[toks[i].start as usize + 1..toks[i].end as usize];
            visit(Tag {
                name,
                start: toks[i].start,
                subject: subject(toks, src, i, end).map(|j| link_text(src, toks[j])),
                text: &src[toks[i].start as usize..toks[end - 1].end as usize],
                starts_section: known_tag(name).1,
            });
            i = end;
        }
    })
}

/// Every `KDocLink` of the comment (`[name]`, a tag's subject included): where the text between
/// its brackets starts in the file, and that text (the link's `KDocName`, as written, backticks
/// included).
pub fn for_each_link<'a>(src: &'a [u8], start: u32, end: u32, mut visit: impl FnMut(u32, &'a [u8])) {
    if !src[start as usize..end as usize].contains(&b'[') {
        return;
    }
    with_tokens(src, start, end, |toks| {
        for t in toks.iter().filter(|t| t.kind == KT::Link) {
            let text = link_text(src, *t);
            let at = if text.len() + 2 == (t.end - t.start) as usize { t.start + 1 } else { t.start };
            visit(at, text);
        }
    })
}

/// Whether the compiler ktlint embeds (Kotlin 2.2.21) puts an error element in a link of the doc
/// comment at `start..end`: `KDocLinkParser` reads a link's name with the Kotlin lexer as names
/// separated by single dots, and a dot not followed by a name (`[a.]`, `[a..b]`, `@param a.`) is
/// an error, which makes ktlint reject the whole file ("Not a valid Kotlin file"). That lexer has
/// no code spans: a link between backticks is a link too (a code block's is not).
pub fn has_link_error(src: &[u8], start: u32, end: u32) -> bool {
    let text = &src[start as usize..end as usize];
    if !text.contains(&b'.') || !(text.contains(&b'[') || text.contains(&b'@')) {
        return false;
    }
    with_tokens(src, start, end, |toks| {
        toks.iter().any(|t| match t.kind {
            KT::Link => bad_link_name(link_text(src, *t)),
            KT::CodeSpanText => {
                // As in contents: `[` starts a link unless escaped or followed by `(` or `[`.
                let (s, e) = (t.start as usize, t.end as usize);
                let rest = &src[..end as usize];
                let mut i = s;
                while i < e {
                    if src[i] == b'\\' && i + 1 < e && is_escapable(src[i + 1]) {
                        i += 2;
                        continue;
                    }
                    if src[i] == b'[' {
                        if let Some(n) = code_link(&rest[i..], false) {
                            if !matches!(rest.get(i + n), Some(b'(' | b'[')) && bad_link_name(&rest[i + 1..i + n - 1]) {
                                return true;
                            }
                        }
                    }
                    i += 1;
                }
                false
            }
            _ => false,
        })
    })
}

/// A link's name (`QUALIFIED_NAME`) with a dot that no name follows.
fn bad_link_name(name: &[u8]) -> bool {
    let mut n = identifier(name, false);
    if n == 0 {
        return true;
    }
    while name.get(n) == Some(&b'.') {
        let m = identifier(&name[n + 1..], false);
        if m == 0 {
            return true;
        }
        n += 1 + m;
    }
    false
}

/// `getDefaultSection()`: hands `then` the offset where the section starts and its
/// `getContent()` (leading asterisks and the indentation after them removed, code blocks
/// re-indented). `None`, without calling `then`, when that content is empty.
pub fn with_default_section<R>(src: &[u8], start: u32, end: u32, then: impl FnOnce(u32, &str) -> R) -> Option<R> {
    with_tokens(src, start, end, |toks| {
        CONTENT.with(|cell| {
            let (text, code) = &mut *cell.borrow_mut();
            let start = default_section(src, toks, text, code)?;
            Some(then(start, &String::from_utf8_lossy(text)))
        })
    })
}

// --------------------------------------------------------------------------------------
// The lexer, and the little of the parser the questions need
// --------------------------------------------------------------------------------------


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KT {
    Start,
    End,
    LeadingAsterisk,
    Text,
    CodeBlockText,
    CodeSpanText,
    TagName,
    /// `KDocTokens.MARKDOWN_LINK`: `[name]`, or the subject of a tag.
    Link,
    /// `KDocTokens.MARKDOWN_INLINE_LINK`: `[text](url)`. 1.x's lexer only (`tokens_v1`).
    InlineLink,
    EscapedChar,
    LPar,
    RPar,
    WhiteSpace,
    Bad,
}

#[derive(Clone, Copy, Debug)]
pub struct KTok {
    pub kind: KT,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum St {
    Initial,
    LineBeginning,
    ContentsBeginning,
    TagBeginning,
    TagTextBeginning,
    Contents,
    CodeBlock,
    CodeBlockLineBeginning,
    CodeBlockContentsBeginning,
    IndentedCodeBlock,
    CodeSpanContents,
    CodeSpanLineBeginning,
}

const NONE: u8 = 0;
const PARAGRAPH: u8 = 1;
const CODE: u8 = 2;

struct Lexer<'a> {
    b: &'a [u8],
    pos: usize,
    st: St,
    /// `consecutiveLineBreakCount`.
    breaks: u32,
    fence_char: u8,
    fence_len: usize,
    last_block: u8,
    /// detekt 1.23.8's lexer (Kotlin 2.0.21), for the doc comments `v1_lexable` allows: a
    /// backtick is a character of the text, there are no code spans.
    v1: bool,
}

#[inline]
fn is_ws(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == 0x0c
}

/// The length of the line break at the start of `s` (0 if there is none).
#[inline]
fn lb_len(s: &[u8]) -> usize {
    match s.first() {
        Some(b'\n') => 1,
        Some(b'\r') => {
            if s.get(1) == Some(&b'\n') {
                2
            } else {
                1
            }
        }
        _ => 0,
    }
}

#[inline]
fn run(s: &[u8], c: u8) -> usize {
    s.iter().take_while(|&&b| b == c).count()
}

#[inline]
fn ws_run(s: &[u8]) -> usize {
    s.iter().take_while(|&&b| is_ws(b)).count()
}

/// The byte length of the character at the start of `s`.
#[inline]
fn char_len(s: &[u8]) -> usize {
    let n = match s[0] {
        0..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => 1,
    };
    n.min(s.len())
}

/// `[:jletter:]`: `Character.isJavaIdentifierStart` (checked against the real lexer for every
/// character of the Basic Multilingual Plane).
fn letter_len(s: &[u8]) -> usize {
    match s.first() {
        None => 0,
        Some(&c) if c < 0x80 => (c.is_ascii_alphabetic() || c == b'_' || c == b'$') as usize,
        Some(_) => {
            let n = char_len(s);
            match std::str::from_utf8(&s[..n]).ok().and_then(|t| t.chars().next()) {
                Some(ch) if crate::java::is_java_identifier_start(ch) => n,
                _ => 0,
            }
        }
    }
}

/// `PLAIN_IDENTIFIER = {LETTER} ({LETTER} | {DIGIT})*`
fn plain_identifier(s: &[u8]) -> usize {
    let mut n = letter_len(s);
    if n == 0 {
        return 0;
    }
    loop {
        let rest = &s[n..];
        let l = letter_len(rest);
        if l > 0 {
            n += l;
        } else if rest.first().map_or(false, |c| c.is_ascii_digit()) {
            n += 1;
        } else {
            return n;
        }
    }
}

/// `IDENTIFIER = {PLAIN_IDENTIFIER} | `[^`\n]+``
fn identifier(s: &[u8], v1: bool) -> usize {
    if s.first() == Some(&b'`') && !v1 {
        let inner = s[1..].iter().take_while(|&&b| b != b'`' && b != b'\n' && b != b'\r').count();
        if inner > 0 && s.get(1 + inner) == Some(&b'`') {
            return inner + 2;
        }
        return 0;
    }
    plain_identifier(s)
}

/// `QUALIFIED_NAME = {IDENTIFIER} ([\.] {IDENTIFIER}?)*`
fn qualified_name(s: &[u8], v1: bool) -> usize {
    if v1 {
        // 1.x: `{ALPHA} ({ALPHA} | {DIGIT} | ".")*`.
        let mut n = letter_len(s);
        if n == 0 {
            return 0;
        }
        loop {
            let l = letter_len(&s[n..]);
            if l > 0 {
                n += l;
            } else if s.get(n).is_some_and(|c| c.is_ascii_digit() || *c == b'.') {
                n += 1;
            } else {
                return n;
            }
        }
    }
    let mut n = identifier(s, v1);
    if n == 0 {
        return 0;
    }
    while s.get(n) == Some(&b'.') {
        n += 1;
        n += identifier(&s[n..], v1);
    }
    n
}

/// `CODE_LINK = \[{QUALIFIED_NAME}\]`
fn code_link(s: &[u8], v1: bool) -> Option<usize> {
    if s.first() != Some(&b'[') {
        return None;
    }
    // The name is matched greedily; it can be shortened only by giving back a trailing
    // identifier or dot, and neither of those can be followed by `]` when the whole cannot.
    let n = qualified_name(&s[1..], v1);
    if n > 0 && s.get(1 + n) == Some(&b']') {
        Some(n + 2)
    } else {
        None
    }
}

/// `CODE_FENCE_START / LINE_BREAK_CHAR`: three or more backticks and an info string without
/// backticks, or three or more tildes and anything, up to the end of the line.
fn code_fence_start(s: &[u8]) -> Option<usize> {
    let c = s[0];
    let n = run(s, c);
    if n < 3 {
        return None;
    }
    let rest = &s[n..];
    let m = if c == b'`' {
        rest.iter().take_while(|&&b| b != b'`' && b != b'\n' && b != b'\r').count()
    } else {
        rest.iter().take_while(|&&b| b != b'\n' && b != b'\r').count()
    };
    if lb_len(&rest[m..]) > 0 {
        Some(n + m)
    } else {
        None
    }
}

/// `CODE_FENCE_END / [ \t\f]* [\n]`: a run of backticks or tildes alone at the end of its line.
fn code_fence_end(s: &[u8]) -> Option<usize> {
    let c = s[0];
    if c != b'`' && c != b'~' {
        return None;
    }
    let n = run(s, c);
    let rest = &s[n..];
    if lb_len(&rest[ws_run(rest)..]) > 0 {
        Some(n)
    } else {
        None
    }
}

fn is_escapable(c: u8) -> bool {
    matches!(c, b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b'-' | b'.' | b'/' | b':' | b';' | b'<' | b'=' | b'>' | b'?' | b'@' | b'_' | b'`' | b'{' | b'|' | b'}' | b'~' | b'"' | b'^' | b'[' | b'\\' | b']')
}

/// `KDocKnownTag.findByTagName` (it upper-cases the name, so `@Param` is `@param`):
/// whether the tag takes a subject, and whether it starts a section.
fn known_tag(name: &[u8]) -> (bool, bool) {
    const TAGS: &[(&[u8], bool, bool)] = &[
        (b"author", false, false),
        (b"throws", true, false),
        (b"exception", true, false),
        (b"param", true, false),
        (b"receiver", false, false),
        (b"return", false, false),
        (b"see", true, false),
        (b"since", false, false),
        (b"constructor", false, true),
        (b"property", true, true),
        (b"sample", true, false),
        (b"suppress", false, false),
    ];
    for &(t, reference, section) in TAGS {
        if name.eq_ignore_ascii_case(t) {
            return (reference, section);
        }
    }
    (false, false)
}

/// 1.x: whether `s` starts with three backticks or tildes.
fn v1_fence(s: &[u8]) -> bool {
    s.starts_with(b"```") || s.starts_with(b"~~~")
}

/// 1.x: `"[" [^\[]* "](" [^)]* ")"`, whose longest match counts: the text ends at the last `](`
/// before the next `[` that has a `)` after it. Both parts may span lines, asterisks included.
fn v1_inline_link(s: &[u8]) -> Option<usize> {
    if s.first() != Some(&b'[') {
        return None;
    }
    let text = s[1..].iter().position(|&b| b == b'[').map_or(s.len(), |n| n + 1);
    (1..text).rev().filter(|&at| s[at..].starts_with(b"](")).find_map(|at| {
        let url = at + 2;
        s[url..].iter().position(|&b| b == b')').map(|n| url + n + 1)
    })
}

/// The length of what JFlex's `.*` matches at `s`: up to a line terminator (LF, CR, VT, FF, NEL,
/// LS, PS) or the end.
fn line_len(s: &[u8]) -> usize {
    let mut i = 0;
    while i < s.len() {
        let b = s[i];
        if matches!(b, b'\n' | b'\r' | 0x0b | 0x0c) || s[i..].starts_with(&[0xc2, 0x85]) || s[i..].starts_with(&[0xe2, 0x80, 0xa8]) || s[i..].starts_with(&[0xe2, 0x80, 0xa9]) {
            break;
        }
        i += 1;
    }
    i
}

/// White space the 1.x lexer treats as an indent: four or more spaces, or tabs only (it starts an
/// indented code block, and a token after it takes it into itself).
fn v1_end_prefix(ws: &[u8]) -> bool {
    (ws.len() >= 4 && ws.iter().all(|&c| c == b' ')) || (!ws.is_empty() && ws.iter().all(|&c| c == b'\t'))
}

impl<'a> Lexer<'a> {
    /// Whether `rest` is `*/` (more asterisks first) and the end of the comment.
    fn ends_after(&self, rest: &[u8]) -> bool {
        let k = run(rest, b'*');
        k >= 1 && rest.get(k) == Some(&b'/') && k + 1 == rest.len()
    }

    /// 1.x: the token that takes the white space before it (`v1_end_prefix`) into itself: the
    /// end of the comment, `\[` and `\]`, a link of either kind.
    fn absorbs(&self, rest: &[u8]) -> Option<(KT, usize)> {
        if self.ends_after(rest) {
            return Some((KT::End, rest.len()));
        }
        match rest.first() {
            Some(b'\\') if matches!(rest.get(1), Some(b'[' | b']')) => Some((KT::EscapedChar, 2)),
            Some(b'[') => match (v1_inline_link(rest), code_link(rest, true)) {
                (Some(k), _) => Some((KT::InlineLink, k)),
                (_, Some(k)) if k < rest.len() && rest[k] != b'(' && rest[k] != b'[' => Some((KT::Link, k)),
                _ => None,
            },
            _ => None,
        }
    }

    /// `yybeginAndUpdate`.
    #[inline]
    fn begin(&mut self, st: St) {
        self.breaks = if st == St::LineBeginning || st == St::CodeBlockLineBeginning { self.breaks + 1 } else { 0 };
        self.st = st;
    }

    /// The rules `LINE_BEGINNING`, `CONTENTS_BEGINNING` and `CONTENTS` share for anything
    /// that is not white space.
    fn content(&mut self, s: &[u8]) -> (KT, usize) {
        let c = s[0];
        let tok = if c == b'\\' && s.len() > 1 && (if self.v1 { matches!(s[1], b'[' | b']') } else { is_escapable(s[1]) }) {
            (KT::EscapedChar, 2)
        } else if c == b'(' {
            (KT::LPar, 1)
        } else if c == b')' {
            (KT::RPar, 1)
        } else if c == b'[' {
            // A link, unless `(` or `[` follows: then it is a Markdown link, which only 1.x has a
            // token for.
            match (if self.v1 { v1_inline_link(s) } else { None }, code_link(s, self.v1)) {
                (Some(n), _) => (KT::InlineLink, n),
                (_, Some(n)) if n < s.len() && s[n] != b'(' && s[n] != b'[' => (KT::Link, n),
                _ => (KT::Text, 1),
            }
        } else {
            (KT::Text, char_len(s))
        };
        self.last_block = PARAGRAPH;
        self.begin(St::Contents);
        tok
    }

    fn next(&mut self) -> Option<(KT, usize, usize)> {
        let b = self.b;
        let s = &b[self.pos..];
        if s.is_empty() {
            return None;
        }
        let start = self.pos;
        let c = s[0];
        // `"*"+ "/"` is a rule in every state and, being longer, wins wherever it matches.
        // It ends the comment only at its very end (comments nest).
        if c == b'*' {
            let n = run(s, b'*');
            if s.get(n) == Some(&b'/') {
                self.pos += n + 1;
                return Some((if self.pos == b.len() { KT::End } else { KT::Text }, start, self.pos));
            }
        }
        // 1.x: four or more spaces, or tabs, before the end of the comment, a link or an escaped
        // bracket are part of that token.
        if self.v1 && is_ws(c) && self.st == St::Contents {
            let n = ws_run(s);
            if v1_end_prefix(&s[..n]) {
                if let Some((kind, k)) = self.absorbs(&s[n..]) {
                    if kind != KT::End {
                        self.last_block = PARAGRAPH;
                        self.begin(St::Contents);
                    }
                    self.pos += n + k;
                    return Some((kind, start, self.pos));
                }
            }
        }
        let lb = lb_len(s);
        let (kind, len) = match self.st {
            St::Initial => {
                if s.starts_with(b"/**") {
                    self.begin(St::ContentsBeginning);
                    (KT::Start, 3)
                } else {
                    self.last_block = PARAGRAPH;
                    (KT::Bad, char_len(s))
                }
            }
            St::LineBeginning => {
                if lb > 0 {
                    self.begin(St::LineBeginning);
                    (KT::WhiteSpace, lb)
                } else if is_ws(c) {
                    (KT::WhiteSpace, ws_run(s))
                } else if c == b'*' {
                    // Not `yybeginAndUpdate`: the asterisk keeps the line-break count.
                    self.st = St::ContentsBeginning;
                    (KT::LeadingAsterisk, run(s, b'*'))
                } else if self.v1 && v1_fence(s) {
                    self.last_block = CODE;
                    self.begin(St::CodeBlock);
                    (KT::Text, line_len(s))
                } else {
                    self.content(s)
                }
            }
            St::ContentsBeginning => {
                let tag = if c == b'@' { plain_identifier(&s[1..]) } else { 0 };
                if tag > 0 {
                    self.last_block = PARAGRAPH;
                    let (reference, _) = known_tag(&s[1..1 + tag]);
                    self.begin(if reference { St::TagBeginning } else { St::TagTextBeginning });
                    (KT::TagName, 1 + tag)
                } else if self.v1 && v1_fence(s) {
                    // 1.x: a fence starts a code block; the rest of its line is text.
                    self.last_block = CODE;
                    self.begin(St::CodeBlock);
                    (KT::Text, line_len(s))
                } else if (c == b'`' || c == b'~') && !self.v1 {
                    if let Some(n) = code_fence_start(s) {
                        self.last_block = CODE;
                        self.fence_char = c;
                        self.fence_len = run(s, c);
                        self.begin(St::CodeBlockLineBeginning);
                        (KT::Text, n)
                    } else if c == b'`' {
                        let n = run(s, c);
                        self.fence_char = c;
                        self.fence_len = n;
                        self.begin(St::CodeSpanContents);
                        (KT::Text, n)
                    } else {
                        self.content(s)
                    }
                } else if lb > 0 {
                    self.begin(St::LineBeginning);
                    (KT::WhiteSpace, lb)
                } else if is_ws(c) {
                    let n = ws_run(s);
                    // An indented code block: four spaces or a tab after the asterisk, and
                    // after a paragraph only when a blank line separates them (1.x: four
                    // spaces or a tab first, wherever the line is; white space up to a line
                    // break is white space, not text).
                    let indented = if self.v1 {
                        v1_end_prefix(&s[..n]) && lb_len(&s[n..]) == 0
                    } else {
                        (n >= 4 || c == b'\t' || s[n - 1] == b'\t') && (self.last_block != PARAGRAPH || self.breaks >= 2)
                    };
                    if self.v1 && lb_len(&s[n..]) > 0 {
                        (KT::WhiteSpace, n)
                    } else if indented {
                        self.st = St::IndentedCodeBlock;
                        self.last_block = CODE;
                        (KT::CodeBlockText, n)
                    } else {
                        (KT::Text, n)
                    }
                } else {
                    self.content(s)
                }
            }
            St::Contents => {
                if self.v1 && v1_fence(s) {
                    self.last_block = CODE;
                    self.begin(St::CodeBlock);
                    (KT::Text, line_len(s))
                } else if c == b'`' && !self.v1 {
                    let n = run(s, c);
                    self.fence_char = c;
                    self.fence_len = n;
                    self.begin(St::CodeSpanContents);
                    (KT::Text, n)
                } else if lb > 0 {
                    self.begin(St::LineBeginning);
                    (KT::WhiteSpace, lb)
                } else if is_ws(c) {
                    self.st = St::Contents;
                    let n = ws_run(s);
                    (if self.v1 && lb_len(&s[n..]) > 0 { KT::WhiteSpace } else { KT::Text }, n)
                } else if matches!(c, b'\\' | b'(' | b')' | b'[' | b'*') {
                    self.content(s)
                } else {
                    // Plain text: every character of it is a TEXT token that leaves the
                    // state as it is, and the tokens are merged afterwards; take the run.
                    let v1 = self.v1;
                    let mut n = (0..s.len()).take_while(|&i| !matches!(s[i], b'\\' | b'(' | b')' | b'[' | b'*' | b'\n' | b'\r') && (v1 || s[i] != b'`') && !(v1 && v1_fence(&s[i..]))).count();
                    if v1 {
                        // The white space before a line break is white space (1.x), and so is
                        // what the next token takes.
                        let mut t = n;
                        while t > 1 && is_ws(s[t - 1]) {
                            t -= 1;
                        }
                        if lb_len(&s[n..]) > 0 || (v1_end_prefix(&s[t..n]) && self.absorbs(&s[n..]).is_some()) {
                            n = t;
                        }
                    }
                    // (The state is entered with the line-break count at zero; white
                    // space alone does not make a paragraph.)
                    if s[..n].iter().any(|&x| !is_ws(x)) {
                        self.last_block = PARAGRAPH;
                    }
                    (KT::Text, n)
                }
            }
            St::TagBeginning => {
                if lb > 0 {
                    self.begin(St::LineBeginning);
                    (KT::WhiteSpace, lb)
                } else if is_ws(c) {
                    (KT::WhiteSpace, ws_run(s))
                } else {
                    // The tag's subject: `[name]` or a bare qualified name.
                    let v1 = self.v1;
                    let link = if c == b'[' { code_link(s, v1) } else { Some(qualified_name(s, v1)).filter(|&n| n > 0) };
                    match link {
                        Some(n) => {
                            self.begin(St::TagTextBeginning);
                            (KT::Link, n)
                        }
                        None => {
                            self.begin(St::Contents);
                            (KT::Text, char_len(s))
                        }
                    }
                }
            }
            St::TagTextBeginning => {
                if lb > 0 {
                    self.begin(St::LineBeginning);
                    (KT::WhiteSpace, lb)
                } else if is_ws(c) {
                    (KT::WhiteSpace, ws_run(s))
                } else {
                    let link = code_link(s, self.v1);
                    self.begin(St::Contents);
                    match link {
                        Some(n) => (KT::Link, n),
                        None => (KT::Text, char_len(s)),
                    }
                }
            }
            St::CodeSpanContents => {
                if lb > 0 {
                    self.begin(St::CodeSpanLineBeginning);
                    (KT::WhiteSpace, lb)
                } else if c == b'`' {
                    let n = run(s, c);
                    if n == self.fence_len && self.fence_char == b'`' {
                        self.fence_len = usize::MAX;
                        self.fence_char = 0;
                        self.begin(St::Contents);
                        (KT::Text, n)
                    } else {
                        (KT::CodeSpanText, n)
                    }
                } else {
                    (KT::CodeSpanText, char_len(s))
                }
            }
            St::CodeSpanLineBeginning => {
                if lb == 0 && is_ws(c) {
                    (KT::WhiteSpace, ws_run(s))
                } else if c == b'*' {
                    self.begin(St::CodeSpanContents);
                    (KT::LeadingAsterisk, run(s, b'*'))
                } else {
                    // A line of a code span that does not start with an asterisk: no rule
                    // of this state matches, so every character up to the next asterisk is
                    // a bad character (line breaks included).
                    self.last_block = PARAGRAPH;
                    (KT::Bad, if lb > 0 { lb } else { char_len(s) })
                }
            }
            St::CodeBlockLineBeginning | St::CodeBlockContentsBeginning => {
                let line_beginning = self.st == St::CodeBlockLineBeginning;
                if lb > 0 {
                    self.begin(St::CodeBlockLineBeginning);
                    (KT::WhiteSpace, lb)
                } else if is_ws(c) {
                    let n = ws_run(s);
                    (if line_beginning || (self.v1 && lb_len(&s[n..]) > 0) { KT::WhiteSpace } else { KT::CodeBlockText }, n)
                } else if line_beginning && c == b'*' {
                    self.st = St::CodeBlockContentsBeginning;
                    (KT::LeadingAsterisk, run(s, b'*'))
                } else if self.v1 && v1_fence(s) && lb_len(&s[3 + ws_run(&s[3..])..]) > 0 {
                    // 1.x: three backticks or tildes alone on their line close any code block.
                    self.begin(St::Contents);
                    (KT::Text, 3)
                } else if let Some(n) = if self.v1 { None } else { code_fence_end(s) } {
                    // The closing fence is the one as long as the opening one.
                    if n == self.fence_len && c == self.fence_char {
                        self.fence_char = 0;
                        self.fence_len = usize::MAX;
                        self.begin(St::Contents);
                        (KT::Text, n)
                    } else {
                        (KT::CodeBlockText, n)
                    }
                } else {
                    self.begin(St::CodeBlock);
                    (KT::CodeBlockText, char_len(s))
                }
            }
            St::CodeBlock | St::IndentedCodeBlock => {
                let indented = self.st == St::IndentedCodeBlock;
                if lb > 0 {
                    self.begin(if indented { St::LineBeginning } else { St::CodeBlockLineBeginning });
                    (KT::WhiteSpace, lb)
                } else if is_ws(c) {
                    let n = ws_run(s);
                    (if self.v1 && lb_len(&s[n..]) > 0 { KT::WhiteSpace } else { KT::CodeBlockText }, n)
                } else {
                    self.breaks = 0;
                    (KT::CodeBlockText, char_len(s))
                }
            }
        };
        self.pos += len;
        Some((kind, start, self.pos))
    }
}

/// The text of a closing fence, as `KDocLexer`'s merge function tests it: `` `{3,}|~{3,} ``.
fn is_fence(t: &[u8]) -> bool {
    t.len() >= 3 && (t[0] == b'`' || t[0] == b'~') && t.iter().all(|&b| b == t[0])
}

/// The tokens of the doc comment at `start..end` of `src`, as `KDocLexer` yields them:
/// the flex lexer's tokens with runs of text, code and white space merged, and a code
/// block's last piece merged into its closing fence.
fn lex(src: &[u8], start: u32, end: u32, out: &mut Vec<KTok>, v1: bool) {
    out.clear();
    let mut lx = Lexer { b: &src[start as usize..end as usize], pos: 0, st: St::Initial, breaks: 0, fence_char: 0, fence_len: usize::MAX, last_block: NONE, v1 };
    let mut la = lx.next();
    while let Some((mut kind, s, mut e)) = la {
        la = lx.next();
        match la {
            Some((KT::Text, ls, le)) if kind == KT::CodeBlockText && !v1 && is_fence(&lx.b[ls..le]) => {
                kind = KT::Text;
                e = le;
                la = lx.next();
            }
            _ => {
                if matches!(kind, KT::CodeBlockText | KT::CodeSpanText | KT::Text | KT::WhiteSpace) {
                    while let Some((k2, _, e2)) = la {
                        if k2 != kind {
                            break;
                        }
                        e = e2;
                        la = lx.next();
                    }
                }
            }
        }
        out.push(KTok { kind, start: start + s as u32, end: start + e as u32 });
    }
}

thread_local! {
    static TOKS: RefCell<Vec<KTok>> = const { RefCell::new(Vec::new()) };
}

/// Lex a doc comment into a per-thread buffer and hand the tokens to `then`.
fn with_tokens<R>(src: &[u8], start: u32, end: u32, then: impl FnOnce(&[KTok]) -> R) -> R {
    TOKS.with(|cell| {
        let mut toks = cell.borrow_mut();
        lex(src, start, end, &mut toks, false);
        then(&toks)
    })
}

/// The tokens of a doc comment as detekt 1.23.8's `KDocLexer` (Kotlin 2.0.21) yields them, for a
/// comment `v1_lexable` allows: the lexer above with no code spans (a backtick is text), and
/// the 1.x merging of parentheses into the text left to the caller (`rulesrc::psi::doc`).
pub fn tokens_v1<R>(src: &[u8], start: u32, end: u32, then: impl FnOnce(&[Token]) -> R) -> R {
    TOKS.with(|cell| {
        let mut toks = cell.borrow_mut();
        lex(src, start, end, &mut toks, true);
        then(&toks)
    })
}

/// Whether the doc comment at `start..end` is one whose tokens `tokens_v1` has verified against
/// 1.23.8's lexer: no code fence on the comment's last line (a fence takes the rest of its line
/// as text, and on the last line that would be the closing `*/` too, which is not verified).
pub fn v1_lexable(src: &[u8], start: u32, end: u32) -> bool {
    let t = &src[start as usize..end as usize];
    let mut i = 0;
    while i + 3 <= t.len() {
        if v1_fence(&t[i..]) {
            let rest = &t[i..];
            // Only a line feed or carriage return is a verified end of the fence's line.
            let n = line_len(rest);
            if !matches!(rest.get(n), Some(b'\n' | b'\r')) {
                return false;
            }
            i += n;
        } else {
            i += 1;
        }
    }
    true
}

/// The next token from `i` on that is not white space (the parser never sees white space).
#[inline]
fn skip_ws(toks: &[KTok], mut i: usize) -> usize {
    while i < toks.len() && toks[i].kind == KT::WhiteSpace {
        i += 1;
    }
    i
}

/// `KDocParser.isAtEndOfTag`, for a token that is not white space: the end of the comment,
/// or the asterisk of a line that starts with a tag.
fn at_end_of_tag(toks: &[KTok], j: usize) -> bool {
    match toks[j].kind {
        KT::End => true,
        KT::LeadingAsterisk => {
            let mut a = skip_ws(toks, j + 1);
            if a < toks.len() && toks[a].kind == KT::Text {
                a = skip_ws(toks, a + 1);
            }
            a < toks.len() && toks[a].kind == KT::TagName
        }
        _ => false,
    }
}

/// The tokens of the tag whose name is token `i`: up to, not including, the returned index.
/// White space at the end is not part of the tag.
fn tag_end(toks: &[KTok], i: usize) -> usize {
    let mut last = i;
    let mut j = i + 1;
    while j < toks.len() {
        if toks[j].kind != KT::WhiteSpace {
            if at_end_of_tag(toks, j) {
                break;
            }
            last = j;
        }
        j += 1;
    }
    last + 1
}

/// `KDocTag.getSubjectLink`: the link right after the name of a tag that takes a subject.
fn subject(toks: &[KTok], src: &[u8], i: usize, end: usize) -> Option<usize> {
    let name = &src[toks[i].start as usize + 1..toks[i].end as usize];
    if !known_tag(name).0 {
        return None;
    }
    let j = skip_ws(toks, i + 1);
    (j < end && toks[j].kind == KT::Link).then_some(j)
}

/// `KDocLink.getLinkText`: the link without its brackets.
fn link_text<'a>(src: &'a [u8], t: KTok) -> &'a [u8] {
    let text = &src[t.start as usize..t.end as usize];
    if text.len() >= 2 && text[0] == b'[' && text[text.len() - 1] == b']' {
        &text[1..text.len() - 1]
    } else {
        text
    }
}

// --------------------------------------------------------------------------------------
// `KDocTag.getContent()`
// --------------------------------------------------------------------------------------

thread_local! {
    static CONTENT: RefCell<(Vec<u8>, Vec<u8>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

fn is_content(k: KT) -> bool {
    matches!(k, KT::Text | KT::CodeBlockText | KT::CodeSpanText | KT::TagName | KT::Link | KT::InlineLink | KT::EscapedChar | KT::LPar | KT::RPar)
}

/// Kotlin's `trimStart()`: `Char.isWhitespace`, not Rust's notion of white space.
fn trim_start(t: &[u8]) -> &[u8] {
    match std::str::from_utf8(t) {
        Ok(s) => s.trim_start_matches(crate::java::kotlin_is_whitespace).as_bytes(),
        Err(_) => &t[t.iter().take_while(|b| b.is_ascii_whitespace()).count()..],
    }
}

/// `KDocTag.trimCommonIndent`: the lines of a code block without the indentation they share,
/// each indented by four spaces again if the block was an indented one.
fn flush_code_block(out: &mut Vec<u8>, code: &mut Vec<u8>, prepend: bool) {
    let text = String::from_utf8_lossy(code);
    // `isBlank()` and `calcIndent` go by Kotlin's `Char.isWhitespace`.
    let is_blank = |l: &str| l.chars().all(crate::java::kotlin_is_whitespace);
    let indent_of = |l: &str| l.chars().take_while(|&c| crate::java::kotlin_is_whitespace(c)).count();
    // Kotlin's `lines()`.
    let lines = || text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l));
    let min_indent = lines().filter(|l| !is_blank(l)).map(indent_of).min().unwrap_or(0);
    for (i, line) in lines().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        if !is_blank(line) {
            if prepend {
                out.extend_from_slice(b"    ");
            }
            let skip = line.char_indices().nth(min_indent).map_or(line.len(), |(at, _)| at);
            out.extend_from_slice(line[skip..].as_bytes());
        }
    }
    drop(text);
    code.clear();
}

/// `KDocTag.getContent()` over the children `toks` of a section or tag (after its name and
/// subject): the text with leading asterisks and the indentation after them removed.
fn content(src: &[u8], toks: &[KTok], out: &mut Vec<u8>, code: &mut Vec<u8>) {
    out.clear();
    code.clear();
    let mut in_code = false;
    let mut started = false;
    let mut after_asterisk = false;
    let mut indented = false;
    for t in toks {
        let text = &src[t.start as usize..t.end as usize];
        let text_indented = text.starts_with(b"    ") || text.starts_with(b"\t");
        let is_content = is_content(t.kind);
        if t.kind == KT::CodeBlockText {
            // An indented code block is one whose every piece is indented.
            indented = (!in_code || indented) && text_indented;
            in_code = true;
        } else if is_content {
            if in_code {
                flush_code_block(out, code, indented);
                in_code = false;
            }
            indented = false;
        }
        if is_content {
            // The first piece of a line loses its leading spaces, unless it is code or
            // indented text (which may be a nested list).
            let trim = (!started || after_asterisk) && !(in_code || text_indented);
            let piece = if trim { trim_start(text) } else { text };
            if in_code {
                code.extend_from_slice(piece);
            } else {
                out.extend_from_slice(piece);
            }
            started = true;
            after_asterisk = false;
        }
        match t.kind {
            KT::LeadingAsterisk => after_asterisk = true,
            KT::WhiteSpace if started => {
                // One `\n` per line break in the white space (`\r\n` is one: detekt reads
                // files with their line separators converted).
                let mut n = 0;
                for (i, &b) in text.iter().enumerate() {
                    if b == b'\n' || (b == b'\r' && text.get(i + 1) != Some(&b'\n')) {
                        n += 1;
                    }
                }
                let target = if in_code { &mut *code } else { &mut *out };
                target.extend(std::iter::repeat(b'\n').take(n));
            }
            _ => {}
        }
    }
    if in_code {
        flush_code_block(out, code, indented);
    }
    while matches!(out.last(), Some(b' ' | b'\t')) {
        out.pop();
    }
}

/// `KDoc.getDefaultSection().getContent()`: fills `out` and returns where the section starts,
/// or `None` if it has no content.
fn default_section(src: &[u8], toks: &[KTok], out: &mut Vec<u8>, code: &mut Vec<u8>) -> Option<u32> {
    if toks.first().map(|t| t.kind) != Some(KT::Start) {
        return None;
    }
    // The section starts at the first token after `/**` that is not white space.
    let s0 = skip_ws(toks, 1);
    if s0 >= toks.len() || toks[s0].kind == KT::End {
        return None;
    }
    let (from, to) = if toks[s0].kind == KT::TagName {
        // `/**@tag …`: the comment starts with a tag. If the tag starts a section of its own
        // the default section is empty; otherwise the tag is the section's first child and,
        // by `KDocSection.getContent`, the section's content is that tag's content.
        let name = &src[toks[s0].start as usize + 1..toks[s0].end as usize];
        if known_tag(name).1 {
            return None;
        }
        let end = tag_end(toks, s0);
        let mut j = skip_ws(toks, s0 + 1);
        if subject(toks, src, s0, end) == Some(j) {
            j += 1;
        }
        (j.min(end), end)
    } else {
        // Up to the first tag (a child the content stops at, or the start of the next
        // section) or the end of the comment; white space at the end is outside the section.
        let mut e = s0;
        while e < toks.len() && !matches!(toks[e].kind, KT::TagName | KT::End) {
            e += 1;
        }
        while e > s0 && toks[e - 1].kind == KT::WhiteSpace {
            e -= 1;
        }
        (s0, e)
    };
    content(src, &toks[from..to], out, code);
    if out.is_empty() {
        None
    } else {
        Some(toks[s0].start)
    }
}

#[cfg(test)]
pub(crate) fn dump(src: &[u8], out: &mut String) {
    use std::fmt::Write;
    let mut toks = Vec::new();
    lex(src, 0, src.len() as u32, &mut toks, false);
    for t in &toks {
        if t.kind == KT::Bad {
            // The flex lexer yields one bad character per token; here a line break is one.
            continue;
        }
        let name = match t.kind {
            KT::Start => "KDOC_START",
            KT::End => "KDOC_END",
            KT::LeadingAsterisk => "KDOC_LEADING_ASTERISK",
            KT::Text => "KDOC_TEXT",
            KT::CodeBlockText => "KDOC_CODE_BLOCK_TEXT",
            KT::CodeSpanText => "KDOC_CODE_SPAN_TEXT",
            KT::TagName => "KDOC_TAG_NAME",
            KT::Link => "KDOC_MARKDOWN_LINK",
            KT::InlineLink => "KDOC_MARKDOWN_INLINE_LINK",
            KT::EscapedChar => "KDOC_MARKDOWN_ESCAPED_CHAR",
            KT::LPar => "KDOC_LPAR",
            KT::RPar => "KDOC_RPAR",
            KT::WhiteSpace => "WHITE_SPACE",
            KT::Bad => "BAD_CHARACTER",
        };
        let _ = writeln!(out, "{} {} {}", name, t.start, t.end);
    }
}
