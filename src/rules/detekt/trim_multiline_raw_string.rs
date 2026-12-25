//! detekt `TrimMultilineRawString` (standard-library).
//!
//! detekt source: detekt-rules-standard-library/src/main/kotlin/dev/detekt/rules/standardlibrary/TrimMultilineRawString.kt
//! Default options: {"trimmingMethods": ["trimIndent", "trimMargin"]}

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "TrimMultilineRawString",
    origin: Origin::Detekt,
    set: "standard-library",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub struct Rule {
    trimming_methods: Vec<String>,
    alpha5: bool,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { trimming_methods: Vec::new(), alpha5: false };
        r.configure(&RuleConfig::empty());
        r
    }
}

/// detekt 2.0.0-alpha.5's test for a raw string, which later releases replaced with
/// `!isSingleQuoted()`: `text.startsWith("\"\"\"") && text.endsWith("\"\"\"")`. A string with an
/// interpolation prefix (`$"""`, `$$"""`) and one that is never closed are not raw strings to it.
pub(super) fn is_alpha5_raw_string(f: &KtFile, s: u32) -> bool {
    let text = f.text(s);
    text.starts_with(b"\"\"\"") && text.ends_with(b"\"\"\"")
}

/// detekt's `isRawStringWithLineBreak`: a `"""` string with a line break in its literal text (one
/// inside a `${…}` does not count).
pub(super) fn is_raw_string_with_line_break(f: &KtFile, s: u32) -> bool {
    let tree = f.tree;
    if !f.first_tok(s).is_raw_string() || f.start_line(s) == f.end_line(s) {
        return false;
    }
    tree.children(s).any(|e| tree.k(e) == K::LiteralStringEntry && f.text(e).contains(&b'\n'))
}

/// detekt's `isTrimmed`: the string is the receiver of a call to one of the trimming methods
/// (`"""…""".trimIndent()`), directly: not in parentheses, not a property access.
pub(super) fn is_trimmed(f: &KtFile, s: u32, trimming_methods: &[String]) -> bool {
    let tree = f.tree;
    let Some(parent) = tree.parent_of(s) else { return false };
    if !matches!(tree.k(parent), K::DotQualified | K::SafeQualified) {
        return false;
    }
    let Some((receiver, selector)) = qualified_parts(f, parent) else { return false };
    if receiver != s || tree.k(selector) != K::Call {
        return false;
    }
    let Some(callee) = tree.first_child(selector) else { return false };
    let name = f.text(callee);
    trimming_methods.iter().any(|m| m.as_bytes() == name)
}

/// detekt's `isExpectedAsConstant`: the string is, itself, the initializer of a `const val`, an
/// argument of an annotation, or the default value of an annotation class's parameter.
fn is_expected_as_constant(f: &KtFile, s: u32) -> bool {
    let tree = f.tree;
    let Some(parent) = tree.parent_of(s) else { return false };
    match tree.k(parent) {
        K::Property => initializer(f, parent) == Some(s) && f.has_modifier(parent, Soft::Const),
        K::ValueArgument => {
            let owner = tree.parent_of(parent).and_then(|list| tree.parent_of(list));
            owner.map_or(false, |o| tree.k(o) == K::AnnotationEntry)
        }
        K::ValueParameter => {
            // The default value: what follows the parameter's `=`.
            if f.own_token(parent, T::Eq).is_none() || tree.last_child(parent) != Some(s) {
                return false;
            }
            let constructor = tree.parent_of(parent).and_then(|list| tree.parent_of(list)).filter(|&c| tree.k(c) == K::PrimaryConstructor);
            let class = constructor.and_then(|c| tree.parent_of(c)).filter(|&c| tree.k(c) == K::Class);
            class.map_or(false, |c| f.has_modifier(c, Soft::Annotation))
        }
        _ => false,
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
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
        if is_raw_string_with_line_break(f, n) && !is_trimmed(f, n, &self.trimming_methods) && !is_expected_as_constant(f, n) {
            out.node(f, n, "Multiline raw strings should be followed by `trimMargin()` or `trimIndent()`");
        }
    }
}
