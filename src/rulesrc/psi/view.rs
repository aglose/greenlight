//! `PsiView` and `Utf16Map`. **Frozen interface (E0); owner: P-psi.**
//!
//! Offsets: greenlight's are bytes of the line-end-normalised source, a BOM included; PSI's are
//! UTF-16 units of the text without the BOM. `Utf16Map` converts. Every PSI-facing value
//! (`textRange`, `startOffset`, `textOffset`, `TextLocation`) is UTF-16; every engine-facing one
//! (`Raw::off`, `Raw::sig`) is bytes.
//!
//! E0 state: `build` gives the real structure (`psi_ast::build`), ranges, text, UTF-16 and the
//! syntax-error check; classes, element types and the K-tree id maps are P-psi's (until then
//! every element is `PsiElement` of type `UNKNOWN` and `k_anchor` is `None`).

use super::classes::PsiClass;
use super::tokens::ElementType;
use super::PsiId;
use crate::kotlin::syntax::K;
use crate::kotlin::KtFile;
use crate::rules::ktlint::psi_ast::{self, Ast};
use crate::rulesrc::spec::ApiGen;

/// Byte offsets to UTF-16 offsets of one file and back.
#[derive(Clone, Debug, Default)]
pub struct Utf16Map {
    /// 3 when the file starts with a BOM.
    bom: u32,
    /// Each non-ASCII character: byte start, byte end, UTF-16 start, UTF-16 end (PSI offsets).
    marks: Vec<(u32, u32, u32, u32)>,
}

impl Utf16Map {
    pub fn new(src: &[u8]) -> Utf16Map {
        let bom = if src.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
        let mut marks = Vec::new();
        let mut extra = 0u32; // bytes beyond UTF-16 units so far
        let mut i = bom as usize;
        while i < src.len() {
            let b = src[i];
            if b < 0x80 {
                i += 1;
                continue;
            }
            let len = match b {
                0xC0..=0xDF => 2,
                0xE0..=0xEF => 3,
                0xF0..=0xF7 => 4,
                _ => 1,
            };
            let len = len.min(src.len() - i);
            let units = if len == 4 { 2 } else { 1 };
            let start = i as u32;
            let u_start = start - bom - extra;
            extra += len as u32 - units;
            marks.push((start, start + len as u32, u_start, u_start + units));
            i += len;
        }
        Utf16Map { bom, marks }
    }

    /// The PSI offset of a byte offset (at a character boundary).
    pub fn to_utf16(&self, byte: u32) -> u32 {
        let b = byte.max(self.bom);
        let i = self.marks.partition_point(|m| m.1 <= b);
        let extra = if i == 0 {
            0
        } else {
            let m = self.marks[i - 1];
            (m.1 - self.bom) - m.3
        };
        b - self.bom - extra
    }

    /// The byte offset of a PSI offset; `None` inside a character (between the halves of a
    /// surrogate pair).
    pub fn to_byte(&self, unit: u32) -> Option<u32> {
        let i = self.marks.partition_point(|m| m.3 <= unit);
        if let Some(&(_, _, us, ue)) = self.marks.get(i) {
            if unit > us && unit < ue {
                return None;
            }
        }
        let extra = if i == 0 {
            0
        } else {
            let m = self.marks[i - 1];
            (m.1 - self.bom) - m.3
        };
        Some(unit + self.bom + extra)
    }

    pub fn bom(&self) -> u32 {
        self.bom
    }
}

/// The PSI of one file.
#[derive(Default)]
pub struct PsiView {
    pub gen: Option<ApiGen>,
    /// The compiler-shaped tree (`psi_ast::build`), whose node ids are this view's `PsiId`s.
    /// P-psi may add synthetic elements (stored past `ast.len()`) where PSI has an element
    /// `psi_ast` has not; every method below then covers them.
    ast: Ast,
    /// Per element: its full element type (composites and every leaf token). P-psi.
    types: Vec<ElementType>,
    /// Per element: its PSI class. P-psi.
    classes: Vec<PsiClass>,
    /// Per element: the node of greenlight's tree it is, `u32::MAX` for synthetic elements and
    /// leaves. P-psi.
    k_of: Vec<u32>,
    /// Per node of greenlight's tree: its element. P-psi.
    of_k: Vec<PsiId>,
    utf16: Utf16Map,
    /// Whether the file has syntax errors: then source rules do not run on it.
    errors: bool,
    /// The zero-argument members already computed on this file, by element and member: a
    /// member is a function of the (immutable) file and element, and rules ask the same ones
    /// again and again (`importedFqName` of every import for every call expression).
    memo: std::cell::RefCell<crate::sem::fx::FxMap<(PsiId, usize), super::members::MemberValue>>,
}

impl PsiView {
    /// Build the view of a parsed file. A file with a syntax error (an error node in
    /// greenlight's tree, or a token the compiler rejects) gets an empty view with
    /// `has_errors()`: source rules skip it (greenlight's recovery differs from the compiler's).
    pub fn build(f: &KtFile, gen: ApiGen) -> PsiView {
        let utf16 = Utf16Map::new(f.src);
        let errors = f.tree.kind.contains(&K::Error) || super::build::rejects(f, gen);
        if errors {
            return PsiView { gen: Some(gen), utf16, errors, ..PsiView::default() };
        }
        match super::build::build(f, gen) {
            Some(b) => PsiView { gen: Some(gen), ast: b.ast, types: b.types, classes: b.classes, k_of: b.k_of, of_k: b.of_k, utf16, errors, memo: Default::default() },
            // Not modelled for this compiler: skipped as a file with errors.
            None => PsiView { gen: Some(gen), utf16, errors: true, ..PsiView::default() },
        }
    }

    /// A view of the untyped tree (E0's): every element `PsiElement` of type `UNKNOWN`. For
    /// tests of the walker over a bare tree.
    pub fn untyped(f: &KtFile, gen: ApiGen) -> PsiView {
        PsiView { gen: Some(gen), ast: psi_ast::build(f), utf16: Utf16Map::new(f.src), ..PsiView::default() }
    }

    pub fn len(&self) -> u32 {
        self.ast.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The `KtFile` element.
    pub fn root(&self) -> PsiId {
        0
    }

    /// Whether source rules must skip the file.
    /// `get(n)`, computed once per element and `key` on this file.
    pub fn memo(&self, n: PsiId, key: usize, get: impl FnOnce() -> super::members::MemberValue) -> super::members::MemberValue {
        if let Some(v) = self.memo.borrow().get(&(n, key)) {
            return v.clone();
        }
        let v = get();
        self.memo.borrow_mut().insert((n, key), v.clone());
        v
    }

    pub fn has_errors(&self) -> bool {
        self.errors
    }

    pub fn element_type(&self, n: PsiId) -> ElementType {
        self.types.get(n as usize).copied().unwrap_or(ElementType::UNKNOWN)
    }

    /// The run-time PSI class of an element (what `is`, `when`, `accept` and member dispatch
    /// see).
    pub fn class(&self, n: PsiId) -> PsiClass {
        self.classes.get(n as usize).copied().unwrap_or(PsiClass::PSI_ELEMENT)
    }

    /// Whether an element is a leaf (`LeafElement`: a token, white space or comment). An empty
    /// composite (the `IMPORT_LIST` of a file without imports) is not one.
    pub fn is_leaf(&self, n: PsiId) -> bool {
        self.has(n)
            && match self.types.get(n as usize) {
                Some(t) if *t != ElementType::UNKNOWN => !t.info().composite,
                _ => self.ast.is_leaf(n),
            }
    }

    /// Whether `n` is an element of this view. Every navigation method returns `None` / empty
    /// for an id that is not.
    pub fn has(&self, n: PsiId) -> bool {
        n < self.len()
    }

    /// `parent` (`None` for the file: rules may not walk past it).
    pub fn parent(&self, n: PsiId) -> Option<PsiId> {
        self.ast.parent(self.id(n)?)
    }

    /// `firstChild`, leaves included.
    pub fn first_child(&self, n: PsiId) -> Option<PsiId> {
        self.ast.first_child(self.id(n)?)
    }

    pub fn last_child(&self, n: PsiId) -> Option<PsiId> {
        self.ast.last_child(self.id(n)?)
    }

    /// `nextSibling`, leaves included.
    pub fn next_sibling(&self, n: PsiId) -> Option<PsiId> {
        self.ast.next(self.id(n)?)
    }

    pub fn prev_sibling(&self, n: PsiId) -> Option<PsiId> {
        self.ast.prev(self.id(n)?)
    }

    /// Every child, leaves included (`allChildren`, `acceptChildren`'s order).
    pub fn all_children(&self, n: PsiId) -> Vec<PsiId> {
        match self.id(n) {
            Some(n) => self.ast.children(n).collect(),
            None => Vec::new(),
        }
    }

    fn id(&self, n: PsiId) -> Option<PsiId> {
        self.has(n).then_some(n)
    }

    /// `getChildren()`: composite children only (`ASTDelegatePsiElement.getChildren`: white
    /// space, comments and tokens do not count; a doc comment, a composite, does). `KtFile`'s
    /// (`PsiFileImpl.getChildren`) are every child: use `all_children` for the file.
    pub fn children(&self, n: PsiId) -> Vec<PsiId> {
        match self.id(n) {
            Some(n) => self.ast.children(n).filter(|&c| !self.is_leaf(c)).collect(),
            None => Vec::new(),
        }
    }

    /// The `n`-th element's type and class are known (the view was built typed).
    pub fn is_typed(&self) -> bool {
        !self.types.is_empty()
    }

    /// The element's text range in bytes of the file's source.
    pub fn byte_range(&self, n: PsiId) -> (u32, u32) {
        self.ast.n.get(n as usize).map(|x| (x.start, x.end)).unwrap_or((0, 0))
    }

    /// `textRange`: UTF-16, without the BOM.
    pub fn text_range(&self, n: PsiId) -> (u32, u32) {
        let (s, e) = self.byte_range(n);
        (self.utf16.to_utf16(s), self.utf16.to_utf16(e))
    }

    /// `text`, a slice of the file's source.
    pub fn text<'a>(&self, f: &KtFile<'a>, n: PsiId) -> &'a [u8] {
        let (s, e) = self.byte_range(n);
        &f.src[(s as usize).min(f.src.len())..(e as usize).min(f.src.len())]
    }

    /// The node of greenlight's tree an element is, if it is one (not synthetic). Leaves have
    /// none, but for a declaration's name identifier: its `Name` node.
    pub fn k_node(&self, n: PsiId) -> Option<u32> {
        self.k_of.get(n as usize).copied().filter(|&k| k != u32::MAX)
    }

    /// The element a node of greenlight's tree is (a `Name`: its `IDENTIFIER` leaf).
    pub fn of_k_node(&self, k: u32) -> Option<PsiId> {
        self.of_k.get(k as usize).copied().filter(|&n| n != u32::MAX)
    }

    /// The nearest node of greenlight's tree at or above an element: what `Raw::node` takes for
    /// suppression and signatures.
    pub fn k_anchor(&self, mut n: PsiId) -> Option<u32> {
        loop {
            if let Some(k) = self.k_node(n) {
                return Some(k);
            }
            n = self.parent(n)?;
        }
    }

    pub fn utf16(&self) -> &Utf16Map {
        &self.utf16
    }

    /// The tree underneath, for P-psi's members.
    pub fn ast(&self) -> &Ast {
        &self.ast
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kotlin::KtWorkspace;

    #[test]
    fn ascii_offsets_are_unchanged() {
        let m = Utf16Map::new(b"fun f() {}\n");
        assert_eq!(m.to_utf16(5), 5);
        assert_eq!(m.to_byte(5), Some(5));
    }

    #[test]
    fn a_bom_is_not_counted() {
        let m = Utf16Map::new(b"\xEF\xBB\xBFval x = 1");
        assert_eq!(m.bom(), 3);
        assert_eq!(m.to_utf16(3), 0);
        assert_eq!(m.to_utf16(7), 4);
        assert_eq!(m.to_byte(0), Some(3));
        assert_eq!(m.to_byte(4), Some(7));
    }

    #[test]
    fn multibyte_characters_count_their_utf16_units() {
        // "é" is 2 bytes / 1 unit, "€" 3 / 1, "😀" 4 / 2.
        let src = "a\u{e9}b\u{20ac}c\u{1F600}d".as_bytes();
        let m = Utf16Map::new(src);
        let byte_of = |s: &str| src.windows(s.len()).position(|w| w == s.as_bytes()).unwrap() as u32;
        assert_eq!(m.to_utf16(byte_of("b")), 2);
        assert_eq!(m.to_utf16(byte_of("c")), 4);
        assert_eq!(m.to_utf16(byte_of("d")), 7);
        assert_eq!(m.to_utf16(src.len() as u32), 8);
        assert_eq!(m.to_byte(2), Some(byte_of("b")));
        assert_eq!(m.to_byte(4), Some(byte_of("c")));
        assert_eq!(m.to_byte(5), Some(byte_of("\u{1F600}")));
        assert_eq!(m.to_byte(6), None);
        assert_eq!(m.to_byte(7), Some(byte_of("d")));
    }

    #[test]
    fn the_view_has_the_compiler_structure_and_skips_files_with_errors() {
        let mut ws = KtWorkspace::default();
        let src = b"class A {\n    fun f() = 1\n}\n";
        ws.parse(src);
        let f = KtFile::new("A.kt", src, &ws.lexed, &ws.tree);
        let v = PsiView::build(&f, ApiGen::V2);
        assert!(!v.has_errors());
        assert!(v.len() > 5);
        assert_eq!(v.parent(v.root()), None);
        assert_eq!(v.text(&f, v.root()), &src[..]);
        let kids = v.all_children(v.root());
        assert!(kids.iter().all(|&k| v.parent(k) == Some(0)));
        assert_eq!(v.text_range(v.root()), (0, src.len() as u32));

        let bad = b"class A {\n    fun f( = \n";
        ws.parse(bad);
        let f = KtFile::new("B.kt", bad, &ws.lexed, &ws.tree);
        let v = PsiView::build(&f, ApiGen::V1);
        assert!(v.has_errors());
        assert!(v.is_empty());
    }
}
