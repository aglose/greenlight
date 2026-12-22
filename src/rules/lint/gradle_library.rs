//! What the checks of build scripts that ship in a library's `lint.jar` share: whether lint has
//! loaded that jar for the module.
//!
//! lint loads the `lint.jar`s of the libraries on the main classpaths, compile and runtime, of the
//! variant it analyses (`LintClient.findRuleJars`), which is the debug one for `gradle lint`. So a
//! library a module has in its tests or its release build only brings no check, and what is wrong
//! with its declaration goes unreported (measured: `androidTestImplementation` of fragment-testing
//! alone, `releaseImplementation` alone).
//!
//! greenlight takes the debug classpath from the project's model (`.greenlight/model`). Without
//! one, only what the script itself declares for that classpath in a top-level `dependencies { }`
//! says so: `debugImplementation("androidx.fragment:fragment-testing:1.9.2")`, or the same through
//! the version catalog. Anything else is left alone: a library another module brings, a version
//! greenlight cannot read or whose AAR is not known to have the jar.

use super::gradle::{dependency_notation, dsl_property, in_another_build, is_module_build_script, Notation, Property};
use crate::model::{Model, Module};
use crate::rules::prelude::*;

type Version = (u32, u32, u32);

/// A library's `lint.jar`.
pub struct LintJar {
    /// The artifacts (`group:name`) that carry it.
    pub artifacts: &'static [&'static str],
    /// The first release known to have it.
    pub since: Version,
    /// Whether a release with it may be named by a platform (BOM): all of its platforms' are.
    pub by_platform: bool,
    /// An artifact that depends on this library, and the first release that does.
    pub through: Option<(&'static str, Version)>,
}

/// The configurations whose libraries are on the debug variant's main classpaths in every module.
const DEBUG_MAIN: &[&[u8]] = &[
    b"api",
    b"compileOnly",
    b"debugApi",
    b"debugCompileOnly",
    b"debugImplementation",
    b"debugRuntimeOnly",
    b"implementation",
    b"runtimeOnly",
];

/// Records, as facts of this tag, what the script puts on the debug variant's main classpaths: the
/// declarations in such a configuration that are statements of a top-level `dependencies { }`
/// (`a` the coordinate, or `b` the catalog accessor; `n` 1 when what the library depends on may not
/// come with it).
pub fn record_declarations(f: &KtFile, tag: u16, out: &mut Sink) {
    let tree = f.tree;
    let excludes = crate::classpath::contains(f.src, b"exclude");
    for block in (0..tree.len()).filter(|&n| tree.k(n) == K::Call && callee_name(f, n) == Some(b"dependencies")) {
        if !tree.parent_of(block).is_some_and(|p| tree.k(p) == K::ScriptInitializer) {
            continue;
        }
        let body = tree.child(block, K::LambdaArgument).and_then(|a| tree.descendants(a).find(|&x| tree.k(x) == K::Block));
        for n in body.into_iter().flat_map(|b| tree.children(b)).filter(|&n| tree.k(n) == K::Call) {
            if !callee_name(f, n).is_some_and(|c| DEBUG_MAIN.contains(&c)) {
                continue;
            }
            let mut args = value_args(f, n);
            let (Some(arg), None) = (args.next(), args.next()) else { continue };
            let Some(value) = arg_expression(f, arg).map(|v| deparenthesize(f, v)) else { continue };
            // A `compileOnly` library brings what its POM has in the `compile` scope only.
            let alone = u64::from(excludes || callee_name(f, n).is_some_and(|c| c.ends_with(b"ompileOnly")));
            if let Some(coordinate) = plain_string(f, value) {
                out.fact(tag, n, f.span(n).0, coordinate, b"", b"", alone);
            } else if let Some(Notation::Catalog(accessor)) = dependency_notation(f, value) {
                out.fact(tag, n, f.span(n).0, b"", accessor, b"", alone);
            }
        }
    }
}

/// Whether lint has loaded this jar for the module of this build script, as far as greenlight can
/// tell; `declarations` is the tag of [`record_declarations`]'s facts.
pub fn loaded(p: &Project, script: u32, jar: &LintJar, declarations: u16) -> bool {
    let Some(dir) = p.modules.get(p.module(script) as usize) else { return false };
    if let Some(model) = p.model.as_deref() {
        if let Some((module, jars)) = model.find_module(dir).and_then(|m| Some((m, m.lint_jars.as_ref()?))) {
            return on_debug_classpath(model, module, jars, jar);
        }
    }
    p.own(declarations).iter().filter(|d| d.file == script).any(|d| {
        let coordinate = p.str(d.a);
        if !coordinate.is_empty() {
            let mut parts = coordinate.splitn(3, ':');
            let (Some(group), Some(name)) = (parts.next(), parts.next()) else { return false };
            return brings(&format!("{group}:{name}"), parts.next(), d.n != 0, jar);
        }
        // The default catalog, `gradle/libs.versions.toml`: what another accessor stands for, the
        // settings say.
        let Some(alias) = p.str(d.b).strip_prefix("libs.") else { return false };
        let Some(catalog) = p.version_catalog() else { return false };
        let Some(library) = catalog.library(alias) else { return false };
        let version = match &library.version {
            None => None,
            Some(decl) => match catalog.resolve(decl).and_then(|v| v.named()) {
                Some(v) => Some(v),
                None => return false,
            },
        };
        brings(&format!("{}:{}", library.group, library.name), version, d.n != 0, jar)
    })
}

/// Whether a dependency on this artifact, in this version, puts the jar on the classpath; `alone`
/// when what the artifact depends on may not come with it.
fn brings(artifact: &str, version: Option<&str>, alone: bool, jar: &LintJar) -> bool {
    let from = |first: Version| match version {
        Some(v) => version_number(v).is_some_and(|(number, preview)| number > first || number == first && !preview),
        None => jar.by_platform,
    };
    jar.artifacts.contains(&artifact) && from(jar.since) || jar.through.is_some_and(|(through, first)| through == artifact && from(first) && !alone)
}

/// `1.9.2` or `1.9.2-alpha01` (a preview); `None` for a range, a dynamic version, anything else.
fn version_number(v: &str) -> Option<(Version, bool)> {
    let (number, preview) = match v.split_once('-') {
        Some((number, _)) => (number, true),
        None => (v, false),
    };
    let mut parts = number.split('.').map(|s| s.parse::<u32>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some((version, preview))
}

/// Whether the model has the library on the runtime classpath of every debug variant (of every
/// variant, in a module with no debug one), with its jar.
fn on_debug_classpath(model: &Model, module: &Module, jars: &[usize], jar: &LintJar) -> bool {
    let is_it = |coordinates: &str| jar.artifacts.iter().any(|a| coordinates.strip_prefix(a).is_some_and(|rest| rest.starts_with(':')));
    if !jars.iter().filter_map(|&i| model.lint_jars.get(i)).any(|a| is_it(&a.coordinates)) {
        return false;
    }
    let main: Vec<&(String, Vec<usize>)> = module.manifests.iter().filter(|(c, _)| !c.to_ascii_lowercase().contains("test")).collect();
    let debug: Vec<&(String, Vec<usize>)> = main.iter().copied().filter(|(c, _)| c.to_ascii_lowercase().ends_with("debugruntimeclasspath")).collect();
    let analysed = if debug.is_empty() { main } else { debug };
    !analysed.is_empty() && analysed.iter().all(|(_, ids)| ids.iter().filter_map(|&i| model.lib_manifests.get(i)).any(|a| is_it(&a.coordinates)))
}

/// Whether lint analyses the module of this build script, as an Android application, library or
/// dynamic feature (the model's kind of it, or the plugin the script applies). JVM modules, other
/// builds' modules and the root project of most builds are not.
pub fn analysed(p: &Project, script: u32) -> bool {
    const PLUGINS: &[&str] = &["com.android.application", "com.android.library", "com.android.dynamic-feature"];
    let m = p.module(script) as usize;
    let (Some(dir), Some(info)) = (p.modules.get(m), p.module_info.get(m)) else { return false };
    info.plugins.iter().any(|id| PLUGINS.contains(&id.as_str())) && !in_another_build(&p.root.to_string_lossy(), dir)
}

/// The nodes of a module's build script whose value, as lint's `checkDslPropertyAssignment` has it
/// (its source text), is a string literal that starts with `coordinate` once its quotes are off,
/// each with the property it is the value of. A text that only starts and ends with a
/// quote counts, as it does for lint (`"g:n:" + version + ""`).
pub fn properties_starting_with(f: &KtFile, coordinate: &[u8]) -> Vec<(u32, Property)> {
    let tree = f.tree;
    if !is_module_build_script(f) || !crate::classpath::contains(f.src, coordinate) {
        return Vec::new();
    }
    let starts = |value: u32| f.text(value).strip_prefix(b"\"").is_some_and(|t| t.ends_with(b"\"") && t.starts_with(coordinate));
    let mut found = Vec::new();
    for n in 0..tree.len() {
        if matches!(tree.k(n), K::Call | K::Binary) {
            if let Some(property) = dsl_property(f, n).filter(|p| starts(p.value)) {
                found.push((n, property));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const JAR: LintJar = LintJar { artifacts: &["g:manifest"], since: (1, 6, 0), by_platform: false, through: Some(("g:testing", (1, 6, 0))) };

    #[test]
    fn versions() {
        assert_eq!(version_number("1.9.2"), Some(((1, 9, 2), false)));
        assert_eq!(version_number("1.10.0-alpha01"), Some(((1, 10, 0), true)));
        for v in ["", "1.9", "1.+", "latest.release", "[1.0,2.0)", "1.9.2.1", "1.9.x"] {
            assert_eq!(version_number(v), None, "{v}");
        }
    }

    #[test]
    fn what_a_declaration_brings() {
        assert!(brings("g:manifest", Some("1.6.0"), true, &JAR));
        assert!(brings("g:manifest", Some("1.6.1-alpha01"), false, &JAR));
        assert!(brings("g:testing", Some("1.9.2"), false, &JAR));
        assert!(!brings("g:testing", Some("1.9.2"), true, &JAR));
        assert!(!brings("g:testing", Some("1.5.7"), false, &JAR));
        assert!(!brings("g:manifest", Some("1.6.0-alpha04"), false, &JAR));
        assert!(!brings("g:manifest", None, false, &JAR));
        assert!(brings("g:manifest", None, false, &LintJar { by_platform: true, ..JAR }));
        assert!(!brings("g:other", Some("1.9.2"), false, &JAR));
    }
}
