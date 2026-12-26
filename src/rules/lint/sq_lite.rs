//! lint's `SQLiteDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/SQLiteDetector.java`.
//! Issues:
//! - SQLiteString: Using STRING instead of TEXT (kotlin-syntactic)
//!
//! lint visits calls of `execSQL` that resolve to a member of
//! `android.database.sqlite.SQLiteDatabase` whose first parameter is a `String`, evaluates the
//! first argument with `ConstantEvaluator.evaluateString(…, allowUnknown = true)` (parts it cannot
//! evaluate are left out of a concatenation or template), and reports the call, receiver
//! included, when the text starts with `CREATE TABLE` or `ALTER TABLE` and matches
//! `.*\bSTRING\b.*`. Quirks kept: `.` does not match a line terminator, so SQL spread over
//! several lines is never reported; `\b` is ASCII (`\w` = `[a-zA-Z0-9_]`), except that a
//! non-spacing mark after a word character counts as one.
//!
//! Ported for Kotlin (greenlight does not parse Java). The receiver must have its type written as
//! `SQLiteDatabase` in the source (a cast, or the declared type of the parameter, property or
//! variable it names; the class is final, so no subclass can stand in). The argument: string
//! literals and templates, parentheses, `+`; a reference to a parameter (of the enclosing
//! function or lambda) that has no default value is a part lint cannot evaluate either, and is
//! left out the same way (lint does evaluate a default value). Anything else (constants, local
//! variables, calls, parameters with defaults) greenlight does not evaluate, and does not report
//! (gap). Where a character next to `STRING` could be a non-spacing mark (U+0300 and up),
//! greenlight does not decide that occurrence.

use crate::rules::lint::bidirectional_text::uast_visits;
use crate::rules::lint::hardware_id::{call_start, const_string, receiver, receiver_has_type};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static SQ_LITE_STRING: RuleMeta = RuleMeta {
    id: "SQLiteString",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&SQ_LITE_STRING];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"execSQL")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let Some(recv) = receiver(f, n) else { return };
        let Some(arg) = value_args(f, n).next().and_then(|a| arg_expression(f, a)) else { return };
        // Cheap tests first: the text, then the receiver's type.
        let Some(sql) = sql_text(f, arg) else { return };
        if !(sql.starts_with("CREATE TABLE") || sql.starts_with("ALTER TABLE")) || !matches_string_word(&sql) {
            return;
        }
        if !receiver_has_type(f, recv, "android.database.sqlite.SQLiteDatabase") {
            return;
        }
        for _ in 0..uast_visits(f, n) {
            out.report(
                &SQ_LITE_STRING,
                n,
                call_start(f, n),
                "Using column type STRING; did you mean to use TEXT? (STRING is a numeric type and its value can be adjusted; for example, strings that look like integers can drop leading zeroes. See issue explanation for details.)",
            );
        }
    }
}

/// `evaluateString(…, allowUnknown = true)` for what greenlight can decide: `None` when lint might
/// see a value greenlight does not.
fn sql_text(f: &KtFile, e: u32) -> Option<String> {
    let mut s = String::new();
    let mut known = false;
    append(f, e, &mut s, &mut known)?;
    // A concatenation with no known string part evaluates to nothing.
    known.then_some(s)
}

/// Appends what lint's evaluator makes of `e`; an unknown part adds nothing.
fn append(f: &KtFile, e: u32, s: &mut String, known: &mut bool) -> Option<()> {
    match f.tree.k(e) {
        K::Parenthesized => append(f, f.tree.last_child(e)?, s, known),
        K::Binary if f.op_kind(e) == T::Plus => {
            append(f, f.tree.first_child(e)?, s, known)?;
            append(f, f.tree.last_child(e)?, s, known)
        }
        K::StringTemplate => {
            for c in f.tree.children(e) {
                match f.tree.k(c) {
                    K::LiteralStringEntry => s.push_str(std::str::from_utf8(f.text(c)).ok()?),
                    K::EscapeStringEntry => s.push(unescape(f.text(c))?),
                    K::ShortTemplateEntry => {
                        if !is_unknown_parameter(f, c, f.text(c).get(1..)?) {
                            return None;
                        }
                    }
                    K::LongTemplateEntry => {
                        let inner = f.tree.first_child(c)?;
                        if !(f.tree.k(inner) == K::NameRef && is_unknown_parameter(f, inner, f.text(inner))) {
                            s.push_str(&const_string(f, inner)?);
                        }
                    }
                    _ => return None,
                }
            }
            *known = true;
            Some(())
        }
        K::NameRef if is_unknown_parameter(f, e, f.text(e)) => Some(()),
        _ => None,
    }
}

/// Whether a name used at `at` is a parameter without a default value, of an enclosing function,
/// constructor or lambda: lint's evaluator finds no value for it (a Kotlin parameter is never
/// assigned). A default value lint does evaluate (as the parameter's initializer), so such a
/// parameter is not unknown. Any other declaration of the name in between (a local variable, a
/// loop parameter), or none found up to the function: not decided.
fn is_unknown_parameter(f: &KtFile, at: u32, name: &[u8]) -> bool {
    let param = |list: u32| f.tree.children(list).find(|&p| f.tree.k(p) == K::ValueParameter && f.name(p) == Some(name));
    // A parameter with no default value (nothing after its name and type).
    let no_default = |p: u32| f.own_token(p, T::Eq).is_none();
    let mut child = at;
    let mut p = f.tree.parent_of(at);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Block => {
                for s in f.tree.children(a).take_while(|&s| s != child) {
                    if matches!(f.tree.k(s), K::Property | K::DestructuringDeclaration | K::Fun | K::Class | K::ObjectDeclaration) && (f.name(s) == Some(name) || f.tree.k(s) == K::DestructuringDeclaration) {
                        return false;
                    }
                }
            }
            K::FunctionLiteral => match f.tree.child(a, K::ValueParameterList) {
                Some(list) if f.tree.descendants(list).any(|d| f.tree.k(d) == K::DestructuringDeclaration) => return false,
                Some(list) => {
                    if let Some(p) = param(list) {
                        return no_default(p);
                    }
                }
                None if name == b"it" => return false,
                None => {}
            },
            K::For | K::Catch | K::When => {
                if f.tree.first_child(a).is_some_and(|d| d != child && f.tree.descendants(d).chain([d]).any(|x| f.name(x) == Some(name) || f.tree.k(x) == K::DestructuringDeclaration)) {
                    return false;
                }
            }
            K::Fun | K::SecondaryConstructor => {
                if let Some(list) = f.tree.child(a, K::ValueParameterList) {
                    if list != child {
                        if let Some(p) = param(list) {
                            return no_default(p);
                        }
                    }
                }
                // An extension's receiver may bring a member of that name.
                if f.tree.k(a) == K::Fun && crate::rules::lint::hardware_id::is_extension(f, a) {
                    return false;
                }
                if !is_local(f, a) {
                    return false;
                }
            }
            K::ClassBody | K::File | K::PropertyAccessor | K::ClassInitializer => return false,
            _ => {}
        }
        child = a;
        p = f.tree.parent_of(a);
    }
    false
}

fn unescape(t: &[u8]) -> Option<char> {
    match t {
        b"\\t" => Some('\t'),
        b"\\b" => Some('\u{8}'),
        b"\\n" => Some('\n'),
        b"\\r" => Some('\r'),
        b"\\'" => Some('\''),
        b"\\\"" => Some('"'),
        b"\\\\" => Some('\\'),
        b"\\$" => Some('$'),
        _ if t.len() == 6 && t.starts_with(b"\\u") => char::from_u32(u32::from_str_radix(std::str::from_utf8(&t[2..]).ok()?, 16).ok()?),
        _ => None,
    }
}

/// `sql.matches(".*\\bSTRING\\b.*")`.
fn matches_string_word(sql: &str) -> bool {
    if sql.chars().any(|c| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')) {
        return false;
    }
    let mut from = 0;
    while let Some(i) = sql[from..].find("STRING") {
        let at = from + i;
        let end = at + 6;
        let before = sql[..at].chars().next_back();
        let after = sql[end..].chars().next();
        let left_ok = match before {
            None => Some(true),
            Some(c) => boundary_char(c),
        };
        let right_ok = match after {
            None => Some(true),
            Some(c) => boundary_char(c),
        };
        if left_ok == Some(true) && right_ok == Some(true) {
            return true;
        }
        from = at + 1;
    }
    false
}

/// Whether a character next to a word character makes a word boundary: `Some(true)` for a
/// non-word character, `Some(false)` for a word character, `None` where it could be a
/// non-spacing mark (which Java's `\b` joins to the word before it).
fn boundary_char(c: char) -> Option<bool> {
    if c.is_ascii_alphanumeric() || c == '_' {
        Some(false)
    } else if (c as u32) < 0x300 {
        Some(true)
    } else {
        None
    }
}
