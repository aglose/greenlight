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
//!
//! The build may do otherwise than its declarations say, and lint may analyse another variant than
//! the debug one (measured: `androidx_activity_fragment/gradle_library_not_loaded`). So greenlight looks
//! for the names that do it (`changes_in`, `own_changes`): `resolutionStrategy`, an `exclude` of a
//! configuration, `testBuildType`, … in the module's script, in the scripts and build logic that may
//! configure it, and says nothing where they are.

use super::gradle::{call_names, dependency_notation, dsl_property, in_another_build, is_module_build_script, module_kind, scripts, Notation, Property};
use crate::catalog::Catalog;
use crate::model::{Model, Module};
use crate::rules::prelude::*;

type Version = (u32, u32, u32);

/// A library's `lint.jar`.
pub struct LintJar {
    /// The artifacts (`group:name`) that carry it.
    pub artifacts: &'static [&'static str],
    /// The first release known to have it.
    pub since: Version,
    /// Whether the Compose BOM, whose every release names one with it, may give its version.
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

/// What a build may do to the classpath lint loads a library's jar from, whatever a script
/// declares, as bits: lint analyses another variant than the debug one;
const VARIANT: u64 = 1;
/// a library has another version than the one declared;
const VERSION: u64 = 2;
/// a library that is declared is not there, or another is in its place;
const REMOVED: u64 = 4;
/// what a library depends on does not come with it;
const ALONE: u64 = 8;
/// where a library's version is not said, something else than the Compose BOM may say it;
const NO_BOM: u64 = 16;
/// the catalog `libs` is not what `gradle/libs.versions.toml` says.
pub const CATALOG: u64 = 32;

/// The names that do so, as a build script or a plugin's Kotlin, Java or Groovy has them.
const CHANGES: &[(&str, u64)] = &[
    ("testBuildType", VARIANT),
    ("setTestBuildType", VARIANT),
    ("isDefault", VARIANT),
    ("setDefault", VARIANT),
    ("beforeVariants", VARIANT),
    ("variantFilter", VARIANT),
    ("strictly", VERSION),
    ("enforcedPlatform", VERSION),
    // The plugin `io.spring.dependency-management`.
    ("dependencyManagement", VERSION),
    ("resolutionStrategy", VERSION),
    ("getResolutionStrategy", VERSION),
    ("eachDependency", REMOVED),
    ("dependencySubstitution", REMOVED),
    ("withDependencies", REMOVED),
    ("withModule", REMOVED),
    ("replacedBy", REMOVED),
    ("ComponentMetadataRule", REMOVED),
    ("isTransitive", ALONE),
    ("setTransitive", ALONE),
    ("transitive", ALONE),
];

/// The texts that do so, whatever is around them.
const TEXTS: &[(&str, u64)] = &[
    // `"g:n:1.2.0!!"`, a strict version.
    ("!!\"", VERSION),
    ("!!'", VERSION),
    // `configurations[…].dependencies.removeIf { … }`.
    ("dependencies.remove", REMOVED),
    ("dependencies.clear", REMOVED),
    // The benchmark plugin sets `testBuildType` to `release`.
    ("\"androidx.benchmark\"", VARIANT),
    ("'androidx.benchmark'", VARIANT),
];

/// Whether an `exclude` followed by this text may take away one of the libraries: it names one or
/// its group, or has no literal to say what it names.
fn may_exclude(rest: &str) -> bool {
    let args = rest.trim_start();
    if !args.starts_with(['(', '\'', '"']) && !args.starts_with("group") && !args.starts_with("module") {
        return false;
    }
    let end = if args.starts_with('(') { args.find(')') } else { args.find('\n') };
    let args = &args[..end.unwrap_or(args.len())];
    !args.contains(['"', '\'']) || ["androidx", "fragment-testing", "ui-test-manifest", "keep"].iter().any(|name| args.contains(name))
}

/// What a script or a source of build logic greenlight does not follow may do (the bits above), by
/// the names in it outside `//` comments.
pub fn changes_in(text: &str) -> u64 {
    let is_name = |c: char| c.is_alphanumeric() || c == '_';
    let mut found = texts_in(text);
    for (name, change) in CHANGES.iter().copied().chain([("exclude", REMOVED)]) {
        if in_code(text, name).any(|(line, rest)| !line.ends_with(is_name) && !rest.starts_with(is_name) && (name != "exclude" || may_exclude(rest))) {
            found |= change;
        }
    }
    // `versionCatalogs { create("libs") { version("fragment", "1.2.0") } }`.
    let names_libs = || ["\"libs\"", "'libs'", "libs {", "libs{"].iter().any(|libs| text.contains(libs));
    if text.contains("defaultLibrariesExtensionName") || text.contains("versionCatalogs") && names_libs() {
        found |= CATALOG;
    }
    found
}

/// Where a text has `what`, outside `//` comments: the line before it, and all after it.
fn in_code<'a>(text: &'a str, what: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    text.match_indices(what).map(move |(at, _)| (text[..at].rsplit('\n').next().unwrap_or(""), &text[at + what.len()..])).filter(|(line, _)| !is_commented(line))
}

/// Whether a `//` that is not a URL's is in the line.
fn is_commented(line: &str) -> bool {
    line.match_indices("//").any(|(at, _)| !line[..at].ends_with(':'))
}

/// What the `TEXTS` in a script do; a plugin it does not apply (`apply false`) does nothing.
fn texts_in(text: &str) -> u64 {
    let applied = |rest: &str| !rest.lines().next().is_some_and(|l| l.contains("apply false") || l.contains("apply(false)"));
    TEXTS.iter().filter(|&&(what, change)| in_code(text, what).any(|(_, rest)| change != VARIANT || applied(rest))).fold(0, |all, (_, change)| all | change)
}

/// What a module's own script does. An `exclude` of a dependency leaves the others there.
fn own_changes(f: &KtFile) -> u64 {
    let tree = f.tree;
    // `platform("androidx.compose:compose-bom:…")`, `platform(libs.androidx.compose.bom)`.
    let names_bom = [&b"compose-bom"[..], b"compose.bom", b"composeBom"].iter().any(|bom| crate::classpath::contains(f.src, bom));
    let mut found = texts_in(&String::from_utf8_lossy(f.src)) | if names_bom { 0 } else { NO_BOM };
    for n in 0..tree.len() {
        // `fun DependencyHandler.debugImplementation(notation: Any)`: what is called is the script's own.
        let of_script = || tree.parent_of(n).and_then(|p| tree.parent_of(p)).is_some_and(|p| tree.k(p) == K::Script);
        if tree.k(n) == K::Fun && of_script() && tree.child(n, K::Name).is_some_and(|name| f.text(name) == b"dependencies" || DEBUG_MAIN.contains(&f.text(name))) {
            found |= REMOVED;
        }
        if tree.k(n) != K::NameRef {
            continue;
        }
        let name = f.text(n);
        if name != b"exclude" {
            found |= CHANGES.iter().find(|(change, _)| change.as_bytes() == name).map_or(0, |&(_, bit)| bit);
            continue;
        }
        let names = tree.parent_of(n).filter(|&call| tree.k(call) == K::Call).and_then(|call| call_names(f, call));
        let of_dependency = names.is_some_and(|c| [c.parent, c.parent_parent].iter().any(|p| p.as_deref() == Some(b"dependencies")));
        let rest = f.src.get(f.span(n).1 as usize..).unwrap_or_default();
        found |= if of_dependency { ALONE } else { u64::from(may_exclude(&String::from_utf8_lossy(rest))) * REMOVED };
    }
    found
}

/// What the rest of the build may do to a module: the scripts of the projects above it that
/// configure others, and what greenlight does not follow (`Project::unread_build`).
fn changes_from_outside(p: &Project, dir: &str) -> u64 {
    let mut found = p.unread_build().library_changes;
    let mut d = dir;
    while !d.is_empty() {
        d = d.rsplit_once('/').map_or("", |(up, _)| up);
        for script in scripts(p, d) {
            let script = String::from_utf8_lossy(&script);
            if configures_others(&script) {
                found |= changes_in(&script);
            }
        }
    }
    found
}

/// Whether a project's build script may configure other projects.
pub fn configures_others(script: &str) -> bool {
    const NAMES: &[&str] = &["subprojects", "allprojects", "childProjects", "project(", "configure(", "beforeProject", "afterProject", "projectsEvaluated"];
    NAMES.iter().any(|name| script.contains(name))
}

/// Whether a project's build script configures one that is not below it: `project(":a") { … }`,
/// `project(":a").configurations…`, not the dependency `implementation(project(":a"))`.
pub fn configures_another(script: &str) -> bool {
    let on_project = |(_, rest): (&str, &str)| rest.split_once(')').is_some_and(|(_, after)| after.trim_start().starts_with(['{', '.']));
    ["rootProject.subprojects", "rootProject.allprojects"].iter().any(|name| script.contains(name)) || in_code(script, "project(").any(on_project)
}

/// Records, as facts of this tag, what the script puts on the debug variant's main classpaths: the
/// declarations in such a configuration that are statements of a top-level `dependencies { }`
/// (`a` the coordinate, or `b` the catalog accessor; `n` `ALONE` when what the library depends on
/// may not come with it, `VARIANT` when the debug variant alone has it). A fact with neither has
/// what the script does to them all (`own_changes`).
pub fn record_declarations(f: &KtFile, tag: u16, out: &mut Sink) {
    let tree = f.tree;
    let changes = own_changes(f);
    if changes != 0 {
        out.fact(tag, 0, 0, b"", b"", b"", changes);
    }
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
            // `{ version { strictly("1.2.0") } }`, `{ artifact { } }`: not what the coordinate says.
            let lambda = tree.child(n, K::LambdaArgument);
            if lambda.is_some_and(|l| tree.descendants(l).any(|x| tree.k(x) == K::NameRef && matches!(f.text(x), b"version" | b"artifact"))) {
                continue;
            }
            let configuration = callee_name(f, n).unwrap_or_default();
            // A `compileOnly` library brings what its POM has in the `compile` scope only.
            let mut how = if configuration.ends_with(b"ompileOnly") { ALONE } else { 0 };
            if configuration.starts_with(b"debug") {
                how |= VARIANT;
            }
            if let Some(coordinate) = plain_string(f, value) {
                out.fact(tag, n, f.span(n).0, coordinate, b"", b"", how);
            } else if let Some(Notation::Catalog(accessor)) = dependency_notation(f, value) {
                out.fact(tag, n, f.span(n).0, b"", accessor, b"", how);
            }
        }
    }
}

/// Whether lint has loaded this jar for the module of this build script, as far as greenlight can
/// tell; `declarations` is the tag of [`record_declarations`]'s facts.
pub fn loaded(p: &Project, script: u32, jar: &LintJar, declarations: u16) -> bool {
    let Some(dir) = p.modules.get(p.module(script) as usize) else { return false };
    let of_script = || p.own(declarations).iter().filter(|d| d.file == script);
    let is_declaration = |d: &&Fact| !p.s(d.a).is_empty() || !p.s(d.b).is_empty();
    let mut changes = of_script().filter(|d| !is_declaration(d)).fold(changes_from_outside(p, dir), |all, d| all | d.n);
    // `alias(libs.plugins.benchmark)` too.
    if p.module_info(script).is_some_and(|m| m.plugins.iter().any(|id| id == "androidx.benchmark")) {
        changes |= VARIANT;
    }
    if let Some(model) = p.model.as_deref() {
        if let Some((module, jars)) = model.find_module(dir).and_then(|m| Some((m, m.lint_jars.as_ref()?))) {
            return on_debug_classpath(model, module, jars, jar, changes & VARIANT != 0);
        }
    }
    if p.version_catalogs().iter().any(|c| has_strict_older(c, jar)) {
        changes |= VERSION;
    }
    // Any version of a library whose every release has the jar will do.
    if changes & REMOVED != 0 || changes & VERSION != 0 && jar.since != (0, 0, 0) {
        return false;
    }
    let bom = changes & NO_BOM == 0;
    of_script().filter(is_declaration).filter(|d| d.n & changes & VARIANT == 0).any(|d| {
        let alone = (d.n | changes) & ALONE != 0;
        let coordinate = p.str(d.a);
        if !coordinate.is_empty() {
            let mut parts = coordinate.splitn(3, ':');
            let (Some(group), Some(name)) = (parts.next(), parts.next()) else { return false };
            let version = parts.next();
            return (bom || version.is_some()) && brings(&format!("{group}:{name}"), version, alone, jar);
        }
        // The default catalog, `gradle/libs.versions.toml`: what another accessor stands for, the
        // settings say.
        let Some(alias) = p.str(d.b).strip_prefix("libs.").filter(|_| changes & CATALOG == 0) else { return false };
        let Some(catalog) = p.version_catalog() else { return false };
        let Some(library) = catalog.library(alias) else { return false };
        let version = match &library.version {
            None => None,
            Some(decl) => match catalog.resolve(decl).and_then(|v| v.named()) {
                Some(v) => Some(v),
                None => return false,
            },
        };
        (bom || version.is_some()) && brings(&format!("{}:{}", library.group, library.name), version, alone, jar)
    })
}

/// Whether a catalog has the jar's library in a strict version not known to have the jar, which
/// wins over the one another library asks for.
fn has_strict_older(catalog: &Catalog, jar: &LintJar) -> bool {
    catalog.libraries.iter().any(|l| {
        let artifact = format!("{}:{}", l.group, l.name);
        let version = l.version.as_ref().and_then(|v| catalog.resolve(v)).filter(|v| v.strictly.is_some());
        jar.artifacts.contains(&artifact.as_str()) && version.is_some_and(|v| !v.named().is_some_and(|v| brings(&artifact, Some(v), false, jar)))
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
/// variant, in a module with no debug one, or where lint may analyse `another`), with its jar.
fn on_debug_classpath(model: &Model, module: &Module, jars: &[usize], jar: &LintJar, another: bool) -> bool {
    let is_it = |coordinates: &str| jar.artifacts.iter().any(|a| coordinates.strip_prefix(a).is_some_and(|rest| rest.starts_with(':')));
    if !jars.iter().filter_map(|&i| model.lint_jars.get(i)).any(|a| is_it(&a.coordinates)) {
        return false;
    }
    let main: Vec<&(String, Vec<usize>)> = module.manifests.iter().filter(|(c, _)| !c.contains("Test") && !c.starts_with("test")).collect();
    let debug: Vec<&(String, Vec<usize>)> = main.iter().copied().filter(|(c, _)| c.to_ascii_lowercase().ends_with("debugruntimeclasspath")).collect();
    let analysed = if debug.is_empty() || another { main } else { debug };
    !analysed.is_empty() && analysed.iter().all(|(_, ids)| ids.iter().filter_map(|&i| model.lib_manifests.get(i)).any(|a| is_it(&a.coordinates)))
}

/// Whether lint analyses the module of this build script, as an Android application or library (the
/// model's kind of it, else the plugin the script applies). JVM modules, other builds' modules and
/// the root project of most builds are not. A dynamic feature is left alone: lint reports it with
/// the application that lists it, if one does. Gradle, and so lint, takes a `build.gradle` over the
/// `build.gradle.kts` beside it.
pub fn analysed(p: &Project, script: u32) -> bool {
    let m = p.module(script);
    let Some(dir) = p.modules.get(m as usize) else { return false };
    matches!(module_kind(p, m), Some("app" | "lib")) && !in_another_build(&p.root.to_string_lossy(), dir) && !p.root.join(dir).join("build.gradle").is_file()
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
    fn what_changes_a_classpath() {
        for (text, changes) in [
            ("android { testBuildType = \"release\" }", VARIANT),
            ("release { isDefault true }", VARIANT),
            ("extension.setTestBuildType(\"release\");", VARIANT),
            ("// testBuildType = \"release\"\nval isDefaultName = 1", 0),
            ("configurations.all { resolutionStrategy { force(x) } }", VERSION),
            ("implementation('g:n:1') { transitive = false }", ALONE),
            ("all { exclude(group = \"androidx.fragment\", module = \"fragment-testing\") }", REMOVED),
            ("all { exclude(\n        module = \"fragment-testing-manifest\") }", REMOVED),
            ("all { exclude(group = group, module = name) }", REMOVED),
            ("all*.exclude group: 'androidx.fragment'\n", REMOVED),
            ("all { exclude(group = \"org.jetbrains\", module = \"annotations\") }", 0),
            ("implementation(\"g:n\") { version { strictly(\"1.2.0\") } }", VERSION),
            ("implementation(\"g:n:1.2.0!!\")\nval x = \"${y!!}\"", VERSION),
            ("implementation(enforcedPlatform(project(\":bom\")))", VERSION),
            ("modules { module(\"g:n\") { replacedBy(\"g:m\") } }", REMOVED),
            ("configurations[\"api\"].dependencies.removeIf { true }", REMOVED),
            ("plugins { id(\"androidx.benchmark\") version \"1.5.0\" }", VARIANT),
            ("plugins {\n    id(\"androidx.benchmark\") version \"1.5.0\" apply false\n}", 0),
            ("implementation(\"androidx.benchmark:benchmark-junit4:1.5.0\")", 0),
            ("versionCatalogs { create(\"libs\") { version(\"fragment\", \"1.2.0\") } }", CATALOG),
            ("versionCatalogs { create(\"tools\") { from(files(\"tools.toml\")) } }", 0),
            ("defaultLibrariesExtensionName = \"deps\"", CATALOG),
            ("maven(\"https://x.y\"); testBuildType = \"release\"", VARIANT),
            ("resources { excludes += \"androidx\"; exclude(\"META-INF/LICENSE\") }", 0),
        ] {
            assert_eq!(changes_in(text), changes, "{text}");
        }
    }

    #[test]
    fn a_script_that_configures_another_project() {
        for (script, does) in [
            ("project(\":a\") { configurations.configureEach { } }", true),
            ("project(\":a\")\n    .configurations.configureEach { }", true),
            ("rootProject.subprojects { }", true),
            ("dependencies { implementation(project(\":a\")) { exclude(module = \"b\") } }", false),
            ("// project(\":a\") { }", false),
        ] {
            assert_eq!(configures_another(script), does, "{script}");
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
