//! `LifecycleAnnotationProcessorWithJava8` of lint's `GradleDetector`: a dependency on the
//! Lifecycle annotation processor in the build script of a module whose Java source level is 8 or
//! later (`targetJava8Plus`).
//!
//! lint reads the level from the build model: `android.compileOptions.sourceCompatibility`, else the
//! Java toolchain's version, else the plugin's default, 11 (8 before the plugin's version 9); in a
//! JVM module that applies `com.android.lint`, the `java` extension's. greenlight takes the level of
//! `.greenlight/model`. Without one it reports only in a build it knows every part of: settings of no
//! other statements than it reads ([`project_dirs`]), known plugins, no script applied, and no level
//! below 8, or that greenlight cannot read, in what may set the module's.

use super::contains;
use super::dsl::LIFECYCLE_ANNOTATION_PROCESSOR_WITH_JAVA8;
use crate::rules::prelude::*;

const MESSAGE: &str = "Use the Lifecycle Java 8 API provided by the `lifecycle-common` library instead of Lifecycle annotations for faster incremental build.";

/// The newest Java version lint 9.6 has a language level for. It takes an Android module of a later
/// one for Java 7.
const NEWEST: u32 = 26;

/// The script always sets `android.compileOptions.sourceCompatibility` (a `SCRIPT_LIFECYCLE`'s `n`).
pub(super) const SETS_ANDROID: u64 = 1;
/// It always sets `java.sourceCompatibility`.
pub(super) const SETS_JAVA: u64 = 2;
/// It always gives a multiplatform module a JVM target.
pub(super) const JVM_TARGET: u64 = 4;

/// The plugins beside [`super::target_sdk::is_known_plugin`]'s that set no Java level.
const JAVA_PLUGINS: &[&str] = &["com.android.lint", "java", "java-library", "application", "groovy", "war", "java-gradle-plugin", "org.gradle.java", "org.gradle.java-library", "org.gradle.application"];

/// `hasLifecycleAnnotationProcessor`, of a dependency's text.
pub(super) fn is_processor(dependency: &[u8]) -> bool {
    contains(dependency, b"android.arch.lifecycle:compiler") || contains(dependency, b"androidx.lifecycle:lifecycle-compiler")
}

/// What a build script says of Java levels, as the flags of a `SCRIPT_LIFECYCLE` fact.
pub(super) fn script_flags(f: &KtFile) -> u64 {
    let tree = f.tree;
    let mut flags = 0;
    for n in 0..tree.len() {
        match tree.k(n) {
            K::Binary if f.op_kind(n) == T::Eq => {
                if let Some(left) = tree.first_child(n) {
                    flags |= sets_level(f, n, left);
                }
            }
            K::Call if callee_name(f, n) == Some(b"sourceCompatibility") => flags |= sets_level(f, n, n),
            K::Call if callee_name(f, n) == Some(b"jvm") => flags |= jvm_target(f, n),
            _ => {}
        }
    }
    flags
}

/// `JVM_TARGET` for the call `jvm(…)` of a `kotlin { jvm() }` that always runs.
fn jvm_target(f: &KtFile, call: u32) -> u64 {
    let tree = f.tree;
    // lint leaves out a target of the name `android`.
    if contains(f.text(call), b"android") {
        return 0;
    }
    let mut kotlin = false;
    let mut at = call;
    while let Some(p) = tree.parent_of(at) {
        match tree.k(p) {
            K::Call if !kotlin && callee_name(f, p) == Some(b"kotlin") => kotlin = true,
            K::LambdaArgument | K::Lambda | K::FunctionLiteral | K::Block | K::ScriptInitializer | K::Script | K::File => {}
            _ => return 0,
        }
        at = p;
    }
    if kotlin { JVM_TARGET } else { 0 }
}

/// Which level a statement whose target is `target` always sets, as a flag (0: none, or not known).
fn sets_level(f: &KtFile, statement: u32, target: u32) -> u64 {
    let tree = f.tree;
    // The names from the target outwards: its qualifiers, then the blocks around it.
    let mut path: Vec<&[u8]> = Vec::new();
    let mut at = target;
    let mut statement = statement;
    if tree.k(target) == K::Call {
        path.push(b"sourceCompatibility");
        if let Some(q) = tree.parent_of(target).filter(|&q| tree.k(q) == K::DotQualified && tree.last_child(q) == Some(target)) {
            let Some(receiver) = tree.first_child(q) else { return 0 };
            path.extend(f.text(receiver).rsplit(|&c| c == b'.'));
            statement = q;
        }
    } else {
        path.extend(f.text(target).rsplit(|&c| c == b'.'));
    }
    if path.first() != Some(&&b"sourceCompatibility"[..]) {
        return 0;
    }
    at = if at == target { statement } else { at };
    while let Some(p) = tree.parent_of(at) {
        match tree.k(p) {
            K::Call => match callee_name(f, p) {
                Some(name @ (b"android" | b"compileOptions" | b"java")) => path.push(name),
                _ => return 0,
            },
            K::LambdaArgument | K::Lambda | K::FunctionLiteral | K::Block | K::ScriptInitializer | K::Script | K::File => {}
            _ => return 0,
        }
        at = p;
    }
    match path[1..] {
        [b"compileOptions", b"android"] => SETS_ANDROID,
        [b"java"] => SETS_JAVA,
        _ => 0,
    }
}

/// Reports the `SCRIPT_LIFECYCLE` facts of modules of Java 8 or later.
pub(super) fn check(p: &Project, out: &mut ProjectSink, runs_lint: impl Fn(&&Fact) -> bool) {
    for fact in p.own(super::SCRIPT_LIFECYCLE).iter().filter(&runs_lint) {
        let module = p.module(fact.file);
        // A model lists an included build's projects too: `gradle lint` does not run theirs.
        let elsewhere = || p.modules.get(module as usize).zip(p.root.to_str()).is_none_or(|(dir, root)| super::in_another_build(root, dir));
        if is_java_8(p, module, fact.n) && !elsewhere() {
            out.report(&LIFECYCLE_ANNOTATION_PROCESSOR_WITH_JAVA8, fact, MESSAGE);
        }
    }
}

/// `targetJava8Plus`: whether the module's Java source level is certain to be 8 or later. `flags`:
/// its script's.
fn is_java_8(p: &Project, module: u32, flags: u64) -> bool {
    let Some(dir) = p.modules.get(module as usize) else { return false };
    let unread = p.unread_build();
    // The scripts that may set the module up: its own, the root project's, and any that reaches into
    // other projects.
    let mut scripts: Vec<(bool, String)> = Vec::new();
    for other in p.modules.iter().map(String::as_str).chain([""]) {
        let its = other == dir || other.is_empty();
        let texts = super::scripts(p, other).map(|text| crate::rulesrc::modules::strip_comments(&String::from_utf8_lossy(&text)));
        scripts.extend(texts.filter(|text| its || configures_others(text.as_bytes())).map(|text| (its, text)));
    }
    if unread.stops_lint || scripts.iter().any(|(_, text)| may_stop_lint(text)) {
        return false;
    }
    if !p.stale_modules.contains(dir) {
        if let Some(level) = p.model.as_deref().and_then(|m| m.find_module(dir)).and_then(|m| m.java_source) {
            return (8..=NEWEST).contains(&level);
        }
    }
    // A module whose plugins greenlight does not follow may be one lint does not run in.
    let Some(kind) = super::module_kind(p, module) else { return false };
    // Gradle takes the Groovy script when there are both.
    let Some(settings) = ["settings.gradle", "settings.gradle.kts"].iter().find_map(|name| std::fs::read(p.root.join(name)).ok()) else { return false };
    if p.root.join(dir).join("build.gradle").is_file() || !project_dirs(&String::from_utf8_lossy(&settings)).is_some_and(|dirs| dirs.contains(dir)) {
        return false;
    }
    if unread.lint_options || super::target_sdk::reaches_outside(&settings) || has_libraries(&settings) {
        return false;
    }
    // The settings can give the catalog other versions, and its plugins other ids.
    let is_own_catalog = !contains(&settings, b"ersionCatalogs");
    if !is_own_catalog && contains(&settings, b"plugin(") {
        return false;
    }
    let catalog = p.version_catalog().filter(|_| is_own_catalog);
    let version = |alias: &str| catalog.and_then(|c| super::plain_version(c, alias));
    let mut all = unread.java_levels;
    for (its, text) in &scripts {
        if super::target_sdk::may_apply_another(text.as_bytes()) || *its && (!knows_plugins(text) || has_libraries(text.as_bytes())) || may_turn_off(text) {
            return false;
        }
        all = all.and(java_levels(text, version));
    }
    let plugins = |m: usize| p.module_info.get(m).map_or(&[][..], |info| &info.plugins);
    let own = plugins(module as usize);
    let root = p.modules.iter().position(|d| d.is_empty()).map_or(&[][..], plugins);
    if all.old || all.unread || !own.iter().chain(root).all(|id| is_known_plugin(id)) {
        return false;
    }
    // `com.android.lint` has a task only beside a Java plugin, and in a multiplatform module for its
    // JVM targets.
    let is_java = |id: &String| id != "com.android.lint" && JAVA_PLUGINS.contains(&id.as_str()) || id == "org.jetbrains.kotlin.jvm";
    let is_analysed = if own.iter().any(|id| id == "org.jetbrains.kotlin.multiplatform") { flags & JVM_TARGET != 0 } else { own.iter().any(is_java) };
    if kind == "jvm" && !is_analysed {
        return false;
    }
    // Its own level, else the toolchain's or the default.
    !all.toolchain || flags & if kind == "jvm" { SETS_JAVA } else { SETS_ANDROID } != 0
}

fn is_known_plugin(id: &str) -> bool {
    super::target_sdk::is_known_plugin(id) || JAVA_PLUGINS.contains(&id)
}

/// Whether each statement of a build script's `plugins { }` (its comments taken out) says which plugin it applies, as the
/// engine reads them (`ModuleInfo::plugins`), or is one of Gradle's Java plugins by its name.
fn knows_plugins(script: &str) -> bool {
    let Some(statements) = statements(script) else { return false };
    // `@Suppress("X") plugins { … }`.
    if statements.iter().any(|s| s.starts_with('@') && s.contains("plugins")) {
        return false;
    }
    let blocks = statements.iter().filter_map(|s| block(s, "plugins"));
    let names = |s: &&str| ["id(\"", "kotlin(\"", "alias("].iter().any(|call| s.starts_with(call)) || JAVA_PLUGINS.contains(&s.trim_matches('`'));
    blocks.map(self::statements).all(|b| b.is_some_and(|b| b.iter().all(names)))
}

/// The directories of the projects a settings script includes. `None` when it has a statement that
/// greenlight does not know to leave them, their build scripts and their configuration alone: an `if`,
/// a loop, a function, `project(":x").buildFileName = …`, a plugin.
fn project_dirs(settings: &str) -> Option<Vec<String>> {
    const BLOCKS: &[&str] = &["pluginManagement", "dependencyResolutionManagement", "toolchainManagement", "buildscript", "buildCache", "develocity", "gradleEnterprise"];
    const OTHERS: &[&str] = &["rootProject.name = ", "enableFeaturePreview(", "includeBuild(", "includeBuild ", "import org.gradle.", "@file:Suppress("];
    const PLUGINS: &[&str] = &[
        "com.android.settings",
        "com.gradle.common-custom-user-data-gradle-plugin",
        "com.gradle.develocity",
        "com.gradle.enterprise",
        "org.gradle.toolchains.foojay-resolver",
        "org.gradle.toolchains.foojay-resolver-convention",
    ];
    let settings = crate::rulesrc::modules::strip_comments(settings);
    let mut includes = String::new();
    for s in statements(&settings)? {
        // `@Suppress("UnstableApiUsage")`, mostly before `dependencyResolutionManagement { … }`.
        let s = s.strip_prefix("@Suppress(\"").and_then(|s| s.split_once("\")")).map_or(s, |(_, s)| s.trim_start());
        if s.is_empty() {
            continue;
        }
        let moves = || s.starts_with("project(\"") && s.contains(").projectDir = file(\"") && s.ends_with("\")") && s.matches('"').count() == 4;
        if s.strip_prefix("include").is_some_and(|rest| rest.starts_with([' ', '('])) || moves() {
            includes.push_str(s);
            includes.push('\n');
        } else if let Some(plugins) = block(s, "plugins") {
            let is_known = |s: &&str| {
                let id = s.strip_prefix("id").map(|rest| rest.trim_start_matches([' ', '(']));
                id.and_then(|id| id.strip_prefix(['"', '\''])).and_then(|id| id.split(['"', '\'']).next()).is_some_and(|id| PLUGINS.contains(&id))
            };
            if !statements(plugins)?.iter().all(is_known) {
                return None;
            }
        } else if !(OTHERS.iter().any(|other| s.starts_with(other)) || BLOCKS.iter().any(|name| block(s, name).is_some())) {
            return None;
        }
    }
    if includes.is_empty() { Some(vec![String::new()]) } else { crate::project::settings_project_dirs(&includes) }
}

/// What is in the braces of the statement `name { … }`.
fn block<'s>(statement: &'s str, name: &str) -> Option<&'s str> {
    let inside = statement.strip_prefix(name)?.trim_start().strip_prefix('{')?.strip_suffix('}')?;
    // Not `name { }.also { … }`.
    statements(inside).is_some().then_some(inside)
}

/// The statements of a script or block (its comments taken out), each up to the line end or `;` that
/// no bracket is open at. `None` when greenlight cannot tell where one ends.
fn statements(script: &str) -> Option<Vec<&str>> {
    let mut statements: Vec<&str> = Vec::new();
    let mut open: Vec<u8> = Vec::new();
    let (mut quote, mut start, mut i) = (None::<(u8, bool)>, 0, 0);
    let bytes = script.as_bytes();
    while i <= bytes.len() {
        let c = bytes.get(i).copied().unwrap_or(b'\n');
        let is_raw = bytes[i..].starts_with(b"\"\"\"") || bytes[i..].starts_with(b"\'\'\'");
        match quote {
            Some((_, false)) if c == b'\\' => i += 1,
            Some((_, false)) if c == b'\n' => return None,
            Some((q, raw)) if c == q && (!raw || is_raw) => {
                quote = None;
                i += if raw { 2 } else { 0 };
            }
            Some(_) => {}
            None => match c {
                b'"' | b'\'' => {
                    quote = Some((c, is_raw));
                    i += if is_raw { 2 } else { 0 };
                }
                b'{' | b'(' | b'[' => open.push(c),
                b'}' | b')' | b']' => {
                    let its = if c == b')' { b'(' } else { c - 2 };
                    if open.pop() != Some(its) {
                        return None;
                    }
                }
                b'\n' | b';' if open.is_empty() => {
                    let statement = script[start..i.min(script.len())].trim();
                    // Groovy's `include ':a',` goes on.
                    if !statement.ends_with(',') {
                        statements.extend(Some(statement).filter(|s| !s.is_empty()));
                        start = i + 1;
                    }
                }
                _ => {}
            },
        }
        i += 1;
    }
    (quote.is_none() && open.is_empty() && start >= script.len()).then_some(statements)
}

/// Whether a build script (its comments taken out) may set up projects other than its own: it says
/// more of projects than dependencies on them, `implementation(project(":x"))`, and the
/// `targetProjectPath` of a module of tests.
fn configures_others(script: &[u8]) -> bool {
    const NAMES: &[&[u8]] = &[b"parent", b"Parent", b"istener", b"valuationDependsOn", b"getGradle", b"configure("];
    const DEPENDENCIES: &[&[u8]] =
        &[b"mplementation", b"api", b"Api", b"ompileOnly", b"untimeOnly", b"nnotationProcessor", b"kapt", b"ksp", b"lintChecks", b"lintPublish", b"testFixtures", b"latform", b"baselineProfile"];
    let is_dependency = |at: usize| {
        let before = script[..at].trim_ascii_end().strip_suffix(b"(");
        let rest = script[at..].strip_prefix(b"project(").and_then(|rest| Some(&rest[rest.iter().position(|&c| c == b')')? + 1..]));
        before.is_some_and(|b| DEPENDENCIES.iter().any(|name| b.ends_with(name)) || b.ends_with(b"\"")) && rest.is_some_and(|rest| rest.starts_with(b")"))
    };
    let mut projects = super::target_sdk::words(script, b"roject").map(|end| end - b"roject".len());
    // `gradle.allprojects { … }`, not `org.gradle.api.JavaVersion`.
    let mut gradle = super::target_sdk::words(script, b"gradle.").map(|end| &script[..end - b"gradle.".len()]);
    NAMES.iter().any(|name| contains(script, name)) || gradle.any(|before| !before.ends_with(b"org.")) || projects.any(|at| at == 0 || !script[..at].ends_with(b"targetP") && !is_dependency(at - 1))
}

/// Whether a file of the build may keep lint from running in a module: by its variants, or its tasks.
pub fn may_stop_lint(text: &str) -> bool {
    ["beforeVariants", "variantFilter", "enabled = false", "enabled=false", "setEnabled(", "onlyIf"].iter().any(|name| text.contains(name))
}

/// Whether a file of the build may turn an issue off elsewhere than by literals in the script's own
/// `lint { }`, which the engine reads.
pub fn may_turn_off(text: &str) -> bool {
    const OPTIONS: &[&str] = &["checkOnly", "disable", "lintConfig"];
    let sets_options = |s: &str| OPTIONS.iter().any(|name| s.contains(name));
    // `disable += setOf("X")`, not `disable += off`.
    let is_literal = |mut value: &str| {
        while let Some(rest) = [" ", "\n", "\r", "\t", "+=", "=", "(", ".", "addAll", "add", "listOf", "setOf", "rootProject", "file"].iter().find_map(|s| value.strip_prefix(s)) {
            value = rest;
        }
        value.starts_with('"')
    };
    let is_own = |s: &str| block(s, "android").or_else(|| block(s, "lint")).is_some_and(|s| OPTIONS.iter().all(|name| s.match_indices(name).all(|(at, _)| is_literal(&s[at + name.len()..]))));
    let elsewhere = || statements(&crate::rulesrc::modules::strip_comments(text)).is_none_or(|all| all.iter().any(|s| sets_options(s) && !is_own(s)));
    sets_options(text) && elsewhere()
}

/// Whether a script puts a library on the classpath of the build whose functions may set a level.
fn has_libraries(script: &[u8]) -> bool {
    const KNOWN: &[&[u8]] = &[b"(\"com.android.tools", b"(\"org.jetbrains.kotlin:", b"(\"com.google.", b"(\"androidx."];
    super::target_sdk::words(script, b"classpath").any(|at| !KNOWN.iter().any(|known| script[at..].starts_with(known)))
}

/// What a file of the build may set Java's source level to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JavaLevels {
    /// One below 8 (or later than lint knows).
    pub old: bool,
    /// One greenlight cannot read.
    pub unread: bool,
    /// A toolchain of one of the two, which counts where no source level is set.
    pub toolchain: bool,
}

impl JavaLevels {
    pub fn and(self, other: JavaLevels) -> JavaLevels {
        JavaLevels { old: self.old || other.old, unread: self.unread || other.unread, toolchain: self.toolchain || other.toolchain }
    }
}

/// The Java levels a file of the build sets, by its text: every `sourceCompatibility` given a value,
/// wherever it is (in a comment too), and every toolchain. `version`: the `libs` catalog's version
/// of an accessor.
pub fn java_levels(text: &str, version: impl Fn(&str) -> Option<String>) -> JavaLevels {
    let mut found = JavaLevels::default();
    for (at, word) in text.match_indices("ourceCompatibility") {
        let rest = text[at + word.len()..].trim_start_matches([' ', '\t']);
        let refers = text[..at].trim_end_matches(|c: char| c.is_ascii_alphabetic()).ends_with("::");
        let value = if refers {
            // What it is given, where it is called.
            "?"
        } else if let Some(value) = rest.strip_prefix('=').filter(|v| !v.starts_with('=')).or_else(|| rest.strip_prefix('(')).or_else(|| rest.strip_prefix(".set(")) {
            value
        } else if rest.is_empty() || rest.starts_with(['\n', '\r', ')', '}', ',', ';', '.', '=']) {
            // Read, not set.
            continue;
        } else {
            // Groovy's `sourceCompatibility 1.8`, or no value greenlight reads.
            rest
        };
        match level(value, &version) {
            Some(8..=NEWEST) => {}
            Some(_) => found.old = true,
            None => found.unread = true,
        }
    }
    // Another `JavaVersion` than Gradle's.
    for (at, _) in text.match_indices("JavaVersion") {
        let before = text[..at].trim_end_matches('`');
        let before = before.rsplit_once(['\n', ';']).map_or(before, |(_, line)| line).trim_start();
        let declares = || matches!(before.split_whitespace().next_back(), Some("object" | "class" | "interface" | "enum" | "record" | "val" | "var" | "typealias" | "as"));
        found.unread |= before.ends_with([' ', '\t']) && declares() || before.starts_with("import ") && before.ends_with('.') && before != "import org.gradle.api.";
    }
    for (at, word) in text.match_indices("JavaLanguageVersion") {
        let rest = &text[at + word.len()..];
        let imported = rest.is_empty() || rest.starts_with(['\n', '\r', ';']);
        found.toolchain |= !imported && !rest.strip_prefix(".of(").is_some_and(|v| matches!(level(v, &version), Some(8..=NEWEST)));
    }
    for (at, word) in text.match_indices("jvmToolchain") {
        let rest = text[at + word.len()..].trim_start();
        // A block says `JavaLanguageVersion`.
        found.toolchain |= !rest.starts_with('{') && !rest.strip_prefix('(').is_some_and(|v| matches!(level(v, &version), Some(8..=NEWEST)));
    }
    found
}

/// The Java version an expression at the start of `text` stands for, when nothing more than closing
/// brackets follows it: `JavaVersion.VERSION_1_8`, `JavaVersion.toVersion("17")`, `"1.8"`, `11`, or
/// one of the version catalog's (`libs.versions.java.get()`).
fn level(text: &str, version: &impl Fn(&str) -> Option<String>) -> Option<u32> {
    let text = text.trim_start();
    let (level, rest) = if let Some(constant) = text.strip_prefix("JavaVersion.VERSION_") {
        let end = constant.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(constant.len());
        (number(&constant[..end].replace('_', "."))?, &constant[end..])
    } else if let Some(name) = text.strip_prefix("JavaVersion.valueOf(\"VERSION_") {
        let (name, rest) = name.split_once("\")")?;
        let level = match name.strip_prefix("${").and_then(|n| n.strip_suffix('}')) {
            Some(accessor) => plain_level(accessor, version).filter(|(_, rest)| rest.is_empty())?.0,
            None => number(&name.replace('_', "."))?,
        };
        (level, rest)
    } else if let Some(value) = text.strip_prefix("JavaVersion.toVersion(") {
        let (level, rest) = plain_level(value.trim_start(), version)?;
        (level, rest.trim_start().strip_prefix(')')?)
    } else if let Some(rest) = text.strip_prefix("JavaVersion.current()") {
        // Gradle 9, which the plugin asks for, runs on 17 or later.
        (17, rest)
    } else {
        plain_level(text, version)?
    };
    let rest = rest.trim_start_matches([' ', '\t', ')']);
    let ends = rest.is_empty() || rest.starts_with(['\n', '\r', ';', '}']) || rest.starts_with("//");
    // The next line, or one after comments, may go on with it.
    let mut next = rest.trim_start();
    while let Some(end) = next.starts_with("//").then_some("\n").or_else(|| next.starts_with("/*").then_some("*/")) {
        next = next.split_once(end).map_or("", |(_, next)| next).trim_start();
    }
    (ends && !next.starts_with(['.', '?', ':', '+'])).then_some(level)
}

/// A number, a string of one, or a version of the catalog, and what follows it.
fn plain_level<'t>(text: &'t str, version: &impl Fn(&str) -> Option<String>) -> Option<(u32, &'t str)> {
    if let Some(quote) = text.chars().next().filter(|c| matches!(c, '"' | '\'')) {
        let (value, rest) = text[1..].split_once(quote)?;
        return Some((number(value)?, rest));
    }
    if let Some(accessor) = text.strip_prefix("libs.versions.") {
        let (alias, mut rest) = accessor.split_once(".get()")?;
        if !alias.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.') {
            return None;
        }
        for conversion in [".toString()", ".toInt()", ".toInteger()"] {
            rest = rest.strip_prefix(conversion).unwrap_or(rest);
        }
        return Some((number(&version(alias)?)?, rest));
    }
    let end = text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len());
    // Kotlin's `1.10` is 1.1.
    Some((number(&text[..end]).filter(|_| !text[..end].starts_with("1.") || !text[..end].ends_with('0'))?, &text[end..]))
}

/// `JavaVersion.toVersion` for `1.8` and `17`.
fn number(version: &str) -> Option<u32> {
    let digits = version.strip_prefix("1.").unwrap_or(version);
    digits.bytes().all(|b| b.is_ascii_digit()).then(|| digits.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels(text: &str) -> JavaLevels {
        java_levels(text, |alias| (alias == "java.source").then(|| "17".to_string()))
    }

    #[test]
    fn projects_of_settings_greenlight_knows_all_of() {
        for s in [
            "include(\":app\")",
            "include(\"app\", \":lib\")",
            "include ':lib',\n    ':app'",
            "include(\n    \":lib\", // it\n    \":app\",\n)",
            "include(\":lib\"); include(\":app\")",
            "rootProject.name = \"}{(\" + '{' + \"\"\"{\"\\\"\"\"\ninclude(\":app\")",
            "import org.gradle.api.initialization.resolve.RepositoriesMode\npluginManagement {\n    includeBuild(\"logic\")\n}\ninclude(\":app\")",
            "plugins {\n    id(\"com.gradle.develocity\") version \"4.0\"\n    id 'com.android.settings'\n}\nenableFeaturePreview(\"X\")\ninclude(\":app\")",
            "include(\":a:b\")\nproject(\":a:b\").projectDir = file(\"app\")",
            "@Suppress(\"UnstableApiUsage\")\ndependencyResolutionManagement {\n}\n@Suppress(\"X\") buildCache { }\ninclude(\":app\")",
            "include(\":app:lib\")",
        ] {
            assert!(project_dirs(s).is_some_and(|dirs| dirs.iter().any(|d| d == "app")), "{s}");
        }
        assert_eq!(project_dirs("rootProject.name = \"x\""), Some(vec![String::new()]));
        for s in ["include(\":lib:app\")", "// include(\":app\")\ninclude(\":lib\")", "include(\":app\")\nproject(\":app\").projectDir = file(\"other\")"] {
            assert!(project_dirs(s).is_some_and(|dirs| !dirs.iter().any(|d| d == "app")), "{s}");
        }
        for s in [
            "if (x) include(\":app\")",
            "if (x) {\n} else if (y)\n    include(\":app\")",
            "x?.let { include(\":app\") }",
            "x ?:\n    include(\":app\")",
            "listOf(\"app\").forEach { include(it) }\ninclude(\":app\")",
            "val skipped = listOf(\"app\")",
            "include(\":lib\"); if (x) include(\":app\")",
            "include(\":$app\")",
            "include(\":app\".substring(2))",
            "if (!all) return\ninclude ':app'",
            "fun include(path: String) {}\ninclude(\":app\")",
            "import com.example.include\ninclude(\":app\")",
            "include(\":app\")\nproject(\":app\").setProjectDir(file(\"other\"))",
            "include(\":app\")\nproject(\":app\").projectDir = file(\"app\").resolve(\"x\")",
            "include(\":app\")\nproject(\":app\").buildFileName = \"app.gradle.kts\"",
            "include(\":app\")\nrootProject.children.forEach { it.projectDir = file(\"x\") }",
            "plugins {\n    id(\"com.example.projects\") version \"1\"\n}\ninclude(\":app\")",
            "plugins {\n    alias(x)\n}\ninclude(\":app\")",
            "@Suppress(\"X\") if (x) include(\":app\")",
            "pluginManagement { }.also { x() }\ninclude(\":app\")",
            "include(\":app\"",
            "def re = /\"/\ninclude ':app'",
        ] {
            assert_eq!(project_dirs(s), None, "{s}");
        }
    }

    #[test]
    fn plugins_greenlight_knows() {
        for s in ["", "plugins {\n    id(\"x\") version \"1\" apply false\n    alias(libs.plugins.x)\n    `java-library`\n}", "plugins { java; kotlin(\"jvm\") }"] {
            assert!(knows_plugins(s), "{s}");
        }
        for s in ["plugins {\n    id(libs.plugins.x.get().pluginId)\n}", "plugins {\n    `example-library`\n}", "plugins {\n    if (x) id(\"y\")\n}", "plugins {\n    example\n}"] {
            assert!(!knows_plugins(s), "{s}");
        }
    }

    #[test]
    fn what_may_keep_lint_from_reporting() {
        for s in ["", "lint { checkOnly += \"X\" }", "android {\n    lint {\n        disable += \"X\"\n    }\n}", "// disable it", "android { lint { disable.addAll(listOf(\n    \"X\"))\n    lintConfig = file(\"x.xml\") } }", "buildTypes { release { isMinifyEnabled = false } }"] {
            assert!(!may_stop_lint(s) && !may_turn_off(s), "{s}");
        }
        for s in ["androidComponents { beforeVariants { it.enable = false } }", "tasks.matching { it.name == \"lint\" }.configureEach { enabled = false }"] {
            assert!(may_stop_lint(s), "{s}");
        }
        for s in [
            "subprojects { afterEvaluate { the<LibraryExtension>().lint.disable += \"X\" } }",
            "android { lint { disable += off } }",
            "android { lint { checkOnly.clear() } }",
            "if (old) {\n    android { lint { disable += \"X\" } }\n}",
        ] {
            assert!(may_turn_off(s), "{s}");
        }
    }

    #[test]
    fn scripts_that_may_set_up_other_projects() {
        for s in ["", "implementation(project(\":x\"))\ntestImplementation(platform(project(\":x\")))", "\"probe\"(project(\":x\"))", "implementation(libs.x)", "targetProjectPath = \":x\"", "import org.gradle.api.JavaVersion"] {
            assert!(!configures_others(s.as_bytes()), "{s}");
        }
        for s in [
            "project(\":x\") {",
            "val x = project(\":x\")\nx.afterEvaluate {",
            "with(project(\":x\")) {",
            "listOf(project(\":x\")).forEach {",
            "project.getSubprojects().forEach {",
            "subprojects {",
            "parent!!.extensions",
            "gradle.addListener(x)",
        ] {
            assert!(configures_others(s.as_bytes()), "{s}");
        }
    }

    #[test]
    fn levels_by_the_text() {
        const GOOD: JavaLevels = JavaLevels { old: false, unread: false, toolchain: false };
        for s in [
            "",
            "compileOptions { sourceCompatibility = JavaVersion.VERSION_1_8 }",
            "sourceCompatibility =\n    JavaVersion.VERSION_11 // or later\n",
            "sourceCompatibility = JavaVersion.toVersion(libs.versions.java.source.get().toInt())",
            "sourceCompatibility = JavaVersion.valueOf(\"VERSION_${libs.versions.java.source.get()}\")",
            "sourceCompatibility = JavaVersion.toVersion( \"1.8\" )",
            "sourceCompatibility = JavaVersion.current()",
            "setSourceCompatibility(17)",
            "sourceCompatibility 1.8",
            "sourceCompatibility '11'",
            "java.sourceCompatibility.set(JavaVersion.VERSION_26)",
            "targetCompatibility = sourceCompatibility\ntargetCompatibility = JavaVersion.VERSION_1_7",
            "sourceCompatibility = 17 // .of it\n/* and\nso */ targetCompatibility = 17",
            "import org.gradle.api.JavaVersion\nval level = JavaVersion.VERSION_17",
            "import org.gradle.jvm.toolchain.JavaLanguageVersion\nlanguageVersion = JavaLanguageVersion.of(17)",
            "jvmToolchain(21)\njvmToolchain { languageVersion.set(JavaLanguageVersion.of(libs.versions.java.source.get())) }",
        ] {
            assert_eq!(levels(s), GOOD, "{s}");
        }
        for s in ["sourceCompatibility = JavaVersion.VERSION_1_7", "sourceCompatibility = 1.6", "sourceCompatibility(\"1.7\")", "sourceCompatibility = JavaVersion.VERSION_27", "// sourceCompatibility = '7'"] {
            assert_eq!(levels(s), JavaLevels { old: true, ..GOOD }, "{s}");
        }
        for s in [
            "sourceCompatibility = level",
            "sourceCompatibility = JavaVersion.VERSION_HIGHER",
            "sourceCompatibility = JavaVersion.toVersion(libs.versions.other.get())",
            "sourceCompatibility = if (old) JavaVersion.VERSION_1_7 else JavaVersion.VERSION_17",
            "sourceCompatibility = JavaVersion.VERSION_17.takeIf { new }",
            "sourceCompatibility = JavaVersion.VERSION_17\n    .takeIf { new }",
            "sourceCompatibility = JavaVersion.VERSION_17 // or\n    /* later */ .takeIf { new }",
            "setProperty(\"sourceCompatibility\", 7)",
            "object JavaVersion { val VERSION_17 = old }",
            "import com.example.JavaVersion",
            "import com.example.Levels as JavaVersion",
            "public enum JavaVersion { VERSION_17 }",
            "internal object  JavaVersion {",
            "sourceCompatibility(1.10)",
            "levels.forEach(options::setSourceCompatibility)",
        ] {
            assert_eq!(levels(s), JavaLevels { unread: true, ..GOOD }, "{s}");
        }
        for s in ["JavaLanguageVersion.of(7)", "jvmToolchain(jdk)", ".map(JavaLanguageVersion::of)", "JavaLanguageVersion.of(libs.versions.other.get())"] {
            assert_eq!(levels(s), JavaLevels { toolchain: true, ..GOOD }, "{s}");
        }
    }
}
