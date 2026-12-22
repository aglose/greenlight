//! The keep annotation library's lint: `androidx.annotation.keep:keep` without its Gradle plugin.
//!
//! Source: https://github.com/androidx/androidx/tree/androidx-main/annotation/keep/lint
//! (`KeepAnnotationPluginDetector`), as shipped in the `lint.jar` of keep-android 1.0.0-alpha01.
//! Issues:
//! - MissingKeepAnnotationPlugin: Missing Keep Annotation Gradle Plugin (gradle)
//!
//! A build script that depends on the library and does not apply the plugin gets one finding, at
//! the first such dependency lint visits (`visited`). The detector goes by source texts (lint's `UastGradleVisitor`
//! names them, `gradle::dsl_property` and `gradle::call_names`), and so does greenlight:
//! - the dependency: an argument of a call in a block (or a receiver) with `dependencies` in its
//!   name, or in the one around it, that starts with `androidx.annotation.keep:keep` once
//!   unquoted, or ends with the accessor of a library of `gradle/libs.versions.toml` that is it;
//!   `group = "androidx.annotation.keep", name = "keep"`; and `project(":annotation:keep:keep")`
//!   anywhere;
//! - the plugin: `id("androidx.annotation.keep")` in `plugins { }`, `apply false` or not, `alias`
//!   of the catalog's plugin of that id, and any call of an `apply` with the id.
//!
//! lint loads the library's `lint.jar` only when the debug variant's main classpath has it
//! (`gradle_library`).
//!
//! What is left undecided (a miss, never an extra finding): Groovy scripts; an accessor of a
//! catalog lint's TOML parser reads otherwise than Gradle (`Catalog::irregular`); every script of a
//! project with another catalog that names the library or the plugin, which lint reads for
//! one module only.

use super::gradle::{call_names, dsl_property, is_module_build_script};
use super::gradle_library::{self, LintJar};
use super::hardware_id::call_start;
use crate::catalog::Catalog;
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static MISSING_KEEP_ANNOTATION_PLUGIN: RuleMeta = RuleMeta {
    id: "MissingKeepAnnotationPlugin",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&MISSING_KEEP_ANNOTATION_PLUGIN];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const LIBRARY: &str = "androidx.annotation.keep:keep";
const PLUGIN: &str = "androidx.annotation.keep";
const PROJECT: &[u8] = b":annotation:keep:keep";
const MESSAGE: &str = "The `androidx.annotation.keep:keep` dependency requires the `androidx.annotation.keep` plugin to be applied in this build file";

/// Facts of a script without the plugin's id: a dependency on the library (`a` empty), or one
/// whose text may be the accessor of its catalog entry (`a`); `n` is where it is (`visited`).
const DEPENDENCY: u16 = 1;
/// The argument of an `alias(…)` in `plugins { }` (`a`).
const PLUGIN_ALIAS: u16 = 2;
/// `gradle_library::record_declarations`.
const DECLARATION: u16 = 3;

static KEEP_ANDROID: LintJar = LintJar {
    artifacts: &["androidx.annotation.keep:keep", "androidx.annotation.keep:keep-android"],
    since: (0, 0, 0),
    by_platform: false,
    through: None,
};

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn gradle_kinds(&self) -> &'static [K] {
        &[K::File]
    }

    fn gradle_node(&self, f: &KtFile, _n: u32, out: &mut Sink) {
        if is_module_build_script(f) {
            script(f, out);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let dependencies = p.own(DEPENDENCY);
        if dependencies.is_empty() {
            return;
        }
        let Some(aliases) = Aliases::of(p) else { return };
        for of_script in dependencies.chunk_by(|a, b| a.file == b.file) {
            let Some(first) = first_visited(of_script.iter().filter(|d| p.s(d.a).is_empty() || aliases.library(p.str(d.a)))) else { continue };
            let plugin = p.own(PLUGIN_ALIAS).iter().any(|a| a.file == first.file && aliases.may_be_plugin(p.str(a.a)));
            if !plugin && gradle_library::analysed(p, first.file) && gradle_library::loaded(p, first.file, &KEEP_ANDROID, DECLARATION) {
                out.report(&MISSING_KEEP_ANNOTATION_PLUGIN, first, MESSAGE);
            }
        }
    }
}

/// The parts of a script in the order lint visits them (measured: `gradle_scripts/order-*`).
const PROPERTY: u64 = 0;
const STATEMENT: u64 = 1;
const DECLARATIONS: u64 = 2;
const UNKNOWN: u64 = 3;

/// When lint visits a node of a script: the initializers of the top-level properties come first,
/// then the statements, then the functions and classes. The part (above) in the high half, and in
/// the low half, 0 where lint goes by the text within the part, else what it does so in: a
/// function, or the node alone, as in a class or object (`gap-gradle_scripts/order-object`: the
/// properties come before the functions), in a `do … while` (the condition comes first) and in what
/// is called when it is no name, `a("x")("y")` (the arguments come first).
fn visited(f: &KtFile, n: u32) -> u64 {
    let tree = f.tree;
    // `Script > Block > top`.
    let is_script = |x: u32| tree.parent_of(x).is_some_and(|p| tree.k(p) == K::Script);
    let (mut top, mut under) = (n, n);
    let mut alone = false;
    while let Some(p) = tree.parent_of(top).filter(|&p| !is_script(p)) {
        (top, under) = (p, top);
        let called = tree.k(p) == K::Call && tree.first_child(p) == Some(under) && tree.k(under) != K::NameRef;
        alone |= called || matches!(tree.k(p), K::ClassBody | K::DoWhile | K::PropertyDelegate);
    }
    let (part, within) = match tree.k(top) {
        K::ScriptInitializer => (STATEMENT, 0),
        K::Property if !matches!(tree.k(under), K::PropertyAccessor | K::PropertyDelegate) => (PROPERTY, 0),
        K::Fun => (DECLARATIONS, top),
        K::Class | K::ObjectDeclaration => (DECLARATIONS, n),
        _ => (UNKNOWN, n),
    };
    let within = if alone { n } else { within };
    part << 32 | u64::from(within)
}

/// The first of a script's dependencies lint visits; `None` when greenlight cannot tell.
fn first_visited<'a>(dependencies: impl Iterator<Item = &'a Fact>) -> Option<&'a Fact> {
    let mut firsts: Vec<&Fact> = Vec::new();
    for d in dependencies {
        if firsts.iter().all(|x| x.n != d.n) {
            firsts.push(d);
        }
    }
    if firsts.len() > 1 && firsts.iter().any(|d| d.n >> 32 == UNKNOWN) {
        return None;
    }
    let part = firsts.iter().map(|d| d.n >> 32).min()?;
    let mut of_part = firsts.into_iter().filter(|d| d.n >> 32 == part);
    of_part.next().filter(|_| of_part.next().is_none())
}

/// Records what a build script says of the library and the plugin; nothing when it applies the
/// plugin by its id.
fn script(f: &KtFile, out: &mut Sink) {
    let tree = f.tree;
    // Node, the text that may be an accessor (empty: the library for certain).
    let mut dependencies: Vec<(u32, &[u8])> = Vec::new();
    let mut plugin_aliases: Vec<(u32, &[u8])> = Vec::new();
    for n in 0..tree.len() {
        // A name, the names around it, and the texts of its unnamed arguments.
        let (names, unnamed) = match tree.k(n) {
            K::Call => {
                let Some(names) = call_names(f, n) else { continue };
                let texts: Vec<&[u8]> = value_args(f, n).filter(|&a| !is_named_arg(f, a)).filter_map(|a| arg_expression(f, a)).map(|e| f.text(e)).collect();
                (names, texts)
            }
            K::Binary => {
                let Some(property) = dsl_property(f, n) else { continue };
                (property.names, vec![f.text(property.value)])
            }
            _ => continue,
        };
        let call = tree.k(n) == K::Call;
        let first = unnamed.first().map(|t| unquoted(t));
        match (&names.name[..], names.parent.as_deref()) {
            (b"apply", _) if call => {
                if named_text(f, n, b"plugin") == Some(PLUGIN.as_bytes()) || first == Some(PLUGIN.as_bytes()) {
                    return;
                }
            }
            (b"id", Some(b"plugins")) if first == Some(PLUGIN.as_bytes()) => return,
            (b"alias", Some(b"plugins")) => plugin_aliases.extend(first.map(|text| (n, text))),
            _ => {}
        }
        if names.parent.as_deref() == Some(b"plugins") && !call {
            continue;
        }
        if call && names.name == b"project" && named_text(f, n, b"path").or(first) == Some(PROJECT) {
            dependencies.push((n, b""));
            continue;
        }
        if !is_dependency_block(names.parent.as_deref()) && !is_dependency_block(names.parent_parent.as_deref()) {
            continue;
        }
        let by_name = call && named_text(f, n, b"group") == Some(PLUGIN.as_bytes()) && named_text(f, n, b"name") == Some(b"keep");
        if by_name || unnamed.iter().any(|t| is_library(unquoted(t))) {
            dependencies.push((n, b""));
            continue;
        }
        // An accessor ends with a name; a coordinate is no accessor.
        let accessor = unnamed.iter().map(|t| unquoted(t)).filter(|t| t.last().is_some_and(|b| b.is_ascii_alphanumeric()) && !t.contains(&b':'));
        dependencies.extend(accessor.map(|t| (n, t)));
    }
    if dependencies.is_empty() {
        return;
    }
    for (n, text) in dependencies {
        out.fact(DEPENDENCY, n, call_start(f, n), text, b"", b"", visited(f, n));
    }
    for (n, text) in plugin_aliases {
        out.fact(PLUGIN_ALIAS, n, f.span(n).0, text, b"", b"", 0);
    }
    gradle_library::record_declarations(f, DECLARATION, out);
}

/// `unquoteStringLiteral`: the text without the spaces around it, then without one pair of double
/// and one of single quotes.
fn unquoted(text: &[u8]) -> &[u8] {
    let without = |t: &'_ [u8], quote: u8| -> bool { t.len() >= 2 && t[0] == quote && t[t.len() - 1] == quote };
    let mut t = text.trim_ascii();
    for quote in [b'"', b'\''] {
        if without(t, quote) {
            t = &t[1..t.len() - 1];
        }
    }
    t
}

/// The unquoted text of a call's named argument.
fn named_text<'a>(f: &KtFile<'a>, call: u32, name: &[u8]) -> Option<&'a [u8]> {
    let arg = value_args(f, call).find(|&a| f.tree.child(a, K::ValueArgumentName).is_some_and(|n| f.text(n) == name))?;
    Some(unquoted(f.text(arg_expression(f, arg)?)))
}

/// `isDependencyBlock`, for one of the two names: it says `dependencies`, in any case.
fn is_dependency_block(name: Option<&[u8]>) -> bool {
    const DEPENDENCIES: &[u8] = b"dependencies";
    name.is_some_and(|n| n.windows(DEPENDENCIES.len()).any(|w| w.eq_ignore_ascii_case(DEPENDENCIES)))
}

/// `isKeepLibraryDependency` without the catalog, for an unquoted text.
fn is_library(text: &[u8]) -> bool {
    if text.starts_with(LIBRARY.as_bytes()) {
        return true;
    }
    // `isKeepProjectDependency`.
    let Some(rest) = text.strip_prefix(b"project").filter(|r| r.starts_with(b"(") || r.starts_with(b" ")) else { return false };
    let rest = rest.trim_ascii();
    let inner = rest.strip_prefix(b"(").and_then(|r| r.strip_suffix(b")")).unwrap_or(rest);
    unquoted(inner) == PROJECT
}

/// The accessors, without the catalog's name, of the library's and the plugin's entries in the
/// catalog lint reads for a script (`GradleContext.getTomlValue`: `gradle/libs.versions.toml`).
struct Aliases {
    libraries: Vec<String>,
    plugins: Vec<String>,
    /// Whether lint reads the catalog's plugins as greenlight does.
    plugins_known: bool,
}

impl Aliases {
    /// `None` when another catalog has such an entry: lint has read it too in the run of the one
    /// module that reads the catalogs, and not in the others'.
    fn of(p: &Project) -> Option<Aliases> {
        let mut aliases = Aliases { libraries: Vec::new(), plugins: Vec::new(), plugins_known: true };
        for catalog in p.version_catalogs() {
            if catalog.name != "libs" {
                if crate::classpath::contains(catalog.text.as_bytes(), PLUGIN.as_bytes()) {
                    return None;
                }
                continue;
            }
            let read = |section: &str| catalog.plain && !catalog.irregular.iter().any(|s| s == section);
            if read("libraries") {
                aliases.libraries = catalog.libraries.iter().filter(|l| is_library_entry(catalog, l)).map(|l| accessor(&l.alias)).collect();
            }
            aliases.plugins_known = read("plugins");
            aliases.plugins = catalog.plugins.iter().filter(|x| x.id.starts_with(PLUGIN)).map(|x| accessor(&x.alias)).collect();
        }
        Some(aliases)
    }

    fn library(&self, text: &str) -> bool {
        self.libraries.iter().any(|a| ends_with_accessor(text, a))
    }

    /// Whether an `alias(…)` may be the plugin's: it is, or greenlight cannot tell.
    fn may_be_plugin(&self, text: &str) -> bool {
        !self.plugins_known || self.plugins.iter().any(|a| ends_with_accessor(text, a))
    }
}

fn ends_with_accessor(text: &str, accessor: &str) -> bool {
    text.strip_suffix(accessor).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

/// `normalizeCatalogKeyToAccessorPath`.
fn accessor(alias: &str) -> String {
    alias.replace(['-', '_'], ".")
}

/// `isKeepLibraryTomlValue`: a string or a `module` that starts with the library's coordinate
/// (`…:keep-jvm` too), or its exact `group` and `name`.
fn is_library_entry(catalog: &Catalog, library: &crate::catalog::Library) -> bool {
    if library.group != PLUGIN || !library.name.starts_with("keep") {
        return false;
    }
    if library.name == "keep" {
        return true;
    }
    let Some(value) = library.lint.as_ref().and_then(|l| catalog.text.get(l.value_at..)) else { return false };
    value.starts_with(['"', '\'']) || value.split('}').next().is_some_and(|table| table.contains("module"))
}
