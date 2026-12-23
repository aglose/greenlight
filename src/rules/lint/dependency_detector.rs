//! lint's `DependencyDetector`, the base of the detectors that open the AARs a module depends on
//! (`PageAlignmentDetector`, `ProguardConsumerRulesDetector`).
//!
//! Source: lint-checks `com/android/tools/lint/checks/DependencyDetector.kt`.
//!
//! For a problem in the AAR of `group:name`, direct or transitive, lint looks for a place in the
//! project's own files:
//! 1. in the run of the one project that reads the version catalogs (`project::catalog_holder`),
//!    the first `[libraries]` entry of a library with a problem gets that finding, and the reading
//!    of the catalog ends there (`checkTomlDocument` returns);
//! 2. the first declaration in the module's build script whose string names `group:name`, whatever
//!    its configuration and version, gets it (a `libs.…` accessor has no string);
//! 3. what is left is reported at the file inside the unpacked AAR in Gradle's transform cache: an
//!    absolute path of the machine, which greenlight leaves to lint.
//!
//! The AARs are where the model says their manifests are: Gradle unpacks an AAR into one directory,
//! lint's `LintModelAndroidLibrary.folder`. Without a model there is nothing to open. A library
//! with a problem counts only when every variant of the module has it, since the model does not say
//! which variant lint analyses. Where greenlight cannot read a library, what depends on it is left
//! to lint: the catalog's finding may be about it, and no entry after it is reported.

use crate::engine::FileKind;
use crate::model::Model;
use crate::rules::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A string in a `dependencies { }` block, in the order of the script: `a` = `group:name`, or empty
/// where greenlight cannot tell which library it names.
const DECLARED: u16 = 1;

/// Notes the declarations of a module's build script, for `report`.
pub fn note_declarations(f: &KtFile, out: &mut Sink) {
    if !super::gradle::is_module_build_script(f) {
        return;
    }
    for (value, library) in super::gradle::dsl::dependency_strings(f) {
        out.fact(DECLARED, value, f.span(value).0, library.as_deref().unwrap_or(b""), b"", b"", 0);
    }
}

/// What a detector says of one library.
#[derive(Clone, Debug, PartialEq)]
pub enum Contents {
    /// It reports this message.
    Problem(String),
    Clean,
    /// greenlight cannot tell.
    Unknown,
}

/// A library of a module.
struct Library<'a> {
    /// `group:name:version`, as Gradle resolved it: one, or those of variants that differ.
    coordinates: Vec<&'a str>,
    /// Its unpacked AAR; `None` when greenlight does not know where that is, or variants have
    /// different versions of it.
    folder: Option<&'a Path>,
    /// Every variant has it.
    everywhere: bool,
}

/// The AARs (`group:name`) on a module's compile classpaths, tests' left out: lint's
/// `LintModelDependencies.getAll()` has the compile dependencies, so not a `runtimeOnly` library. What
/// greenlight cannot tell from a plain jar counts as one. `None` when the model does not say them all.
fn libraries<'a>(model: &'a Model, dir: &str) -> Option<HashMap<&'a str, Library<'a>>> {
    let module = model.find_module(dir)?;
    let own = format!("{} ", module.path);
    // Not a flavor whose name holds the letters (`latest`): its variant may be the one lint analyses.
    let main = |cfg: &str| !super::missing_class::is_test_name(cfg);
    let failed = |what: &str| !what.starts_with(':') || what.strip_prefix(&own).is_some_and(|w| main(w.split(':').next().unwrap_or(w)));
    if module.manifests.is_empty() || model.failed.iter().any(|(what, _)| failed(what)) {
        return None;
    }
    let mut unpacked: HashMap<&str, &Path> = HashMap::new();
    for &id in module.manifests.iter().filter(|(cfg, _)| main(cfg)).flat_map(|(_, ids)| ids) {
        let art = model.lib_manifests.get(id)?;
        unpacked.insert(&art.coordinates, art.path.parent()?);
    }
    let variants: Vec<&[usize]> = module.classpaths.iter().filter(|(cfg, _)| main(cfg)).map(|(_, ids)| &ids[..]).collect();
    let mut all: HashMap<&str, (Library, usize)> = HashMap::new();
    for ids in &variants {
        let mut here: Vec<&str> = Vec::new();
        for &id in *ids {
            let art = model.artifacts.get(id)?;
            let Some((library, _)) = art.coordinates.rsplit_once(':').filter(|_| !art.coordinates.starts_with("file:")) else { continue };
            let folder = unpacked.get(art.coordinates.as_str()).copied();
            // The classes of an AAR are in a jar Gradle made of it; a plain jar is the repository's.
            if folder.is_none() && !art.path.components().any(|c| c.as_os_str() == "transforms") {
                continue;
            }
            let (known, count) = all.entry(library).or_insert((Library { coordinates: vec![&art.coordinates], folder, everywhere: false }, 0));
            if !known.coordinates.contains(&art.coordinates.as_str()) {
                known.coordinates.push(&art.coordinates);
            }
            // One of two artifacts, or of two versions.
            if known.coordinates.len() > 1 || here.contains(&library) {
                known.folder = None;
            } else {
                *count += 1;
                here.push(library);
            }
        }
    }
    for (library, count) in all.values_mut() {
        library.everywhere = *count == variants.len();
    }
    Some(all.into_iter().map(|(name, (library, _))| (name, library)).collect())
}

/// Reports `issue` for the libraries `inspect` finds a problem in. `known_safe(group, name,
/// version)` is the detector's `isDependencyKnownSafe`, `None` where greenlight cannot tell;
/// `inspect(folder, coordinates)` its `getIncidentsFromAndroidLibrary`, the last problem of a
/// library standing for all (lint keeps one per library).
pub fn report(
    p: &Project,
    out: &mut ProjectSink,
    issue: &'static RuleMeta,
    known_safe: fn(&str, &str, &str) -> Option<bool>,
    inspect: fn(&Path, &str) -> Contents,
) {
    let Some(model) = p.model.clone() else { return };
    if !out.is_enabled(issue) {
        return;
    }
    let holder = crate::project::catalog_holder(&p.root, Some(&model));
    let mut inspected: HashMap<PathBuf, Contents> = HashMap::new();
    for (index, dir) in p.modules.iter().enumerate() {
        let runs_lint = model.find_module(dir).is_some_and(|m| matches!(m.kind.as_deref(), Some("app" | "lib")))
            && p.module_info.get(index).is_none_or(|m| super::gradle::dsl::has_lint_task(m.plugins.iter().map(String::as_str)));
        if !runs_lint || p.stale_modules.iter().any(|m| crate::model::norm_dir(m) == crate::model::norm_dir(dir)) {
            continue;
        }
        let reads_catalogs = match &holder {
            crate::project::CatalogHolder::Dir(d) => Some(d.as_str() == &**dir),
            crate::project::CatalogHolder::Apps if dir.is_empty() => Some(true),
            _ => None,
        };
        let declared: Vec<&Fact> = p.own(DECLARED).iter().filter(|f| p.module(f.file) as usize == index).collect();
        if declared.is_empty() && reads_catalogs != Some(true) {
            continue;
        }
        let Some(libraries) = libraries(&model, dir) else { continue };
        let mut contents = |library: &str| -> Contents {
            let Some(lib) = libraries.get(library) else { return Contents::Clean };
            // Fine in every version a variant has, or to be read.
            let mut safe = Some(true);
            for coordinates in &lib.coordinates {
                let mut parts = coordinates.splitn(3, ':');
                let (Some(group), Some(name), Some(version)) = (parts.next(), parts.next(), parts.next()) else { return Contents::Unknown };
                if safe == Some(true) {
                    safe = known_safe(group, name, version);
                }
            }
            // `jars` holds the AAR's classes, always there: without it the directory is not the
            // whole AAR (a bundle of `greenlight model` has the manifests alone).
            match (safe, lib.folder) {
                (Some(true), _) => Contents::Clean,
                (None, _) | (_, None) => Contents::Unknown,
                (Some(false), Some(folder)) => {
                    let found = inspected.entry(folder.to_path_buf()).or_insert_with(|| if folder.join("jars").is_dir() { inspect(folder, lib.coordinates[0]) } else { Contents::Unknown });
                    // Without a problem it does not matter whether lint's variant has it.
                    if lib.everywhere || *found == Contents::Clean { found.clone() } else { Contents::Unknown }
                }
            }
        };
        // Libraries whose finding is in the catalog, or may be.
        let mut taken: Vec<String> = Vec::new();
        match reads_catalogs {
            Some(false) => {}
            Some(true) => taken = report_in_catalog(p, out, issue, &mut contents),
            None => taken.extend(p.version_catalogs().iter().flat_map(entries).map(|(_, library)| library)),
        }
        for fact in declared {
            let library = p.str(fact.a);
            if library.is_empty() {
                // It may be the first to name any library.
                break;
            }
            if taken.iter().any(|t| t == library) {
                continue;
            }
            if let Contents::Problem(message) = contents(library) {
                out.report(issue, fact, message);
                taken.push(library.to_string());
            }
        }
    }
}

/// A catalog's libraries in its order, as `group:name`, and where lint locates each; without a
/// place where greenlight does not know what lint reads.
fn entries(catalog: &crate::catalog::Catalog) -> impl Iterator<Item = (Option<usize>, String)> + '_ {
    catalog.libraries.iter().filter_map(|l| {
        let library = format!("{}:{}", l.group, l.name);
        match l.lint.as_ref().map(|e| (e.value_at, e.coordinate.is_some())) {
            Some((at, true)) => Some((Some(at), library)),
            // Without a version of its own an entry is none to lint.
            _ if l.version.is_none() => None,
            _ => Some((None, library)),
        }
    })
}

/// `checkTomlDocument`: reports the first library with a problem in the catalog, and returns the
/// libraries whose finding is there, or may be.
fn report_in_catalog(p: &Project, out: &mut ProjectSink, issue: &'static RuleMeta, contents: &mut dyn FnMut(&str) -> Contents) -> Vec<String> {
    // Each catalog with its first library that is not known to be fine.
    let mut found = Vec::new();
    let mut plain = true;
    for catalog in p.version_catalogs() {
        plain &= catalog.plain && !catalog.irregular.iter().any(|s| s == "libraries" || s == "versions");
        let first = entries(catalog).map(|(at, library)| (at, contents(&library), library)).find(|(_, c, _)| *c != Contents::Clean);
        found.extend(first.map(|f| (catalog, f)));
    }
    if let (true, [(catalog, (Some(at), Contents::Problem(message), library))]) = (plain, &found[..]) {
        report_at(p, out, issue, catalog, *at, message);
        return vec![library.clone()];
    }
    if plain {
        // The first one that has a problem, and then any after it.
        let from = |(catalog, (_, _, first)): &(&crate::catalog::Catalog, (_, _, String))| entries(catalog).map(|(_, l)| l).skip_while(|l| l != first).collect::<Vec<_>>();
        return found.iter().flat_map(from).collect();
    }
    p.version_catalogs().iter().flat_map(|c| &c.libraries).map(|l| format!("{}:{}", l.group, l.name)).collect()
}

fn report_at(p: &Project, out: &mut ProjectSink, issue: &'static RuleMeta, catalog: &crate::catalog::Catalog, at: usize, message: &str) {
    // `p.files` is sorted by path, one entry per path.
    let Ok(file) = p.files.binary_search_by(|sf| sf.rel.as_str().cmp(&catalog.path)) else { return };
    let text = catalog.text.as_bytes();
    if p.files[file].kind != FileKind::Text || at >= text.len() || out.ignored_at_file(issue, file as u32) {
        return;
    }
    // lint reports it without an element, so a `# noinspection` comment does nothing here.
    let (line, col) = super::proguard::LineStarts::new(text).line_col(text, at);
    out.report_at(issue, file as u32, line, col, message.to_string());
}

/// The groups both detectors take for fine: Google's own.
pub fn is_googles(group: &str) -> bool {
    ["androidx.", "com.google.", "com.android.", "com.crashlytics."].iter().any(|g| group.starts_with(g)) || group == "org.chromium.net"
}

/// `Version.compareTo` of `com.android.ide.common.gradle`: Gradle's order. `None` for a version
/// with an empty part.
pub fn compare_versions(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;
    let (a, b) = (parts(a)?, parts(b)?);
    let differing = a.iter().zip(&b).map(|(x, y)| compare_parts(x, y)).find(|o| *o != Ordering::Equal);
    // One is the start of the other: a number after it makes that the later one, a word the earlier.
    let longer = |rest: &str| if is_number(rest) { Ordering::Greater } else { Ordering::Less };
    Some(differing.unwrap_or_else(|| match (a.get(b.len()), b.get(a.len())) {
        (Some(rest), _) => longer(rest),
        (_, Some(rest)) => longer(rest).reverse(),
        _ => Ordering::Equal,
    }))
}

fn is_number(part: &str) -> bool {
    part.starts_with(|c: char| c.is_ascii_digit())
}

/// Between separators, digits and anything else are parts of their own.
fn parts(version: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    for mut piece in version.split(['.', '-', '_', '+']) {
        if piece.is_empty() {
            return None;
        }
        while !piece.is_empty() {
            let number = is_number(piece);
            let end = piece.find(|c: char| c.is_ascii_digit() != number).unwrap_or(piece.len());
            out.push(&piece[..end]);
            piece = &piece[end..];
        }
    }
    Some(out)
}

fn compare_parts(a: &str, b: &str) -> std::cmp::Ordering {
    const SPECIAL: [&str; 6] = ["rc", "snapshot", "final", "ga", "release", "sp"];
    let rank = |part: &str| match SPECIAL.iter().position(|s| part.eq_ignore_ascii_case(s)) {
        Some(i) => 2 + i,
        None if is_number(part) => 8,
        None => usize::from(!part.eq_ignore_ascii_case("dev")),
    };
    let (ra, rb) = (rank(a), rank(b));
    match (ra, rb) {
        (8, 8) => {
            let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
            a.len().cmp(&b.len()).then_with(|| a.cmp(b))
        }
        (1, 1) => a.encode_utf16().cmp(b.encode_utf16()),
        _ => ra.cmp(&rb),
    }
}

#[cfg(test)]
mod tests {
    use super::compare_versions;
    use std::cmp::Ordering::{Equal, Greater, Less};

    #[test]
    fn versions_order_as_gradle_has_them() {
        for (a, b, want) in [
            ("1.42.0", "1.42.0", Equal),
            ("1.43.0", "1.42.0", Greater),
            ("1.1.0-beta02", "1.1.0-beta01", Greater),
            ("16.0.0-beta10", "16.0.0-beta5", Greater),
            ("1.0.0-alpha02", "1.0.0-beta02", Less),
            ("1.0.0-rc01", "1.0.0-beta02", Greater),
            ("1.0.0", "1.0.0-beta02", Greater),
            ("1.0", "1.0.0", Less),
            ("1.0-dev", "1.0-alpha", Less),
            ("1.0-SNAPSHOT", "1.0-rc", Greater),
            ("0.10.20", "0.20230731", Less),
        ] {
            assert_eq!(compare_versions(a, b), Some(want), "{a} {b}");
            assert_eq!(compare_versions(b, a), Some(want.reverse()), "{b} {a}");
        }
        assert_eq!(compare_versions("1..0", "1.0"), None);
    }
}
