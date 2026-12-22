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
//! for what does it, in the module's script and in the scripts and build logic that may configure it,
//! and says nothing where it is: the names of the Android DSL that choose a variant
//! (`testBuildType`, …) and of Gradle's that change a dependency (`resolutionStrategy`, …), any use of
//! `configurations` but the few known to change nothing (`configurations_in`), and any plugin but
//! those measured to change nothing (`applied_in`).

use crate::catalog::Catalog;
use super::gradle::{call_names, dependency_notation, dsl_property, in_another_build, is_module_build_script, module_kind, scripts, Notation, Property};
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
/// All of it: what greenlight does not know may do anything.
const ANYTHING: u64 = VARIANT | VERSION | REMOVED | ALONE | NO_BOM | CATALOG;

/// The plugins that leave a module's debug libraries and the variant lint analyses alone, by id or, with
/// a `.` at the end, by the start of it: Android's and Kotlin's, and others each measured with a
/// real `gradle lint` (most of them in `androidx_activity_fragment/gradle_plugins`).
const PLUGINS: &[&str] = &[
    "androidx.baselineprofile",
    "androidx.navigation.safeargs",
    "androidx.navigation.safeargs.kotlin",
    "androidx.room",
    "app.cash.licensee",
    "app.cash.paparazzi",
    "app.cash.sqldelight",
    "com.android.",
    "com.autonomousapps.dependency-analysis",
    "com.diffplug.spotless",
    "com.github.ben-manes.versions",
    "com.github.triplet.play",
    "com.google.android.gms.oss-licenses-plugin",
    "com.google.android.libraries.mapsplatform.secrets-gradle-plugin",
    "com.google.dagger.hilt.android",
    "com.google.devtools.ksp",
    "com.google.firebase.crashlytics",
    "com.google.firebase.firebase-perf",
    "com.google.gms.google-services",
    "com.google.protobuf",
    "com.mikepenz.aboutlibraries.plugin",
    "com.vanniktech.maven.publish",
    "dev.detekt",
    "dev.zacsweers.metro",
    "io.github.takahirom.roborazzi",
    "io.gitlab.arturbosch.detekt",
    "io.sentry.android.gradle",
    "org.jetbrains.dokka",
    "org.jetbrains.kotlin.",
    "org.jetbrains.kotlinx.kover",
    "org.jlleitschuh.gradle.ktlint",
    // Of settings scripts.
    "com.gradle.develocity",
    "org.gradle.toolchains.foojay-resolver-convention",
    // Gradle's own.
    "base",
    "checkstyle",
    "idea",
    "jacoco",
    "maven-publish",
    "pmd",
    "reporting-base",
    "signing",
];

/// The names that do so (not `strictly`: an older strict version of a library the script declares
/// fails the build), as a build script or a plugin's Kotlin, Java or Groovy has them.
const CHANGES: &[(&str, u64)] = &[
    ("testBuildType", VARIANT),
    ("setTestBuildType", VARIANT),
    ("isDefault", VARIANT),
    ("setDefault", VARIANT),
    ("beforeVariants", VARIANT),
    ("variantFilter", VARIANT),
    ("enforcedPlatform", VERSION),
    // The plugin `io.spring.dependency-management`.
    ("dependencyManagement", VERSION),
    ("resolutionStrategy", VERSION),
    ("getResolutionStrategy", VERSION),
    ("eachDependency", REMOVED),
    ("dependencySubstitution", REMOVED),
    ("withDependencies", REMOVED),
    ("withModule", REMOVED),
    ("withFiles", REMOVED),
    ("withCapabilities", REMOVED),
    // A variant's configurations, in `androidComponents { onVariants { } }`.
    ("compileConfiguration", VERSION | REMOVED | ALONE),
    ("runtimeConfiguration", VERSION | REMOVED | ALONE),
    ("replacedBy", REMOVED),
    ("ComponentMetadataRule", REMOVED),
    ("isTransitive", ALONE),
    ("setTransitive", ALONE),
    ("transitive", ALONE),
];

/// Whether an `exclude` followed by this text may take away one of the libraries: it names one or
/// its group, or has anything but plain literals to say what it names.
fn may_exclude(rest: &str) -> bool {
    let args = rest.trim_start();
    if !args.starts_with(['(', '\'', '"']) && !args.starts_with("group") && !args.starts_with("module") {
        return false;
    }
    let end = if args.starts_with('(') { args.find(')') } else { args.find('\n') };
    let args = &args[..end.unwrap_or(args.len())];
    // `(group = "a.b", module = "c")` is `(group = , module = )` and the literals.
    let (mut literals, mut names) = (String::new(), String::new());
    for (i, part) in args.split(['"', '\'']).enumerate() {
        if i % 2 == 0 { &mut names } else { &mut literals }.push_str(part);
    }
    let is_plain = !literals.is_empty() && !literals.contains(['$', '\\']) && names.split(|c: char| !c.is_alphanumeric()).all(|w| matches!(w, "" | "group" | "module")) && !names.contains('+');
    !is_plain || ["androidx", "fragment-testing", "ui-test-manifest", "keep"].iter().any(|name| literals.contains(name))
}

/// What a script or a source of build logic greenlight does not follow may do (the bits above), by
/// the names in it outside `//` comments.
pub fn changes_in(text: &str) -> u64 {
    let mut found = configurations_in(text);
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
    // `fun DependencyHandler.debugImplementation(notation: Any)`: what a script then calls.
    let declared = |rest: &str| rest.split('(').next().and_then(|name| name.rsplit(['.', ' ']).next()).is_some_and(|name| is_configuration(name.as_bytes()));
    if in_code(text, "fun ").any(|(_, rest)| declared(rest)) {
        found |= REMOVED;
    }
    found
}

/// Whether a call of this name in a script declares a dependency of the debug variant, or holds
/// such calls: what no function or variable of the project's own may be named.
fn is_configuration(name: &[u8]) -> bool {
    name == b"dependencies" || DEBUG_MAIN.contains(&name)
}

/// What a text does with Gradle's `configurations`, by which a build can do anything to a
/// dependency: nothing where it makes one of its own, or excludes from them all
/// (`configurations.all { exclude(…) }`, which `changes_in` reads).
fn configurations_in(text: &str) -> u64 {
    let changes = |(before, rest): (&str, &str)| {
        if before.ends_with(is_name) || rest.starts_with(is_name) {
            return before.ends_with("get") && rest.starts_with("()");
        }
        let rest = rest.trim_start();
        if [".create(", ".register(", ".creating", ".registering"].iter().any(|own| rest.starts_with(own)) {
            return false;
        }
        let all = [".all", ".configureEach"].iter().find_map(|all| rest.strip_prefix(all));
        !all.is_some_and(|rest| rest.starts_with("*.exclude") || block(rest).is_some_and(only_excludes))
    };
    let found = in_code(text, "configurations").chain(in_code(text, "Configurations")).any(changes);
    if found { VERSION | REMOVED | ALONE } else { 0 }
}

/// Whether a block of a configuration has nothing but `exclude`s and `resolutionStrategy`, whose names
/// say the rest.
fn only_excludes(body: &str) -> bool {
    let mut rest = body.trim_start();
    while !rest.is_empty() {
        rest = if rest.starts_with("//") {
            rest.split_once('\n').map_or("", |(_, after)| after)
        } else if let Some(args) = rest.strip_prefix("exclude") {
            match args.trim_start().strip_prefix('(') {
                Some(args) => args.split_once(')').map_or("", |(_, after)| after),
                None => args.split_once('\n').map_or("", |(_, after)| after),
            }
        } else if let Some(strategy) = rest.strip_prefix("resolutionStrategy") {
            match block(strategy) {
                Some(b) => strategy.split_once('{').and_then(|(_, after)| after.get(b.len() + 1..)).unwrap_or(""),
                None => strategy.split_once('\n').map_or("", |(_, after)| after),
            }
        } else {
            return false;
        }
        .trim_start_matches(|c: char| c.is_whitespace() || c == ';');
    }
    true
}

/// What is between the braces a text starts with (all after the first where they do not close).
fn block(text: &str) -> Option<&str> {
    let body = text.trim_start().strip_prefix('{')?;
    let mut depth = 1;
    let end = body.char_indices().find(|&(_, c)| {
        depth += i32::from(c == '{') - i32::from(c == '}');
        depth == 0
    });
    Some(&body[..end.map_or(body.len(), |(at, _)| at)])
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// What a plugin may do.
fn of_plugin(id: &str) -> u64 {
    match id {
        // It sets `testBuildType` to `release`.
        "androidx.benchmark" => VARIANT,
        _ if PLUGINS.iter().any(|known| id == *known || known.ends_with('.') && id.starts_with(known)) => 0,
        _ => ANYTHING,
    }
}

/// What the plugins and scripts that a script or a source of build logic applies may do. `catalog` says
/// what a `libs.plugins.…` is; `depth` is how many directories the script is below the root's.
pub fn applied_in(text: &str, catalog: Option<&Catalog>, depth: usize) -> u64 {
    // What `pluginManagement { plugins { } }` names is not applied.
    let managed = in_code(text, "pluginManagement").filter_map(|(_, rest)| Some(text.len() - rest.len()..text.len() - rest.len() + block(rest)?.len())).next().unwrap_or(0..0);
    let mut found = 0;
    for (before, rest) in in_code(text, "plugins") {
        let Some(body) = block(rest).filter(|_| !before.ends_with(is_name) && !managed.contains(&(text.len() - rest.len()))) else { continue };
        found = body.split(['\n', ';']).fold(found, |all, statement| all | of_statement(statement, catalog));
    }
    for (before, rest) in in_code(text, "apply") {
        // `fun apply(target: Project)`, `void apply(Project target)`.
        if before.ends_with(is_name) || ["fun", "void"].iter().any(|word| before.trim_end().ends_with(word)) {
            continue;
        }
        let called = rest.trim_start_matches(' ').strip_prefix('(');
        let args = match rest.chars().next() {
            Some('(' | ' ') if called.is_some() => called.and_then(|args| args.split_once(')')).map_or("", |(args, _)| args),
            Some('<') => "",
            Some(' ') => {
                let line = rest.lines().next().unwrap_or("").trim();
                // `id("x") version "1" apply false`; `x.apply { }`, Kotlin's own.
                if line.starts_with("false") || line.starts_with('{') && before.ends_with('.') || !line.starts_with(['{', 'p', 'f']) {
                    continue;
                }
                line
            }
            _ => continue,
        };
        if args.trim() == "false" {
            continue;
        }
        let from = args.trim_start().starts_with("from");
        let known = literal(args).filter(|_| from || args.trim_start().starts_with(['"', '\'']) || args.trim_start().starts_with("plugin"));
        found |= match known {
            Some(path) if from => u64::from(!is_read_script(path, if args.contains("root") { 0 } else { depth })) * ANYTHING,
            Some(id) => of_plugin(id),
            None => ANYTHING,
        };
    }
    found
}

/// What a statement (a line) of a `plugins { }` may do.
fn of_statement(statement: &str, catalog: Option<&Catalog>) -> u64 {
    let s = statement.split("//").next().unwrap_or("").trim();
    let goes_on = [".version", "version", ".apply"].iter().any(|start| s.starts_with(start)) || in_block_comment(s) || s == "*/";
    if s.is_empty() || goes_on || s.contains("apply false") || s.contains("apply(false)") {
        return 0;
    }
    if s.starts_with("kotlin(") {
        return 0;
    }
    if let Some(alias) = s.strip_prefix("alias(") {
        let accessor = alias.split(')').next().unwrap_or("").trim();
        let plugin = accessor.strip_prefix("libs.plugins.").and_then(|alias| catalog?.plugin(alias));
        return plugin.map_or(ANYTHING, |plugin| of_plugin(&plugin.id));
    }
    let id = match s.strip_prefix("id").filter(|rest| rest.starts_with(['(', ' '])) {
        Some(rest) => rest.trim_start_matches(['(', ' ']).starts_with(['"', '\'']).then(|| literal(rest)).flatten(),
        None => Some(s.trim_matches('`')),
    };
    id.map_or(ANYTHING, of_plugin)
}

/// The first string literal of a text, without its quotes.
fn literal(text: &str) -> Option<&str> {
    let start = text.find(['"', '\''])?;
    let quote = text[start..].chars().next()?;
    text[start + 1..].split_once(quote).map(|(value, _)| value)
}

/// Whether `apply(from = "…")` of this path, in a script `depth` directories below the root's, is one that
/// `Project::unread_build` reads.
fn is_read_script(path: &str, depth: usize) -> bool {
    let mut segments = path.split('/').rev();
    let is_script = segments.next().is_some_and(|name| name.ends_with(".gradle") || name.ends_with(".gradle.kts"));
    let up = path.split('/').filter(|s| *s == "..").count();
    let known = !path.contains('$') || ["$rootDir/", "${rootDir}/", "$projectDir/", "${projectDir}/", "${rootProject.projectDir}/"].iter().any(|dir| path.starts_with(dir));
    is_script && known && !path.contains("://") && up <= depth && !path.starts_with('/') && segments.all(|s| s == ".." || s == "." || !s.starts_with('.') && s != "src" && !crate::engine::SKIP_DIRS.contains(&s))
}

/// Where a text has `what`, outside `//` comments: the line before it, and all after it.
fn in_code<'a>(text: &'a str, what: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    text.match_indices(what).map(move |(at, _)| (text[..at].rsplit('\n').next().unwrap_or(""), &text[at + what.len()..])).filter(|(line, _)| !is_commented(line))
}

/// Whether a `//` that is not a URL's or in a string is in the line, or it is one of a KDoc.
fn is_commented(line: &str) -> bool {
    in_block_comment(line) || line.match_indices("//").any(|(at, _)| !line[..at].ends_with(':') && line[..at].matches('"').count() % 2 == 0)
}

/// Whether a line starts in a block comment that goes on to its end, as each of a KDoc's does.
fn in_block_comment(line: &str) -> bool {
    line.trim_start().starts_with(['*', '/']) && !line.contains("*/") && !line.trim_start().starts_with("//")
}

/// What a module's own script does. An `exclude` of a dependency leaves the others there.
fn own_changes(f: &KtFile) -> u64 {
    let tree = f.tree;
    // `implementation(platform("androidx.compose:compose-bom:…"))`, `platform(libs.androidx.compose.bom)`.
    let names_bom = |n: u32| [&b"compose-bom"[..], b"compose.bom", b"composeBom"].iter().any(|bom| crate::classpath::contains(f.text(n), bom));
    let has_bom = (0..tree.len()).any(|n| tree.k(n) == K::Call && callee_name(f, n).is_some_and(|c| DEBUG_MAIN.contains(&c)) && names_bom(n));
    let mut found = configurations_in(&String::from_utf8_lossy(f.src)) | if has_bom { 0 } else { NO_BOM };
    for n in 0..tree.len() {
        // `val libs = deps`, `import a.debugImplementation`, a function `dependencies` of the script's:
        // what is named is not Gradle's.
        match tree.k(n) {
            K::Fun | K::Property | K::ValueParameter | K::DestructuringEntry | K::Class | K::ObjectDeclaration => {
                let of_script = tree.parent_of(n).and_then(|p| tree.parent_of(p)).is_some_and(|p| tree.k(p) == K::Script);
                let name = f.name(n).unwrap_or_default();
                found |= u64::from(name == b"libs") * CATALOG;
                found |= u64::from(is_configuration(name) && of_script && tree.k(n) == K::Fun) * REMOVED;
                continue;
            }
            K::ImportDirective => {
                let name = f.text(n).rsplit(|b| matches!(b, b'.' | b' ')).next().unwrap_or_default();
                found |= u64::from(name == b"libs") * CATALOG | u64::from(is_configuration(name)) * REMOVED;
                continue;
            }
            K::NameRef => {}
            _ => continue,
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
            found |= applied_in(&script, p.version_catalog(), depth(d));
            if configures_others(&script) {
                found |= changes_in(&script);
            }
        }
    }
    found
}

/// How many directories a relative path has.
fn depth(dir: &str) -> usize {
    dir.split('/').filter(|s| !s.is_empty()).count()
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
        // `fun debugImplementation(…)` in the block hides Gradle's.
        let hides = |n: u32| matches!(tree.k(n), K::Fun | K::Property) && is_configuration(f.name(n).unwrap_or_default());
        if body.is_some_and(|b| tree.children(b).any(hides)) {
            continue;
        }
        // `if (…) return@dependencies`: what follows may not be declared.
        let leaves = |n: u32| tree.descendants(n).any(|x| matches!(tree.k(x), K::Return | K::Throw));
        for n in body.into_iter().flat_map(|b| tree.children(b)).take_while(|&n| !leaves(n)).filter(|&n| tree.k(n) == K::Call) {
            if !callee_name(f, n).is_some_and(|c| DEBUG_MAIN.contains(&c)) {
                continue;
            }
            let mut args = value_args(f, n);
            let (Some(arg), None) = (args.next(), args.next()) else { continue };
            let Some(value) = arg_expression(f, arg).map(|v| deparenthesize(f, v)) else { continue };
            // `{ version { strictly("1.2.0") } }`, `{ artifact { } }`: not what the coordinate says.
            const HARMLESS: &[&[u8]] = &[b"because", b"exclude", b"isTransitive", b"isChanging", b"group", b"module"];
            let lambda = tree.child(n, K::LambdaArgument);
            if lambda.is_some_and(|l| tree.descendants(l).any(|x| tree.k(x) == K::NameRef && !HARMLESS.contains(&f.text(x)))) {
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
    let catalog = p.version_catalog().filter(|_| changes & CATALOG == 0);
    for text in scripts(p, dir) {
        changes |= applied_in(&String::from_utf8_lossy(&text), catalog, depth(dir));
    }
    if let Some(model) = p.model.as_deref() {
        if let Some((module, jars)) = model.find_module(dir).and_then(|m| Some((m, m.lint_jars.as_ref()?))) {
            return on_debug_classpath(model, module, jars, jar, changes & VARIANT != 0);
        }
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
            Some(decl) => match catalog.resolve(decl).filter(|v| is_settled(v)).and_then(|v| v.named()) {
                Some(v) => Some(v),
                None => return false,
            },
        };
        (bom || version.is_some()) && brings(&format!("{}:{}", library.group, library.name), version, alone, jar)
    })
}

/// Whether the version a catalog names is the least the build takes: not one it only prefers, or may
/// reject.
fn is_settled(v: &crate::catalog::Version) -> bool {
    v.prefer.is_none() && !v.reject_all && v.reject.iter().all(|r| version_number(r).is_some() && v.named() != Some(r))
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
/// `build.gradle.kts` beside it, and the script `buildFileName` names in the settings over both.
pub fn analysed(p: &Project, script: u32) -> bool {
    let m = p.module(script);
    let Some(dir) = p.modules.get(m as usize) else { return false };
    let renamed = || ["settings.gradle.kts", "settings.gradle"].iter().any(|s| std::fs::read_to_string(p.root.join(s)).is_ok_and(|s| s.contains("buildFileName")));
    matches!(module_kind(p, m), Some("app" | "lib")) && !in_another_build(&p.root.to_string_lossy(), dir) && !p.root.join(dir).join("build.gradle").is_file() && !renamed()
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
            ("configurations.all { resolutionStrategy { force(x) }; exclude(group = \"a\", module = \"b\") }", VERSION),
            ("implementation('g:n:1') { transitive = false }", ALONE),
            ("all { exclude(group = \"androidx.fragment\", module = \"fragment-testing\") }", REMOVED),
            ("all { exclude(\n        module = \"fragment-testing-manifest\") }", REMOVED),
            ("all { exclude(group = group, module = name) }", REMOVED),
            ("all*.exclude group: 'androidx.fragment'\n", REMOVED),
            ("all { exclude(group = \"org.jetbrains\", module = \"annotations\") }", 0),
            ("all*.exclude group: 'org.jetbrains', module: 'annotations'\n", 0),
            ("all { exclude(group = \"$g.fragment\") }", REMOVED),
            ("all { exclude(group = \"\\u0061ndroidx.fragment\") }", REMOVED),
            ("all { exclude(module = \"ui-test\" + \"-manifest\") }", REMOVED),
            ("all { exclude(module = names.first() ?: \"a\") }", REMOVED),
            ("implementation(enforcedPlatform(project(\":bom\")))", VERSION),
            ("modules { module(\"g:n\") { replacedBy(\"g:m\") } }", REMOVED),
            ("fun DependencyHandler.debugImplementation(notation: Any) = add(\"api\", notation)", REMOVED),
            ("fun DependencyHandler.tests(notation: Any) = debugImplementation(notation)", 0),
            ("/**\n * The configurations a module has.\n */", 0),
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
    fn what_configurations_does() {
        const ANY: u64 = VERSION | REMOVED | ALONE;
        for (text, changes) in [
            ("val fake = configurations.create(\"fake\")", 0),
            ("val fake by configurations.creating { isCanBeConsumed = false }", 0),
            ("configurations.all {\n    // Twice.\n    exclude(group = \"a\", module = \"b\")\n}", 0),
            ("configurations.all*.exclude group: 'a'", 0),
            ("android { resourceConfigurations += \"en\" }", 0),
            ("configurations.all { dependencies.clear() }", ANY),
            ("configurations.getByName(\"debugImplementation\")\n    .dependencies\n    .clear()", ANY),
            ("configurations { all { } }", ANY),
            ("/* Tests. */ configurations.all { dependencies.clear() }", ANY),
            ("val x = \"//\"; configurations.all { dependencies.clear() }", ANY),
            ("target.getConfigurations().all(c -> strip(c));", ANY),
        ] {
            assert_eq!(configurations_in(text), changes, "{text}");
        }
    }

    #[test]
    fn what_plugins_do() {
        let catalog = Catalog::parse("[plugins]\nandroid-library = { id = \"com.android.library\", version = \"9.6.0\" }\nspeed = { id = \"androidx.benchmark\", version = \"1.5.0\" }\n");
        for (text, does) in [
            ("plugins {\n    id(\"com.android.library\") // Android.\n    kotlin(\"plugin.compose\")\n    `maven-publish`\n    alias(libs.plugins.android.library)\n}", 0),
            ("plugins { id 'com.android.library' }\napply plugin: 'com.google.devtools.ksp'\napply from: '../gradle/a.gradle'", 0),
            ("plugins {\n    id(\"androidx.benchmark\") version \"1.5.0\" apply false\n    alias(libs.plugins.other) apply false\n}", 0),
            ("plugins { alias(libs.plugins.speed) }", VARIANT),
            ("apply(plugin = \"androidx.benchmark\")", VARIANT),
            ("plugins { alias(libs.plugins.other) }", ANYTHING),
            ("plugins { id(libs.plugins.speed.get().pluginId) }", ANYTHING),
            ("plugins { `my-tests` }", ANYTHING),
            ("plugins { id(\"com.android.library\"); id(\"tests\") }", ANYTHING),
            ("pluginManagement {\n    plugins { id(\"tests\") version \"1\" }\n}\nplugins { id(\"org.gradle.toolchains.foojay-resolver-convention\") version \"1.0.0\" }", 0),
            ("apply<Tests>()", ANYTHING),
            ("pluginManager.apply(Tests::class)", ANYTHING),
            ("override fun apply(target: Project) = target.pluginManager.apply(\"com.android.library\")", 0),
            ("public void apply(Project target) {}\nval all = list.apply { add(1) }", 0),
            ("apply(from = \"../gradle/a.gradle.kts\")", 0),
            ("apply(from = \"../../a.gradle.kts\")", ANYTHING),
            ("apply(from = \"../gradle/a.kts\")", ANYTHING),
            ("apply(from = \"https://x.y/a.gradle\")", ANYTHING),
            ("apply(from = \"$rootDir/gradle/a.gradle\")", 0),
            ("apply(from = \"$rootDir/../a.gradle\")", ANYTHING),
            ("apply(from = \"$shared/a.gradle\")", ANYTHING),
            ("apply (plugin = \"tests\")", ANYTHING),
            ("plugins {\n    /* Tests. */ id(\"tests\")\n}", ANYTHING),
            ("plugins {\n    /* The library.\n     * Android's.\n     */\n    id(\"com.android.library\")\n}", 0),
            ("apply(from = \"src/a.gradle.kts\")", ANYTHING),
        ] {
            assert_eq!(applied_in(text, Some(&catalog), 1), does, "{text}");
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
