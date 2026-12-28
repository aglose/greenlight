//! Lexical support for opt-in Java lint checks. Keep byte offsets for slicing
//! and UTF-16 columns for lint. Skip malformed literals rather than treating
//! their contents as declarations.
use crate::engine::FileKind;
use crate::rules::prelude::*;

#[derive(Debug, Clone, Copy)]
pub(super) struct Token<'a> {
    pub text: &'a str,
    pub at: usize,
    pub line: u32,
    pub col: u32,
    pub pair: Option<usize>,
}

pub(super) fn visit(p: &Project, out: &mut ProjectSink, mut check: impl FnMut(u32, &str, &[Token<'_>], &mut ProjectSink)) {
    for (idx, file) in p.files.iter().enumerate() {
        let id = idx as u32;
        if file.kind != FileKind::Java || p.in_test_sources(id) {
            continue;
        }
        let Ok(src) = std::fs::read_to_string(p.root.join(&file.rel)) else {
            continue;
        };
        let src = src.strip_prefix('\u{feff}').unwrap_or(&src);
        let tokens = tokenize(src);
        check(id, src, &tokens, out);
    }
}

/// Look for a directive on the statement or annotations on enclosing declarations.
/// Skip completed sibling blocks and argument lists via the lexer’s paired tokens.
pub(super) fn suppressed(src: &str, tokens: &[Token], at: usize, id: &str) -> bool {
    let mut end = at;
    loop {
        let mut begin = end;
        while begin > 0 {
            let i = begin - 1;
            match tokens[i].text {
                "{" | "}" | ";" => break,
                ")" | "]" => {
                    let Some(open) = tokens[i].pair else { break };
                    if open > 0
                        && matches!(tokens[open - 1].text, "SuppressLint" | "SuppressWarnings")
                        && tokens[open + 1..i]
                            .iter()
                            .any(|t| crate::xml::suppress_list_matches(t.text.trim_matches('"').as_bytes(), id))
                    {
                        return true;
                    }
                    begin = open;
                }
                _ => begin = i,
            }
        }
        if src[..tokens[begin].at].trim_end().lines().next_back().is_some_and(|line| {
            line.split_once("//noinspection ")
                .is_some_and(|(_, ids)| crate::xml::directive_names(ids.as_bytes(), id))
        }) {
            return true;
        }
        let mut cursor = begin;
        loop {
            if cursor == 0 {
                return false;
            }
            cursor -= 1;
            match tokens[cursor].text {
                "{" => break,
                "}" => {
                    let Some(open) = tokens[cursor].pair else { return false };
                    cursor = open;
                }
                _ => {}
            }
        }
        end = cursor;
    }
}

fn tokenize(src: &str) -> Vec<Token<'_>> {
    let bytes = src.as_bytes();
    let mut result: Vec<Token> = Vec::new();
    let mut stack: Vec<(u8, usize)> = Vec::new();
    let (mut i, mut line, mut col) = (0, 1, 1);
    while i < bytes.len() {
        let start = i;
        let c = bytes[i];
        i += 1;
        let mut emit = true;
        match c {
            b'/' if bytes.get(i) == Some(&b'/') => {
                emit = false;
                i += bytes[i..]
                    .iter()
                    .position(|b| matches!(b, b'\r' | b'\n'))
                    .unwrap_or(bytes.len() - i);
            }
            b'/' if bytes.get(i) == Some(&b'*') => {
                emit = false;
                i += 1;
                i = src[i..].find("*/").map_or(bytes.len(), |n| i + n + 2);
            }
            b'"' | b'\'' => {
                let delim = if c == b'"' && bytes[start..].starts_with(b"\"\"\"") { 3 } else { 1 };
                i = start + delim;
                while i < bytes.len() && !bytes[i..].starts_with(&bytes[start..start + delim]) {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                if i >= bytes.len() {
                    break;
                }
                i += delim;
            }
            b if b.is_ascii_whitespace() => {
                emit = false;
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1
                }
            }
            b if identifier(b) => {
                while i < bytes.len() && identifier(bytes[i]) {
                    i += 1
                }
            }
            _ => {}
        }
        let text = &src[start..i];
        if emit {
            let index = result.len();
            let mut pair = None;
            match c {
                b'(' => stack.push((b')', index)),
                b'[' => stack.push((b']', index)),
                b'{' => stack.push((b'}', index)),
                b')' | b']' | b'}' => {
                    if let Some((_, open)) = stack.pop().filter(|&(close, _)| close == c) {
                        result[open].pair = Some(index);
                        pair = Some(open);
                    }
                }
                _ => {}
            }
            result.push(Token {
                text,
                at: start,
                line,
                col,
                pair,
            });
        }
        for (j, ch) in text.char_indices() {
            if ch == '\n' || ch == '\r' && bytes.get(start + j + 1) != Some(&b'\n') {
                line += 1;
                col = 1;
            } else {
                col += ch.len_utf16() as u32;
            }
        }
    }
    result
}

fn identifier(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$' | 128..=255)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suppression_does_not_escape_the_method() {
        let src = r#"class Example {
            @SuppressWarnings({"Other", "AndroidLintRule"}) void f() { before(); a(); }
            void g() { b();
                //noinspection Rule
                c();
                d();
            }
        }"#;
        let tokens = tokenize(src);
        for (name, expected) in [("a", true), ("b", false), ("c", true), ("d", false)] {
            let i = tokens.iter().position(|t| t.text == name).unwrap();
            assert_eq!(suppressed(src, &tokens, i, "Rule"), expected, "{name}");
        }
    }

    #[test]
    fn paired_tokens_and_utf16_locations() {
        let src = "// comment\r\n/*🚦*/ foo(\"[\", '\\'', \"\"\"\n }\n\"\"\") {}";
        let t = tokenize(src);
        assert_eq!((t[0].text, t[0].line, t[0].col), ("foo", 2, 8));
        assert_eq!(&src[t[0].at..t[1].at], "foo");
        assert_eq!(t[1].pair, Some(7));
        assert_eq!(t[7].pair, Some(1));
        assert_eq!(t[8].line, 4);
        assert!(tokenize("/* x").is_empty());
        assert!(tokenize("\"unclosed\\").is_empty());
    }
}
