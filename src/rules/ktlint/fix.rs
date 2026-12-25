//! ktlint fix mode (step 1, #23): byte-exact autofix for standard ktlint rules.
//!
//! Applies non-overlapping byte-range [`Edit`]s in a bounded convergence loop, respecting
//! `.editorconfig` rule execution (`ktlint = disabled`, `ktlint_standard_<rule> = disabled`,
//! `insert_final_newline`, etc.) and `@Suppress` / formatter tags (`Suppressions::of`).
//! Files with syntax errors or rejected by the Kotlin compiler are never modified.

use super::{compiler_rejects, enabled, EcView, Suppressions};
use crate::editorconfig::Props;
use crate::kotlin::token::CommentKind;
use crate::kotlin::{KtFile, KtWorkspace, K, T};

/// A byte-range replacement in a UTF-8 source buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub replacement: String,
}

/// The outcome of running ktlint fix mode on a single file.
#[derive(Clone, Debug)]
pub struct FixResult {
    pub output: String,
    pub changed: bool,
    pub edits_applied: usize,
    pub passes: u32,
}

/// Apply non-overlapping edits in a single pass. Overlapping edits after the first are skipped
/// (to be picked up on the next convergence pass).
pub fn apply_edits(src: &str, mut edits: Vec<Edit>) -> Option<(String, usize)> {
    edits.retain(|e| {
        e.start <= e.end
            && e.end <= src.len()
            && src.is_char_boundary(e.start)
            && src.is_char_boundary(e.end)
            && src.get(e.start..e.end) != Some(e.replacement.as_str())
    });
    if edits.is_empty() {
        return None;
    }
    edits.sort_by_key(|e| (e.start, e.end));
    let mut out = String::with_capacity(src.len());
    let mut cursor = 0usize;
    let mut applied = 0usize;
    for e in edits {
        if e.start < cursor {
            continue;
        }
        out.push_str(&src[cursor..e.start]);
        out.push_str(&e.replacement);
        cursor = e.end;
        applied += 1;
    }
    if applied == 0 {
        return None;
    }
    out.push_str(&src[cursor..]);
    Some((out, applied))
}

/// Marks the end of one site's edits in a fixer's output: a fixer whose corrections depend on
/// what is on a line (its length) calls this before each node it visits. ktlint corrects one
/// node after the other, each on the file as the corrections before it left it; so of the sites
/// that share lines only the first one's edits are applied, and the fixer runs again for the rest.
pub(super) fn site_break(edits: &mut Vec<Edit>) {
    if edits.last().is_some_and(|e| e.start != usize::MAX) {
        edits.push(Edit { start: usize::MAX, end: usize::MAX, replacement: String::new() });
    }
}

/// The edits to apply now, of a fixer's sites in the order it visited them: those of every site
/// whose lines no site before it touches. `true` when a site was left for the next round.
fn select_sites(src: &str, edits: Vec<Edit>) -> (Vec<Edit>, bool) {
    if !edits.iter().any(|e| e.start == usize::MAX) {
        return (edits, false);
    }
    let bytes = src.as_bytes();
    let line_start = |at: usize| bytes[..at.min(bytes.len())].iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1);
    let line_end = |at: usize| bytes[at.min(bytes.len())..].iter().position(|&c| c == b'\n').map_or(bytes.len(), |i| at + i);
    let mut chosen: Vec<Edit> = Vec::new();
    let mut taken: Vec<(usize, usize)> = Vec::new();
    let mut deferred = false;
    let mut group: Vec<Edit> = Vec::new();
    let flush = |group: &mut Vec<Edit>, chosen: &mut Vec<Edit>, taken: &mut Vec<(usize, usize)>, deferred: &mut bool| {
        group.retain(|e| e.start <= e.end && e.end <= bytes.len() && src.get(e.start..e.end) != Some(e.replacement.as_str()));
        if group.is_empty() {
            return;
        }
        let lo = line_start(group.iter().map(|e| e.start).min().unwrap_or(0));
        let hi = line_end(group.iter().map(|e| e.end).max().unwrap_or(0));
        if taken.iter().any(|&(a, b)| lo <= b && a <= hi) {
            *deferred = true;
        } else {
            taken.push((lo, hi));
            chosen.append(group);
        }
        group.clear();
    };
    for e in edits {
        if e.start == usize::MAX {
            flush(&mut group, &mut chosen, &mut taken, &mut deferred);
        } else {
            group.push(e);
        }
    }
    flush(&mut group, &mut chosen, &mut taken, &mut deferred);
    (chosen, deferred)
}

fn rule_active(props: &Props, only: &[String], id: &str) -> bool {
    if !only.is_empty() {
        let short = id.strip_prefix("standard:").unwrap_or(id);
        if !only.iter().any(|o| o == id || o == short) {
            return false;
        }
    }
    enabled(props, id)
}

/// A rule's fixer: the edits that correct what the rule reports in a file.
type Fixer = fn(&KtFile, &Props, &Suppressions, &mut Vec<Edit>);

/// Whether ktlint rule `id` (with or without its `standard:` prefix) has an auto-fixer in greenlight.
pub fn has_fixer(id: &str) -> bool {
    FIXERS.iter().any(|(fid, _)| *fid == id || fid.strip_prefix("standard:") == Some(id))
}

/// Every fixer, by rule id (in the order of the ids).
const FIXERS: &[(&str, Fixer)] = &[
    ("standard:annotation", |f, p, s, e| super::fix_wrapping::fix_annotation(f, p, s, e)),
    ("standard:annotation-spacing", |f, _, s, e| fix_annotation_spacing(f, s, e)),
    ("standard:argument-list-wrapping", |f, p, s, e| super::fix_signatures::fix_argument_list_wrapping(f, p, s, e)),
    ("standard:binary-expression-wrapping", |f, p, s, e| super::fix_wrapping::fix_binary_expression_wrapping(f, p, s, e)),
    ("standard:blank-line-before-declaration", |f, _, s, e| super::fix_blank_lines::fix_blank_line_before_declaration(f, s, e)),
    ("standard:blank-line-between-when-conditions", |f, p, s, e| super::fix_blank_lines::fix_blank_line_between_when_conditions(f, p, s, e)),
    ("standard:block-comment-initial-star-alignment", |f, _, s, e| super::fix_comments::fix_block_comment_initial_star_alignment(f, s, e)),
    ("standard:chain-method-continuation", |f, p, s, e| super::fix_signatures::fix_chain_method_continuation(f, p, s, e)),
    ("standard:chain-wrapping", |f, _, s, e| super::fix_wrapping::fix_chain_wrapping(f, s, e)),
    ("standard:class-signature", |f, p, s, e| super::fix_signatures::fix_class_signature(f, p, s, e)),
    ("standard:colon-spacing", |f, _, s, e| fix_colon_spacing(f, s, e)),
    ("standard:comma-spacing", |f, p, s, e| fix_comma_spacing(f, p, s, e)),
    ("standard:comment-spacing", |f, p, s, e| fix_comment_spacing(f, p, s, e)),
    ("standard:comment-wrapping", |f, _, s, e| super::fix_comments::fix_comment_wrapping(f, s, e)),
    ("standard:context-receiver-list-wrapping", |f, p, s, e| super::fix_wrapping::fix_context_receiver_list_wrapping(f, p, s, e)),
    ("standard:context-receiver-wrapping", |f, p, s, e| super::fix_wrapping::fix_context_receiver_wrapping(f, p, s, e)),
    ("standard:curly-spacing", |f, p, s, e| fix_curly_spacing(f, p, s, e)),
    ("standard:dot-spacing", |f, _, s, e| fix_dot_spacing(f, s, e)),
    ("standard:double-colon-spacing", |f, _, s, e| fix_double_colon_spacing(f, s, e)),
    ("standard:enum-wrapping", |f, p, s, e| super::fix_wrapping::fix_enum_wrapping(f, p, s, e)),
    ("standard:expression-operand-wrapping", |f, p, s, e| super::fix_signatures::fix_expression_operand_wrapping(f, p, s, e)),
    ("standard:final-newline", |f, p, s, e| fix_final_newline(f, p, s, e)),
    ("standard:fun-keyword-spacing", |f, _, s, e| fix_fun_keyword_spacing(f, s, e)),
    ("standard:function-expression-body", |f, p, s, e| super::fix_bracing::fix_function_expression_body(f, p, s, e)),
    ("standard:function-literal", |f, p, s, e| super::fix_signatures::fix_function_literal(f, p, s, e)),
    ("standard:function-return-type-spacing", |f, p, s, e| super::fix_spacing::fix_function_return_type_spacing(f, p, s, e)),
    ("standard:function-signature", |f, p, s, e| super::fix_signatures::fix_function_signature(f, p, s, e)),
    ("standard:function-start-of-body-spacing", |f, _, s, e| fix_function_start_of_body_spacing(f, s, e)),
    ("standard:function-type-modifier-spacing", |f, _, s, e| super::fix_spacing::fix_function_type_modifier_spacing(f, s, e)),
    ("standard:function-type-reference-spacing", |f, _, s, e| super::fix_spacing::fix_function_type_reference_spacing(f, s, e)),
    ("standard:if-else-bracing", |f, p, s, e| super::fix_bracing::fix_if_else_bracing(f, p, s, e)),
    ("standard:if-else-wrapping", |f, p, s, e| super::fix_bracing::fix_if_else_wrapping(f, p, s, e)),
    ("standard:import-ordering", |f, p, s, e| fix_import_ordering(f, p, s, e)),
    ("standard:indent", |f, p, s, e| super::indent::fix_indent(f, p, s, e)),
    ("standard:kdoc-wrapping", |f, _, s, e| super::fix_comments::fix_kdoc_wrapping(f, s, e)),
    ("standard:keyword-spacing", |f, p, s, e| fix_keyword_spacing(f, p, s, e)),
    ("standard:modifier-list-spacing", |f, _, s, e| super::fix_spacing::fix_modifier_list_spacing(f, s, e)),
    ("standard:modifier-order", |f, _, s, e| fix_modifier_order(f, s, e)),
    ("standard:multiline-expression-wrapping", |f, p, s, e| super::fix_wrapping::fix_multiline_expression_wrapping(f, p, s, e)),
    ("standard:multiline-if-else", |f, p, s, e| super::fix_bracing::fix_multiline_if_else(f, p, s, e)),
    ("standard:multiline-loop", |f, p, s, e| super::fix_bracing::fix_multiline_loop(f, p, s, e)),
    ("standard:no-blank-line-before-rbrace", |f, _, s, e| fix_no_blank_line_before_rbrace(f, s, e)),
    ("standard:no-blank-line-in-list", |f, _, s, e| fix_no_blank_line_in_list(f, s, e)),
    ("standard:no-blank-lines-in-chained-method-calls", |f, _, s, e| super::fix_blank_lines::fix_no_blank_lines_in_chained_method_calls(f, s, e)),
    ("standard:no-consecutive-blank-lines", |f, _, s, e| fix_no_consecutive_blank_lines(f, s, e)),
    ("standard:no-empty-class-body", |f, _, s, e| fix_no_empty_class_body(f, s, e)),
    ("standard:no-empty-first-line-in-class-body", |f, _, s, e| fix_no_empty_first_line_in_class_body(f, s, e)),
    ("standard:no-empty-first-line-in-method-block", |f, _, s, e| fix_no_empty_first_line_in_method_block(f, s, e)),
    ("standard:no-line-break-after-else", |f, _, s, e| fix_no_line_break_after_else(f, s, e)),
    ("standard:no-line-break-before-assignment", |f, _, s, e| fix_no_line_break_before_assignment(f, s, e)),
    ("standard:no-multi-spaces", |f, p, s, e| fix_no_multi_spaces(f, p, s, e)),
    ("standard:no-semi", |f, p, s, e| fix_no_semi(f, p, s, e)),
    ("standard:no-single-line-block-comment", |f, p, s, e| fix_no_single_line_block_comment(f, p, s, e)),
    ("standard:no-trailing-spaces", |f, p, s, e| fix_no_trailing_spaces(f, p, s, e)),
    ("standard:no-unit-return", |f, _, s, e| fix_no_unit_return(f, s, e)),
    ("standard:no-unused-imports", |f, _, s, e| fix_no_unused_imports(f, s, e)),
    ("standard:nullable-type-spacing", |f, _, s, e| fix_nullable_type_spacing(f, s, e)),
    ("standard:op-spacing", |f, p, s, e| fix_op_spacing(f, p, s, e)),
    ("standard:parameter-list-spacing", |f, _, s, e| fix_parameter_list_spacing(f, s, e)),
    ("standard:parameter-list-wrapping", |f, p, s, e| super::fix_signatures::fix_parameter_list_wrapping(f, p, s, e)),
    ("standard:parameter-wrapping", |f, p, s, e| super::fix_wrapping::fix_parameter_wrapping(f, p, s, e)),
    ("standard:paren-spacing", |f, p, s, e| fix_paren_spacing(f, p, s, e)),
    ("standard:property-wrapping", |f, p, s, e| super::fix_wrapping::fix_property_wrapping(f, p, s, e)),
    ("standard:range-spacing", |f, p, s, e| fix_range_spacing(f, p, s, e)),
    ("standard:spacing-around-angle-brackets", |f, _, s, e| fix_spacing_around_angle_brackets(f, s, e)),
    ("standard:spacing-between-declarations-with-annotations", |f, _, s, e| super::fix_blank_lines::fix_spacing_between_declarations_with_annotations(f, s, e)),
    ("standard:spacing-between-declarations-with-comments", |f, _, s, e| super::fix_blank_lines::fix_spacing_between_declarations_with_comments(f, s, e)),
    ("standard:spacing-between-function-name-and-opening-parenthesis", |f, _, s, e| fix_spacing_between_fun_name_and_lparen(f, s, e)),
    ("standard:square-brackets-spacing", |f, _, s, e| fix_square_brackets_spacing(f, s, e)),
    ("standard:statement-wrapping", |f, p, s, e| super::fix_wrapping::fix_statement_wrapping(f, p, s, e)),
    ("standard:string-template", |f, _, s, e| fix_string_template(f, s, e)),
    ("standard:string-template-indent", |f, p, s, e| super::fix_wrapping::fix_string_template_indent(f, p, s, e)),
    ("standard:then-spacing", |f, _, s, e| fix_then_spacing(f, s, e)),
    ("standard:trailing-comma-on-call-site", |f, p, s, e| fix_trailing_comma_call(f, p, s, e)),
    ("standard:trailing-comma-on-declaration-site", |f, p, s, e| fix_trailing_comma_decl(f, p, s, e)),
    ("standard:try-catch-finally-spacing", |f, _, s, e| fix_try_catch_finally_spacing(f, s, e)),
    ("standard:type-argument-list-spacing", |f, _, s, e| fix_type_argument_list_spacing(f, s, e)),
    ("standard:type-parameter-list-spacing", |f, _, s, e| fix_type_parameter_list_spacing(f, s, e)),
    ("standard:unary-op-spacing", |f, _, s, e| fix_unary_op_spacing(f, s, e)),
    ("standard:unnecessary-parentheses-before-trailing-lambda", |f, _, s, e| fix_unnecessary_parens_before_trailing_lambda(f, s, e)),
    ("standard:when-entry-bracing", |f, p, s, e| super::fix_bracing::fix_when_entry_bracing(f, p, s, e)),
    ("standard:wrapping", |f, p, s, e| super::fix_wrapping::fix_wrapping(f, p, s, e)),
];

/// The rules ktlint runs as late as possible (`RunAsLateAsPossible`).
const LATE: &[&str] = &[
    "standard:block-comment-initial-star-alignment",
    "standard:indent",
    "standard:max-line-length",
    "standard:string-template-indent",
];

/// The rules that run after others (`RunAfterRule`), each with the rules it waits for when they
/// are on. As ktlint 1.8.0 orders them, whichever of them are on.
const RUN_AFTER: &[(&str, &[&str])] = &[
    ("standard:annotation", &[]),
    ("standard:argument-list-wrapping", &["standard:wrapping", "standard:class-signature", "standard:function-signature"]),
    ("standard:block-comment-initial-star-alignment", &["standard:indent"]),
    ("standard:chain-method-continuation", &["standard:argument-list-wrapping"]),
    ("standard:class-signature", &["standard:wrapping", "standard:no-semi"]),
    ("standard:function-literal", &["standard:chain-method-continuation"]),
    ("standard:function-signature", &["standard:wrapping", "standard:no-semi"]),
    ("standard:indent", &[]),
    ("standard:max-line-length", &["standard:string-template-indent"]),
    ("standard:modifier-list-spacing", &["standard:annotation"]),
    ("standard:no-semi", &["standard:wrapping"]),
    ("standard:no-single-line-block-comment", &[]),
    ("standard:string-template-indent", &["standard:indent"]),
    ("standard:trailing-comma-on-call-site", &["standard:wrapping"]),
    ("standard:trailing-comma-on-declaration-site", &["standard:wrapping"]),
    ("standard:wrapping", &[]),
];

/// The rules whose fixer corrects in more than one application what ktlint's rule corrects in
/// one visit of a node (a signature joined, then its super types or body wrapped): each runs
/// until it has nothing left to do before the next rule's turn.
const MULTI_STEP: &[&str] = &["standard:class-signature", "standard:function-signature", "standard:wrapping"];

/// The fixers of the rules that are on, in ktlint's execution order (`RuleProviderSorter`): by
/// id, the rules that run as late as possible after the others; among each of the two groups,
/// first the rules that wait for no rule, then, one at a time, the first rule whose rules to run
/// after (those that are on) have all been placed.
fn execution_order(props: &Props, only: &[String]) -> Vec<(&'static str, Fixer)> {
    let on = |id: &str| enabled(props, id);
    let mut order: Vec<(&'static str, Fixer)> = Vec::new();
    let mut placed: Vec<&'static str> = Vec::new();
    for late in [false, true] {
        let group: Vec<&(&'static str, Fixer)> = FIXERS.iter().filter(|(id, _)| LATE.contains(id) == late && on(id)).collect();
        let mut waiting: Vec<&(&'static str, Fixer)> = Vec::new();
        for r in group {
            if RUN_AFTER.iter().any(|(id, _)| *id == r.0) {
                waiting.push(r);
            } else {
                placed.push(r.0);
                order.push(*r);
            }
        }
        while !waiting.is_empty() {
            let ready = waiting.iter().position(|r| {
                let after = RUN_AFTER.iter().find(|(id, _)| *id == r.0).map_or(&[][..], |(_, a)| *a);
                // A rule to run after that has no fixer here changes nothing: it counts as placed.
                after.iter().all(|a| !on(a) || placed.contains(a) || !FIXERS.iter().any(|(id, _)| id == a))
            });
            let r = waiting.remove(ready.unwrap_or(0));
            placed.push(r.0);
            order.push(*r);
        }
    }
    order.retain(|(id, _)| rule_active(props, only, id));
    order
}

/// Format a Kotlin source string with all enabled ktlint fixers: as ktlint does, one rule after
/// the other in its execution order, each on the file as the rules before it left it, and all of
/// them again as long as one of them changed something.
pub fn fix_source(path: &str, src: &str, props: &Props, only: &[String]) -> FixResult {
    use std::hash::{Hash, Hasher};
    let script = path.ends_with(".kts");
    let order = execution_order(props, only);
    let mut cur = src.to_string();
    let mut total_edits = 0usize;
    let mut passes = 0u32;
    // The texts the file had after each run of the rules, the one it came with included: when
    // rules undo each other's work for ever the file is left at the first text seen twice, which
    // the next call then leaves alone.
    let mut seen: std::collections::HashSet<u64> = std::collections::HashSet::new();
    {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        cur.hash(&mut h);
        seen.insert(h.finish());
    }
    let mut ws = KtWorkspace::default();
    let mut supp = Suppressions::default();
    // Whether `ws` and `supp` are those of `cur`.
    let mut parsed = false;
    // The text before the last fixer's edits and that fixer, until the result is known to parse.
    let mut undo: Option<(String, usize, usize)> = None;
    // Fixers whose edits broke the file: not run again.
    let mut banned: Vec<usize> = Vec::new();

    'runs: for _ in 0..12 {
        let mut mutated = false;
        for (i, (id, fixer)) in order.iter().enumerate() {
            if banned.contains(&i) {
                continue;
            }
            if !parsed {
                loop {
                    let bytes = cur.as_bytes();
                    if script {
                        ws.parse_script(bytes);
                    } else {
                        ws.parse(bytes);
                    }
                    let ok = ws.syntax_errors == 0 && {
                        let f = KtFile::new(path, bytes, &ws.lexed, &ws.tree);
                        let ok = !compiler_rejects(&f);
                        if ok {
                            supp = Suppressions::of(&f, Some(props));
                        }
                        ok
                    };
                    if ok {
                        undo = None;
                        break;
                    }
                    // A file that does not parse is never modified; edits that broke it are undone.
                    match undo.take() {
                        Some((before, by, n)) => {
                            cur = before;
                            banned.push(by);
                            total_edits -= n;
                        }
                        None => break 'runs,
                    }
                }
                parsed = true;
                if banned.contains(&i) {
                    continue;
                }
            }
            // A fixer that leaves sites for the next round runs again on what it made of the file;
            // so does one that corrects in steps what ktlint corrects in one visit of a node.
            let mut steps = if MULTI_STEP.contains(id) { 4 } else { 0 };
            let mut slot_seen: Vec<u64> = Vec::new();
            for round in 0..200 {
                if round > 0 {
                    let bytes = cur.as_bytes();
                    if script {
                        ws.parse_script(bytes);
                    } else {
                        ws.parse(bytes);
                    }
                    let f = KtFile::new(path, bytes, &ws.lexed, &ws.tree);
                    if ws.syntax_errors > 0 || compiler_rejects(&f) {
                        // Left unparsed: the check before the next fixer undoes the last edits.
                        break;
                    }
                    supp = Suppressions::of(&f, Some(props));
                    parsed = true;
                    undo = None;
                }
                let (next, again) = {
                    let f = KtFile::new(path, cur.as_bytes(), &ws.lexed, &ws.tree);
                    let mut edits = Vec::new();
                    fixer(&f, props, &supp, &mut edits);
                    let (edits, again) = select_sites(&cur, edits);
                    (apply_edits(&cur, edits), again)
                };
                let Some((next, n)) = next else { break };
                undo = Some((std::mem::replace(&mut cur, next), i, n));
                parsed = false;
                mutated = true;
                total_edits += n;
                passes += 1;
                if !again {
                    if steps == 0 {
                        break;
                    }
                    steps -= 1;
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    cur.hash(&mut h);
                    if slot_seen.contains(&h.finish()) {
                        break;
                    }
                    slot_seen.push(h.finish());
                }
            }
        }
        if !mutated {
            break;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        cur.hash(&mut h);
        if !seen.insert(h.finish()) {
            break;
        }
    }
    // The last edits, if the file does not parse with them, are undone too.
    if let Some((before, _, n)) = undo {
        let bytes = cur.as_bytes();
        if script {
            ws.parse_script(bytes);
        } else {
            ws.parse(bytes);
        }
        if ws.syntax_errors > 0 || compiler_rejects(&KtFile::new(path, bytes, &ws.lexed, &ws.tree)) {
            cur = before;
            total_edits -= n;
        }
    }

    let changed = cur != src;
    FixResult { output: cur, changed, edits_applied: total_edits, passes }
}

// ---------------------------------------------------------------------------------------------
// Helpers

/// What the check rule `id` reports in this file, as (offset, message), without what a
/// suppression covers: a fixer that goes by it edits exactly where its rule reports.
pub(super) fn rule_findings(f: &KtFile, props: &Props, supp: &Suppressions, id: &str) -> Vec<(u32, String)> {
    let Some(rule) = super::by_id(id) else { return Vec::new() };
    let mut sink = crate::rules::Sink::new();
    sink.ktlint = Some(std::sync::Arc::new(props.clone()));
    rule.file(f, &mut sink);
    let kinds = rule.kinds();
    if !kinds.is_empty() {
        for n in 0..f.tree.len() {
            if kinds.contains(&f.tree.k(n)) {
                rule.node(f, n, &mut sink);
            }
        }
    }
    let tok_kinds = rule.tokens();
    let gaps = rule.wants_gaps();
    if gaps || !tok_kinds.is_empty() {
        let toks = &f.lexed.toks;
        for t in 0..toks.len() {
            if gaps {
                let from = if t > 0 {
                    toks[t - 1].end
                } else if f.src.starts_with(&[0xEF, 0xBB, 0xBF]) {
                    3
                } else {
                    0
                };
                if from < toks[t].start {
                    rule.gap(f, t as u32, from, toks[t].start, &mut sink);
                }
            }
            if tok_kinds.contains(&toks[t].kind) {
                rule.token(f, t as u32, &mut sink);
            }
        }
    }
    sink.raw.into_iter().filter(|r| r.line == 0 && !supp.suppressed(r.off, id)).map(|r| (r.off, r.msg)).collect()
}

/// ktlint's `ASTNode.indent()` for a node that starts at `off`: a line break, then what follows
/// the last line break of the nearest white space before it that holds one.
pub(super) fn indent_before(f: &KtFile, off: u32) -> String {
    let cs = &f.lexed.comments;
    let toks = &f.lexed.toks;
    let mut i = (off as usize).min(f.src.len());
    while let Some(nl) = f.src[..i].iter().rposition(|&c| c == b'\n') {
        // A line break of white space: in no comment and no token (a string's, say).
        let ci = cs.partition_point(|c| c.end as usize <= nl);
        let ti = toks.partition_point(|t| t.end as usize <= nl);
        let in_comment = ci < cs.len() && cs[ci].start as usize <= nl;
        let in_tok = ti < toks.len() && (toks[ti].start as usize) <= nl;
        if !in_comment && !in_tok {
            let mut e = f.src.len();
            if ci < cs.len() {
                e = e.min(cs[ci].start as usize);
            }
            if ti < toks.len() {
                e = e.min(toks[ti].start as usize);
            }
            let e = e.max(nl + 1);
            let tail = &f.src[nl + 1..e];
            let tail = match tail.iter().rposition(|&c| c == b'\n') {
                Some(p) => &tail[p + 1..],
                None => tail,
            };
            return format!("\n{}", String::from_utf8_lossy(tail));
        }
        i = nl;
    }
    "\n".to_string()
}

pub(super) fn has_comment_between(f: &KtFile, a: u32, b: u32) -> bool {
    f.lexed.comments.iter().any(|c| c.start >= a && c.end <= b)
}

fn same_line_gap<'a>(f: &'a KtFile, a: u32, b: u32) -> Option<&'a [u8]> {
    if a > b || has_comment_between(f, a, b) {
        return None;
    }
    let gap = &f.src[a as usize..b as usize];
    if gap.contains(&b'\n') || gap.contains(&b'\r') {
        return None;
    }
    Some(gap)
}

fn ensure_no_space_between(f: &KtFile, a: u32, b: u32, edits: &mut Vec<Edit>) {
    if let Some(gap) = same_line_gap(f, a, b) {
        if !gap.is_empty() && gap.iter().all(|&c| c == b' ' || c == b'\t') {
            edits.push(Edit { start: a as usize, end: b as usize, replacement: String::new() });
        }
    }
}

fn ensure_single_space_between(f: &KtFile, a: u32, b: u32, edits: &mut Vec<Edit>) {
    if let Some(gap) = same_line_gap(f, a, b) {
        if gap != b" " && gap.iter().all(|&c| c == b' ' || c == b'\t') {
            edits.push(Edit { start: a as usize, end: b as usize, replacement: " ".to_string() });
        }
    }
}

/// Mirror ktlint's `upsertWhitespaceBeforeMe`: replace any whitespace leaf immediately ending at
/// `offset` with `replacement`, or insert `replacement` at `offset` if none precedes it.
pub(super) fn upsert_ws_before(f: &KtFile, offset: u32, replacement: String, edits: &mut Vec<Edit>) {
    use super::util::{prev_leaf, Leaf};
    if let Some(leaf) = super::line_util::leaf_at(f, offset) {
        if let Some(Leaf::Ws(s, e)) = prev_leaf(f, leaf) {
            if e == offset {
                edits.push(Edit { start: s as usize, end: e as usize, replacement });
                return;
            }
        }
    }
    edits.push(Edit { start: offset as usize, end: offset as usize, replacement });
}

/// Mirror ktlint's `upsertWhitespaceAfterMe`: replace any whitespace leaf immediately starting at
/// `offset` with `replacement`, or insert `replacement` at `offset` if none follows it.
pub(super) fn upsert_ws_after(f: &KtFile, offset: u32, replacement: String, edits: &mut Vec<Edit>) {
    use super::util::Leaf;
    if let Some(Leaf::Ws(s, e)) = super::line_util::leaf_at(f, offset) {
        if s == offset {
            edits.push(Edit { start: s as usize, end: e as usize, replacement });
            return;
        }
    }
    edits.push(Edit { start: offset as usize, end: offset as usize, replacement });
}

// ---------------------------------------------------------------------------------------------
// Whitespace & Blank Lines

/// `NoTrailingSpacesRule`: the white space at the end of each line it reports goes (in comments
/// too).
fn fix_no_trailing_spaces(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let src = f.src;
    for (off, _) in rule_findings(f, props, supp, "standard:no-trailing-spaces") {
        let at = off as usize;
        let nl = src[at..].iter().position(|&b| b == b'\n').map_or(src.len(), |i| at + i);
        let end = if nl > at && src[nl - 1] == b'\r' { nl - 1 } else { nl };
        // In a line comment the rest of the line is the comment's own text: any white space.
        if end > at && std::str::from_utf8(&src[at..end]).is_ok_and(|t| t.chars().all(super::util::kt_whitespace)) {
            edits.push(Edit { start: at, end, replacement: String::new() });
        }
    }
}

fn fix_final_newline(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let src = f.src;
    if src.is_empty() {
        return;
    }
    let want = EcView { props }.insert_final_newline();
    let has = src.ends_with(b"\n");
    if want && !has && !supp.suppressed(src.len().saturating_sub(1) as u32, "standard:final-newline") {
        edits.push(Edit { start: src.len(), end: src.len(), replacement: "\n".to_string() });
    } else if !want && has && !supp.suppressed(src.len().saturating_sub(1) as u32, "standard:final-newline") {
        let mut start = src.len() - 1;
        if start > 0 && src[start - 1] == b'\r' {
            start -= 1;
        }
        edits.push(Edit { start, end: src.len(), replacement: String::new() });
    }
}

fn fix_no_consecutive_blank_lines(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    for site in super::no_consecutive_blank_lines::sites(f) {
        if supp.suppressed(site.off, "standard:no-consecutive-blank-lines") {
            continue;
        }
        // What precedes the first line break, one line break (two where a blank line stays),
        // what follows the last.
        let text = &f.src[site.s as usize..site.e as usize];
        let (Some(first), Some(last)) = (text.iter().position(|&c| c == b'\n'), text.iter().rposition(|&c| c == b'\n')) else { continue };
        let mut new = String::from_utf8_lossy(&text[..first]).into_owned();
        new.push('\n');
        if site.keep_blank_line {
            new.push('\n');
        }
        new.push_str(&String::from_utf8_lossy(&text[last + 1..]));
        edits.push(Edit { start: site.s as usize, end: site.e as usize, replacement: new });
    }
}

fn remove_empty_first_line_after_lbrace(f: &KtFile, node: u32, rule_id: &str, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let ts = f.tree.tok_start[node as usize];
    let te = f.tree.tok_end[node as usize];
    if ts >= te || f.tok(ts).kind != T::LBrace {
        return;
    }
    let after = f.tok(ts).end as usize;
    let src = f.src;
    // Expect `\n` followed by at least one blank line (`\n`).
    let mut j = after;
    while j < src.len() && (src[j] == b' ' || src[j] == b'\t' || src[j] == b'\r') {
        j += 1;
    }
    if j >= src.len() || src[j] != b'\n' {
        return;
    }
    let first_nl = j;
    let mut k = first_nl + 1;
    let mut blank_end = None;
    while k < src.len() {
        if src[k] == b' ' || src[k] == b'\t' || src[k] == b'\r' {
            k += 1;
        } else if src[k] == b'\n' {
            blank_end = Some(k + 1);
            k += 1;
        } else {
            break;
        }
    }
    if let Some(end) = blank_end {
        if !has_comment_between(f, after as u32, end as u32) && !supp.suppressed((first_nl + 1) as u32, rule_id) {
            edits.push(Edit { start: first_nl + 1, end, replacement: String::new() });
        }
    }
}

fn remove_empty_first_line_after_tok(f: &KtFile, lbrace_end: usize, rule_id: &str, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let src = f.src;
    let mut j = lbrace_end;
    while j < src.len() && (src[j] == b' ' || src[j] == b'\t' || src[j] == b'\r') {
        j += 1;
    }
    if j >= src.len() || src[j] != b'\n' {
        return;
    }
    let first_nl = j;
    let mut k = first_nl + 1;
    let mut blank_end = None;
    while k < src.len() {
        if src[k] == b' ' || src[k] == b'\t' || src[k] == b'\r' {
            k += 1;
        } else if src[k] == b'\n' {
            blank_end = Some(k + 1);
            k += 1;
        } else {
            break;
        }
    }
    if let Some(end) = blank_end {
        if !has_comment_between(f, lbrace_end as u32, end as u32) && !supp.suppressed((first_nl + 1) as u32, rule_id) {
            edits.push(Edit { start: first_nl + 1, end, replacement: String::new() });
        }
    }
}

fn fix_no_empty_first_line_in_method_block(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{inside, owner, ws_after};
    for (ti, tok) in f.lexed.toks.iter().enumerate() {
        if tok.kind != T::LBrace {
            continue;
        }
        let t = ti as u32;
        if ws_after(f, t).is_none() {
            continue;
        }
        if f.tree.k(owner(f, t)) == K::ClassBody || !inside(f, t, &[K::Fun]) {
            continue;
        }
        remove_empty_first_line_after_tok(f, tok.end as usize, "standard:no-empty-first-line-in-method-block", supp, edits);
    }
}

fn fix_no_empty_first_line_in_class_body(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    for n in 0..f.tree.len() {
        if f.tree.k(n) == K::ClassBody {
            remove_empty_first_line_after_lbrace(f, n, "standard:no-empty-first-line-in-class-body", supp, edits);
        }
    }
}

fn fix_no_blank_line_before_rbrace(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let src = f.src;
    for (ti, tok) in f.lexed.toks.iter().enumerate() {
        if tok.kind != T::RBrace || ti == 0 {
            continue;
        }
        let prev_end = f.lexed.toks[ti - 1].end as usize;
        let rbrace_start = tok.start as usize;
        if prev_end >= rbrace_start || has_comment_between(f, prev_end as u32, rbrace_start as u32) {
            continue;
        }
        let gap = &src[prev_end..rbrace_start];
        let nl_count = gap.iter().filter(|&&b| b == b'\n').count();
        if nl_count >= 2 && !supp.suppressed(tok.start, "standard:no-blank-line-before-rbrace") {
            // Keep only the last newline + indentation before `}`.
            if let Some(last_nl_rel) = gap.iter().rposition(|&b| b == b'\n') {
                if let Some(first_nl_rel) = gap.iter().position(|&b| b == b'\n') {
                    edits.push(Edit {
                        start: prev_end + first_nl_rel,
                        end: prev_end + last_nl_rel,
                        replacement: String::new(),
                    });
                }
            }
        }
    }
}

/// `NoMultipleSpacesRule`: the white space it reports (what comes before its first line break)
/// becomes a single space.
fn fix_no_multi_spaces(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let src = f.src;
    for (off, _) in rule_findings(f, props, supp, "standard:no-multi-spaces") {
        let Some(start) = (off as usize).checked_sub(1) else { continue };
        let mut end = start;
        while end < src.len() && matches!(src[end], b' ' | b'\t' | b'\x0c') {
            end += 1;
        }
        if end > start + 1 {
            edits.push(Edit { start, end, replacement: " ".to_string() });
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Declarations & Semicolons

/// `NoSemicolonsRule`: an unnecessary semicolon goes, with the white space before it when white
/// space (or nothing) follows it too; a space is added after one that lacks it.
fn fix_no_semi(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{next_leaf_of_tok, prev_leaf_of_tok, Leaf};
    let toks = &f.lexed.toks;
    for (off, msg) in rule_findings(f, props, supp, "standard:no-semi") {
        if msg == "Unnecessary semicolon" {
            let t = toks.partition_point(|t| t.start < off);
            if t >= toks.len() || toks[t].start != off || toks[t].kind != T::Semi {
                continue;
            }
            let mut start = off;
            if let Some(Leaf::Ws(s, _)) = prev_leaf_of_tok(f, t as u32) {
                if matches!(next_leaf_of_tok(f, t as u32), None | Some(Leaf::Ws(..))) {
                    start = s;
                }
            }
            edits.push(Edit { start: start as usize, end: toks[t].end as usize, replacement: String::new() });
        } else if msg.starts_with("Missing spacing after") {
            edits.push(Edit { start: off as usize, end: off as usize, replacement: " ".to_string() });
        }
    }
}

fn fix_no_empty_class_body(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{first_tok, last_tok, next_code, owner, text};
    use crate::rules::psi::psi_start;

    let tree = f.tree;
    for n in 0..tree.len() {
        if tree.k(n) != K::ClassBody {
            continue;
        }
        // Must have only `{` and `}` tokens and no comments inside.
        let Some(lb) = first_tok(f, n) else { continue };
        if f.tok(lb).kind != T::LBrace
            || next_code(f, lb).map(|t| f.tok(t).kind) != Some(T::RBrace)
            || last_tok(f, n) != Some(lb + 1)
        {
            continue;
        }
        let (s, e) = f.span(n);
        if has_comment_between(f, s, e) || supp.suppressed(s, "standard:no-empty-class-body") {
            continue;
        }
        // Anonymous object expressions (`object : Foo {}`) require their body.
        if tree.ancestor(n, &[K::ObjectLiteral]).is_some() {
            continue;
        }
        // ktlint keeps `companion object {}` unless a doc comment precedes the modifier list.
        if let Some(decl) = tree.parent_of(n) {
            let first = tree.tok_start[decl as usize];
            let comment_first = psi_start(f, decl) < f.tok(first).start;
            if !comment_first {
                if let Some(ml) = tree.child(decl, K::ModifierList) {
                    if first_tok(f, ml) == Some(first)
                        && (tree.tok_start[ml as usize]..tree.tok_end[ml as usize]).any(|t| {
                            owner(f, t) == ml
                                && f.tok(t).kind == T::Ident
                                && text(f, f.tok(t).start, f.tok(t).end) == b"companion"
                        })
                    {
                        continue;
                    }
                }
            }
        }
        // Also remove leading horizontal space before `{`.
        let mut start = s as usize;
        while start > 0 && (f.src[start - 1] == b' ' || f.src[start - 1] == b'\t') {
            start -= 1;
        }
        edits.push(Edit { start, end: e as usize, replacement: String::new() });
    }
}

fn fix_no_unit_return(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    for n in 0..tree.len() {
        if tree.k(n) != K::Fun {
            continue;
        }
        // Only block-body functions (`fun foo(): Unit { ... }`), not expression bodies.
        if tree.child(n, K::Block).is_none() {
            continue;
        }
        let Some(tr) = tree.child(n, K::TypeReference) else { continue };
        if f.text(tr) != b"Unit" {
            continue;
        }
        let (tr_s, tr_e) = f.span(tr);
        if supp.suppressed(tr_s, "standard:no-unit-return") {
            continue;
        }
        // Find the `:` token right before `tr`.
        let mut colon_start = None;
        for t in tree.tok_start[n as usize]..tree.tok_end[n as usize] {
            let tok = f.tok(t);
            if tok.kind == T::Colon && tok.end <= tr_s {
                colon_start = Some(tok.start as usize);
            }
        }
        let Some(mut start) = colon_start else { continue };
        while start > 0 && (f.src[start - 1] == b' ' || f.src[start - 1] == b'\t') {
            start -= 1;
        }
        edits.push(Edit { start, end: tr_e as usize, replacement: String::new() });
    }
}

const MODIFIER_ORDER: &[&str] = &[
    "public", "protected", "private", "internal",
    "expect", "actual",
    "final", "open", "abstract", "sealed", "const",
    "external",
    "override",
    "lateinit",
    "tailrec",
    "vararg",
    "suspend",
    "inner",
    "enum", "annotation", "fun",
    "companion",
    "inline", "value",
    "infix",
    "operator",
    "data",
];

fn modifier_rank(s: &str) -> Option<usize> {
    MODIFIER_ORDER.iter().position(|&m| m == s)
}

fn fix_modifier_order(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    for n in 0..tree.len() {
        if tree.k(n) != K::ModifierList {
            continue;
        }
        // Collect modifier keyword tokens directly in this ModifierList (skipping annotations).
        let mut mods: Vec<(u32, u32, usize, &str)> = Vec::new();
        let ts = tree.tok_start[n as usize];
        let te = tree.tok_end[n as usize];
        let mut has_ann_between = false;
        for t in ts..te {
            let tok = f.tok(t);
            // Skip tokens inside AnnotationEntry / Annotation children.
            let inside_ann = tree.children(n).any(|c| {
                matches!(tree.k(c), K::AnnotationEntry | K::Annotation)
                    && tree.tok_start[c as usize] <= t
                    && t < tree.tok_end[c as usize]
            });
            if inside_ann {
                if !mods.is_empty() {
                    has_ann_between = true;
                }
                continue;
            }
            let text = std::str::from_utf8(&f.src[tok.start as usize..tok.end as usize]).unwrap_or("");
            if let Some(rank) = modifier_rank(text) {
                mods.push((tok.start, tok.end, rank, text));
            }
        }
        if has_ann_between || mods.len() < 2 {
            continue;
        }
        if mods.windows(2).all(|w| w[0].2 <= w[1].2) {
            continue;
        }
        let span_start = mods.first().unwrap().0;
        let span_end = mods.last().unwrap().1;
        if has_comment_between(f, span_start, span_end)
            || f.src[span_start as usize..span_end as usize].contains(&b'\n')
            || supp.suppressed(span_start, "standard:modifier-order")
        {
            continue;
        }
        let mut sorted = mods.clone();
        sorted.sort_by_key(|m| m.2);
        let replacement = sorted.iter().map(|m| m.3).collect::<Vec<_>>().join(" ");
        edits.push(Edit { start: span_start as usize, end: span_end as usize, replacement });
    }
}

/// `ImportOrderingRule`: a list out of order is rewritten in the layout's order, without its
/// repeated directives; one that only repeats directives loses them. A list with a comment
/// between two directives is left as it is.
fn fix_import_ordering(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    const ID: &str = "standard:import-ordering";
    let tree = f.tree;
    for list in 0..tree.len() {
        if tree.k(list) != K::ImportList {
            continue;
        }
        let Some(a) = super::import_ordering::analyse(f, list, &EcView { props }) else { continue };
        if a.has_comments {
            continue;
        }
        let replacement = if a.out_of_order && !supp.suppressed(a.start, ID) {
            a.sorted
        } else if a.duplicates.iter().any(|(off, _)| !supp.suppressed(*off, ID)) {
            a.as_written
        } else {
            continue;
        };
        edits.push(Edit { start: a.start as usize, end: a.end as usize, replacement });
    }
}

// ---------------------------------------------------------------------------------------------
// Spacing Rules

fn fix_colon_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let toks = &f.lexed.toks;
    for (i, tok) in toks.iter().enumerate() {
        if tok.kind != T::Colon || i == 0 || i + 1 >= toks.len() {
            continue;
        }
        if supp.suppressed(tok.start, "standard:colon-spacing") {
            continue;
        }
        let prev = toks[i - 1];
        let next = toks[i + 1];
        // Skip annotation use-site targets (`@file:`, `@get:`) and `::`.
        if prev.kind == T::Colon || next.kind == T::Colon {
            continue;
        }
        let in_ann_target = (0..f.tree.len()).any(|n| {
            matches!(f.tree.k(n), K::AnnotationEntry | K::Annotation) && {
                let (s, e) = f.span(n);
                s <= tok.start && tok.end <= e
            }
        });
        if in_ann_target {
            continue;
        }
        // Supertype lists, type constraints, type parameter bounds, and constructor delegation have a space before `:`.
        let spacing_before = {
            let o = super::util::owner(f, i as u32);
            let pk = f.tree.k(o);
            let gk = f.tree.parent_of(o).map(|p| f.tree.k(p));
            matches!(pk, K::Class | K::ObjectDeclaration | K::SecondaryConstructor | K::TypeConstraint)
                || gk == Some(K::TypeParameterList)
        };
        if spacing_before {
            ensure_single_space_between(f, prev.end, tok.start, edits);
        } else {
            ensure_no_space_between(f, prev.end, tok.start, edits);
        }
        ensure_single_space_between(f, tok.end, next.start, edits);
    }
}

/// `SpacingAroundCommaRule`: the white space before a comma goes (a comma on a line of its own
/// after a comment moves up to the code before the comment instead); a space is added after one
/// that lacks it.
fn fix_comma_spacing(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{next_leaf_of_tok, Leaf};
    let toks = &f.lexed.toks;
    for (off, msg) in rule_findings(f, props, supp, "standard:comma-spacing") {
        if msg.starts_with("Unexpected spacing before") {
            // The white space from `off` to the comma.
            let t = toks.partition_point(|t| t.start < off);
            if t == 0 || t >= toks.len() || toks[t].kind != T::Comma {
                continue;
            }
            let comma = toks[t];
            let ws = &f.src[off as usize..comma.start as usize];
            let after_comment = f.lexed.comments.iter().any(|c| c.end == off);
            if after_comment && ws.contains(&b'\n') {
                let prev_end = toks[t - 1].end as usize;
                let mut end = comma.end;
                if let Some(Leaf::Ws(_, e)) = next_leaf_of_tok(f, t as u32) {
                    end = e;
                }
                edits.push(Edit { start: prev_end, end: prev_end, replacement: ",".to_string() });
                edits.push(Edit { start: comma.start as usize, end: end as usize, replacement: String::new() });
            } else {
                edits.push(Edit { start: off as usize, end: comma.start as usize, replacement: String::new() });
            }
        } else if msg.starts_with("Missing spacing after") {
            edits.push(Edit { start: off as usize, end: off as usize, replacement: " ".to_string() });
        }
    }
}

fn fix_curly_spacing(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{inside, owner, prev_leaf, prev_leaf_of_tok, Leaf};

    if (EcView { props }).indent_size() <= 0 {
        return;
    }
    let tok_kind = |l: Option<Leaf>| match l {
        Some(Leaf::Tok(t)) => Some(f.tok(t).kind),
        _ => None,
    };
    let is_ws = |l: Option<Leaf>| l.is_some_and(|l| l.is_ws());
    let ws_same_line = |l: Option<Leaf>| l.is_some_and(|l| l.is_ws() && !l.is_ws_with_newline(f));

    for (i, tok) in f.lexed.toks.iter().enumerate() {
        if tok.kind != T::LBrace || i == 0 {
            continue;
        }
        let t = i as u32;
        if inside(f, t, &[K::StringTemplate]) || supp.suppressed(tok.start, "standard:curly-spacing") {
            continue;
        }
        let prev = prev_leaf_of_tok(f, t);
        let o = owner(f, t);
        let in_lambda =
            f.tree.k(o) == K::FunctionLiteral && f.tree.parent_of(o).is_some_and(|p| f.tree.k(p) == K::Lambda);
        let pk = tok_kind(prev);
        if ws_same_line(prev) && matches!(tok_kind(prev_leaf(f, prev.unwrap())), Some(T::LPar | T::At)) {
            if let Some(Leaf::Ws(s, e)) = prev {
                edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
            }
            continue;
        }
        let before = is_ws(prev) || pk == Some(T::At) || (matches!(pk, Some(T::LPar | T::LBracket)) && in_lambda);
        if !before {
            edits.push(Edit { start: tok.start as usize, end: tok.start as usize, replacement: " ".to_string() });
        }
    }
}

/// `SpacingAroundParensRule`: the white space it reports before or after a parenthesis goes (a
/// line break too, when the rule reports it: after `(` or before `)` of a list otherwise on one line).
fn fix_paren_spacing(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{next_leaf_of_tok, prev_leaf_of_tok, Leaf};
    let toks = &f.lexed.toks;
    for (off, msg) in rule_findings(f, props, supp, "standard:paren-spacing") {
        let (before, after) = (msg.contains("around") || msg.contains("before"), msg.contains("around") || msg.contains("after"));
        // The parenthesis: at the offset, right before it (spacing after), or the first token
        // after it (spacing before, reported at the white space).
        let t = if msg.contains("around") {
            toks.partition_point(|t| t.start < off)
        } else if after {
            toks.partition_point(|t| t.end < off)
        } else {
            toks.partition_point(|t| t.start <= off)
        };
        if t >= toks.len() || !matches!(toks[t].kind, T::LPar | T::RPar) {
            continue;
        }
        if before {
            if let Some(Leaf::Ws(s, e)) = prev_leaf_of_tok(f, t as u32) {
                edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
            }
        }
        if after {
            if let Some(Leaf::Ws(s, e)) = next_leaf_of_tok(f, t as u32) {
                edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
            }
        }
    }
}

fn fix_square_brackets_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let toks = &f.lexed.toks;
    for (i, tok) in toks.iter().enumerate() {
        if tok.kind == T::LBracket && i + 1 < toks.len() && !supp.suppressed(tok.start, "standard:square-brackets-spacing") {
            ensure_no_space_between(f, tok.end, toks[i + 1].start, edits);
        } else if tok.kind == T::RBracket && i > 0 && !supp.suppressed(tok.start, "standard:square-brackets-spacing") {
            ensure_no_space_between(f, toks[i - 1].end, tok.start, edits);
        }
    }
}

fn fix_dot_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{next_leaf_of_tok, prev_leaf_of_tok, Leaf};

    for (i, tok) in f.lexed.toks.iter().enumerate() {
        if tok.kind != T::Dot {
            continue;
        }
        if supp.suppressed(tok.start, "standard:dot-spacing") {
            continue;
        }
        let t = i as u32;
        if let Some(l @ Leaf::Ws(s, e)) = prev_leaf_of_tok(f, t) {
            if !l.is_ws_with_newline(f) {
                edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
            }
        }
        if let Some(Leaf::Ws(s, e)) = next_leaf_of_tok(f, t) {
            edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
        }
    }
}

/// `SpacingAroundRangeOperatorRule`: the white space it reports around `..` or `..<` goes.
fn fix_range_spacing(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{next_leaf_of_tok, prev_leaf_of_tok, Leaf};
    let toks = &f.lexed.toks;
    for (off, msg) in rule_findings(f, props, supp, "standard:range-spacing") {
        // The operator: at the offset (spacing around), the first token after the white space
        // reported (before), or the token that ends where it starts (after).
        let (t, before, after) = if msg.contains("around") {
            (toks.partition_point(|t| t.start < off), true, true)
        } else if msg.contains("before") {
            (toks.partition_point(|t| t.start <= off), true, false)
        } else {
            (toks.partition_point(|t| t.end < off), false, true)
        };
        if t >= toks.len() || !matches!(toks[t].kind, T::Range | T::RangeUntil) {
            continue;
        }
        if before {
            if let Some(Leaf::Ws(s, e)) = prev_leaf_of_tok(f, t as u32) {
                edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
            }
        }
        if after {
            if let Some(Leaf::Ws(s, e)) = next_leaf_of_tok(f, t as u32) {
                edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
            }
        }
    }
}

fn fix_double_colon_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{first_tok, inside, next_leaf_of_tok, owner, prev_leaf_of_tok, Leaf};

    for (i, tok) in f.lexed.toks.iter().enumerate() {
        if tok.kind != T::ColonColon {
            continue;
        }
        if supp.suppressed(tok.start, "standard:double-colon-spacing") {
            continue;
        }
        let t = i as u32;
        if let Some(p @ Leaf::Ws(s, e)) = prev_leaf_of_tok(f, t) {
            let same_line = !p.is_ws_with_newline(f);
            if inside(f, t, &[K::ClassLiteral]) {
                edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
            } else if inside(f, t, &[K::CallableRef]) {
                let o = owner(f, t);
                let first = f.tree.k(o) == K::CallableRef && first_tok(f, o) == Some(t);
                if first {
                    if same_line && e - s > 1 {
                        edits.push(Edit { start: s as usize, end: e as usize, replacement: " ".to_string() });
                    }
                } else if same_line {
                    edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
                }
            }
        }
        if let Some(Leaf::Ws(s, e)) = next_leaf_of_tok(f, t) {
            edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
        }
    }
}

/// `SpacingAroundOperatorsRule`: a space on each side of the operator, arrow, assignment or infix
/// function name the rule reports as lacking one.
fn fix_op_spacing(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let toks = &f.lexed.toks;
    for (off, msg) in rule_findings(f, props, supp, "standard:op-spacing") {
        let at = off as usize;
        if msg.starts_with("Missing spacing around") {
            let t = toks.partition_point(|t| t.start < off);
            if t < toks.len() && toks[t].start == off {
                edits.push(Edit { start: at, end: at, replacement: " ".to_string() });
                let end = toks[t].end as usize;
                edits.push(Edit { start: end, end, replacement: " ".to_string() });
            }
        } else if msg.starts_with("Missing spacing before") || msg.starts_with("Missing spacing after") {
            edits.push(Edit { start: at, end: at, replacement: " ".to_string() });
        }
    }
}

fn fix_unary_op_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    for n in 0..tree.len() {
        if tree.k(n) != K::Prefix {
            continue;
        }
        let Some(op) = tree.child(n, K::OperationRef) else { continue };
        let op_t = tree.tok_start[op as usize];
        if !matches!(f.tok(op_t).kind, T::Excl | T::PlusPlus | T::MinusMinus | T::Plus | T::Minus) {
            continue;
        }
        let (op_s, op_e) = f.span(op);
        if supp.suppressed(op_s, "standard:unary-op-spacing") {
            continue;
        }
        if (op_t as usize) + 1 < f.lexed.toks.len() {
            ensure_no_space_between(f, op_e, f.tok(op_t + 1).start, edits);
        }
    }
}

/// `SpacingAroundKeywordRule`: a space after the keyword the rule reports as lacking one, none
/// after the `get` or `set` it reports, and a space for the line break before the `else`, `catch`
/// or `finally` it reports.
fn fix_keyword_spacing(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let src = f.src;
    for (off, msg) in rule_findings(f, props, supp, "standard:keyword-spacing") {
        let at = off as usize;
        if msg.starts_with("Missing spacing after") {
            edits.push(Edit { start: at, end: at, replacement: " ".to_string() });
        } else if msg.starts_with("Unexpected spacing after") {
            // Reported at the keyword: the white space after it goes.
            let s = at + src[at..].iter().position(|c| c.is_ascii_whitespace()).unwrap_or(0);
            let e = s + src[s..].iter().position(|c| !c.is_ascii_whitespace()).unwrap_or(0);
            if s > at && e > s {
                edits.push(Edit { start: s, end: e, replacement: String::new() });
            }
        } else if msg.starts_with("Unexpected newline before") {
            let mut s = at;
            while s > 0 && src[s - 1].is_ascii_whitespace() {
                s -= 1;
            }
            edits.push(Edit { start: s, end: at, replacement: " ".to_string() });
        }
    }
}

/// `CommentSpacingRule`: a space before the `//` the rule reports as lacking one, and one after it.
fn fix_comment_spacing(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    for (off, msg) in rule_findings(f, props, supp, "standard:comment-spacing") {
        let at = off as usize;
        if !f.src[at..].starts_with(b"//") {
            continue;
        }
        if msg == "Missing space before //" {
            edits.push(Edit { start: at, end: at, replacement: " ".to_string() });
        } else if msg == "Missing space after //" {
            edits.push(Edit { start: at + 2, end: at + 2, replacement: " ".to_string() });
        }
    }
}

fn fix_fun_keyword_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{next_leaf_of_tok, Leaf};

    for (i, tok) in f.lexed.toks.iter().enumerate() {
        if tok.kind != T::Fun {
            continue;
        }
        if supp.suppressed(tok.start, "standard:fun-keyword-spacing") {
            continue;
        }
        match next_leaf_of_tok(f, i as u32) {
            Some(l @ Leaf::Ws(s, e)) if l.text(f) != b" " => {
                edits.push(Edit { start: s as usize, end: e as usize, replacement: " ".to_string() });
            }
            Some(Leaf::Tok(n)) if f.tok(n).kind == T::Ident => {
                let at = f.tok(n).start as usize;
                edits.push(Edit { start: at, end: at, replacement: " ".to_string() });
            }
            _ => {}
        }
    }
}

fn fix_spacing_between_fun_name_and_lparen(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    for n in 0..tree.len() {
        if tree.k(n) != K::Fun {
            continue;
        }
        let Some(name) = tree.child(n, K::Name) else { continue };
        let Some(params) = tree.child(n, K::ValueParameterList) else { continue };
        let name_end = f.span(name).1;
        let params_start = f.span(params).0;
        if name_end < params_start
            && !supp.suppressed(name_end, "standard:spacing-between-function-name-and-opening-parenthesis")
        {
            ensure_no_space_between(f, name_end, params_start, edits);
        }
    }
}

fn fix_function_start_of_body_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    for n in 0..tree.len() {
        if tree.k(n) != K::Fun {
            continue;
        }
        let ts = tree.tok_start[n as usize];
        let te = tree.tok_end[n as usize];
        for t in ts..te {
            let tok = f.tok(t);
            if tok.kind == T::Eq {
                // Only the top-level `=` of an expression-body function (not inside default params).
                let in_params = tree
                    .child(n, K::ValueParameterList)
                    .is_some_and(|p| tree.tok_start[p as usize] <= t && t < tree.tok_end[p as usize]);
                let in_block = tree
                    .child(n, K::Block)
                    .is_some_and(|b| tree.tok_start[b as usize] <= t && t < tree.tok_end[b as usize]);
                if in_params || in_block {
                    continue;
                }
                if supp.suppressed(tok.start, "standard:function-start-of-body-spacing") {
                    break;
                }
                if t > 0 {
                    ensure_single_space_between(f, f.tok(t - 1).end, tok.start, edits);
                }
                if (t as usize) + 1 < f.lexed.toks.len() {
                    ensure_single_space_between(f, tok.end, f.tok(t + 1).start, edits);
                }
                break;
            }
        }
    }
}

fn fix_nullable_type_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    for n in 0..tree.len() {
        if tree.k(n) != K::NullableType {
            continue;
        }
        let te = tree.tok_end[n as usize];
        if te >= 2 && f.tok(te - 1).kind == T::Quest {
            let q = f.tok(te - 1);
            if !supp.suppressed(q.start, "standard:nullable-type-spacing") {
                ensure_no_space_between(f, f.tok(te - 2).end, q.start, edits);
            }
        }
    }
}

fn fix_spacing_around_angle_brackets(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    for n in 0..tree.len() {
        if !matches!(tree.k(n), K::TypeArgumentList | K::TypeParameterList) {
            continue;
        }
        let ts = tree.tok_start[n as usize];
        let te = tree.tok_end[n as usize];
        if te < ts + 2 {
            continue;
        }
        let lt = f.tok(ts);
        let gt = f.tok(te - 1);
        if lt.kind == T::Lt && !supp.suppressed(lt.start, "standard:spacing-around-angle-brackets") {
            ensure_no_space_between(f, lt.end, f.tok(ts + 1).start, edits);
        }
        if gt.kind == T::Gt && !supp.suppressed(gt.start, "standard:spacing-around-angle-brackets") {
            ensure_no_space_between(f, f.tok(te - 2).end, gt.start, edits);
        }
    }
}

fn fix_try_catch_finally_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::try_catch_finally_spacing::{block_site, clause_site};
    const ID: &str = "standard:try-catch-finally-spacing";
    let tree = f.tree;
    // The white space before (or after) an offset: what `upsertWhitespaceBeforeMe` (`AfterMe`)
    // replaces, empty when there is none.
    let ws_before = |at: u32| {
        let mut s = at as usize;
        while s > 0 && f.src[s - 1].is_ascii_whitespace() {
            s -= 1;
        }
        s
    };
    let ws_after = |at: u32| {
        let mut e = at as usize;
        while e < f.src.len() && f.src[e].is_ascii_whitespace() {
            e += 1;
        }
        e
    };
    for n in 0..tree.len() {
        match tree.k(n) {
            K::Block => {
                let Some(b) = block_site(f, n) else { continue };
                let (lb, rb) = (f.tok(b.lbrace), f.tok(b.rbrace));
                let fix_lbrace = b.after_lbrace && !supp.suppressed(lb.start + 1, ID);
                if fix_lbrace {
                    // `siblingIndentOf(block)`.
                    let indent = indent_before(f, f.span(n).0);
                    edits.push(Edit { start: lb.end as usize, end: ws_after(lb.end), replacement: indent });
                }
                if b.before_rbrace && !(fix_lbrace && b.rbrace_goes_by_lbrace) && !supp.suppressed(rb.start, ID) {
                    // `parentIndentOf(block)`.
                    let indent = indent_before(f, tree.parent_of(n).map_or(f.span(n).0, |p| f.span(p).0));
                    edits.push(Edit { start: ws_before(rb.start), end: rb.start as usize, replacement: indent });
                }
            }
            K::Catch | K::Finally => {
                let Some(first) = clause_site(f, n) else { continue };
                let at = f.tok(first).start;
                if supp.suppressed(at, ID) {
                    continue;
                }
                let s = ws_before(at);
                // ktlint joins the clause to a line comment before it, which comments the clause
                // out: a file that no longer parses (docs/KNOWN-GAPS.md). Left as it is.
                if f.lexed.comments.iter().any(|c| c.end as usize == s && c.kind == CommentKind::Line) {
                    continue;
                }
                edits.push(Edit { start: s, end: at as usize, replacement: " ".to_string() });
            }
            _ => {}
        }
    }
}

fn fix_unnecessary_parens_before_trailing_lambda(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    for n in 0..tree.len() {
        if tree.k(n) != K::Call {
            continue;
        }
        let Some(args) = tree.child(n, K::ValueArgumentList) else { continue };
        if tree.child(n, K::LambdaArgument).is_none() {
            continue;
        }
        // Only empty `()` (exactly 2 tokens: `(` and `)`).
        let ts = tree.tok_start[args as usize];
        let te = tree.tok_end[args as usize];
        if te != ts + 2 || f.tok(ts).kind != T::LPar || f.tok(ts + 1).kind != T::RPar {
            continue;
        }
        let (s, e) = f.span(args);
        if has_comment_between(f, s, e)
            || supp.suppressed(s, "standard:unnecessary-parentheses-before-trailing-lambda")
        {
            continue;
        }
        edits.push(Edit { start: s as usize, end: e as usize, replacement: String::new() });
    }
}

fn fix_string_template(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    for n in 0..tree.len() {
        if tree.k(n) != K::LongTemplateEntry {
            continue;
        }
        let (s, e) = f.span(n);
        if supp.suppressed(s, "standard:string-template") {
            continue;
        }
        let text = f.text_str(n);
        let Some(inner) = text.strip_prefix("${").and_then(|t| t.strip_suffix('}')) else {
            continue;
        };
        if inner.is_empty() || !super::string_template::is_part_of_identifier(inner) {
            continue;
        }
        // Only plain identifiers or `this` (excludes keywords/literals like `null`, `true`, `false`).
        let Some(expr) = tree.first_child(n) else { continue };
        if !matches!(tree.k(expr), K::NameRef | K::This) {
            continue;
        }
        // Match ktlint's StringTemplateRule: when another template entry follows, it must be a
        // literal entry (not an escape sequence such as `\n`) that cannot continue the identifier.
        let Some(parent) = tree.parent_of(n) else { continue };
        let next = tree.end[n as usize];
        let closes = if next < tree.end[parent as usize] {
            if tree.k(next) != K::LiteralStringEntry {
                continue;
            }
            let t = f.text_str(next);
            let Some(c) = t.chars().next() else { continue };
            (c as u32) > 0xFFFF || !super::string_template::is_part_of_identifier(&t[..c.len_utf8()])
        } else {
            true
        };
        if !closes {
            continue;
        }
        edits.push(Edit {
            start: s as usize,
            end: e as usize,
            replacement: format!("${inner}"),
        });
    }
}

/// The comma a trailing-comma rule reports as unnecessary goes; a missing one is added where the
/// rule reports it (the end of the code leaf before the closing token).
fn fix_trailing_comma_call(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    for (off, msg) in rule_findings(f, props, supp, "standard:trailing-comma-on-call-site") {
        let at = off as usize;
        if msg.starts_with("Unnecessary trailing comma") {
            if f.src.get(at) == Some(&b',') {
                edits.push(Edit { start: at, end: at + 1, replacement: String::new() });
            }
        } else if msg.starts_with("Missing trailing comma") {
            edits.push(Edit { start: at, end: at, replacement: ",".to_string() });
        }
    }
}

/// `TrailingCommaOnDeclarationSiteRule`'s corrections, for each of its findings: an unnecessary
/// comma is removed; a missing one is added after the last code leaf (with a line break before
/// the arrow of a lambda or a `when` entry that has none; before the `;` that ends an enum's
/// entries, which then goes to a line of its own).
fn fix_trailing_comma_decl(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    use super::util::{owner, prev_leaf_of_tok, Leaf};
    let toks = &f.lexed.toks;
    for (off, msg) in rule_findings(f, props, supp, "standard:trailing-comma-on-declaration-site") {
        let at = off as usize;
        if msg.starts_with("Unnecessary trailing comma") {
            if f.src.get(at) == Some(&b',') {
                edits.push(Edit { start: at, end: at + 1, replacement: String::new() });
            }
            continue;
        }
        // The closing token: the first one at or after the reported offset (a missing comma is
        // reported at the end of the code leaf before it; a misplaced arrow at its comma).
        let close = toks.partition_point(|t| t.start < off) as u32;
        if close == 0 || close as usize >= toks.len() {
            continue;
        }
        if msg.starts_with("Expected a newline between the trailing comma and") {
            // `close` is the comma; the arrow follows it.
            let arrow = close + 1;
            if (arrow as usize) < toks.len() && f.tok(arrow).kind == T::Arrow {
                let entry = owner(f, arrow);
                let indent = indent_before(f, f.span(entry).0);
                let (s, e) = match prev_leaf_of_tok(f, arrow) {
                    Some(Leaf::Ws(s, e)) => (s, e),
                    _ => (f.tok(arrow).start, f.tok(arrow).start),
                };
                edits.push(Edit { start: s as usize, end: e as usize, replacement: indent });
            }
            continue;
        }
        if !msg.starts_with("Missing trailing comma") {
            continue;
        }
        let prev = close - 1;
        if f.tok(prev).end != off {
            continue;
        }
        if f.tok(close).kind == T::Semi {
            // `B;` → `B,⏎;`: the comma goes right before the `;`, which moves to a line indented
            // as the white space before the last code leaf's parent (else as that leaf's line).
            // (An entry's name is the entry's own leaf in the compiler's tree: the white space is
            // then the one before the entry, the comments bound to it included.)
            let mut parent = owner(f, prev);
            if f.tree.k(parent) == K::Name {
                parent = f.tree.parent_of(parent).unwrap_or(parent);
            }
            let pstart = crate::rules::psi::psi_start(f, parent);
            let indent = match super::line_util::leaf_at(f, pstart).and_then(|l| super::util::prev_leaf(f, l)) {
                Some(l @ Leaf::Ws(..)) => String::from_utf8_lossy(l.text(f)).into_owned(),
                _ => indent_before(f, f.tok(prev).start),
            };
            let semi = f.tok(close);
            edits.push(Edit { start: semi.start as usize, end: semi.end as usize, replacement: format!(",{indent};") });
            continue;
        }
        if msg.starts_with("Missing trailing comma and newline") {
            let indent = indent_before(f, f.span(owner(f, prev)).0);
            match prev_leaf_of_tok(f, close) {
                // White space before the arrow: it becomes the line break.
                Some(Leaf::Ws(s, e)) => {
                    if s as usize == at {
                        edits.push(Edit { start: at, end: e as usize, replacement: format!(",{indent}") });
                    } else {
                        edits.push(Edit { start: at, end: at, replacement: ",".to_string() });
                        edits.push(Edit { start: s as usize, end: e as usize, replacement: indent });
                    }
                }
                // A comment or the code leaf itself: the line break goes right after the code leaf.
                _ => edits.push(Edit { start: at, end: at, replacement: format!(",{indent}") }),
            }
            continue;
        }
        edits.push(Edit { start: at, end: at, replacement: ",".to_string() });
    }
}

/// `NoBlankLineInListRule`: the white space it reports becomes a single line break (keeping what
/// follows its last one), or a single space where ktlint puts one.
fn fix_no_blank_line_in_list(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let toks = &f.lexed.toks;
    for t in 1..toks.len() {
        let (from, to) = (toks[t - 1].end, toks[t].start);
        if from >= to {
            continue;
        }
        for b in super::no_blank_line_in_list::blanks(f, t as u32, from, to) {
            let (s, e) = (b.ws.0 as usize, b.ws.1 as usize);
            if supp.suppressed(b.ws.0 + 1, "standard:no-blank-line-in-list") {
                continue;
            }
            let ws = &f.src[s..e];
            let replacement = if b.single_space {
                " ".to_string()
            } else {
                let tail = ws.iter().rposition(|&c| c == b'\n').map_or(ws, |p| &ws[p + 1..]);
                format!("\n{}", String::from_utf8_lossy(tail))
            };
            edits.push(Edit { start: s, end: e, replacement });
        }
    }
}

/// `NoSingleLineBlockCommentRule`: the block comment it reports becomes an end-of-line comment.
fn fix_no_single_line_block_comment(f: &KtFile, props: &Props, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let cs = &f.lexed.comments;
    for (off, _) in rule_findings(f, props, supp, "standard:no-single-line-block-comment") {
        let c = cs.partition_point(|c| c.start < off);
        if c >= cs.len() || cs[c].start != off || cs[c].kind != CommentKind::Block {
            continue;
        }
        let raw = &f.src[cs[c].start as usize..cs[c].end as usize];
        let Some(inner) = raw.strip_prefix(b"/*").and_then(|b| b.strip_suffix(b"*/")) else { continue };
        let Ok(text) = std::str::from_utf8(inner) else { continue };
        let trimmed = text.trim_matches(super::util::kt_whitespace);
        let replacement = if trimmed.is_empty() { "//".to_string() } else { format!("// {trimmed}") };
        edits.push(Edit { start: cs[c].start as usize, end: cs[c].end as usize, replacement });
    }
}

fn fix_no_line_break_before_assignment(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let toks = &f.lexed.toks;
    for (i, tok) in toks.iter().enumerate() {
        if tok.kind != T::Eq || i == 0 || i + 1 >= toks.len() {
            continue;
        }
        if supp.suppressed(tok.start, "standard:no-line-break-before-assignment") {
            continue;
        }
        let prev_end = toks[i - 1].end as usize;
        let eq_start = tok.start as usize;
        let next_start = toks[i + 1].start as usize;
        if has_comment_between(f, prev_end as u32, next_start as u32) {
            continue;
        }
        let before = &f.src[prev_end..eq_start];
        if before.contains(&b'\n') {
            // Move `=` to the end of the previous line, preserving the newline + indentation before RHS.
            let Ok(before_str) = std::str::from_utf8(before) else { continue };
            edits.push(Edit {
                start: prev_end,
                end: next_start,
                replacement: format!(" ={before_str}"),
            });
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Step 4 fixers

fn fix_no_unused_imports(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let src = f.src;
    let mut nodes = super::no_unused_imports::unused_import_nodes(f);
    nodes.sort_unstable();
    nodes.dedup();
    for node in nodes {
        let (s, e) = f.span(node);
        if supp.suppressed(s, "standard:no-unused-imports") {
            continue;
        }
        let mut start = s as usize;
        let mut end = e as usize;
        // Include leading horizontal whitespace on the same line.
        while start > 0 && (src[start - 1] == b' ' || src[start - 1] == b'\t') {
            start -= 1;
        }
        // Include trailing horizontal whitespace and newline if present.
        while end < src.len() && (src[end] == b' ' || src[end] == b'\t' || src[end] == b'\r') {
            end += 1;
        }
        if end < src.len() && src[end] == b'\n' {
            end += 1;
        } else if start > 0 && src[start - 1] == b'\n' {
            start -= 1;
        }
        edits.push(Edit { start, end, replacement: String::new() });
    }
}

fn fix_no_line_break_after_else(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let toks = &f.lexed.toks;
    for (i, tok) in toks.iter().enumerate() {
        if tok.kind != T::Else || i + 1 >= toks.len() {
            continue;
        }
        let next = &toks[i + 1];
        if !matches!(next.kind, T::If | T::LBrace) {
            continue;
        }
        if has_comment_between(f, tok.end, next.start) {
            continue;
        }
        let gap = &f.src[tok.end as usize..next.start as usize];
        if !gap.contains(&b'\n') {
            continue;
        }
        if supp.suppressed(tok.end + 1, "standard:no-line-break-after-else") {
            continue;
        }
        edits.push(Edit {
            start: tok.end as usize,
            end: next.start as usize,
            replacement: " ".to_string(),
        });
    }
}

fn fix_then_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    let toks = &f.lexed.toks;
    for n in 0..tree.len() {
        if tree.k(n) != K::Then {
            continue;
        }
        let ts = tree.tok_start[n as usize] as usize;
        let te = tree.tok_end[n as usize] as usize;
        if ts >= te || te > toks.len() {
            continue;
        }
        let first_start = toks[ts].start as usize;
        let last_end = toks[te - 1].end as usize;
        if ts > 0 && toks[ts - 1].end as usize == first_start && !supp.suppressed(first_start as u32, "standard:then-spacing") {
            edits.push(Edit { start: first_start, end: first_start, replacement: " ".to_string() });
        }
        if let Some(parent) = tree.parent_of(n) {
            if (te as u32) < tree.tok_end[parent as usize]
                && te < toks.len()
                && toks[te].start as usize == last_end
                && !supp.suppressed(last_end as u32, "standard:then-spacing")
            {
                edits.push(Edit { start: last_end, end: last_end, replacement: " ".to_string() });
            }
        }
    }
}

fn fix_type_argument_list_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    let toks = &f.lexed.toks;
    for n in 0..tree.len() {
        if tree.k(n) != K::TypeArgumentList {
            continue;
        }
        let ts = tree.tok_start[n as usize] as usize;
        let te = tree.tok_end[n as usize] as usize;
        if ts + 1 >= te || te > toks.len() {
            continue;
        }
        let lt = ts;
        let gt = te - 1;
        if toks[lt].kind != T::Lt || toks[gt].kind != T::Gt {
            continue;
        }
        // Remove whitespace before `<`.
        if lt > 0 && toks[lt - 1].end < toks[lt].start && !has_comment_between(f, toks[lt - 1].end, toks[lt].start) {
            if !supp.suppressed(toks[lt - 1].end, "standard:type-argument-list-spacing") {
                edits.push(Edit { start: toks[lt - 1].end as usize, end: toks[lt].start as usize, replacement: String::new() });
            }
        }
        // Remove whitespace after `>` when not in TypeReference and not followed by trailing lambda.
        let in_type = tree.ancestor(n, &[K::TypeReference]).is_some();
        let lambda = tree.ancestor(n, &[K::Call]).is_some_and(|c| tree.child(c, K::LambdaArgument).is_some());
        if !in_type && !lambda && gt + 1 < toks.len() && toks[gt].end < toks[gt + 1].start && !has_comment_between(f, toks[gt].end, toks[gt + 1].start) {
            if !supp.suppressed(toks[gt].end, "standard:type-argument-list-spacing") {
                edits.push(Edit { start: toks[gt].end as usize, end: toks[gt + 1].start as usize, replacement: String::new() });
            }
        }
        // Inside `<...>` on a single line.
        if !f.text(n).contains(&b'\n') {
            if lt + 1 < gt && toks[lt].end < toks[lt + 1].start && !has_comment_between(f, toks[lt].end, toks[lt + 1].start) {
                if !supp.suppressed(toks[lt].end, "standard:type-argument-list-spacing") {
                    edits.push(Edit { start: toks[lt].end as usize, end: toks[lt + 1].start as usize, replacement: String::new() });
                }
            }
            if gt > lt + 1 && toks[gt - 1].end < toks[gt].start && !has_comment_between(f, toks[gt - 1].end, toks[gt].start) {
                if !supp.suppressed(toks[gt - 1].end, "standard:type-argument-list-spacing") {
                    edits.push(Edit { start: toks[gt - 1].end as usize, end: toks[gt].start as usize, replacement: String::new() });
                }
            }
        }
    }
}

fn fix_type_parameter_list_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    let toks = &f.lexed.toks;
    for n in 0..tree.len() {
        if tree.k(n) != K::TypeParameterList {
            continue;
        }
        let ts = tree.tok_start[n as usize] as usize;
        let te = tree.tok_end[n as usize] as usize;
        if ts + 1 >= te || te > toks.len() {
            continue;
        }
        let lt = ts;
        let gt = te - 1;
        if toks[lt].kind != T::Lt || toks[gt].kind != T::Gt {
            continue;
        }
        let parent = tree.parent_of(n).unwrap_or(0);
        let pk = tree.k(parent);
        match pk {
            K::Class | K::TypeAlias => {
                if lt > 0
                    && (lt as u32) > tree.tok_start[parent as usize]
                    && toks[lt - 1].end < toks[lt].start
                    && !has_comment_between(f, toks[lt - 1].end, toks[lt].start)
                    && !supp.suppressed(toks[lt - 1].end, "standard:type-parameter-list-spacing")
                {
                    edits.push(Edit { start: toks[lt - 1].end as usize, end: toks[lt].start as usize, replacement: String::new() });
                }
            }
            K::Fun => {
                if lt > 0 && !has_comment_between(f, toks[lt - 1].end, toks[lt].start) {
                    let gap = &f.src[toks[lt - 1].end as usize..toks[lt].start as usize];
                    if gap != b" " && !supp.suppressed(toks[lt - 1].end, "standard:type-parameter-list-spacing") {
                        edits.push(Edit { start: toks[lt - 1].end as usize, end: toks[lt].start as usize, replacement: " ".to_string() });
                    }
                }
                if gt + 1 < toks.len() && !has_comment_between(f, toks[gt].end, toks[gt + 1].start) {
                    let gap = &f.src[toks[gt].end as usize..toks[gt + 1].start as usize];
                    if gap != b" " && !supp.suppressed(toks[gt].end, "standard:type-parameter-list-spacing") {
                        edits.push(Edit { start: toks[gt].end as usize, end: toks[gt + 1].start as usize, replacement: " ".to_string() });
                    }
                }
            }
            _ => {}
        }
        // Inside `<...>` on a single line.
        if !f.text(n).contains(&b'\n') {
            if lt + 1 < gt && toks[lt].end < toks[lt + 1].start && !has_comment_between(f, toks[lt].end, toks[lt + 1].start) {
                if !supp.suppressed(toks[lt].end, "standard:type-parameter-list-spacing") {
                    edits.push(Edit { start: toks[lt].end as usize, end: toks[lt + 1].start as usize, replacement: String::new() });
                }
            }
            if gt > lt + 1 && toks[gt - 1].end < toks[gt].start && !has_comment_between(f, toks[gt - 1].end, toks[gt].start) {
                if !supp.suppressed(toks[gt - 1].end, "standard:type-parameter-list-spacing") {
                    edits.push(Edit { start: toks[gt - 1].end as usize, end: toks[gt].start as usize, replacement: String::new() });
                }
            }
        }
    }
}

fn fix_annotation_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    let toks = &f.lexed.toks;
    for n in 0..tree.len() {
        if tree.k(n) != K::ModifierList {
            continue;
        }
        let anns: Vec<u32> = tree.children(n).filter(|&c| tree.k(c) == K::AnnotationEntry).collect();
        if anns.is_empty() {
            continue;
        }
        if supp.suppressed(f.span(n).1, "standard:annotation-spacing") {
            continue;
        }
        // Collapse blank lines after each annotation entry and after the modifier list itself.
        let mut check_after = anns;
        check_after.push(n);
        for item in check_after {
            let te = tree.tok_end[item as usize] as usize;
            if te == 0 || te >= toks.len() {
                continue;
            }
            let s = toks[te - 1].end as usize;
            let e = toks[te].start as usize;
            if s >= e || has_comment_between(f, s as u32, e as u32) {
                continue;
            }
            let gap = &f.src[s..e];
            if gap.iter().filter(|&&b| b == b'\n').count() > 1 {
                let last_nl = gap.iter().rposition(|&b| b == b'\n').unwrap();
                let Ok(indent) = std::str::from_utf8(&gap[last_nl + 1..]) else { continue };
                edits.push(Edit { start: s, end: e, replacement: format!("\n{indent}") });
            }
        }
    }
}

fn fix_parameter_list_spacing(f: &KtFile, supp: &Suppressions, edits: &mut Vec<Edit>) {
    let tree = f.tree;
    let toks = &f.lexed.toks;
    for n in 0..tree.len() {
        if tree.k(n) != K::ValueParameterList {
            continue;
        }
        let ts = tree.tok_start[n as usize] as usize;
        let te = tree.tok_end[n as usize] as usize;
        if ts + 1 >= te || te > toks.len() {
            continue;
        }
        let lp = ts;
        let rp = te - 1;
        if toks[lp].kind != T::LPar || toks[rp].kind != T::RPar {
            continue;
        }
        if !f.text(n).contains(&b'\n') {
            if lp + 1 < rp && toks[lp].end < toks[lp + 1].start && !has_comment_between(f, toks[lp].end, toks[lp + 1].start) {
                if !supp.suppressed(toks[lp].end, "standard:parameter-list-spacing") {
                    edits.push(Edit { start: toks[lp].end as usize, end: toks[lp + 1].start as usize, replacement: String::new() });
                }
            }
            if rp > lp + 1 && toks[rp - 1].end < toks[rp].start && !has_comment_between(f, toks[rp - 1].end, toks[rp].start) {
                if !supp.suppressed(toks[rp - 1].end, "standard:parameter-list-spacing") {
                    edits.push(Edit { start: toks[rp - 1].end as usize, end: toks[rp].start as usize, replacement: String::new() });
                }
            }
        }
        // Single-space after comma and no space before comma inside the parameter list.
        for i in (lp + 1)..rp {
            if toks[i].kind == T::Comma {
                if toks[i - 1].end < toks[i].start && !has_comment_between(f, toks[i - 1].end, toks[i].start) {
                    if !supp.suppressed(toks[i - 1].end, "standard:parameter-list-spacing") {
                        edits.push(Edit { start: toks[i - 1].end as usize, end: toks[i].start as usize, replacement: String::new() });
                    }
                }
                if i + 1 < rp && !has_comment_between(f, toks[i].end, toks[i + 1].start) {
                    let gap = &f.src[toks[i].end as usize..toks[i + 1].start as usize];
                    if !gap.contains(&b'\n') && gap != b" " && !supp.suppressed(toks[i].end, "standard:parameter-list-spacing") {
                        edits.push(Edit { start: toks[i].end as usize, end: toks[i + 1].start as usize, replacement: " ".to_string() });
                    }
                }
            }
        }
    }
}
