//! Nodes, the walk, `Entity` / `Finding`, options and registration.
use super::generated::*;
use super::kotlin::throw;
use crate::config::RuleConfig;
use crate::kotlin::KtFile as SourceFile;
use crate::rules::{KtRule, Origin, Registry, RuleMeta, Severity, Sink};
use crate::rulesrc::detekt::{ConfigNode, ReportAt, Reported};
use crate::rulesrc::psi::members::MemberValue as V;
use crate::rulesrc::psi::query::Q;
use crate::rulesrc::psi::{classes, visit, FileCx, PsiClass, PsiId, PsiView};
use crate::rulesrc::converted::MadeFrom;
use crate::rulesrc::run::{self, Session};
use crate::rulesrc::spec::{ApiGen, Stop, StopKind};
use crate::yaml::Yaml;
use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

pub use crate::rulesrc::psi::ElementType as KtToken;

// --- Files and nodes -----------------------------------------------------------------------------

/// The file a rule runs on. Strings a member makes live as long as it.
pub struct Scope<'f> {
    cx: FileCx<'f>,
    api: ApiGen,
    strings: RefCell<Vec<Box<str>>>,
}

impl<'f> Scope<'f> {
    fn keep(&'f self, s: String) -> &'f str {
        let b = s.into_boxed_str();
        let p: *const str = &*b;
        self.strings.borrow_mut().push(b);
        // The box is never dropped, moved out of or changed before the scope is.
        unsafe { &*p }
    }
}

/// A PSI element of a file: what every class of the facade wraps.
#[derive(Clone, Copy)]
pub struct Node<'f> {
    scope: &'f Scope<'f>,
    id: PsiId,
}

type Getter = fn(&FileCx<'_>, PsiId) -> V;

fn unexpected(v: &V) -> ! {
    match v {
        V::Null => throw("NullPointerException", "null from a member that is never null"),
        _ => throw("ClassCastException", "a member of another type"),
    }
}

macro_rules! readers {
    ($($plain:ident, $opt:ident, $ty:ty, |$n:ident, $v:ident| { $($pat:pat => $e:expr),+ };)+) => {
        $(#[allow(dead_code)]
        pub(super) fn $plain(self, get: Getter) -> $ty {
            let $n = self;
            let $v = get(&self.scope.cx, self.id);
            match $v { $($pat => $e,)+ v => unexpected(&v) }
        }
        #[allow(dead_code)]
        pub(super) fn $opt(self, get: Getter) -> Option<$ty> {
            let $n = self;
            let $v = get(&self.scope.cx, self.id);
            match $v { V::Null => None, $($pat => Some($e),)+ v => unexpected(&v) }
        })+
    };
}

impl<'f> Node<'f> {
    pub(super) fn class(self) -> PsiClass {
        self.scope.cx.view.class(self.id)
    }
    fn at(self, id: PsiId) -> Node<'f> {
        Node { scope: self.scope, id }
    }
    fn q(self) -> Q<'f> {
        Q::new(&self.scope.cx)
    }
    fn is_a(self, class: u16) -> bool {
        classes::is_subclass(self.scope.api, self.class(), PsiClass(class))
    }
    fn slice(self, s: u32, e: u32) -> &'f str {
        let src = self.scope.cx.f.src;
        match String::from_utf8_lossy(&src[(s as usize).min(src.len())..(e as usize).min(src.len())]) {
            std::borrow::Cow::Borrowed(s) => s,
            std::borrow::Cow::Owned(s) => self.scope.keep(s),
        }
    }
    readers! {
        bool, opt_bool, bool, |_n, v| { V::Bool(b) => b };
        int, opt_int, i32, |_n, v| { V::Int(i) => i };
        str, opt_str, &'f str, |n, v| { V::Slice(s, e) => n.slice(s, e), V::Str(s) => n.scope.keep(s) };
        strs, opt_strs, Vec<&'f str>, |n, v| { V::Strs(ss) => ss.into_iter().map(|s| n.scope.keep(s)).collect() };
        range, opt_range, TextRange, |_n, v| { V::Range(s, e) => TextRange { start: s as i32, end: e as i32 } };
        token, opt_token, KtToken, |_n, v| { V::ElementType(t) => t };
        fq_name, opt_fq_name, FqName<'f>, |n, v| { V::FqName(s) => FqName(n.scope.keep(s)) };
        name, opt_name, Name<'f>, |n, v| { V::Name(s) => Name(n.scope.keep(s)) };
        import_path, opt_import_path, ImportPath<'f>, |n, v| { V::ImportPath { fq, all_under, alias } => ImportPath { fq: n.scope.keep(fq), all_under, alias: alias.map(|a| n.scope.keep(a)) } };
    }
    pub(super) fn nodes<T: Psi<'f>>(self, get: Getter) -> Vec<T> {
        match get(&self.scope.cx, self.id) {
            V::Nodes(ns) => ns.into_iter().map(|n| T::from_node(self.at(n))).collect(),
            v => unexpected(&v),
        }
    }
    pub(super) fn one_node<T: Psi<'f>>(self, get: Getter) -> T {
        match get(&self.scope.cx, self.id) {
            V::Node(n) => T::from_node(self.at(n)),
            v => unexpected(&v),
        }
    }
    pub(super) fn opt_node<T: Psi<'f>>(self, get: Getter) -> Option<T> {
        match get(&self.scope.cx, self.id) {
            V::Null => None,
            V::Node(n) => Some(T::from_node(self.at(n))),
            v => unexpected(&v),
        }
    }
}

/// What every PSI class can do: `is`, `as`, and psiUtil's functions with a type argument.
pub trait Psi<'f>: Copy + 'f {
    #[doc(hidden)]
    const CLASS: u16;
    #[doc(hidden)]
    fn from_node(n: Node<'f>) -> Self;
    #[doc(hidden)]
    fn node(self) -> Node<'f>;

    /// `this is T`.
    fn is<T: Psi<'f>>(self) -> bool {
        self.node().is_a(T::CLASS)
    }
    /// `this as? T`.
    fn as_<T: Psi<'f>>(self) -> Option<T> {
        self.is::<T>().then(|| T::from_node(self.node()))
    }
    /// `this as T`.
    fn cast<T: Psi<'f>>(self) -> T {
        self.as_().unwrap_or_else(|| throw("ClassCastException", format!("{} cannot be cast", self.node().class().name())))
    }
    /// `this::class.simpleName`: the compiler's implementation class.
    fn simple_name(self) -> &'static str {
        self.node().class().name()
    }
    fn has_modifier(self, token: KtToken) -> bool {
        let (n, v) = (self.node(), self.node().scope.cx.view);
        n.q().modifier_list(n.id).is_some_and(|l| v.all_children(l).into_iter().any(|c| v.element_type(c) == token))
    }
    fn get_strict_parent_of_type<T: Psi<'f>>(self) -> Option<T> {
        self.get_parent_of_type(true)
    }
    fn get_non_strict_parent_of_type<T: Psi<'f>>(self) -> Option<T> {
        self.get_parent_of_type(false)
    }
    fn get_parent_of_type<T: Psi<'f>>(self, strict: bool) -> Option<T> {
        let n = self.node();
        n.q().parent_of(n.id, PsiClass(T::CLASS), strict).map(|p| T::from_node(n.at(p)))
    }
    fn collect_descendants_of_type<T: Psi<'f>>(self) -> Vec<T> {
        let n = self.node();
        n.q().descendants_post(n.id, PsiClass(T::CLASS)).into_iter().map(|p| T::from_node(n.at(p))).collect()
    }
    fn find_descendant_of_type<T: Psi<'f>>(self, mut predicate: impl FnMut(T) -> bool) -> Option<T> {
        PsiTreeUtil::collect_elements_of_type::<T>(self).into_iter().find(|&x| predicate(x))
    }
    fn any_descendant_of_type<T: Psi<'f>>(self, predicate: impl FnMut(T) -> bool) -> bool {
        self.find_descendant_of_type(predicate).is_some()
    }
    fn get_children_of_type<T: Psi<'f>>(self) -> Vec<T> {
        let n = self.node();
        n.scope.cx.view.all_children(n.id).into_iter().map(|k| n.at(k)).filter(|k| k.is_a(T::CLASS)).map(T::from_node).collect()
    }
    /// `collectDescendantsOfType<T> { }`.
    fn collect_descendants_where<T: Psi<'f>>(self, mut predicate: impl FnMut(T) -> bool) -> Vec<T> {
        self.collect_descendants_of_type::<T>().into_iter().filter(|&x| predicate(x)).collect()
    }
    /// `textContains(char)`: a UTF-16 unit.
    fn has_unit(self, unit: u16) -> bool {
        self.node().q().text(self.node().id).encode_utf16().any(|u| u == unit)
    }
    fn is_ancestor(self, element: impl Psi<'f>, strict: bool) -> bool {
        self.node().q().is_ancestor(self.node().id, element.node().id, strict)
    }
}

/// `com.intellij.psi.util.PsiTreeUtil`.
#[allow(non_snake_case)]
pub mod PsiTreeUtil {
    use super::*;
    /// Pre-order, `element` included.
    pub fn collect_elements_of_type<'f, T: Psi<'f>>(element: impl Psi<'f>) -> Vec<T> {
        let n = element.node();
        n.q().descendants_pre(n.id, PsiClass(T::CLASS)).into_iter().map(|p| T::from_node(n.at(p))).collect()
    }
    pub fn get_parent_of_type<'f, T: Psi<'f>>(element: impl Psi<'f>) -> Option<T> {
        element.get_parent_of_type(true)
    }
    /// Document order, `element` left out.
    pub fn find_children_of_type<'f, T: Psi<'f>>(element: impl Psi<'f>) -> Vec<T> {
        let n = element.node();
        n.q().descendants_pre(n.id, PsiClass(T::CLASS)).into_iter().filter(|&p| p != n.id).map(|p| T::from_node(n.at(p))).collect()
    }
}

/// `org.jetbrains.kotlin.psi.KtPsiUtil`.
#[allow(non_snake_case)]
pub mod KtPsiUtil {
    use super::*;
    pub fn deparenthesize(expression: Option<KtExpression<'_>>) -> Option<KtExpression<'_>> {
        let n = expression?.node();
        n.q().deparenthesize(n.id).map(|p| KtExpression::from_node(n.at(p)))
    }
    pub fn safe_deparenthesize(expression: KtExpression<'_>) -> KtExpression<'_> {
        deparenthesize(Some(expression)).unwrap_or(expression)
    }
    pub fn is_local(declaration: KtDeclaration<'_>) -> bool {
        let n = declaration.node();
        crate::rulesrc::psi::members::is_local(n.q(), n.id)
    }
}

impl<'f> KtFile<'f> {
    /// `findElementAt(offset)`: the leaf there, none at the end of the text.
    pub fn find_element_at(self, offset: i32) -> Option<PsiElement<'f>> {
        let n = self.node();
        let v = n.scope.cx.view;
        let (_, len) = v.text_range(n.id);
        if offset < 0 || offset as u32 > len {
            throw("Unsupported", "findElementAt outside the text");
        }
        crate::rulesrc::psi::psiutil::leaf_at(v, offset as u32).map(|p| PsiElement::from_node(n.at(p)))
    }
}

/// A class of the facade and its supertypes (`From`: an upcast).
macro_rules! psi_class {
    ($name:ident, $class:literal, [$($sup:ident),*]) => {
        #[derive(Clone, Copy)]
        pub struct $name<'f>(Node<'f>);
        impl<'f> Psi<'f> for $name<'f> {
            const CLASS: u16 = $class;
            fn from_node(n: Node<'f>) -> Self {
                $name(n)
            }
            fn node(self) -> Node<'f> {
                self.0
            }
        }
        /// `==`: the same element.
        impl<'f, T: Psi<'f>> PartialEq<T> for $name<'f> {
            fn eq(&self, other: &T) -> bool {
                self.0.same(other.node())
            }
        }
        $(impl<'f> From<$name<'f>> for $sup<'f> {
            fn from(x: $name<'f>) -> Self {
                $sup(x.0)
            }
        })*
    };
}
pub(super) use psi_class;

impl Node<'_> {
    pub(super) fn same(self, other: Node<'_>) -> bool {
        self.id == other.id
    }
}

// --- Names ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FqName<'f>(&'f str);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Name<'f>(&'f str);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImportPath<'f> {
    fq: &'f str,
    all_under: bool,
    alias: Option<&'f str>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextRange {
    start: i32,
    end: i32,
}

impl<'f> FqName<'f> {
    pub fn as_string(self) -> &'f str {
        self.0
    }
    pub fn short_name(self) -> Name<'f> {
        Name(self.0.rsplit('.').next().unwrap_or(""))
    }
    pub fn parent(self) -> FqName<'f> {
        FqName(self.0.rsplit_once('.').map_or("", |(p, _)| p))
    }
    pub fn is_root(self) -> bool {
        self.0.is_empty()
    }
}
impl std::fmt::Display for FqName<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::fmt::Display for Name<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl<'f> Name<'f> {
    pub fn as_string(self) -> &'f str {
        self.0
    }
}
impl<'f> ImportPath<'f> {
    pub fn fq_name(self) -> FqName<'f> {
        FqName(self.fq)
    }
    pub fn path_str(self) -> String {
        if self.all_under { format!("{}.*", self.fq) } else { self.fq.to_string() }
    }
    pub fn is_all_under(self) -> bool {
        self.all_under
    }
    pub fn alias(self) -> Option<Name<'f>> {
        self.alias.map(Name)
    }
}
impl TextRange {
    /// `contains(offset)`.
    pub fn contains_offset(self, offset: i32) -> bool {
        crate::rulesrc::psi::names::range_contains_offset(self.start as u32, self.end as u32, offset as i64)
    }
    /// `contains(range)`.
    pub fn contains_range(self, other: TextRange) -> bool {
        crate::rulesrc::psi::names::range_contains_range(self.start as u32, self.end as u32, other.start as u32, other.end as u32)
    }
    pub fn length(self) -> i32 {
        self.end - self.start
    }
    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }
    pub fn start_offset(self) -> i32 {
        self.start
    }
    pub fn end_offset(self) -> i32 {
        self.end
    }
}

// --- The walk ------------------------------------------------------------------------------------

/// A rule's run on one file: what it reports, and the detekt API it is written for.
pub struct Cx<'f> {
    scope: &'f Scope<'f>,
    findings: Vec<Reported>,
}

impl<'f> Cx<'f> {
    #[inline]
    pub(super) fn api(&self) -> ApiGen {
        self.scope.api
    }
    /// `autoCorrect`: greenlight never lets a converted rule change a file.
    pub fn auto_correct(&self) -> bool {
        false
    }
    /// `report(finding)`.
    pub fn report(&mut self, finding: impl Into<Finding>) {
        self.findings.push(finding.into().0);
    }
}

#[inline]
pub(super) fn accept<R: DetektRule>(r: &mut R, cx: &mut Cx<'_>, n: Node<'_>) {
    accept_node(r, cx, n)
}

/// `element.acceptChildren(this)`: every child, leaves included.
pub(super) fn accept_children<R: DetektRule>(r: &mut R, cx: &mut Cx<'_>, n: Node<'_>) {
    let view = n.scope.cx.view;
    let mut c = view.first_child(n.id);
    while let Some(k) = c {
        accept(r, cx, n.at(k));
        c = view.next_sibling(k);
    }
}

/// 2.x `visitBinaryExpression` of a string concatenation: its parts are accepted, and nothing else.
pub(super) fn accept_flattened<R: DetektRule>(r: &mut R, cx: &mut Cx<'_>, n: Node<'_>) -> bool {
    let Some(parts) = visit::flatten_string_concatenation(n.scope.cx.view, n.id) else { return false };
    for p in parts {
        accept(r, cx, n.at(p));
    }
    true
}

// --- Entity, Finding -----------------------------------------------------------------------------

/// detekt's `Entity`: where a finding is and what names it in a baseline.
#[derive(Clone, Debug)]
pub struct Entity {
    at: ReportAt,
    signature: Option<PsiId>,
}

impl Entity {
    /// `Entity.from(element)`.
    pub fn from<'f>(element: impl Psi<'f>) -> Entity {
        Entity { at: ReportAt::Element { element: element.node().id, offset: 0 }, signature: None }
    }
    /// `Entity.from(element, offset)`: UTF-16 units from the element's start.
    pub fn from_offset<'f>(element: impl Psi<'f>, offset: i32) -> Entity {
        let Ok(offset) = u32::try_from(offset) else { throw("Unsupported", "Entity.from with a negative offset") };
        Entity { at: ReportAt::Element { element: element.node().id, offset }, signature: None }
    }
    /// `Entity.from(element, elementForSignature)`.
    pub fn from_with_signature<'f>(element: impl Psi<'f>, signature: impl Psi<'f>) -> Entity {
        Entity { signature: Some(signature.node().id), ..Entity::from(element) }
    }
    /// `Entity.atName(declaration)`.
    pub fn at_name<'f>(declaration: impl Into<KtNamedDeclaration<'f>>) -> Entity {
        Entity { at: ReportAt::Name { decl: declaration.into().node().id }, signature: None }
    }
    /// `Entity.atPackageOrFirstDecl(file)`.
    pub fn at_package_or_first_decl(_file: KtFile<'_>) -> Entity {
        Entity { at: ReportAt::PackageOrFirstDecl, signature: None }
    }
}

/// 2.x `Finding(entity, message)`.
pub struct Finding(Reported);

impl Finding {
    pub fn new(entity: Entity, message: impl Into<String>) -> Finding {
        Finding(Reported { id: None, at: entity.at, signature: entity.signature, message: message.into() })
    }
}

/// 1.x `Issue(id, severity, description, debt)`: what greenlight keeps of it.
#[derive(Clone, Debug)]
pub struct Issue {
    pub id: String,
    pub description: String,
}

impl Issue {
    pub fn new(id: impl Into<String>, description: impl Into<String>) -> Issue {
        Issue { id: id.into(), description: description.into() }
    }
}

/// 1.x `CodeSmell(issue, entity, message)`.
pub struct CodeSmell(Reported);

impl CodeSmell {
    pub fn new(issue: &Issue, entity: Entity, message: impl Into<String>) -> CodeSmell {
        let message: String = message.into();
        // detekt 1.x prints the issue's description for an empty message.
        let message = if message.is_empty() { issue.description.clone() } else { message };
        CodeSmell(Reported { id: Some(issue.id.to_string()), at: entity.at, signature: entity.signature, message })
    }
}

impl From<CodeSmell> for Finding {
    fn from(c: CodeSmell) -> Finding {
        Finding(c.0)
    }
}

// --- Options -------------------------------------------------------------------------------------

/// The rule's `Config`: its own node of the detekt configuration.
pub struct Config {
    node: ConfigNode,
    api: ApiGen,
}

/// The type of an option, as its default's.
pub trait OptionValue: Sized {
    #[doc(hidden)]
    fn read(y: &Yaml, api: ApiGen) -> Option<Self>;
}
impl OptionValue for bool {
    fn read(y: &Yaml, _: ApiGen) -> Option<bool> {
        y.as_bool()
    }
}
impl OptionValue for i32 {
    fn read(y: &Yaml, _: ApiGen) -> Option<i32> {
        y.as_i64().and_then(|i| i32::try_from(i).ok())
    }
}
impl OptionValue for String {
    fn read(y: &Yaml, _: ApiGen) -> Option<String> {
        y.as_str().map(str::to_string)
    }
}
impl OptionValue for Vec<String> {
    fn read(y: &Yaml, api: ApiGen) -> Option<Vec<String>> {
        match y {
            Yaml::List(_) => Some(y.as_str_list()),
            // 1.x also reads a comma-separated string.
            Yaml::Scalar(_) if api == ApiGen::V1 => Some(y.as_str_list()),
            _ => None,
        }
    }
}

impl Config {
    /// `val name: T by config(default)`.
    pub fn value<T: OptionValue>(&self, name: &str, default: T) -> T {
        match self.node.get(name) {
            None | Some(Yaml::Null) => default,
            Some(y) => T::read(y, self.api).unwrap_or_else(|| throw("Unsupported", format!("option `{name}` is not what its default's type reads"))),
        }
    }
    /// A `List<String>` option.
    pub fn strings(&self, name: &str, default: &[&str]) -> Vec<String> {
        self.value(name, default.iter().map(|s| s.to_string()).collect())
    }
}

// --- Registration --------------------------------------------------------------------------------

type Run = Box<dyn for<'f> Fn(&'f Scope<'f>, &Config) -> Vec<Reported> + Send + Sync>;

struct Converted {
    meta: &'static RuleMeta,
    api: ApiGen,
    bundled: Option<&'static str>,
    run: Run,
    session: Session,
    config: Arc<Yaml>,
    made_from: Option<MadeFrom>,
}

/// A detekt `RuleSetProvider`: its id, and a constructor per rule (a new instance runs on each file).
pub struct RuleSet {
    id: &'static str,
    api: ApiGen,
    bundled: Option<&'static str>,
    rules: Vec<Converted>,
}

impl RuleSet {
    /// A rule set written for detekt 2.x (`dev.detekt.api`).
    pub fn v2(id: &'static str) -> RuleSet {
        RuleSet { id, api: ApiGen::V2, bundled: None, rules: Vec::new() }
    }
    /// A rule set written for detekt 1.x (`io.gitlab.arturbosch.detekt.api`).
    pub fn v1(id: &'static str) -> RuleSet {
        RuleSet { api: ApiGen::V1, ..RuleSet::v2(id) }
    }
    /// The module's own `config/config.yml`.
    pub fn config_yml(mut self, text: &'static str) -> RuleSet {
        self.bundled = Some(text);
        self
    }
    pub fn rule<R, N>(self, id: &'static str, new: N) -> RuleSet
    where
        R: DetektRule,
        N: Fn(&Config) -> R + Send + Sync + 'static,
    {
        self.rule_with(id, Box::new(move |scope, config| run_on(new(config), scope)))
    }
    /// `defaultRuleIdAliases` of the rule registered last: `@Suppress` knows it by these names too.
    pub fn aliases(mut self, aliases: &'static [&'static str]) -> RuleSet {
        if let Some(last) = self.rules.last_mut() {
            let m = last.meta;
            last.meta = run::leak_meta(RuleMeta { id: m.id, origin: Origin::Custom, set: m.set, default_active: m.default_active, severity: m.severity, default_excludes: &[], aliases });
        }
        self
    }
    fn rule_with(mut self, id: &'static str, run: Run) -> RuleSet {
        let severity = if self.api == ApiGen::V1 { Severity::Warning } else { Severity::Error };
        let meta = run::leak_meta(RuleMeta { id, origin: Origin::Custom, set: self.id, default_active: false, severity, default_excludes: &[], aliases: &[] });
        self.rules.push(Converted { meta, api: self.api, bundled: self.bundled, run, session: Session::default(), config: Arc::new(Yaml::Null), made_from: None });
        self
    }
    /// The files the last rule was made from: the Rust runs only while they are the same.
    pub fn made_from(mut self, files: MadeFrom) -> RuleSet {
        if let Some(r) = self.rules.last_mut() {
            r.made_from = Some(files);
        }
        self
    }
    pub fn register(self, registry: &mut Registry) {
        for r in self.rules {
            registry.kt.push(Box::new(r));
        }
    }
}

/// detekt's `visitFile`: 1.x `if (visitCondition(root)) { preVisit; visit; postVisit }`, 2.x the three.
fn run_on<'f, R: DetektRule>(mut rule: R, scope: &'f Scope<'f>) -> Vec<Reported> {
    let mut cx = Cx { scope, findings: Vec::new() };
    let root = KtFile::from_node(Node { scope, id: scope.cx.view.root() });
    if scope.api == ApiGen::V1 && !rule.visit_condition(&mut cx, root) {
        return Vec::new();
    }
    rule.pre_visit(&mut cx, root);
    rule.visit(&mut cx, root);
    rule.post_visit(&mut cx, root);
    cx.findings
}

impl KtRule for Converted {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }
    fn configure(&mut self, cfg: &RuleConfig) {
        if let Some((session, config)) = &cfg.converted {
            (self.session, self.config) = (session.clone(), config.clone());
        }
    }
    fn bundled_config(&self) -> Option<&'static str> {
        self.bundled
    }
    fn made_from(&self) -> Option<MadeFrom> {
        self.made_from
    }
    fn file(&self, f: &SourceFile, out: &mut Sink) {
        let view = out.get_psi_view(f, self.api);
        if view.has_errors() {
            self.session.record_syntax_skipped(f.path);
            return;
        }
        let view: &PsiView = &view;
        let cx = FileCx { f, view };
        let config = Config { node: ConfigNode { root: self.config.clone(), path: vec![self.meta.set.to_string(), self.meta.id.to_string()] }, api: self.api };
        let scope = Scope { cx, api: self.api, strings: RefCell::new(Vec::new()) };
        let place = |found: Vec<Reported>| -> Result<Vec<_>, Stop> {
            let mut raws = Vec::with_capacity(found.len());
            for r in &found {
                if let Some(id) = r.id.as_deref().filter(|id| *id != self.meta.id) {
                    return Err(Stop::unsupported(format!("reports under the issue id `{id}`, not the rule's `{}`", self.meta.id)));
                }
                raws.push(run::to_raw_checked(&cx, out.rule, r).map_err(Stop::unsupported)?);
            }
            Ok(raws)
        };
        // What Kotlin would throw unwinds to here: detekt would have failed the run, so the rule reports nothing at all.
        CATCHING.set(true);
        let r = catch_unwind(AssertUnwindSafe(|| (self.run)(&scope, &config)));
        CATCHING.set(false);
        match r.map_err(stop_of).and_then(place) {
            Ok(raws) => out.raw.extend(raws),
            Err(stop) => self.session.record_stop(self.meta.set, self.meta.id, f.path, stop),
        }
    }
}

fn stop_of(p: Box<dyn std::any::Any + Send>) -> Stop {
    match p.downcast::<Stop>() {
        Ok(s) => *s,
        Err(p) => Stop::new(StopKind::Unsupported, format!("the rule panicked: {}", p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())),
    }
}

thread_local!(static CATCHING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
/// Whether this thread is in a converted rule, whose panic stops the rule alone.
pub(crate) fn catching() -> bool {
    CATCHING.get()
}

/// The configuration each converted rule reads: the project's over its module's own `config/config.yml`.
pub(crate) fn attach(cfg: &mut crate::config::Config, registry: &Registry) {
    for r in &registry.kt {
        if let Some(b) = r.bundled_config() {
            let m = r.meta();
            let y = run::effective_config(cfg, Some(&crate::yaml::parse(b)));
            cfg.rule_source_configs.insert((m.set, m.id), y);
        }
    }
}
