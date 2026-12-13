//! A lint `Detector`, as greenlight runs it.
//!
//! ```
//! use greenlight::api::lint::*;
//!
//! static ISSUE: Issue = Issue::create("NoMaterialButton", "Use DsButton", "…", Category::CORRECTNESS, 6, Severity::Warning);
//!
//! static ISSUES: &[&Issue] = &[&ISSUE];
//!
//! struct NoMaterialButtonDetector;
//!
//! impl Detector for NoMaterialButtonDetector {
//!     fn issues(&self) -> &'static [&'static Issue] { ISSUES }
//!     fn applicable_method_names(&self) -> &'static [&'static str] { &["Button"] }
//!     fn visit_method_call(&self, cx: &mut JavaContext, call: u32, method: &Method) {
//!         if method.package() == Some("androidx.compose.material3") {
//!             let at = cx.location(call);
//!             cx.report(&ISSUE, at, "Use `DsButton` instead of Material's `Button`");
//!         }
//!     }
//! }
//!
//! // A rule crate's `main` adds it to every run with `cli::run_with(args, |registry| …)`.
//! greenlight::rules::extend_registry(|registry| registry.checks.push(detector(NoMaterialButtonDetector)));
//!
//! // A project to run it on: a scratch one, whose stand-in for Material 3 takes the place of the
//! // library a real project's classpath (`greenlight model`) has.
//! let dir = std::env::temp_dir().join(format!("greenlight-doc-lint-{}", std::process::id()));
//! std::fs::create_dir_all(dir.join("src/androidx/compose/material3")).unwrap();
//! std::fs::write(dir.join("src/androidx/compose/material3/Button.kt"), "package androidx.compose.material3\n\nfun Button(onClick: () -> Unit, content: () -> Unit) {}\n").unwrap();
//! std::fs::write(dir.join("src/Screen.kt"), "import androidx.compose.material3.Button\n\nfun Screen() {\n    Button(onClick = {}) {}\n}\n").unwrap();
//!
//! let mut cfg = greenlight::config::Config::new(dir.clone());
//! cfg.only = vec!["NoMaterialButton".into()];
//! let run = greenlight::engine::Engine::new(cfg).run();
//! let found: Vec<String> = run.findings.iter().map(|f| format!("{}:{}:{} {}", run.files[f.file as usize].rel, f.line, f.col, f.msg)).collect();
//! assert_eq!(found, ["src/Screen.kt:4:5 Use `DsButton` instead of Material's `Button`"]);
//! # std::fs::remove_dir_all(&dir).unwrap();
//! ```
//!
//! What lint has and this does not: Java sources (greenlight does not parse them), quick fixes,
//! `LintFix`, lint options (`<option>` in `lint.xml`), `applicableSuperClasses` (use `visit_class`
//! and `cx.is_subtype_of`), reference visits (`getApplicableReferenceNames`), the class-file,
//! Gradle-Groovy and other-file scanners, and partial results across modules. An `Issue`'s
//! `brief`, `explanation` and `priority` are kept but not printed: greenlight's reports carry
//! the id, the category, the severity and the message.

use super::{Portable, Resolver, SemResolver, Types};
use crate::rules::lint::types::Typed;
use crate::rules::{LintCheck, Origin, RuleMeta, Sink};

pub use super::{ClassProperty, Method, MethodKind, Nullability, ResolvedType};
pub use crate::kotlin::{KtFile, K};
pub use crate::rules::{Severity, XmlKind, ALL, ALL_RESOURCES, ALL_XML};
/// The tree helpers every rule uses (`psi::members`, `psi::value_params`, `psi::is_override`, …).
pub use crate::rules::psi;
/// lint's `SdkConstants.ANDROID_URI` / `TOOLS_URI`, for `XmlFile::attr_ns_uri`.
pub use crate::xml::{ANDROID_URI, TOOLS_URI};
pub use crate::xml::{Attr, XmlFile};

/// lint's `Category`: the name a report shows, and what `@SuppressLint` and `lint.xml` know the
/// issue's category by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Category(pub &'static str);

impl Category {
    pub const LINT: Category = Category("Lint");
    pub const CORRECTNESS: Category = Category("Correctness");
    pub const MESSAGES: Category = Category("Correctness:Messages");
    pub const SECURITY: Category = Category("Security");
    pub const COMPLIANCE: Category = Category("Compliance");
    pub const PERFORMANCE: Category = Category("Performance");
    pub const USABILITY: Category = Category("Usability");
    pub const TYPOGRAPHY: Category = Category("Usability:Typography");
    pub const ICONS: Category = Category("Usability:Icons");
    pub const PRODUCTIVITY: Category = Category("Productivity");
    pub const ACCESSIBILITY: Category = Category("Accessibility");
    pub const I18N: Category = Category("Internationalization");
    pub const RTL: Category = Category("Internationalization:Bidirectional Text");
    pub const INTEROPERABILITY: Category = Category("Interoperability");
    pub const TESTING: Category = Category("Testing");
    pub const APP_SIZE: Category = Category("Performance:Application Size");
}

/// lint's `Issue`: what `Issue.create(…)` makes. `Fatal` and `Error` are `Severity::Error`,
/// `Informational` is `Severity::Info`.
pub struct Issue {
    /// The issue as greenlight's engine knows it (id, category, severity, on by default).
    pub meta: RuleMeta,
    pub brief: &'static str,
    pub explanation: &'static str,
    pub category: Category,
    /// 1 to 10, as lint's. Kept, not used.
    pub priority: u8,
}

impl Issue {
    /// `Issue.create(id, briefDescription, explanation, category, priority, severity, …)`.
    pub const fn create(id: &'static str, brief: &'static str, explanation: &'static str, category: Category, priority: u8, severity: Severity) -> Issue {
        Issue {
            meta: RuleMeta { id, origin: Origin::Lint, set: category.0, default_active: true, severity, default_excludes: &[], aliases: &[] },
            brief,
            explanation,
            category,
            priority,
        }
    }

    /// `enabledByDefault = false`: the issue runs only when configuration turns it on
    /// (`lint.xml`, `[lint] enable`, `--only`).
    pub const fn disabled_by_default(self) -> Issue {
        let Issue { meta, brief, explanation, category, priority } = self;
        Issue { meta: RuleMeta { default_active: false, ..meta }, brief, explanation, category, priority }
    }

    pub fn id(&self) -> &'static str {
        self.meta.id
    }
}

/// The UAST element types a detector can ask for (`getApplicableUastTypes`), each with its
/// handler hook on `Detector`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uast {
    /// `UFile`: once per Kotlin file (node 0). `Detector::visit_file`.
    File,
    /// `UImportStatement`: import directives. `Detector::visit_import`.
    Import,
    /// `UClass`: classes, interfaces, enum and annotation classes, and named objects (not object
    /// literals). `Detector::visit_class`.
    Class,
    /// `UMethod`: named functions (not constructors, not anonymous functions).
    /// `Detector::visit_method`.
    Method,
    /// `UField` / `ULocalVariable`: Kotlin `val`/`var` properties. `Detector::visit_property`.
    Property,
    /// `UParameter`: function and constructor value parameters. `Detector::visit_value_parameter`.
    ValueParameter,
    /// `UAnnotation`: annotation entries. `Detector::visit_annotation`.
    Annotation,
    /// `UCallExpression`: every call, resolved or not. `Detector::visit_call_expression`.
    CallExpression,
    /// `USimpleNameReferenceExpression`: identifier references. `Detector::visit_reference_expression`.
    ReferenceExpression,
}

/// Where to report: made by a context (`cx.location(n)`, `cx.name_location(decl)`, …).
#[derive(Clone, Copy, Debug)]
pub struct Location {
    node: u32,
    off: u32,
}

/// lint's `Detector` with its `SourceCodeScanner` and `XmlScanner` hooks. Every hook is optional;
/// a detector that lists no method names, UAST types, elements or attributes is never called.
/// One instance serves every thread: keep no state per file in `self`.
#[allow(unused_variables)]
pub trait Detector: Send + Sync {
    /// The issues the detector reports (its `Implementation`'s issues), as a `static` list
    /// (`static ISSUES: &[&Issue] = &[&A, &B];`). It runs if any is on.
    fn issues(&self) -> &'static [&'static Issue];

    // --- Kotlin -------------------------------------------------------------------------------

    /// Whether this detector's Kotlin hooks also visit Kotlin scripts (`*.kts`, `build.gradle.kts`).
    /// Default: `false`.
    fn visits_scripts(&self) -> bool {
        false
    }

    /// `getApplicableMethodNames()`: simple names of the functions whose calls `visit_method_call`
    /// is told of.
    fn applicable_method_names(&self) -> &'static [&'static str] {
        &[]
    }
    /// `visitMethodCall(context, node, method)`: a call of one of those names that resolves, every
    /// candidate the same declaration, to `method`. A call that does not resolve is not visited
    /// (as in lint).
    fn visit_method_call(&self, cx: &mut JavaContext, call: u32, method: &Method) {}
    /// `getApplicableConstructorTypes()`: qualified names of the classes whose constructor calls
    /// `visit_constructor` is told of.
    fn applicable_constructor_types(&self) -> &'static [&'static str] {
        &[]
    }
    /// `visitConstructor(context, node, constructor)`: a call that resolves to a constructor of
    /// one of those classes.
    fn visit_constructor(&self, cx: &mut JavaContext, call: u32, constructor: &Method) {}
    /// `getApplicableUastTypes()`, for the handler hooks below (`createUastHandler`).
    fn applicable_uast_types(&self) -> &'static [Uast] {
        &[]
    }
    /// `UElementHandler.visitFile(node: UFile)`.
    fn visit_file(&self, cx: &mut JavaContext, file: u32) {}
    /// `UElementHandler.visitImportStatement(node: UImportStatement)`.
    fn visit_import(&self, cx: &mut JavaContext, import: u32) {}
    /// `UElementHandler.visitClass(node: UClass)`.
    fn visit_class(&self, cx: &mut JavaContext, class: u32) {}
    /// `UElementHandler.visitMethod(node: UMethod)`.
    fn visit_method(&self, cx: &mut JavaContext, function: u32) {}
    /// `UElementHandler.visitField` / `visitLocalVariable` for Kotlin properties.
    fn visit_property(&self, cx: &mut JavaContext, property: u32) {}
    /// `UElementHandler.visitParameter(node: UParameter)`.
    fn visit_value_parameter(&self, cx: &mut JavaContext, param: u32) {}
    /// `UElementHandler.visitAnnotation(node: UAnnotation)`.
    fn visit_annotation(&self, cx: &mut JavaContext, entry: u32) {}
    /// `UElementHandler.visitCallExpression(node: UCallExpression)`.
    fn visit_call_expression(&self, cx: &mut JavaContext, call: u32) {}
    /// `UElementHandler.visitSimpleNameReferenceExpression(node: USimpleNameReferenceExpression)`.
    fn visit_reference_expression(&self, cx: &mut JavaContext, reference: u32) {}

    // --- XML ----------------------------------------------------------------------------------

    /// `appliesTo(folderType)`: the kinds of XML file the XML hooks see. Resource files by default
    /// (`ResourceXmlDetector`); add `XmlKind::Manifest` for the manifest.
    fn applies_to(&self) -> &'static [XmlKind] {
        ALL_RESOURCES
    }
    /// `getApplicableElements()`: tag names (lint matches the local name), or `ALL`.
    fn applicable_elements(&self) -> &'static [&'static str] {
        &[]
    }
    /// `visitElement(context, element)`.
    fn visit_element(&self, cx: &mut XmlContext, element: u32) {}
    /// `getApplicableAttributes()`: local names, without a prefix, or `ALL`. Test the namespace in
    /// `visit_attribute` (`cx.file().is_android(attr)`), as lint's detectors test
    /// `attribute.namespaceURI`.
    fn applicable_attributes(&self) -> &'static [&'static str] {
        &[]
    }
    /// `visitAttribute(context, attribute)`; `element` is the attribute's owner element.
    fn visit_attribute(&self, cx: &mut XmlContext, element: u32, attribute: &Attr) {}

    // --- Project ------------------------------------------------------------------------------

    /// Whether [`Detector::after_check_project`] runs after every file has been checked.
    fn wants_project(&self) -> bool {
        false
    }
    /// Called once after every file has been seen, with facts recorded via `record_fact`.
    fn after_check_project(&self, _cx: &mut ProjectContext) {}
}

/// lint's `JavaContext`, for a Kotlin file: where to report, and what the resolver knows.
pub struct JavaContext<'c, 'f> {
    f: &'c KtFile<'f>,
    types: Types<'c>,
    out: &'c mut Sink,
}

impl<'c, 'f> JavaContext<'c, 'f> {
    /// The file: its tree, tokens and text (`f.text(n)`, `f.tree.children(n)`, the helpers in
    /// `greenlight::rules::psi`).
    pub fn file(&self) -> &'c KtFile<'f> {
        self.f
    }

    /// A node's source text.
    pub fn text(&self, n: u32) -> &'f str {
        self.f.text_str(n)
    }

    /// `context.report(ISSUE, location, message)`.
    pub fn report(&mut self, issue: &'static Issue, at: Location, message: impl Into<String>) {
        self.out.report(&issue.meta, at.node, at.off, message);
    }

    /// Record a project fact (`kind` in `0..=255`) at `node` / `off` for
    /// [`Detector::after_check_project`].
    pub fn record_fact(&mut self, kind: u8, node: u32, off: u32, a: &[u8], b: &[u8], c: &[u8], flags: u32) {
        self.out.fact(kind as u16, node, off, a, b, c, flags as u64);
    }

    /// `context.isEnabled(ISSUE)`.
    pub fn is_enabled(&self, issue: &'static Issue) -> bool {
        self.out.is_enabled(&issue.meta)
    }

    /// `context.getLocation(element)`: the start of the node (of a declaration, at its doc
    /// comment, as PSI's text range starts there). For a call, lint's location of a
    /// `UCallExpression` takes in its receiver: `toolbox.Text("x")` starts at `toolbox`, as
    /// `call_location(call, true)` does.
    pub fn location(&self, n: u32) -> Location {
        if self.f.tree.k(n) == K::Call {
            return self.call_location(n, true);
        }
        Location { node: n, off: psi::psi_start(self.f, n) }
    }

    /// `context.getNameLocation(declaration)`: its name, or its start if it has none.
    pub fn name_location(&self, decl: u32) -> Location {
        let at = self.f.name_node(decl).unwrap_or(decl);
        Location { node: decl, off: self.f.span(at).0 }
    }

    /// `context.getCallLocation(call, includeReceiver, includeArguments)` (the start is what a
    /// report shows): with the receiver, the start of `receiver.call(…)`.
    pub fn call_location(&self, call: u32, include_receiver: bool) -> Location {
        let tree = self.f.tree;
        let mut at = call;
        if include_receiver {
            while let Some(p) = tree.parent_of(at).filter(|&p| matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(at)) {
                at = p;
            }
        }
        Location { node: call, off: self.f.span(at).0 }
    }

    /// The function or constructor a call resolves to, when every candidate is the same
    /// declaration (`call.resolve()`); `None` when unknown.
    pub fn resolve(&mut self, call: u32) -> Option<Method> {
        self.types.resolve(call)
    }

    /// Whether a call resolves to `fq` (`pkg.Class.method`, `pkg.topLevelFunction`, or a class
    /// for its constructor): every candidate does (`Some(true)`), none does (`Some(false)`), or
    /// it cannot be told (`None`).
    pub fn resolves_to(&mut self, call: u32, fq: &str) -> Option<bool> {
        self.types.resolves_to(call, fq)
    }

    /// `evaluator.extendsClass(class, fq, strict = false)` / `inheritsFrom`: whether a class-like
    /// node is `fq` or a subtype of it, directly or not, interfaces included.
    pub fn is_subtype_of(&mut self, class: u32, fq: &str) -> Option<bool> {
        self.types.is_subtype_of(class, fq)
    }

    /// The same, for a class named by its qualified name.
    pub fn class_is_subtype_of(&mut self, class_fq: &str, fq: &str) -> Option<bool> {
        self.types.class_is_subtype_of(class_fq, fq)
    }

    /// The qualified names of the annotations written on a declaration (a class, a function, a
    /// constructor, a property, a parameter), in source order; `None` if one cannot be resolved.
    pub fn annotations(&mut self, decl: u32) -> Option<Vec<String>> {
        self.types.annotations(self.f, decl)
    }

    /// Whether a declaration carries the annotation `fq` (written on it, not inherited).
    pub fn has_annotation(&mut self, decl: u32, fq: &str) -> Option<bool> {
        self.types.has_annotation(self.f, decl, fq)
    }

    /// The qualified name of an annotation entry's class (`UAnnotation.qualifiedName`).
    pub fn annotation_name(&mut self, entry: u32) -> Option<String> {
        self.types.r.annotation(entry)
    }

    /// The resolved type of an expression node (with smart casts); `None` when unknown.
    pub fn type_of_expr(&mut self, expr: u32) -> Option<ResolvedType> {
        self.types.type_of_expr(expr)
    }

    /// The resolved type of a `TypeReference` node; `None` when unknown.
    pub fn type_of_ref(&mut self, type_ref: u32) -> Option<ResolvedType> {
        self.types.type_of_ref(type_ref)
    }

    /// The resolved receiver type of a call expression (explicit or implicit); `None` when unknown.
    pub fn receiver_type(&mut self, call: u32) -> Option<ResolvedType> {
        self.types.receiver_type(call)
    }

    /// Properties and Java fields declared directly on class `fq`; `None` when `fq` is unknown.
    pub fn class_properties(&mut self, fq: &str) -> Option<Vec<ClassProperty>> {
        self.types.class_properties(fq)
    }

    /// Qualified names of annotations on class `fq`; `None` when the class or an annotation is unknown.
    pub fn class_annotations(&mut self, fq: &str) -> Option<Vec<String>> {
        self.types.class_annotations(fq)
    }

    /// Whether class `fq` carries the annotation `ann_fq`.
    pub fn class_has_annotation(&mut self, fq: &str, ann_fq: &str) -> Option<bool> {
        self.types.class_has_annotation(fq, ann_fq)
    }

    /// Whether `node` is inside a `@Composable` function or composable lambda; `None` when unknown.
    pub fn is_in_composable(&mut self, node: u32) -> Option<bool> {
        self.types.is_in_composable(node)
    }
}

/// lint's `XmlContext`: the file, and where to report.
pub struct XmlContext<'c, 'f> {
    f: &'c XmlFile<'f>,
    out: &'c mut Sink,
}

impl<'c, 'f> XmlContext<'c, 'f> {
    /// The file: elements, attributes, values (`f.value(a)`, `f.local(a)`, `f.is_android(a)`,
    /// `f.attr_str(e, b"android:name")`, `f.kind`, …; `docs/PORTING-LINT.md` lists them).
    pub fn file(&self) -> &'c XmlFile<'f> {
        self.f
    }

    /// `context.getResourceFolderType()`, as greenlight tells files apart.
    pub fn folder_type(&self) -> XmlKind {
        self.f.kind
    }

    /// `context.report(ISSUE, location, message)`.
    pub fn report(&mut self, issue: &'static Issue, at: Location, message: impl Into<String>) {
        self.out.report(&issue.meta, at.node, at.off, message);
    }

    /// Record a project fact (`kind` in `0..=255`) at `element` / `off` for
    /// [`Detector::after_check_project`].
    pub fn record_fact(&mut self, kind: u8, element: u32, off: u32, a: &[u8], b: &[u8], c: &[u8], flags: u32) {
        self.out.fact(kind as u16, element, off, a, b, c, flags as u64);
    }

    pub fn is_enabled(&self, issue: &'static Issue) -> bool {
        self.out.is_enabled(&issue.meta)
    }

    /// `context.getLocation(attribute)`: the attribute's name. `element` is its owner element,
    /// whose `tools:ignore` (and its ancestors') suppress the finding.
    pub fn location(&self, element: u32, attribute: &Attr) -> Location {
        Location { node: element, off: attribute.name_start }
    }

    /// `context.getValueLocation(attribute)`: the start of its value.
    pub fn value_location(&self, element: u32, attribute: &Attr) -> Location {
        Location { node: element, off: attribute.value_start }
    }

    /// `context.getLocation(element)`: the element's `<`.
    pub fn element_location(&self, element: u32) -> Location {
        Location { node: element, off: self.f.doc.elems[element as usize].start }
    }

    /// `context.getElementLocation(element)`: its `<` when the whole element is on one line,
    /// else its name.
    pub fn element_name_location(&self, element: u32) -> Location {
        Location { node: element, off: self.f.element_location(element) }
    }
}

/// One fact recorded via [`JavaContext::record_fact`] or [`XmlContext::record_fact`].
pub struct ProjectFact<'a> {
    pub kind: u8,
    pub file: u32,
    pub rel: &'a str,
    pub line: u32,
    pub col: u32,
    pub a: &'a [u8],
    pub b: &'a [u8],
    pub c: &'a [u8],
    pub flags: u32,
    raw: &'a crate::rules::Fact,
}

impl<'a> ProjectFact<'a> {
    pub fn a_str(&self) -> &'a str {
        std::str::from_utf8(self.a).unwrap_or("")
    }
    pub fn b_str(&self) -> &'a str {
        std::str::from_utf8(self.b).unwrap_or("")
    }
    pub fn c_str(&self) -> &'a str {
        std::str::from_utf8(self.c).unwrap_or("")
    }
}

/// Context passed to [`Detector::after_check_project`].
pub struct ProjectContext<'c, 'p, 'o> {
    p: &'c crate::project::Project<'p>,
    out: &'c mut crate::project::ProjectSink<'o>,
}

impl<'c, 'p, 'o> ProjectContext<'c, 'p, 'o> {
    fn wrap(&self, f: &'c crate::rules::Fact) -> ProjectFact<'c> {
        ProjectFact {
            kind: f.tag as u8,
            file: f.file,
            rel: self.p.path(f.file),
            line: f.line,
            col: f.col,
            a: self.p.s(f.a),
            b: self.p.s(f.b),
            c: self.p.s(f.c),
            flags: f.n as u32,
            raw: f,
        }
    }

    pub fn facts(&self, kind: u8) -> Vec<ProjectFact<'c>> {
        self.p.own(kind as u16).iter().map(|f| self.wrap(f)).collect()
    }

    pub fn all_facts(&self) -> Vec<ProjectFact<'c>> {
        self.p.all_own().iter().map(|f| self.wrap(f)).collect()
    }

    pub fn path(&self, file: u32) -> &'c str {
        self.p.path(file)
    }

    pub fn is_enabled(&self, issue: &'static Issue) -> bool {
        self.out.is_enabled(&issue.meta)
    }

    pub fn report(&mut self, issue: &'static Issue, file: u32, line: u32, col: u32, message: impl Into<String>) {
        self.out.report_at(&issue.meta, file, line, col, message);
    }

    pub fn report_fact(&mut self, issue: &'static Issue, fact: &ProjectFact<'_>, message: impl Into<String>) {
        self.out.report(&issue.meta, fact.raw, message);
    }
}

/// A detector as a check of greenlight's: add it with `registry.checks.push(detector(d))`.
pub fn detector<D: Detector + 'static>(d: D) -> Box<dyn LintCheck> {
    let metas: Vec<&'static RuleMeta> = d.issues().iter().map(|i| &i.meta).collect();
    let mut kinds = Vec::new();
    let uast = d.applicable_uast_types();
    if uast.contains(&Uast::File) {
        kinds.push(K::File);
    }
    if uast.contains(&Uast::Import) {
        kinds.push(K::ImportDirective);
    }
    if !d.applicable_method_names().is_empty() || !d.applicable_constructor_types().is_empty() || uast.contains(&Uast::CallExpression) {
        kinds.push(K::Call);
    }
    if uast.contains(&Uast::Class) {
        kinds.extend([K::Class, K::ObjectDeclaration]);
    }
    if uast.contains(&Uast::Method) {
        kinds.push(K::Fun);
    }
    if uast.contains(&Uast::Property) {
        kinds.push(K::Property);
    }
    if uast.contains(&Uast::ValueParameter) {
        kinds.push(K::ValueParameter);
    }
    if uast.contains(&Uast::Annotation) {
        kinds.push(K::AnnotationEntry);
    }
    if uast.contains(&Uast::ReferenceExpression) {
        kinds.push(K::NameRef);
    }
    let xml = !d.applicable_elements().is_empty() || !d.applicable_attributes().is_empty();
    Box::new(DetectorCheck { d, metas: Box::leak(metas.into_boxed_slice()), kinds: Box::leak(kinds.into_boxed_slice()), xml })
}

struct DetectorCheck<D> {
    d: D,
    metas: &'static [&'static RuleMeta],
    kinds: &'static [K],
    xml: bool,
}

impl<D: Detector> DetectorCheck<D> {
    fn kotlin(&self, f: &KtFile, n: u32, r: &mut dyn Resolver, out: &mut Sink) {
        let d = &self.d;
        let mut cx = JavaContext { f, types: Types { r }, out };
        match f.tree.k(n) {
            K::File => d.visit_file(&mut cx, n),
            K::ImportDirective => d.visit_import(&mut cx, n),
            K::Call => {
                if d.applicable_uast_types().contains(&Uast::CallExpression) {
                    d.visit_call_expression(&mut cx, n);
                }
                let Some(name) = psi::callee_name(f, n) else { return };
                let name = std::str::from_utf8(name).unwrap_or("").trim_matches('`');
                let methods = d.applicable_method_names();
                let ctors = d.applicable_constructor_types();
                let is_method = methods.contains(&name);
                let is_ctor = ctors.iter().any(|c| c.rsplit('.').next() == Some(name));
                if !is_method && !is_ctor {
                    return;
                }
                let Some(m) = cx.resolve(n) else { return };
                match m.kind {
                    super::MethodKind::Constructor => {
                        if is_ctor && ctors.contains(&m.owner.as_str()) {
                            d.visit_constructor(&mut cx, n, &m);
                        }
                    }
                    // A property of a function type called as `name()` is lint's `invoke`, not `name`.
                    super::MethodKind::Property => {}
                    super::MethodKind::Function => {
                        if is_method && m.name == name {
                            d.visit_method_call(&mut cx, n, &m);
                        }
                    }
                }
            }
            K::Class | K::ObjectDeclaration => d.visit_class(&mut cx, n),
            K::Fun => {
                if f.name_node(n).is_some() {
                    d.visit_method(&mut cx, n);
                }
            }
            K::Property => d.visit_property(&mut cx, n),
            K::ValueParameter => d.visit_value_parameter(&mut cx, n),
            K::AnnotationEntry => d.visit_annotation(&mut cx, n),
            K::NameRef => d.visit_reference_expression(&mut cx, n),
            _ => {}
        }
    }
}

impl<D: Detector> Portable for DetectorCheck<D> {
    fn portable_kinds(&self) -> &'static [K] {
        self.kinds
    }

    fn run(&self, f: &KtFile, n: u32, types: &mut dyn Resolver, out: &mut Sink) {
        self.kotlin(f, n, types, out);
    }
}

impl<D: Detector + 'static> LintCheck for DetectorCheck<D> {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        self.metas
    }

    fn sem_kinds(&self) -> &'static [K] {
        self.kinds
    }

    fn wants_scripts(&self) -> bool {
        self.d.visits_scripts()
    }

    fn sem_needs_classpath(&self) -> bool {
        false
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let mut r = SemResolver { sem: &mut *cx.sem };
        self.kotlin(f, n, &mut r, out);
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        if self.xml {
            self.d.applies_to()
        } else {
            &[]
        }
    }

    fn elements(&self) -> &'static [&'static str] {
        self.d.applicable_elements()
    }

    fn attributes(&self) -> &'static [&'static str] {
        self.d.applicable_attributes()
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        self.d.visit_element(&mut XmlContext { f, out }, e);
    }

    fn attribute(&self, f: &XmlFile, e: u32, a: &Attr, out: &mut Sink) {
        self.d.visit_attribute(&mut XmlContext { f, out }, e, a);
    }

    fn wants_project(&self) -> bool {
        self.d.wants_project()
    }

    fn finish(&self, p: &crate::project::Project, out: &mut crate::project::ProjectSink) {
        self.d.after_check_project(&mut ProjectContext { p, out });
    }

    fn portable(&self) -> Option<&dyn Portable> {
        (!self.kinds.is_empty()).then_some(self as &dyn Portable)
    }
}
