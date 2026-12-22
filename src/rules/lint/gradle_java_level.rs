//! `LifecycleAnnotationProcessorWithJava8` of lint's `GradleDetector`: a dependency on the
//! Lifecycle annotation processor in the build script of a module whose Java source level is 8 or
//! later (`targetJava8Plus`).
//!
//! lint reads the level from the build model: `android.compileOptions.sourceCompatibility`, else the
//! Java toolchain's version, else the plugin's default, 11 (8 before the plugin's version 9); in a
//! JVM module that applies `com.android.lint`, the `java` extension's. greenlight takes the level of
//! `.greenlight/model`. Without one it is silent unless it knows the module for one lint runs in, no
//! script or source of the build sets a level that is below 8 or that greenlight cannot read, and
//! either the module's script sets its own, in a statement that always runs, or nothing out of
//! greenlight's sight can set one.

use super::contains;
use super::dsl::LIFECYCLE_ANNOTATION_PROCESSOR_WITH_JAVA8;
use crate::rules::prelude::*;
use std::path::Path;

const MESSAGE: &str = "Use the Lifecycle Java 8 API provided by the `lifecycle-common` library instead of Lifecycle annotations for faster incremental build.";

/// The newest Java version lint 9.6 has a language level for. It takes an Android module of a later
/// one for Java 7.
const NEWEST: u32 = 26;

/// The script always sets `android.compileOptions.sourceCompatibility` (a `SCRIPT_LIFECYCLE`'s `n`).
pub(super) const SETS_ANDROID: u64 = 1;
/// It always sets `java.sourceCompatibility`.
pub(super) const SETS_JAVA: u64 = 2;
/// Its `plugins { }` has a statement that does not say which plugin it applies (`` `java-library` ``).
pub(super) const OTHER_PLUGINS: u64 = 4;
/// It always gives a multiplatform module a JVM target.
pub(super) const JVM_TARGET: u64 = 8;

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
            K::Call if callee_name(f, n) == Some(b"plugins") => {
                let mut statements = tree.descendants(n).filter(|&b| tree.k(b) == K::Block).flat_map(|b| tree.children(b));
                if statements.any(|s| !names_plugin(f, s)) {
                    flags |= OTHER_PLUGINS;
                }
            }
            _ => {}
        }
    }
    flags
}

/// `id("…")`, `alias(…)` or `kotlin("…")`, with what may follow (`version "…" apply false`).
fn names_plugin(f: &KtFile, statement: u32) -> bool {
    let tree = f.tree;
    let mut e = statement;
    while matches!(tree.k(e), K::Binary | K::DotQualified) {
        let Some(first) = tree.first_child(e) else { return false };
        e = first;
    }
    tree.k(e) == K::Call && matches!(callee_name(f, e), Some(b"id" | b"alias" | b"kotlin"))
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
    if !p.stale_modules.contains(dir) {
        if let Some(level) = p.model.as_deref().and_then(|m| m.find_module(dir)).and_then(|m| m.java_source) {
            return (8..=NEWEST).contains(&level);
        }
    }
    // A module whose plugins greenlight does not follow may be one lint does not run in.
    let Some(kind) = super::module_kind(p, module) else { return false };
    // Gradle takes the Groovy script when there are both.
    let Some(settings) = ["settings.gradle", "settings.gradle.kts"].iter().find_map(|name| std::fs::read(p.root.join(name)).ok()) else { return false };
    if p.model.as_deref().and_then(|m| m.find_module(dir)).is_none() && !includes(&String::from_utf8_lossy(&settings), dir) {
        return false;
    }
    // The settings can give the catalog other versions.
    let catalog = p.version_catalog().filter(|_| !contains(&settings, b"ersionCatalogs") && !super::target_sdk::may_apply_another(&settings));
    let version = |alias: &str| catalog.and_then(|c| super::plain_version(c, alias));
    // Its own script, the root project's, and any that reaches into other projects.
    let mut all = p.unread_build().java_levels;
    let mut applies = false;
    for other in p.modules.iter().map(String::as_str).chain([""]) {
        let its = other == dir || other.is_empty();
        for text in super::scripts(p, other).filter(|text| its || configures_others(text)) {
            all = all.and(java_levels(&String::from_utf8_lossy(&text), version));
            if applies_unseen(&text, &p.root, other) {
                return false;
            }
            applies |= super::target_sdk::may_apply_another(&text);
        }
    }
    if all.old || all.unread || includes_unseen(&settings, &p.root) || applies_unseen(&settings, &p.root, "") {
        return false;
    }
    let plugins = |m: usize| p.module_info.get(m).map_or(&[][..], |info| &info.plugins);
    let own = plugins(module as usize);
    // `com.android.lint` has a task only beside a Java plugin, and in a multiplatform module for its
    // JVM targets. Another plugin may be either.
    let is_java = |id: &String| id != "com.android.lint" && JAVA_PLUGINS.contains(&id.as_str()) || id == "org.jetbrains.kotlin.jvm";
    let is_analysed = if own.iter().any(|id| id == "org.jetbrains.kotlin.multiplatform") { flags & JVM_TARGET != 0 } else { own.iter().any(is_java) };
    if kind == "jvm" && !is_analysed {
        return false;
    }
    if flags & if kind == "jvm" { SETS_JAVA } else { SETS_ANDROID } != 0 {
        return true;
    }
    // The default, or a toolchain's, unless something greenlight does not follow sets another.
    let is_known = |id: &String| super::target_sdk::is_known_plugin(id) || JAVA_PLUGINS.contains(&id.as_str());
    flags & OTHER_PLUGINS == 0
        && !all.toolchain
        && !applies
        && own.iter().all(is_known)
        && p.modules.iter().position(|d| d.is_empty()).is_none_or(|root| plugins(root).iter().all(is_known))
        && !super::target_sdk::reaches_outside(&settings)
}

/// Whether the settings are certain to include the project in `dir`: an `include` of literals that
/// always runs has it, at the directory its path or a literal `projectDir` that always runs says.
/// The engine takes one under an `if` for included, and any directory with a build script for a
/// module where it cannot read which there are.
fn includes(settings: &str, dir: &str) -> bool {
    if dir.is_empty() {
        return true;
    }
    let settings = crate::rulesrc::modules::strip_comments(settings);
    let certain = unconditional_statements(&settings);
    let moves: Vec<&str> = certain.iter().copied().filter(|s| s.contains("projectDir")).collect();
    if moves.iter().map(|s| s.matches("projectDir").count()).sum::<usize>() != settings.matches("projectDir").count() {
        return false;
    }
    let moves = moves.join("\n");
    let is_include = |s: &&&str| s.strip_prefix("include").is_some_and(|rest| rest.starts_with([' ', '\t', '(', '"', '\''])) && !s.contains(';');
    certain.iter().filter(is_include).any(|s| crate::project::settings_project_dirs(&format!("{s}\n{moves}")).is_some_and(|dirs| dirs.iter().any(|d| d == dir)))
}

/// The statements of a script (its comments taken out) that are in no block and under no `if`, `else`
/// or loop.
fn unconditional_statements(script: &str) -> Vec<&str> {
    let mut statements: Vec<&str> = Vec::new();
    let (mut braces, mut parens) = (0i32, 0i32);
    let (mut quote, mut escaped, mut start) = (None::<(u8, bool)>, false, 0);
    let mut conditional = false;
    let bytes = script.as_bytes();
    let mut i = 0;
    while i <= bytes.len() {
        let c = bytes.get(i).copied().unwrap_or(b'\n');
        let is_raw = bytes[i..].starts_with(b"\"\"\"") || bytes[i..].starts_with(b"\'\'\'");
        match quote {
            Some((q, raw)) => {
                if escaped {
                    escaped = false;
                } else if c == b'\\' && !raw {
                    escaped = true;
                } else if c == q && (!raw || is_raw) {
                    quote = None;
                    i += if raw { 2 } else { 0 };
                }
            }
            None => match c {
                b'"' | b'\'' => {
                    quote = Some((c, is_raw));
                    i += if is_raw { 2 } else { 0 };
                }
                b'{' => braces += 1,
                b'}' => braces -= 1,
                b'(' | b'[' => parens += 1,
                b')' | b']' => parens -= 1,
                b'\n' if braces == 0 && parens == 0 => {
                    let statement = script[start..i.min(script.len())].trim();
                    if !statement.is_empty() && !statement.ends_with(',') {
                        if !conditional {
                            statements.push(statement);
                        }
                        conditional = lacks_body(statement);
                    }
                    if !statement.ends_with(',') {
                        start = i + 1;
                    }
                }
                _ => {}
            },
        }
        i += 1;
    }
    statements
}

/// Whether the statement is an `if (…)`, `else` or loop whose body is on the next line.
fn lacks_body(statement: &str) -> bool {
    let after = statement.strip_prefix("else").map_or(statement, str::trim_start);
    let condition = ["if", "for", "while"].iter().find_map(|word| after.strip_prefix(word)).map(str::trim_start).filter(|rest| rest.starts_with('('));
    let mut depth = 0;
    let closes = |c: char| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth == 0
    };
    statement.ends_with("else") || condition.is_some_and(|rest| rest.find(closes) == Some(rest.len() - 1))
}

/// Whether a build script may set up projects other than its own.
fn configures_others(script: &[u8]) -> bool {
    const NAMES: &[&[u8]] = &[b"subprojects", b"allprojects", b"childProjects", b"beforeProject", b"afterProject", b"projectsEvaluated", b"evaluationDependsOn", b"findProject("];
    // `project(":x") { … }`, `project(":x").…`, `configure(…)`; not `implementation(project(":x"))`.
    let named = |at: usize| {
        let rest = &script[at..];
        let after = rest.iter().position(|&c| c == b')').map_or(&[][..], |end| rest[end + 1..].trim_ascii_start());
        after.starts_with(b"{") || after.starts_with(b".")
    };
    NAMES.iter().any(|name| contains(script, name)) || contains(script, b"configure(") || super::target_sdk::words(script, b"project(").any(named)
}

/// Whether a script (of the module in `dir`) applies one that greenlight does not read for the build
/// (`UnreadBuild`): `apply(from = …)` of anything but a literal path to a Gradle script there.
fn applies_unseen(script: &[u8], root: &Path, dir: &str) -> bool {
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    super::target_sdk::words(script, b"apply").any(|at| {
        let before = at.checked_sub(6).map(|b| script[b]);
        let rest = script[at..].trim_ascii_start();
        // Another word, or Kotlin's `x.apply { … }`.
        if script.get(at).is_some_and(|&c| word(c)) || before.is_some_and(word) || before == Some(b'.') && rest.starts_with(b"{") {
            return false;
        }
        let call = first_line(rest);
        match super::target_sdk::words(call, b"from").count() {
            // A block, or arguments on the lines that follow, may say it.
            0 => return rest.starts_with(b"{") || call.trim_ascii_end().ends_with(b"("),
            1 => {}
            _ => return true,
        }
        let Some((before, path)) = first_string(call) else { return true };
        let of_root = ["$rootDir/", "${rootDir}/", "${rootProject.projectDir}/"].iter().find_map(|prefix| path.strip_prefix(prefix));
        let dir = if of_root.is_some() || contains(before, b"root") { "" } else { dir };
        read_path(dir, of_root.unwrap_or(path)).is_none_or(|path| !(path.ends_with(".gradle") || path.ends_with(".gradle.kts")) || !root.join(path).is_file())
    })
}

/// Whether the settings include a build whose sources greenlight does not read for the build's: one
/// outside the root, or that has no settings script by which to know it.
fn includes_unseen(settings: &[u8], root: &Path) -> bool {
    super::target_sdk::words(settings, b"includeBuild").any(|at| {
        let dir = first_string(first_line(&settings[at..])).and_then(|(_, path)| read_path("", path));
        !dir.is_some_and(|dir| ["settings.gradle.kts", "settings.gradle"].iter().any(|name| root.join(&dir).join(name).is_file()))
    })
}

fn first_line(text: &[u8]) -> &[u8] {
    &text[..text.iter().position(|&c| c == b'\n').unwrap_or(text.len())]
}

/// The first string of a line, and what is before it.
fn first_string(line: &[u8]) -> Option<(&[u8], &str)> {
    let mut parts = line.split(|c| matches!(c, b'"' | b'\''));
    let before = parts.next()?;
    Some((before, std::str::from_utf8(parts.next()?).ok()?))
}

/// A path from `dir`, as one from the root, when `UnreadBuild` reads what is there: below the root
/// and in none of the directories it leaves out.
fn read_path(dir: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/').filter(|part| !matches!(*part, "" | ".")) {
        if part == ".." {
            parts.pop()?;
        } else {
            parts.push(part);
        }
    }
    let skipped = |part: &&str| part.starts_with('.') || *part == "src" || crate::engine::SKIP_DIRS.contains(part);
    (!path.starts_with('/') && !parts.iter().any(skipped)).then(|| parts.join("/"))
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
    fn projects_the_settings_are_certain_to_include() {
        let included = |settings: &str| includes(settings, "app");
        for s in [
            "include(\":app\")",
            "include(\"app\", \":lib\")",
            "include ':lib',\n    ':app'",
            "include(\n    \":lib\", // it\n    \":app\",\n)",
            "if (x) include(\":lib\")\ninclude(\":app\")",
            "if (x) {\n    include(\":lib\")\n}\ninclude(\":app\")",
            "val s = \"}{(\" + '{' + \"\"\"{\"\\\"\"\"\ninclude(\":app\")",
            "File(\"x\").list()!!.forEach { include(it) }\ninclude(\":app\")",
            "include(\":a:b\")\nproject(\":a:b\").projectDir = file(\"app\")",
            "include(\":app:lib\")",
        ] {
            assert!(included(s), "{s}");
        }
        for s in [
            "",
            "include(\":lib:app\")",
            "// include(\":app\")",
            "/* include(\":app\") */",
            "if (x) include(\":app\")",
            "if (x)\n\n    include(\":app\")",
            "if (x) include(\":lib\") else\n    include(\":app\")",
            "if (x) {\n    include(\":app\")\n}",
            "x?.let { include(\":app\") }",
            "listOf(\"app\").forEach { include(it) }",
            "val skipped = listOf(\"app\")",
            "include(\":lib\"); if (x) include(\":app\")",
            "include(\":$app\")",
            "include(\":app\")\nproject(\":app\").projectDir = file(\"other\")",
            "include(\":app\")\nif (x) {\n    project(\":app\").projectDir = file(\"other\")\n}",
            "include(\":app\")\nrootProject.children.forEach { it.projectDir = file(\"x\") }",
        ] {
            assert!(!included(s), "{s}");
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
