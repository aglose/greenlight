//! detekt `ForbiddenComment` (style).
//!
//! detekt source: detekt-rules-style/src/main/kotlin/dev/detekt/rules/style/ForbiddenComment.kt
//! Default options: {"comments": [{"reason": "Forbidden FIXME todo marker in comment, please fix the problem.", "value": "FIXME:"}, {"reason": "Forbidden STOPSHIP todo marker in comment, please address the problem before shipping the code.", "value": "STOPSHIP:"}, {"reason": "Forbidden TODO todo marker in comment, please do the changes.", "value": "TODO:"}], "allowedPatterns": ""}
//!
//! Every comment is turned into its "content" and each pattern is searched for in it:
//!
//! - a `//` comment: the text after `//` and one space;
//! - a `/* */` comment: detekt's own `getCommentContent` (delimiters, `*` aligners and the common
//!   indentation removed);
//! - a `/** */` comment: not the comment but each of its *sections*, with the Kotlin compiler's
//!   `KDocTag.getContent()`. That is the text before the first `@tag`; a section that begins with
//!   a tag (the ones `@property` and `@constructor` open, or `/**@tag`) is the text of that tag
//!   alone. Text of any other tag is never looked at, so `@param x TODO: …` goes unreported. The
//!   tokens are `crate::kotlin::kdoc`'s (the compiler's KDoc lexer); the parser's sections and
//!   `getContent()` are ported below.
//! - a `#!` line at the start of the file (the compiler's SHEBANG_COMMENT): as a block comment.
//!
//! The finding is at the comment, or at the section: the first thing after `/**` that is not
//! white space (the `*` of the second line, usually).

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "ForbiddenComment",
    origin: Origin::Detekt,
    set: "style",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const DEFAULT_COMMENTS: [(&str, &str); 3] = [
    ("FIXME:", "Forbidden FIXME todo marker in comment, please fix the problem."),
    ("STOPSHIP:", "Forbidden STOPSHIP todo marker in comment, please address the problem before shipping the code."),
    ("TODO:", "Forbidden TODO todo marker in comment, please do the changes."),
];

struct Forbidden {
    value: String,
    matcher: Matcher,
    reason: Option<String>,
}

impl Forbidden {
    fn message(&self) -> String {
        match &self.reason {
            Some(reason) => reason.clone(),
            None => format!("This comment contains '{}' that has been defined as forbidden.", self.value),
        }
    }
}

/// How one of the `comments` patterns is looked for. detekt compiles each as a regular expression
/// with DOT_MATCHES_ALL and MULTILINE and asks `containsMatchIn(content)`.
enum Matcher {
    /// No regex syntax, and none of the characters that making a comment's content can remove
    /// (white space, `*`, `/`): it is in the content of a `//` or `/* */` comment exactly when it
    /// is in the comment as written, and it can be in a KDoc section only if it is in the KDoc.
    Literal(Vec<u8>),
    /// No regex syntax: a plain search of the content.
    Text(String),
    /// A match anywhere in the content.
    Search(Regex),
}

impl Matcher {
    /// `None`: a pattern `java.util.regex` does not compile, which fails detekt's run.
    fn new(value: &str) -> Option<Matcher> {
        if !value.contains(|c| matches!(c, '\\' | '^' | '$' | '.' | '|' | '?' | '*' | '+' | '(' | ')' | '[' | ']' | '{' | '}')) {
            if !value.is_empty() && !value.contains(|c: char| c.is_whitespace() || c == '/' || c.is_control()) {
                return Some(Matcher::Literal(value.as_bytes().to_vec()));
            }
            return Some(Matcher::Text(value.to_string()));
        }
        Regex::with_flags(value, crate::regex::flags::DOTALL | crate::regex::flags::MULTILINE).ok().map(Matcher::Search)
    }

    fn matches(&self, content: &str) -> bool {
        match self {
            Matcher::Literal(l) => contains(content.as_bytes(), l),
            Matcher::Text(t) => content.contains(t.as_str()),
            Matcher::Search(r) => r.contains_match(content),
        }
    }
}

/// `allowedPatterns`: a comment whose content it is found in is not reported at all.
enum Allowed {
    Nothing,
    Pattern(Regex),
}

pub struct Rule {
    comments: Vec<Forbidden>,
    allowed: Allowed,
    /// Every pattern is a `Matcher::Literal`: a comment none of them occurs in needs no work.
    only_literals: bool,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { comments: Vec::new(), allowed: Allowed::Nothing, only_literals: true };
        r.configure(&RuleConfig::empty());
        r
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        let defaults = DEFAULT_COMMENTS.map(|(value, reason)| (value, Some(reason)));
        let entries = cfg.values_with_reason("comments", &defaults);
        self.comments = entries
            .into_iter()
            .filter_map(|(value, reason)| match Matcher::new(&value) {
                Some(matcher) => Some(Forbidden { matcher, value, reason }),
                None => {
                    cfg.invalid("comments", format!("`{value}` is not a valid pattern"));
                    None
                }
            })
            .collect();
        self.only_literals = self.comments.iter().all(|c| matches!(c.matcher, Matcher::Literal(_)));
        // `String::toRegex`, with no flags; an empty pattern allows nothing.
        self.allowed = match cfg.regex("allowedPatterns", "") {
            Some(pattern) if !cfg.str("allowedPatterns", "").is_empty() => Allowed::Pattern(pattern),
            _ => Allowed::Nothing,
        };
    }

    fn file(&self, f: &KtFile, out: &mut Sink) {
        if self.comments.is_empty() {
            return;
        }
        // A `#!` line at the start of the file is the compiler's SHEBANG_COMMENT, a `PsiComment`
        // that `visitComment` sees; the lexer skips it rather than list it among the comments.
        // Not starting with `//`, its content is taken as a block comment's is.
        let bom = if f.src.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
        if f.src[bom..].starts_with(b"#!") {
            let end = f.src[bom..].iter().position(|&b| b == b'\n').map_or(f.src.len(), |p| bom + p);
            let c = crate::kotlin::Comment { start: bom as u32, end: end as u32, kind: CommentKind::Block };
            self.comment(f, &c, &f.src[bom..end], out);
        }
        for c in f.lexed.comments.iter() {
            let raw = &f.src[c.start as usize..c.end as usize];
            if self.only_literals && !self.comments.iter().any(|p| matches!(&p.matcher, Matcher::Literal(l) if contains(raw, l))) {
                continue;
            }
            self.comment(f, c, raw, out);
        }
    }
}

impl Rule {
    /// A comment that may hold a forbidden pattern.
    fn comment(&self, f: &KtFile, c: &crate::kotlin::Comment, raw: &[u8], out: &mut Sink) {
        let Ok(text) = std::str::from_utf8(raw) else { return };
        // The node the finding is about, for `@Suppress`: found once, when something is reported.
        let mut owner = None;
        match c.kind {
            CommentKind::Line => {
                let content = text.strip_prefix("//").unwrap_or(text);
                let content = content.strip_prefix(' ').unwrap_or(content);
                self.content(f, c, c.start, (c.start, c.end), content, &mut owner, out);
            }
            CommentKind::Block => self.content(f, c, c.start, (c.start, c.end), &block_content(text), &mut owner, out),
            // (The shebang line is checked from the source in `file`.)
            CommentKind::Shebang => {}
            CommentKind::KDoc => {
                for (start, end, content) in kdoc::sections(text) {
                    self.content(f, c, c.start + start as u32, (c.start + start as u32, c.start + end as u32), &content, &mut owner, out);
                }
            }
        }
    }

    /// One finding for each pattern found in a comment's (or a KDoc section's) content.
    fn content(&self, f: &KtFile, c: &crate::kotlin::Comment, off: u32, sig: (u32, u32), content: &str, owner: &mut Option<u32>, out: &mut Sink) {
        let mut allowed_checked = false;
        for p in &self.comments {
            if !p.matcher.matches(content) {
                continue;
            }
            if !allowed_checked {
                if let Allowed::Pattern(allowed) = &self.allowed {
                    if allowed.contains_match(content) {
                        return;
                    }
                }
                allowed_checked = true;
            }
            let node = *owner.get_or_insert_with(|| comment_owner(f, c));
            out.at(node, off, p.message());
            out.sig_span(sig.0, sig.1);
        }
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    let Some(&first) = needle.first() else { return true };
    let mut from = 0;
    while let Some(p) = hay[from..].iter().position(|&b| b == first) {
        if hay[from + p..].starts_with(needle) {
            return true;
        }
        from += p + 1;
    }
    false
}

// --- the content of a block comment ---------------------------------------------------------

/// Kotlin's `Char.isWhitespace()`.
fn kt_whitespace(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | '\u{1c}'..='\u{20}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

fn kt_blank(s: &str) -> bool {
    s.chars().all(kt_whitespace)
}

/// Kotlin's `lines()`: split at `\r\n`, `\n` or `\r`, keeping a last empty line.
fn kt_lines(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let mut lines = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            lines.push(&s[start..i]);
            if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    lines.push(&s[start..]);
    lines
}

/// The byte index of a string's first character that is not white space.
fn indent_end(s: &str) -> Option<usize> {
    s.char_indices().find(|&(_, c)| !kt_whitespace(c)).map(|(i, _)| i)
}

/// Drop a string's first `n` characters.
fn drop_chars(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[i..],
        None => "",
    }
}

/// detekt's `String.getCommentContent()` for a `/* */` comment.
fn block_content(text: &str) -> String {
    let lines = kt_lines(text);
    // `trimIndentIgnoringFirstLine`: Kotlin's `trimIndent()` on all lines but the first. It takes
    // the smallest indentation of the lines that are not blank off every line, and drops the
    // first and the last of them if blank.
    let mut kept: Vec<&str> = vec![lines[0]];
    if text.contains('\n') {
        let rest = &lines[1..];
        let width = |l: &str| l.chars().take_while(|&c| kt_whitespace(c)).count();
        let min = rest.iter().filter(|l| !kt_blank(l)).map(|l| width(l)).min().unwrap_or(0);
        let mut trimmed: Vec<&str> = Vec::with_capacity(rest.len());
        for (i, line) in rest.iter().enumerate() {
            if (i == 0 || i + 1 == rest.len()) && kt_blank(line) {
                continue;
            }
            trimmed.push(drop_chars(line, min));
        }
        // What `trimIndent()` returns is joined to the first line and split into lines again:
        // with nothing left of it there is still one, empty, line.
        if trimmed.is_empty() {
            trimmed.push("");
        }
        kept.extend(trimmed);
    }
    let mut out = String::with_capacity(text.len());
    let mut started = false;
    for line in kept {
        // The starting, aligning and ending markers, and one space beside each.
        let trimmed = line.trim_start_matches(kt_whitespace);
        let line = if let Some(rest) = trimmed.strip_prefix("/*") {
            rest.strip_prefix(' ').unwrap_or(rest)
        } else if trimmed.starts_with('*') && !trimmed.starts_with("*/") {
            let rest = &trimmed[1..];
            rest.strip_prefix(' ').unwrap_or(rest)
        } else {
            line
        };
        let line = match line.strip_suffix("*/") {
            Some(rest) => rest.strip_suffix(' ').unwrap_or(rest),
            None => line,
        };
        // `dropWhile(String::isEmpty)`: the empty lines at the top go.
        if !started && line.is_empty() {
            continue;
        }
        if started {
            out.push('\n');
        }
        started = true;
        out.push_str(line);
    }
    out
}

// --- KDoc: the compiler's parser (sections) and KDocTag.getContent() ------------------------

mod kdoc {
    use super::{drop_chars, indent_end, kt_blank, kt_lines, kt_whitespace};

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Ty {
        Start,
        End,
        LeadingAsterisk,
        Text,
        CodeBlockText,
        CodeSpanText,
        TagName,
        MarkdownLink,
        MarkdownEscapedChar,
        LPar,
        RPar,
        WhiteSpace,
        BadCharacter,
    }

    impl Ty {
        /// `KDocTokens.CONTENT_TOKENS`.
        fn is_content(self) -> bool {
            matches!(
                self,
                Ty::Text | Ty::CodeBlockText | Ty::CodeSpanText | Ty::TagName | Ty::MarkdownLink | Ty::MarkdownEscapedChar | Ty::LPar | Ty::RPar
            )
        }
    }

    #[derive(Clone, Copy)]
    struct Tok {
        ty: Ty,
        start: usize,
        end: usize,
    }

    /// `KDocKnownTag`: (name, isReferenceRequired, isSectionStart).
    const KNOWN_TAGS: [(&str, bool, bool); 12] = [
        ("author", false, false),
        ("throws", true, false),
        ("exception", true, false),
        ("param", true, false),
        ("receiver", false, false),
        ("return", false, false),
        ("see", true, false),
        ("since", false, false),
        ("constructor", false, true),
        ("property", true, true),
        ("sample", true, false),
        ("suppress", false, false),
    ];

    /// `KDocKnownTag.findByTagName`, for a tag name with its `@`.
    fn known_tag(name: &str) -> Option<(bool, bool)> {
        let name = name.strip_prefix('@').unwrap_or(name);
        KNOWN_TAGS.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(name)).map(|&(_, reference, section)| (reference, section))
    }

    /// The tokens of a KDoc comment as `KDocLexer` gives them (`crate::kotlin::kdoc`'s lexer),
    /// with runs of text, of code and of white space merged; offsets are in `text`.
    fn tokens(text: &str) -> Vec<Tok> {
        use crate::kotlin::kdoc::Kind as K;
        crate::kotlin::kdoc::tokens(text.as_bytes(), 0, text.len() as u32, |toks| {
            toks.iter()
                .map(|t| Tok {
                    ty: match t.kind {
                        K::Start => Ty::Start,
                        K::End => Ty::End,
                        K::LeadingAsterisk => Ty::LeadingAsterisk,
                        K::Text => Ty::Text,
                        K::CodeBlockText => Ty::CodeBlockText,
                        K::CodeSpanText => Ty::CodeSpanText,
                        K::TagName => Ty::TagName,
                        // (`InlineLink` is 1.x's; this lexer gives none.)
                        K::Link | K::InlineLink => Ty::MarkdownLink,
                        K::EscapedChar => Ty::MarkdownEscapedChar,
                        K::LPar => Ty::LPar,
                        K::RPar => Ty::RPar,
                        K::WhiteSpace => Ty::WhiteSpace,
                        K::Bad => Ty::BadCharacter,
                    },
                    start: t.start as usize,
                    end: t.end as usize,
                })
                .collect()
        })
    }

    /// `KDocTag.getContent()` over a tag's or a section's child tokens.
    fn content(text: &str, toks: &[Tok]) -> String {
        let mut builder = String::new();
        let mut code = String::new();
        let mut in_code = false;
        let (mut content_started, mut after_asterisk, mut indented_code_block) = (false, false, false);
        for t in toks {
            let node = &text[t.start..t.end];
            let is_indented = node.starts_with("    ") || node.starts_with('\t');
            if t.ty == Ty::CodeBlockText {
                indented_code_block = (!in_code || indented_code_block) && is_indented;
                in_code = true;
            } else if t.ty.is_content() {
                if in_code {
                    builder.push_str(&trim_common_indent(&code, indented_code_block));
                    code.clear();
                    in_code = false;
                }
                indented_code_block = false;
            }
            let target = if in_code { &mut code } else { &mut builder };
            if t.ty.is_content() {
                let trim = (!content_started || after_asterisk) && !(in_code || is_indented);
                target.push_str(if trim { node.trim_start_matches(kt_whitespace) } else { node });
                content_started = true;
                after_asterisk = false;
            }
            if t.ty == Ty::LeadingAsterisk {
                after_asterisk = true;
            }
            if t.ty == Ty::WhiteSpace && content_started {
                for _ in node.bytes().filter(|&b| b == b'\n') {
                    target.push('\n');
                }
            }
        }
        if in_code {
            builder.push_str(&trim_common_indent(&code, indented_code_block));
        }
        builder.truncate(builder.trim_end_matches([' ', '\t']).len());
        builder
    }

    /// `KDocTag.trimCommonIndent`.
    fn trim_common_indent(code: &str, prepend_four_spaces: bool) -> String {
        let lines = kt_lines(code);
        let min = lines.iter().filter(|l| !kt_blank(l)).filter_map(|l| indent_end(l).map(|end| l[..end].chars().count())).min().unwrap_or(0);
        let mut out = String::with_capacity(code.len());
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            if !kt_blank(line) {
                if prepend_four_spaces {
                    out.push_str("    ");
                }
                out.push_str(drop_chars(line, min));
            }
        }
        out
    }

    /// The sections of a KDoc comment, as `KDocParser` cuts them: where each starts and ends in the
    /// comment, and its `getContent()`.
    pub(super) fn sections(text: &str) -> Vec<(usize, usize, String)> {
        let toks = tokens(text);
        let n = toks.len();
        // The parser does not see white space.
        let skip = |mut i: usize| {
            while i < n && toks[i].ty == Ty::WhiteSpace {
                i += 1;
            }
            i
        };
        // An element ends before the white space that precedes what follows it.
        let trim = |start: usize, mut end: usize| {
            while end > start && toks[end - 1].ty == Ty::WhiteSpace {
                end -= 1;
            }
            end
        };
        let mut out = Vec::new();
        // A section from token `start` up to token `end`; `tag` is its first tag, if it has one.
        let mut close = |start: usize, end: usize, tag: Option<(usize, usize)>| {
            let offset = if start < n { toks[start].start } else { text.len() };
            let end = trim(start, end);
            let sig_end = if end > start { toks[end - 1].end } else { offset };
            let body = match tag {
                // The section begins with a tag: its content is that tag's, after the tag's name
                // and, for a tag that names something, the name.
                Some((tag_start, tag_end)) if tag_start == start => {
                    let mut from = tag_start + 1;
                    while from < tag_end && toks[from].ty == Ty::WhiteSpace {
                        from += 1;
                    }
                    let reference = known_tag(&text[toks[tag_start].start..toks[tag_start].end]).map_or(false, |t| t.0);
                    if reference && from < tag_end && toks[from].ty == Ty::MarkdownLink {
                        from += 1;
                    }
                    content(text, &toks[from..tag_end])
                }
                // Otherwise it is the section's own text, which stops at its first tag.
                Some((tag_start, _)) => content(text, &toks[start..tag_start]),
                None => content(text, &toks[start..end]),
            };
            out.push((offset, sig_end, body));
        };
        let mut p = skip(if n > 0 && toks[0].ty == Ty::Start { 1 } else { 0 });
        let mut section = Some(p);
        let mut first_tag: Option<(usize, usize)> = None;
        while p < n {
            match toks[p].ty {
                Ty::TagName => {
                    if known_tag(&text[toks[p].start..toks[p].end]).map_or(false, |t| t.1) {
                        if let Some(start) = section {
                            close(start, p, first_tag);
                        }
                        section = Some(p);
                        first_tag = None;
                    }
                    let tag_start = p;
                    p = skip(p + 1);
                    // A tag runs to the end of the comment, or to a line that begins another.
                    while p < n {
                        if toks[p].ty == Ty::End {
                            break;
                        }
                        if toks[p].ty == Ty::LeadingAsterisk {
                            let mut q = skip(p + 1);
                            if q < n && toks[q].ty == Ty::Text {
                                q = skip(q + 1);
                            }
                            if q < n && toks[q].ty == Ty::TagName {
                                break;
                            }
                        }
                        p = skip(p + 1);
                    }
                    if first_tag.is_none() {
                        first_tag = Some((tag_start, trim(tag_start, p)));
                    }
                }
                Ty::End => {
                    if let Some(start) = section.take() {
                        close(start, p, first_tag);
                    }
                    p = skip(p + 1);
                }
                _ => p = skip(p + 1),
            }
        }
        if let Some(start) = section {
            close(start, n, first_tag);
        }
        out
    }
}

// --- which declaration a comment belongs to -------------------------------------------------
//
// The compiler's comment binders are in `psi.rs` (`psi_start`, `trailing_binder_at`, …).

/// The node a comment is inside in the compiler's tree, for `@Suppress`: a declaration it trails
/// on its line, a declaration it is bound to from above, or else the innermost node around it.
fn comment_owner(f: &KtFile, c: &crate::kotlin::Comment) -> u32 {
    let tree = f.tree;
    let toks = f.toks();
    let next = toks.partition_point(|t| t.start < c.end) as u32;
    if next == 0 && toks.is_empty() {
        return 0;
    }
    if next > 0 {
        // Trailing the declaration that ends right before it?
        let prev_end = toks[next as usize - 1].end;
        if c.kind != CommentKind::KDoc {
            if let Some(decl) = trailing_binder_at(f, next - 1) {
                if trailing_end(f, prev_end, c.end) >= c.end {
                    return decl;
                }
            }
        }
    }
    // Bound to a declaration that starts right after it? The nodes that start at the next token
    // are one inside the other; only the outermost can have comments bound to it.
    let mut n = tree.tok_start.partition_point(|&s| s < next) as u32;
    while n < tree.len() && tree.tok_start[n as usize] == next {
        if tree.tok_end[n as usize] > next && psi_start(f, n) <= c.start {
            return n;
        }
        n += 1;
    }
    // Otherwise the innermost node that holds the tokens on both sides of it.
    if next == 0 {
        return 0;
    }
    let mut n = innermost_at(f, next - 1);
    while tree.tok_end[n as usize] <= next {
        match tree.parent_of(n) {
            Some(p) => n = p,
            None => break,
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_comment_content() {
        // detekt's own table (ForbiddenCommentSpec, `comment getContent`).
        let cases: &[(&str, &str)] = &[
            ("/* comment */", "comment"),
            ("/*  comment  */", " comment "),
            ("/* */", ""),
            ("/*  */", ""),
            ("/*comment*/", "comment"),
            ("/*** comment ***/", "** comment **"),
            ("/*\n* good\n* good\n*/", "good\ngood\n"),
            ("/*\n*bad\n* good\n*/", "bad\ngood\n"),
            ("/*\n*bad\n*   good\n*/", "bad\n  good\n"),
            ("/*\ncomment\n* a\n* b\n* c*/", "comment\na\nb\nc"),
            ("/*comment\n* a\n* b\n* c*/", "comment\na\nb\nc"),
            ("/*  comment\n* a\n* b\n* c  */", " comment\na\nb\nc "),
            ("/*\n * good\n * good\n */", "good\ngood\n"),
            ("/*\n *bad\n * good\n */", "bad\ngood\n"),
            ("/*\n *bad\n *   good\n */", "bad\n  good\n"),
            ("/*\n   comment\n * a\n * b\n * c*/", "  comment\na\nb\nc"),
            ("/*comment\n * a\n * b\n * c*/", "comment\na\nb\nc"),
            ("/*\na\nb\nc\n*/", "a\nb\nc\n"),
            ("/*\na\nb\n\nc\n*/", "a\nb\n\nc\n"),
            ("/*\n\n\n*/", ""),
            ("/*\n\na\n\n*/", "a\n\n"),
            ("/*\n\n\n */", ""),
            ("/*\n\n  a\n\n */", " a\n\n"),
            (" /*\na\n  b\n    c\n  */", "a\n  b\n    c\n "),
            ("/*\n\n * a\n\n */", "a\n\n"),
            ("/*\n * foo\n * bar\n * baz\n*/", "foo\nbar\nbaz\n"),
            ("/*\n * foo\n* bar\n * baz\n */", "foo\nbar\nbaz\n"),
            ("  /*\n\na\n b\n  c\n   d\n   *e\n   * f\n   *  g\n     * h\n    *   i\n   */", "a\n b\n  c\n   d\ne\nf\n g\nh\n  i\n  "),
        ];
        for (comment, content) in cases {
            assert_eq!(block_content(comment), *content, "{comment:?}");
        }
    }

    fn sections(text: &str) -> Vec<(usize, String)> {
        kdoc::sections(text).into_iter().map(|(s, _, b)| (s, b)).collect()
    }

    #[test]
    fn kdoc_sections() {
        assert_eq!(sections("/** TODO: x */"), vec![(3, "TODO: x".to_string())]);
        assert_eq!(sections("/**\n * TODO: x\n */"), vec![(5, "TODO: x".to_string())]);
        assert_eq!(sections("/**\n * Summary.\n * @param x TODO: y\n */"), vec![(5, "Summary.\n".to_string())]);
        assert_eq!(sections("/**\n * A.\n * @property x TODO: y\n * more\n */"), vec![(5, "A.\n".to_string()), (13, "TODO: y\nmore".to_string())]);
        assert_eq!(sections("/**@author TODO: me */"), vec![(3, "TODO: me".to_string())]);
        assert_eq!(sections("/***/"), vec![(3, String::new())]);
    }

    #[test]
    fn patterns() {
        let m = |p: &str, t: &str| Matcher::new(p).unwrap().matches(t);
        assert!(m("TODO:", "a TODO: b"));
        assert!(m("^(?i)REVIEW\\b", "review foo") && !m("^(?i)REVIEW\\b", "a preview"));
        assert!(m("^baz", "foo bar\nbaz qux") && !m("(?-m)^baz", "foo bar\nbaz qux"));
        assert!(m("bar$", "foo bar\nbaz qux") && !m("(?-m)bar$", "foo bar\nbaz qux"));
        assert!(m("\\Afoo", "foo bar\nbaz qux") && !m("\\Abaz", "foo bar\nbaz qux"));
        assert!(m("qux\\Z", "foo bar\nbaz qux") && !m("bar\\Z", "foo bar\nbaz qux"));
        assert!(m("^foo.*qux$", "foo bar\nbaz qux") && !m("(?-s)^foo.*qux$", "foo bar\nbaz qux"));
        assert!(!m("^$", "") && !m("^$", "a\n") && m("^$", "a\n\nb") && m("(?-m)^$", ""));
        assert!(m("[^a]$", "ab") && !m("[^b]$", "ab"));
    }
}
