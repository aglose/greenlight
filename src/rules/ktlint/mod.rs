//! ktlint's standard rule set (ktlint 1.8.0), check mode.
//!
//! A ktlint rule here is a `KtRule` of origin `Ktlint` whose id is ktlint's own
//! (`standard:no-semi`). It runs in the same walk as every other rule: on nodes (`kinds`), on
//! tokens (`tokens`, a walk over the token array the engine makes once for all such rules), or on
//! the file (`file`). It sees white space and comments through `crate::kotlin::leaves`, and the
//! file's `.editorconfig` through `out.ktlint` (see [`props`]).
//!
//! What ktlint decides per file, the engine decides per file too: which rules run
//! (`ktlint_code_style`, `ktlint_standard_<rule>`, `ktlint_experimental`, `ktlint = disabled`:
//! [`enabled`]), and which findings `@Suppress("ktlint:standard:<rule>")` and its kin hide
//! ([`Suppressions`]); identical findings are reported once, as ktlint's set of errors does.
//!
//! ktlint reports in check mode against the file as it is: its lint runs every rule once on the
//! unmodified tree, without autocorrect (`KtLintRuleEngine.lint` with `NoneAutocorrectHandler`).

use crate::editorconfig::Props;
use crate::kotlin::{KtFile, K, T};
use crate::rules::psi::{comment_binder, psi_start, trailing_end, Binds};
use crate::rules::{KtRule, Registry, RuleMeta, Sink};

mod comment_util;
pub mod fix;
mod fix_blank_lines;
mod fix_bracing;
mod fix_comments;
mod fix_signatures;
mod fix_spacing;
mod fix_wrapping;
pub(crate) mod imports;
pub mod inventory;
mod line_util;
mod naming_util;
pub mod psi_ast;
mod spacing2_util;
mod trailing_comma;
mod tree_util;
pub mod util;

// The rules: a `mod` line each here, and a line each in the list below, which registers them. The
// list's macro does not make the `mod` lines itself: to rustc, a macro call in any file declared that
// way (`format!`, `matches!`) is part of the list's, so one more rule in it would have an
// incremental build recompile all of them.
mod annotation;
mod annotation_spacing;
mod argument_list_wrapping;
mod backing_property_naming;
mod binary_expression_wrapping;
mod blank_line_before_declaration;
mod blank_line_between_when_conditions;
mod block_comment_initial_star_alignment;
mod chain_method_continuation;
mod chain_wrapping;
mod class_naming;
mod class_signature;
mod colon_spacing;
mod comma_spacing;
mod comment_spacing;
mod comment_wrapping;
mod condition_wrapping;
mod context_receiver_list_wrapping;
mod context_receiver_wrapping;
mod curly_spacing;
mod discouraged_comment_location;
mod dot_spacing;
mod double_colon_spacing;
mod enum_entry_name_case;
mod enum_wrapping;
mod expression_operand_wrapping;
mod filename;
mod final_newline;
mod fun_keyword_spacing;
mod function_expression_body;
mod function_literal;
mod function_naming;
mod function_signature;
mod function_return_type_spacing;
mod function_start_of_body_spacing;
mod function_type_modifier_spacing;
mod function_type_reference_spacing;
mod if_else_bracing;
mod if_else_wrapping;
mod import_ordering;
mod indent;
mod kdoc;
mod kdoc_wrapping;
mod ktlint_suppression;
mod keyword_spacing;
mod max_line_length;
mod mixed_condition_operators;
mod modifier_list_spacing;
mod modifier_order;
mod multiline_if_else;
mod multiline_expression_wrapping;
mod multiline_loop;
mod no_blank_line_before_rbrace;
mod no_blank_line_in_list;
mod no_blank_lines_in_chained_method_calls;
mod no_consecutive_blank_lines;
mod no_consecutive_comments;
mod no_empty_class_body;
mod no_empty_file;
mod no_empty_first_line_in_class_body;
mod no_empty_first_line_in_method_block;
mod no_line_break_after_else;
mod no_line_break_before_assignment;
mod no_multi_spaces;
mod no_semi;
mod no_single_line_block_comment;
mod no_trailing_spaces;
mod no_unit_return;
mod no_unused_imports;
mod no_wildcard_imports;
mod nullable_type_spacing;
mod op_spacing;
mod package_name;
mod parameter_list_spacing;
mod parameter_list_wrapping;
mod parameter_wrapping;
mod paren_spacing;
mod property_naming;
mod property_wrapping;
mod range_spacing;
mod spacing_around_angle_brackets;
mod spacing_between_declarations_with_annotations;
mod spacing_between_declarations_with_comments;
mod spacing_between_function_name_and_opening_parenthesis;
mod square_brackets_spacing;
mod statement_wrapping;
mod string_template;
mod string_template_indent;
mod then_spacing;
mod trailing_comma_on_call_site;
mod trailing_comma_on_declaration_site;
mod try_catch_finally_spacing;
mod type_argument_comment;
mod type_argument_list_spacing;
mod type_parameter_comment;
mod type_parameter_list_spacing;
mod unary_op_spacing;
mod unnecessary_parentheses_before_trailing_lambda;
mod value_argument_comment;
mod value_parameter_comment;
mod when_entry_bracing;
mod wrapping;

/// The ported rules: one file each, named after the rule, each with a `Rule` that has `new()`.
macro_rules! ported {
    ($($m:ident),* $(,)?) => {
        fn ported() -> Vec<Box<dyn KtRule>> {
            vec![$(Box::new($m::Rule::new()) as Box<dyn KtRule>),*]
        }

        pub fn by_id(id: &str) -> Option<Box<dyn KtRule>> {
            ported().into_iter().find(|r| r.meta().id == id)
        }
    };
}

ported! {
    annotation,
    annotation_spacing,
    argument_list_wrapping,
    backing_property_naming,
    binary_expression_wrapping,
    blank_line_before_declaration,
    blank_line_between_when_conditions,
    block_comment_initial_star_alignment,
    chain_method_continuation,
    chain_wrapping,
    class_naming,
    class_signature,
    colon_spacing,
    comma_spacing,
    comment_spacing,
    comment_wrapping,
    condition_wrapping,
    context_receiver_list_wrapping,
    context_receiver_wrapping,
    curly_spacing,
    discouraged_comment_location,
    dot_spacing,
    double_colon_spacing,
    enum_entry_name_case,
    enum_wrapping,
    expression_operand_wrapping,
    filename,
    final_newline,
    fun_keyword_spacing,
    function_expression_body,
    function_literal,
    function_naming,
    function_signature,
    function_return_type_spacing,
    function_start_of_body_spacing,
    function_type_modifier_spacing,
    function_type_reference_spacing,
    if_else_bracing,
    if_else_wrapping,
    import_ordering,
    indent,
    kdoc,
    kdoc_wrapping,
    ktlint_suppression,
    keyword_spacing,
    max_line_length,
    mixed_condition_operators,
    modifier_list_spacing,
    modifier_order,
    multiline_if_else,
    multiline_expression_wrapping,
    multiline_loop,
    no_blank_line_before_rbrace,
    no_blank_line_in_list,
    no_blank_lines_in_chained_method_calls,
    no_consecutive_blank_lines,
    no_consecutive_comments,
    no_empty_class_body,
    no_empty_file,
    no_empty_first_line_in_class_body,
    no_empty_first_line_in_method_block,
    no_line_break_after_else,
    no_line_break_before_assignment,
    no_multi_spaces,
    no_semi,
    no_single_line_block_comment,
    no_trailing_spaces,
    no_unit_return,
    no_unused_imports,
    no_wildcard_imports,
    nullable_type_spacing,
    op_spacing,
    package_name,
    parameter_list_spacing,
    parameter_list_wrapping,
    parameter_wrapping,
    paren_spacing,
    property_naming,
    property_wrapping,
    range_spacing,
    spacing_around_angle_brackets,
    spacing_between_declarations_with_annotations,
    spacing_between_declarations_with_comments,
    spacing_between_function_name_and_opening_parenthesis,
    square_brackets_spacing,
    statement_wrapping,
    string_template,
    string_template_indent,
    then_spacing,
    trailing_comma_on_call_site,
    trailing_comma_on_declaration_site,
    try_catch_finally_spacing,
    type_argument_comment,
    type_argument_list_spacing,
    type_parameter_comment,
    type_parameter_list_spacing,
    unary_op_spacing,
    unnecessary_parentheses_before_trailing_lambda,
    value_argument_comment,
    value_parameter_comment,
    when_entry_bracing,
    wrapping,
}

/// The meta of a ktlint rule, by id.
pub fn meta(id: &str) -> &'static RuleMeta {
    inventory::METAS.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("unknown ktlint rule {id}"))
}

fn index(id: &str) -> Option<usize> {
    inventory::METAS.iter().position(|m| m.id == id)
}

pub fn register(r: &mut Registry) {
    r.kt.extend(ported());
}

/// Every ktlint rule greenlight knows of, and whether it is implemented.
pub fn known() -> Vec<(&'static RuleMeta, bool)> {
    let done: Vec<&'static str> = ported().iter().map(|r| r.meta().id).collect();
    inventory::METAS.iter().map(|m| (m, done.contains(&m.id))).collect()
}

// --- .editorconfig ------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CodeStyle {
    KtlintOfficial,
    IntellijIdea,
    AndroidStudio,
}

/// Precomputed ktlint properties derived once per interned [`Props`], avoiding repeated map
/// lookups, string parsing, and `.to_ascii_lowercase()` allocations on every AST node.
pub(crate) struct EcCached {
    code_style: CodeStyle,
    max_line_length: i32,
    wrapping_max_line_length: i32,
    indent_size: i32,
    insert_final_newline: bool,
    formatter_tags: Option<(String, String)>,
    fn_naming_ignore_anns: Box<[Box<str>]>,
    arg_list_wrapping_ignore_count: usize,
    imports_layout: Box<[imports::PatternEntry]>,
    imports_layout_message: &'static str,
    imports_layout_custom: bool,
}

impl EcCached {
    fn compute(props: &Props) -> EcCached {
        let code_style = match props.get("ktlint_code_style") {
            Some(v) if v.eq_ignore_ascii_case("intellij_idea") => CodeStyle::IntellijIdea,
            Some(v) if v.eq_ignore_ascii_case("android_studio") => CodeStyle::AndroidStudio,
            _ => CodeStyle::KtlintOfficial,
        };
        let default_mll = match code_style {
            CodeStyle::KtlintOfficial => 140,
            CodeStyle::AndroidStudio => 100,
            CodeStyle::IntellijIdea => i32::MAX,
        };
        let max_line_length = match props.get("max_line_length") {
            None => default_mll,
            Some(v) if v.eq_ignore_ascii_case("off") => i32::MAX,
            Some(v) => match v.parse::<i32>() {
                Ok(n) if n > 0 => n,
                Ok(-1) => i32::MAX,
                _ => default_mll,
            },
        };
        let indent_size = if props.raw("indent_size").is_some_and(|v| v.eq_ignore_ascii_case("unset")) {
            -1
        } else {
            match props.get("indent_size").and_then(|v| v.parse::<i32>().ok()) {
                Some(n) if n > 0 => n,
                _ => 4,
            }
        };
        let insert_final_newline = !props.get("insert_final_newline").is_some_and(|v| v.eq_ignore_ascii_case("false"));
        let wrapping_max_line_length = if enabled_uncached(props, "standard:max-line-length", code_style) {
            max_line_length
        } else {
            i32::MAX
        };
        let formatter_tags = if props.get("ij_formatter_tags_enabled").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
            let off = props.get("ij_formatter_off_tag").unwrap_or("@formatter:off").to_lowercase();
            let on = props.get("ij_formatter_on_tag").unwrap_or("@formatter:on").to_lowercase();
            Some((off, on))
        } else {
            None
        };
        let fn_naming_ignore_anns: Box<[Box<str>]> = match props.raw("ktlint_function_naming_ignore_when_annotated_with") {
            None => Box::new([]),
            Some(v) => v.split(',').map(|s| Box::<str>::from(s.trim())).collect(),
        };
        let default_arg_ignore = if code_style == CodeStyle::KtlintOfficial { usize::MAX } else { 8 };
        let arg_list_wrapping_ignore_count = match props.raw("ktlint_argument_list_wrapping_ignore_when_parameter_count_greater_or_equal_than") {
            None => default_arg_ignore,
            Some(v) if v.eq_ignore_ascii_case("unset") => usize::MAX,
            Some(v) => match v.parse::<i64>() {
                Ok(x) if x > 0 => x as usize,
                _ => default_arg_ignore,
            },
        };
        let (imports_layout, imports_layout_message, imports_layout_custom) = import_ordering::resolve_layout(props.get("ij_kotlin_imports_layout"), code_style);
        EcCached {
            code_style,
            max_line_length,
            wrapping_max_line_length,
            indent_size,
            insert_final_newline,
            formatter_tags,
            fn_naming_ignore_anns,
            arg_list_wrapping_ignore_count,
            imports_layout,
            imports_layout_message,
            imports_layout_custom,
        }
    }
}

#[inline]
fn cached(props: &Props) -> &EcCached {
    props.ktlint_cache.get_or_init(|| EcCached::compute(props))
}

/// The `.editorconfig` properties a ktlint rule reads, with ktlint's defaults.
pub struct EcView<'a> {
    pub props: &'a Props,
}

impl<'a> EcView<'a> {
    #[inline]
    pub fn get(&self, key: &str) -> Option<&'a str> {
        self.props.get(key)
    }

    /// `ktlint_code_style`: an unknown value is the default, `ktlint_official`.
    #[inline]
    pub fn code_style(&self) -> CodeStyle {
        cached(self.props).code_style
    }

    /// `max_line_length`: `off` (or `-1`) is no limit (`i32::MAX`); unset, or not a positive
    /// number, the code style's default (140, 100, or no limit for `intellij_idea`).
    #[inline]
    pub fn max_line_length(&self) -> i32 {
        cached(self.props).max_line_length
    }

    /// `indent_size`: -1 when `unset` (ktlint's indent config is then disabled), else 4 unless a
    /// positive number is given.
    #[inline]
    pub fn indent_size(&self) -> i32 {
        cached(self.props).indent_size
    }

    /// `insert_final_newline`: true unless `false`.
    #[inline]
    pub fn insert_final_newline(&self) -> bool {
        cached(self.props).insert_final_newline
    }

    #[inline]
    pub(super) fn fn_naming_ignore_anns(&self) -> &[Box<str>] {
        &cached(self.props).fn_naming_ignore_anns
    }

    #[inline]
    pub(super) fn arg_list_wrapping_ignore_count(&self) -> usize {
        cached(self.props).arg_list_wrapping_ignore_count
    }

    #[inline]
    pub(super) fn imports_layout(&self) -> (&[imports::PatternEntry], &'static str, bool) {
        let c = cached(self.props);
        (&c.imports_layout, c.imports_layout_message, c.imports_layout_custom)
    }

    /// A boolean property: `true`/`false` as written, else the default.
    #[inline]
    pub fn bool(&self, key: &str, default: bool) -> bool {
        match self.get(key) {
            Some(v) if v.eq_ignore_ascii_case("true") => true,
            Some(v) if v.eq_ignore_ascii_case("false") => false,
            _ => default,
        }
    }
}

static EMPTY: std::sync::OnceLock<Props> = std::sync::OnceLock::new();

/// The `.editorconfig` in effect for the file being checked.
pub fn props(out: &Sink) -> EcView<'_> {
    match &out.ktlint {
        Some(p) => EcView { props: p },
        None => EcView { props: EMPTY.get_or_init(Props::default) },
    }
}

/// `enabled`, `disabled`, or anything else (not a valid value: as if absent).
#[inline]
fn execution(props: &Props, key: &str) -> Option<bool> {
    let v = props.get(key)?;
    if v.eq_ignore_ascii_case("enabled") {
        Some(true)
    } else if v.eq_ignore_ascii_case("disabled") {
        Some(false)
    } else {
        None
    }
}

/// Whether ktlint runs a rule on a file with these properties (`RuleExecutionRuleFilter`, then
/// `RunAfterRuleFilter` for the rules that run only after another one is loaded and enabled).
/// The line length the rules other than `max-line-length` keep to: `max_line_length`, or no limit
/// when `standard:max-line-length` does not run, whether its own property or its rule set's
/// (`ktlint_standard = disabled`) turns it off.
#[inline]
pub fn wrapping_max_line_length(props: &Props) -> i32 {
    cached(props).wrapping_max_line_length
}

fn enabled_uncached(props: &Props, id: &str, code_style: CodeStyle) -> bool {
    if execution(props, "ktlint") == Some(false) {
        return false;
    }
    if let Some(i) = index(id) {
        if !enabled_alone_cs(props, i, code_style) {
            return false;
        }
        return inventory::INFO[i].needs.iter().all(|n| index(n).is_some_and(|j| enabled_alone_cs(props, j, code_style)));
    }
    let (set, name) = id.split_once(':').unwrap_or(("custom", id));
    if let Some(on) = execution(props, &format!("ktlint_{set}_{name}")) {
        return on;
    }
    execution(props, &format!("ktlint_{set}")).unwrap_or(true)
}

pub fn enabled(props: &Props, id: &str) -> bool {
    enabled_with_default(props, id, true)
}

/// Like [`enabled`], falling back to `default_active` for non-built-in (custom plugin) rules
/// when `.editorconfig` does not explicitly enable or disable the rule or its rule set.
pub fn enabled_with_default(props: &Props, id: &str, default_active: bool) -> bool {
    if execution(props, "ktlint") == Some(false) {
        return false;
    }
    if let Some(i) = index(id) {
        let cs = cached(props).code_style;
        if !enabled_alone_cs(props, i, cs) {
            return false;
        }
        return inventory::INFO[i].needs.iter().all(|n| index(n).is_some_and(|j| enabled_alone_cs(props, j, cs)));
    }
    let (set, name) = id.split_once(':').unwrap_or(("custom", id));
    if let Some(on) = execution(props, &format!("ktlint_{set}_{name}")) {
        return on;
    }
    match execution(props, &format!("ktlint_{set}")) {
        Some(on) => on,
        None => default_active,
    }
}

fn enabled_alone_cs(props: &Props, i: usize, code_style: CodeStyle) -> bool {
    let id = inventory::METAS[i].id;
    let info = &inventory::INFO[i];
    let (set, name) = id.split_once(':').unwrap_or(("standard", id));
    let rule_key = format!("ktlint_{set}_{name}");
    let set_key = format!("ktlint_{set}");
    let rule = execution(props, &rule_key);
    if let Some(on) = rule {
        return on;
    }
    let set_exec = execution(props, &set_key);
    let official = || code_style == CodeStyle::KtlintOfficial && set_exec != Some(false);
    let experimental = || execution(props, "ktlint_experimental") == Some(true) && set_exec != Some(false);
    if info.experimental && info.official_only {
        experimental() && official()
    } else if info.experimental {
        experimental()
    } else if info.official_only {
        official()
    } else if info.only_when_enabled {
        false
    } else {
        set_exec != Some(false)
    }
}

/// Turn off, for one file, the ktlint rules its `.editorconfig` does not run.
pub fn apply_execution(props: &Props, rules: &[u16], metas: &[&'static RuleMeta], on: &mut [bool]) {
    for &r in rules {
        let r = r as usize;
        if on[r] && !enabled_with_default(props, metas[r].id, metas[r].default_active) {
            on[r] = false;
        }
    }
}

/// `apply_execution`, with which of `rules` each set of properties runs worked out once: files
/// share a handful of `.editorconfig` property sets (`EditorConfigs::props_for` gives each one
/// `Arc`), and the answer depends on the properties alone.
#[derive(Default)]
pub struct Execution {
    known: Vec<(std::sync::Arc<Props>, Vec<bool>)>,
}

impl Execution {
    pub fn apply(&mut self, props: &std::sync::Arc<Props>, rules: &[u16], metas: &[&'static RuleMeta], on: &mut [bool]) {
        let i = match self.known.iter().position(|(p, _)| std::sync::Arc::ptr_eq(p, props)) {
            Some(i) => i,
            None => {
                let runs = rules.iter().map(|&r| enabled_with_default(props, metas[r as usize].id, metas[r as usize].default_active)).collect();
                self.known.push((props.clone(), runs));
                self.known.len() - 1
            }
        };
        for (&r, &runs) in rules.iter().zip(&self.known[i].1) {
            if !runs {
                on[r as usize] = false;
            }
        }
    }
}

// --- Suppression ----------------------------------------------------------------------------------

/// `@Suppress` / `@SuppressWarnings` with ktlint's ids, as ranges of the file (ktlint's
/// `SuppressionLocator`): an annotation suppresses what is reported at an offset inside the
/// element it annotates (its text range, with the comments the parser binds to it).
#[derive(Default)]
pub struct Suppressions {
    /// (first offset, last offset inclusive, rule ids; empty: every rule).
    hints: Vec<(u32, u32, Vec<String>)>,
}

/// The ids other tools use that ktlint also takes (`SUPPRESS_ANNOTATION_RULE_MAP`).
const ALIASES: &[(&str, &[&str])] = &[
    ("EnumEntryName", &["standard:enum-entry-name-case"]),
    ("RemoveCurlyBracesFromTemplate", &["standard:string-template"]),
    ("ClassName", &["standard:class-naming"]),
    ("FunctionName", &["standard:function-naming"]),
    ("LocalVariableName", &["standard:backing-property-naming"]),
    ("PackageName", &["standard:package-name"]),
    ("PropertyName", &["standard:property-naming", "standard:backing-property-naming"]),
    ("ConstPropertyName", &["standard:property-naming"]),
    ("ObjectPropertyName", &["standard:property-naming", "standard:backing-property-naming"]),
    ("PrivatePropertyName", &["standard:property-naming"]),
    ("UnusedImport", &["standard:no-unused-imports"]),
];

/// Node kinds that are `KtAnnotated` in PSI: what an annotation's suppression covers.
fn is_annotated(k: K) -> bool {
    matches!(
        k,
        K::File
            | K::Class
            | K::ObjectDeclaration
            | K::Fun
            | K::Property
            | K::DestructuringDeclaration
            | K::TypeAlias
            | K::PrimaryConstructor
            | K::SecondaryConstructor
            | K::ClassInitializer
            | K::EnumEntry
            | K::PropertyAccessor
            | K::ValueParameter
            | K::TypeParameter
            | K::TypeReference
            | K::Annotated
            | K::FunctionLiteral
            | K::Script
            | K::DestructuringEntry
    )
}

impl Suppressions {
    pub fn of(f: &KtFile, props: Option<&Props>) -> Suppressions {
        let mut s = Suppressions::default();
        if let Some((off, on)) = formatter_tags(props) {
            s.hints.extend(formatter_tag_hints(f, &off, &on));
        }
        if !f.src.windows(8).any(|w| w == b"Suppress") {
            return s;
        }
        let tree = f.tree;
        for n in 0..tree.len() {
            if tree.k(n) != K::AnnotationEntry {
                continue;
            }
            // The callee's type reference text: `Suppress` or `SuppressWarnings` exactly.
            let Some(ty) = tree.child(n, K::TypeReference) else { continue };
            let name = f.text(ty);
            if name != b"Suppress" && name != b"SuppressWarnings" {
                continue;
            }
            let mut ids: Vec<String> = Vec::new();
            let mut all = false;
            for a in tree.descendants(n) {
                if tree.k(a) != K::ValueArgument {
                    continue;
                }
                let text = f.text_str(a);
                let text = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(text);
                if text == "ktlint" {
                    all = true;
                } else if let Some(rest) = text.strip_prefix("ktlint:") {
                    ids.push(if rest.contains(':') { rest.to_string() } else { format!("standard:{rest}") });
                } else if let Some((_, to)) = ALIASES.iter().find(|(k, _)| *k == text) {
                    ids.extend(to.iter().map(|s| s.to_string()));
                }
            }
            if ids.is_empty() && !all {
                continue;
            }
            // The nearest `KtAnnotated` ancestor (a file annotation's is the file).
            let mut owner = tree.parent_of(n);
            while let Some(o) = owner {
                if is_annotated(tree.k(o)) {
                    break;
                }
                owner = tree.parent_of(o);
            }
            let Some(o) = owner else { continue };
            let (start, end) = if tree.k(o) == K::File {
                (0, f.src.len() as u32)
            } else {
                let start = psi_start(f, o);
                let mut end = f.span(o).1;
                if comment_binder(f, o) != Binds::Nothing {
                    let limit = f.tok(tree.tok_end[o as usize].min(f.lexed.toks.len() as u32 - 1)).start;
                    end = trailing_end(f, end, limit);
                }
                (start, end)
            };
            s.hints.push((start, end.saturating_sub(1), if all { Vec::new() } else { ids }));
        }
        s
    }

    pub fn suppressed(&self, off: u32, id: &str) -> bool {
        // `IgnoreKtlintSuppressions`: `no-unused-imports` reports whatever `@Suppress` says.
        if id == "standard:no-unused-imports" || id == "internal:ktlint-suppression" {
            return false;
        }
        self.hints.iter().any(|(s, e, ids)| *s <= off && off <= *e && (ids.is_empty() || ids.iter().any(|i| i == id)))
    }
}

/// The formatter tags (`ij_formatter_off_tag`, `ij_formatter_on_tag`, lower-cased as ktlint reads
/// them) when `ij_formatter_tags_enabled` is true.
pub fn formatter_tags(props: Option<&Props>) -> Option<(String, String)> {
    cached(props?).formatter_tags.clone()
}

/// The ranges between formatter tags (`SuppressionLocator`): a comment whose first word is the off
/// tag opens one, for the rule ids that follow it (none: every rule); the next comment with the on
/// tag and the same ids closes it. One left open runs to the `}` of the node holding the comment,
/// or else to the end of the element after it.
fn formatter_tag_hints(f: &KtFile, off: &str, on: &str) -> Vec<(u32, u32, Vec<String>)> {
    use crate::kotlin::token::CommentKind;
    let mut hints = Vec::new();
    let mut open: Vec<(u32, Vec<String>)> = Vec::new();
    for (c, cm) in f.lexed.comments.iter().enumerate() {
        if !matches!(cm.kind, CommentKind::Line | CommentKind::Block) {
            continue;
        }
        let Ok(raw) = std::str::from_utf8(&f.src[cm.start as usize..cm.end as usize]) else { continue };
        let t = raw.strip_prefix("//").unwrap_or(raw);
        let t = t.strip_prefix("/*").unwrap_or(t);
        let t = t.strip_suffix("*/").unwrap_or(t);
        let t = t.trim_matches(util::kt_whitespace);
        let mut parts = t.split(' ');
        let first = parts.next().unwrap_or("");
        let mut ids: Vec<String> = parts.map(|p| p.to_string()).collect();
        ids.sort();
        ids.dedup();
        if first == off {
            open.push((c as u32, ids));
        } else if first == on {
            if let Some(i) = open.iter().rposition(|(_, o)| *o == ids) {
                let (oc, _) = open.remove(i);
                hints.push((f.lexed.comments[oc as usize].start, cm.start.saturating_sub(1), ids));
            }
        }
    }
    for (oc, ids) in open {
        let cm = f.lexed.comments[oc as usize];
        let parent = comment_util::comment_parent_bound(f, oc);
        let tree = f.tree;
        let rbrace = (!util::is_empty(f, parent))
            .then(|| tree.tok_end[parent as usize] - 1)
            .filter(|&t| f.tok(t).kind == T::RBrace && util::is_own(f, parent, t));
        let end = match rbrace {
            Some(t) => f.tok(t).start.saturating_sub(1),
            None => match util::next_leaf(f, util::Leaf::Comment(oc)) {
                // The element after the comment among its parent's children.
                Some(util::Leaf::Tok(t)) => match tree_util::child_of(f, parent, t) {
                    tree_util::Elem::Node(n) => f.span(n).1,
                    tree_util::Elem::Tok(t) => f.tok(t).end,
                },
                Some(l) => l.end(f),
                None => cm.end,
            },
        };
        hints.push((cm.start, end, ids));
    }
    hints
}

/// Whether a token is one of these kinds.
#[inline]
pub fn is(f: &KtFile, t: u32, kinds: &[T]) -> bool {
    kinds.contains(&f.tok(t).kind)
}

// --- Files the compiler rejects -------------------------------------------------------------------

/// Whether the Kotlin compiler ktlint embeds (2.2.21) would fail to parse a file that greenlight's
/// parser read without error: ktlint then reports only that the file is not valid Kotlin. These
/// are the cases greenlight's parser accepts on purpose (newer syntax, lenient recovery): an
/// unterminated string or comment, a shebang line with no line break after it, a bad character, a
/// doc comment link with a dot no name follows (`[a.]`), `companion { }` blocks, `[a, b]`
/// destructuring, a destructuring declaration at the top level of a `.kt` file, an empty
/// `context()`, and an annotation before `package` without `file:`.
pub fn compiler_rejects(f: &KtFile) -> bool {
    for t in f.lexed.toks.iter() {
        if t.kind == T::Unknown || (t.kind == T::CloseQuote && t.start == t.end) {
            return true;
        }
    }
    for c in f.lexed.comments.iter() {
        // A shebang line the file ends in, with no line break after it.
        if c.kind == crate::kotlin::token::CommentKind::Shebang && c.end as usize == f.src.len() {
            return true;
        }
        if matches!(c.kind, crate::kotlin::token::CommentKind::Block | crate::kotlin::token::CommentKind::KDoc) {
            let text = &f.src[c.start as usize..c.end as usize];
            if text.len() < 4 || !text.ends_with(b"*/") {
                return true;
            }
            if c.kind == crate::kotlin::token::CommentKind::KDoc && crate::kotlin::kdoc::has_link_error(f.src, c.start, c.end) {
                return true;
            }
        }
    }
    let tree = f.tree;
    let script = f.script || f.path.ends_with(".kts");
    for n in 0..tree.len() {
        match tree.k(n) {
            K::CompanionBlock => return true,
            K::DestructuringDeclaration => {
                if !script && tree.parent_of(n) == Some(0) {
                    return true;
                }
                let s = tree.tok_start[n as usize];
                let e = tree.tok_end[n as usize];
                if (s..e).take(3).any(|t| f.tok(t).kind == T::LBracket) {
                    return true;
                }
            }
            K::ContextReceiverList => {
                let s = tree.tok_start[n as usize];
                let e = tree.tok_end[n as usize];
                if e >= s + 3 && f.tok(e - 2).kind == T::LPar && f.tok(e - 1).kind == T::RPar {
                    return true;
                }
            }
            K::AnnotationEntry | K::Annotation if tree.parent_of(n).is_some_and(|p| tree.k(p) == K::FileAnnotationList) => {
                let s = tree.tok_start[n as usize];
                let file = s + 2 < tree.tok_end[n as usize]
                    && f.tok(s + 1).kind == T::Ident
                    && &f.src[f.tok(s + 1).start as usize..f.tok(s + 1).end as usize] == b"file"
                    && f.tok(s + 2).kind == T::Colon;
                if !file {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}
