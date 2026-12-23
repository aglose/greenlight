//! Which directories greenlight reads nothing in: hidden ones, dependencies and build output. Every
//! walk that must agree on what the project holds asks [`Skipped`].

use std::path::Path;

/// Dependencies and build output, by name. A `build` directory is one of them unless it is a package
/// ([`Skipped::is_output`]).
pub const NAMES: &[&str] = &["build", "node_modules", "Pods", "DerivedData"];

/// The build files that make a directory a Gradle or Maven project's.
const BUILD_FILES: [&str; 5] = ["build.gradle.kts", "build.gradle", "pom.xml", "settings.gradle.kts", "settings.gradle"];

/// Whether a directory is a Gradle or Maven project's: its `build` is build output.
pub fn is_project_dir(dir: &Path) -> bool {
    has_build_file(dir) || dir.join("src").is_dir()
}

fn has_build_file(dir: &Path) -> bool {
    BUILD_FILES.iter().any(|f| dir.join(f).is_file())
}

/// Whether a tool that is not Gradle or Maven writes to the `build` of a directory: Flutter, npm,
/// CMake.
fn has_other_build(dir: &Path) -> bool {
    ["pubspec.yaml", "package.json", "CMakeLists.txt"].iter().any(|f| dir.join(f).is_file())
}

/// The directories left out of a walk from one root.
#[derive(Default)]
pub struct Skipped {
    /// The root's path from the top of its project: `app/src/main/kotlin` for `check
    /// app/src/main/kotlin`, empty for the project's own directory.
    root: String,
}

impl Skipped {
    pub fn new(root: &Path) -> Skipped {
        let root = crate::paths::canonical(root).unwrap_or_else(|_| root.to_path_buf());
        // Not the path from `/`: what is above the checkout must not count.
        let top = crate::targets::find_root(&root).or_else(|| root.ancestors().find(|dir| has_build_file(dir)).map(Path::to_path_buf));
        Skipped { root: top.and_then(|top| crate::targets::rel_to(&top, &root)).unwrap_or_default() }
    }

    /// Whether the `build` directory at `rel` (relative to the root), in the directory `parent`, is
    /// build output. It is a package only in a source set's Kotlin or Java directory
    /// (`src/main/kotlin/com/example/build`), and there not in a sample project of a test's.
    /// Anywhere else it may be any tool's output, below a `src` too (`src/mobile/build` is Flutter's).
    pub fn is_output(&self, parent: &Path, rel: &str) -> bool {
        let parts: Vec<&str> = self.root.split('/').chain(rel.split('/')).filter(|part| !part.is_empty()).collect();
        // The innermost such directory: a sample project has its own.
        let Some(at) = parts.windows(4).rposition(|p| p[0] == "src" && matches!(p[2], "kotlin" | "java")) else { return true };
        let below = parts.len() - (at + 4);
        is_project_dir(parent) || parent.ancestors().take(below).any(|dir| has_build_file(dir) || has_other_build(dir))
    }

    /// Whether greenlight reads nothing in the directory `name` at `rel` (relative to the root), in
    /// the directory `parent`.
    pub fn skips(&self, parent: &Path, rel: &str, name: &str) -> bool {
        name.starts_with('.') || NAMES.contains(&name) && (name != "build" || self.is_output(parent, rel))
    }

    /// The first directory of the path `rel` (relative to `root`) that is skipped, as a path; `last`
    /// says whether the path's last name is a directory too.
    pub fn first_in<'a>(&self, root: &Path, rel: &'a str, last: bool) -> Option<&'a str> {
        let ends = rel.match_indices('/').map(|(i, _)| i).chain(last.then_some(rel.len()));
        ends.map(|end| &rel[..end]).find(|dir| {
            let (parent, name) = dir.rsplit_once('/').unwrap_or(("", dir));
            self.skips(&root.join(parent), dir, name)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(tag: &str, files: &[&str]) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("greenlight-skipped-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        root
    }

    #[test]
    fn a_build_directory_is_a_package_only_in_a_source_sets_kotlin_or_java() {
        let files = [
            "settings.gradle.kts",
            "logic/src/main/kotlin/a/b.gradle.kts",
            "src/mobile/pubspec.yaml",
            "src/web/package.json",
            "app/src/test/kotlin/sample/build.gradle.kts",
            "app/src/test/java/maven/pom.xml",
            "app/src/test/java/nested/src/main/java/A.java",
            "app/src/test/kotlin/flutter/pubspec.yaml",
            "app/src/test/kotlin/mono/settings.gradle",
        ];
        let root = tree("package", &files);
        let skipped = Skipped::new(&root);
        let first = |rel: &str| skipped.first_in(&root, rel, false).map(str::to_string);
        for package in [
            "app/src/main/kotlin/a/build",
            "app/src/commonMain/kotlin/build",
            "src/test/java/a/build",
            // Beside a script plugin, which is a source file.
            "logic/src/main/kotlin/a/build",
            "app/src/test/java/nested/src/main/java/a/build",
        ] {
            assert_eq!(first(&format!("{package}/x/A.kt")), None, "{package}");
        }
        for output in [
            "build",
            "app/build",
            "src/build",
            "src/core/build",
            "src/mobile/build",
            "src/web/build",
            "src/java/build",
            "app/src/main/build",
            "app/src/main/cpp/build",
            "app/src/main/assets/build",
            "app/src/test/kotlin/sample/build",
            "app/src/test/java/maven/build",
            "app/src/test/java/nested/build",
            "app/src/test/kotlin/flutter/build",
            "app/src/test/kotlin/mono/src/mobile/build",
            "app/src/main/kotlin/a/.idea",
            "app/src/main/kotlin/a/node_modules",
        ] {
            assert_eq!(first(&format!("{output}/x/G.kt")).as_deref(), Some(output));
        }
        // The path's own last name, when it is a directory's.
        assert_eq!(skipped.first_in(&root, "app/build", true), Some("app/build"));
        assert_eq!(skipped.first_in(&root, "app/build", false), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_root_inside_the_sources_is_placed_by_its_project() {
        // Not by what is above the project: this one is checked out in `src/x/java`.
        let root = tree("root", &["src/x/java/settings.gradle", "src/x/java/a/A.txt", "maven/pom.xml", "maven/src/main/kotlin/a/A.kt"]);
        let output = |dir: &str, rel: &str| {
            let dir = root.join(dir);
            Skipped::new(&dir).skips(&dir.join(rel), &format!("{rel}/build"), "build")
        };
        assert!(output("src/x/java", "a"));
        for dir in ["maven", "maven/src", "maven/src/main", "maven/src/main/kotlin"] {
            assert!(!output(dir, "maven/src/main/kotlin/a".strip_prefix(&format!("{dir}/")).unwrap()), "{dir}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
