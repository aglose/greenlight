//! Building a `PsiView`: the compiler-shaped tree of `rules::ktlint::psi_ast` (traced to
//! greenlight's own nodes and tokens), with each element's `IElementType` and PSI class, per
//! compiler generation. Owner: P-psi.
//!
//! The typing is checked element by element against the real compilers
//! (`tests/fixtures/rulesrc/walk/*/*.walk`, written by `tools/rulesrc/psi-walk.sh`): element
//! type, class and range of every element, leaves included.
//!
//! detekt 1.23.8's compiler (Kotlin 2.0) differs from 2.x's in two places greenlight's tree
//! follows 2.x in (`tree-vs-psi`, measured on 576 files):
//! - a getter's empty `()` is no `VALUE_PARAMETER_LIST`: `LPAR` and `RPAR` are the accessor's;
//!   a setter's list holds its parameter only (`LPAR`, white space and comments around it, and
//!   `RPAR` are the accessor's);
//! - `context(…)` is not in the modifier list (`CONTEXT_RECEIVER_LIST` is the declaration's own
//!   child, the modifier list of the other modifiers, if any, follows it);
//! - `$$"…"` has no `STRING_INTERPOLATION_PREFIX` element (the prefix is a leaf of the
//!   template), and its literal entries are cut differently around a `$`: a 1.x view of a file
//!   with such a `$` is not built (the file is skipped, as one with errors), nor is one with `$$`
//!   in a literal entry.

use super::classes::{self, PsiClass};
use super::tokens::{self, kt, ElementType, Holder};
use super::doc;
use super::PsiId;
use crate::kotlin::{KtFile, K, T};
use crate::rules::ktlint::psi_ast::{self, et, Ast, Et, Node, NONE};
use crate::rulesrc::spec::ApiGen;
use std::sync::OnceLock;

/// Whether the generation's compiler fails to parse a file greenlight's parser read without
/// error. `ktlint::compiler_rejects` is ktlint's compiler (Kotlin 2.2); detekt 2.x's parser
/// also reads `companion { }` blocks (`tests/rulesrc/members/companion_block.members` has
/// `errors=false`; its 1.23.8 walk golden `errors=true`). The other cases are the same in both.
pub(super) fn rejects(f: &KtFile, gen: ApiGen) -> bool {
    if !crate::rules::ktlint::compiler_rejects(f) {
        return false;
    }
    if gen == ApiGen::V1 || !f.tree.kind.contains(&K::CompanionBlock) {
        return true;
    }
    rejects_besides_companion_blocks(f)
}

/// `ktlint::compiler_rejects` without its `companion { }` case (kept in step with it).
fn rejects_besides_companion_blocks(f: &KtFile) -> bool {
    use crate::kotlin::token::CommentKind;
    for t in f.lexed.toks.iter() {
        if t.kind == T::Unknown || (t.kind == T::CloseQuote && t.start == t.end) {
            return true;
        }
    }
    for c in f.lexed.comments.iter() {
        if c.kind == CommentKind::Shebang && c.end as usize == f.src.len() {
            return true;
        }
        if matches!(c.kind, CommentKind::Block | CommentKind::KDoc) {
            let text = &f.src[c.start as usize..c.end as usize];
            if text.len() < 4 || !text.ends_with(b"*/") {
                return true;
            }
            if c.kind == CommentKind::KDoc && crate::kotlin::kdoc::has_link_error(f.src, c.start, c.end) {
                return true;
            }
        }
    }
    let tree = f.tree;
    let script = f.script || f.path.ends_with(".kts");
    for n in 0..tree.len() {
        let (s, e) = (tree.tok_start[n as usize], tree.tok_end[n as usize]);
        match tree.k(n) {
            K::DestructuringDeclaration => {
                if !script && tree.parent_of(n) == Some(0) {
                    return true;
                }
                if (s..e).take(3).any(|t| f.tok(t).kind == T::LBracket) {
                    return true;
                }
            }
            K::ContextReceiverList => {
                if e >= s + 3 && f.tok(e - 2).kind == T::LPar && f.tok(e - 1).kind == T::RPar {
                    return true;
                }
            }
            K::AnnotationEntry | K::Annotation if tree.parent_of(n).is_some_and(|p| tree.k(p) == K::FileAnnotationList) => {
                let file = s + 2 < e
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

pub(super) struct Built {
    pub ast: Ast,
    pub types: Vec<ElementType>,
    pub classes: Vec<PsiClass>,
    pub k_of: Vec<u32>,
    pub of_k: Vec<PsiId>,
}

/// The typed tree of a file without syntax errors; `None` where the generation's compiler is
/// not modelled exactly (a 1.x `$$` string with a `$` in it; a 1.x file that starts with a byte
/// order mark: detekt 1.23.8's CLI hands the compiler the text with the mark in it, which is a
/// bad character before `package` -- the file has no package, `.Bom.kt` is the baseline
/// signature the real detekt makes -- where 2.x strips it).
pub(super) fn build(f: &KtFile, gen: ApiGen) -> Option<Built> {
    if gen == ApiGen::V1 && (f.src.starts_with(&[0xEF, 0xBB, 0xBF]) || v1_context_parameters(f)) {
        return None;
    }
    let t = psi_ast::build_traced(f);
    let (ast, k_of, tok_of) = (t.ast, t.k_of, t.tok_of);
    let (drop, hoist) = if gen == ApiGen::V1 { v1_dropped(f, &ast)? } else { (vec![false; ast.len() as usize], vec![None; ast.len() as usize]) };
    let types: Vec<ElementType> = (0..ast.len()).map(|i| type_of(f, &ast, &tok_of, i, gen)).collect();
    // Doc comments: their insides as the compiler's KDoc lexer and parser make them.
    let mut docs = std::collections::HashMap::new();
    for i in 0..ast.len() {
        if ast.ty(i) == et::KDOC {
            let o = ast.n[i as usize];
            docs.insert(i, doc::tree(f.src, o.start, o.end, gen)?);
        }
    }
    let (ast, k_of, types) = rebuild(&ast, &k_of, &types, &drop, &hoist, &docs);
    let classes = types.iter().map(|&ty| class_of(ty, gen)).collect();
    let mut of_k = vec![NONE; f.tree.len() as usize];
    for (i, &k) in k_of.iter().enumerate() {
        if k != NONE && (k as usize) < of_k.len() {
            of_k[k as usize] = i as u32;
        }
    }
    Some(Built { ast, types, classes, k_of, of_k })
}

/// A `context(name: Type)` list: Kotlin 2.2's syntax, which detekt 1.23.8's compiler (2.0) reads
/// as a list of types with an error in it, and signs (`Entity.from(function)`) without the list.
/// Not modelled for 1.x.
fn v1_context_parameters(f: &KtFile) -> bool {
    let tree = f.tree;
    (0..tree.len()).any(|n| tree.k(n) == K::ContextReceiverList && (tree.tok_start[n as usize]..tree.tok_end[n as usize]).any(|t| f.tok(t).kind == T::Colon))
}

/// The 1.x switches: which nodes of the 2.x-shaped tree 1.x's compiler has no element for
/// (their children become their parent's). `None`: the file is not modelled.
fn v1_dropped(f: &KtFile, a: &Ast) -> Option<(Vec<bool>, Vec<Option<(usize, usize)>>)> {
    let mut drop = vec![false; a.len() as usize];
    let mut hoist: Vec<Option<(usize, usize)>> = vec![None; a.len() as usize];
    for i in 0..a.len() {
        match a.ty(i) {
            // A getter's `()`: no parameter list in 1.x.
            et::VALUE_PARAMETER_LIST if a.parent(i).is_some_and(|p| a.ty(p) == et::PROPERTY_ACCESSOR) => {
                let empty = a.children(i).all(|c| a.is_leaf(c) && a.ty(c) != K::ValueParameter as Et);
                let getter = a.parent(i).and_then(|p| a.children(p).find(|&c| a.is_leaf(c) && a.text(f, c) == b"get")).is_some();
                if empty && getter {
                    drop[i as usize] = true;
                } else if !empty {
                    let kids: Vec<u32> = a.children(i).collect();
                    let lo = kids.iter().position(|&c| a.ty(c) == et::VALUE_PARAMETER);
                    let hi = kids.iter().rposition(|&c| a.ty(c) == et::VALUE_PARAMETER);
                    hoist[i as usize] = lo.zip(hi);
                }
            }
            // `context(A) public fun f()`: the context receivers are not in the modifier list in
            // 1.x (they are the declaration's own child, and the modifier list, if any, follows).
            et::MODIFIER_LIST if a.children(i).any(|c| a.ty(c) == et::CONTEXT_RECEIVER_LIST) => {
                let kids: Vec<u32> = a.children(i).collect();
                if a.ty(kids[0]) != et::CONTEXT_RECEIVER_LIST || kids.iter().filter(|&&c| a.ty(c) == et::CONTEXT_RECEIVER_LIST).count() != 1 {
                    return None;
                }
                let trivia = |c: u32| matches!(a.ty(c), et::WHITE_SPACE | et::EOL_COMMENT | et::BLOCK_COMMENT);
                match kids.iter().rposition(|&c| !trivia(c)).filter(|&hi| hi > 0) {
                    None => drop[i as usize] = true,
                    Some(hi) => {
                        let lo = (1..=hi).find(|&k| !trivia(kids[k])).unwrap();
                        hoist[i as usize] = Some((lo, hi));
                    }
                }
            }
            // `$$` in a literal is cut differently in 1.x: not modelled.
            et::LITERAL_STRING_TEMPLATE_ENTRY if a.text(f, i).windows(2).any(|w| w == b"$$") => return None,
            et::STRING_INTERPOLATION_PREFIX => {
                // A `$` in the template's literal text is lexed differently: not modelled.
                let tmpl = a.parent(i)?;
                let dollar = a.children(tmpl).any(|c| a.ty(c) == et::LITERAL_STRING_TEMPLATE_ENTRY && a.text(f, c).contains(&b'$'));
                if dollar {
                    return None;
                }
                drop[i as usize] = true;
            }
            _ => {}
        }
    }
    Some((drop, hoist))
}

/// The tree renumbered in document order: without the `drop`ped nodes (their children take
/// their place), and with each doc comment's children replaced by its `docs` subtree.
fn rebuild(a: &Ast, k_of: &[u32], types: &[ElementType], drop: &[bool], hoist: &[Option<(usize, usize)>], docs: &std::collections::HashMap<u32, Vec<doc::Sub>>) -> (Ast, Vec<u32>, Vec<ElementType>) {
    let mut out = Out { ast: Ast { n: Vec::with_capacity(a.n.len()) }, k_of: Vec::with_capacity(a.n.len()), types: Vec::with_capacity(a.n.len()) };
    // (old node, new parent), children pushed in reverse so they come out in order. A `hoisted`
    // list is `(old list, parent)` with its parameter's span: only the children from the first
    // parameter to the last are the new list's.
    let mut stack = vec![(0u32, NONE, None::<(usize, usize)>)];
    while let Some((old, parent, span)) = stack.pop() {
        if let Some((lo, hi)) = span {
            let kids: Vec<u32> = a.children(old).collect();
            let o = a.n[old as usize];
            let id = out.push(parent, a.n[kids[lo] as usize].start, a.n[kids[hi] as usize].end, o.ty, types[old as usize], k_of[old as usize]);
            for &c in kids[lo..=hi].iter().rev() {
                stack.push((c, id, None));
            }
            continue;
        }
        if drop[old as usize] {
            for c in a.children(old).collect::<Vec<_>>().into_iter().rev() {
                stack.push((c, parent, None));
            }
            continue;
        }
        if let Some((lo, hi)) = hoist[old as usize] {
            let kids: Vec<u32> = a.children(old).collect();
            for &c in kids[hi + 1..].iter().rev() {
                stack.push((c, parent, None));
            }
            stack.push((old, parent, Some((lo, hi))));
            for &c in kids[..lo].iter().rev() {
                stack.push((c, parent, None));
            }
            continue;
        }
        let o = a.n[old as usize];
        let id = out.push(parent, o.start, o.end, o.ty, types[old as usize], k_of[old as usize]);
        if let Some(subs) = docs.get(&old) {
            for s in subs {
                out.sub(id, s);
            }
            continue;
        }
        for c in a.children(old).collect::<Vec<_>>().into_iter().rev() {
            stack.push((c, id, None));
        }
    }
    (out.ast, out.k_of, out.types)
}

struct Out {
    ast: Ast,
    k_of: Vec<u32>,
    types: Vec<ElementType>,
}

impl Out {
    /// Append a node as the last child of `parent`.
    fn push(&mut self, parent: u32, start: u32, end: u32, ty: Et, t: ElementType, k: u32) -> u32 {
        let id = self.ast.n.len() as u32;
        let prev = if parent == NONE { NONE } else { self.ast.n[parent as usize].last };
        self.ast.n.push(Node { parent, first: NONE, last: NONE, next: NONE, prev, start, end, ty });
        if parent != NONE {
            if prev == NONE {
                self.ast.n[parent as usize].first = id;
            } else {
                self.ast.n[prev as usize].next = id;
            }
            self.ast.n[parent as usize].last = id;
        }
        self.k_of.push(k);
        self.types.push(t);
        id
    }

    /// Append a doc comment's subtree.
    fn sub(&mut self, parent: u32, s: &doc::Sub) {
        let leaf = !s.ty.info().composite;
        let et = if s.ty == kt("WHITE_SPACE") {
            et::WHITE_SPACE
        } else if leaf {
            et::KDOC_TOKEN
        } else {
            et::KDOC
        };
        let id = self.push(parent, s.start, s.end, et, s.ty, NONE);
        for c in &s.kids {
            self.sub(id, c);
        }
    }
}

/// The element type of node `i`.
fn type_of(f: &KtFile, a: &Ast, tok_of: &[u32], i: u32, gen: ApiGen) -> ElementType {
    use std::sync::atomic::{AtomicU16, Ordering::Relaxed};
    static BY_ET: [AtomicU16; 512] = [const { AtomicU16::new(u16::MAX) }; 512];
    static BY_TOK: [AtomicU16; 256] = [const { AtomicU16::new(u16::MAX) }; 256];
    let ty = a.ty(i);
    let slot = if ty < et::WHITE_SPACE || matches!(ty, et::WHITE_SPACE | et::EOL_COMMENT | et::BLOCK_COMMENT | et::SHEBANG_COMMENT | et::KDOC_START | et::KDOC_END | et::KDOC_LEADING_ASTERISK | et::KDOC_TOKEN | et::IDENTIFIER) {
        Some(&BY_ET[ty as usize + 256 * (gen == ApiGen::V2) as usize])
    } else {
        let t = tok_of.get(i as usize).copied().unwrap_or(NONE);
        if t == NONE { None } else {
            let k = f.tok(t).kind;
            (!matches!(k, T::Ident | T::OpenQuote) && token(k).is_some()).then(|| &BY_TOK[k as usize])
        }
    };
    let Some(slot) = slot else { return type_of_slow(f, a, tok_of, i, gen) };
    let v = slot.load(Relaxed);
    if v != u16::MAX { return ElementType(v); }
    let r = type_of_slow(f, a, tok_of, i, gen);
    slot.store(r.0, Relaxed);
    r
}

fn type_of_slow(f: &KtFile, a: &Ast, tok_of: &[u32], i: u32, gen: ApiGen) -> ElementType {
    let ty = a.ty(i);
    let leafy = ty >= et::WHITE_SPACE;
    if !leafy {
        // A composite (an empty one included: `IMPORT_LIST` of a file without imports).
        let name = match ty {
            et::KDOC => return kt("DOC_COMMENT"),
            t if t == K::ContextReceiverList as Et && gen == ApiGen::V2 => "CONTEXT_PARAMETER_LIST",
            t => psi_ast::name(t),
        };
        return tokens::composite(name).unwrap_or(ElementType::UNKNOWN);
    }
    match ty {
        et::WHITE_SPACE => return kt("WHITE_SPACE"),
        et::EOL_COMMENT => return kt("EOL_COMMENT"),
        et::BLOCK_COMMENT => return kt("BLOCK_COMMENT"),
        et::SHEBANG_COMMENT => return kt("SHEBANG_COMMENT"),
        et::KDOC_START => return kdoc("START"),
        et::KDOC_END => return kdoc("END"),
        et::KDOC_LEADING_ASTERISK => return kdoc("LEADING_ASTERISK"),
        et::KDOC_TOKEN => return kdoc("TEXT"),
        _ => {}
    }
    let t = tok_of.get(i as usize).copied().unwrap_or(NONE);
    if t == NONE {
        return ElementType::UNKNOWN;
    }
    let tok = f.tok(t);
    let text = a.text(f, i);
    let s = std::str::from_utf8(text).unwrap_or("");
    match tok.kind {
        T::Ident => match ty {
            et::IDENTIFIER => kt("IDENTIFIER"),
            _ => tokens::keyword(s).unwrap_or_else(|| kt("IDENTIFIER")),
        },
        T::OpenQuote if text.first() == Some(&b'$') => kt("INTERPOLATION_PREFIX"),
        kind => token(kind).map(kt).or_else(|| tokens::keyword(s)).unwrap_or(ElementType::UNKNOWN),
    }
}

fn kdoc(field: &str) -> ElementType {
    tokens::by_field(Holder::KDocTokens, field).unwrap_or(ElementType::UNKNOWN)
}

/// The `KtTokens` field of a token kind that is not a keyword.
fn token(k: T) -> Option<&'static str> {
    Some(match k {
        T::Unknown => return None,
        T::IntLit => "INTEGER_LITERAL",
        T::FloatLit => "FLOAT_LITERAL",
        T::CharLit => "CHARACTER_LITERAL",
        T::OpenQuote => "OPEN_QUOTE",
        T::CloseQuote => "CLOSING_QUOTE",
        T::StrPart => "REGULAR_STRING_PART",
        T::StrEscape => "ESCAPE_SEQUENCE",
        T::ShortTemplate => "SHORT_TEMPLATE_ENTRY_START",
        T::LongTemplateStart => "LONG_TEMPLATE_ENTRY_START",
        T::LongTemplateEnd => "LONG_TEMPLATE_ENTRY_END",
        T::LPar => "LPAR",
        T::RPar => "RPAR",
        T::LBracket => "LBRACKET",
        T::RBracket => "RBRACKET",
        T::LBrace => "LBRACE",
        T::RBrace => "RBRACE",
        T::Comma => "COMMA",
        T::Semi => "SEMICOLON",
        T::Colon => "COLON",
        T::ColonColon => "COLONCOLON",
        T::Dot => "DOT",
        T::Range => "RANGE",
        T::RangeUntil => "RANGE_UNTIL",
        T::SafeAccess => "SAFE_ACCESS",
        T::Elvis => "ELVIS",
        T::Quest => "QUEST",
        T::Excl => "EXCL",
        T::ExclExcl => "EXCLEXCL",
        T::Eq => "EQ",
        T::EqEq => "EQEQ",
        T::EqEqEq => "EQEQEQ",
        T::ExclEq => "EXCLEQ",
        T::ExclEqEq => "EXCLEQEQEQ",
        T::Lt => "LT",
        T::Gt => "GT",
        T::LtEq => "LTEQ",
        T::GtEq => "GTEQ",
        T::Plus => "PLUS",
        T::Minus => "MINUS",
        T::Mul => "MUL",
        T::Div => "DIV",
        T::Perc => "PERC",
        T::PlusPlus => "PLUSPLUS",
        T::MinusMinus => "MINUSMINUS",
        T::PlusEq => "PLUSEQ",
        T::MinusEq => "MINUSEQ",
        T::MulEq => "MULTEQ",
        T::DivEq => "DIVEQ",
        T::PercEq => "PERCEQ",
        T::AndAnd => "ANDAND",
        T::OrOr => "OROR",
        T::And => "AND",
        T::Arrow => "ARROW",
        T::DoubleArrow => "DOUBLE_ARROW",
        T::At => "AT",
        T::Hash => "HASH",
        T::NotIn => "NOT_IN",
        T::NotIs => "NOT_IS",
        T::AsSafe => "AS_SAFE",
        T::DoubleSemi => "DOUBLE_SEMICOLON",
        _ => return None,
    })
}

/// The PSI class of an element of a type.
fn class_of(ty: ElementType, gen: ApiGen) -> PsiClass {
    static T: OnceLock<[Vec<PsiClass>; 2]> = OnceLock::new();
    let t = T.get_or_init(|| [ApiGen::V1, ApiGen::V2].map(|g| (0..super::gen::ELEMENT_TYPES.len()).map(|i| class_of_slow(ElementType(i as u16), g)).collect()));
    t[(gen == ApiGen::V2) as usize].get(ty.0 as usize).copied().unwrap_or(PsiClass::PSI_ELEMENT)
}

fn class_of_slow(ty: ElementType, gen: ApiGen) -> PsiClass {
    let info = ty.info();
    let name = if !info.composite {
        match info.field {
            "WHITE_SPACE" => "PsiWhiteSpaceImpl",
            "EOL_COMMENT" | "BLOCK_COMMENT" | "SHEBANG_COMMENT" => "PsiCommentImpl",
            _ => "LeafPsiElement",
        }
    } else {
        composite_class(info.debug, gen)
    };
    class(name)
}

fn class(name: &str) -> PsiClass {
    static CACHE: OnceLock<std::collections::HashMap<&'static str, PsiClass>> = OnceLock::new();
    let m = CACHE.get_or_init(|| {
        let mut m = std::collections::HashMap::new();
        for (i, c) in super::gen::CLASSES.iter().enumerate() {
            m.insert(c.name, PsiClass(i as u16));
        }
        m
    });
    m.get(name).copied().unwrap_or(PsiClass::PSI_ELEMENT)
}

/// The class of a composite element type (one class per type in both compilers, but for the
/// constant expressions and the container nodes, which share theirs).
fn composite_class(debug: &str, _gen: ApiGen) -> &'static str {
    match debug {
        "kotlin.FILE" => "KtFile",
        "PACKAGE_DIRECTIVE" => "KtPackageDirective",
        "IMPORT_LIST" => "KtImportList",
        "IMPORT_DIRECTIVE" => "KtImportDirective",
        "IMPORT_ALIAS" => "KtImportAlias",
        "FILE_ANNOTATION_LIST" => "KtFileAnnotationList",
        "CLASS" => "KtClass",
        "ENUM_ENTRY" => "KtEnumEntry",
        "OBJECT_DECLARATION" => "KtObjectDeclaration",
        "FUN" => "KtNamedFunction",
        "PROPERTY" => "KtProperty",
        "DESTRUCTURING_DECLARATION" => "KtDestructuringDeclaration",
        "DESTRUCTURING_DECLARATION_ENTRY" => "KtDestructuringDeclarationEntry",
        "TYPEALIAS" => "KtTypeAlias",
        "PRIMARY_CONSTRUCTOR" => "KtPrimaryConstructor",
        "SECONDARY_CONSTRUCTOR" => "KtSecondaryConstructor",
        "CONSTRUCTOR_DELEGATION_CALL" => "KtConstructorDelegationCall",
        "CONSTRUCTOR_DELEGATION_REFERENCE" => "KtConstructorDelegationReferenceExpression",
        "CLASS_INITIALIZER" => "KtClassInitializer",
        "PROPERTY_ACCESSOR" => "KtPropertyAccessor",
        "PROPERTY_DELEGATE" => "KtPropertyDelegate",
        "CLASS_BODY" => "KtClassBody",
        "MODIFIER_LIST" => "KtDeclarationModifierList",
        "ANNOTATION_ENTRY" => "KtAnnotationEntry",
        "ANNOTATION" => "KtAnnotation",
        "ANNOTATION_TARGET" => "KtAnnotationUseSiteTarget",
        "CONTEXT_RECEIVER_LIST" | "CONTEXT_PARAMETER_LIST" => "KtContextReceiverList",
        "CONTEXT_RECEIVER" => "KtContextReceiver",
        "TYPE_PARAMETER_LIST" => "KtTypeParameterList",
        "TYPE_PARAMETER" => "KtTypeParameter",
        "TYPE_CONSTRAINT_LIST" => "KtTypeConstraintList",
        "TYPE_CONSTRAINT" => "KtTypeConstraint",
        "VALUE_PARAMETER_LIST" => "KtParameterList",
        "VALUE_PARAMETER" => "KtParameter",
        "SUPER_TYPE_LIST" => "KtSuperTypeList",
        "SUPER_TYPE_CALL_ENTRY" => "KtSuperTypeCallEntry",
        "SUPER_TYPE_ENTRY" => "KtSuperTypeEntry",
        "DELEGATED_SUPER_TYPE_ENTRY" => "KtDelegatedSuperTypeEntry",
        "CONSTRUCTOR_CALLEE" => "KtConstructorCalleeExpression",
        "INITIALIZER_LIST" => "KtInitializerList",
        "ENUM_ENTRY_SUPERCLASS_REFERENCE_EXPRESSION" => "KtEnumEntrySuperclassReferenceExpression",
        "TYPE_REFERENCE" => "KtTypeReference",
        "USER_TYPE" => "KtUserType",
        "NULLABLE_TYPE" => "KtNullableType",
        "FUNCTION_TYPE" => "KtFunctionType",
        "FUNCTION_TYPE_RECEIVER" => "KtFunctionTypeReceiver",
        "DYNAMIC_TYPE" => "KtDynamicType",
        "INTERSECTION_TYPE" => "KtIntersectionType",
        "TYPE_ARGUMENT_LIST" => "KtTypeArgumentList",
        "TYPE_PROJECTION" => "KtTypeProjection",
        "BLOCK" => "KtBlockExpression",
        "IF" => "KtIfExpression",
        "CONDITION" | "LOOP_RANGE" | "INDICES" | "LABEL_QUALIFIER" => "KtContainerNode",
        "THEN" | "ELSE" | "BODY" => "KtContainerNodeForControlStructureBody",
        "WHEN" => "KtWhenExpression",
        "WHEN_ENTRY" => "KtWhenEntry",
        "WHEN_CONDITION_WITH_EXPRESSION" => "KtWhenConditionWithExpression",
        "WHEN_CONDITION_IN_RANGE" => "KtWhenConditionInRange",
        "WHEN_CONDITION_IS_PATTERN" => "KtWhenConditionIsPattern",
        "WHEN_ENTRY_GUARD" => "KtWhenEntryGuard",
        "FOR" => "KtForExpression",
        "WHILE" => "KtWhileExpression",
        "DO_WHILE" => "KtDoWhileExpression",
        "TRY" => "KtTryExpression",
        "CATCH" => "KtCatchClause",
        "FINALLY" => "KtFinallySection",
        "RETURN" => "KtReturnExpression",
        "THROW" => "KtThrowExpression",
        "BREAK" => "KtBreakExpression",
        "CONTINUE" => "KtContinueExpression",
        "BINARY_EXPRESSION" => "KtBinaryExpression",
        "BINARY_WITH_TYPE" => "KtBinaryExpressionWithTypeRHS",
        "IS_EXPRESSION" => "KtIsExpression",
        "PREFIX_EXPRESSION" => "KtPrefixExpression",
        "POSTFIX_EXPRESSION" => "KtPostfixExpression",
        "CALL_EXPRESSION" => "KtCallExpression",
        "DOT_QUALIFIED_EXPRESSION" => "KtDotQualifiedExpression",
        "SAFE_ACCESS_EXPRESSION" => "KtSafeQualifiedExpression",
        "ARRAY_ACCESS_EXPRESSION" => "KtArrayAccessExpression",
        "VALUE_ARGUMENT_LIST" => "KtValueArgumentList",
        "VALUE_ARGUMENT" => "KtValueArgument",
        "VALUE_ARGUMENT_NAME" => "KtValueArgumentName",
        "LAMBDA_ARGUMENT" => "KtLambdaArgument",
        "LAMBDA_EXPRESSION" => "KtLambdaExpression",
        "FUNCTION_LITERAL" => "KtFunctionLiteral",
        "PARENTHESIZED" => "KtParenthesizedExpression",
        "STRING_TEMPLATE" => "KtStringTemplateExpression",
        "STRING_INTERPOLATION_PREFIX" => "KtStringInterpolationPrefix",
        "LITERAL_STRING_TEMPLATE_ENTRY" => "KtLiteralStringTemplateEntry",
        "ESCAPE_STRING_TEMPLATE_ENTRY" => "KtEscapeStringTemplateEntry",
        "SHORT_STRING_TEMPLATE_ENTRY" => "KtSimpleNameStringTemplateEntry",
        "LONG_STRING_TEMPLATE_ENTRY" => "KtBlockStringTemplateEntry",
        "INTEGER_CONSTANT" | "FLOAT_CONSTANT" | "BOOLEAN_CONSTANT" | "CHARACTER_CONSTANT" | "NULL" => "KtConstantExpression",
        "REFERENCE_EXPRESSION" => "KtNameReferenceExpression",
        "THIS_EXPRESSION" => "KtThisExpression",
        "SUPER_EXPRESSION" => "KtSuperExpression",
        "OBJECT_LITERAL" => "KtObjectLiteralExpression",
        "CALLABLE_REFERENCE_EXPRESSION" => "KtCallableReferenceExpression",
        "CLASS_LITERAL_EXPRESSION" => "KtClassLiteralExpression",
        "LABELED_EXPRESSION" => "KtLabeledExpression",
        "ANNOTATED_EXPRESSION" => "KtAnnotatedExpression",
        "COLLECTION_LITERAL_EXPRESSION" => "KtCollectionLiteralExpression",
        "OPERATION_REFERENCE" => "KtOperationReferenceExpression",
        "LABEL" => "KtLabelReferenceExpression",
        "SCRIPT" => "KtScript",
        "SCRIPT_INITIALIZER" => "KtScriptInitializer",
        "COMPANION_BLOCK" => "KtCompanionBlock",
        "CONTRACT_EFFECT_LIST" => "KtContractEffectList",
        "CONTRACT_EFFECT" => "KtContractEffect",
        "KDoc" => "KDocImpl",
        "KDOC_SECTION" => "KDocSection",
        "KDOC_TAG" => "KDocTag",
        "KDOC_NAME" => "KDocName",
        "KDOC_MARKDOWN_LINK" => "KDocLink",
        "ERROR_ELEMENT" => "PsiErrorElementImpl",
        _ => "PsiElement",
    }
}

/// Whether `c` is a class of the generation (for the tests: every class the view hands out).
pub(super) fn exists(c: PsiClass, gen: ApiGen) -> bool {
    c.exists_in(gen) || classes::by_name(c.name()) == Some(PsiClass::PSI_ELEMENT)
}
