//! The PSI members, computed on a `PsiView`: what `members.rs`'s rows return and what
//! `dump --psi-members` prints. Owner: P-psi.
//!
//! Each function follows the compiler's implementation (Kotlin PSI and `psiUtil` of the
//! generation's compiler; their bytecode where it matters) and is checked line for line against
//! the real PSI by `tests/rulesrc_psi.rs` (`tests/rulesrc/members/*.members` and the walk
//! corpus's `.members` goldens).

use super::classes::{self, PsiClass};
use super::{FileCx, PsiId, PsiView};
use crate::kotlin::KtFile;
use crate::rulesrc::spec::ApiGen;
use crate::sem::fx::FxMap as HashMap;
use std::sync::OnceLock;

/// A class by simple name (cached).
pub fn cls(name: &str) -> PsiClass {
    static MAP: OnceLock<HashMap<&'static str, PsiClass>> = OnceLock::new();
    let m = MAP.get_or_init(|| {
        let mut m = HashMap::default();
        for (i, c) in super::gen::CLASSES.iter().enumerate() {
            m.insert(c.name, PsiClass(i as u16));
        }
        m
    });
    *m.get(name).unwrap_or_else(|| panic!("no PSI class {name}"))
}

/// The queries of one file.
#[derive(Clone, Copy)]
pub struct Q<'a> {
    pub v: &'a PsiView,
    pub f: &'a KtFile<'a>,
    pub gen: ApiGen,
}

/// `KtPsiUtil.unquoteIdentifier`.
pub fn unquote(s: &str) -> String {
    if s.len() >= 2 && s.starts_with('`') && s.ends_with('`') {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

impl<'a> Q<'a> {
    pub fn new(cx: &FileCx<'a>) -> Q<'a> {
        Q { v: cx.view, f: cx.f, gen: cx.view.gen.unwrap_or(ApiGen::V2) }
    }

    /// `n is C`.
    pub fn is(&self, n: PsiId, c: &str) -> bool {
        classes::is_subclass(self.gen, self.v.class(n), cls(c))
    }

    pub fn is_class(&self, n: PsiId, c: PsiClass) -> bool {
        classes::is_subclass(self.gen, self.v.class(n), c)
    }

    /// The element type's debug name (`CALL_EXPRESSION`, `IDENTIFIER`, `val`).
    pub fn ty(&self, n: PsiId) -> &'static str {
        self.v.element_type(n).debug()
    }

    pub fn kids(&self, n: PsiId) -> Vec<PsiId> {
        self.v.all_children(n)
    }

    pub fn text(&self, n: PsiId) -> String {
        String::from_utf8_lossy(self.v.text(self.f, n)).into_owned()
    }

    /// The first child of element type `debug`.
    pub fn child_ty(&self, n: PsiId, debug: &str) -> Option<PsiId> {
        self.kids(n).into_iter().find(|&c| self.ty(c) == debug)
    }

    pub fn has_child_ty(&self, n: PsiId, debug: &str) -> bool {
        self.child_ty(n, debug).is_some()
    }

    /// The first child that is a `c` (`findChildByClass`).
    pub fn child_is(&self, n: PsiId, c: &str) -> Option<PsiId> {
        let c = cls(c);
        self.kids(n).into_iter().find(|&k| self.is_class(k, c))
    }

    /// Every child that is a `c` (`getChildrenOfType`).
    pub fn kids_is(&self, n: PsiId, c: &str) -> Vec<PsiId> {
        let c = cls(c);
        self.kids(n).into_iter().filter(|&k| self.is_class(k, c)).collect()
    }

    /// The first `c` after the first child of type `after` (`getNextSiblingOfType`).
    pub fn after(&self, n: PsiId, after: &str, c: &str) -> Option<PsiId> {
        let c = cls(c);
        let kids = self.kids(n);
        let i = kids.iter().position(|&k| self.ty(k) == after)?;
        kids[i + 1..].iter().copied().find(|&k| self.is_class(k, c))
    }

    /// The first `c` before the first child of type `before` (or among all children if none).
    pub fn before(&self, n: PsiId, before: &str, c: &str) -> Option<PsiId> {
        let c = cls(c);
        for k in self.kids(n) {
            if self.ty(k) == before {
                return None;
            }
            if self.is_class(k, c) {
                return Some(k);
            }
        }
        None
    }

    pub fn parent(&self, n: PsiId) -> Option<PsiId> {
        self.v.parent(n)
    }

    /// The last id of `n`'s subtree.
    pub fn subtree_end(&self, n: PsiId) -> PsiId {
        self.v.ast().last_leaf(n)
    }

    // --- psiUtil ---------------------------------------------------------------------------

    /// `parents`: from the parent up, ending with the file.
    pub fn parents(&self, n: PsiId) -> Vec<PsiId> {
        let mut out = Vec::new();
        let mut p = self.parent(n);
        while let Some(x) = p {
            out.push(x);
            p = self.parent(x);
        }
        out
    }

    /// `PsiTreeUtil.isAncestor(ancestor, element, strict)`.
    pub fn is_ancestor(&self, ancestor: PsiId, element: PsiId, strict: bool) -> bool {
        let mut x = if strict { self.parent(element) } else { Some(element) };
        while let Some(p) = x {
            if p == ancestor {
                return true;
            }
            x = self.parent(p);
        }
        false
    }

    /// `PsiTreeUtil.getParentOfType(n, C, strict)`.
    pub fn parent_of(&self, n: PsiId, c: PsiClass, strict: bool) -> Option<PsiId> {
        let mut p = if strict { self.parent(n) } else { Some(n) };
        while let Some(x) = p {
            if self.is_class(x, c) {
                return Some(x);
            }
            p = self.parent(x);
        }
        None
    }

    /// `collectDescendantsOfType<C>()`: post-order, `n` included.
    pub fn descendants_post(&self, n: PsiId, c: PsiClass) -> Vec<PsiId> {
        let mut out = Vec::new();
        self.post(n, c, &mut out);
        out
    }

    fn post(&self, n: PsiId, c: PsiClass, out: &mut Vec<PsiId>) {
        // An explicit stack: (node, children done).
        let mut stack = vec![(n, false)];
        while let Some((x, done)) = stack.pop() {
            if done {
                if self.is_class(x, c) {
                    out.push(x);
                }
                continue;
            }
            stack.push((x, true));
            let kids = self.kids(x);
            for &k in kids.iter().rev() {
                stack.push((k, false));
            }
        }
    }

    /// Pre-order, `n` included (document order of ids).
    pub fn descendants_pre(&self, n: PsiId, c: PsiClass) -> Vec<PsiId> {
        (n..=self.subtree_end(n)).filter(|&x| self.is_class(x, c)).collect()
    }

    /// `findDescendantOfType<C>()`: the first in pre-order, `n` included.
    pub fn find_descendant(&self, n: PsiId, c: PsiClass) -> Option<PsiId> {
        (n..=self.subtree_end(n)).find(|&x| self.is_class(x, c))
    }

    // --- names -----------------------------------------------------------------------------

    /// `getReferencedName()` of a simple name expression.
    pub fn referenced_name(&self, n: PsiId) -> String {
        match self.ty(n) {
            // A label reference's name is its identifier, not the `@`.
            "LABEL" => {
                return self
                    .kids(n)
                    .into_iter()
                    .find(|&k| self.ty(k) == "IDENTIFIER")
                    .map(|i| unquote(&self.text(i)))
                    .unwrap_or_default();
            }
            // An enum entry's implicit supertype is the enum class.
            "ENUM_ENTRY_SUPERCLASS_REFERENCE_EXPRESSION" => return self.enum_entry_class_name(n),
            _ => {}
        }
        match self.kids(n).into_iter().find(|&k| self.v.is_leaf(k) && self.ty(k) != "WHITE_SPACE") {
            Some(l) => unquote(&self.text(l)),
            None => String::new(),
        }
    }

    /// The name of the enum class an entry's synthetic supertype reference stands for.
    pub fn enum_entry_class_name(&self, n: PsiId) -> String {
        let mut x = Some(n);
        while let Some(e) = x {
            if self.ty(e) == "ENUM_ENTRY" {
                let class = self.parent(e).and_then(|b| self.parent(b));
                return class
                    .and_then(|c| self.name_identifier(c))
                    .map(|i| unquote(&self.text(i)))
                    .unwrap_or_default();
            }
            x = self.parent(e);
        }
        String::new()
    }

    /// The dotted names of a reference or qualified expression (`a.b.c`), unquoted; `None`
    /// where something else is in it.
    pub fn fq_of(&self, e: PsiId) -> Option<String> {
        match self.ty(e) {
            "REFERENCE_EXPRESSION" => Some(self.referenced_name(e)),
            "DOT_QUALIFIED_EXPRESSION" => {
                let kids = self.kids_is(e, "KtExpression");
                let recv = self.fq_of(*kids.first()?)?;
                match kids.get(1) {
                    Some(&s) => Some(format!("{recv}.{}", self.fq_of(s)?)),
                    None => Some(recv),
                }
            }
            _ => None,
        }
    }

    // --- KtFile ---------------------------------------------------------------------------

    pub fn file_name(&self) -> String {
        self.f.path.rsplit(['/', '\\']).next().unwrap_or(self.f.path).to_string()
    }

    pub fn package_directive(&self) -> Option<PsiId> {
        self.child_ty(self.v.root(), "PACKAGE_DIRECTIVE")
    }

    /// `KtPackageDirective.fqName` (`""` for none).
    pub fn package_fq(&self, d: PsiId) -> String {
        self.child_is(d, "KtExpression").and_then(|e| self.fq_of(e)).unwrap_or_default()
    }

    pub fn import_list(&self) -> Option<PsiId> {
        self.child_ty(self.v.root(), "IMPORT_LIST")
    }

    pub fn import_directives(&self) -> Vec<PsiId> {
        self.import_list().map(|l| self.kids_is(l, "KtImportDirective")).unwrap_or_default()
    }

    // --- imports ---------------------------------------------------------------------------

    pub fn imported_reference(&self, d: PsiId) -> Option<PsiId> {
        self.child_is(d, "KtExpression")
    }

    pub fn imported_fq(&self, d: PsiId) -> Option<String> {
        self.imported_reference(d).and_then(|e| self.fq_of(e))
    }

    pub fn is_all_under(&self, d: PsiId) -> bool {
        self.has_child_ty(d, "MUL")
    }

    pub fn alias_name(&self, d: PsiId) -> Option<String> {
        let a = self.child_ty(d, "IMPORT_ALIAS")?;
        self.child_ty(a, "IDENTIFIER").map(|i| unquote(&self.text(i)))
    }

    pub fn path_str(&self, d: PsiId) -> Option<String> {
        let fq = self.imported_fq(d)?;
        Some(if self.is_all_under(d) { format!("{fq}.*") } else { fq })
    }

    pub fn import_path(&self, d: PsiId) -> Option<String> {
        let p = self.path_str(d)?;
        Some(match self.alias_name(d) {
            Some(a) => format!("{p} as {a}"),
            None => p,
        })
    }

    // --- declarations ----------------------------------------------------------------------

    pub fn declarations(&self, n: PsiId) -> Vec<PsiId> {
        if self.is(n, "KtClassOrObject") {
            return self.child_ty(n, "CLASS_BODY").map(|b| self.kids_is(b, "KtDeclaration")).unwrap_or_default();
        }
        if self.is(n, "KtScript") {
            return self.child_ty(n, "BLOCK").map(|b| self.kids_is(b, "KtDeclaration")).unwrap_or_default();
        }
        self.kids_is(n, "KtDeclaration")
    }

    pub fn modifier_list(&self, n: PsiId) -> Option<PsiId> {
        self.child_ty(n, "MODIFIER_LIST")
    }

    /// The annotation entries of a modifier list or annotated expression: its own and those of
    /// its `@[...]` groups, in order.
    pub fn entries_in(&self, l: PsiId) -> Vec<PsiId> {
        let mut out = Vec::new();
        for k in self.kids(l) {
            match self.ty(k) {
                "ANNOTATION_ENTRY" => out.push(k),
                "ANNOTATION" => out.extend(self.kids_is(k, "KtAnnotationEntry")),
                _ => {}
            }
        }
        out
    }

    pub fn annotation_entries(&self, n: PsiId) -> Vec<PsiId> {
        if self.is(n, "KtFile") {
            return self.child_ty(n, "FILE_ANNOTATION_LIST").map(|l| self.entries_in(l)).unwrap_or_default();
        }
        if self.is(n, "KtAnnotatedExpression") {
            return self.entries_in(n);
        }
        self.modifier_list(n).map(|l| self.entries_in(l)).unwrap_or_default()
    }

    /// `hasModifier(token)`: a child of the modifier list of that type.
    pub fn has_modifier(&self, n: PsiId, debug: &str) -> bool {
        self.modifier_list(n).is_some_and(|l| self.has_child_ty(l, debug))
    }

    /// The modifier keywords present, sorted by name.
    pub fn modifiers(&self, n: PsiId) -> Vec<&'static str> {
        let Some(l) = self.modifier_list(n) else { return Vec::new() };
        let mut out: Vec<&'static str> = self.kids(l).into_iter().filter(|&k| self.v.is_leaf(k) && self.v.element_type(k).info().modifier_keyword).map(|k| self.ty(k)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    pub fn visibility_modifier_type(&self, n: PsiId) -> Option<&'static str> {
        let l = self.modifier_list(n)?;
        self.kids(l).into_iter().map(|k| self.ty(k)).find(|t| matches!(*t, "public" | "private" | "protected" | "internal"))
    }

    pub fn name_identifier(&self, n: PsiId) -> Option<PsiId> {
        self.child_ty(n, "IDENTIFIER")
    }

    pub fn name(&self, n: PsiId) -> Option<String> {
        self.name_identifier(n).map(|i| unquote(&self.text(i)))
    }

    pub fn body(&self, n: PsiId) -> Option<PsiId> {
        self.child_ty(n, "CLASS_BODY")
    }

    pub fn value_parameter_list(&self, n: PsiId) -> Option<PsiId> {
        if self.is(n, "KtClassOrObject") {
            return self.child_ty(n, "PRIMARY_CONSTRUCTOR").and_then(|c| self.child_ty(c, "VALUE_PARAMETER_LIST"));
        }
        if self.is(n, "KtLambdaExpression") {
            return self.child_ty(n, "FUNCTION_LITERAL").and_then(|l| self.child_ty(l, "VALUE_PARAMETER_LIST"));
        }
        self.child_ty(n, "VALUE_PARAMETER_LIST")
    }

    pub fn value_parameters(&self, n: PsiId) -> Vec<PsiId> {
        self.value_parameter_list(n).map(|l| self.kids_is(l, "KtParameter")).unwrap_or_default()
    }

    /// A callable's declared type: the type reference after its `:`.
    pub fn type_reference(&self, n: PsiId) -> Option<PsiId> {
        if self.is(n, "KtCallableDeclaration") && !self.is(n, "KtParameter") {
            return self.after(n, "COLON", "KtTypeReference");
        }
        if self.is(n, "KtAnnotationEntry") || self.is(n, "KtSuperTypeCallEntry") {
            return self.child_ty(n, "CONSTRUCTOR_CALLEE").and_then(|c| self.child_is(c, "KtTypeReference"));
        }
        self.child_is(n, "KtTypeReference")
    }

    /// An extension's receiver type: the type reference before the name.
    pub fn receiver_type_reference(&self, n: PsiId) -> Option<PsiId> {
        if self.is(n, "KtParameter") || self.is(n, "KtFunctionLiteral") {
            return None;
        }
        let kids = self.kids(n);
        for (i, &k) in kids.iter().enumerate() {
            match self.ty(k) {
                "TYPE_REFERENCE" => {
                    let next = kids[i + 1..].iter().copied().find(|&x| !self.is_trivia(x));
                    return next.filter(|&x| self.ty(x) == "DOT").map(|_| k);
                }
                "IDENTIFIER" | "VALUE_PARAMETER_LIST" | "COLON" | "EQ" => return None,
                _ => {}
            }
        }
        None
    }

    pub fn is_trivia(&self, n: PsiId) -> bool {
        matches!(self.ty(n), "WHITE_SPACE" | "EOL_COMMENT" | "BLOCK_COMMENT" | "KDoc")
    }

    pub fn body_expression(&self, n: PsiId) -> Option<PsiId> {
        if self.is(n, "KtLambdaExpression") {
            return self.child_ty(n, "FUNCTION_LITERAL").and_then(|l| self.child_ty(l, "BLOCK"));
        }
        if self.is(n, "KtFunctionLiteral") {
            return self.child_ty(n, "BLOCK");
        }
        self.child_is(n, "KtExpression")
    }

    // --- expressions -----------------------------------------------------------------------

    /// The `KtExpression` children (receiver, selector, operands).
    pub fn exprs(&self, n: PsiId) -> Vec<PsiId> {
        self.kids_is(n, "KtExpression")
    }

    pub fn operation_reference(&self, n: PsiId) -> Option<PsiId> {
        self.child_ty(n, "OPERATION_REFERENCE")
    }

    pub fn operation_token(&self, n: PsiId) -> Option<&'static str> {
        self.operation_reference(n).and_then(|o| self.v.first_child(o)).map(|l| self.ty(l))
    }

    /// The expression of a container (`CONDITION`, `THEN`, `ELSE`) child.
    pub fn container_expr(&self, n: PsiId, debug: &str) -> Option<PsiId> {
        self.child_ty(n, debug).and_then(|c| self.child_is(c, "KtExpression"))
    }

    /// `KtPsiUtil.deparenthesize`.
    pub fn deparenthesize(&self, mut e: PsiId) -> Option<PsiId> {
        loop {
            let inner = match self.ty(e) {
                "PARENTHESIZED" | "LABELED_EXPRESSION" | "ANNOTATED_EXPRESSION" => self.child_is(e, "KtExpression"),
                _ => return Some(e),
            };
            e = inner?;
        }
    }

    pub fn call_value_arguments(&self, n: PsiId) -> Vec<PsiId> {
        let mut out: Vec<PsiId> = self.child_ty(n, "VALUE_ARGUMENT_LIST").map(|l| self.kids_is(l, "KtValueArgument")).unwrap_or_default();
        if self.is(n, "KtCallExpression") {
            out.extend(self.kids_is(n, "KtLambdaArgument"));
        }
        out
    }

    pub fn callee(&self, n: PsiId) -> Option<PsiId> {
        if self.is(n, "KtCallExpression") {
            return self.child_is(n, "KtExpression");
        }
        if self.is(n, "KtConstructorDelegationCall") {
            return self.child_ty(n, "CONSTRUCTOR_DELEGATION_REFERENCE");
        }
        self.child_ty(n, "CONSTRUCTOR_CALLEE")
    }

    pub fn type_arguments(&self, n: PsiId) -> Vec<PsiId> {
        let list = if self.is(n, "KtAnnotationEntry") {
            self.type_reference(n).and_then(|t| self.child_ty(t, "USER_TYPE")).and_then(|u| self.child_ty(u, "TYPE_ARGUMENT_LIST"))
        } else {
            self.child_ty(n, "TYPE_ARGUMENT_LIST")
        };
        list.map(|l| self.kids_is(l, "KtTypeProjection")).unwrap_or_default()
    }
}
