//! Which project modules' resources lint's resource repository holds for a module of a Gradle
//! build (`LintResourceRepository`): the module's own, then those of `allLibraries` that are not
//! external, which AGP's lint model takes from the variant's compile classpath. So a module a
//! dependency reaches through `implementation` is not there, and one through `api` is (measured
//! with `gradle :app:lint`, AGP 9.3.2 and 9.6.0-alpha02: `tests/fixtures/lint-model/cross_module_dimen`).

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
/// say, for a build the model does not tell of: those it declares for compiling its code
/// (`implementation`, `api`, `compileOnly`, a variant's own, not the tests'), then, from each, those
/// it declares with `api`. A dependency a convention plugin adds is not seen.
pub(super) fn script_compile_projects(p: &Project, module: u32) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    let Some(info) = p.module_info.get(module as usize) else { return out };
    let mut stack: Vec<u32> = info.script_dependencies.iter().filter(|(_, c)| compiles(c)).map(|&(d, _)| d).collect();
    stack.reverse();
    while let Some(d) = stack.pop() {
        if d == module || out.contains(&d) {
            continue;
        }
        out.push(d);
        if let Some(dep) = p.module_info.get(d as usize) {
            stack.extend(dep.script_dependencies.iter().rev().filter(|(_, c)| c == "api" || c.ends_with("Api")).map(|&(d, _)| d));
        }
    }
    out
}

/// Whether a configuration puts a module on the compile classpath of the code lint analyses.
fn compiles(config: &str) -> bool {
    let lower = config.to_ascii_lowercase();
    !lower.contains("test") && (lower.ends_with("implementation") || lower.ends_with("api") || lower.ends_with("compileonly"))
}

/// Whether a file is in a `main` resource directory the model lists.
pub(super) fn in_main_res(model: &Model, path: &str) -> bool {
    model.source_dir_for_file(path).is_some_and(|(_, sd)| sd.set == "main" && sd.kind == "res")
}

#[cfg(test)]
mod tests {
    use super::compiles;

    #[test]
    fn the_configurations_that_compile_the_analysed_code() {
        for c in ["implementation", "api", "compileOnly", "debugImplementation", "freeApi", "debugCompileOnly"] {
            assert!(compiles(c), "{c}");
        }
        for c in ["testImplementation", "androidTestImplementation", "testFixturesApi", "debugTestImplementation", "runtimeOnly", "ksp", "kapt", "lintChecks", "coreLibraryDesugaring"] {
            assert!(!compiles(c), "{c}");
        }
    }
}
