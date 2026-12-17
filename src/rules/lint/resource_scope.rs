//! Which project modules' resources lint's resource repository holds for a module of a Gradle
//! build (`LintResourceRepository`): the module's own, then those of `allLibraries` that are not
//! external, which AGP's lint model takes from the variant's compile classpath. So a module a
//! dependency reaches through `implementation` is not there, and one through `api` is (measured
//! with `gradle :app:lint`, AGP 9.3.2 and 9.6.0-alpha02: `tests/fixtures/lint-model/cross_module_resources`).

use crate::model::{Model, Module};
use crate::project::Project;

/// What `module_compile_projects` keeps for a run (`Project::compile_projects`).
pub(crate) struct CompileProjects {
    /// Per module of the model, its index in `p.modules` (`None`: not a module of this run).
    of_model: Vec<Option<u32>>,
    /// Per module of `p.modules`, its compile projects, once asked for.
    of_module: Box<[std::sync::OnceLock<Option<Box<[u32]>>>]>,
}

/// The project modules on the compile classpath of every debug variant of `m` (the variant
/// `lintDebug` analyses), as indices into `p.modules`, `m` left out: `None` unless the model says
/// it for each such variant and they agree, and each is a module of this run. `of_model`: as in
/// `CompileProjects`.
fn compile_projects(model: &Model, m: &Module, of_model: &[Option<u32>]) -> Option<Vec<u32>> {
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
    agreed?.into_iter().filter(|&path| path != m.path).map(|path| of_model[model.module_index_by_path(path)?]).collect()
}

/// `compile_projects` of the module at index `module` of `p.modules`, worked out once per run and
/// shared by the checks that ask.
pub(super) fn module_compile_projects<'p>(p: &'p Project, module: u32) -> Option<&'p [u32]> {
    let model = p.model.as_deref()?;
    let kept = p.compile_projects.get_or_init(|| CompileProjects {
        of_model: model
            .modules
            .iter()
            .map(|dep| {
                let dir = if dep.dir == "." { "" } else { dep.dir.as_str() };
                p.modules.binary_search_by(|d| d.as_str().cmp(dir)).ok().map(|i| i as u32)
            })
            .collect(),
        of_module: p.modules.iter().map(|_| std::sync::OnceLock::new()).collect(),
    });
    kept.of_module
        .get(module as usize)?
        .get_or_init(|| {
            let m = model.find_module(&p.modules[module as usize])?;
            compile_projects(model, m, &kept.of_model).map(Vec::into_boxed_slice)
        })
        .as_deref()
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
    for &(d, c) in &info.script_dependencies {
        match feeds(p.s(c)) {
            Feeds::Unknown => return None,
            Feeds::Compile | Feeds::Exported => stack.push(d),
            Feeds::Nothing => {}
        }
    }
    stack.reverse();
    let mut seen = vec![false; p.modules.len()];
    while let Some(d) = stack.pop() {
        if d == module {
            continue;
        }
        match seen.get_mut(d as usize) {
            Some(true) => continue,
            Some(s) => *s = true,
            None if out.contains(&d) => continue,
            None => {}
        }
        out.push(d);
        let Some(dep) = p.module_info.get(d as usize) else { continue };
        for &(e, c) in dep.script_dependencies.iter().rev() {
            match feeds(p.s(c)) {
                Feeds::Unknown => return None,
                Feeds::Exported => stack.push(e),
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

/// `config` in any case (`debugImplementation`, `DEBUGAPI`): what it is matched with is lower case.
fn feeds(config: &[u8]) -> Feeds {
    let strip_suffix = |base: &[u8]| config.len().checked_sub(base.len()).filter(|&at| config[at..].eq_ignore_ascii_case(base)).map(|at| &config[..at]);
    let Some((prefix, exported)) = [(&b"compileonlyapi"[..], true), (b"implementation", false), (b"compileonly", false), (b"api", true)]
        .iter()
        .find_map(|&(base, exported)| strip_suffix(base).map(|prefix| (prefix, exported)))
    else {
        return Feeds::Nothing;
    };
    let starts_with = |t: &[u8]| prefix.len() >= t.len() && prefix[..t.len()].eq_ignore_ascii_case(t);
    if [&b"test"[..], b"androidtest", b"screenshottest"].iter().any(|t| starts_with(t)) {
        return Feeds::Nothing;
    }
    let is = |word: &[u8]| prefix.eq_ignore_ascii_case(word);
    if prefix.is_empty() || is(b"debug") {
        if exported {
            Feeds::Exported
        } else {
            Feeds::Compile
        }
    } else if is(b"release") {
        Feeds::Nothing
    } else {
        Feeds::Unknown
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
            assert_eq!(feeds(c.as_bytes()), Feeds::Compile, "{c}");
        }
        for c in ["api", "debugApi", "compileOnlyApi"] {
            assert_eq!(feeds(c.as_bytes()), Feeds::Exported, "{c}");
        }
        for c in ["releaseImplementation", "releaseApi", "releaseCompileOnly", "testImplementation", "androidTestImplementation", "testFixturesApi", "testDebugImplementation", "screenshotTestImplementation", "runtimeOnly", "debugRuntimeOnly", "ksp", "kapt", "lintChecks", "coreLibraryDesugaring"] {
            assert_eq!(feeds(c.as_bytes()), Feeds::Nothing, "{c}");
        }
        for c in ["freeApi", "paidImplementation", "freeDebugImplementation", "stagingCompileOnly"] {
            assert_eq!(feeds(c.as_bytes()), Feeds::Unknown, "{c}");
        }
    }
}
