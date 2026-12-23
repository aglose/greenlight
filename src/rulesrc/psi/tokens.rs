//! Element types. **Frozen interface (E0); owner: P-psi.**
//!
//! Element types are compared by identity in rules (`node.elementType == KtTokens.EQ`,
//! `operationToken in KtTokens.AUGMENTED_ASSIGNMENTS`, `hasModifier(KtTokens.PRIVATE_KEYWORD)`):
//! an `ElementType` is an index into `ELEMENT_TYPES`, so equality is index equality.
//!
//! The tables are generated (`gen.rs`, by `tools/rulesrc/gen-rust.py` from
//! `tools/rulesrc/generated/*/element-types.txt`, which `tools/rulesrc/GenTables.kt` writes by
//! loading the holders of both pinned compilers): every `IElementType` constant of `KtTokens`,
//! `KtNodeTypes`, `KtStubElementTypes`, `KDocTokens`, `KDocElementTypes` and `TokenType`, one
//! entry per object (aliases in `ELEMENT_TYPE_ALIASES`), and every `TokenSet` constant, per
//! generation. Index 0 is `UNKNOWN`.
//!
//! A constant row is `Verified` once the view is proven to give that type to the elements that
//! have it: `PROVEN` lists them, each seen on the leaves or elements of the walk goldens
//! (`tests/fixtures/rulesrc/walk/*/walk.txt`: the real compiler's element type of every element),
//! which `tests/rulesrc_psi.rs` compares with the view's.

use crate::rulesrc::allow::{Args, Arity, Evidence, Gens, Host, HostClass, MemberKind, Owner, Row, RowStatus, Source, Table};
use crate::rulesrc::ir::ClassRef;
use crate::rulesrc::spec::{ApiGen, Stop};
use crate::rulesrc::value::{HostValue, KStr, Unwind, Value};
use std::any::Any;
use crate::sem::fx::FxMap as HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

pub use super::gen::{ELEMENT_TYPES, ELEMENT_TYPE_ALIASES, ELEMENT_TYPE_GENS, TOKEN_SETS, TOKEN_SETS_V1};

/// An `IElementType`: index into `ELEMENT_TYPES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementType(pub u16);

impl ElementType {
    /// Index 0 of every table: an element whose type the view does not know.
    pub const UNKNOWN: ElementType = ElementType(0);

    pub fn info(self) -> &'static ElementTypeInfo {
        &ELEMENT_TYPES[self.0 as usize]
    }

    /// Whether the constant exists in a generation's compiler.
    pub fn exists_in(self, gen: ApiGen) -> bool {
        let bit = match gen {
            ApiGen::V1 => 1,
            ApiGen::V2 => 2,
        };
        ELEMENT_TYPE_GENS.get(self.0 as usize).is_some_and(|g| g & bit != 0)
    }

    /// `toString()`: the debug name (`private`, `CALL_EXPRESSION`, `IDENTIFIER`).
    pub fn debug(self) -> &'static str {
        self.info().debug
    }
}

/// The class holding an element type constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    None,
    KtTokens,
    KtNodeTypes,
    KtStubElementTypes,
    KDocTokens,
    /// `com.intellij.psi.TokenType` (`WHITE_SPACE`, `ERROR_ELEMENT`, `BAD_CHARACTER`).
    TokenType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElementTypeInfo {
    /// `toString()` of the element type (`private`, `CALL_EXPRESSION`, `IDENTIFIER`).
    pub debug: &'static str,
    pub holder: Holder,
    /// The constant's field name (`PRIVATE_KEYWORD`).
    pub field: &'static str,
    pub composite: bool,
    /// A `KtModifierKeywordToken` (`is KtModifierKeywordToken` tests it).
    pub modifier_keyword: bool,
    /// A `KtKeywordToken` that is soft (`isSoft`).
    pub soft: bool,
}

pub const fn tok(debug: &'static str, holder: Holder, field: &'static str, composite: bool, modifier_keyword: bool, soft: bool) -> ElementTypeInfo {
    ElementTypeInfo { debug, holder, field, composite, modifier_keyword, soft }
}

/// The element type of a holder's constant (an alias field included: `KtNodeTypes.CLASS` and
/// `KtStubElementTypes.CLASS` are one object).
pub fn by_field(holder: Holder, field: &str) -> Option<ElementType> {
    ELEMENT_TYPES
        .iter()
        .position(|t| t.holder == holder && t.field == field)
        .map(|i| ElementType(i as u16))
        .or_else(|| ELEMENT_TYPE_ALIASES.iter().find(|(h, f, _)| *h == holder && *f == field).map(|&(_, _, i)| ElementType(i)))
}

/// A composite element type by debug name (`CALL_EXPRESSION`): how the view types its
/// composites. Leaves are typed by field (`kt`): their debug names are not unique.
pub fn composite(debug: &str) -> Option<ElementType> {
    static MAP: OnceLock<HashMap<&'static str, u16>> = OnceLock::new();
    let m = MAP.get_or_init(|| {
        let mut m = HashMap::default();
        for (i, t) in ELEMENT_TYPES.iter().enumerate() {
            if t.composite {
                m.entry(t.debug).or_insert(i as u16);
            }
        }
        m
    });
    m.get(debug).map(|&i| ElementType(i))
}

/// A `KtTokens` constant by field name. Panics on a name the table lacks: the view's leaf
/// typing names constants by hand, and the tests type every leaf of the corpus.
pub fn kt(field: &str) -> ElementType {
    static MAP: OnceLock<HashMap<&'static str, u16>> = OnceLock::new();
    let m = MAP.get_or_init(|| { let mut m = HashMap::default(); for t in ELEMENT_TYPES.iter() { if t.holder == Holder::KtTokens { if let Some(e) = by_field(Holder::KtTokens, t.field) { m.entry(t.field).or_insert(e.0); } } } m });
    m.get(field).map(|&i| ElementType(i)).or_else(|| by_field(Holder::KtTokens, field)).unwrap_or_else(|| panic!("no KtTokens.{field}"))
}

/// The keyword token whose text is `text` (`private`, `get`, `data`), soft or hard.
pub fn keyword(text: &str) -> Option<ElementType> {
    static MAP: OnceLock<HashMap<&'static str, u16>> = OnceLock::new();
    let m = MAP.get_or_init(|| {
        let mut m = HashMap::default();
        for (i, t) in ELEMENT_TYPES.iter().enumerate() {
            if t.holder == Holder::KtTokens && t.field.ends_with("_KEYWORD") && !t.composite {
                m.entry(t.debug).or_insert(i as u16);
            }
        }
        m
    });
    m.get(text).map(|&i| ElementType(i))
}

/// A token set (2.x's members) by holder and field name, as its element types.
pub fn token_set(holder: Holder, field: &str) -> Option<Vec<ElementType>> {
    token_set_in(ApiGen::V2, holder, field)
}

/// A token set of a generation's compiler.
pub fn token_set_in(gen: ApiGen, holder: Holder, field: &str) -> Option<Vec<ElementType>> {
    let sets = match gen {
        ApiGen::V1 => TOKEN_SETS_V1,
        ApiGen::V2 => TOKEN_SETS,
    };
    sets.iter().find(|(h, n, _)| *h == holder && *n == field).map(|(_, _, ts)| ts.iter().map(|&i| ElementType(i)).collect())
}

fn holder_class(h: Holder) -> Option<HostClass> {
    match h {
        Holder::KtTokens => Some(HostClass::KtTokens),
        Holder::KtNodeTypes => Some(HostClass::KtNodeTypes),
        Holder::KtStubElementTypes => Some(HostClass::KtStubElementTypes),
        Holder::None | Holder::KDocTokens | Holder::TokenType => None,
    }
}

/// The constants (by `KtTokens` field, or composite debug name) whose typing by the view the
/// walk goldens prove: every element of that type in the goldens is typed so by the view, and
/// the view gives the type to nothing else (`tests/rulesrc_psi.rs`'s walk test is exact, line for
/// line, on every element of the walk corpus, both compilers). Every type the walk goldens show.
pub static PROVEN: &[&str] = &[
    "ABSTRACT_KEYWORD", "ACTUAL_KEYWORD", "AND", "ANDAND", "ANNOTATED_EXPRESSION", "ANNOTATION_ENTRY", "ARRAY_ACCESS_EXPRESSION", "ARROW",
    "AS_SAFE", "AT", "BINARY_EXPRESSION", "BINARY_WITH_TYPE", "BLOCK", "BLOCK_COMMENT", "BODY",
    "BOOLEAN_CONSTANT", "BY_KEYWORD", "CALLABLE_REFERENCE_EXPRESSION", "CALL_EXPRESSION", "CATCH",
    "CATCH_KEYWORD", "CLASS", "CLASS_BODY", "CLASS_KEYWORD", "CLOSING_QUOTE", "COLON", "COLONCOLON",
    "COMMA", "COMPANION_BLOCK", "COMPANION_KEYWORD", "CONDITION", "CONSTRUCTOR_CALLEE", "CONST_KEYWORD",
    "CONTEXT_KEYWORD", "CONTEXT_PARAMETER_LIST", "CONTEXT_RECEIVER", "CONTINUE", "CONTINUE_KEYWORD",
    "CONTRACT_EFFECT", "CONTRACT_EFFECT_LIST", "CONTRACT_KEYWORD", "DATA_KEYWORD", "DESTRUCTURING_DECLARATION",
    "DESTRUCTURING_DECLARATION_ENTRY", "DOT", "DOT_QUALIFIED_EXPRESSION", "DO_KEYWORD", "DO_WHILE",
    "ELSE", "ELSE_KEYWORD", "ELVIS", "ENUM_ENTRY", "ENUM_KEYWORD", "EOL_COMMENT", "EQ", "EQEQ",
    "ERROR_ELEMENT", "ESCAPE_SEQUENCE", "ESCAPE_STRING_TEMPLATE_ENTRY", "EXCL", "EXCLEQ", "EXCLEXCL",
    "EXPECT_KEYWORD",
    "FALSE_KEYWORD", "FOR", "FOR_KEYWORD", "FUN", "FUNCTION_LITERAL", "FUNCTION_TYPE",
    "FUNCTION_TYPE_RECEIVER", "FUN_KEYWORD", "GET_KEYWORD", "GT", "IDENTIFIER", "IF", "IF_KEYWORD",
    "IMPORT_DIRECTIVE", "IMPORT_KEYWORD", "IMPORT_LIST", "INDICES", "INTEGER_CONSTANT",
    "INTEGER_LITERAL", "INTERNAL_KEYWORD", "INTERPOLATION_PREFIX", "INTERSECTION_TYPE",
    "IN_KEYWORD", "IS_EXPRESSION", "IS_KEYWORD", "KDOC_MARKDOWN_LINK", "KDOC_NAME", "KDOC_SECTION",
    "KDOC_TAG", "KDoc", "LABEL", "LABELED_EXPRESSION", "LABEL_QUALIFIER", "LAMBDA_ARGUMENT", "LATEINIT_KEYWORD",
    "LAMBDA_EXPRESSION", "LBRACE", "LBRACKET", "LITERAL_STRING_TEMPLATE_ENTRY",
    "LONG_STRING_TEMPLATE_ENTRY", "LONG_TEMPLATE_ENTRY_END", "LONG_TEMPLATE_ENTRY_START",
    "LOOP_RANGE", "LPAR", "LT", "MINUS", "MODIFIER_LIST", "NOT_IN", "NULL", "NULLABLE_TYPE", "NULL_KEYWORD",
    "OBJECT_DECLARATION", "OBJECT_KEYWORD", "OBJECT_LITERAL", "OPEN_KEYWORD", "OPEN_QUOTE",
    "OPERATION_REFERENCE", "OROR", "OVERRIDE_KEYWORD", "PACKAGE_DIRECTIVE", "PACKAGE_KEYWORD",
    "PARENTHESIZED", "PLUS", "PREFIX_EXPRESSION", "PRIMARY_CONSTRUCTOR", "PRIVATE_KEYWORD",
    "PROPERTY", "PROPERTY_ACCESSOR", "PROPERTY_DELEGATE", "PROTECTED_KEYWORD", "QUEST", "RANGE",
    "RBRACE", "RBRACKET", "REFERENCE_EXPRESSION", "REGULAR_STRING_PART", "RETURN", "RETURN_KEYWORD",
    "RPAR", "SAFE_ACCESS", "SAFE_ACCESS_EXPRESSION", "SCRIPT", "SCRIPT_INITIALIZER", "SEMICOLON",
    "SET_KEYWORD", "SHEBANG_COMMENT", "SHORT_STRING_TEMPLATE_ENTRY", "SHORT_TEMPLATE_ENTRY_START",
    "STRING_INTERPOLATION_PREFIX", "STRING_TEMPLATE", "SUPER_EXPRESSION", "SUPER_KEYWORD",
    "SUPER_TYPE_CALL_ENTRY", "SUPER_TYPE_ENTRY", "SUPER_TYPE_LIST", "SUSPEND_KEYWORD", "THEN",
    "THIS_EXPRESSION", "THIS_KEYWORD", "TRUE_KEYWORD", "TRY", "TRY_KEYWORD", "TYPEALIAS",
    "TYPE_ALIAS_KEYWORD", "TYPE_ARGUMENT_LIST", "TYPE_CONSTRAINT", "TYPE_CONSTRAINT_LIST",
    "TYPE_PARAMETER", "TYPE_PARAMETER_LIST", "TYPE_PROJECTION", "TYPE_REFERENCE", "USER_TYPE",
    "VALUE_ARGUMENT", "VALUE_ARGUMENT_LIST", "VALUE_ARGUMENT_NAME", "VALUE_PARAMETER",
    "VALUE_PARAMETER_LIST", "VAL_KEYWORD", "VAR_KEYWORD", "WHEN", "WHEN_CONDITION_IN_RANGE",
    "WHEN_CONDITION_IS_PATTERN", "WHEN_CONDITION_WITH_EXPRESSION", "WHEN_ENTRY", "WHEN_KEYWORD",
    "WHERE_KEYWORD", "WHILE", "WHILE_KEYWORD", "WHITE_SPACE", "kotlin.FILE",
];

/// Whether a constant's typing is proven (`PROVEN`).
pub fn proven(t: ElementType) -> bool {
    let i = t.info();
    let name = if i.composite { i.debug } else { i.field };
    PROVEN.contains(&name)
}

/// A `TokenSet` value (`KtTokens.AUGMENTED_ASSIGNMENTS`): identity equality, as on the JVM.
pub struct TokenSetValue {
    pub field: &'static str,
    pub members: Vec<ElementType>,
}

impl HostValue for TokenSetValue {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::TokenSet)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

thread_local! {
    /// One value per token set, generation and thread, so that `===` holds as on the JVM.
    static SETS: std::cell::RefCell<HashMap<(u8, u32), Rc<TokenSetValue>>> = std::cell::RefCell::new(HashMap::default());
}

fn constant(_: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    Ok(Value::ElementType(ElementType(a.data as u16)))
}

fn token_set_constant(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let gen = h.gen();
    let (holder, field, _) = TOKEN_SETS[a.data as usize];
    let Some(members) = token_set_in(gen, holder, field) else {
        return Err(h.stop(Stop::unsupported(format!("{field} is not in this compiler"))));
    };
    let key = (gen as u8, a.data);
    let v = SETS.with(|s| s.borrow_mut().entry(key).or_insert_with(|| Rc::new(TokenSetValue { field, members })).clone());
    Ok(Value::Host(v))
}

fn token_set_contains(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let set = match a.recv.as_ref() {
        Some(Value::Host(s)) => s.as_any().downcast_ref::<TokenSetValue>().map(|s| s.members.clone()),
        _ => None,
    };
    let Some(members) = set else {
        return Err(h.stop(Stop::unsupported("TokenSet.contains on a value that is not a token set".to_string())));
    };
    Ok(Value::Bool(matches!(a.get(0), Some(Value::ElementType(t)) if members.contains(t))))
}

fn element_type_to_string(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    match a.recv.as_ref() {
        Some(Value::ElementType(t)) => Ok(Value::Str(KStr::new(t.debug()))),
        _ => Err(h.stop(Stop::unsupported("IElementType.toString on a value that is not one".to_string()))),
    }
}

fn gens_of(t: ElementType) -> Option<Gens> {
    match (t.exists_in(ApiGen::V1), t.exists_in(ApiGen::V2)) {
        (true, true) => Some(Gens::Both),
        (true, false) => Some(Gens::Only(ApiGen::V1)),
        (false, true) => Some(Gens::Only(ApiGen::V2)),
        (false, false) => None,
    }
}

fn row(owner: HostClass, name: &'static str, kind: MemberKind, arity: u8, params: &'static [&'static str], gens: Gens, ok: bool, f: crate::rulesrc::allow::BuiltinFn, data: u32, doc: &'static str) -> Row {
    Row {
        source: Source::Psi,
        owner: Owner::Class(ClassRef::Host(owner)),
        name,
        kind,
        arity: Arity::exactly(arity),
        params,
        extension: false,
        import: None,
        gens,
        status: if ok { RowStatus::Verified } else { RowStatus::Unverified },
        evidence: if ok { Evidence::MemberDump } else { Evidence::None },
        inline: false,
        f,
        data,
        doc,
        implicit: None,
    }
}

/// Register every holder constant (aliases too) as a `Constant` row, the token sets, and the
/// `IElementType` / `TokenSet` members. A constant is `Verified` only when `proven`.
pub fn register(t: &mut Table) {
    for (i, info) in ELEMENT_TYPES.iter().enumerate() {
        let Some(holder) = holder_class(info.holder) else { continue };
        let ty = ElementType(i as u16);
        let Some(gens) = gens_of(ty) else { continue };
        let ok = proven(ty);
        t.add(row(holder, info.field, MemberKind::Constant, 0, &[], gens, ok, constant, i as u32, "element type constant (identity)"));
        for (h, f, _) in ELEMENT_TYPE_ALIASES.iter().filter(|(_, _, j)| *j == i as u16) {
            if let Some(hc) = holder_class(*h) {
                t.add(row(hc, f, MemberKind::Constant, 0, &[], gens, ok, constant, i as u32, "element type constant (identity; an alias)"));
            }
        }
    }
    for (i, (holder, field, _)) in TOKEN_SETS.iter().enumerate() {
        let Some(hc) = holder_class(*holder) else { continue };
        t.add(row(hc, field, MemberKind::Constant, 0, &[], Gens::Both, false, token_set_constant, i as u32, "token set constant (members per compiler)"));
    }
    // `contains` is membership (null: false), the compiler's bytecode; a set value comes only from a
    // token set constant, whose own row gates the rule. `Verified` so that a `contains` call on a
    // receiver lowering cannot type (`file.name.contains('/')`) is not refused for it.
    t.add(row(HostClass::TokenSet, "contains", MemberKind::Method, 1, &["t"], Gens::Both, true, token_set_contains, 0, "TokenSet.contains(type); `type in set`: membership, the compiler's bytecode"));
    // The walk goldens print `node.elementType.toString()` for every element, and
    // `tests/rulesrc_psi.rs` compares the view's with them.
    t.add(row(HostClass::ElementType, "toString", MemberKind::Method, 0, &[], Gens::Both, true, element_type_to_string, 0, "IElementType.toString(): the debug name (walk goldens)"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_proven_name_is_a_constant() {
        for name in PROVEN {
            assert!(composite(name).is_some() || by_field(Holder::KtTokens, name).is_some(), "{name}");
        }
        assert!(proven(kt("PRIVATE_KEYWORD")) && proven(kt("LATEINIT_KEYWORD")) && !proven(kt("INLINE_KEYWORD")));
        // `tests/fixtures/rulesrc/walk/actual_modifier`.
        assert!(proven(kt("ACTUAL_KEYWORD")) && proven(kt("EXPECT_KEYWORD")));
    }

    #[test]
    fn constants_are_found_by_holder_and_field() {
        let p = by_field(Holder::KtTokens, "PRIVATE_KEYWORD").unwrap();
        assert!(p.info().modifier_keyword && p.info().soft && !p.info().composite);
        assert_eq!(p.debug(), "private");
        assert_eq!(by_field(Holder::KtNodeTypes, "PRIVATE_KEYWORD"), None);
        assert_eq!(ElementType::UNKNOWN.info().debug, "UNKNOWN");
        // Aliases are one object.
        assert_eq!(by_field(Holder::KtNodeTypes, "CLASS"), by_field(Holder::KtStubElementTypes, "CLASS"));
        assert_eq!(by_field(Holder::KtTokens, "PUBLIC_KEYWORD"), by_field(Holder::KtTokens, "DEFAULT_VISIBILITY_KEYWORD"));
        assert_eq!(composite("CALL_EXPRESSION"), by_field(Holder::KtNodeTypes, "CALL_EXPRESSION"));
        assert_eq!(keyword("get"), by_field(Holder::KtTokens, "GET_KEYWORD"));
        assert_eq!(keyword("public"), by_field(Holder::KtTokens, "PUBLIC_KEYWORD"));
        let m = token_set(Holder::KtTokens, "MODIFIER_KEYWORDS").unwrap();
        assert!(m.contains(&p));
        let a = token_set(Holder::KtTokens, "AUGMENTED_ASSIGNMENTS").unwrap();
        assert!(a.contains(&kt("PLUSEQ")) && !a.contains(&kt("EQ")));
        let cb = composite("COMPANION_BLOCK").unwrap();
        assert!(cb.exists_in(ApiGen::V2) && !cb.exists_in(ApiGen::V1));
        let mut t = Table::new();
        register(&mut t);
        assert!(t.named("PRIVATE_KEYWORD").iter().any(|&id| t.row(id).data == p.0 as u32));
        assert!(t.named("DEFAULT_VISIBILITY_KEYWORD").iter().any(|&id| t.row(id).data == kt("PUBLIC_KEYWORD").0 as u32));
    }
}
