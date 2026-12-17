//! Which project modules' resources lint's resource repository holds for a module of a Gradle
//! build (`LintResourceRepository`): the module's own, then those of `allLibraries` that are not
//! external, which AGP's lint model takes from the variant's compile classpath. So a module a
//! dependency reaches through `implementation` is not there, and one through `api` is (measured
//! with `gradle :app:lint`, AGP 9.3.2 and 9.6.0-alpha02: `tests/fixtures/lint-model/cross_module_resources`).

use crate::model::{Model, Module};
use crate::project::Project;

/// The project modules on the compile classpath of every debug variant of `m` (the variant
/// `lintDebug` analyses), as indices into `p.modules`, `m` left out: `None` unless the model says
/// it for each such variant and they agree, and each is a module of this run.
pub(super) fn compile_projects(p: &Project, model: &Model, m: &Module) -> Option<Vec<u32>> {
    let mut agreed: Option<Vec<&str>> = None;
    for (name, _, _) in super::missing_class::judged_classpaths(m) {
        let (_, projects) = m.classpath_projects.iter().find(|(c, _)| c == name)?;
        let mut paths: Vec<&str> = projects.iter().map(String::as_str).collect();
        paths.sort_unstable();
        paths.dedup();
        match &agreed {
            None => agreed = Some(paths),
            Some(a) if *a == paths => {}
            Some(_) => return None,
        }
    }
    agreed?
        .into_iter()
        .filter(|&path| path != m.path)
        .map(|path| {
            let dep = model.modules.iter().find(|d| d.path == path)?;
            let dir = if dep.dir == "." { "" } else { dep.dir.as_str() };
            p.modules.binary_search_by(|d| d.as_str().cmp(dir)).ok().map(|i| i as u32)
        })
        .collect()
}

/// `compile_projects` of the module at index `module` of `p.modules`.
pub(super) fn module_compile_projects(p: &Project, module: u32) -> Option<Vec<u32>> {
    let model = p.model.as_deref()?;
    let m = model.find_module(p.modules.get(module as usize)?)?;
    compile_projects(p, model, m)
}

/// The project modules on a module's compile classpath as its build script and its dependencies'
/// say, for a build the model does not tell of: those it declares for compiling the debug variant
/// (`implementation`, `api`, `compileOnly`, `debugImplementation`, not the tests' or `release`'s),
/// then, from each, those it declares with `api`. `None` where a configuration may or may not be
/// the analysed variant's (a product flavor's, another build type's: `paidImplementation`). A
/// dependency a convention plugin adds is not seen.
pub(super) fn script_compile_projects(p: &Project, module: u32) -> Option<Vec<u32>> {
    let mut out: Vec<u32> = Vec::new();
    let info = p.module_info.get(module as usize)?;
    let mut stack: Vec<u32> = Vec::new();
    for (d, c) in &info.script_dependencies {
        match feeds(c) {
            Feeds::Unknown => return None,
            Feeds::Compile | Feeds::Exported => stack.push(*d),
            Feeds::Nothing => {}
        }
    }
    stack.reverse();
    while let Some(d) = stack.pop() {
        if d == module || out.contains(&d) {
            continue;
        }
        out.push(d);
        let Some(dep) = p.module_info.get(d as usize) else { continue };
        for (e, c) in dep.script_dependencies.iter().rev() {
            match feeds(c) {
                Feeds::Unknown => return None,
                Feeds::Exported => stack.push(*e),
                Feeds::Compile | Feeds::Nothing => {}
            }
        }
    }
    Some(out)
}

/// What a dependency in a configuration is to the compile classpath of the debug variant lint
/// analyses.
#[derive(Debug, PartialEq)]
enum Feeds {
    /// Not on it: the tests', `release`'s, or not a compile configuration (`runtimeOnly`, `ksp`).
    Nothing,
    /// On it (`implementation`, `compileOnly`, `debugImplementation`).
    Compile,
    /// On it and on its consumers' (`api`, `debugApi`, `compileOnlyApi`).
    Exported,
    /// A product flavor's or another build type's (`paidImplementation`, `stagingApi`): whether
    /// lint's variant has it is not the script's to say.
    Unknown,
}

fn feeds(config: &str) -> Feeds {
    let lower = config.to_ascii_lowercase();
    let Some((prefix, exported)) = [("compileonlyapi", true), ("implementation", false), ("compileonly", false), ("api", true)]
        .iter()
        .find_map(|&(base, exported)| lower.strip_suffix(base).map(|prefix| (prefix, exported)))
    else {
        return Feeds::Nothing;
    };
    if ["test", "androidtest", "screenshottest"].iter().any(|t| prefix.starts_with(t)) {
        return Feeds::Nothing;
    }
    match prefix {
        "" | "debug" if exported => Feeds::Exported,
        "" | "debug" => Feeds::Compile,
        "release" => Feeds::Nothing,
        _ => Feeds::Unknown,
    }
}

/// Whether a file is in a `main` resource directory the model lists.
pub(super) fn in_main_res(model: &Model, path: &str) -> bool {
    model.source_dir_for_file(path).is_some_and(|(_, sd)| sd.set == "main" && sd.kind == "res")
}

#[cfg(test)]
mod tests {
    use super::{feeds, Feeds};

    #[test]
    fn the_configurations_that_compile_the_analysed_code() {
        for c in ["implementation", "compileOnly", "debugImplementation", "debugCompileOnly"] {
            assert_eq!(feeds(c), Feeds::Compile, "{c}");
        }
        for c in ["api", "debugApi", "compileOnlyApi"] {
            assert_eq!(feeds(c), Feeds::Exported, "{c}");
        }
        for c in ["releaseImplementation", "releaseApi", "releaseCompileOnly", "testImplementation", "androidTestImplementation", "testFixturesApi", "testDebugImplementation", "screenshotTestImplementation", "runtimeOnly", "debugRuntimeOnly", "ksp", "kapt", "lintChecks", "coreLibraryDesugaring"] {
            assert_eq!(feeds(c), Feeds::Nothing, "{c}");
        }
        for c in ["freeApi", "paidImplementation", "freeDebugImplementation", "stagingCompileOnly"] {
            assert_eq!(feeds(c), Feeds::Unknown, "{c}");
        }
    }
}
