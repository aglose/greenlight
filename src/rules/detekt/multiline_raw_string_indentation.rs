//! detekt `MultilineRawStringIndentation` (standard-library).
//!
//! detekt source: detekt-rules-standard-library/src/main/kotlin/dev/detekt/rules/standardlibrary/MultilineRawStringIndentation.kt
//! Default options: {"indentSize": 4, "trimmingMethods": ["trimIndent", "trimMargin"]}

use super::trim_multiline_raw_string::{is_alpha5_raw_string, is_raw_string_with_line_break, is_trimmed};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "MultilineRawStringIndentation",
    origin: Origin::Detekt,
    set: "standard-library",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub struct Rule {
    indent_size: i64,
    trimming_methods: Vec<String>,
    alpha5: bool,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { indent_size: 4, trimming_methods: Vec::new(), alpha5: false };
        r.configure(&RuleConfig::empty());
        r
    }
}

#[inline]
fn is_tab_char(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// detekt's `countIndent`: the leading spaces and tabs, each counting one.
fn count_indent(line: &[u8]) -> i64 {
    line.iter().take_while(|&&b| is_tab_char(b)).count() as i64
}

/// A line of the file, 1-based, without its line break (line breaks are `\n` here, as the
/// compiler reads them).
fn line<'a>(f: &KtFile<'a>, number: u32) -> &'a [u8] {
    let starts = &f.lexed.line_starts;
    let start = starts[(number - 1) as usize] as usize;
    let end = starts.get(number as usize).map_or(f.src.len(), |&next| next as usize - 1);
    &f.src[start..end.max(start)]
}

/// Kotlin's `String.isBlank()`: every character is `Char.isWhitespace()`.
fn is_blank(line: &[u8]) -> bool {
    match std::str::from_utf8(line) {
        Ok(s) => s.chars().all(|c| {
            matches!(c, '\t'..='\r' | '\u{1C}'..='\u{20}' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
        }),
        Err(_) => false,
    }
}

/// detekt's `isSurroundedByLineBreaks`: only spaces and tabs between the opening quotes and the
/// first line break, and between the last line break and the closing quotes. (The literal entries
/// it looks at are cut at every line break, so this is the same as looking at the characters.)
fn is_surrounded_by_line_breaks(f: &KtFile, s: u32) -> bool {
    let toks = f.tok_range(s);
    if toks.len() < 2 || f.tok(toks.end - 1).kind != T::CloseQuote {
        return false;
    }
    let content = &f.src[f.tok(toks.start).end as usize..f.tok(toks.end - 1).start as usize];
    let opens = content.iter().find(|&&b| !is_tab_char(b)) == Some(&b'\n');
    let closes = content.iter().rev().find(|&&b| !is_tab_char(b)) == Some(&b'\n');
    opens && closes
}

fn message(desired_indent: i64, current_indent: i64) -> String {
    format!("The indentation should be {desired_indent} but it is {current_indent}.")
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.indent_size = cfg.int("indentSize", 4);
        self.trimming_methods = cfg.list("trimmingMethods", &["trimIndent", "trimMargin"]);
        self.alpha5 = cfg.detekt_version.is_pre_alpha7();
    }

    fn kinds(&self) -> &'static [K] {
        &[K::StringTemplate]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if self.alpha5 && !is_alpha5_raw_string(f, n) {
            return;
        }
        if !is_raw_string_with_line_break(f, n) || !is_trimmed(f, n, &self.trimming_methods) {
            return;
        }
        if !is_surrounded_by_line_breaks(f, n) {
            out.node(f, n, "A multiline raw string should start with a break line and should end with another");
            return;
        }

        let first_line = f.start_line(n);
        let last_line = f.end_line(n);
        // The indentation of the line the string opens on, whatever else is on that line.
        let base_indent = count_indent(line(f, first_line));

        // detekt places these findings at a line and column it computes (`SourceLocation`), not
        // at an element; the indentation is spaces and tabs, so a column is one past it.
        let col = |c: i64| (c + 1).max(1) as u32;

        // The content: every line strictly between the opening and the closing one.
        let desired = base_indent + self.indent_size;
        if first_line + 1 < last_line {
            let content = first_line + 1..last_line;
            let (mut too_little, mut exact, mut min) = (false, false, i64::MAX);
            for number in content.clone() {
                let text = line(f, number);
                let indent = count_indent(text);
                too_little |= !text.is_empty() && indent < desired;
                exact |= indent == desired;
                min = min.min(indent);
            }
            if too_little {
                // Each line with too little indentation, at its first character after the
                // indentation; a line of nothing but whitespace, at its start.
                for number in content.clone() {
                    let text = line(f, number);
                    let indent = count_indent(text);
                    if !text.is_empty() && indent < desired {
                        let column = if is_blank(text) { 0 } else { indent };
                        out.at_line_col(n, number, col(column), message(desired, indent));
                    }
                }
            } else if !exact {
                // Every line is indented too much: one finding for the whole content, at the
                // desired column of its first line, even when that line is empty and has no such
                // column.
                //
                // Quirk: the indentation it names is the smallest of all the content's lines, an
                // empty line's 0 included.
                //
                // detekt computes the finding's text range too, from that column to the end of
                // the last line; when the whole content is shorter than the desired indentation
                // (a few empty lines and nothing else) that range ends before it starts and
                // detekt throws, failing the run: there is nothing to reproduce. So it does for a
                // desired indentation below 0 (a negative `indentSize`), a column below 1.
                let length: i64 = content.clone().map(|number| line(f, number).len() as i64 + 1).sum();
                if desired < 0 || length - 1 < desired {
                    return;
                }
                out.at_line_col(n, first_line + 1, col(desired), message(desired, min));
            }
        }

        // The closing quotes: indented as the line the string opens on.
        let closing = count_indent(line(f, last_line));
        if closing != base_indent {
            out.at_line_col(n, last_line, col(closing.min(base_indent)), message(base_indent, closing));
        }
    }
}
