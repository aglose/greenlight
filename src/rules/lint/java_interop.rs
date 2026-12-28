//! Opt-in Java checks from Android lint's `InteroperabilityDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/InteroperabilityDetector.kt`
//! (`InteroperabilityDetector$JavaVisitor`).
//!
//! Issues (all opt-in, `default_active: false`):
//! - `KotlinPropertyAccess`: Kotlin Property Access
//! - `LambdaLast`: Lambda Parameters Last
//! - `NoHardKeywords`: No Hard Kotlin Keywords
//!
//! All three issues apply only to non-test Java sources (lint's Kotlin visitor skips them).
//! When none of these three issues is enabled in the run, no `.java` files are read or parsed.

use super::java_source::{self, Token};
use crate::classpath::{callable_flags, ClassKind, Classpath, Ty};
use crate::rules::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub const IMPLEMENTED: bool = true;

pub static KOTLIN_PROPERTY: RuleMeta = RuleMeta {
    id: "KotlinPropertyAccess",
    origin: Origin::Lint,
    set: "Interoperability:Kotlin Interoperability",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static LAMBDA_LAST: RuleMeta = RuleMeta {
    id: "LambdaLast",
    origin: Origin::Lint,
    set: "Interoperability:Kotlin Interoperability",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static NO_HARD_KOTLIN_KEYWORDS: RuleMeta = RuleMeta {
    id: "NoHardKeywords",
    origin: Origin::Lint,
    set: "Interoperability:Kotlin Interoperability",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&KOTLIN_PROPERTY, &LAMBDA_LAST, &NO_HARD_KOTLIN_KEYWORDS];
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check {
    cache: Option<PathBuf>,
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.cache = cfg.lib_cache.map(PathBuf::from);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let check_property = out.is_enabled(&KOTLIN_PROPERTY);
        let check_lambda = out.is_enabled(&LAMBDA_LAST);
        let check_keywords = out.is_enabled(&NO_HARD_KOTLIN_KEYWORDS);
        if !check_property && !check_lambda && !check_keywords {
            return;
        }

        let mut model = JavaModel::default();
        java_source::visit(p, out, |file, src, tokens, _| {
            model.parse_file(file, src, tokens);
        });
        if model.types.is_empty() {
            return;
        }
        model.build_index();

        let cp = (!p.classpath.is_empty())
            .then(|| Classpath::open_cached(&p.classpath, self.cache.as_deref()));

        let checker = Checker {
            model: &model,
            cp: cp.as_ref(),
        };

        for cls_idx in 0..model.types.len() {
            let cls = &model.types[cls_idx];
            if !cls.is_public {
                continue;
            }
            if check_keywords {
                for field in &cls.fields {
                    if matches!(field.vis, Vis::Public | Vis::Protected) {
                        checker.check_hard_keyword_field(cls, field, out);
                    }
                }
            }
            for (m_idx, method) in cls.methods.iter().enumerate() {
                if !matches!(method.vis, Vis::Public | Vis::Protected) {
                    continue;
                }
                if check_keywords {
                    checker.check_hard_keyword_method(cls_idx, m_idx, out);
                }
                if check_property && is_likely_setter(method) {
                    checker.check_kotlin_property(cls_idx, m_idx, out);
                }
                if check_lambda {
                    checker.check_lambda_last(cls_idx, m_idx, out);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Java declaration model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TypeKind {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Vis {
    Public,
    Protected,
    Package,
    Private,
}

#[derive(Clone, Debug)]
struct ImportDecl {
    path: String,
    star: bool,
    is_static: bool,
}

#[derive(Clone, Debug)]
struct FileInfo {
    package: String,
    imports: Vec<ImportDecl>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum TypeArg {
    Type(TypeExpr),
    Wildcard,
    Extends(TypeExpr),
    Super(TypeExpr),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TypeExpr {
    raw: String,
    args: Vec<TypeArg>,
    array_dims: u8,
    varargs: bool,
}

impl TypeExpr {
    fn presentable(&self) -> String {
        let mut s = String::new();
        let simple = self.raw.rsplit('.').next().unwrap_or(&self.raw);
        s.push_str(simple);
        if !self.args.is_empty() {
            s.push('<');
            for (idx, arg) in self.args.iter().enumerate() {
                if idx > 0 {
                    s.push_str(", ");
                }
                match arg {
                    TypeArg::Type(t) => s.push_str(&t.presentable()),
                    TypeArg::Wildcard => s.push('?'),
                    TypeArg::Extends(t) => {
                        s.push_str("? extends ");
                        s.push_str(&t.presentable());
                    }
                    TypeArg::Super(t) => {
                        s.push_str("? super ");
                        s.push_str(&t.presentable());
                    }
                }
            }
            s.push('>');
        }
        for _ in 0..self.array_dims {
            s.push_str("[]");
        }
        if self.varargs {
            s.push_str("...");
        }
        s
    }
}

#[derive(Clone, Debug)]
struct ParamDecl {
    name: String,
    ty: TypeExpr,
    line: u32,
    col: u32,
}

#[derive(Clone, Debug)]
struct MethodDecl {
    name: String,
    name_line: u32,
    name_col: u32,
    vis: Vis,
    is_static: bool,
    static_kw_loc: Option<(u32, u32)>,
    is_abstract: bool,
    is_constructor: bool,
    has_override: bool,
    type_params: Vec<String>,
    ret_ty: Option<TypeExpr>,
    params: Vec<ParamDecl>,
    suppressions: Vec<u8>,
}

#[derive(Clone, Debug)]
struct FieldDecl {
    name: String,
    name_line: u32,
    name_col: u32,
    vis: Vis,
    suppressions: Vec<u8>,
}

#[derive(Clone, Debug)]
struct TypeDecl {
    file: u32,
    file_info_idx: usize,
    kind: TypeKind,
    fqn: String,
    /// Enclosing class FQN chain from outermost to innermost (including `self.fqn`).
    enclosing_fqns: Vec<String>,
    is_public: bool,
    /// Type parameters in scope on this class (including outer non-static enclosing classes).
    type_params: Vec<String>,
    /// Raw supertype names from `extends` (classes for class, interfaces for interface).
    extends: Vec<String>,
    /// Raw superinterface names from `implements`.
    implements: Vec<String>,
    methods: Vec<MethodDecl>,
    fields: Vec<FieldDecl>,
}

#[derive(Default)]
struct JavaModel {
    files: Vec<FileInfo>,
    types: Vec<TypeDecl>,
    by_fqn: HashMap<String, usize>,
}

impl JavaModel {
    fn build_index(&mut self) {
        for (idx, t) in self.types.iter().enumerate() {
            self.by_fqn.entry(t.fqn.clone()).or_insert(idx);
        }
    }

    fn parse_file(&mut self, file: u32, src: &str, tokens: &[Token<'_>]) {
        let mut package = String::new();
        let mut imports = Vec::new();
        let mut i = 0usize;

        while i < tokens.len() {
            match tokens[i].text {
                "package" => {
                    let (path, next) = read_qualified_path(tokens, i + 1);
                    package = path;
                    i = skip_past_semi(tokens, next);
                }
                "import" => {
                    let mut j = i + 1;
                    let is_static = tokens.get(j).is_some_and(|t| t.text == "static");
                    if is_static {
                        j += 1;
                    }
                    let (mut path, next) = read_qualified_path(tokens, j);
                    let star = path.ends_with(".*");
                    if star {
                        path.truncate(path.len() - 2);
                    }
                    if !path.is_empty() {
                        imports.push(ImportDecl { path, star, is_static });
                    }
                    i = skip_past_semi(tokens, next);
                }
                ";" => i += 1,
                _ => break,
            }
        }

        let file_info_idx = self.files.len();
        self.files.push(FileInfo {
            package: package.clone(),
            imports,
        });

        while i < tokens.len() {
            if tokens[i].text == ";" {
                i += 1;
                continue;
            }
            let decl_at = tokens[i].at;
            let (mods, next) = parse_modifiers(tokens, i);
            i = next;
            if is_type_decl_start(tokens, i) {
                let mut sup = Vec::new();
                append_suppressions(&mut sup, &mods.suppressions);
                append_noindent_suppress(&mut sup, src, decl_at);
                i = self.parse_type_decl(
                    file,
                    file_info_idx,
                    src,
                    tokens,
                    i,
                    &mods,
                    &package,
                    &[],
                    &[],
                    &sup,
                    None,
                );
            } else {
                i = skip_item(tokens, i, tokens.len());
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn parse_type_decl(
        &mut self,
        file: u32,
        file_info_idx: usize,
        src: &str,
        tokens: &[Token<'_>],
        mut i: usize,
        mods: &Modifiers,
        package: &str,
        outer_fqns: &[String],
        outer_type_params: &[String],
        suppressions: &[u8],
        enclosing_kind: Option<TypeKind>,
    ) -> usize {
        let kind = match tokens.get(i).map(|t| t.text) {
            Some("class") => {
                i += 1;
                TypeKind::Class
            }
            Some("interface") => {
                i += 1;
                TypeKind::Interface
            }
            Some("enum") => {
                i += 1;
                TypeKind::Enum
            }
            Some("record") => {
                i += 1;
                TypeKind::Record
            }
            Some("@") if tokens.get(i + 1).is_some_and(|t| t.text == "interface") => {
                i += 2;
                TypeKind::Annotation
            }
            _ => return skip_item(tokens, i, tokens.len()),
        };

        let Some(name_tok) = tokens.get(i).filter(|t| is_ident(t.text)) else {
            return skip_item(tokens, i, tokens.len());
        };
        let simple_name = name_tok.text.to_owned();
        i += 1;

        let fqn = if let Some(parent) = outer_fqns.last() {
            format!("{parent}.{simple_name}")
        } else if package.is_empty() {
            simple_name.clone()
        } else {
            format!("{package}.{simple_name}")
        };
        let mut enclosing_fqns = outer_fqns.to_vec();
        enclosing_fqns.push(fqn.clone());

        let mut type_params = if mods.is_static
            || matches!(
                kind,
                TypeKind::Interface | TypeKind::Enum | TypeKind::Record | TypeKind::Annotation
            )
            || matches!(enclosing_kind, Some(TypeKind::Interface | TypeKind::Annotation))
        {
            Vec::new()
        } else {
            outer_type_params.to_vec()
        };

        if tokens.get(i).is_some_and(|t| t.text == "<") {
            let (own_tp, next) = parse_type_param_names(tokens, i);
            type_params.extend(own_tp);
            i = next;
        }

        // Record header `(int x, String y)`
        if kind == TypeKind::Record && tokens.get(i).is_some_and(|t| t.text == "(") {
            if let Some(close) = tokens[i].pair {
                i = close + 1;
            }
        }

        let mut extends = Vec::new();
        let mut implements = Vec::new();
        while i < tokens.len() && tokens[i].text != "{" && tokens[i].text != ";" {
            match tokens[i].text {
                "extends" => {
                    let (list, next) = parse_supertype_list(tokens, i + 1);
                    extends.extend(list);
                    i = next;
                }
                "implements" => {
                    let (list, next) = parse_supertype_list(tokens, i + 1);
                    implements.extend(list);
                    i = next;
                }
                "permits" => {
                    let (_, next) = parse_supertype_list(tokens, i + 1);
                    i = next;
                }
                _ => i += 1,
            }
        }

        if i >= tokens.len() || tokens[i].text != "{" {
            return if i < tokens.len() && tokens[i].text == ";" {
                i + 1
            } else {
                i
            };
        }
        let Some(body_end) = tokens[i].pair else {
            return tokens.len();
        };

        let is_public = mods.vis == Some(Vis::Public)
            || matches!(enclosing_kind, Some(TypeKind::Interface | TypeKind::Annotation));

        let cls_idx = self.types.len();
        self.types.push(TypeDecl {
            file,
            file_info_idx,
            kind,
            fqn,
            enclosing_fqns: enclosing_fqns.clone(),
            is_public,
            type_params: type_params.clone(),
            extends,
            implements,
            methods: Vec::new(),
            fields: Vec::new(),
        });

        let mut cursor = i + 1;

        // Parse enum constants before the first `;` (or `}`).
        if kind == TypeKind::Enum {
            cursor = self.parse_enum_constants(
                cls_idx,
                src,
                tokens,
                cursor,
                body_end,
                suppressions,
            );
        }

        // Parse members inside `{ ... }`.
        while cursor < body_end {
            if tokens[cursor].text == ";" {
                cursor += 1;
                continue;
            }
            if tokens[cursor].text == "{" {
                cursor = tokens[cursor].pair.map_or(body_end, |c| c + 1);
                continue;
            }

            let member_at = tokens[cursor].at;
            let (m_mods, next) = parse_modifiers(tokens, cursor);
            cursor = next;
            if cursor >= body_end {
                break;
            }

            // Static initializer block `static { ... }`
            if tokens[cursor].text == "{" {
                cursor = tokens[cursor].pair.map_or(body_end, |c| c + 1);
                continue;
            }

            let mut member_sup = suppressions.to_vec();
            append_suppressions(&mut member_sup, &m_mods.suppressions);
            append_noindent_suppress(&mut member_sup, src, member_at);

            // Nested type declaration
            if is_type_decl_start(tokens, cursor) {
                cursor = self.parse_type_decl(
                    file,
                    file_info_idx,
                    src,
                    tokens,
                    cursor,
                    &m_mods,
                    package,
                    &enclosing_fqns,
                    &type_params,
                    &member_sup,
                    Some(kind),
                );
                continue;
            }

            // Optional method/constructor type parameters `<T, U>`
            let mut method_tp = Vec::new();
            if tokens[cursor].text == "<" {
                let (tp, next) = parse_type_param_names(tokens, cursor);
                method_tp = tp;
                cursor = next;
                if cursor >= body_end {
                    break;
                }
            }

            // Constructor: `SimpleName(...)`
            if tokens[cursor].text == simple_name
                && tokens.get(cursor + 1).is_some_and(|t| t.text == "(")
            {
                let name_tok = tokens[cursor];
                let paren = cursor + 1;
                let Some(paren_end) = tokens[paren].pair else {
                    break;
                };
                let params = parse_params(tokens, paren + 1, paren_end);
                cursor = skip_method_tail(tokens, paren_end + 1, body_end);
                let vis = match m_mods.vis {
                    Some(v) => v,
                    None if kind == TypeKind::Enum => Vis::Private,
                    None => Vis::Package,
                };
                self.types[cls_idx].methods.push(MethodDecl {
                    name: name_tok.text.to_owned(),
                    name_line: name_tok.line,
                    name_col: name_tok.col,
                    vis,
                    is_static: false,
                    static_kw_loc: None,
                    is_abstract: false,
                    is_constructor: true,
                    has_override: false,
                    type_params: method_tp,
                    ret_ty: None,
                    params,
                    suppressions: member_sup,
                });
                continue;
            }

            // Method or field: parse return/field type first.
            let Some((mut ty, after_ty)) = parse_type_expr(tokens, cursor, body_end) else {
                cursor = skip_item(tokens, cursor, body_end);
                continue;
            };
            cursor = after_ty;
            if cursor >= body_end || !is_ident(tokens[cursor].text) {
                cursor = skip_item(tokens, cursor, body_end);
                continue;
            }

            let name_tok = tokens[cursor];
            if tokens.get(cursor + 1).is_some_and(|t| t.text == "(") {
                // Method declaration
                let paren = cursor + 1;
                let Some(paren_end) = tokens[paren].pair else {
                    break;
                };
                let params = parse_params(tokens, paren + 1, paren_end);
                let mut after_params = paren_end + 1;
                // C-style trailing array brackets on method return type: `int foo()[]`
                while after_params < body_end && tokens[after_params].text == "[" {
                    if let Some(c) = tokens[after_params].pair {
                        ty.array_dims = ty.array_dims.saturating_add(1);
                        after_params = c + 1;
                    } else {
                        break;
                    }
                }
                cursor = skip_method_tail(tokens, after_params, body_end);

                let in_interface = matches!(kind, TypeKind::Interface | TypeKind::Annotation);
                let vis = match m_mods.vis {
                    Some(v) => v,
                    None if in_interface => Vis::Public,
                    None => Vis::Package,
                };
                let is_abstract = m_mods.is_abstract
                    || (in_interface
                        && !m_mods.is_default
                        && !m_mods.is_static
                        && vis != Vis::Private);

                self.types[cls_idx].methods.push(MethodDecl {
                    name: name_tok.text.to_owned(),
                    name_line: name_tok.line,
                    name_col: name_tok.col,
                    vis,
                    is_static: m_mods.is_static,
                    static_kw_loc: m_mods.static_kw_loc,
                    is_abstract,
                    is_constructor: false,
                    has_override: m_mods.has_override,
                    type_params: method_tp,
                    ret_ty: Some(ty),
                    params,
                    suppressions: member_sup,
                });
            } else {
                // Field declaration (supports comma-separated declarators `int a, b = 1, c[];`)
                let in_interface = matches!(kind, TypeKind::Interface | TypeKind::Annotation);
                let vis = match m_mods.vis {
                    Some(v) => v,
                    None if in_interface => Vis::Public,
                    None => Vis::Package,
                };
                loop {
                    if cursor >= body_end || !is_ident(tokens[cursor].text) {
                        cursor = skip_item(tokens, cursor, body_end);
                        break;
                    }
                    let f_tok = tokens[cursor];
                    self.types[cls_idx].fields.push(FieldDecl {
                        name: f_tok.text.to_owned(),
                        name_line: f_tok.line,
                        name_col: f_tok.col,
                        vis,
                        suppressions: member_sup.clone(),
                    });
                    cursor += 1;
                    // Skip array dims and optional `= initializer` up to `,` or `;`
                    while cursor < body_end
                        && tokens[cursor].text != ","
                        && tokens[cursor].text != ";"
                    {
                        if let Some(close) = tokens[cursor].pair {
                            if close > cursor {
                                cursor = close + 1;
                                continue;
                            }
                        }
                        cursor += 1;
                    }
                    if cursor < body_end && tokens[cursor].text == "," {
                        cursor += 1;
                        continue;
                    }
                    if cursor < body_end && tokens[cursor].text == ";" {
                        cursor += 1;
                    }
                    break;
                }
            }
        }

        body_end + 1
    }

    fn parse_enum_constants(
        &mut self,
        cls_idx: usize,
        src: &str,
        tokens: &[Token<'_>],
        mut i: usize,
        body_end: usize,
        type_suppressions: &[u8],
    ) -> usize {
        while i < body_end {
            if tokens[i].text == ";" {
                return i + 1;
            }
            let const_at = tokens[i].at;
            let mut const_sup = type_suppressions.to_vec();
            while i < body_end && tokens[i].text == "@" {
                let (_, anns, next) = parse_annotation(tokens, i);
                append_suppressions(&mut const_sup, &anns);
                i = next;
            }
            if i >= body_end || tokens[i].text == ";" {
                return if i < body_end { i + 1 } else { i };
            }
            if !is_ident(tokens[i].text) {
                return i;
            }
            append_noindent_suppress(&mut const_sup, src, const_at);
            let name_tok = tokens[i];
            self.types[cls_idx].fields.push(FieldDecl {
                name: name_tok.text.to_owned(),
                name_line: name_tok.line,
                name_col: name_tok.col,
                vis: Vis::Public,
                suppressions: const_sup,
            });
            i += 1;
            if i < body_end && tokens[i].text == "(" {
                i = tokens[i].pair.map_or(body_end, |c| c + 1);
            }
            if i < body_end && tokens[i].text == "{" {
                // Enum constant class body is an anonymous class: skip it.
                i = tokens[i].pair.map_or(body_end, |c| c + 1);
            }
            if i < body_end && tokens[i].text == "," {
                i += 1;
                continue;
            }
            if i < body_end && tokens[i].text == ";" {
                return i + 1;
            }
            break;
        }
        i
    }
}

// ---------------------------------------------------------------------------
// Token-level parsing helpers
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Modifiers {
    vis: Option<Vis>,
    is_static: bool,
    static_kw_loc: Option<(u32, u32)>,
    is_abstract: bool,
    is_default: bool,
    has_override: bool,
    suppressions: Vec<u8>,
}

fn is_ident(s: &str) -> bool {
    s.bytes().next().is_some_and(|b| {
        b.is_ascii_alphabetic() || matches!(b, b'_' | b'$' | 128..=255)
    })
}

fn is_primitive(s: &str) -> bool {
    matches!(
        s,
        "boolean" | "byte" | "short" | "int" | "long" | "char" | "float" | "double" | "void"
    )
}

fn read_qualified_path(tokens: &[Token<'_>], mut i: usize) -> (String, usize) {
    let mut out = String::new();
    while i < tokens.len() {
        let t = tokens[i].text;
        if is_ident(t) || t == "*" {
            out.push_str(t);
            i += 1;
            if tokens.get(i).is_some_and(|n| n.text == ".") {
                out.push('.');
                i += 1;
                continue;
            }
        }
        break;
    }
    (out, i)
}

fn skip_past_semi(tokens: &[Token<'_>], mut i: usize) -> usize {
    while i < tokens.len() {
        if tokens[i].text == ";" {
            return i + 1;
        }
        i += 1;
    }
    i
}

fn parse_annotation(tokens: &[Token<'_>], i: usize) -> (String, Vec<u8>, usize) {
    // Caller ensures tokens[i].text == "@"
    let (name, mut j) = read_qualified_path(tokens, i + 1);
    let simple = name.rsplit('.').next().unwrap_or(&name);
    let is_suppress = matches!(simple, "SuppressLint" | "SuppressWarnings");
    let mut sup = Vec::new();
    if tokens.get(j).is_some_and(|t| t.text == "(") {
        if let Some(close) = tokens[j].pair {
            if is_suppress {
                for tok in &tokens[j + 1..close] {
                    if let Some(val) = unquote_string(tok.text) {
                        if !val.is_empty() {
                            append_suppressions(&mut sup, val.as_bytes());
                        }
                    }
                }
            }
            j = close + 1;
        } else {
            j += 1;
        }
    }
    (simple.to_owned(), sup, j)
}

fn unquote_string(s: &str) -> Option<&str> {
    if let Some(inner) = s.strip_prefix("\"\"\"").and_then(|r| r.strip_suffix("\"\"\"")) {
        Some(inner.trim())
    } else if let Some(inner) = s.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        Some(inner)
    } else {
        None
    }
}

fn append_suppressions(dst: &mut Vec<u8>, src: &[u8]) {
    if src.is_empty() {
        return;
    }
    if !dst.is_empty() {
        dst.push(b',');
    }
    dst.extend_from_slice(src);
}

fn append_noindent_suppress(dst: &mut Vec<u8>, src: &str, decl_at: usize) {
    let prefix = &src[..decl_at.min(src.len())];
    let Some(mut line_end) = prefix.rfind('\n') else {
        return;
    };
    loop {
        let line_start = prefix[..line_end].rfind('\n').map_or(0, |p| p + 1);
        let line = prefix[line_start..line_end].trim();
        if let Some(comment) = line.strip_prefix("//") {
            let trimmed = comment.trim_start();
            if let Some(rest) = trimmed.strip_prefix("noinspection") {
                if rest.starts_with(char::is_whitespace) {
                    let dir = rest.trim();
                    if !dir.is_empty() {
                        if !dst.is_empty() {
                            dst.push(b',');
                        }
                        dst.push(b'!');
                        for b in dir.bytes() {
                            dst.push(if b == b',' { b' ' } else { b });
                        }
                    }
                }
            }
        } else {
            break;
        }
        if line_start == 0 {
            break;
        }
        line_end = line_start - 1;
    }
}

fn parse_modifiers(tokens: &[Token<'_>], mut i: usize) -> (Modifiers, usize) {
    let mut mods = Modifiers::default();
    while i < tokens.len() {
        match tokens[i].text {
            "@" => {
                if tokens.get(i + 1).is_some_and(|t| t.text == "interface") {
                    break;
                }
                let (simple, sup, next) = parse_annotation(tokens, i);
                if simple == "Override" {
                    mods.has_override = true;
                }
                append_suppressions(&mut mods.suppressions, &sup);
                i = next;
            }
            "public" => {
                mods.vis = Some(Vis::Public);
                i += 1;
            }
            "protected" => {
                mods.vis = Some(Vis::Protected);
                i += 1;
            }
            "private" => {
                mods.vis = Some(Vis::Private);
                i += 1;
            }
            "static" => {
                mods.is_static = true;
                if mods.static_kw_loc.is_none() {
                    mods.static_kw_loc = Some((tokens[i].line, tokens[i].col));
                }
                i += 1;
            }
            "abstract" => {
                mods.is_abstract = true;
                i += 1;
            }
            "default" => {
                mods.is_default = true;
                i += 1;
            }
            "final" | "synchronized" | "native" | "strictfp" | "transient" | "volatile" => {
                i += 1;
            }
            "sealed" if looks_like_type_modifier(tokens, i + 1) => {
                i += 1;
            }
            "non"
                if tokens.get(i + 1).is_some_and(|t| t.text == "-")
                    && tokens.get(i + 2).is_some_and(|t| t.text == "sealed")
                    && looks_like_type_modifier(tokens, i + 3) =>
            {
                i += 3;
            }
            _ => break,
        }
    }
    (mods, i)
}

fn looks_like_type_modifier(tokens: &[Token<'_>], mut i: usize) -> bool {
    while i < tokens.len() {
        match tokens[i].text {
            "class" | "interface" => return true,
            "@" => {
                if tokens.get(i + 1).is_some_and(|t| t.text == "interface") {
                    return false;
                }
                let (_, _, next) = parse_annotation(tokens, i);
                i = next;
            }
            "public" | "protected" | "private" | "static" | "final" | "abstract" | "strictfp" => {
                i += 1;
            }
            _ => return false,
        }
    }
    false
}

fn is_type_decl_start(tokens: &[Token<'_>], i: usize) -> bool {
    match tokens.get(i).map(|t| t.text) {
        Some("class" | "interface" | "enum") => true,
        Some("@") => tokens.get(i + 1).is_some_and(|t| t.text == "interface"),
        Some("record") => {
            tokens.get(i + 1).is_some_and(|t| is_ident(t.text))
                && tokens
                    .get(i + 2)
                    .is_some_and(|t| matches!(t.text, "(" | "<"))
        }
        _ => false,
    }
}

fn skip_angle_brackets(tokens: &[Token<'_>], i: usize, limit: usize) -> Option<usize> {
    if i >= limit || tokens[i].text != "<" {
        return None;
    }
    let mut depth = 0usize;
    let mut j = i;
    while j < limit {
        match tokens[j].text {
            "<" => depth += 1,
            ">" => {
                depth -= 1;
                if depth == 0 {
                    return Some(j + 1);
                }
            }
            ";" | "{" | "}" => return None,
            "(" | "[" => {
                if let Some(close) = tokens[j].pair {
                    j = close + 1;
                    continue;
                }
            }
            _ => {}
        }
        j += 1;
    }
    None
}

fn parse_type_param_names(tokens: &[Token<'_>], i: usize) -> (Vec<String>, usize) {
    let Some(end) = skip_angle_brackets(tokens, i, tokens.len()) else {
        return (Vec::new(), i + 1);
    };
    let mut names = Vec::new();
    let mut j = i + 1;
    let close = end - 1;
    while j < close {
        // Skip leading annotations on type parameter
        while j < close && tokens[j].text == "@" {
            let (_, _, next) = parse_annotation(tokens, j);
            j = next;
        }
        if j < close && is_ident(tokens[j].text) {
            names.push(tokens[j].text.to_owned());
            j += 1;
        }
        // Skip bounds `extends Foo & Bar<Baz>` up to top-level `,`
        let mut depth = 0usize;
        while j < close {
            match tokens[j].text {
                "<" => depth += 1,
                ">" => depth = depth.saturating_sub(1),
                "," if depth == 0 => {
                    j += 1;
                    break;
                }
                "(" | "[" => {
                    if let Some(c) = tokens[j].pair {
                        j = c + 1;
                        continue;
                    }
                }
                _ => {}
            }
            j += 1;
        }
    }
    (names, end)
}

fn parse_supertype_list(tokens: &[Token<'_>], mut i: usize) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    while i < tokens.len()
        && !matches!(tokens[i].text, "{" | ";" | "extends" | "implements" | "permits")
    {
        if tokens[i].text == "," {
            i += 1;
            continue;
        }
        if let Some((ty, next)) = parse_type_expr(tokens, i, tokens.len()) {
            if !ty.raw.is_empty() {
                out.push(ty.raw);
            }
            i = next;
        } else {
            i += 1;
        }
    }
    (out, i)
}

fn parse_type_expr(tokens: &[Token<'_>], mut i: usize, limit: usize) -> Option<(TypeExpr, usize)> {
    // Skip leading type-use annotations
    while i < limit && tokens[i].text == "@" {
        let (_, _, next) = parse_annotation(tokens, i);
        i = next;
    }
    if i >= limit || !is_ident(tokens[i].text) {
        return None;
    }

    let mut raw = tokens[i].text.to_owned();
    let mut args = Vec::new();
    i += 1;

    loop {
        if i < limit && tokens[i].text == "<" {
            let (parsed_args, next) = parse_type_args(tokens, i, limit)?;
            args = parsed_args;
            i = next;
        }
        // Check for `.` (but NOT varargs `...`)
        if i < limit
            && tokens[i].text == "."
            && !(i + 2 < limit && tokens[i + 1].text == "." && tokens[i + 2].text == ".")
        {
            i += 1;
            while i < limit && tokens[i].text == "@" {
                let (_, _, next) = parse_annotation(tokens, i);
                i = next;
            }
            if i < limit && is_ident(tokens[i].text) {
                raw.push('.');
                raw.push_str(tokens[i].text);
                // Inner class replaces outer type args for presentable/comparison purposes
                args.clear();
                i += 1;
                continue;
            }
        }
        break;
    }

    let mut array_dims = 0u8;
    loop {
        let mut j = i;
        while j < limit && tokens[j].text == "@" {
            let (_, _, next) = parse_annotation(tokens, j);
            j = next;
        }
        if j < limit && tokens[j].text == "[" {
            if let Some(close) = tokens[j].pair {
                if close < limit {
                    array_dims = array_dims.saturating_add(1);
                    i = close + 1;
                    continue;
                }
            }
        }
        break;
    }

    let mut varargs = false;
    {
        let mut j = i;
        while j < limit && tokens[j].text == "@" {
            let (_, _, next) = parse_annotation(tokens, j);
            j = next;
        }
        if j + 2 < limit
            && tokens[j].text == "."
            && tokens[j + 1].text == "."
            && tokens[j + 2].text == "."
        {
            varargs = true;
            i = j + 3;
        }
    }

    Some((
        TypeExpr {
            raw,
            args,
            array_dims,
            varargs,
        },
        i,
    ))
}

fn parse_type_args(tokens: &[Token<'_>], i: usize, limit: usize) -> Option<(Vec<TypeArg>, usize)> {
    let end = skip_angle_brackets(tokens, i, limit)?;
    let close = end - 1;
    let mut args = Vec::new();
    let mut j = i + 1;
    while j < close {
        if tokens[j].text == "," {
            j += 1;
            continue;
        }
        while j < close && tokens[j].text == "@" {
            let (_, _, next) = parse_annotation(tokens, j);
            j = next;
        }
        if j >= close {
            break;
        }
        if tokens[j].text == "?" {
            j += 1;
            if j < close && tokens[j].text == "extends" {
                let (bound, next) = parse_type_expr(tokens, j + 1, close)?;
                args.push(TypeArg::Extends(bound));
                j = next;
            } else if j < close && tokens[j].text == "super" {
                let (bound, next) = parse_type_expr(tokens, j + 1, close)?;
                args.push(TypeArg::Super(bound));
                j = next;
            } else {
                args.push(TypeArg::Wildcard);
            }
        } else {
            let (ty, next) = parse_type_expr(tokens, j, close)?;
            args.push(TypeArg::Type(ty));
            j = next;
        }
    }
    Some((args, end))
}

fn parse_params(tokens: &[Token<'_>], start: usize, end: usize) -> Vec<ParamDecl> {
    let mut params = Vec::new();
    let mut i = start;
    while i < end {
        let p_start = i;
        // Find top-level `,` or `end`
        let mut depth = 0usize;
        let mut j = i;
        while j < end {
            match tokens[j].text {
                "<" => depth += 1,
                ">" => depth = depth.saturating_sub(1),
                "," if depth == 0 => break,
                "(" | "[" | "{" => {
                    if let Some(close) = tokens[j].pair {
                        if close < end {
                            j = close + 1;
                            continue;
                        }
                    }
                }
                _ => {}
            }
            j += 1;
        }
        let p_end = j;
        i = if j < end { j + 1 } else { end };

        if p_start >= p_end {
            continue;
        }

        let loc_line = tokens[p_start].line;
        let loc_col = tokens[p_start].col;

        // Skip parameter annotations and `final`
        let mut k = p_start;
        while k < p_end {
            if tokens[k].text == "@" {
                let (_, _, next) = parse_annotation(tokens, k);
                k = next;
            } else if tokens[k].text == "final" {
                k += 1;
            } else {
                break;
            }
        }

        let Some((mut ty, after_ty)) = parse_type_expr(tokens, k, p_end) else {
            continue;
        };
        k = after_ty;

        // Ignore Java 8 receiver parameters (`MyClass this` or `Outer.this`).
        if k < p_end && tokens[k].text == "this" {
            continue;
        }
        if k + 2 < p_end && tokens[k + 1].text == "." && tokens[k + 2].text == "this" {
            continue;
        }

        let name = if k < p_end && is_ident(tokens[k].text) {
            let n = tokens[k].text.to_owned();
            k += 1;
            n
        } else {
            String::new()
        };

        // C-style trailing array brackets on parameter name: `int a[]`
        while k < p_end && tokens[k].text == "[" {
            if let Some(close) = tokens[k].pair {
                if close < p_end {
                    ty.array_dims = ty.array_dims.saturating_add(1);
                    k = close + 1;
                    continue;
                }
            }
            break;
        }

        params.push(ParamDecl {
            name,
            ty,
            line: loc_line,
            col: loc_col,
        });
    }
    params
}

fn skip_method_tail(tokens: &[Token<'_>], mut i: usize, limit: usize) -> usize {
    while i < limit {
        match tokens[i].text {
            ";" => return i + 1,
            "{" => return tokens[i].pair.map_or(limit, |c| c + 1),
            "(" | "[" => {
                if let Some(close) = tokens[i].pair {
                    i = close + 1;
                    continue;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    i
}

fn skip_item(tokens: &[Token<'_>], mut i: usize, limit: usize) -> usize {
    if i >= limit {
        return limit;
    }
    while i < limit {
        match tokens[i].text {
            ";" => return i + 1,
            "{" => return tokens[i].pair.map_or(limit, |c| c + 1),
            "(" | "[" => {
                if let Some(close) = tokens[i].pair {
                    i = close + 1;
                    continue;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    limit
}

// ---------------------------------------------------------------------------
// Rule evaluation
// ---------------------------------------------------------------------------

struct Checker<'a> {
    model: &'a JavaModel,
    cp: Option<&'a Classpath>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ResolvedTypeArg {
    Type(ResolvedType),
    Wildcard,
    Extends(ResolvedType),
    Super(ResolvedType),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ResolvedType {
    fqn: String,
    args: Vec<ResolvedTypeArg>,
    array_dims: u8,
    varargs: bool,
}

impl<'a> Checker<'a> {
    fn resolve_type_name(&self, cls: &TypeDecl, raw: &str, method_tps: &[String]) -> String {
        if is_primitive(raw) {
            return raw.to_owned();
        }
        if !raw.contains('.') && (method_tps.iter().any(|t| t == raw) || cls.type_params.iter().any(|t| t == raw)) {
            return format!("$T:{raw}");
        }

        // 1. Check nested types in enclosing classes (innermost to outermost)
        for enc in cls.enclosing_fqns.iter().rev() {
            let cand = format!("{enc}.{raw}");
            if self.type_exists(&cand) {
                return cand;
            }
        }

        // 2. Check nested types in supertypes of enclosing classes (simple single-hop)
        if !raw.contains('.') {
            for st_raw in cls.extends.iter().chain(&cls.implements) {
                if st_raw != raw {
                    let st_fqn = self.resolve_super_name(cls, st_raw);
                    let cand = format!("{st_fqn}.{raw}");
                    if self.type_exists(&cand) {
                        return cand;
                    }
                }
            }
        }

        let file_info = &self.model.files[cls.file_info_idx];
        let first = raw.split('.').next().unwrap_or(raw);
        let rest = &raw[first.len()..];

        // 3. Explicit imports
        for imp in &file_info.imports {
            if !imp.star && imp.path.rsplit('.').next() == Some(first) {
                return format!("{}{rest}", imp.path);
            }
        }

        // 4. Same package
        let same_pkg = if file_info.package.is_empty() {
            raw.to_owned()
        } else {
            format!("{}.{raw}", file_info.package)
        };
        if self.type_exists(&same_pkg) {
            return same_pkg;
        }

        // 5. Already fully qualified (e.g. `java.util.concurrent.Executor`)
        if raw.contains('.') && self.type_exists(raw) {
            return raw.to_owned();
        }

        // 6. Star imports
        for imp in &file_info.imports {
            if imp.star && !imp.is_static {
                let cand = format!("{}.{raw}", imp.path);
                if self.type_exists(&cand) {
                    return cand;
                }
            }
        }

        // 7. Implicit `java.lang.*`
        let java_lang = format!("java.lang.{raw}");
        if is_java_lang_type(raw) || self.type_exists(&java_lang) {
            return java_lang;
        }

        // 8. Fallback: if raw already has dots, keep as-is; else qualify in same package
        if raw.contains('.') {
            raw.to_owned()
        } else {
            same_pkg
        }
    }

    fn resolve_super_name(&self, cls: &TypeDecl, raw: &str) -> String {
        // Avoid recursive supertype lookup when resolving extends/implements itself
        for enc in cls.enclosing_fqns.iter().rev() {
            let cand = format!("{enc}.{raw}");
            if self.type_exists(&cand) {
                return cand;
            }
        }
        let file_info = &self.model.files[cls.file_info_idx];
        let first = raw.split('.').next().unwrap_or(raw);
        let rest = &raw[first.len()..];
        for imp in &file_info.imports {
            if !imp.star && imp.path.rsplit('.').next() == Some(first) {
                return format!("{}{rest}", imp.path);
            }
        }
        let same_pkg = if file_info.package.is_empty() {
            raw.to_owned()
        } else {
            format!("{}.{raw}", file_info.package)
        };
        if self.type_exists(&same_pkg) {
            return same_pkg;
        }
        if raw.contains('.') && self.type_exists(raw) {
            return raw.to_owned();
        }
        for imp in &file_info.imports {
            if imp.star && !imp.is_static {
                let cand = format!("{}.{raw}", imp.path);
                if self.type_exists(&cand) {
                    return cand;
                }
            }
        }
        let java_lang = format!("java.lang.{raw}");
        if is_java_lang_type(raw) || self.type_exists(&java_lang) {
            return java_lang;
        }
        if raw.contains('.') {
            raw.to_owned()
        } else {
            same_pkg
        }
    }

    fn type_exists(&self, fqn: &str) -> bool {
        if self.model.by_fqn.contains_key(fqn) {
            return true;
        }
        if let Some(cp) = self.cp {
            if cp.class(fqn).is_some() {
                return true;
            }
        }
        is_known_functional_interface(fqn)
    }

    fn resolve_type(&self, cls: &TypeDecl, ty: &TypeExpr, method_tps: &[String]) -> ResolvedType {
        let fqn = self.resolve_type_name(cls, &ty.raw, method_tps);
        let args = ty
            .args
            .iter()
            .map(|a| match a {
                TypeArg::Type(t) => ResolvedTypeArg::Type(self.resolve_type(cls, t, method_tps)),
                TypeArg::Wildcard => ResolvedTypeArg::Wildcard,
                TypeArg::Extends(t) => ResolvedTypeArg::Extends(self.resolve_type(cls, t, method_tps)),
                TypeArg::Super(t) => ResolvedTypeArg::Super(self.resolve_type(cls, t, method_tps)),
            })
            .collect();
        ResolvedType {
            fqn,
            args,
            array_dims: ty.array_dims,
            varargs: ty.varargs,
        }
    }

    fn is_type_variable_ref(&self, cls: &TypeDecl, method: &MethodDecl, ty: &TypeExpr) -> bool {
        ty.array_dims == 0
            && !ty.varargs
            && ty.args.is_empty()
            && !ty.raw.contains('.')
            && (method.type_params.iter().any(|t| t == &ty.raw)
                || cls.type_params.iter().any(|t| t == &ty.raw))
    }

    /// Walk all supertypes (classes and interfaces) transitively from `cls_idx`.
    fn collect_supertypes(&self, cls_idx: usize, include_interfaces: bool) -> Vec<String> {
        let mut result = Vec::new();
        let mut visited = HashSet::new();
        let cls = &self.model.types[cls_idx];
        visited.insert(cls.fqn.clone());

        let mut queue = Vec::new();
        for s in &cls.extends {
            queue.push(self.resolve_super_name(cls, s));
        }
        if include_interfaces {
            for s in &cls.implements {
                queue.push(self.resolve_super_name(cls, s));
            }
        }

        let mut head = 0;
        while head < queue.len() {
            let fqn = queue[head].clone();
            head += 1;
            if !visited.insert(fqn.clone()) {
                continue;
            }
            if let Some(&sup_idx) = self.model.by_fqn.get(&fqn) {
                let sup = &self.model.types[sup_idx];
                if !include_interfaces && matches!(sup.kind, TypeKind::Interface | TypeKind::Annotation) {
                    continue;
                }
                result.push(fqn);
                for s in &sup.extends {
                    queue.push(self.resolve_super_name(sup, s));
                }
                if include_interfaces {
                    for s in &sup.implements {
                        queue.push(self.resolve_super_name(sup, s));
                    }
                }
            } else if let Some(cp) = self.cp {
                if let Some(lib) = cp.class(&fqn) {
                    if !include_interfaces && matches!(lib.kind, ClassKind::Interface | ClassKind::AnnotationClass) {
                        continue;
                    }
                    result.push(fqn);
                    for st in &lib.supertypes {
                        if let Ty::Class { fq: st_fq, .. } = st {
                            queue.push(st_fq.to_string());
                        }
                    }
                } else {
                    result.push(fqn);
                }
            } else {
                result.push(fqn);
            }
        }
        result
    }

    fn is_inherited(&self, cls_idx: usize, method: &MethodDecl) -> bool {
        if method.is_constructor || method.is_static {
            return false;
        }
        if method.has_override {
            return true;
        }
        // Standard java.lang.Object methods
        if is_object_method(&method.name, method.params.len()) {
            return true;
        }
        for sup_fqn in self.collect_supertypes(cls_idx, true) {
            if let Some(&sup_idx) = self.model.by_fqn.get(&sup_fqn) {
                let sup = &self.model.types[sup_idx];
                if sup.methods.iter().any(|m| {
                    !m.is_constructor
                        && !m.is_static
                        && m.vis != Vis::Private
                        && m.name == method.name
                        && m.params.len() == method.params.len()
                }) {
                    return true;
                }
            } else if let Some(cp) = self.cp {
                if let Some(lib) = cp.class(&sup_fqn) {
                    if lib.members.iter().any(|m| {
                        m.kind == crate::classpath::CallableKind::Fun
                            && (m.flags & callable_flags::PRIVATE) == 0
                            && (m.flags & callable_flags::STATIC) == 0
                            && &*m.name == method.name
                            && m.params.len() == method.params.len()
                    }) {
                        return true;
                    }
                }
            }
        }
        false
    }

    // -----------------------------------------------------------------------
    // Rule 1: NoHardKeywords
    // -----------------------------------------------------------------------

    fn check_hard_keyword_field(&self, cls: &TypeDecl, field: &FieldDecl, out: &mut ProjectSink) {
        if !is_kotlin_hard_keyword(&field.name) {
            return;
        }
        if crate::engine::fact_suppressed(&field.suppressions, &NO_HARD_KOTLIN_KEYWORDS) {
            return;
        }
        out.report_at(
            &NO_HARD_KOTLIN_KEYWORDS,
            cls.file,
            field.name_line,
            field.name_col,
            format!(
                "Avoid field names that are Kotlin hard keywords (\"{}\"); see https://android.github.io/kotlin-guides/interop.html#no-hard-keywords",
                field.name
            ),
        );
    }

    fn check_hard_keyword_method(&self, cls_idx: usize, m_idx: usize, out: &mut ProjectSink) {
        let cls = &self.model.types[cls_idx];
        let method = &cls.methods[m_idx];
        if !is_kotlin_hard_keyword(&method.name) {
            return;
        }
        if self.is_inherited(cls_idx, method) {
            return;
        }
        if crate::engine::fact_suppressed(&method.suppressions, &NO_HARD_KOTLIN_KEYWORDS) {
            return;
        }
        out.report_at(
            &NO_HARD_KOTLIN_KEYWORDS,
            cls.file,
            method.name_line,
            method.name_col,
            format!(
                "Avoid method names that are Kotlin hard keywords (\"{}\"); see https://android.github.io/kotlin-guides/interop.html#no-hard-keywords",
                method.name
            ),
        );
    }

    // -----------------------------------------------------------------------
    // Rule 2: LambdaLast
    // -----------------------------------------------------------------------

    fn check_lambda_last(&self, cls_idx: usize, m_idx: usize, out: &mut ProjectSink) {
        let cls = &self.model.types[cls_idx];
        let method = &cls.methods[m_idx];
        if method.params.len() <= 1 {
            return;
        }
        let last_idx = method.params.len() - 1;
        if self.is_functional_param(cls, method, &method.params[last_idx]) {
            return;
        }

        for i in (0..last_idx).rev() {
            let param = &method.params[i];
            if self.is_functional_param(cls, method, param) {
                let fqn = self.resolve_type_name(cls, &param.ty.raw, &method.type_params);
                if fqn == "java.util.concurrent.Executor" {
                    continue;
                }
                if self.is_inherited(cls_idx, method) {
                    return;
                }
                if crate::engine::fact_suppressed(&method.suppressions, &LAMBDA_LAST) {
                    return;
                }
                let last = &method.params[last_idx];
                out.report_at(
                    &LAMBDA_LAST,
                    cls.file,
                    last.line,
                    last.col,
                    format!(
                        "Functional interface parameters (such as parameter {}, \"{}\", in {}.{}) should be last to improve Kotlin interoperability; see https://kotlinlang.org/docs/reference/java-interop.html#sam-conversions",
                        i + 1,
                        param.name,
                        cls.fqn,
                        method.name
                    ),
                );
                break;
            }
        }
    }

    fn is_functional_param(&self, cls: &TypeDecl, method: &MethodDecl, param: &ParamDecl) -> bool {
        // Arrays (`Runnable[]`), varargs (`Runnable...`), primitives, and type variables
        // are not `PsiClassType` resolving to an interface.
        if param.ty.array_dims > 0 || param.ty.varargs || is_primitive(&param.ty.raw) {
            return false;
        }
        if self.is_type_variable_ref(cls, method, &param.ty) {
            return false;
        }
        let fqn = self.resolve_type_name(cls, &param.ty.raw, &method.type_params);
        self.is_functional_interface(&fqn)
    }

    fn is_functional_interface(&self, fqn: &str) -> bool {
        // 1. Project Java interface
        if let Some(&idx) = self.model.by_fqn.get(fqn) {
            let t = &self.model.types[idx];
            if t.kind != TypeKind::Interface {
                return false;
            }
            let abstract_count = t
                .methods
                .iter()
                .filter(|m| !m.is_constructor && m.is_abstract)
                .count();
            if abstract_count == 1 {
                return true;
            }
            if abstract_count > 1 {
                let non_obj_count = t
                    .methods
                    .iter()
                    .filter(|m| {
                        !m.is_constructor
                            && m.is_abstract
                            && !is_object_method(&m.name, m.params.len())
                    })
                    .count();
                return non_obj_count == 1;
            }
            return false;
        }

        // 2. Classpath `.class` interface
        if let Some(cp) = self.cp {
            if let Some(lib) = cp.class(fqn) {
                if lib.kind != ClassKind::Interface {
                    return false;
                }
                let abstract_count = lib
                    .members
                    .iter()
                    .filter(|m| {
                        m.kind == crate::classpath::CallableKind::Fun
                            && (m.flags & callable_flags::ABSTRACT) != 0
                    })
                    .count();
                if abstract_count == 1 {
                    return true;
                }
                if abstract_count > 1 {
                    let non_obj_count = lib
                        .members
                        .iter()
                        .filter(|m| {
                            m.kind == crate::classpath::CallableKind::Fun
                                && (m.flags & callable_flags::ABSTRACT) != 0
                                && !is_object_method(&m.name, m.params.len())
                        })
                        .count();
                    return non_obj_count == 1;
                }
                return false;
            }
        }

        // 3. Built-in standard JDK & Android SAM interface table (for runs without classpath)
        is_known_functional_interface(fqn)
    }

    // -----------------------------------------------------------------------
    // Rule 3: KotlinPropertyAccess
    // -----------------------------------------------------------------------

    fn check_kotlin_property(&self, cls_idx: usize, setter_idx: usize, out: &mut ProjectSink) {
        let cls = &self.model.types[cls_idx];
        let setter = &cls.methods[setter_idx];
        let suffix = &setter.name[3..];
        let prop_name = us_locale_decapitalize(suffix);
        let getter_name_1 = format!("get{suffix}");
        let getter_name_2 = format!("is{suffix}");
        let bad_getter_name = format!("has{suffix}");

        let setter_param = &setter.params[0];
        let setter_ty = self.resolve_type(cls, &setter_param.ty, &setter.type_params);

        let mut source_getter: Option<(usize, usize)> = None;
        let mut bad_getter: Option<usize> = None;

        for (i, m) in cls.methods.iter().enumerate() {
            if !m.params.is_empty() {
                continue;
            }
            if m.name == getter_name_1 || m.name == getter_name_2 {
                source_getter = Some((cls_idx, i));
            } else if (m.name == bad_getter_name
                || m.name == prop_name
                || m.name.ends_with(suffix))
                && m.vis == Vis::Public
                && !m.is_constructor
            {
                if let Some(ref ret) = m.ret_ty {
                    let ret_resolved = self.resolve_type(cls, ret, &m.type_params);
                    if ret_resolved == setter_ty {
                        bad_getter = Some(i);
                    }
                }
            }
        }

        // If no getter declared directly in `cls`, search supertypes (source classes/interfaces).
        if source_getter.is_none() {
            let supers = self.collect_supertypes(cls_idx, true);
            'outer: for name in [&getter_name_1, &getter_name_2] {
                for sup_fqn in &supers {
                    if let Some(&sup_idx) = self.model.by_fqn.get(sup_fqn) {
                        let sup = &self.model.types[sup_idx];
                        if let Some(m_idx) = sup
                            .methods
                            .iter()
                            .position(|m| !m.is_constructor && m.params.is_empty() && m.name == *name)
                        {
                            source_getter = Some((sup_idx, m_idx));
                            break 'outer;
                        }
                    } else if let Some(cp) = self.cp {
                        if let Some(lib) = cp.class(sup_fqn) {
                            if lib.members.iter().any(|m| {
                                m.kind == crate::classpath::CallableKind::Fun
                                    && m.params.is_empty()
                                    && &*m.name == name.as_str()
                            }) {
                                // Compiled getter: lint skips getter checks and falls through to badGetter.
                                break 'outer;
                            }
                        }
                    }
                }
            }
        }

        if let Some((g_cls_idx, g_m_idx)) = source_getter {
            let g_cls = &self.model.types[g_cls_idx];
            let getter = &g_cls.methods[g_m_idx];
            let suppressed = crate::engine::fact_suppressed(&getter.suppressions, &KOTLIN_PROPERTY);

            if getter.vis != Vis::Public {
                if !suppressed {
                    out.report_at(
                        &KOTLIN_PROPERTY,
                        g_cls.file,
                        getter.name_line,
                        getter.name_col,
                        format!(
                            "This getter should be public such that `{prop_name}` can be accessed as a property from Kotlin; see https://android.github.io/kotlin-guides/interop.html#property-prefixes"
                        ),
                    );
                }
                return;
            }

            if getter.is_static {
                if !suppressed {
                    let (line, col) = getter
                        .static_kw_loc
                        .unwrap_or((getter.name_line, getter.name_col));
                    out.report_at(
                        &KOTLIN_PROPERTY,
                        g_cls.file,
                        line,
                        col,
                        format!(
                            "This getter should not be static such that `{prop_name}` can be accessed as a property from Kotlin; see https://android.github.io/kotlin-guides/interop.html#property-prefixes"
                        ),
                    );
                }
                return;
            }

            let Some(ref g_ret_expr) = getter.ret_ty else {
                return;
            };
            let getter_ty = self.resolve_type(g_cls, g_ret_expr, &getter.type_params);

            if setter_ty != getter_ty
                && !self.has_setter(cls_idx, &getter_ty, &setter.name)
                && !self.is_type_variable_ref(cls, setter, &setter_param.ty)
            {
                if !suppressed {
                    out.report_at(
                        &KOTLIN_PROPERTY,
                        g_cls.file,
                        getter.name_line,
                        getter.name_col,
                        format!(
                            "The getter return type (`{}`) and setter parameter type (`{}`) getter and setter methods for property `{prop_name}` should have exactly the same type to allow be accessed as a property from Kotlin; see https://android.github.io/kotlin-guides/interop.html#property-prefixes",
                            g_ret_expr.presentable(),
                            setter_param.ty.presentable()
                        ),
                    );
                }
                return;
            }

            // Check covariant return type against non-interface superclass getters.
            for sup_fqn in self.collect_supertypes(g_cls_idx, false) {
                if let Some(&sup_idx) = self.model.by_fqn.get(&sup_fqn) {
                    let sup = &self.model.types[sup_idx];
                    if matches!(sup.kind, TypeKind::Interface | TypeKind::Annotation) {
                        continue;
                    }
                    for sm in &sup.methods {
                        if !sm.is_constructor
                            && !sm.is_static
                            && sm.vis != Vis::Private
                            && sm.params.is_empty()
                            && sm.name == getter.name
                        {
                            let Some(ref sm_ret_expr) = sm.ret_ty else {
                                return;
                            };
                            let sm_ty = self.resolve_type(sup, sm_ret_expr, &sm.type_params);
                            if sm_ty != getter_ty {
                                if !suppressed {
                                    out.report_at(
                                        &KOTLIN_PROPERTY,
                                        g_cls.file,
                                        getter.name_line,
                                        getter.name_col,
                                        format!(
                                            "The getter return type (`{}`) is not the same as the super return type (`{}`); they should have exactly the same type to allow `{prop_name}` be accessed as a property from Kotlin; see https://android.github.io/kotlin-guides/interop.html#property-prefixes",
                                            g_ret_expr.presentable(),
                                            sm_ret_expr.presentable()
                                        ),
                                    );
                                }
                                return;
                            }
                        }
                    }
                }
            }
            return;
        }

        // No source getter (either none or compiled): check badGetter.
        if let Some(bg_idx) = bad_getter {
            let bg = &cls.methods[bg_idx];
            if self.is_inherited(cls_idx, bg) {
                return;
            }
            let stripped = bg.name.strip_prefix("is").unwrap_or(&bg.name);
            let stripped = stripped.strip_prefix("get").unwrap_or(stripped);
            let stripped = stripped.strip_prefix("has").unwrap_or(stripped);
            let bad_setter = format!("set{stripped}");

            if setter.name == bad_setter || !cls.methods.iter().any(|m| m.name == bad_setter) {
                if bg.name.starts_with("is")
                    && setter.name.starts_with("setIs")
                    && bg.name.get(2..).and_then(|s| s.chars().next()).is_some_and(char::is_uppercase)
                {
                    if crate::engine::fact_suppressed(&setter.suppressions, &KOTLIN_PROPERTY) {
                        return;
                    }
                    let rest = &bg.name[2..];
                    let new_prop = us_locale_decapitalize(rest);
                    let cap_prop = us_locale_capitalize(&new_prop);
                    out.report_at(
                        &KOTLIN_PROPERTY,
                        cls.file,
                        setter.name_line,
                        setter.name_col,
                        format!(
                            "This method should be called `set{cap_prop}` such that (along with the `{}` getter) Kotlin code can access it as a property (`{new_prop}`); see https://android.github.io/kotlin-guides/interop.html#property-prefixes",
                            bg.name
                        ),
                    );
                } else {
                    if crate::engine::fact_suppressed(&bg.suppressions, &KOTLIN_PROPERTY) {
                        return;
                    }
                    out.report_at(
                        &KOTLIN_PROPERTY,
                        cls.file,
                        bg.name_line,
                        bg.name_col,
                        format!(
                            "This method should be called `get{suffix}` such that `{prop_name}` can be accessed as a property from Kotlin; see https://android.github.io/kotlin-guides/interop.html#property-prefixes"
                        ),
                    );
                }
            }
        }
    }

    fn has_setter(&self, cls_idx: usize, getter_ty: &ResolvedType, setter_name: &str) -> bool {
        let cls = &self.model.types[cls_idx];
        if cls.methods.iter().any(|m| {
            !m.is_constructor
                && m.name == setter_name
                && m.params.len() == 1
                && self.resolve_type(cls, &m.params[0].ty, &m.type_params) == *getter_ty
        }) {
            return true;
        }
        for sup_fqn in self.collect_supertypes(cls_idx, true) {
            if let Some(&sup_idx) = self.model.by_fqn.get(&sup_fqn) {
                let sup = &self.model.types[sup_idx];
                if sup.methods.iter().any(|m| {
                    !m.is_constructor
                        && m.name == setter_name
                        && m.params.len() == 1
                        && self.resolve_type(sup, &m.params[0].ty, &m.type_params) == *getter_ty
                }) {
                    return true;
                }
            }
        }
        false
    }
}

fn is_likely_setter(method: &MethodDecl) -> bool {
    !method.is_constructor
        && method.vis == Vis::Public
        && !method.is_static
        && method.params.len() == 1
        && method.name.starts_with("set")
        && method.name.len() > 3
        && method.name[3..]
            .chars()
            .next()
            .is_some_and(char::is_uppercase)
}

fn is_object_method(name: &str, arity: usize) -> bool {
    matches!(
        (name, arity),
        ("equals", 1) | ("hashCode", 0) | ("toString", 0) | ("clone", 0) | ("finalize", 0)
    )
}

/// Exact match of `com.android.tools.lint.detector.api.Lint.isKotlinHardKeyword`.
fn is_kotlin_hard_keyword(name: &str) -> bool {
    matches!(
        name,
        "as" | "break"
            | "class"
            | "continue"
            | "do"
            | "else"
            | "false"
            | "for"
            | "fun"
            | "if"
            | "in"
            | "interface"
            | "is"
            | "null"
            | "object"
            | "package"
            | "return"
            | "super"
            | "this"
            | "throw"
            | "true"
            | "try"
            | "typealias"
            | "typeof"
            | "val"
            | "var"
            | "when"
            | "while"
    )
}

fn us_locale_decapitalize(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(s.len());
    out.push(first.to_ascii_lowercase());
    out.push_str(chars.as_str());
    out
}

fn us_locale_capitalize(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(s.len());
    out.push(first.to_ascii_uppercase());
    out.push_str(chars.as_str());
    out
}

fn is_java_lang_type(name: &str) -> bool {
    let first = name.split('.').next().unwrap_or(name);
    matches!(
        first,
        "Object"
            | "String"
            | "CharSequence"
            | "Number"
            | "Boolean"
            | "Byte"
            | "Short"
            | "Integer"
            | "Long"
            | "Character"
            | "Float"
            | "Double"
            | "Void"
            | "Class"
            | "Throwable"
            | "Exception"
            | "RuntimeException"
            | "Error"
            | "Enum"
            | "Comparable"
            | "Runnable"
            | "Iterable"
            | "AutoCloseable"
            | "Cloneable"
            | "Thread"
            | "StringBuilder"
            | "StringBuffer"
            | "Deprecated"
            | "Override"
            | "SuppressWarnings"
            | "FunctionalInterface"
            | "SafeVarargs"
    )
}

/// Standard JDK and Android single-abstract-method interfaces used as fallback when no
/// library classpath is provided. Includes `java.util.concurrent.Executor` because lint treats
/// `Executor` as a functional interface (it exempts it only when non-last, not when last).
fn is_known_functional_interface(fqn: &str) -> bool {
    if let Some(rest) = fqn.strip_prefix("java.util.function.") {
        return matches!(
            rest,
            "BiConsumer"
                | "BiFunction"
                | "BinaryOperator"
                | "BiPredicate"
                | "BooleanSupplier"
                | "Consumer"
                | "DoubleBinaryOperator"
                | "DoubleConsumer"
                | "DoubleFunction"
                | "DoublePredicate"
                | "DoubleSupplier"
                | "DoubleToIntFunction"
                | "DoubleToLongFunction"
                | "DoubleUnaryOperator"
                | "Function"
                | "IntBinaryOperator"
                | "IntConsumer"
                | "IntFunction"
                | "IntPredicate"
                | "IntSupplier"
                | "IntToDoubleFunction"
                | "IntToLongFunction"
                | "IntUnaryOperator"
                | "LongBinaryOperator"
                | "LongConsumer"
                | "LongFunction"
                | "LongPredicate"
                | "LongSupplier"
                | "LongToDoubleFunction"
                | "LongToIntFunction"
                | "LongUnaryOperator"
                | "ObjDoubleConsumer"
                | "ObjIntConsumer"
                | "ObjLongConsumer"
                | "Predicate"
                | "Supplier"
                | "ToDoubleBiFunction"
                | "ToDoubleFunction"
                | "ToIntBiFunction"
                | "ToIntFunction"
                | "ToLongBiFunction"
                | "ToLongFunction"
                | "UnaryOperator"
        );
    }
    matches!(
        fqn,
        "java.lang.Runnable"
            | "java.lang.Comparable"
            | "java.lang.AutoCloseable"
            | "java.lang.Iterable"
            | "java.lang.Thread.UncaughtExceptionHandler"
            | "java.io.Closeable"
            | "java.io.FileFilter"
            | "java.io.FilenameFilter"
            | "java.io.Flushable"
            | "java.util.Comparator"
            | "java.util.Observer"
            | "java.util.concurrent.Callable"
            | "java.util.concurrent.Executor"
            | "java.util.concurrent.ThreadFactory"
            | "android.view.View.OnClickListener"
            | "android.view.View.OnLongClickListener"
            | "android.view.View.OnFocusChangeListener"
            | "android.view.View.OnKeyListener"
            | "android.view.View.OnTouchListener"
            | "android.view.View.OnHoverListener"
            | "android.view.View.OnDragListener"
            | "android.view.View.OnLayoutChangeListener"
            | "android.view.View.OnScrollChangeListener"
            | "android.view.View.OnApplyWindowInsetsListener"
            | "android.view.View.OnContextClickListener"
            | "android.view.View.OnCreateContextMenuListener"
            | "android.view.View.OnGenericMotionListener"
            | "android.view.View.OnSystemUiVisibilityChangeListener"
            | "android.view.ViewTreeObserver.OnGlobalLayoutListener"
            | "android.view.ViewTreeObserver.OnPreDrawListener"
            | "android.view.ViewTreeObserver.OnDrawListener"
            | "android.view.ViewTreeObserver.OnScrollChangedListener"
            | "android.view.MenuItem.OnMenuItemClickListener"
            | "android.widget.CompoundButton.OnCheckedChangeListener"
            | "android.widget.AdapterView.OnItemClickListener"
            | "android.widget.AdapterView.OnItemLongClickListener"
            | "android.widget.TextView.OnEditorActionListener"
            | "android.widget.PopupMenu.OnMenuItemClickListener"
            | "android.widget.PopupMenu.OnDismissListener"
            | "android.content.DialogInterface.OnClickListener"
            | "android.content.DialogInterface.OnCancelListener"
            | "android.content.DialogInterface.OnDismissListener"
            | "android.content.DialogInterface.OnShowListener"
            | "android.content.SharedPreferences.OnSharedPreferenceChangeListener"
            | "android.os.Handler.Callback"
            | "android.os.CancellationSignal.OnCancelListener"
            | "android.animation.ValueAnimator.AnimatorUpdateListener"
            | "android.media.MediaPlayer.OnCompletionListener"
            | "android.media.MediaPlayer.OnErrorListener"
            | "android.media.MediaPlayer.OnPreparedListener"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_are_opt_in() {
        for meta in ISSUES {
            assert!(!meta.default_active, "{} should be opt-in", meta.id);
            assert_eq!(meta.set, "Interoperability:Kotlin Interoperability");
            assert_eq!(meta.severity, Severity::Warning);
        }
    }

    #[test]
    fn decapitalize_matches_lint() {
        assert_eq!(us_locale_decapitalize("Foo"), "foo");
        assert_eq!(us_locale_decapitalize("URL"), "uRL");
        assert_eq!(us_locale_decapitalize("A"), "a");
        assert_eq!(us_locale_decapitalize(""), "");
        assert_eq!(us_locale_capitalize("visible"), "Visible");
    }
}
