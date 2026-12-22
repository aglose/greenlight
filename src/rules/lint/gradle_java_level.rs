//! `LifecycleAnnotationProcessorWithJava8` of lint's `GradleDetector`: a dependency on the
//! Lifecycle annotation processor in the build script of a module whose Java source level is 8 or
//! later (`targetJava8Plus`).
//!
//! lint reads the level from the build model: `android.compileOptions.sourceCompatibility`, else the
//! Java toolchain's version, else the plugin's default, 11 (8 before the plugin's version 9); in a
//! JVM module that applies `com.android.lint`, the `java` extension's. greenlight takes the level of
//! `.greenlight/model`. Without one it is silent unless nothing it can see sets a level below 8 and
//! either the module's script sets its own, in a statement that always runs, or nothing out of
//! greenlight's sight can set one.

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
/// Its `plugins { }` has a statement that does not say which plugin it applies (`` `java-library` ``).
pub(super) const OTHER_PLUGINS: u64 = 4;

/// The plugins beside [`super::target_sdk::is_known_plugin`]'s that set no Java level.
const JAVA_PLUGINS: &[&str] = &["com.android.lint", "java", "java-library", "application", "org.gradle.java", "org.gradle.java-library", "org.gradle.application"];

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
        if is_java_8(p, p.module(fact.file), fact.n) {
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
    let version = |alias: &str| p.version_catalog().and_then(|c| super::plain_version(c, alias));
    let levels = |dir: &str| {
        super::scripts(p, dir).fold(JavaLevels::default(), |all, text| all.and(java_levels(&String::from_utf8_lossy(&text), version)))
    };
    let (own, root, unread) = (levels(dir), levels(""), &p.unread_build().java_levels);
    if own.old || own.unread || root.old || unread.old {
        return false;
    }
    let kind = super::module_kind(p, module);
    if flags & if kind == Some("jvm") { SETS_JAVA } else { SETS_ANDROID } != 0 {
        return true;
    }
    // The default, or a toolchain's, unless something greenlight does not follow sets another.
    let is_known = |id: &String| super::target_sdk::is_known_plugin(id) || JAVA_PLUGINS.contains(&id.as_str());
    let plugins_known = |m: usize| p.module_info.get(m).is_some_and(|info| info.plugins.iter().all(is_known));
    let applies = |dir: &str| super::scripts(p, dir).any(|text| super::target_sdk::may_apply_another(&text));
    let settings = ["settings.gradle.kts", "settings.gradle"].iter().find_map(|name| std::fs::read(p.root.join(name)).ok());
    kind.is_some()
        && flags & OTHER_PLUGINS == 0
        && ![&own, &root, unread].iter().any(|l| l.unread || l.toolchain)
        && plugins_known(module as usize)
        && p.modules.iter().position(|d| d.is_empty()).is_none_or(plugins_known)
        && !applies(dir)
        && !applies("")
        && settings.is_some_and(|text| !super::target_sdk::reaches_outside(&text))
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
        let value = if let Some(value) = rest.strip_prefix('=').filter(|v| !v.starts_with('=')).or_else(|| rest.strip_prefix('(')).or_else(|| rest.strip_prefix(".set(")) {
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
    (ends && !rest.trim_start().starts_with(['.', '?', ':', '+'])).then_some(level)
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
    Some((number(&text[..end])?, &text[end..]))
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
            "setProperty(\"sourceCompatibility\", 7)",
        ] {
            assert_eq!(levels(s), JavaLevels { unread: true, ..GOOD }, "{s}");
        }
        for s in ["JavaLanguageVersion.of(7)", "jvmToolchain(jdk)", ".map(JavaLanguageVersion::of)", "JavaLanguageVersion.of(libs.versions.other.get())"] {
            assert_eq!(levels(s), JavaLevels { toolchain: true, ..GOOD }, "{s}");
        }
    }
}
