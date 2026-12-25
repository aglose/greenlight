//! PSI members. **Frozen interface (E0); owner: P-psi.** Rows are added one verified member at
//! a time.
//!
//! Two kinds of row:
//! - `PsiMember`: a property or a method without arguments (`text`, `parent`,
//!   `calleeExpression`, `valueArguments`, `isLocal`, `startOffset`): a pure function of the
//!   element. These are what `greenlight dump --psi-members` prints (`dump.rs`) and what
//!   `tests/rulesrc/members/*.members` (written by `tools/rulesrc/members-dump.sh` from the real
//!   compiler) proves, row by row; a row whose dump differs from real PSI on any corpus file is
//!   removed (or left `verified: false`), not patched;
//! - rows with arguments or lambdas (`hasModifier(token)`, `getStrictParentOfType<T>()`,
//!   `collectDescendantsOfType<T> { }`, `isAncestor(e, strict)`, `PsiTreeUtil.*`): `allow::Row`s
//!   registered directly in `register`, each proven by a conformance probe
//!   (`tools/rulesrc/probe`).
//!
//! Members that reach comments or KDoc (`nextSibling` onto a comment, `docComment`,
//! `allChildren` of a declaration with KDoc...) are registered `RowStatus::Refused(
//! RefusalKind::CommentNavigation)` where they cannot be proven safe: the refusal names them.

use super::query::{cls, Q};
use super::{ElementType, FileCx, PsiId};
use std::collections::BTreeMap;
use crate::rulesrc::allow::{Args, Arity, Evidence, Gens, Host, MemberKind, Owner, Row, RowStatus, Source, Table};
use crate::rulesrc::ir::ClassRef;
use crate::rulesrc::spec::{ApiGen, Stop};
use crate::rulesrc::value::{KStr, Unwind, Value};

/// The value of a zero-argument member, independent of the evaluator (so the dump prints it and
/// the evaluator converts it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemberValue {
    Null,
    Bool(bool),
    Int(i32),
    /// Text of the file, by byte range.
    Slice(u32, u32),
    Str(String),
    Node(PsiId),
    Nodes(Vec<PsiId>),
    /// A `List<String>`.
    Strs(Vec<String>),
    ElementType(ElementType),
    /// `FqName` / `Name` values print as their string; at run time they are host values
    /// (`HostClass::FqName` / `Name`, P-psi).
    FqName(String),
    Name(String),
    /// A `TextRange`, UTF-16.
    Range(u32, u32),
    /// An `ImportPath` (P-psi; additive): prints as its `toString()`.
    ImportPath { fq: String, all_under: bool, alias: Option<String> },
}

/// A zero-argument member of a PSI class.
#[derive(Clone, Copy)]
pub struct PsiMember {
    /// The PSI class (simple name) it is declared on; subclasses inherit it.
    pub owner: &'static str,
    pub name: &'static str,
    pub kind: MemberKind,
    pub gens: Gens,
    /// `true` once its dump lines equal real PSI's on the member corpus.
    pub verified: bool,
    /// Printed by the dump (only cheap, total members: no `parents`).
    pub dump: bool,
    pub get: fn(&FileCx<'_>, PsiId) -> MemberValue,
    /// The package an extension is imported from, when not `psiUtil`.
    pub import: Option<&'static str>,
}

// --- The getters ----------------------------------------------------------------------------

type V = MemberValue;

fn q<'a>(cx: &FileCx<'a>) -> Q<'a> {
    Q::new(cx)
}

fn node(o: Option<PsiId>) -> V {
    o.map_or(V::Null, V::Node)
}

fn nodes(v: Vec<PsiId>) -> V {
    V::Nodes(v)
}

fn opt_str(o: Option<String>) -> V {
    o.map_or(V::Null, V::Str)
}

fn opt_fq(o: Option<String>) -> V {
    o.map_or(V::Null, V::FqName)
}

// PsiElement
fn g_text(cx: &FileCx<'_>, n: PsiId) -> V {
    let (s, e) = cx.view.byte_range(n);
    V::Slice(s, e)
}
fn g_parent(cx: &FileCx<'_>, n: PsiId) -> V {
    node(cx.view.parent(n))
}
fn g_children(cx: &FileCx<'_>, n: PsiId) -> V {
    // `PsiFileImpl.getChildren` is every child; `ASTDelegatePsiElement`'s the composites.
    if n == cx.view.root() {
        nodes(cx.view.all_children(n))
    } else {
        nodes(cx.view.children(n))
    }
}
fn g_containing_file(cx: &FileCx<'_>, _n: PsiId) -> V {
    V::Node(cx.view.root())
}
fn g_start_offset(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Int(cx.view.text_range(n).0 as i32)
}
fn g_end_offset(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Int(cx.view.text_range(n).1 as i32)
}
fn g_text_range(cx: &FileCx<'_>, n: PsiId) -> V {
    let (s, e) = cx.view.text_range(n);
    V::Range(s, e)
}
fn g_text_length(cx: &FileCx<'_>, n: PsiId) -> V {
    let (s, e) = cx.view.text_range(n);
    V::Int((e - s) as i32)
}
fn g_first_child(cx: &FileCx<'_>, n: PsiId) -> V {
    node(cx.view.first_child(n))
}
fn g_last_child(cx: &FileCx<'_>, n: PsiId) -> V {
    node(cx.view.last_child(n))
}
fn g_parents(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).parents(n))
}
fn g_parents_with_self(cx: &FileCx<'_>, n: PsiId) -> V {
    let mut v = vec![n];
    v.extend(q(cx).parents(n));
    nodes(v)
}

// KtFile
/// `KtFile.name`: the base name in 2.x; in 1.23 the absolute path detekt compiled the file from
/// (`KtPsiFactory.createPhysicalFile(path.toAbsolutePath().normalize())`; probe `ProbeStateful`,
/// `tools/rulesrc/PROBE-FINDINGS.md` 5).
fn g_file_name(cx: &FileCx<'_>, _n: PsiId) -> V {
    match cx.view.gen {
        Some(ApiGen::V1) => V::Str(absolute(cx)),
        _ => V::Str(q(cx).file_name()),
    }
}

/// `file.name` of the member dump: the base name (`MembersDump.kt` names its files so).
fn g_dump_file_name(cx: &FileCx<'_>, _n: PsiId) -> V {
    V::Str(q(cx).file_name())
}

/// `KtCommonFile.virtualFilePath`: the absolute path in 2.x; in 1.23 the light virtual file's
/// path, `/` and the absolute path (`//Users/…/A.kt`), as real detekt printed them
/// (`tools/rulesrc/PROBE-FINDINGS.md` 5).
fn g_virtual_file_path(cx: &FileCx<'_>, _n: PsiId) -> V {
    match cx.view.gen {
        Some(ApiGen::V1) => V::Str(format!("/{}", absolute(cx))),
        _ => V::Str(absolute(cx)),
    }
}

/// The file's absolute path: the project root greenlight was given joined with the file's path.
/// detekt's is the input path made absolute without resolving symbolic links, so the two differ
/// when the root was reached through a link (`docs/KNOWN-GAPS.md`). A virtual file's path
/// always separates with `/`, on Windows too (`C:/work/A.kt`).
pub(super) fn absolute(cx: &FileCx<'_>) -> String {
    let root = cx.f.root.trim_end_matches(['/', '\\']);
    let path = if root.is_empty() { cx.f.path.to_string() } else { format!("{root}/{}", cx.f.path) };
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path
    }
}
fn g_package_fq_name(cx: &FileCx<'_>, _n: PsiId) -> V {
    let q = q(cx);
    V::FqName(q.package_directive().map(|d| q.package_fq(d)).unwrap_or_default())
}
fn g_package_directive(cx: &FileCx<'_>, _n: PsiId) -> V {
    node(q(cx).package_directive())
}
fn g_import_list(cx: &FileCx<'_>, _n: PsiId) -> V {
    node(q(cx).import_list())
}
fn g_import_directives(cx: &FileCx<'_>, _n: PsiId) -> V {
    nodes(q(cx).import_directives())
}

// KtPackageDirective
fn g_package_fq(cx: &FileCx<'_>, n: PsiId) -> V {
    V::FqName(q(cx).package_fq(n))
}
fn g_qualified_name(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Str(q(cx).package_fq(n))
}

// KtImportDirective
fn g_import_path(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    match q.imported_fq(n) {
        Some(fq) => V::ImportPath { fq, all_under: q.is_all_under(n), alias: q.alias_name(n) },
        None => V::Null,
    }
}
fn g_imported_fq_name(cx: &FileCx<'_>, n: PsiId) -> V {
    opt_fq(q(cx).imported_fq(n))
}
fn g_imported_reference(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).imported_reference(n))
}
fn g_alias_name(cx: &FileCx<'_>, n: PsiId) -> V {
    opt_str(q(cx).alias_name(n))
}
fn g_is_all_under(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).is_all_under(n))
}

// Declarations
fn g_declarations(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).declarations(n))
}
fn g_annotation_entries(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).annotation_entries(n))
}
fn g_modifier_list(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).modifier_list(n))
}
fn g_is_private(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_modifier(n, "private"))
}
fn g_is_protected(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_modifier(n, "protected"))
}
fn g_is_internal(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_modifier(n, "internal"))
}
fn g_is_abstract_modifier(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_modifier(n, "abstract"))
}
/// psiUtil's `isPublic`: `false` for a local declaration (`KtPsiUtil.isLocal`: in a function,
/// an initialiser or a lambda, members of local classes and object literals included), else no
/// visibility modifier or `public`. `isPrivate()`, `isProtected()`, `visibilityModifierType()`
/// read the modifier alone, local or not.
fn g_is_public(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    if q.is(n, "KtDeclaration") && is_local(q, n) {
        return V::Bool(false);
    }
    V::Bool(matches!(q.visibility_modifier_type(n), None | Some("public")))
}
fn g_visibility_modifier_type(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    let Some(l) = q.modifier_list(n) else { return V::Null };
    match q.kids(l).into_iter().find(|&k| matches!(q.ty(k), "public" | "private" | "protected" | "internal")) {
        Some(k) => V::ElementType(cx.view.element_type(k)),
        None => V::Null,
    }
}
fn g_visibility_modifier_type_or_default(cx: &FileCx<'_>, n: PsiId) -> V {
    match g_visibility_modifier_type(cx, n) {
        V::Null => V::ElementType(super::tokens::kt("PUBLIC_KEYWORD")),
        v => v,
    }
}
fn g_val_or_var_keyword(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.child_ty(n, "val").or_else(|| q.child_ty(n, "var")))
}
fn g_subject_variable(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "PROPERTY"))
}
fn g_accessor_property(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.parent(n).filter(|&p| q.is(p, "KtProperty")))
}
fn g_visibility_modifier(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    let Some(l) = q.modifier_list(n) else { return V::Null };
    node(q.kids(l).into_iter().find(|&k| matches!(q.ty(k), "public" | "private" | "protected" | "internal")))
}
fn g_containing_non_local_declaration(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.parents(n).into_iter().find(|&p| q.is(p, "KtDeclaration") && !is_local(q, p)))
}
fn g_containing_class_or_object(cx: &FileCx<'_>, n: PsiId) -> V {
    node(containing_class_or_object(q(cx), n))
}
pub(super) fn containing_class_or_object(q: Q<'_>, n: PsiId) -> Option<PsiId> {
    let p = q.parent(n)?;
    if q.ty(p) == "CLASS_BODY" {
        return q.parent(p).filter(|&c| q.is(c, "KtClassOrObject"));
    }
    if q.is(n, "KtParameter") || q.is(n, "KtPrimaryConstructor") {
        // A constructor's (or its parameter's) class.
        let ctor = if q.is(n, "KtPrimaryConstructor") { Some(n) } else { q.parent(p).filter(|&c| q.ty(c) == "PRIMARY_CONSTRUCTOR") };
        return ctor.and_then(|c| q.parent(c)).filter(|&c| q.is(c, "KtClassOrObject"));
    }
    None
}
fn g_name(cx: &FileCx<'_>, n: PsiId) -> V {
    opt_str(decl_name(q(cx), n))
}
fn g_name_as_safe_name(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Name(decl_name(q(cx), n).unwrap_or_else(|| "<no name provided>".to_string()))
}
/// `getName()`: the identifier unquoted; a function literal's is `<anonymous>`, a script's its
/// file's (`NameUtils.getScriptNameForFile`).
fn decl_name(q: Q<'_>, n: PsiId) -> Option<String> {
    match q.ty(n) {
        "FUNCTION_LITERAL" => Some("<anonymous>".to_string()),
        "SCRIPT" => Some(script_name(&q.file_name())),
        // A constructor's is its class's.
        "PRIMARY_CONSTRUCTOR" | "SECONDARY_CONSTRUCTOR" => {
            let c = q.parent(n)?;
            let c = if q.ty(c) == "CLASS_BODY" { q.parent(c)? } else { c };
            decl_name(q, c)
        }
        // An unnamed companion object of a class body is `Companion`; one at the top level or in a
        // block has no name (the real compiler's `getName()`, checked on both).
        "OBJECT_DECLARATION" if q.name(n).is_none() && q.has_modifier(n, "companion") && q.parent(n).is_some_and(|p| q.ty(p) == "CLASS_BODY") => Some("Companion".to_string()),
        _ => q.name(n),
    }
}
/// `NameUtils.getScriptNameForFile`: the file's name without its extension, its first character
/// upper-cased (the whole mapping: `ß` is `SS`), every character that is not a letter, an ASCII
/// digit or `_` an `_`, and a leading digit gets an `_` before it (`1st.kts` is `_1st`). Checked
/// against the real compiler on ASCII punctuation, digits and several scripts' letters.
fn script_name(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    let keep = |c: char| c.is_ascii_alphanumeric() || c == '_' || (!c.is_ascii() && c.is_alphabetic() && !c.is_numeric());
    let mut out = String::new();
    for (i, c) in stem.chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase().map(|u| if keep(u) { u } else { '_' }));
        } else {
            out.push(if keep(c) { c } else { '_' });
        }
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}
fn g_name_identifier(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).name_identifier(n))
}
fn g_fq_name(cx: &FileCx<'_>, n: PsiId) -> V {
    opt_fq(fq_name(q(cx), n))
}
/// `KtNamedDeclarationUtil.getFQName`: the parent's name (a class's, or the file's package) and
/// the declaration's; `null` for a local declaration.
fn fq_name(q: Q<'_>, n: PsiId) -> Option<String> {
    if q.ty(n) == "FUNCTION_LITERAL" {
        return None;
    }
    if q.ty(n) == "SECONDARY_CONSTRUCTOR" {
        return None;
    }
    let name = decl_name(q, n)?;
    let p = q.parent(n)?;
    let parent = if q.ty(n) == "VALUE_PARAMETER" {
        // A constructor's `val`/`var` parameter is a property of the class.
        let ctor = q.parent(p).filter(|&c| q.ty(c) == "PRIMARY_CONSTRUCTOR")?;
        if !(q.has_child_ty(n, "val") || q.has_child_ty(n, "var")) {
            return None;
        }
        fq_name(q, q.parent(ctor)?)?
    } else if q.ty(p) == "CLASS_BODY" {
        let c = q.parent(p)?;
        fq_name(q, c)?
    } else if q.ty(p) == "BLOCK" && q.parent(p).is_some_and(|s| q.ty(s) == "SCRIPT") {
        // A script's declaration is a member of the script class.
        fq_name(q, q.parent(p)?)?
    } else if p == q.v.root() {
        q.package_directive().map(|d| q.package_fq(d)).unwrap_or_default()
    } else {
        return None;
    };
    Some(if parent.is_empty() { name } else { format!("{parent}.{name}") })
}

// KtClassOrObject / KtClass / KtObjectDeclaration
fn g_body(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).body(n))
}
fn g_primary_constructor(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "PRIMARY_CONSTRUCTOR"))
}
fn g_primary_constructor_parameter_list(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.child_ty(n, "PRIMARY_CONSTRUCTOR").and_then(|c| q.child_ty(c, "VALUE_PARAMETER_LIST")))
}
fn g_is_loop_parameter(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    V::Bool(q.parent(n).is_some_and(|p| q.ty(p) == "FOR"))
}
fn g_secondary_constructors(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    nodes(q.body(n).map(|b| q.kids_is(b, "KtSecondaryConstructor")).unwrap_or_default())
}
fn g_super_type_list_entries(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    let list = if q.ty(n) == "ENUM_ENTRY" { q.child_ty(n, "INITIALIZER_LIST") } else { q.child_ty(n, "SUPER_TYPE_LIST") };
    nodes(list.map(|l| q.kids_is(l, "KtSuperTypeListEntry")).unwrap_or_default())
}
fn g_class_is_local(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(is_local(q(cx), n))
}
/// `KtPsiUtil.isLocal(declaration)`: `getEnclosingElementForLocalDeclaration(declaration, true)`
/// is not null. Transcribed from the compiler (alpha.7's and 1.23.8's bytecode agree); every
/// declaration of the member corpus is checked against the real one (`KtPsiUtil.isLocal` lines).
pub(super) fn is_local(q: Q<'_>, n: PsiId) -> bool {
    enclosing_for_local(q, n)
}

fn enclosing_for_local(q: Q<'_>, n: PsiId) -> bool {
    let strict_parent_is = |x: PsiId, c: &str| {
        let mut p = q.parent(x);
        while let Some(y) = p {
            if q.is(y, c) {
                return Some(y);
            }
            p = q.parent(y);
        }
        None
    };
    let mut decl = n;
    if q.is(decl, "KtTypeParameter") {
        match strict_parent_is(decl, "KtNamedDeclaration") {
            Some(d) => decl = d,
            // `getParentOfType` null: the compiler would fail; a type parameter always has one.
            None => return false,
        }
    } else if q.is(decl, "KtParameter") {
        if strict_parent_is(decl, "KtFunctionType").is_some() {
            return true;
        }
        let parent = q.parent(decl);
        let grand = parent.and_then(|p| q.parent(p));
        let val_or_var = q.has_child_ty(decl, "val") || q.has_child_ty(decl, "var");
        if val_or_var && grand.is_some_and(|g| q.is(g, "KtPrimaryConstructor")) {
            // The constructor's class.
            return match grand.and_then(|g| containing_class_or_object(q, g)) {
                Some(c) => enclosing_for_local(q, c),
                None => false,
            };
        }
        if let (Some(p), Some(g)) = (parent, grand) {
            if !q.is(p, "KtForExpression") && q.is(g, "KtNamedFunction") {
                decl = g;
            }
        }
    }
    // `isNonLocalCallable`: a property or function that is not local by its own `isLocal`.
    let non_local_callable = if q.is(decl, "KtProperty") || q.is(decl, "KtNamedFunction") {
        let p = q.parent(decl);
        p.is_some_and(|p| p == q.v.root() || q.ty(p) == "CLASS_BODY" || (q.ty(p) == "BLOCK" && q.parent(p).is_some_and(|s| q.ty(s) == "SCRIPT")))
    } else {
        // Other functions: a literal is local, a constructor is not.
        q.is(decl, "KtConstructor")
    };
    let mut current = q.parent(decl);
    while let Some(c) = current {
        if c == q.v.root() {
            return false;
        }
        let parent = q.parent(c);
        if parent.is_some_and(|p| q.is(p, "KtScript")) {
            return false;
        }
        if q.is(c, "KtAnonymousInitializer") {
            return true;
        }
        if q.is(c, "KtProperty") || q.is(c, "KtFunction") {
            match parent {
                Some(p) if p == q.v.root() => return true,
                Some(p) if q.ty(p) == "CLASS_BODY" && !member_of_object_literal(q, c) => return true,
                Some(p) if q.is(p, "KtBlockExpression") && q.parent(p).is_some_and(|s| q.is(s, "KtScript")) => return true,
                _ => {}
            }
        }
        if q.is(c, "KtParameter") {
            return true;
        }
        if q.is(c, "KtValueArgument") && !non_local_callable {
            return true;
        }
        if q.is(c, "KtBlockExpression") && (!non_local_callable || !q.parent(c).is_some_and(|p| q.is(p, "KtFunctionLiteral"))) {
            return true;
        }
        if q.is(c, "KtDelegatedSuperTypeEntry") || q.is(c, "KtSuperTypeCallEntry") {
            if let Some(cls) = q.parent(c).and_then(|l| q.parent(l)) {
                if q.is(cls, "KtClassOrObject") && !q.parent(cls).is_some_and(|p| q.is(p, "KtObjectLiteralExpression")) {
                    return true;
                }
            }
        }
        current = parent;
    }
    false
}

/// `KtPsiUtil.isMemberOfObjectExpression`: in the body of an object literal.
fn member_of_object_literal(q: Q<'_>, n: PsiId) -> bool {
    let Some(body) = q.parent(n).filter(|&b| q.ty(b) == "CLASS_BODY") else { return false };
    let Some(obj) = q.parent(body).filter(|&o| q.is(o, "KtObjectDeclaration")) else { return false };
    q.parent(obj).is_some_and(|l| q.is(l, "KtObjectLiteralExpression"))
}
fn g_class_is_top_level(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(cx.view.parent(n) == Some(cx.view.root()))
}
fn g_is_interface(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_child_ty(n, "interface"))
}
fn modifier(n: PsiId, cx: &FileCx<'_>, m: &str) -> V {
    V::Bool(q(cx).has_modifier(n, m))
}
fn g_is_enum(cx: &FileCx<'_>, n: PsiId) -> V {
    modifier(n, cx, "enum")
}
fn g_is_data(cx: &FileCx<'_>, n: PsiId) -> V {
    modifier(n, cx, "data")
}
fn g_is_sealed(cx: &FileCx<'_>, n: PsiId) -> V {
    modifier(n, cx, "sealed")
}
fn g_is_annotation(cx: &FileCx<'_>, n: PsiId) -> V {
    modifier(n, cx, "annotation")
}
fn g_is_inner(cx: &FileCx<'_>, n: PsiId) -> V {
    modifier(n, cx, "inner")
}
fn g_is_value(cx: &FileCx<'_>, n: PsiId) -> V {
    modifier(n, cx, "value")
}
fn g_is_companion(cx: &FileCx<'_>, n: PsiId) -> V {
    modifier(n, cx, "companion")
}
fn g_class_is_abstract(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    V::Bool(q.has_modifier(n, "abstract") || q.has_child_ty(n, "interface"))
}
fn g_is_object_literal(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(cx.view.parent(n).is_some_and(|p| q(cx).ty(p) == "OBJECT_LITERAL"))
}

// KtCallableDeclaration
fn g_value_parameters(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).value_parameters(n))
}
fn g_value_parameter_list(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).value_parameter_list(n))
}
fn g_type_reference(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).type_reference(n))
}
fn g_receiver_type_reference(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).receiver_type_reference(n))
}
fn g_is_extension(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).receiver_type_reference(n).is_some())
}

// KtDeclarationWithBody
fn g_body_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).body_expression(n))
}
fn g_has_body(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).body_expression(n).is_some())
}
fn g_has_block_body(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    V::Bool(match q.ty(n) {
        "FUNCTION_LITERAL" => false,
        // `KtConstructor.hasBlockBody`: a body (a primary constructor has none).
        "PRIMARY_CONSTRUCTOR" | "SECONDARY_CONSTRUCTOR" => q.body_expression(n).is_some(),
        _ => !q.has_child_ty(n, "EQ"),
    })
}
fn g_body_block_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.body_expression(n).filter(|&b| q.ty(b) == "BLOCK"))
}

// KtNamedFunction / KtProperty
/// `KtNamedFunction.isLocal` / `KtProperty.isLocal`: neither top level (in the file or a
/// script) nor a member (in a class body).
fn g_member_is_local(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    let Some(p) = q.parent(n) else { return V::Bool(false) };
    let top = p == q.v.root() || q.ty(p) == "CLASS_BODY" || (q.ty(p) == "BLOCK" && q.parent(p).is_some_and(|s| q.ty(s) == "SCRIPT"));
    V::Bool(!top)
}
fn g_member_is_top_level(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(cx.view.parent(n) == Some(cx.view.root()))
}
/// `KtProperty.isMember`: declared in a class body or at a script's top level.
fn g_is_member(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    V::Bool(q.parent(n).is_some_and(|p| q.ty(p) == "CLASS_BODY" || (q.ty(p) == "BLOCK" && q.parent(p).is_some_and(|s| q.ty(s) == "SCRIPT"))))
}
/// `KtFile.isScript()`: the file holds a script.
fn g_is_script(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_child_ty(n, "SCRIPT"))
}
/// `KtValueArgument.asElement()`: the argument itself.
fn g_as_element(_cx: &FileCx<'_>, n: PsiId) -> V {
    V::Node(n)
}
fn g_is_var(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_child_ty(n, "var"))
}
fn g_initializer(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).after(n, "EQ", "KtExpression"))
}
fn g_has_initializer(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).after(n, "EQ", "KtExpression").is_some())
}
fn g_delegate(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "PROPERTY_DELEGATE"))
}
fn g_has_delegate(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_child_ty(n, "PROPERTY_DELEGATE"))
}
fn g_delegate_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.child_ty(n, "PROPERTY_DELEGATE").and_then(|d| q.child_is(d, "KtExpression")))
}
fn accessor(q: Q<'_>, n: PsiId, kw: &str) -> Option<PsiId> {
    q.kids_is(n, "KtPropertyAccessor").into_iter().find(|&a| q.has_child_ty(a, kw))
}
fn g_getter(cx: &FileCx<'_>, n: PsiId) -> V {
    node(accessor(q(cx), n, "get"))
}
fn g_setter(cx: &FileCx<'_>, n: PsiId) -> V {
    node(accessor(q(cx), n, "set"))
}
fn g_is_getter(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_child_ty(n, "get"))
}
fn g_is_setter(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_child_ty(n, "set"))
}
fn g_accessor_parameter(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).value_parameters(n).first().copied())
}
fn g_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_is(n, "KtExpression"))
}

// KtParameter
fn g_default_value(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).after(n, "EQ", "KtExpression"))
}
fn g_has_default_value(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).after(n, "EQ", "KtExpression").is_some())
}
fn g_has_val_or_var(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    V::Bool(q.has_child_ty(n, "val") || q.has_child_ty(n, "var"))
}
fn g_is_mutable(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_child_ty(n, "var"))
}

// Annotations and types
fn g_short_name(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    let name = q.type_reference(n).and_then(|t| q.child_ty(t, "USER_TYPE")).and_then(|u| q.child_ty(u, "REFERENCE_EXPRESSION")).map(|r| q.referenced_name(r));
    name.map_or(V::Null, V::Name)
}
fn g_type_element(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_is(n, "KtTypeElement"))
}
fn g_inner_type(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_is(n, "KtTypeElement"))
}
fn g_user_type_referenced_name(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    match q.child_ty(n, "REFERENCE_EXPRESSION").or_else(|| q.child_ty(n, "ENUM_ENTRY_SUPERCLASS_REFERENCE_EXPRESSION")) {
        Some(r) => V::Str(q.referenced_name(r)),
        None => V::Null,
    }
}
fn g_qualifier(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "USER_TYPE"))
}
fn g_type_arguments(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).type_arguments(n))
}
fn g_type_as_user_type(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.type_reference(n).and_then(|t| q.child_is(t, "KtTypeElement")).filter(|&u| q.ty(u) == "USER_TYPE"))
}
fn g_delegated_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).after(n, "by", "KtExpression"))
}

// Calls and arguments
fn g_callee_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).callee(n))
}
fn g_value_argument_list(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "VALUE_ARGUMENT_LIST"))
}
fn g_value_arguments(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).call_value_arguments(n))
}
fn g_value_arguments_in_parens(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    nodes(q.child_ty(n, "VALUE_ARGUMENT_LIST").map(|l| q.kids_is(l, "KtValueArgument")).unwrap_or_default())
}
fn g_argument_list_arguments(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).kids_is(n, "KtValueArgument"))
}
fn g_type_argument_list(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "TYPE_ARGUMENT_LIST"))
}
fn g_loop_body(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).container_expr(n, "BODY"))
}
fn g_import_alias(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "IMPORT_ALIAS"))
}
fn g_use_site_target(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "ANNOTATION_TARGET"))
}
fn g_fn_type_return(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).after(n, "ARROW", "KtTypeReference"))
}
fn g_fn_type_receiver(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.child_ty(n, "FUNCTION_TYPE_RECEIVER").and_then(|r| q.child_is(r, "KtTypeReference")))
}
fn g_identifier_name(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Str(decl_name(q(cx), n).unwrap_or_else(|| "<no name provided>".to_string()))
}
fn g_unescaped_value(cx: &FileCx<'_>, n: PsiId) -> V {
    let raw = q(cx).text(n);
    let out = match raw.as_str() {
        "\\t" => "\t".to_string(),
        "\\b" => "\x08".to_string(),
        "\\n" => "\n".to_string(),
        "\\r" => "\r".to_string(),
        "\\'" => "'".to_string(),
        "\\\"" => "\"".to_string(),
        "\\\\" => "\\".to_string(),
        "\\$" => "$".to_string(),
        s if s.starts_with("\\u") && s.len() == 6 => u32::from_str_radix(&s[2..], 16).ok().and_then(char::from_u32).map_or_else(|| s.to_string(), |c| c.to_string()),
        s => s.to_string(),
    };
    V::Str(out)
}
fn g_lambda_arguments(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).kids_is(n, "KtLambdaArgument"))
}
fn g_call_name_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.callee(n).filter(|&c| q.is(c, "KtSimpleNameExpression")))
}
fn g_argument_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_is(n, "KtExpression"))
}
/// `getArgumentName()`: the `KtValueArgumentName` child (`name = value`).
fn g_argument_name_element(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "VALUE_ARGUMENT_NAME"))
}
/// `getArgumentName()?.asName?.asString()`, as the dump prints it.
fn g_argument_name(cx: &FileCx<'_>, n: PsiId) -> V {
    match g_argument_name_element(cx, n) {
        V::Node(a) => g_as_name(cx, a),
        _ => V::Null,
    }
}
/// `KtValueArgumentName.asName`.
fn g_as_name(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    q.child_is(n, "KtSimpleNameExpression").map(|r| q.referenced_name(r)).map_or(V::Null, V::Name)
}
/// `KtValueArgumentName.referenceExpression`.
fn g_name_reference_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_is(n, "KtSimpleNameExpression"))
}
/// `getArgumentName()?.asName?.identifier` (the dump's `argumentName.identifier`).
fn g_argument_name_identifier(cx: &FileCx<'_>, n: PsiId) -> V {
    match g_argument_name(cx, n) {
        V::Name(s) => V::Str(s),
        _ => V::Null,
    }
}
fn g_is_named(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_child_ty(n, "VALUE_ARGUMENT_NAME"))
}
fn g_is_spread(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_child_ty(n, "MUL"))
}
fn g_lambda_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.child_is(n, "KtExpression").and_then(|e| q.deparenthesize(e)).filter(|&e| q.ty(e) == "LAMBDA_EXPRESSION"))
}
fn g_function_literal(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "FUNCTION_LITERAL"))
}

// Expressions
fn g_receiver_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).exprs(n).first().copied())
}
fn g_selector_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    let kids = q.kids(n);
    let Some(i) = kids.iter().position(|&k| matches!(q.ty(k), "DOT" | "SAFE_ACCESS")) else { return V::Null };
    node(kids[i + 1..].iter().copied().find(|&k| q.is(k, "KtExpression")))
}
fn g_referenced_name(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Str(q(cx).referenced_name(n))
}
fn g_left(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.before(n, "OPERATION_REFERENCE", "KtExpression"))
}
fn g_right(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).after(n, "OPERATION_REFERENCE", "KtExpression"))
}
fn g_type_rhs(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "TYPE_REFERENCE"))
}
fn g_operation_token(cx: &FileCx<'_>, n: PsiId) -> V {
    match q(cx).operation_reference(n).and_then(|o| cx.view.first_child(o)) {
        Some(l) => V::ElementType(cx.view.element_type(l)),
        None => V::Null,
    }
}
fn g_operation_reference(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).operation_reference(n))
}
fn g_left_hand_side(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_is(n, "KtExpression"))
}
fn g_is_negated(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).operation_token(n) == Some("!is"))
}
fn g_base_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.exprs(n).into_iter().find(|&e| q.ty(e) != "OPERATION_REFERENCE"))
}
fn g_statements(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).exprs(n))
}
fn g_condition(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).container_expr(n, "CONDITION"))
}
fn g_then(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).container_expr(n, "THEN"))
}
fn g_else(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).container_expr(n, "ELSE"))
}
fn g_subject_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    if let Some(p) = q.child_ty(n, "PROPERTY") {
        return node(q.after(p, "EQ", "KtExpression"));
    }
    node(q.child_is(n, "KtExpression"))
}
fn g_when_entries(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).kids_is(n, "KtWhenEntry"))
}
fn g_is_else(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Bool(q(cx).has_child_ty(n, "else"))
}
fn g_conditions(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).kids_is(n, "KtWhenCondition"))
}
fn g_returned_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_is(n, "KtExpression"))
}
fn g_label_name(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    opt_str(q.child_ty(n, "LABEL_QUALIFIER").and_then(|l| q.child_ty(l, "LABEL")).map(|l| q.referenced_name(l)))
}
fn g_try_block(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "BLOCK"))
}
fn g_catch_clauses(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).kids_is(n, "KtCatchClause"))
}
fn g_finally_block(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "FINALLY"))
}
fn g_catch_parameter(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).value_parameters(n).first().copied())
}
fn g_catch_body(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_is(n, "KtExpression"))
}
fn g_final_expression(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "BLOCK"))
}
fn g_template_entries(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).kids_is(n, "KtStringTemplateEntry"))
}
fn g_has_interpolation(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    V::Bool(q.kids(n).into_iter().any(|k| matches!(q.ty(k), "SHORT_STRING_TEMPLATE_ENTRY" | "LONG_STRING_TEMPLATE_ENTRY")))
}
fn g_qualified_expression_for_selector(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    let Some(p) = q.parent(n) else { return V::Null };
    if q.is(p, "KtQualifiedExpression") && g_selector_expression(cx, p) == V::Node(n) {
        V::Node(p)
    } else {
        V::Null
    }
}
fn g_safe_deparenthesize(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Node(q(cx).deparenthesize(n).unwrap_or(n))
}


// --- E3 rows: members the corpus rules reach (`tools/rulesrc/MembersDump.kt`'s `e3Members`) ---

/// `containingClass()` (psiUtil): `getStrictParentOfType<KtClass>()`.
fn g_containing_class(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).parent_of(n, cls("KtClass"), true))
}

/// `PsiElement.getTextOffset()`. A named declaration's is its name's start (else its own); the
/// overrides: an object declaration without a name starts at `object`, a constructor at
/// `constructor` or its parameter list, an accessor at `get` / `set`, an import alias at its name.
pub fn text_offset(q: Q<'_>, n: PsiId) -> u32 {
    let start = |x: PsiId| q.v.text_range(x).0;
    let first = |x: Option<PsiId>| x.map(start);
    let own = start(n);
    if q.is(n, "KtObjectDeclaration") {
        return first(q.name_identifier(n)).or_else(|| first(q.child_ty(n, "object"))).unwrap_or(own);
    }
    if q.is(n, "KtConstructor") {
        return first(q.child_ty(n, "constructor")).or_else(|| first(q.child_ty(n, "VALUE_PARAMETER_LIST"))).unwrap_or(own);
    }
    if q.is(n, "KtPropertyAccessor") {
        return first(q.child_ty(n, "get").or_else(|| q.child_ty(n, "set"))).unwrap_or(own);
    }
    if q.is(n, "KtImportAlias") || q.is(n, "KtNamedDeclaration") {
        return first(q.name_identifier(n)).unwrap_or(own);
    }
    own
}
fn g_text_offset(cx: &FileCx<'_>, n: PsiId) -> V {
    V::Int(text_offset(q(cx), n) as i32)
}

// KtClassOrObject
fn g_primary_constructor_parameters(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).value_parameters(n))
}
fn g_companion_objects(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    nodes(q.body(n).map(|b| q.kids_is(b, "KtObjectDeclaration").into_iter().filter(|&o| q.has_modifier(o, "companion")).collect()).unwrap_or_default())
}
/// `KtClassOrObject.getSuperNames`: the referenced name of each supertype entry's type, where it
/// is a user type.
fn g_super_names(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    let entries = match g_super_type_list_entries(cx, n) {
        V::Nodes(ns) => ns,
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for e in entries {
        let Some(t) = q.type_reference(e) else { continue };
        if let Some(u) = q.child_ty(t, "USER_TYPE") {
            if let V::Str(s) = g_user_type_referenced_name(cx, u) {
                out.push(s);
            }
        }
    }
    V::Strs(out)
}
fn g_all_constructors(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    let mut v: Vec<PsiId> = q.child_ty(n, "PRIMARY_CONSTRUCTOR").into_iter().collect();
    v.extend(q.body(n).map(|b| q.kids_is(b, "KtSecondaryConstructor")).unwrap_or_default());
    nodes(v)
}
// KtClassBody
fn g_properties(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).kids_is(n, "KtProperty"))
}
fn g_functions(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).kids_is(n, "KtNamedFunction"))
}
// KtParameter: the parameter list's owner when it is a declaration with a body.
pub(super) fn owner_function(q: Q<'_>, n: PsiId) -> Option<PsiId> {
    let list = q.parent(n).filter(|&l| q.is(l, "KtParameterList"))?;
    q.parent(list).filter(|&o| q.is(o, "KtDeclarationWithBody"))
}
fn g_owner_function(cx: &FileCx<'_>, n: PsiId) -> V {
    node(owner_function(q(cx), n))
}
fn g_destructuring_declaration(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_is(n, "KtDestructuringDeclaration"))
}
// KtParameterList / KtImportList / KtFile
fn g_parameters(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).kids_is(n, "KtParameter"))
}
fn g_imports(cx: &FileCx<'_>, n: PsiId) -> V {
    nodes(q(cx).kids_is(n, "KtImportDirective"))
}
fn g_file_annotation_list(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "FILE_ANNOTATION_LIST"))
}
// KtCallableReferenceExpression: the name after `::` (the last simple name child).
fn g_callable_reference(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    node(q.kids_is(n, "KtSimpleNameExpression").last().copied())
}
// KtUserType: the type references of its type arguments.
fn g_type_arguments_as_types(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    nodes(q.type_arguments(n).into_iter().filter_map(|p| q.type_reference(p)).collect())
}
// KtWhenEntry
fn g_arrow(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "ARROW"))
}
fn g_else_keyword(cx: &FileCx<'_>, n: PsiId) -> V {
    node(q(cx).child_ty(n, "else"))
}
// psiUtil extensions
/// `KtExpression.referenceExpression()`: the callee of a call, or the expression itself, when it
/// is a reference expression.
fn g_reference_expression_call(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    let target = if q.is(n, "KtCallExpression") { q.callee(n) } else { Some(n) };
    node(target.filter(|&t| q.is(t, "KtReferenceExpression")))
}
/// `getCalleeExpressionIfAny` (resolve.calls.util): of the deparenthesized element, a simple name
/// is itself, a call element its callee, a qualified expression its selector's, an operation
/// expression its operation reference.
pub fn callee_if_any(q: Q<'_>, n: PsiId) -> Option<PsiId> {
    let e = if q.is(n, "KtExpression") { q.deparenthesize(n)? } else { n };
    if q.is(e, "KtSimpleNameExpression") {
        return Some(e);
    }
    if q.is(e, "KtCallElement") {
        return q.callee(e);
    }
    if q.is(e, "KtQualifiedExpression") {
        let sel = q.exprs(e).get(1).copied()?;
        return callee_if_any(q, sel);
    }
    if q.is(e, "KtOperationExpression") {
        return q.operation_reference(e);
    }
    None
}
fn g_callee_if_any(cx: &FileCx<'_>, n: PsiId) -> V {
    node(callee_if_any(q(cx), n))
}
/// `KtExpression.isInImportDirective()`: some ancestor is an import directive.
fn g_is_in_import_directive(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    V::Bool(q.parents(n).into_iter().any(|p| q.is(p, "KtImportDirective")))
}

/// `MembersDump.kt`'s `isInImportDirective` line: only `true`.
fn d_is_in_import_directive(cx: &FileCx<'_>, n: PsiId) -> Option<String> {
    matches!(g_is_in_import_directive(cx, n), V::Bool(true)).then(|| "true".to_string())
}

/// The members, in the corpus's order of use (`corpus-subset.md` 3.2: `rank` there). `verified`:
/// every line the dump prints of it equals the compiler's on the member corpus (G1, the real
/// files and 1.x; `tests/rulesrc_psi.rs`); structure members (`text`, `parent`, `textRange`,
/// `children`) by the structure lines and the walk goldens.
pub static MEMBERS: &[PsiMember] = &[
    m("PsiElement", "text", P, true, g_text),
    m("KtNamedDeclaration", "name", P, true, g_name),
    m("KtFile", "name", P, true, g_file_name),
    m("KtFile", "virtualFilePath", P, true, g_virtual_file_path),
    m("KtCallElement", "valueArguments", P, true, g_value_arguments),
    m("KtCallElement", "calleeExpression", P, true, g_callee_expression),
    m("KtQualifiedExpression", "selectorExpression", P, true, g_selector_expression),
    m("KtValueArgument", "getArgumentExpression", M, true, g_argument_expression),
    m("KtAnnotationEntry", "shortName", P, true, g_short_name),
    m("KtQualifiedExpression", "receiverExpression", P, true, g_receiver_expression),
    m("PsiElement", "parent", P, true, g_parent),
    m("KtCallableDeclaration", "typeReference", P, true, g_type_reference),
    m("KtParameter", "typeReference", P, true, g_type_reference),
    m("KtTypeProjection", "typeReference", P, true, g_type_reference),
    m("KtIsExpression", "typeReference", P, true, g_type_reference),
    m("KtSuperTypeListEntry", "typeReference", P, true, g_type_reference),
    m("KtAnnotationEntry", "typeReference", P, true, g_type_reference),
    m("KtAnnotated", "annotationEntries", P, true, g_annotation_entries),
    m("KtCallableDeclaration", "valueParameters", P, true, g_value_parameters),
    m("KtLambdaExpression", "valueParameters", P, true, g_value_parameters),
    m("KtSimpleNameExpression", "getReferencedName", M, true, g_referenced_name),
    m("KtElement", "containingKtFile", P, true, g_containing_file),
    m("KtWhenExpression", "entries", P, true, g_when_entries),
    m("KtStringTemplateExpression", "entries", P, true, g_template_entries),
    m("KtParenthesizedExpression", "expression", P, true, g_expression),
    m("KtWhenEntry", "expression", P, true, g_expression),
    m("KtPropertyDelegate", "expression", P, true, g_expression),
    m("KtDeclarationWithBody", "bodyExpression", P, true, g_body_expression),
    m("KtLambdaExpression", "bodyExpression", P, true, g_body_expression),
    m("KtDeclarationContainer", "declarations", P, true, g_declarations),
    m("KtImportDirective", "importedFqName", P, true, g_imported_fq_name),
    m("KtBlockExpression", "statements", P, true, g_statements),
    m("KtImportDirective", "importPath", P, true, g_import_path),
    m("KtNamedDeclaration", "nameIdentifier", P, true, g_name_identifier),
    m("KtNamedDeclaration", "fqName", P, true, g_fq_name),
    m("KtPackageDirective", "fqName", P, true, g_package_fq),
    m("KtFile", "packageFqName", P, true, g_package_fq_name),
    m("KtClass", "isInterface", M, true, g_is_interface),
    m("KtCallElement", "typeArguments", P, true, g_type_arguments),
    m("KtUserType", "typeArguments", P, true, g_type_arguments),
    m("KtProperty", "initializer", P, true, g_initializer),
    m("KtClassOrObject", "body", P, true, g_body),
    m("KtBinaryExpression", "left", P, true, g_left),
    m("KtFile", "importDirectives", P, true, g_import_directives),
    m("KtFile", "isScript", M, true, g_is_script),
    m("KtNullableType", "innerType", P, true, g_inner_type),
    m("KtTypeReference", "typeElement", P, true, g_type_element),
    m("KtBinaryExpression", "operationToken", P, true, g_operation_token),
    m("KtUnaryExpression", "operationToken", P, true, g_operation_token),
    m("KtClass", "isEnum", M, true, g_is_enum),
    m("KtBinaryExpression", "right", P, true, g_right),
    m("PsiElement", "textRange", P, true, g_text_range),
    m("KtClassOrObject", "isLocal", P, true, g_class_is_local),
    m("KtNamedFunction", "isLocal", P, true, g_member_is_local),
    m("KtProperty", "isLocal", P, true, g_member_is_local),
    m("KtCallExpression", "lambdaArguments", P, true, g_lambda_arguments),
    m("KtImportDirective", "aliasName", P, true, g_alias_name),
    m("KtParameter", "hasDefaultValue", M, true, g_has_default_value),
    m("KtProperty", "isVar", P, true, g_is_var),
    m("KtProperty", "isMember", P, true, g_is_member),
    m("KtProperty", "getter", P, true, g_getter),
    m("KtIfExpression", "condition", P, true, g_condition),
    m("KtWhileExpressionBase", "condition", P, true, g_condition),
    m("KtCallableDeclaration", "receiverTypeReference", P, true, g_receiver_type_reference),
    m("KtLambdaArgument", "getLambdaExpression", M, true, g_lambda_expression),
    m("PsiElement", "containingFile", P, true, g_containing_file),
    m("KtObjectDeclaration", "isCompanion", M, true, g_is_companion),
    m("KtClass", "isData", M, true, g_is_data),
    m("KtObjectDeclaration", "isData", M, true, g_is_data),
    m("KtValueArgument", "isNamed", M, true, g_is_named),
    m("KtValueArgument", "asElement", M, true, g_as_element),
    m("KtClassOrObject", "primaryConstructor", P, true, g_primary_constructor),
    m("KtClassOrObject", "getPrimaryConstructorParameterList", M, true, g_primary_constructor_parameter_list),
    m("KtParameter", "isLoopParameter", P, true, g_is_loop_parameter),
    m("KtTryExpression", "catchClauses", P, true, g_catch_clauses),
    m("KtTryExpression", "tryBlock", P, true, g_try_block),
    m("KtClassOrObject", "superTypeListEntries", P, true, g_super_type_list_entries),
    m("KtIfExpression", "then", P, true, g_then),
    m("KtCatchClause", "catchBody", P, true, g_catch_body),
    m("KtParameter", "defaultValue", P, true, g_default_value),
    m("KtClass", "isSealed", M, true, g_is_sealed),
    m("KtUserType", "qualifier", P, true, g_qualifier),
    m("KtImportDirective", "isAllUnder", P, true, g_is_all_under),
    m("KtClass", "isAnnotation", M, true, g_is_annotation),
    m("KtUserType", "referencedName", P, true, g_user_type_referenced_name),
    m("KtWhenExpression", "subjectExpression", P, true, g_subject_expression),
    m("KtCatchClause", "catchParameter", P, true, g_catch_parameter),
    m("PsiElement", "children", P, true, g_children),
    m("KtDeclarationWithBody", "bodyBlockExpression", P, true, g_body_block_expression),
    m("KtTryExpression", "finallyBlock", P, true, g_finally_block),
    m("KtLambdaExpression", "functionLiteral", P, true, g_function_literal),
    m("KtValueArgument", "isSpread", P, true, g_is_spread),
    m("KtBinaryExpression", "operationReference", P, true, g_operation_reference),
    m("KtUnaryExpression", "operationReference", P, true, g_operation_reference),
    m("KtBinaryExpressionWithTypeRHS", "operationReference", P, true, g_operation_reference),
    m("KtCallElement", "valueArgumentList", P, true, g_value_argument_list),
    m("KtDeclarationWithBody", "hasBlockBody", M, true, g_has_block_body),
    m("KtParameter", "hasValOrVar", M, true, g_has_val_or_var),
    m("KtFile", "packageDirective", P, true, g_package_directive),
    // Tier 1b / 1c.
    m("PsiElement", "firstChild", P, true, g_first_child),
    m("PsiElement", "lastChild", P, true, g_last_child),
    m("PsiElement", "textLength", P, true, g_text_length),
    m("KtClass", "isInner", M, true, g_is_inner),
    m("KtClass", "isValue", M, true, g_is_value),
    m("KtClassOrObject", "secondaryConstructors", P, true, g_secondary_constructors),
    m("KtParameter", "isMutable", P, true, g_is_mutable),
    m("KtImportDirective", "importedReference", P, true, g_imported_reference),
    m("KtUnaryExpression", "baseExpression", P, true, g_base_expression),
    m("KtDeclarationWithBody", "hasBody", M, true, g_has_body),
    m("KtCallableDeclaration", "valueParameterList", P, true, g_value_parameter_list),
    m("KtClassOrObject", "isTopLevel", M, true, g_class_is_top_level),
    m("KtNamedFunction", "isTopLevel", P, true, g_member_is_top_level),
    m("KtProperty", "isTopLevel", P, true, g_member_is_top_level),
    m("KtReturnExpression", "returnedExpression", P, true, g_returned_expression),
    m("KtWhenEntry", "conditions", P, true, g_conditions),
    m("KtFile", "importList", P, true, g_import_list),
    m("KtWhenEntry", "isElse", P, true, g_is_else),
    m("KtObjectDeclaration", "isObjectLiteral", M, true, g_is_object_literal),
    m("KtIsExpression", "leftHandSide", P, true, g_left_hand_side),
    m("KtIsExpression", "isNegated", P, true, g_is_negated),
    m("KtProperty", "delegate", P, true, g_delegate),
    m("KtFinallySection", "finalExpression", P, true, g_final_expression),
    m("KtProperty", "hasDelegate", M, true, g_has_delegate),
    m("KtProperty", "hasInitializer", M, true, g_has_initializer),
    m("KtClass", "isAbstract", M, true, g_class_is_abstract),
    m("KtProperty", "setter", P, true, g_setter),
    m("KtProperty", "delegateExpression", P, true, g_delegate_expression),
    m("KtPropertyAccessor", "isGetter", P, true, g_is_getter),
    m("KtPropertyAccessor", "isSetter", P, true, g_is_setter),
    m("KtPropertyAccessor", "parameter", P, true, g_accessor_parameter),
    m("KtModifierListOwner", "modifierList", P, true, g_modifier_list),
    m("KtPackageDirective", "qualifiedName", P, true, g_qualified_name),
    m("KtExpressionWithLabel", "getLabelName", M, true, g_label_name),
    m("KtValueArgument", "getArgumentName", M, true, g_argument_name_element),
    m("KtValueArgumentName", "asName", P, true, g_as_name),
    m("KtValueArgumentName", "referenceExpression", P, true, g_name_reference_expression),
    m("KtSuperTypeListEntry", "typeAsUserType", P, true, g_type_as_user_type),
    m("KtDelegatedSuperTypeEntry", "delegateExpression", P, true, g_delegated_expression),
    m("KtBinaryExpressionWithTypeRHS", "left", P, true, g_left),
    m("KtBinaryExpressionWithTypeRHS", "right", P, true, g_type_rhs),
    // E3 rows.
    m("PsiElement", "textOffset", P, true, g_text_offset),
    m("KtClassOrObject", "primaryConstructorParameters", P, true, g_primary_constructor_parameters),
    m("KtClassOrObject", "companionObjects", P, true, g_companion_objects),
    m("KtClassOrObject", "allConstructors", P, true, g_all_constructors),
    m("KtClassOrObject", "superNames", P, true, g_super_names),
    m("KtClassOrObject", "getSuperNames", M, true, g_super_names),
    m("KtConstructor", "getContainingClassOrObject", M, true, g_containing_class_or_object),
    m("KtClassBody", "properties", P, true, g_properties),
    m("KtParameter", "ownerFunction", P, true, g_owner_function),
    m("KtParameter", "destructuringDeclaration", P, true, g_destructuring_declaration),
    m("KtParameterList", "parameters", P, true, g_parameters),
    m("KtImportList", "imports", P, true, g_imports),
    m("KtFile", "fileAnnotationList", P, true, g_file_annotation_list),
    m("KtCallableReferenceExpression", "callableReference", P, true, g_callable_reference),
    m("KtUserType", "typeArgumentsAsTypes", P, true, g_type_arguments_as_types),
    m("KtWhenEntry", "arrow", P, true, g_arrow),
    m("KtWhenEntry", "elseKeyword", P, true, g_else_keyword),
    m("KtIfExpression", "else", P, true, g_else),
    // Wave 4 corpus-expansion rows.
    m("KtNullableType", "annotationEntries", P, true, g_annotation_entries),
    m("KtNamedDeclaration", "nameAsSafeName", P, true, g_name_as_safe_name),
    m("KtCallElement", "typeArgumentList", P, true, g_type_argument_list),
    m("KtCallElement", "getValueArgumentsInParentheses", M, true, g_value_arguments_in_parens),
    m("KtValueArgumentList", "arguments", P, true, g_argument_list_arguments),
    m("KtLoopExpression", "body", P, true, g_loop_body),
    m("KtWhenConditionWithExpression", "expression", P, true, g_expression),
    m("KtClassBody", "functions", P, true, g_functions),
    m("KtImportDirective", "alias", P, true, g_import_alias),
    m("KtEscapeStringTemplateEntry", "unescapedValue", P, true, g_unescaped_value),
    m("KtAnnotationEntry", "useSiteTarget", P, true, g_use_site_target),
    m("KtFunctionType", "returnTypeReference", P, true, g_fn_type_return),
    m("KtFunctionType", "receiverTypeReference", P, true, g_fn_type_receiver),
    m("KtParameter", "valOrVarKeyword", P, true, g_val_or_var_keyword),
    m("KtWhenExpression", "subjectVariable", P, true, g_subject_variable),
    m("KtPropertyAccessor", "property", P, true, g_accessor_property),
];

const P: MemberKind = MemberKind::Property;
const M: MemberKind = MemberKind::Method;

const fn m(owner: &'static str, name: &'static str, kind: MemberKind, verified: bool, get: fn(&FileCx<'_>, PsiId) -> MemberValue) -> PsiMember {
    PsiMember { owner, name, kind, gens: Gens::Both, verified, dump: true, get, import: None }
}

/// An extension imported from another package than `psiUtil`.
const fn mi(owner: &'static str, name: &'static str, kind: MemberKind, verified: bool, get: fn(&FileCx<'_>, PsiId) -> MemberValue, import: &'static str) -> PsiMember {
    PsiMember { import: Some(import), ..m(owner, name, kind, verified, get) }
}

/// The psiUtil extensions without arguments (`isPrivate()`, `isPublic`, `parents`, ...):
/// `allow::Row`s of the class they extend, imported from `org.jetbrains.kotlin.psi.psiUtil`.
pub static PSI_UTIL: &[PsiMember] = &[
    m("PsiElement", "parents", P, true, g_parents),
    m("PsiElement", "parentsWithSelf", P, true, g_parents_with_self),
    m("KtDeclaration", "containingClassOrObject", P, true, g_containing_class_or_object),
    m("KtModifierListOwner", "isPrivate", M, true, g_is_private),
    m("KtModifierListOwner", "isProtected", M, true, g_is_protected),
    m("KtModifierListOwner", "isPublic", P, true, g_is_public),
    m("KtModifierListOwner", "visibilityModifierType", M, true, g_visibility_modifier_type),
    m("KtModifierListOwner", "visibilityModifierTypeOrDefault", M, true, g_visibility_modifier_type_or_default),
    m("KtModifierListOwner", "visibilityModifier", M, true, g_visibility_modifier),
    m("KtElement", "containingNonLocalDeclaration", M, true, g_containing_non_local_declaration),
    m("PsiElement", "startOffset", P, true, g_start_offset),
    m("PsiElement", "endOffset", P, true, g_end_offset),
    m("KtCallableDeclaration", "isExtensionDeclaration", M, true, g_is_extension),
    m("KtCallExpression", "getCallNameExpression", M, true, g_call_name_expression),
    m("KtExpression", "getQualifiedExpressionForSelector", M, true, g_qualified_expression_for_selector),
    m("KtElement", "containingClass", M, true, g_containing_class),
    m("KtExpression", "referenceExpression", M, true, g_reference_expression_call),
    m("KtExpression", "isInImportDirective", M, true, g_is_in_import_directive),
    mi("KtElement", "getCalleeExpressionIfAny", M, true, g_callee_if_any, "org.jetbrains.kotlin.resolve.calls.util"),
    mi("KtNamedDeclaration", "identifierName", M, true, g_identifier_name, "io.gitlab.arturbosch.detekt.rules"),
    mi("KtNamedDeclaration", "identifierName", M, true, g_identifier_name, "dev.detekt.psi"),
];

// --- The dump -------------------------------------------------------------------------------

/// One line of `MembersDump.kt`: the class it is printed for, its key, how it is computed and
/// printed.
enum How {
    /// A getter, printed as its value prints.
    Get(fn(&FileCx<'_>, PsiId) -> MemberValue),
    /// A getter whose node prints as `leaf(s..e,"text")`.
    Leaf(fn(&FileCx<'_>, PsiId) -> MemberValue),
    /// A getter whose string or null prints unquoted.
    Raw(fn(&FileCx<'_>, PsiId) -> Option<String>),
    /// Printed only when not null.
    IfSome(fn(&FileCx<'_>, PsiId) -> MemberValue),
}

fn d_modifiers(cx: &FileCx<'_>, n: PsiId) -> Option<String> {
    Some(format!("[{}]", q(cx).modifiers(n).join(",")))
}
fn d_shortname(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    opt_str(q.imported_fq(n).filter(|f| !f.is_empty()).map(|f| f.rsplit('.').next().unwrap_or("").to_string()))
}
fn d_fq_parent(cx: &FileCx<'_>, n: PsiId) -> V {
    let q = q(cx);
    opt_str(q.imported_fq(n).filter(|f| !f.is_empty()).map(|f| f.rsplit_once('.').map_or(String::new(), |(p, _)| p.to_string())))
}
fn d_path_str(cx: &FileCx<'_>, n: PsiId) -> V {
    opt_str(q(cx).path_str(n))
}
fn d_safe_deparenthesize(cx: &FileCx<'_>, n: PsiId) -> V {
    match g_safe_deparenthesize(cx, n) {
        V::Node(d) if d != n => V::Node(d),
        _ => V::Null,
    }
}
fn d_operation_token(cx: &FileCx<'_>, n: PsiId) -> Option<String> {
    match g_operation_token(cx, n) {
        V::ElementType(t) => Some(t.debug().to_string()),
        _ => Some("null".to_string()),
    }
}
fn d_visibility(cx: &FileCx<'_>, n: PsiId) -> Option<String> {
    match g_visibility_modifier_type(cx, n) {
        V::ElementType(t) => Some(t.debug().to_string()),
        _ => Some("null".to_string()),
    }
}

/// `MembersDump.kt`'s blocks in its order (a later line of a key replaces an earlier one).
static DUMP: &[(&str, &str, How)] = &[
    // The dump's file is `MembersDump.kt`'s, made by `KtPsiFactory` under its base name in both
    // releases; detekt 1.23's own (absolute) name is `g_file_name`'s, proven by the probe.
    ("KtFile", "file.name", How::Get(g_dump_file_name)),
    ("KtFile", "packageFqName", How::Get(g_package_fq_name)),
    ("KtFile", "packageDirective", How::Get(g_package_directive)),
    ("KtFile", "importList", How::Get(g_import_list)),
    ("KtFile", "importDirectives", How::Get(g_import_directives)),
    ("KtFile", "isScript", How::Get(g_is_script)),
    ("KtPackageDirective", "fqName", How::Get(g_package_fq)),
    ("KtPackageDirective", "qualifiedName", How::Get(g_qualified_name)),
    ("KtImportDirective", "importPath", How::Get(g_import_path)),
    ("KtImportDirective", "importPath.pathStr", How::Get(d_path_str)),
    ("KtImportDirective", "importedFqName", How::Get(g_imported_fq_name)),
    ("KtImportDirective", "importedFqName.shortName", How::Get(d_shortname)),
    ("KtImportDirective", "importedFqName.parent", How::Get(d_fq_parent)),
    ("KtImportDirective", "importedReference", How::Get(g_imported_reference)),
    ("KtImportDirective", "aliasName", How::Get(g_alias_name)),
    ("KtImportDirective", "isAllUnder", How::Get(g_is_all_under)),
    ("KtDeclarationContainer", "declarations", How::Get(g_declarations)),
    ("KtAnnotated", "annotationEntries", How::Get(g_annotation_entries)),
    ("KtModifierListOwner", "modifierList", How::Get(g_modifier_list)),
    ("KtModifierListOwner", "modifiers", How::Raw(d_modifiers)),
    ("KtModifierListOwner", "isPrivate", How::Get(g_is_private)),
    ("KtModifierListOwner", "isInternal", How::Get(g_is_internal)),
    ("KtModifierListOwner", "isProtected", How::Get(g_is_protected)),
    ("KtModifierListOwner", "isPublic", How::Get(g_is_public)),
    ("KtModifierListOwner", "isAbstract", How::Get(g_is_abstract_modifier)),
    ("KtModifierListOwner", "visibilityModifierType", How::Raw(d_visibility)),
    ("KtDeclaration", "containingClassOrObject", How::Get(g_containing_class_or_object)),
    ("KtNamedDeclaration", "name", How::Get(g_name)),
    ("KtNamedDeclaration", "nameIdentifier", How::Leaf(g_name_identifier)),
    ("KtNamedDeclaration", "fqName", How::Get(g_fq_name)),
    ("KtClassOrObject", "body", How::Get(g_body)),
    ("KtClassOrObject", "primaryConstructor", How::Get(g_primary_constructor)),
    ("KtClassOrObject", "primaryConstructorParameterList", How::Get(g_primary_constructor_parameter_list)),
    ("KtParameter", "isLoopParameter", How::Get(g_is_loop_parameter)),
    ("KtClassOrObject", "secondaryConstructors", How::Get(g_secondary_constructors)),
    ("KtClassOrObject", "superTypeListEntries", How::Get(g_super_type_list_entries)),
    ("KtClassOrObject", "isLocal", How::Get(g_class_is_local)),
    ("KtClassOrObject", "isTopLevel", How::Get(g_class_is_top_level)),
    ("KtClass", "isAbstract", How::Get(g_class_is_abstract)),
    ("KtClass", "isInterface", How::Get(g_is_interface)),
    ("KtClass", "isEnum", How::Get(g_is_enum)),
    ("KtClass", "isData", How::Get(g_is_data)),
    ("KtClass", "isSealed", How::Get(g_is_sealed)),
    ("KtClass", "isAnnotation", How::Get(g_is_annotation)),
    ("KtClass", "isInner", How::Get(g_is_inner)),
    ("KtClass", "isValue", How::Get(g_is_value)),
    ("KtObjectDeclaration", "isCompanion", How::Get(g_is_companion)),
    ("KtObjectDeclaration", "isObjectLiteral", How::Get(g_is_object_literal)),
    ("KtObjectDeclaration", "isData", How::Get(g_is_data)),
    ("KtCallableDeclaration", "valueParameters", How::Get(g_value_parameters)),
    ("KtCallableDeclaration", "valueParameterList", How::Get(g_value_parameter_list)),
    ("KtCallableDeclaration", "typeReference", How::Get(g_type_reference)),
    ("KtCallableDeclaration", "receiverTypeReference", How::Get(g_receiver_type_reference)),
    ("KtCallableDeclaration", "isExtension", How::Get(g_is_extension)),
    ("KtDeclarationWithBody", "hasBody", How::Get(g_has_body)),
    ("KtDeclarationWithBody", "hasBlockBody", How::Get(g_has_block_body)),
    ("KtDeclarationWithBody", "bodyExpression", How::Get(g_body_expression)),
    ("KtDeclarationWithBody", "bodyBlockExpression", How::Get(g_body_block_expression)),
    ("KtNamedFunction", "isLocal", How::Get(g_member_is_local)),
    ("KtNamedFunction", "isTopLevel", How::Get(g_member_is_top_level)),
    ("KtProperty", "isVar", How::Get(g_is_var)),
    ("KtProperty", "isMember", How::Get(g_is_member)),
    ("KtProperty", "isLocal", How::Get(g_member_is_local)),
    ("KtProperty", "isTopLevel", How::Get(g_member_is_top_level)),
    ("KtProperty", "hasInitializer", How::Get(g_has_initializer)),
    ("KtProperty", "initializer", How::Get(g_initializer)),
    ("KtProperty", "hasDelegate", How::Get(g_has_delegate)),
    ("KtProperty", "delegate", How::Get(g_delegate)),
    ("KtProperty", "delegateExpression", How::Get(g_delegate_expression)),
    ("KtProperty", "getter", How::Get(g_getter)),
    ("KtProperty", "setter", How::Get(g_setter)),
    ("KtPropertyAccessor", "isGetter", How::Get(g_is_getter)),
    ("KtPropertyAccessor", "isSetter", How::Get(g_is_setter)),
    ("KtPropertyAccessor", "parameter", How::Get(g_accessor_parameter)),
    ("KtPropertyDelegate", "expression", How::Get(g_expression)),
    ("KtParameter", "hasDefaultValue", How::Get(g_has_default_value)),
    ("KtParameter", "defaultValue", How::Get(g_default_value)),
    ("KtParameter", "hasValOrVar", How::Get(g_has_val_or_var)),
    ("KtParameter", "isMutable", How::Get(g_is_mutable)),
    ("KtAnnotationEntry", "shortName", How::Get(g_short_name)),
    ("KtAnnotationEntry", "typeReference", How::Get(g_type_reference)),
    ("KtTypeReference", "typeElement", How::Get(g_type_element)),
    ("KtNullableType", "innerType", How::Get(g_inner_type)),
    ("KtUserType", "referencedName", How::Get(g_user_type_referenced_name)),
    ("KtUserType", "qualifier", How::Get(g_qualifier)),
    ("KtUserType", "typeArguments", How::Get(g_type_arguments)),
    ("KtTypeProjection", "typeReference", How::Get(g_type_reference)),
    ("KtSuperTypeListEntry", "typeReference", How::Get(g_type_reference)),
    ("KtSuperTypeListEntry", "typeAsUserType", How::Get(g_type_as_user_type)),
    ("KtDelegatedSuperTypeEntry", "delegateExpression", How::Get(g_delegated_expression)),
    ("KtCallElement", "calleeExpression", How::Get(g_callee_expression)),
    ("KtCallElement", "valueArgumentList", How::Get(g_value_argument_list)),
    ("KtCallElement", "valueArguments", How::Get(g_value_arguments)),
    ("KtCallElement", "lambdaArguments", How::Get(g_lambda_arguments)),
    ("KtCallElement", "typeArguments", How::Get(g_type_arguments)),
    ("KtCallExpression", "callNameExpression", How::Get(g_call_name_expression)),
    ("KtValueArgument", "argumentExpression", How::Get(g_argument_expression)),
    ("KtValueArgument", "argumentName", How::Get(g_argument_name)),
    ("KtValueArgument", "isNamed", How::Get(g_is_named)),
    ("KtValueArgument", "asElement", How::Get(g_as_element)),
    ("KtValueArgument", "isSpread", How::Get(g_is_spread)),
    ("KtLambdaArgument", "lambdaExpression", How::Get(g_lambda_expression)),
    ("KtLambdaExpression", "functionLiteral", How::Get(g_function_literal)),
    ("KtLambdaExpression", "valueParameters", How::Get(g_value_parameters)),
    ("KtLambdaExpression", "bodyExpression", How::Get(g_body_expression)),
    ("KtQualifiedExpression", "receiverExpression", How::Get(g_receiver_expression)),
    ("KtQualifiedExpression", "selectorExpression", How::Get(g_selector_expression)),
    ("KtSimpleNameExpression", "referencedName", How::Get(g_referenced_name)),
    ("KtBinaryExpression", "left", How::Get(g_left)),
    ("KtBinaryExpression", "right", How::Get(g_right)),
    ("KtBinaryExpression", "operationToken", How::Raw(d_operation_token)),
    ("KtBinaryExpression", "operationReference", How::Get(g_operation_reference)),
    ("KtBinaryExpressionWithTypeRHS", "left", How::Get(g_left)),
    ("KtBinaryExpressionWithTypeRHS", "right", How::Get(g_type_rhs)),
    ("KtBinaryExpressionWithTypeRHS", "operationReference", How::Get(g_operation_reference)),
    ("KtIsExpression", "leftHandSide", How::Get(g_left_hand_side)),
    ("KtIsExpression", "typeReference", How::Get(g_type_reference)),
    ("KtIsExpression", "isNegated", How::Get(g_is_negated)),
    ("KtUnaryExpression", "baseExpression", How::Get(g_base_expression)),
    ("KtUnaryExpression", "operationToken", How::Raw(d_operation_token)),
    ("KtUnaryExpression", "operationReference", How::Get(g_operation_reference)),
    ("KtBlockExpression", "statements", How::Get(g_statements)),
    ("KtIfExpression", "condition", How::Get(g_condition)),
    ("KtWhileExpressionBase", "condition", How::Get(g_condition)),
    ("KtIfExpression", "then", How::Get(g_then)),
    ("KtIfExpression", "else", How::Get(g_else)),
    ("KtWhenExpression", "subjectExpression", How::Get(g_subject_expression)),
    ("KtWhenExpression", "entries", How::Get(g_when_entries)),
    ("KtWhenEntry", "isElse", How::Get(g_is_else)),
    ("KtWhenEntry", "conditions", How::Get(g_conditions)),
    ("KtWhenEntry", "expression", How::Get(g_expression)),
    ("KtReturnExpression", "returnedExpression", How::Get(g_returned_expression)),
    ("KtReturnExpression", "labelName", How::Get(g_label_name)),
    ("KtParenthesizedExpression", "expression", How::Get(g_expression)),
    ("KtTryExpression", "tryBlock", How::Get(g_try_block)),
    ("KtTryExpression", "catchClauses", How::Get(g_catch_clauses)),
    ("KtTryExpression", "finallyBlock", How::Get(g_finally_block)),
    ("KtCatchClause", "catchParameter", How::Get(g_catch_parameter)),
    ("KtCatchClause", "catchBody", How::Get(g_catch_body)),
    ("KtFinallySection", "finalExpression", How::Get(g_final_expression)),
    ("KtStringTemplateExpression", "entries", How::Get(g_template_entries)),
    ("KtStringTemplateExpression", "hasInterpolation", How::Get(g_has_interpolation)),
    ("KtValueArgument", "argumentNameElement", How::Get(g_argument_name_element)),
    ("KtValueArgument", "argumentName.identifier", How::Get(g_argument_name_identifier)),
    ("KtValueArgumentName", "asName", How::Get(g_as_name)),
    ("KtValueArgumentName", "referenceExpression", How::Get(g_name_reference_expression)),
    ("KtElement", "containingClass", How::IfSome(g_containing_class)),
    ("KtElement", "textOffset", How::Get(g_text_offset)),
    ("KtElement", "getCalleeExpressionIfAny", How::IfSome(g_callee_if_any)),
    ("KtExpression", "referenceExpression()", How::IfSome(g_reference_expression_call)),
    ("KtExpression", "isInImportDirective", How::Raw(d_is_in_import_directive)),
    ("KtClassOrObject", "primaryConstructorParameters", How::Get(g_primary_constructor_parameters)),
    ("KtClassOrObject", "companionObjects", How::Get(g_companion_objects)),
    ("KtClassOrObject", "allConstructors", How::Get(g_all_constructors)),
    ("KtClassOrObject", "superNames", How::Get(g_super_names)),
    ("KtClassBody", "properties", How::Get(g_properties)),
    ("KtParameter", "ownerFunction", How::Get(g_owner_function)),
    ("KtParameter", "destructuringDeclaration", How::Get(g_destructuring_declaration)),
    ("KtParameterList", "parameters", How::Get(g_parameters)),
    ("KtImportList", "imports", How::Get(g_imports)),
    ("KtFile", "fileAnnotationList", How::Get(g_file_annotation_list)),
    ("KtCallableReferenceExpression", "callableReference", How::Get(g_callable_reference)),
    ("KtUserType", "typeArgumentsAsTypes", How::Get(g_type_arguments_as_types)),
    ("KtWhenEntry", "arrow", How::Leaf(g_arrow)),
    ("KtWhenEntry", "elseKeyword", How::Leaf(g_else_keyword)),
    ("KtExpression", "qualifiedExpressionForSelector", How::IfSome(g_qualified_expression_for_selector)),
    ("KtExpression", "safeDeparenthesize", How::IfSome(d_safe_deparenthesize)),
];

/// The member lines of element `n` in `members-v1` (`MembersDump.kt`'s blocks, in its order:
/// a later block's line replaces an earlier one of the same key; `None` removes it, for a key
/// whose later block greenlight does not print).
pub fn dump_lines(cx: &FileCx<'_>, n: PsiId, fmt: &dyn Fn(&super::dump::Printed) -> String, out: &mut BTreeMap<String, Option<String>>) {
    use super::dump::Printed;
    let q = q(cx);
    let mut put = |k: &str, p: Printed| {
        out.insert(k.to_string(), Some(fmt(&p)));
    };
    // Common KtElement members.
    put("parents", Printed::of(g_parents(cx, n), cx));
    put("parentsWithSelf", Printed::of(g_parents_with_self(cx, n), cx));
    for (key, c, strict) in [
        ("strictParent.KtClassOrObject", "KtClassOrObject", true),
        ("nonStrictParent.KtClassOrObject", "KtClassOrObject", false),
        ("strictParent.KtNamedFunction", "KtNamedFunction", true),
        ("nonStrictParent.KtNamedFunction", "KtNamedFunction", false),
        ("psiTreeUtil.getParentOfType.KtClassOrObject", "KtClassOrObject", true),
        ("psiTreeUtil.getParentOfTypeNonStrict.KtClassOrObject", "KtClassOrObject", false),
    ] {
        if let Some(p) = q.parent_of(n, cls(c), strict) {
            put(key, Printed::Ref(Some(p)));
        }
    }
    if ["KtFile", "KtClassOrObject", "KtNamedFunction", "KtProperty", "KtBlockExpression"].iter().any(|c| q.is(n, c)) {
        let call = cls("KtCallExpression");
        let count = |c: &str| Printed::Raw(q.descendants_post(n, cls(c)).len().to_string());
        put("desc.KtCallExpression.count", count("KtCallExpression"));
        put("desc.KtCallExpression.any", Printed::Raw(q.find_descendant(n, call).is_some().to_string()));
        put("desc.KtCallExpression.first", Printed::Ref(q.find_descendant(n, call)));
        put("desc.KtNamedFunction.count", count("KtNamedFunction"));
        put("desc.KtProperty.count", count("KtProperty"));
        put("desc.KtClass.count", count("KtClass"));
        put("desc.KtReferenceExpression.count", count("KtReferenceExpression"));
        put("desc.KtReturnExpression.count", count("KtReturnExpression"));
        put("psiTreeUtil.collectElementsOfType.KtCallExpression.count", Printed::Raw(q.descendants_pre(n, call).len().to_string()));
        put("psiTreeUtil.collectElementsOfType.KtNamedFunction.count", Printed::Raw(q.descendants_pre(n, cls("KtNamedFunction")).len().to_string()));
    }
    if q.is(n, "KtElement") {
        super::psiutil::dump_extra(cx, n, &mut |k, p| put(k, p));
    }
    for (owner, key, how) in DUMP {
        if !q.is(n, owner) {
            continue;
        }
        let p = match how {
            How::Get(g) => Printed::of(g(cx, n), cx),
            How::Leaf(g) => match g(cx, n) {
                V::Node(l) => Printed::Leaf(Some(l)),
                _ => Printed::Leaf(None),
            },
            How::Raw(g) => match g(cx, n) {
                Some(s) => Printed::Raw(s),
                None => continue,
            },
            How::IfSome(g) => match g(cx, n) {
                V::Null => continue,
                v => Printed::of(v, cx),
            },
        };
        put(key, p);
    }
}

/// A member's value as a run-time value: `FqName`, `Name`, `ImportPath` and `TextRange` are
/// host values (`names.rs`).
pub fn to_value(cx: &FileCx<'_>, v: MemberValue) -> Value {
    match v {
        MemberValue::Null => Value::Null,
        MemberValue::Bool(b) => Value::Bool(b),
        MemberValue::Int(i) => Value::Int(i),
        MemberValue::Slice(s, e) => {
            let src = cx.f.src;
            let (s, e) = ((s as usize).min(src.len()), (e as usize).min(src.len()));
            Value::Str(KStr::new(&String::from_utf8_lossy(&src[s..e])))
        }
        MemberValue::Str(s) => Value::Str(KStr::new(&s)),
        MemberValue::FqName(s) => super::names::fq(s),
        MemberValue::Name(s) => super::names::name(s),
        MemberValue::ImportPath { fq, all_under, alias } => Value::Host(std::rc::Rc::new(super::names::ImportPathValue { fq, all_under, alias })),
        MemberValue::Node(n) => Value::Psi(n),
        MemberValue::Nodes(ns) => Value::list(ns.into_iter().map(Value::Psi).collect()),
        MemberValue::Strs(ss) => Value::list(ss.iter().map(|s| Value::Str(KStr::new(s))).collect()),
        MemberValue::ElementType(t) => Value::ElementType(t),
        MemberValue::Range(s, e) => Value::Host(std::rc::Rc::new(super::names::TextRangeValue { start: s, end: e })),
    }
}

fn member(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let m = &MEMBERS[a.data as usize];
    call(h, a, m)
}

fn util_member(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let m = &PSI_UTIL[a.data as usize];
    call(h, a, m)
}

fn call(h: &mut dyn Host, a: Args<'_>, m: &PsiMember) -> Result<Value, Unwind> {
    let Some(Value::Psi(n)) = a.recv else {
        return Err(h.stop(Stop::unsupported(format!("{} on a non-PSI receiver", m.name))));
    };
    let Some(file) = h.file() else {
        return Err(h.stop(Stop::unsupported(format!("{} outside a file", m.name))));
    };
    let v = file.view.memo(n, m as *const PsiMember as usize, || (m.get)(&file, n));
    Ok(to_value(&file, v))
}

/// Register every member, the psiUtil extensions without arguments, and (`psiutil.rs`) the
/// members and psiUtil functions with arguments.
pub fn register(t: &mut Table) {
    for (table, ext) in [(MEMBERS, false), (PSI_UTIL, true)] {
        for (i, m) in table.iter().enumerate() {
            let Some(owner) = super::classes::by_name(m.owner) else { continue };
            t.add(Row {
                source: Source::Psi,
                owner: Owner::Class(ClassRef::Psi(owner)),
                name: m.name,
                kind: m.kind,
                arity: Arity::exactly(0),
                params: &[],
                extension: ext,
                import: m.import.or(if ext { Some("org.jetbrains.kotlin.psi.psiUtil") } else { None }),
                gens: m.gens,
                status: if m.verified { RowStatus::Verified } else { RowStatus::Unverified },
                evidence: if m.verified { Evidence::MemberDump } else { Evidence::None },
                inline: false,
                f: if ext { util_member } else { member },
                data: i as u32,
                doc: "",
                implicit: None,
            });
        }
    }
    super::psiutil::register(t);
    super::names::register(t);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registering_the_members_adds_one_row_each() {
        let mut t = Table::new();
        register(&mut t);
        assert!(t.rows().len() >= MEMBERS.len() + PSI_UTIL.len());
    }
}
