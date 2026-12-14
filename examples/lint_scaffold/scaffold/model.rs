//! What the scan finds: the inventory, before it is written out in any format.

use std::fmt;

/// A place in the scanned sources: path relative to the directory the inputs share, 1-based line
/// and column (UTF-16 units, as lint counts them).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Loc {
    pub file: String,
    pub line: u32,
    pub col: u32,
}

impl fmt::Display for Loc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.col)
    }
}

/// An expression that could not be reduced to a literal with certainty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unresolved {
    pub loc: Loc,
    pub reason: String,
    /// The expression as written, on one line.
    pub text: String,
}

/// A value read from the sources, or why it could not be.
pub type Field<T> = Result<T, Unresolved>;

/// lint's `Category` constant and greenlight's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Category {
    pub lint: String,
    pub rust: &'static str,
}

/// lint's `Severity` constant and greenlight's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Severity {
    pub lint: String,
    pub rust: &'static str,
}

/// `Implementation(Detector::class.java, scope, …)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Implementation {
    pub class: String,
    /// The class `Name::class.java` names, as the file's package and imports resolve it: the file
    /// index and node in the given sources, or why that is not known.
    pub class_target: Result<(usize, u32), String>,
    /// One entry per scope argument: the `Scope` names of that set, in source order.
    pub scopes: Vec<Field<Vec<String>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagKind {
    /// An expression the scaffold could not resolve to a literal.
    Unresolved,
    /// A shape or API the scaffold does not translate.
    Unsupported,
    /// Something to know that blocks nothing.
    Note,
}

impl DiagKind {
    pub fn label(self) -> &'static str {
        match self {
            DiagKind::Unresolved => "unresolved",
            DiagKind::Unsupported => "unsupported",
            DiagKind::Note => "note",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diag {
    pub kind: DiagKind,
    pub loc: Loc,
    /// What it is about: an issue id, a detector, an input file.
    pub subject: String,
    pub message: String,
    /// The source text concerned, on one line.
    pub text: String,
    /// Whether the detector gets no Rust because of it.
    pub blocks: bool,
}

impl Diag {
    fn sort_key(&self) -> (&Loc, DiagKind, &str, &str, &str) {
        (&self.loc, self.kind, &self.subject, &self.message, &self.text)
    }
}

/// Sort and drop duplicates, so the list does not depend on the order things were found in.
pub fn tidy(diags: &mut Vec<Diag>) {
    diags.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    diags.dedup();
}

/// A function found in a detector, with its source.
#[derive(Clone, Debug)]
pub struct FunRef {
    pub loc: Loc,
    /// The function as written, indentation of its first line removed from the rest.
    pub text: String,
}

/// What a callback of the detector is to the scaffold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallbackStatus {
    /// Translated into a hook of the starter.
    Handled,
    /// greenlight has a matching hook, which the scaffold does not write yet.
    NotScaffolded(String),
    /// greenlight has no such hook.
    Unsupported(String),
}

#[derive(Clone, Debug)]
pub struct Callback {
    pub name: String,
    pub loc: Loc,
    pub status: CallbackStatus,
}

/// What `getApplicableAttributes` returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttrList {
    All,
    Names(Vec<String>),
}

pub struct MethodShape {
    pub names: Field<Vec<String>>,
    pub visit: Option<FunRef>,
}

/// The UAST element types that map unambiguously to `greenlight::api::lint::Uast`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UastKind {
    File,
    Import,
    Class,
    Method,
    Property,
    ValueParameter,
    Annotation,
    CallExpression,
    ReferenceExpression,
}

impl UastKind {
    pub fn rust_variant(self) -> &'static str {
        match self {
            UastKind::File => "File",
            UastKind::Import => "Import",
            UastKind::Class => "Class",
            UastKind::Method => "Method",
            UastKind::Property => "Property",
            UastKind::ValueParameter => "ValueParameter",
            UastKind::Annotation => "Annotation",
            UastKind::CallExpression => "CallExpression",
            UastKind::ReferenceExpression => "ReferenceExpression",
        }
    }

    pub fn rust_hook(self) -> &'static str {
        match self {
            UastKind::File => "visit_file",
            UastKind::Import => "visit_import",
            UastKind::Class => "visit_class",
            UastKind::Method => "visit_method",
            UastKind::Property => "visit_property",
            UastKind::ValueParameter => "visit_value_parameter",
            UastKind::Annotation => "visit_annotation",
            UastKind::CallExpression => "visit_call_expression",
            UastKind::ReferenceExpression => "visit_reference_expression",
        }
    }

    pub fn rust_param(self) -> &'static str {
        match self {
            UastKind::File => "file",
            UastKind::Import => "import",
            UastKind::Class => "class",
            UastKind::Method => "function",
            UastKind::Property => "property",
            UastKind::ValueParameter => "param",
            UastKind::Annotation => "entry",
            UastKind::CallExpression => "call",
            UastKind::ReferenceExpression => "reference",
        }
    }
}

pub struct UastVisitor {
    pub kind: UastKind,
    pub kotlin_name: String,
    pub fun: FunRef,
}

pub struct UastShape {
    pub types: Field<Vec<UastKind>>,
    pub visitors: Vec<UastVisitor>,
}

pub struct GradleShape {
    pub dsl_property: Option<FunRef>,
    pub method_call: Option<FunRef>,
}

/// Whether lint visits the manifest for a detector, from the scopes of its issues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManifestScope {
    /// No scope includes the manifest.
    No,
    /// A scope includes it, with resource files or more (`Scope.MANIFEST` beside `RESOURCE_FILE`).
    Yes,
    /// The scopes are the manifest alone (`Scope.MANIFEST_SCOPE`).
    Only,
}

pub struct AttrShape {
    pub attributes: Field<AttrList>,
    /// Whether the manifest is visited: lint's `appliesTo` filters resource folders only.
    pub manifest: Field<ManifestScope>,
    /// The XmlKind names `appliesTo` allows; `None` when the detector does not override it.
    pub applies_to: Option<Field<Vec<&'static str>>>,
    pub visit: Option<FunRef>,
}

/// The base class of a detector, which decides what `appliesTo` defaults to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Detector,
    ResourceXml,
    Layout,
}

pub struct DetectorInfo {
    pub name: String,
    pub loc: Loc,
    /// The class as written, for the header of the starter.
    pub source: String,
    pub supertypes: Vec<String>,
    pub base: Option<Base>,
    pub callbacks: Vec<Callback>,
    pub method: Option<MethodShape>,
    pub uast: Option<UastShape>,
    pub attribute: Option<AttrShape>,
    pub gradle: Option<GradleShape>,
    /// What the detector's source shows that the scaffold does not translate; those with `blocks`
    /// are why no Rust is written for it.
    pub diags: Vec<Diag>,
    /// Indices into `Model::issues`, in registry order.
    pub issues: Vec<usize>,
    /// The file name of the starter, when one is written.
    pub rust_file: Option<String>,
}

impl DetectorInfo {
    pub fn blocked(&self) -> bool {
        self.diags.iter().any(|d| d.blocks)
    }
}

pub struct IssueInfo {
    pub loc: Loc,
    /// The Kotlin property the issue is declared as, `Owner.NAME` or `NAME`.
    pub declared_as: Option<String>,
    /// The Rust `static` of the starter.
    pub static_name: String,
    pub id: Field<String>,
    pub brief: Field<String>,
    pub explanation: Field<String>,
    pub category: Field<Category>,
    pub priority: Field<u8>,
    pub severity: Field<Severity>,
    pub enabled_by_default: Field<bool>,
    pub implementation: Field<Implementation>,
    /// Arguments of `Issue.create` the starter has no place for (`moreInfo`, `androidSpecific`, …).
    pub ignored_args: Vec<String>,
    /// Arguments the source leaves out that lint's `Issue.create` overload defaults, with the value
    /// each takes (`category`, `Category.CORRECTNESS`).
    pub defaulted: Vec<(&'static str, &'static str)>,
    /// Where registries list it.
    pub registered: Vec<Loc>,
    /// Index into `Model::detectors`.
    pub detector: Option<usize>,
}

pub struct RegistryInfo {
    pub name: String,
    pub loc: Loc,
    /// The issues it lists, in order: an index into `Model::issues`, or why an entry is not one.
    pub entries: Vec<Result<usize, Unresolved>>,
}

pub struct Model {
    pub kotlin_files: Vec<String>,
    pub skipped: Vec<(String, &'static str)>,
    pub registries: Vec<RegistryInfo>,
    pub issues: Vec<IssueInfo>,
    pub detectors: Vec<DetectorInfo>,
    pub diags: Vec<Diag>,
}
