//! Node kinds of the Kotlin syntax tree, and the tree itself.
//!
//! The tree is five flat arrays in pre-order. A node is an index. Its children are the indices
//! after it, up to `end[node]`; the next sibling of a child `c` is `end[c]`. Nothing points at
//! anything, nothing is allocated per node, and a rule that wants "every `if` inside this function"
//! scans a slice of one-byte kinds.
//!
//! The kinds follow the Kotlin compiler's own element types, so a rule written against the
//! compiler's tree (as detekt's and lint's are) reads the same here.

use super::lexer::Lexed;
use super::token::{Soft, Tok, T};

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum K {
    Error = 0,
    File,
    FileAnnotationList,
    PackageDirective,
    ImportList,
    ImportDirective,
    // Declarations.
    Class,
    ObjectDeclaration,
    Fun,
    Property,
    DestructuringDeclaration,
    DestructuringEntry,
    TypeAlias,
    PrimaryConstructor,
    SecondaryConstructor,
    ConstructorDelegationCall,
    ClassInitializer,
    EnumEntry,
    PropertyAccessor,
    PropertyDelegate,
    ClassBody,
    Name,
    // Modifiers and annotations.
    ModifierList,
    AnnotationEntry,
    Annotation,
    ContextReceiverList,
    // Parameters.
    TypeParameterList,
    TypeParameter,
    TypeConstraintList,
    TypeConstraint,
    ValueParameterList,
    ValueParameter,
    // Supertypes.
    SuperTypeList,
    SuperTypeCallEntry,
    SuperTypeEntry,
    DelegatedSuperTypeEntry,
    // Types.
    TypeReference,
    UserType,
    NullableType,
    FunctionType,
    FunctionTypeReceiver,
    DynamicType,
    IntersectionType,
    TypeArgumentList,
    TypeProjection,
    // Statements and control flow. Everything from `Block` on can stand where an expression can.
    Block,
    If,
    Condition,
    Then,
    Else,
    When,
    WhenEntry,
    WhenConditionExpr,
    WhenConditionInRange,
    WhenConditionIsPattern,
    WhenGuard,
    For,
    While,
    DoWhile,
    LoopRange,
    Body,
    Try,
    Catch,
    Finally,
    Return,
    Throw,
    Break,
    Continue,
    // Expressions.
    Binary,
    BinaryWithType,
    IsExpr,
    Prefix,
    Postfix,
    Call,
    DotQualified,
    SafeQualified,
    ArrayAccess,
    Indices,
    ValueArgumentList,
    ValueArgument,
    ValueArgumentName,
    LambdaArgument,
    Lambda,
    Parenthesized,
    StringTemplate,
    LiteralStringEntry,
    EscapeStringEntry,
    ShortTemplateEntry,
    LongTemplateEntry,
    IntConst,
    FloatConst,
    BoolConst,
    CharConst,
    Null,
    NameRef,
    This,
    Super,
    ObjectLiteral,
    CallableRef,
    ClassLiteral,
    Labeled,
    Annotated,
    CollectionLiteral,
    /// The operator of a binary, prefix or postfix expression: `+`, `in`, `as`, an infix name.
    OperationRef,
    /// `@label` after `return`/`break`/`continue`/`this`/`super`, or `label@` before an expression.
    LabelQualifier,
    /// The `{ params -> body }` inside a `Lambda`.
    FunctionLiteral,
    /// `KtScript`: the one child of a `.kts` file after its package and imports (`parse_script`),
    /// holding a `Block` of the script's statements.
    Script,
    /// `KtScriptInitializer`: an expression statement at the top level of a script.
    ScriptInitializer,
    /// `companion { … }` in a class body (a Kotlin 2.3 preview): a modifier list and a `ClassBody`.
    CompanionBlock,
    /// `contract [ … ]` after a function's parameters (an experimental syntax).
    ContractEffectList,
    /// One effect in a `ContractEffectList`: an expression.
    ContractEffect,
}

pub const NO_NODE: u32 = u32::MAX;

/// A node while the parser is still building: post-order, so wrapping what was already parsed in
/// a new parent (`a` becoming `a + b`, becoming `(a + b).c`) is an append, never an insert.
#[derive(Clone, Copy)]
pub struct PNode {
    pub kind: K,
    pub tok_start: u32,
    pub tok_end: u32,
    /// Index of the first node of this node's subtree (itself, if it has no children).
    pub sub_start: u32,
}

#[derive(Default)]
pub struct Tree {
    pub kind: Vec<K>,
    pub tok_start: Vec<u32>,
    pub tok_end: Vec<u32>,
    /// One past the last descendant.
    pub end: Vec<u32>,
    pub parent: Vec<u32>,
    stack: Vec<u32>,
}

impl Tree {
    /// Turn the parser's post-order nodes into pre-order arrays, in one backward pass.
    ///
    /// A subtree is a contiguous run in both orders, and everything before it in post-order is
    /// also before it in pre-order; the only other nodes before it in pre-order are its
    /// ancestors. So a node's pre-order index is `sub_start + depth`, and the depth falls out of
    /// a stack of the ancestors still open while walking backward.
    pub fn build(&mut self, nodes: &[PNode]) {
        let n = nodes.len();
        self.kind.clear();
        self.kind.resize(n, K::Error);
        self.tok_start.clear();
        self.tok_start.resize(n, 0);
        self.tok_end.clear();
        self.tok_end.resize(n, 0);
        self.end.clear();
        self.end.resize(n, 0);
        self.parent.clear();
        self.parent.resize(n, NO_NODE);
        // The stack holds (sub_start of an open ancestor, its pre-order index) pairs, flattened.
        self.stack.clear();
        for i in (0..n).rev() {
            let node = nodes[i];
            while let Some(&top_start) = self.stack.last() {
                if top_start as usize > i {
                    self.stack.pop();
                    self.stack.pop();
                } else {
                    break;
                }
            }
            let depth = (self.stack.len() / 2) as u32;
            let pre = (node.sub_start + depth) as usize;
            let parent = if self.stack.is_empty() { NO_NODE } else { self.stack[self.stack.len() - 2] };
            self.kind[pre] = node.kind;
            self.tok_start[pre] = node.tok_start;
            self.tok_end[pre] = node.tok_end;
            self.end[pre] = (pre + (i - node.sub_start as usize) + 1) as u32;
            self.parent[pre] = parent;
            self.stack.push(pre as u32);
            self.stack.push(node.sub_start);
        }
    }

    #[inline]
    pub fn len(&self) -> u32 {
        self.kind.len() as u32
    }

    #[inline]
    pub fn children(&self, n: u32) -> Children<'_> {
        Children { tree: self, cur: n + 1, end: self.end[n as usize] }
    }

    #[inline]
    pub fn child(&self, n: u32, kind: K) -> Option<u32> {
        self.children(n).find(|&c| self.kind[c as usize] == kind)
    }

    #[inline]
    pub fn first_child(&self, n: u32) -> Option<u32> {
        if n + 1 < self.end[n as usize] {
            Some(n + 1)
        } else {
            None
        }
    }

    pub fn last_child(&self, n: u32) -> Option<u32> {
        self.children(n).last()
    }

    #[inline]
    pub fn k(&self, n: u32) -> K {
        self.kind[n as usize]
    }

    #[inline]
    pub fn parent_of(&self, n: u32) -> Option<u32> {
        let p = self.parent[n as usize];
        if p == NO_NODE {
            None
        } else {
            Some(p)
        }
    }

    /// The nearest ancestor of one of the given kinds.
    pub fn ancestor(&self, n: u32, kinds: &[K]) -> Option<u32> {
        let mut p = self.parent[n as usize];
        while p != NO_NODE {
            if kinds.contains(&self.kind[p as usize]) {
                return Some(p);
            }
            p = self.parent[p as usize];
        }
        None
    }

    /// All descendants of `n`, as a range of node indices.
    #[inline]
    pub fn descendants(&self, n: u32) -> std::ops::Range<u32> {
        n + 1..self.end[n as usize]
    }
}

pub struct Children<'a> {
    tree: &'a Tree,
    cur: u32,
    end: u32,
}

impl Iterator for Children<'_> {
    type Item = u32;
    #[inline]
    fn next(&mut self) -> Option<u32> {
        if self.cur >= self.end {
            return None;
        }
        let c = self.cur;
        self.cur = self.tree.end[c as usize];
        Some(c)
    }
}

/// One parsed Kotlin file, as a rule sees it.
pub struct KtFile<'a> {
    /// Path relative to the project root, with `/` separators.
    pub path: &'a str,
    pub src: &'a [u8],
    /// `src` validated as UTF-8 once up front so `text_str` slices in O(1) instead of re-validating.
    pub utf8: Option<&'a str>,
    pub lexed: &'a Lexed,
    pub tree: &'a Tree,
    /// The project root, absolute (`path` is relative to it); empty when not known.
    pub root: &'a str,
    /// A Kotlin script (`.kts`): its statements are the file's top level.
    pub script: bool,
    /// The file's import directives and name index, read the first time something asks.
    pub imports: std::sync::OnceLock<crate::rules::android::ImportTable>,
}

impl<'a> KtFile<'a> {
    /// A file of a project whose root is not known, not a script.
    pub fn new(path: &'a str, src: &'a [u8], lexed: &'a Lexed, tree: &'a Tree) -> KtFile<'a> {
        Self::with_root(path, src, lexed, tree, "", false)
    }

    pub fn with_root(path: &'a str, src: &'a [u8], lexed: &'a Lexed, tree: &'a Tree, root: &'a str, script: bool) -> KtFile<'a> {
        KtFile { path, src, utf8: std::str::from_utf8(src).ok(), lexed, tree, root, script, imports: Default::default() }
    }

    /// The file's import table and name index (`android::imports` / `android::imported`).
    #[inline]
    pub fn import_index(&self) -> &crate::rules::android::ImportTable {
        self.imports.get_or_init(|| crate::rules::android::read_imports(self))
    }

    /// The file's imports (`android::imports`), read once: checks ask for them at every node.
    #[inline]
    pub fn import_table(&self) -> &[crate::rules::android::ImportSpan] {
        &self.import_index().spans
    }

    /// The file's absolute path, if the root is known.
    pub fn abs_path(&self) -> String {
        if self.root.is_empty() {
            self.path.to_string()
        } else {
            format!("{}/{}", self.root.trim_end_matches('/'), self.path)
        }
    }

    #[inline]
    pub fn toks(&self) -> &'a [Tok] {
        &self.lexed.toks
    }

    #[inline]
    pub fn tok(&self, i: u32) -> Tok {
        self.lexed.toks[i as usize]
    }

    /// First and last token of a node. A node that consumed nothing has an empty range.
    #[inline]
    pub fn tok_range(&self, n: u32) -> std::ops::Range<u32> {
        self.tree.tok_start[n as usize]..self.tree.tok_end[n as usize]
    }

    #[inline]
    pub fn first_tok(&self, n: u32) -> Tok {
        self.tok(self.tree.tok_start[n as usize])
    }

    /// Byte range of a node in the source.
    #[inline]
    pub fn span(&self, n: u32) -> (u32, u32) {
        let (s, e) = (self.tree.tok_start[n as usize], self.tree.tok_end[n as usize]);
        if e <= s {
            let off = self.tok(s.min(self.lexed.toks.len() as u32 - 1)).start;
            return (off, off);
        }
        (self.tok(s).start, self.tok(e - 1).end)
    }

    #[inline]
    pub fn text(&self, n: u32) -> &'a [u8] {
        let (s, e) = self.span(n);
        &self.src[s as usize..e as usize]
    }

    #[inline]
    pub fn text_str(&self, n: u32) -> &'a str {
        let (s, e) = self.span(n);
        if let Some(u) = self.utf8 {
            if let Some(sub) = u.get(s as usize..e as usize) {
                return sub;
            }
        }
        std::str::from_utf8(&self.src[s as usize..e as usize]).unwrap_or("")
    }

    #[inline]
    pub fn tok_text(&self, i: u32) -> &'a [u8] {
        self.tok(i).text(self.src)
    }

    #[inline]
    pub fn start_line(&self, n: u32) -> u32 {
        self.lexed.line_of(self.span(n).0)
    }

    #[inline]
    pub fn end_line(&self, n: u32) -> u32 {
        let (s, e) = self.span(n);
        self.lexed.line_of(if e > s { e - 1 } else { s })
    }

    /// The name of a declaration (the text of its `Name` child), without backticks.
    pub fn name(&self, decl: u32) -> Option<&'a [u8]> {
        let n = self.tree.child(decl, K::Name)?;
        let t = self.text(n);
        if t.len() >= 2 && t[0] == b'`' {
            Some(&t[1..t.len() - 1])
        } else {
            Some(t)
        }
    }

    pub fn name_node(&self, decl: u32) -> Option<u32> {
        self.tree.child(decl, K::Name)
    }

    /// Whether a declaration carries a modifier keyword.
    pub fn has_modifier(&self, decl: u32, m: Soft) -> bool {
        let Some(list) = self.tree.child(decl, K::ModifierList) else { return false };
        self.modifier_list_has(list, m)
    }

    pub fn modifier_list_has(&self, list: u32, m: Soft) -> bool {
        // The modifier keywords are the list's own tokens: those not inside an annotation.
        let mut t = self.tree.tok_start[list as usize];
        let end = self.tree.tok_end[list as usize];
        let mut kids = self.tree.children(list);
        let mut next_kid = kids.next();
        while t < end {
            if let Some(kid) = next_kid {
                if t >= self.tree.tok_start[kid as usize] {
                    t = self.tree.tok_end[kid as usize].max(t + 1);
                    next_kid = kids.next();
                    continue;
                }
            }
            if self.tok(t).soft() == m {
                return true;
            }
            t += 1;
        }
        false
    }

    /// The annotation entries on a declaration (or on anything with a modifier list):
    /// `KtModifierList.annotationEntries`, the list's own entries and those of its `@[…]`
    /// annotations, in source order. (Not an annotation inside another's arguments or type
    /// arguments.)
    pub fn annotations(&self, decl: u32) -> impl Iterator<Item = u32> + '_ {
        let tree = self.tree;
        let range = match tree.child(decl, K::ModifierList) {
            Some(l) => tree.descendants(l),
            None => 0..0,
        };
        range.filter(move |&n| {
            tree.k(n) == K::AnnotationEntry
                && tree.parent_of(n).map_or(false, |p| {
                    tree.k(p) == K::ModifierList || (tree.k(p) == K::Annotation && tree.parent_of(p).map_or(false, |l| tree.k(l) == K::ModifierList))
                })
        })
    }

    /// The simple name an annotation entry names (`KtAnnotationEntry.shortName`): `Composable`
    /// for `@androidx.compose.Composable(…)`, `Other` for `@Other<JvmStatic>`.
    pub fn annotation_name(&self, entry: u32) -> &'a [u8] {
        // The callee's user type; its own name reference is the last segment's.
        let tree = self.tree;
        let name = tree
            .child(entry, K::TypeReference)
            .and_then(|ty| tree.child(ty, K::UserType))
            .and_then(|ut| tree.child(ut, K::NameRef));
        name.map_or(b"" as &[u8], |n| self.text(n))
    }

    pub fn has_annotation(&self, decl: u32, names: &[&[u8]]) -> bool {
        self.annotations(decl).any(|a| names.contains(&self.annotation_name(a)))
    }

    /// The first token of a given kind among a node's own tokens (not inside its children).
    pub fn own_token(&self, n: u32, kind: T) -> Option<u32> {
        let mut t = self.tree.tok_start[n as usize];
        let end = self.tree.tok_end[n as usize];
        let mut kids = self.tree.children(n);
        let mut next_kid = kids.next();
        while t < end {
            if let Some(kid) = next_kid {
                if t >= self.tree.tok_start[kid as usize] {
                    let ke = self.tree.tok_end[kid as usize];
                    next_kid = kids.next();
                    if ke > t {
                        t = ke;
                    }
                    continue;
                }
            }
            if self.tok(t).kind == kind {
                return Some(t);
            }
            t += 1;
        }
        None
    }

    /// The operator token of a `Binary`, `BinaryWithType`, `IsExpr`, `Prefix` or `Postfix`.
    pub fn op(&self, n: u32) -> Option<Tok> {
        let r = self.tree.child(n, K::OperationRef)?;
        Some(self.first_tok(r))
    }

    /// The operator's kind, or `T::Eof` if the node has none.
    pub fn op_kind(&self, n: u32) -> T {
        self.op(n).map(|t| t.kind).unwrap_or(T::Eof)
    }

    /// The operator's text: `+`, `in`, or the name of an infix function.
    pub fn op_text(&self, n: u32) -> &'a [u8] {
        self.op(n).map(|t| t.text(self.src)).unwrap_or(b"")
    }
}

/// The tree as `greenlight dump` prints it: a node per line, indented two spaces per level, with its
/// kind, `line:column` and its first 60 characters (line breaks as spaces) in Rust's debug quotes.
pub fn dump(f: &KtFile) -> String {
    let mut out = String::new();
    if f.tree.len() > 0 {
        dump_node(f, 0, 0, &mut out);
    }
    out
}

fn dump_node(f: &KtFile, n: u32, depth: usize, out: &mut String) {
    use std::fmt::Write;
    for _ in 0..depth {
        out.push_str("  ");
    }
    let short: String = f.text_str(n).chars().take(60).map(|c| if c == '\n' { ' ' } else { c }).collect();
    let (line, col) = f.lexed.line_col(f.src, f.span(n).0);
    let _ = writeln!(out, "{:?} {}:{} {:?}", f.tree.k(n), line, col, short);
    for c in f.tree.children(n) {
        dump_node(f, c, depth + 1, out);
    }
}
