//! Rules: what one is, how it reports, and the list of all of them.
//!
//! A detekt rule (`KtRule`) names the node kinds it wants and is called once per such node, during
//! the one walk every Kotlin file gets; all rules share that walk. A lint check (`LintCheck`) is
//! lint's detector: it owns one or more issues, and can look at Kotlin nodes, XML elements and
//! attributes, Gradle scripts, and, once every file has been seen, at facts gathered across the
//! whole project. Rules hold no per-file state, so one instance serves every thread.

use crate::config::RuleConfig;
use crate::kotlin::{KtFile, K, T};
use crate::project::{Project, ProjectSink};
use crate::xml::{Attr, XmlFile};

pub mod android;
pub mod prelude;
pub mod psi;

// The built-in rules themselves: public for greenlight's own tests and tools, not for rule crates.
#[doc(hidden)] // internal, not semver-stable
#[allow(rustdoc::all)] // hidden: their docs (upstream URLs, regexes) are for readers of the source
pub mod detekt;
#[doc(hidden)] // internal, not semver-stable
pub mod detekt_versions;
#[doc(hidden)] // internal, not semver-stable
pub mod inventory;
#[doc(hidden)] // internal, not semver-stable
pub mod ktlint;
#[doc(hidden)] // internal, not semver-stable
#[allow(rustdoc::all)] // hidden: their docs (upstream URLs, regexes) are for readers of the source
pub mod lint;
#[doc(hidden)] // internal, not semver-stable
pub mod own;

/// Where a rule comes from: which tool's rule it reports as, or whose rule it is.
///
/// `#[non_exhaustive]`: a rule crate that matches on it needs a `_` arm, so that a later origin is
/// not a breaking change.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Origin {
    /// A rule that reports what detekt's rule of the same id reports.
    Detekt,
    /// A check that reports what Android lint's issue of the same id reports.
    Lint,
    /// A project's own rule, from a rule pack (`custom`) or a Rust rule crate.
    Custom,
    /// A rule that reports what ktlint's rule of the same id (`standard:no-semi`) reports.
    Ktlint,
    /// greenlight's own rules (`rules::own`): no upstream tool. Off unless `greenlight.toml`
    /// turns a set or a rule on (`[greenlight.<set>] enabled = true`); see `docs/OWN-RULES.md`.
    Greenlight,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

pub struct RuleMeta {
    pub id: &'static str,
    pub origin: Origin,
    /// detekt's rule set (`style`, `complexity`, …) or lint's category.
    pub set: &'static str,
    pub default_active: bool,
    pub severity: Severity,
    /// Path globs the rule skips unless its configuration says otherwise (detekt's default
    /// `excludes`, mostly test source sets).
    pub default_excludes: &'static [&'static str],
    /// Other names `@Suppress` accepts for this rule.
    pub aliases: &'static [&'static str],
}

/// What kind of Android resource file an XML document is, from the directory it is in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum XmlKind {
    Manifest,
    Layout,
    Values,
    Drawable,
    Mipmap,
    Menu,
    Xml,
    Navigation,
    Color,
    Anim,
    Animator,
    Transition,
    Font,
    Raw,
    /// `res/interpolator*`. A check that asks for `Other` gets these files too (they were `Other`
    /// before this kind existed).
    Interpolator,
    Other,
}

/// Every kind of XML file, for a check that looks at all of them.
pub const ALL_XML: &[XmlKind] = &[
    XmlKind::Manifest,
    XmlKind::Layout,
    XmlKind::Values,
    XmlKind::Drawable,
    XmlKind::Mipmap,
    XmlKind::Menu,
    XmlKind::Xml,
    XmlKind::Navigation,
    XmlKind::Color,
    XmlKind::Anim,
    XmlKind::Animator,
    XmlKind::Transition,
    XmlKind::Font,
    XmlKind::Raw,
    XmlKind::Interpolator,
    XmlKind::Other,
];

/// Every resource file, but not the manifest.
pub const ALL_RESOURCES: &[XmlKind] = &[
    XmlKind::Layout,
    XmlKind::Values,
    XmlKind::Drawable,
    XmlKind::Mipmap,
    XmlKind::Menu,
    XmlKind::Xml,
    XmlKind::Navigation,
    XmlKind::Color,
    XmlKind::Anim,
    XmlKind::Animator,
    XmlKind::Transition,
    XmlKind::Font,
    XmlKind::Raw,
    XmlKind::Interpolator,
    XmlKind::Other,
];

/// For `LintCheck::elements` / `attributes`: every element, or every attribute.
pub const ALL: &[&str] = &["*"];

pub trait KtRule: Send + Sync {
    fn meta(&self) -> &'static RuleMeta;
    /// Read this rule's options. Called once, before any file.
    fn configure(&mut self, _cfg: &RuleConfig) {}
    /// The node kinds `node` should be called for.
    fn kinds(&self) -> &'static [K] {
        &[]
    }
    fn node(&self, _f: &KtFile, _n: u32, _out: &mut Sink) {}
    /// A rule converted from a detekt rule's source: its module's own `config/config.yml`.
    fn bundled_config(&self) -> Option<&'static str> {
        None
    }
    /// A converted rule: the files it was made from (`rulesrc::converted`).
    fn made_from(&self) -> Option<crate::rulesrc::converted::MadeFrom> {
        None
    }
    /// Called once per file, before its nodes; for rules about lines, comments or the file itself.
    fn file(&self, _f: &KtFile, _out: &mut Sink) {}
    /// The token kinds `token` should be called for (ktlint's rules visit leaves as well as
    /// nodes): the engine walks the tokens once, after the nodes, for every rule that asks.
    fn tokens(&self) -> &'static [T] {
        &[]
    }
    fn token(&self, _f: &KtFile, _t: u32, _out: &mut Sink) {}
    /// Whether `gap` should be called (rules about white space and comments).
    fn wants_gaps(&self) -> bool {
        false
    }
    /// Called, in the same token walk, for every non-empty run of white space and comments: the
    /// bytes `from..to` before token `t` (`t` is the end-of-file marker for the file's tail).
    fn gap(&self, _f: &KtFile, _t: u32, _from: u32, _to: u32, _out: &mut Sink) {}

    // Rules that need names and types resolved run in a second pass, when every file's
    // declarations are known (`crate::sem`). `cx.f` is the file.
    /// The node kinds `sem_node` should be called for.
    ///
    /// The second-pass hooks (`sem_kinds`, `sem_node`, `wants_sem_file`, `sem_file`) are how
    /// greenlight's built-in rules are written, and are not part of the crate's stable surface:
    /// their context, `Sem`, is the engine's own resolver. A rule crate's rule that needs types
    /// is written with [`crate::api::detekt`], whose type queries are.
    fn sem_kinds(&self) -> &'static [K] {
        &[]
    }
    fn sem_node(&self, _cx: &mut crate::sem::Sem, _n: u32, _out: &mut Sink) {}
    /// Whether `sem_file` should be called, once per file before its nodes.
    fn wants_sem_file(&self) -> bool {
        false
    }
    fn sem_file(&self, _cx: &mut crate::sem::Sem, _out: &mut Sink) {}
    /// Whether `sem_node` / `sem_file` should also run on Kotlin scripts (`*.kts`, `*.gradle.kts`).
    fn wants_scripts(&self) -> bool {
        false
    }
    /// Whether the rule runs only where detekt's own typed rules run (`type-resolution`): a
    /// source rule that implements 2.x `RequiresAnalysisApi`. Other `Origin::Custom` rules of the
    /// second pass run whatever it is.
    #[doc(hidden)]
    fn requires_detekt_types(&self) -> bool {
        false
    }

    /// The rule as `crate::api` runs it, for a plugin to run it with greenlight answering its
    /// type queries. Only `api::detekt::rule` makes one.
    #[doc(hidden)]
    fn portable(&self) -> Option<&dyn crate::api::Portable> {
        None
    }
}

/// Which phases of a check serve one of its issues: whose hooks may report it, or record a fact
/// that `finish` reads to report it (`LintCheck::issue_phases`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IssuePhases {
    /// The first pass over Kotlin files (`kt_file`, `node`).
    pub kotlin: bool,
    /// The second pass (`sem_file`, `sem_node`).
    pub typed: bool,
    /// `finish`.
    pub project: bool,
    /// The kinds of XML file, as bits `1 << (XmlKind as u32)`.
    pub xml: u32,
    /// The dependency declarations of build scripts (`gradle_kinds`, `gradle_node`,
    /// `gradle_dependency`).
    pub gradle: bool,
    /// The calls of the dependency blocks of build scripts (`gradle_kinds`, `gradle_node`,
    /// `gradle_method_call`).
    pub gradle_calls: bool,
}

/// The phases that serve any of several issues (`Engine::new` folds those of the issues on). A
/// phase added to `IssuePhases` is added here, and nowhere else in the fold.
impl std::ops::BitOr for IssuePhases {
    type Output = IssuePhases;
    fn bitor(self, o: IssuePhases) -> IssuePhases {
        IssuePhases { kotlin: self.kotlin || o.kotlin, typed: self.typed || o.typed, project: self.project || o.project, xml: self.xml | o.xml, gradle: self.gradle || o.gradle, gradle_calls: self.gradle_calls || o.gradle_calls }
    }
}

/// A lint detector: one piece of logic reporting one or more issues.
///
/// It says which files it looks at by which hooks it asks for, exactly as a lint `Detector` does
/// with `getApplicableElements`, `getApplicableAttributes` and its scanners. A finding names the
/// issue it is for: `out.report(&ISSUE, …)`.
pub trait LintCheck: Send + Sync {
    /// The issues this check can report. A check runs if any of them is on.
    fn issues(&self) -> &'static [&'static RuleMeta];
    fn configure(&mut self, _cfg: &RuleConfig) {}

    /// For a check whose hooks each serve only some of its issues (a plugin, which bundles many
    /// rules as one check): per issue, index for index with `issues`, the phases that serve it.
    /// The engine then enters a phase of the check only where an issue that phase serves is on,
    /// or is on in the run and served by `finish` too (whose facts come from every file). The
    /// check's own hooks (`wants_kt_file`, `wants_sem_file`, `xml_kinds`, `wants_project`) still
    /// say what it has at all. `None`: every hook may serve every issue.
    #[doc(hidden)]
    fn issue_phases(&self) -> Option<&[IssuePhases]> {
        None
    }

    // Kotlin sources.
    /// The node kinds `node` should be called for, in `.kt` files.
    fn kinds(&self) -> &'static [K] {
        &[]
    }
    fn node(&self, _f: &KtFile, _n: u32, _out: &mut Sink) {}
    /// Whether `kt_file` should be called, once per `.kt` file before its nodes.
    fn wants_kt_file(&self) -> bool {
        false
    }
    fn kt_file(&self, _f: &KtFile, _out: &mut Sink) {}

    // Kotlin sources with names and types resolved: the second pass, when every file's
    // declarations are known (`lint::types`). `cx.f` is the file, `cx.sem` the resolver the
    // detekt rules use. A check that asks for neither hook costs a run nothing; one that does
    // makes the run read the libraries. What `cx` cannot say is unknown, and unknown is silent.
    /// The node kinds `sem_node` should be called for, in `.kt` files.
    ///
    /// The second-pass hooks (`sem_kinds`, `sem_node`, `wants_sem_file`, `sem_file`) are how
    /// greenlight's built-in checks are written, and are not part of the crate's stable surface:
    /// their context, `Typed`, is the engine's own resolver. A rule crate's check that needs types
    /// is written with [`crate::api::lint`], whose type queries are.
    fn sem_kinds(&self) -> &'static [K] {
        &[]
    }
    /// Which of `issues` the second pass reports (or records the facts `finish` reports them
    /// from), where not all of them are: the others are decided without types, and count as such
    /// (`Registry::typed`). `None`: all of them, when the check has a second pass.
    fn typed_issues(&self) -> Option<&'static [&'static RuleMeta]> {
        None
    }
    fn sem_node(&self, _cx: &mut lint::types::Typed, _n: u32, _out: &mut Sink) {}
    /// Whether `sem_file` should be called, once per `.kt` file before its nodes.
    fn wants_sem_file(&self) -> bool {
        false
    }
    fn sem_file(&self, _cx: &mut lint::types::Typed, _out: &mut Sink) {}
    /// Whether `sem_prepare` should be called before the second pass.
    fn wants_sem_prepare(&self) -> bool {
        false
    }
    /// Once before the second pass, when it runs: the facts this check noted in pass one, as
    /// `(tag, a, b, c, n)`, in no particular order; so that the second pass can work out only
    /// what those facts ask about.
    fn sem_prepare(&self, _facts: &mut dyn Iterator<Item = (u16, &[u8], &[u8], &[u8], u64)>) {}
    /// Whether `sem_prepare_gradle` should be called before the second pass.
    fn wants_gradle_plugins(&self) -> bool {
        false
    }
    /// Once before the second pass, when it runs: the project's root, its module directories
    /// (sorted, relative to the root, `""` for the root), and the plugins its build scripts
    /// apply, from pass one's `core::GRADLE_PLUGIN` facts, as `(script path, id as written)`
    /// (a `libs.plugins.` alias unresolved), in no particular order.
    fn sem_prepare_gradle(&self, _root: &std::path::Path, _modules: &[String], _plugins: &mut dyn Iterator<Item = (&str, &[u8])>) {}
    /// Whether `sem_node` / `sem_file` should also run on Kotlin scripts (`*.kts`, `*.gradle.kts`).
    fn wants_scripts(&self) -> bool {
        false
    }
    /// Whether `sem_node` / `sem_file` require external library classes on the classpath
    /// (Android SDK, AndroidX, Compose, JDK) and can be skipped when `cfg.classpath.is_empty()`.
    /// Override to `false` only for checks that resolve purely project-local Kotlin declarations.
    fn sem_needs_classpath(&self) -> bool {
        true
    }
    /// Annotation-reach sets queried via `Typed::may_be_annotated` or `Classpath::annotated_names`.
    /// When a check is active on the typed pass, `Engine::sem_pass` pre-scans all uncached sets in
    /// one pass over the classpath archives instead of decompressing every archive per check.
    fn wanted_annotations(&self) -> &'static [&'static [&'static str]] {
        &[]
    }

    // Gradle Kotlin scripts (`*.gradle.kts`), parsed as Kotlin.
    fn gradle_kinds(&self) -> &'static [K] {
        &[]
    }
    fn gradle_node(&self, _f: &KtFile, _n: u32, _out: &mut Sink) {}
    /// Whether `gradle_dependency` serves the check: it is handed the dependency declarations of
    /// the modules' build scripts (`lint::gradle::declared_dependency`). In the host a check
    /// subscribes by its Gradle hooks (`gradle_kinds` with `K::Call`, `gradle_node`); this says
    /// so to a plugin's export (`export_plugin!`), whose host hands it the declarations.
    #[doc(hidden)]
    fn wants_gradle_dependencies(&self) -> bool {
        false
    }
    #[doc(hidden)]
    fn gradle_dependency(&self, _dep: &crate::api::lint::GradleDependency, _out: &mut Sink) {}
    /// Whether `gradle_method_call` serves the check: it is handed the calls of the dependency
    /// blocks of the modules' build scripts (`lint::gradle::method_call`), as
    /// `wants_gradle_dependencies` says for the declarations.
    #[doc(hidden)]
    fn wants_gradle_method_calls(&self) -> bool {
        false
    }
    #[doc(hidden)]
    fn gradle_method_call(&self, _call: &crate::api::lint::GradleMethodCall, _out: &mut Sink) {}

    // XML: resource files and manifests.
    /// The kinds of XML file this check looks at. Empty: none.
    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[]
    }
    /// Element names `element` should be called for (`ALL` for every element).
    fn elements(&self) -> &'static [&'static str] {
        &[]
    }
    /// Attribute names, without namespace prefix, `attribute` should be called for (`ALL` for
    /// every attribute). The check tests the prefix itself (`f.is_android(a)`).
    fn attributes(&self) -> &'static [&'static str] {
        &[]
    }
    fn element(&self, _f: &XmlFile, _e: u32, _out: &mut Sink) {}
    fn attribute(&self, _f: &XmlFile, _e: u32, _a: &Attr, _out: &mut Sink) {}
    /// Whether `xml_file` should be called, once per XML file before its elements.
    fn wants_xml_file(&self) -> bool {
        false
    }
    fn xml_file(&self, _f: &XmlFile, _out: &mut Sink) {}
    /// Whether `xml_file` reads the file's text rather than its elements, as lint's whole-file
    /// scanners (`OtherFileScanner`) do: then it runs on XML files lint's parser rejects too
    /// (where no element hook and no resource fact does).
    fn reads_raw_text(&self) -> bool {
        false
    }

    // The project as a whole.
    /// Whether `finish` should be called. Such a check may record facts while files go by
    /// (`out.fact(…)`) and reads them, and the facts every project check shares (resources
    /// defined and used, classes declared), in `finish`.
    fn wants_project(&self) -> bool {
        false
    }
    /// Whether this check reads `.greenlight/model` (`Project::model`) even without semantic types.
    fn wants_model(&self) -> bool {
        false
    }
    /// Whether a part of this check outside the second pass (`finish`, say) reads library classes
    /// from the run's classpath (`Project::classpath`). `--no-types` reads no library: with a
    /// classpath given, such a check is off whole then, as a check of the second pass is.
    fn reads_classpath(&self) -> bool {
        false
    }
    fn finish(&self, _p: &Project, _out: &mut ProjectSink) {}

    /// The Kotlin hooks of the check as `crate::api` runs them, for a plugin to run them with
    /// greenlight answering their type queries. Only `api::lint::detector` makes one.
    #[doc(hidden)]
    fn portable(&self) -> Option<&dyn crate::api::Portable> {
        None
    }
}

/// A finding before it has a file: where in the file, and what to say.
pub struct Raw {
    pub rule: u16,
    pub off: u32,
    /// The node (Kotlin) or element (XML) it is about, for suppression. `u32::MAX` for none.
    pub node: u32,
    pub msg: String,
    /// `0`: the position is `off`. `FILE_LEVEL`: the file as a whole (no line or column).
    /// Otherwise an explicit 1-based line, with `col`.
    pub line: u32,
    pub col: u32,
    /// The severity of this finding, when it is not its rule's (lint's `Incident.overrideSeverity`).
    pub severity: Option<Severity>,
    /// The byte range whose text is the signature of the entity detekt gives the finding, when it
    /// is not the node's own: a leaf (a keyword, an arrow, white space). `NO_SIG` otherwise.
    pub sig: (u32, u32),
    /// What detekt 2.0.0-alpha.5 and alpha.6 name a ktlint wrapper finding by
    /// (`Entity.from(node.psi)`: the node the ktlint rule was visiting when it emitted):
    /// `(SIG_NODE, node)` for a node, the bytes of a leaf, `NO_SIG` for none. A baseline import
    /// tries its signature when the finding's own matches nothing.
    pub alt: (u32, u32),
}

/// One replacement in a file's text, offered with a finding (`Sink::fix`): bytes `start..end` of
/// the file as the engine read it (line ends normalized to `\n`) become `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub start: u32,
    pub end: u32,
    pub text: String,
}

/// `Raw::sig` for a finding whose entity is the node it is about.
pub const NO_SIG: (u32, u32) = (u32::MAX, 0);

/// `Raw::sig.0` for a finding whose entity is another node, `Raw::sig.1`: detekt's rules that report
/// about one element and name another (`Entity.from(element, elementForSignature)`).
pub const SIG_NODE: u32 = u32::MAX - 1;

/// `Raw::line` for a finding about a whole file: lint's `Location.create(file)`, reported without a
/// line or column.
pub const FILE_LEVEL: u32 = u32::MAX;

/// A range of the fact store's bytes: a name, a value, whatever a fact needs to carry.
#[derive(Clone, Copy, Default, Debug)]
pub struct Str {
    pub start: u32,
    pub len: u32,
}

/// Something a check noted about one place in one file, to be read when all files have been seen.
#[derive(Clone, Copy, Debug)]
pub struct Fact {
    /// The check that recorded it (`CORE` for the shared ones).
    pub owner: u16,
    /// What kind of fact, in the owner's own numbering.
    pub tag: u16,
    pub file: u32,
    pub off: u32,
    /// The node or element it is about (`u32::MAX` for none); meaningless once its file is gone,
    /// kept only until the engine has read the suppressions around it.
    pub node: u32,
    pub line: u32,
    pub col: u32,
    pub anchor: u32,
    pub a: Str,
    pub b: Str,
    pub c: Str,
    /// Issue ids suppressed at this place (`tools:ignore`, `@Suppress`), comma-separated.
    pub ignore: Str,
    pub n: u64,
}

/// The owner of the facts every project check may read.
pub const CORE: u16 = u16::MAX;

/// Facts recorded by one thread: the facts and the bytes their strings point into.
#[derive(Default)]
pub struct FactBuf {
    pub facts: Vec<Fact>,
    pub bytes: Vec<u8>,
    /// Hashes of names mentioned in code (see `Sink::mention`).
    pub mentions: std::collections::HashSet<u64, IdHash>,
    /// Hashes of names declared in Kotlin sources (see `Project::declares`).
    pub declared: std::collections::HashSet<u64, IdHash>,
}

impl FactBuf {
    pub fn put(&mut self, s: &[u8]) -> Str {
        let start = self.bytes.len() as u32;
        self.bytes.extend_from_slice(s);
        Str { start, len: s.len() as u32 }
    }
}

/// A hasher for keys that are already hashes.
#[derive(Default, Clone, Copy)]
pub struct IdHash;

impl std::hash::BuildHasher for IdHash {
    type Hasher = IdHasher;
    fn build_hasher(&self) -> IdHasher {
        IdHasher(0)
    }
}

pub struct IdHasher(u64);

impl std::hash::Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 << 8) | b as u64;
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }
}

/// FNV-1a, 64 bits: the hash of a name wherever greenlight compares names across files.
#[inline]
pub fn name_hash(s: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in s {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Where a rule reports. The engine sets it up before calling each rule.
pub struct Sink {
    /// The rule being run, for a `KtRule`.
    pub rule: u16,
    pub raw: Vec<Raw>,
    /// The issues of the lint check being run, and the index of the first of them.
    pub issues: &'static [&'static RuleMeta],
    pub base: u16,
    /// The lint check being run: the owner of the facts it records.
    pub owner: u16,
    pub facts: FactBuf,
    /// Per rule (index as in `Registry::metas`): whether it is on in this run (configuration,
    /// `--only`), whatever file is being checked. What `is_enabled` reads.
    pub enabled: Vec<bool>,
    /// The `.editorconfig` in effect for the file being checked, when a ktlint rule runs
    /// (`crate::rules::ktlint::props`).
    pub ktlint: Option<std::sync::Arc<crate::editorconfig::Props>>,
    /// Cached `PsiView` for the file currently being checked, shared across all `--rule-sources`
    /// rules running on that file.
    pub(crate) psi_view: Option<(crate::rulesrc::spec::ApiGen, std::rc::Rc<crate::rulesrc::psi::PsiView>)>,
    /// The edits offered with the findings in `raw` (`fix`), by the finding's index there.
    pub(crate) fixes: Vec<(u32, Edit)>,
}

impl Sink {
    pub fn new() -> Sink {
        Sink { rule: 0, raw: Vec::new(), issues: &[], base: 0, owner: 0, facts: FactBuf::default(), enabled: Vec::new(), ktlint: None, psi_view: None, fixes: Vec::new() }
    }

    pub(crate) fn get_psi_view(&mut self, f: &KtFile, gen: crate::rulesrc::spec::ApiGen) -> std::rc::Rc<crate::rulesrc::psi::PsiView> {
        if let Some((g, ref v)) = self.psi_view {
            if g == gen {
                return v.clone();
            }
        }
        let v = crate::rulesrc::psi::view_for(f, gen);
        self.psi_view = Some((gen, v.clone()));
        v
    }

    #[inline]
    fn push(&mut self, rule: u16, node: u32, off: u32, line: u32, col: u32, severity: Option<Severity>, msg: String) {
        self.raw.push(Raw { rule, off, node, msg, line, col, severity, sig: NO_SIG, alt: NO_SIG });
    }

    /// The finding just reported has the entity of another node (`Entity.from(reported, node)`):
    /// its signature, in a detekt baseline, is that node's.
    pub fn sig_node(&mut self, node: u32) {
        if let Some(r) = self.raw.last_mut() {
            r.sig = (SIG_NODE, node);
        }
    }

    /// The finding just reported has the entity of the leaf at these bytes (`Entity.from(leaf)`):
    /// its signature, in a detekt baseline, is the leaf's text.
    pub fn sig_span(&mut self, start: u32, end: u32) {
        if let Some(r) = self.raw.last_mut() {
            r.sig = (start, end);
        }
    }

    /// The finding just reported was emitted while a ktlint rule was visiting the leaf at these
    /// bytes (`Raw::alt`): what detekt 2.0.0-alpha.5/alpha.6's ktlint wrapper names it by.
    pub fn visiting_leaf(&mut self, start: u32, end: u32) {
        if let Some(r) = self.raw.last_mut() {
            r.alt = (start, end);
        }
    }

    /// The finding just reported was emitted while a ktlint rule was visiting node `n` (`Raw::alt`).
    pub fn sig_visiting(&mut self, n: u32) {
        if let Some(r) = self.raw.last_mut() {
            r.alt = (SIG_NODE, n);
        }
    }

    /// Offer an edit that fixes the finding just reported: bytes `start..end` of the file become
    /// `text`. Call again for more edits of the same fix (they must not overlap). Kept for
    /// greenlight's own rules only (`rules::own`); the engine drops it for any other.
    pub fn fix(&mut self, edit: Edit) {
        if let Some(i) = self.raw.len().checked_sub(1) {
            self.fixes.push((i as u32, edit));
        }
    }

    /// Forget the findings and the edits offered with them.
    pub(crate) fn clear_raw(&mut self) {
        self.raw.clear();
        self.fixes.clear();
    }

    // --- detekt rules: one rule, one id -----------------------------------------------------

    /// Report at a byte offset, about a node (which decides what `@Suppress` applies).
    #[inline]
    pub fn at(&mut self, node: u32, off: u32, msg: impl Into<String>) {
        self.push(self.rule, node, off, 0, 0, None, msg.into());
    }

    /// Report at an explicit 1-based line and column (UTF-16 units, as detekt counts), about a
    /// node. For positions detekt computes arithmetically, which may lie past a line's end.
    pub fn at_line_col(&mut self, node: u32, line: u32, col: u32, msg: impl Into<String>) {
        self.push(self.rule, node, 0, line.max(1), col.max(1), None, msg.into());
    }

    /// Report at the start of a node.
    pub fn node(&mut self, f: &KtFile, n: u32, msg: impl Into<String>) {
        let off = f.span(n).0;
        self.at(n, off, msg);
    }

    /// Report at a declaration's name (or at its start, if it has none).
    pub fn name(&mut self, f: &KtFile, decl: u32, msg: impl Into<String>) {
        let at = f.name_node(decl).unwrap_or(decl);
        let off = f.span(at).0;
        self.at(decl, off, msg);
    }

    /// Report at a declaration's name, as `name` does, where detekt's entity is the identifier
    /// itself (`Entity.from(declaration.nameIdentifier)`, not `Entity.atName(declaration)`): a
    /// baseline names the finding by the identifier after the classes around it, the declaration
    /// itself among them when it is a class (`Outer.A$A`).
    pub fn name_leaf(&mut self, f: &KtFile, decl: u32, msg: impl Into<String>) {
        self.name(f, decl, msg);
        if let Some(at) = f.name_node(decl) {
            let (s, e) = f.span(at);
            self.sig_span(s, e);
        }
    }

    /// Report at a token of a node.
    pub fn tok(&mut self, f: &KtFile, n: u32, tok: u32, msg: impl Into<String>) {
        self.at(n, f.tok(tok).start, msg);
        self.sig_span(f.tok(tok).start, f.tok(tok).end);
    }

    /// Report a ktlint finding at a byte offset (ktlint's `emit(offset, …)`): ktlint decides
    /// suppression by the offset, not by a node.
    #[inline]
    pub fn ktlint(&mut self, off: u32, msg: impl Into<String>) {
        self.push(self.rule, u32::MAX, off, 0, 0, None, msg.into());
    }

    // --- lint checks: the finding names its issue -------------------------------------------

    #[inline]
    fn issue_index(&self, issue: &'static RuleMeta) -> u16 {
        let i = self.issues.iter().position(|m| std::ptr::eq(*m, issue)).expect("a check reports only the issues it lists in issues()");
        self.base + i as u16
    }

    /// Report an issue at a byte offset, about a Kotlin node or an XML element (which decides
    /// what `@Suppress` or `tools:ignore` applies; `u32::MAX` for neither).
    pub fn report(&mut self, issue: &'static RuleMeta, node: u32, off: u32, msg: impl Into<String>) {
        let rule = self.issue_index(issue);
        self.push(rule, node, off, 0, 0, None, msg.into());
    }

    /// Whether an issue of the running check is on in this run (lint's `context.isEnabled(ISSUE)`):
    /// detectors that branch on it report differently when some of their issues are off.
    pub fn is_enabled(&self, issue: &'static RuleMeta) -> bool {
        match self.issues.iter().position(|m| std::ptr::eq(*m, issue)) {
            Some(i) => self.enabled.get(self.base as usize + i).copied().unwrap_or(true),
            None => false,
        }
    }

    /// Report an issue with a severity of its own (lint's `Incident.overrideSeverity`); `None` is
    /// the issue's (configured) severity.
    pub fn report_with(&mut self, issue: &'static RuleMeta, node: u32, off: u32, severity: Option<Severity>, msg: impl Into<String>) {
        let rule = self.issue_index(issue);
        self.push(rule, node, off, 0, 0, severity, msg.into());
    }

    /// Report an issue at an explicit 1-based line and column (UTF-16 units).
    pub fn report_line_col(&mut self, issue: &'static RuleMeta, node: u32, line: u32, col: u32, msg: impl Into<String>) {
        let rule = self.issue_index(issue);
        self.push(rule, node, 0, line.max(1), col.max(1), None, msg.into());
    }

    /// Report an issue about the file as a whole (lint's `Location.create(file)`): no line, no
    /// column. Suppressed only by configuration (`lint.xml`), as in lint.
    pub fn report_file(&mut self, issue: &'static RuleMeta, msg: impl Into<String>) {
        let rule = self.issue_index(issue);
        self.push(rule, u32::MAX, 0, FILE_LEVEL, 0, None, msg.into());
    }

    /// Report an issue at an element as lint's `getElementLocation(element)` does: its `<` when
    /// the whole element, end tag included, is on one line, else its name.
    pub fn report_element(&mut self, issue: &'static RuleMeta, f: &XmlFile, e: u32, msg: impl Into<String>) {
        self.report(issue, e, f.element_location(e), msg);
    }

    /// Report an issue at the start of a Kotlin node.
    pub fn report_node(&mut self, issue: &'static RuleMeta, f: &KtFile, n: u32, msg: impl Into<String>) {
        self.report(issue, n, f.span(n).0, msg);
    }

    /// Report an issue at a declaration's name.
    pub fn report_name(&mut self, issue: &'static RuleMeta, f: &KtFile, decl: u32, msg: impl Into<String>) {
        let at = f.name_node(decl).unwrap_or(decl);
        self.report(issue, decl, f.span(at).0, msg);
    }

    /// Report an issue at an XML element (its `<`).
    pub fn report_elem(&mut self, issue: &'static RuleMeta, f: &XmlFile, e: u32, msg: impl Into<String>) {
        self.report(issue, e, f.doc.elems[e as usize].start, msg);
    }

    /// Report an issue at an XML attribute (the start of its name), as lint does for
    /// `context.getLocation(attribute)`.
    pub fn report_attr(&mut self, issue: &'static RuleMeta, e: u32, a: &Attr, msg: impl Into<String>) {
        self.report(issue, e, a.name_start, msg);
    }

    /// Report an issue at an XML attribute's value, as lint does for `getValueLocation`.
    pub fn report_value(&mut self, issue: &'static RuleMeta, e: u32, a: &Attr, msg: impl Into<String>) {
        self.report(issue, e, a.value_start, msg);
    }

    // --- facts ------------------------------------------------------------------------------

    /// Note something about this place for `finish` to read: a tag of the check's own choosing,
    /// up to three strings and a number. `node` is the Kotlin node or XML element it is about.
    pub fn fact(&mut self, tag: u16, node: u32, off: u32, a: &[u8], b: &[u8], c: &[u8], n: u64) {
        self.fact_as(self.owner, tag, node, off, a, b, c, n);
    }

    pub(crate) fn fact_as(&mut self, owner: u16, tag: u16, node: u32, off: u32, a: &[u8], b: &[u8], c: &[u8], n: u64) {
        let a = self.facts.put(a);
        let b = self.facts.put(b);
        let c = self.facts.put(c);
        self.facts.facts.push(Fact { owner, tag, file: 0, off, node, line: 0, col: 0, anchor: 0, a, b, c, ignore: Str::default(), n });
    }

    /// Note that code mentions a name, for checks that ask whether anything in the project does
    /// (`Project::mentioned`).
    #[inline]
    pub fn mention(&mut self, name: &[u8]) {
        self.facts.mentions.insert(name_hash(name));
    }

    /// Note that Kotlin code declares a name (`Project::declares`, `declares_function`).
    #[inline]
    pub(crate) fn declare(&mut self, name: &[u8], function: bool) {
        let h = name_hash(name);
        self.facts.declared.insert(h);
        if function {
            self.facts.declared.insert(h ^ crate::project::FUN_SALT);
        }
    }
}

impl Default for Sink {
    fn default() -> Sink {
        Sink::new()
    }
}

type Extension = Box<dyn Fn(&mut Registry) + Send + Sync>;

static EXTENSION: std::sync::OnceLock<Extension> = std::sync::OnceLock::new();

/// Add rules of your own to every registry greenlight builds (`greenlight::cli::run_with` calls this).
/// Only the first call counts.
pub fn extend_registry(extend: impl Fn(&mut Registry) + Send + Sync + 'static) {
    let _ = EXTENSION.set(Box::new(extend));
}

/// Whether `extend_registry` added rules of a crate's own to every registry.
pub fn registry_extended() -> bool {
    EXTENSION.get().is_some()
}

pub struct Registry {
    pub kt: Vec<Box<dyn KtRule>>,
    pub checks: Vec<Box<dyn LintCheck>>,
}

impl Registry {
    pub fn all() -> Registry {
        let mut r = Registry::builtin();
        if let Some(extend) = EXTENSION.get() {
            extend(&mut r);
        }
        r
    }

    /// greenlight's own rules, without those `extend_registry` adds.
    pub fn builtin() -> Registry {
        let mut r = Registry { kt: Vec::new(), checks: Vec::new() };
        detekt::register(&mut r);
        lint::register(&mut r);
        ktlint::register(&mut r);
        // Last: off unless the configuration turns them on, and after every other rule, so no
        // other rule's index changes.
        own::register(&mut r);
        r
    }

    /// Every rule's metadata: detekt and ktlint rules first, then each lint check's issues in turn. A rule's
    /// index here is its id everywhere else in the engine.
    pub fn metas(&self) -> Vec<&'static RuleMeta> {
        self.kt.iter().map(|r| r.meta()).chain(self.checks.iter().flat_map(|c| c.issues().iter().copied())).collect()
    }

    /// Parallel to `metas`: whether each rule needs names and types (has a part in the second
    /// pass). A lint check's issues share its answer, as they share its code, but for those its
    /// `typed_issues` leaves out (`compose_runtime`'s, a plugin's with per-rule phases).
    pub fn typed(&self) -> Vec<bool> {
        let kt = self.kt.iter().map(|r| !r.sem_kinds().is_empty() || r.wants_sem_file());
        let checks = self.checks.iter().flat_map(|c| {
            let typed = !c.sem_kinds().is_empty() || c.wants_sem_file();
            let only = c.typed_issues();
            c.issues().iter().map(move |m| typed && only.is_none_or(|o| o.iter().any(|x| std::ptr::eq(*x, *m))))
        });
        kt.chain(checks).collect()
    }
}
