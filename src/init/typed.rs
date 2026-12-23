//! Whether a repository runs detekt with type resolution, for `init`'s `[detekt] type-resolution`.
//!
//! detekt's Gradle plugin runs with type resolution in each compilation's and each Android
//! variant's task (`detektMain`, `detektTest`, `detektDebug`, detekt 2.0's KMP `detektMainJvm`,
//! 1.23's `detektJvmMain`), and in any Detekt task the build gives a classpath; plain `detekt`,
//! detekt 2.0's `detekt<SourceSet>SourceSet` and 1.23's tasks of non-JVM KMP targets
//! (`detektMetadataMain`, `detektJsMain`) run without, and so never run the rules detekt marks as
//! needing it. Which of them the build runs is up to its CI, hooks and scripts (and the tasks its
//! own tasks depend on): those are read, as text.
//!
//! What is read: every CI configuration, hook and script file in the hidden directories CI keeps
//! them in (`.github` — workflows, composite actions, scripts —, `.gitlab`, `.circleci`, `.husky`,
//! …), CI and task-runner files by name anywhere (`.gitlab-ci.yml` and the files it includes
//! locally, `.travis.yml`, `Jenkinsfile*`, `Fastfile`, `Makefile`, `justfile`, `Taskfile.yml`,
//! `lefthook.yml`, …), shell scripts (`*.sh`, or a shebang), and the build: its scripts and its
//! build logic's sources (`buildSrc`, `build-logic`, included builds), comments left out.
//!
//! In CI's files a task counts where it is run, not where it is only named (a step's `name:`, an
//! `echo`, `-x detektMain`); in the build, where a task depends on it (`dependsOn`, `finalizedBy`).

use std::path::Path;

/// Hidden directories CI's configuration, git hooks and their scripts are kept in (`walk` skips
/// hidden directories).
const CI_DIRS: &[&str] = &[".github", ".gitlab", ".circleci", ".buildkite", ".gitea", ".forgejo", ".woodpecker", ".teamcity", ".bitrise", ".azure-pipelines", ".azuredevops", ".ci", ".husky", ".githooks", ".git-hooks", ".hooks"];
/// CI configuration and task-runner files, by name, wherever they are.
const CI_FILES: &[&str] = &[
    ".gitlab-ci.yml", ".travis.yml", ".drone.yml", ".woodpecker.yml", ".woodpecker.yaml", "bitbucket-pipelines.yml", "bitrise.yml", "azure-pipelines.yml", "appveyor.yml", ".appveyor.yml",
    "codemagic.yaml", "codemagic.yml", "cloudbuild.yaml", "cloudbuild.yml", "Fastfile", "Makefile", "makefile", "GNUmakefile", "justfile", "Justfile", ".justfile", "Taskfile.yml", "Taskfile.yaml",
    "taskfile.yml", "taskfile.yaml", "lefthook.yml", "lefthook.yaml", ".lefthook.yml", ".lefthook.yaml", ".pre-commit-config.yaml",
];
/// The extensions of configuration and script files in `CI_DIRS` (besides files without one, as
/// git hooks are): not documentation (`.md`), templates or data.
const CI_EXTENSIONS: &[&str] = &["yml", "yaml", "sh", "bash", "zsh", "groovy", "kts", "kt", "gradle", "jenkinsfile", "Jenkinsfile"];
/// The beginnings of detekt's Gradle tasks (and configurations) that do not run detekt: baselines,
/// reports, its configuration.
const DETEKT_OTHER: &[&str] = &["Baseline", "Create", "Generate", "Report", "Plugins", "Formatting", "Config"];
/// detekt 1.23's Kotlin Multiplatform targets that are not JVM ones: their tasks
/// (`detekt<Target><Compilation>`) get no classpath. (detekt 2.0 gives them only `…SourceSet` tasks.)
const NON_JVM_TARGETS: &[&str] = &["Metadata", "Js", "Wasm", "Ios", "Macos", "Linux", "Mingw", "Tvos", "Watchos", "AndroidNative", "Native"];
/// The most of a block or an argument list that is looked into.
const SPAN_LIMIT: usize = 64 * 1024;
/// Directories never looked into.
const SKIP: &[&str] = &["build", "node_modules", "Pods", "DerivedData", "out", "target", ".gradle", ".git", ".idea", ".kotlin"];

/// A Detekt task the build registers (`defined`) or configures by name (`named("detektMain")`,
/// `tasks.detekt { }`; `""` for `withType`, every one), whether its block gives it a classpath, and
/// the file.
#[derive(Debug, PartialEq)]
struct Task {
    name: String,
    defined: bool,
    typed: bool,
    file: String,
}

/// What the build declares that names its tasks: its Detekt tasks, Android build types and
/// flavors, and Kotlin JVM and Android targets.
struct Build {
    tasks: Vec<Task>,
    /// Android build types and flavors, and JVM source sets: names of compilations and variants.
    variants: Vec<String>,
    /// Kotlin JVM and Android targets, and the other targets, by name.
    targets: Vec<String>,
    other_targets: Vec<String>,
}

/// The build's scripts (`walk` lists them, with their `//` comments blanked) and its build
/// logic's sources (`.kt`, `.kts`, `.gradle` under `logic_dirs`, its directories, but not in a
/// test source set), each with its comments blanked.
pub(super) fn build_texts(root: &Path, scripts: &[(&String, String)], logic_dirs: &[String]) -> Vec<(String, String)> {
    let mut build_texts: Vec<(String, String)> = scripts.iter().map(|(f, text)| (f.to_string(), strip_code_comments(text))).collect();
    let mut logic = Vec::new();
    for d in logic_dirs {
        let mut under = Vec::new();
        walk_all(&root.join(d), d, 0, &mut under);
        // Not a test source set's (`src/test`, `src/functionalTest`, and the fixtures in them): the
        // first `src/<set>/` under the directory, not one in a fixture (`src/test/…/buildSrc/src/main`).
        logic.extend(under.into_iter().filter(|f| {
            let rel = f.strip_prefix(d.as_str()).unwrap_or(f).trim_start_matches('/');
            let mut segments = rel.split('/');
            let first_set = segments.by_ref().position(|s| s == "src").and_then(|_| segments.next());
            !first_set.is_some_and(|set| set.to_ascii_lowercase().contains("test") && rel.contains(&format!("src/{set}/")))
        }));
    }
    logic.sort();
    logic.dedup();
    for f in logic {
        if (f.ends_with(".kt") || f.ends_with(".kts") || f.ends_with(".gradle")) && !f.chars().any(char::is_control) && !build_texts.iter().any(|(b, _)| *b == f) {
            if let Some(text) = read_lossy(&root.join(&f)) {
                build_texts.push((f, strip_code_comments(&text)));
            }
        }
    }
    build_texts
}

/// Append build scripts and convention plugin sources from external `includeBuild("../...")`
/// directories (sibling builds in a multi-composite monorepo) into `build_texts`, skipping
/// test source sets.
pub(super) fn append_external_logic_texts(ext_logic: &[(String, std::path::PathBuf)], build_texts: &mut Vec<(String, String)>) {
    for (prefix, abs_dir) in ext_logic {
        let mut under = Vec::new();
        walk_all(abs_dir, prefix, 0, &mut under);
        under.sort();
        under.dedup();
        for f in under {
            let rel = f.strip_prefix(prefix.as_str()).unwrap_or(&f).trim_start_matches('/');
            let mut segments = rel.split('/');
            let first_set = segments.by_ref().position(|s| s == "src").and_then(|_| segments.next());
            if first_set.is_some_and(|set| set.to_ascii_lowercase().contains("test") && rel.contains(&format!("src/{set}/"))) {
                continue;
            }
            if (f.ends_with(".kt") || f.ends_with(".kts") || f.ends_with(".gradle"))
                && !f.chars().any(char::is_control)
                && !build_texts.iter().any(|(b, _)| *b == f)
            {
                if let Some(text) = read_lossy(&abs_dir.join(rel)) {
                    build_texts.push((f, strip_code_comments(&text)));
                }
            }
        }
    }
}

/// What runs detekt with type resolution (`runs :app:detektMain`, `gives every Detekt task a
/// classpath`), and the file that says so. `build_texts` are the build's scripts and its build
/// logic's sources, as `build_texts` gives them, `detekt_major` the
/// detekt release's major version, when known (2.0 reads a Detekt task's `libraries`, and ignores
/// its deprecated `classpath`; 1.x has only `classpath`).
pub(super) fn typed_detekt_task(root: &Path, files: &[String], build_texts: &[(String, String)], detekt_major: Option<u32>) -> Option<(String, String)> {
    let keys: &[&str] = match detekt_major {
        Some(1) => &["classpath"],
        Some(_) => &["libraries"],
        None => &["classpath", "libraries"],
    };
    let build = Build::read(build_texts, keys);
    // `withType<Detekt> { classpath… }`, or plain `detekt` given one: every run of detekt is typed.
    if let Some(t) = build.tasks.iter().find(|t| t.typed && (t.name.is_empty() || t.name == "detekt")) {
        let what = if t.name.is_empty() { "gives every Detekt task a classpath" } else { "gives detekt a classpath" };
        return Some((what.to_string(), t.file.clone()));
    }

    for (f, text) in ci_files(root, files) {
        let name = f.rsplit('/').next().unwrap_or(&f);
        let yaml = name.ends_with(".yml") || name.ends_with(".yaml");
        let groovy = name.starts_with("Jenkinsfile") || name.ends_with(".jenkinsfile") || name.ends_with(".Jenkinsfile") || name.ends_with(".groovy") || name.ends_with(".kts") || name.ends_with(".kt");
        let stripped = if groovy { strip_slash_comments(&text) } else { strip_hash_comments(&text) };
        // A matrix may hold the task under `name:` (`run: ./gradlew ${{ matrix.name }}`).
        let labels = yaml && !(text.contains("matrix.name") || (text.contains("matrix.") && (text.contains(".name }}") || text.contains(".name}}"))));
        for line in mask_heredocs(&stripped).lines().filter(|l| !labels || !is_yaml_label(l)) {
            let line = mask_echo(line);
            if let Some((written, _)) = detekt_tasks_in(&line).into_iter().find(|(_, name)| build.is_typed(name)) {
                return Some((format!("runs {written}"), f));
            }
            // detekt's command line given the libraries.
            if (line.contains("detekt-cli") || line.split_whitespace().any(|w| w == "detekt")) && (line.contains("--classpath") || line.contains(" -cp ")) {
                return Some(("runs detekt's command line with a classpath".to_string(), f));
            }
        }
    }

    // What the build's own tasks depend on (`check`'s `dependsOn("detektMain")`).
    for (f, text) in build_texts {
        for span in dependency_spans(text) {
            if let Some((written, _)) = detekt_tasks_in(span).into_iter().find(|(_, name)| build.is_typed(name)) {
                return Some((format!("makes a task depend on {written}"), f.clone()));
            }
            if span.contains("withType") && has_word(span, "Detekt") {
                return Some(("makes a task depend on every Detekt task".to_string(), f.clone()));
            }
        }
    }
    None
}

/// CI's configuration, hooks, scripts and task runners: each file and its text.
fn ci_files(root: &Path, files: &[String]) -> Vec<(String, String)> {
    let mut paths: Vec<String> = Vec::new();
    for d in CI_DIRS {
        walk_all(&root.join(d), d, 0, &mut paths);
    }
    // Multi-composite monorepo: when `root` is a composite subdirectory with no `.github/` of its
    // own, look up to the enclosing git root (at most 3 levels up) for `.github/workflows` and
    // `.github/actions` so `init` still sees CI tasks like `detektDebug`.
    if !root.join(".github").is_dir() {
        let mut cur = root.parent();
        let mut up = String::new();
        for _ in 0..3 {
            let Some(dir) = cur else { break };
            up.push_str(if up.is_empty() { ".." } else { "/.." });
            let is_git_root = dir.join(".git").exists();
            if is_git_root && dir.join(".github").is_dir() {
                for sub in [".github/workflows", ".github/actions"] {
                    let p = dir.join(sub);
                    if p.is_dir() {
                        walk_all(&p, &format!("{up}/{sub}"), 0, &mut paths);
                    }
                }
                break;
            }
            if is_git_root {
                break;
            }
            cur = dir.parent();
        }
    }
    paths.retain(|f| {
        let name = f.rsplit('/').next().unwrap_or(f);
        match name.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() => CI_EXTENSIONS.contains(&ext) || CI_FILES.contains(&name),
            _ => true, // no extension: a hook, a script
        }
    });
    paths.sort();
    let is_ci = |name: &str| CI_FILES.contains(&name) || name.starts_with("Jenkinsfile") || name.ends_with(".jenkinsfile") || name.ends_with(".Jenkinsfile") || name.starts_with(".lintstagedrc") || name.starts_with("lint-staged.config");
    let mut npm = Vec::new();
    for f in files {
        let name = f.rsplit('/').next().unwrap_or(f);
        let script = name.ends_with(".sh") || name.ends_with(".bash") || (!name.contains('.') && read_lossy(&root.join(f)).is_some_and(|t| t.starts_with("#!")));
        if is_ci(name) || script {
            paths.push(f.clone());
        } else if name == "package.json" {
            npm.push(f.clone());
        }
    }
    let mut out: Vec<(String, String)> = Vec::new();
    let mut included: Vec<String> = Vec::new();
    let mut i = 0;
    while i < paths.len() {
        let f = paths[i].clone();
        i += 1;
        if f.chars().any(char::is_control) || out.iter().any(|(o, _)| *o == f) {
            continue;
        }
        let Some(text) = read_lossy(&root.join(&f)) else { continue };
        // In .github, workflows, actions and scripts: not issue forms, templates or settings.
        let name = f.rsplit('/').next().unwrap_or(&f);
        let script = name.ends_with(".sh") || name.ends_with(".bash") || name.ends_with(".zsh") || text.starts_with("#!");
        if f.starts_with(".github/") && !f.starts_with(".github/workflows/") && !f.starts_with(".github/actions/") && !script {
            continue;
        }
        // GitLab's local includes (`- local: ci/x.yml`, `include: [a.yml, b.yml]`), wherever they are.
        if f.ends_with(".gitlab-ci.yml") || f.starts_with(".gitlab/") || included.contains(&f) {
            for line in text.lines() {
                let line = line.trim().trim_start_matches("- ").trim_start_matches("include:").trim().trim_start_matches("local:").trim();
                for item in line.trim_start_matches('[').trim_end_matches(']').split(',') {
                    let item = item.trim().trim_start_matches("local:").trim().trim_matches(['"', '\'']).trim_start_matches('/');
                    if (item.ends_with(".yml") || item.ends_with(".yaml")) && !item.contains("..") && !item.contains("://") && root.join(item).is_file() {
                        paths.push(item.to_string());
                        included.push(item.to_string());
                    }
                }
            }
        }
        out.push((f, text));
    }
    // npm's scripts and lint-staged's commands.
    for f in npm {
        let Some(text) = read_lossy(&root.join(&f)) else { continue };
        let mut commands = String::new();
        for key in ["\"scripts\"", "\"lint-staged\""] {
            if let Some(i) = text.find(key) {
                if let Some(j) = text[i..].find('{') {
                    commands.push_str(balanced(&text[i + j..], b'{', b'}'));
                    commands.push('\n');
                }
            }
        }
        if !commands.is_empty() {
            out.push((f, commands));
        }
    }
    out
}

/// Whether `text` has `word` as a whole word (`Detekt`, not `DetektCreateBaselineTask`).
fn has_word(text: &str, word: &str) -> bool {
    let b = text.as_bytes();
    text.match_indices(word).any(|(i, _)| {
        let w = |c: Option<&u8>| c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
        !w(i.checked_sub(1).map(|j| &b[j])) && !w(b.get(i + word.len()))
    })
}

/// Shell (and YAML `run:`) text with the bodies of the here-documents `cat` prints blanked
/// (`cat <<EOF` … `EOF`): help text, not commands.
fn mask_heredocs(text: &str) -> String {
    let mut out = Vec::new();
    let mut end: Option<String> = None;
    for line in text.lines() {
        if let Some(word) = &end {
            if line.trim() == word {
                end = None;
            }
            out.push(String::new());
            continue;
        }
        if let Some(i) = line.find("<<") {
            if line[..i].split_whitespace().any(|w| w == "cat") {
                let word: String = line[i + 2..].trim_start_matches('-').trim_start().trim_start_matches(['\'', '"']).chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                if !word.is_empty() {
                    end = Some(word);
                }
            }
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

impl Build {
    /// `keys`: what gives a Detekt task its classpath (`classpath`, `libraries`).
    fn read(texts: &[(String, String)], keys: &[&str]) -> Build {
        let mut build = Build { tasks: Vec::new(), variants: Vec::new(), targets: vec!["jvm".to_string(), "android".to_string()], other_targets: Vec::new() };
        for (f, text) in texts {
            build.tasks.extend(detekt_tasks_declared(text, f, keys));
            build.variants.extend(declared_variants(text));
            let (jvm, other) = declared_targets(text);
            build.targets.extend(jvm);
            build.other_targets.extend(other);
        }
        // An aggregate the build registers (`tasks.register("detektFull") { … }`), not a Detekt
        // task itself: typed if its file names a typed detekt task, as Element X's `detektFull`
        // does through a helper (`dependOnDetektTasks("detektDebug", "detektDebugUnitTest")`).
        let mut aggregates = Vec::new();
        for (f, text) in texts {
            for name in aggregates_registered(text) {
                if build.tasks.iter().chain(&aggregates).any(|t| t.name == name) {
                    continue;
                }
                if aggregate_dependencies(text, &name).iter().any(|n| *n != name && build.is_typed(n)) {
                    aggregates.push(Task { name, defined: true, typed: true, file: f.clone() });
                }
            }
        }
        build.tasks.extend(aggregates);
        build
    }

    /// Whether the detekt task `name` (`detektMain`) runs with type resolution.
    fn is_typed(&self, name: &str) -> bool {
        // `"detekt${variant.name.capitalize()}"`: a variant's.
        if name == "detekt$" {
            return true;
        }
        // One the build registers: typed if it, or a block that configures it, gives it a classpath.
        if self.tasks.iter().any(|t| t.typed && t.name == name) {
            return true;
        }
        if self.tasks.iter().any(|t| t.defined && t.name == name) {
            return false;
        }
        let Some(rest) = name.strip_prefix("detekt") else { return false };
        if rest.is_empty() || DETEKT_OTHER.iter().any(|p| rest.starts_with(p)) || rest.ends_with("SourceSet") {
            return false;
        }
        let target_of = |t: &str| rest.strip_prefix(t).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit()));
        if NON_JVM_TARGETS.iter().any(|t| target_of(t)) || self.other_targets.iter().any(|t| target_of(&capitalized(t))) {
            return false;
        }
        let words = camel_words(rest);
        words.iter().any(|w| ["Main", "Test", "Debug", "Release", "Fixtures"].contains(w))
            || self.variants.iter().any(|v| rest.contains(&capitalized(v)))
            // detekt 2.0's KMP compilations: `detekt<Compilation><Target>` (`detektDevDesktop`).
            || (words.len() > 1 && self.targets.iter().any(|t| rest.ends_with(&capitalized(t))))
    }
}

fn camel_words(s: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start = 0;
    for (i, c) in s.char_indices().skip(1) {
        if c.is_ascii_uppercase() {
            words.push(&s[start..i]);
            start = i;
        }
    }
    words.push(&s[start..]);
    words
}

fn capitalized(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
}

/// Whether a script turns plain `detekt` off (`tasks.named("detekt") { enabled = false }`,
/// `tasks.named<Detekt>("detekt").configure { isEnabled = false }`, `tasks.detekt { … }`,
/// `getByName("detekt")`), not under a condition: then only the build's other Detekt tasks run,
/// a compilation's or a variant's (`detektMain`, `detektDebug`).
pub(super) fn disables_plain_detekt(text: &str) -> bool {
    let code = mask_in_place(text);
    // A statement of the task's own block, not of one nested in it (`reports { html { enabled = false } }`).
    let off = |block: &str| {
        let masked = mask_in_place(block);
        let mut depth = 0i32;
        masked.lines().zip(block.lines()).any(|(c, l)| {
            let t = l.trim().trim_start_matches('{').trim();
            let top = depth == 1 || (depth == 0 && c.trim_start().starts_with('{'));
            for ch in c.chars() {
                match ch {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
            }
            top && (t.starts_with("enabled = false") || t.starts_with("isEnabled = false") || t.starts_with("enabled.set(false)") || t.starts_with("onlyIf { false }"))
        })
    };
    for needle in ["named(\"detekt\")", "named<Detekt>(\"detekt\")", "named('detekt')", "getByName(\"detekt\")", "getByName('detekt')", "tasks.detekt"] {
        for (at, _) in text.match_indices(needle) {
            let end = at + needle.len();
            if text.as_bytes().get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                continue;
            }
            // Code, not a comment or a string (the mask keeps quotes, not what is between them).
            let head = needle.split(['"', '\'']).next().unwrap_or(needle);
            if !code[at..].starts_with(head) {
                continue;
            }
            if block_heads(&code, at).iter().any(|h| conditional(h)) {
                continue;
            }
            let rest = &text[end..];
            let rest = rest.trim_start().strip_prefix(".configure").unwrap_or(rest);
            if off(block_after(rest)) {
                return true;
            }
        }
    }
    false
}

/// The blocks of a script that configure every Detekt task (`withType<Detekt>().configureEach {`,
/// `withType(Detekt::class.java) {`, `withType<Detekt> {`).
pub(super) fn with_type_detekt_blocks(text: &str) -> Vec<&str> {
    let code = mask_in_place(text);
    let mut out = Vec::new();
    for (at, _) in code.match_indices("withType") {
        let rest = &text[at + "withType".len()..];
        let line = rest.split('\n').next().unwrap_or("");
        let Some(d) = line.find("Detekt") else { continue };
        let after = &rest[d + "Detekt".len()..];
        if after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') || !rest[..d].chars().all(|c| matches!(c, '<' | '(' | ' ')) {
            continue;
        }
        let block = block_after(after);
        if !block.is_empty() {
            out.push(block);
        }
    }
    out
}

/// Whether a text runs or wires a test source set's detekt task (`detektTest`,
/// `detektDebugUnitTest`, `detektAndroidTest`, `detektTestFixtures`).
pub(super) fn names_detekt_test_task(text: &str) -> bool {
    text.lines().any(|l| detekt_tasks_in(l).iter().any(|(_, name)| name.contains("Test")))
}

/// [`names_detekt_test_task`] in the repository's CI configuration.
pub(super) fn ci_names_detekt_test_task(root: &Path, files: &[String]) -> bool {
    ci_files(root, files).iter().any(|(_, t)| names_detekt_test_task(t))
}

/// The detekt tasks a line runs (`detektMain`, `:core:detektMain`, `tasks.detektMain`): each as
/// written (with its project path) and its name (`detekt$` for one a template names,
/// `"detekt${variant.name…}"`). Not a file or a package (`detekt.yml`, `detekt-cli`,
/// `io.gitlab.arturbosch.detekt`), nor one excluded (`-x detektMain`).
fn detekt_tasks_in(line: &str) -> Vec<(String, String)> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = line[from..].find("detekt") {
        let start = from + i;
        let after = start + "detekt".len();
        from = after;
        if start > 0 {
            let p = b[start - 1];
            if p.is_ascii_alphanumeric() || b"_-/\\".contains(&p) || (p == b'.' && !line[..start].ends_with("tasks.")) {
                continue;
            }
        }
        let end = after + b[after..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
        let next = b.get(end).copied();
        let path = start - b[..start].iter().rev().take_while(|c| c.is_ascii_alphanumeric() || b":-_".contains(c)).count();
        let path = if b[path..start].starts_with(b":") { path } else { start };
        // A file (`detekt.yml`, `detekt-cli`, `detekt/`), unless a task path (`:detektMain/`, as
        // in `sed 's/$/:detektMain/'`).
        if (matches!(next, Some(b'.' | b'-')) || (next == Some(b'/') && path == start)) && !line[..start].ends_with("tasks.") {
            continue;
        }
        let template = next == Some(b'$') || (end == after && matches!(next, Some(b'"' | b'\'')) && line[end + 1..].trim_start().starts_with('+'));
        let before = line[..path].trim_end().trim_end_matches(['"', '\'']);
        if before.ends_with(" -x") || before.ends_with("--exclude-task") || before.ends_with("-x=") || before == "-x" {
            continue;
        }
        let name = if template { "detekt$".to_string() } else { line[start..end].to_string() };
        out.push((line[path..end].to_string(), name));
    }
    out
}

/// A YAML line that labels rather than runs: `name:`, `description:` and the like.
fn is_yaml_label(line: &str) -> bool {
    let key = line.trim_start().trim_start_matches("- ").trim_start();
    ["name:", "description:", "title:", "summary:", "displayName:", "label:", "desc:", "id:", "if:"].iter().any(|k| key.starts_with(k))
}

/// A line with what `echo` and `printf` print blanked, to the end of their command (`;`, `&&`,
/// `||`, `|` outside quotes): not what they write to a file or a variable (`>> $GITHUB_OUTPUT`,
/// `$(echo …)`), which may be run later.
fn mask_echo(line: &str) -> String {
    let b = line.as_bytes();
    let mut out = b.to_vec();
    let mut i = 0;
    while i < b.len() {
        let word = ["echo", "printf"].into_iter().find(|w| b[i..].starts_with(w.as_bytes()));
        let boundary = |c: Option<&u8>| !c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'$');
        let Some(word) = word.filter(|w| boundary(i.checked_sub(1).map(|j| &b[j])) && boundary(b.get(i + w.len()))) else {
            i += 1;
            continue;
        };
        let start = i + word.len();
        let (mut single, mut double, mut redirect) = (false, false, false);
        let mut j = start;
        while j < b.len() {
            match b[j] {
                b'\'' if !double => single = !single,
                b'"' if !single => double = !double,
                b';' | b'|' if !single && !double => break,
                b'&' if !single && !double && b.get(j + 1) == Some(&b'&') => break,
                b'>' if !single && !double => redirect = true,
                _ => {}
            }
            j += 1;
        }
        let captured = line[..i].trim_end().ends_with("$(") || line[..i].ends_with('`');
        if !redirect && !captured {
            out[start..j].fill(b' ');
        }
        i = j.max(i + 1);
    }
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// The arguments of the build's `dependsOn(…)` and `finalizedBy(…)` (and of Groovy's
/// `dependsOn …`, to the end of the line).
fn dependency_spans(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for key in ["dependsOn", "finalizedBy"] {
        for (i, _) in text.match_indices(key) {
            if i > 0 && (text.as_bytes()[i - 1].is_ascii_alphanumeric() || text.as_bytes()[i - 1] == b'_') {
                continue;
            }
            let rest = &text[i + key.len()..];
            let open = rest.len() - rest.trim_start_matches([' ', '\t']).len();
            if rest[open..].starts_with('(') {
                out.push(balanced(&rest[open..], b'(', b')'));
            } else if open > 0 {
                out.push(rest.lines().next().unwrap_or(""));
            }
        }
    }
    out
}

/// `text` from its opening bracket to the one that closes it (or to the end, at most
/// `SPAN_LIMIT` bytes).
fn balanced(text: &str, open: u8, close: u8) -> &str {
    let mut depth = 0usize;
    for (i, c) in text.bytes().enumerate().take(SPAN_LIMIT) {
        if c == open {
            depth += 1;
        } else if c == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return &text[..=i];
            }
        }
    }
    let mut end = text.len().min(SPAN_LIMIT);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// The block that follows `text`'s start in the same statement (`{ … }` on its line, or opening
/// the next), or `""`: not the next statement's.
fn block_after(text: &str) -> &str {
    let Some(j) = text.find('{') else { return "" };
    let between = &text[..j];
    let same_statement = match between.find('\n') {
        None => true,
        Some(n) => between[n..].trim().is_empty(),
    };
    if same_statement && !between.contains(['}', ';']) {
        balanced(&text[j..], b'{', b'}')
    } else {
        ""
    }
}

/// Whether a Detekt task's block gives it a classpath (1.x's `classpath`, 2.0's `libraries`), as
/// code: not in a string (`exclude("**/libraries/**")`).
fn sets_classpath(block: &str, keys: &[&str]) -> bool {
    let code = mask_strings(block);
    keys.iter().any(|key| {
        code.match_indices(key).any(|(i, _)| {
            let b = code.as_bytes();
            let before = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
            let next = code[i + key.len()..].trim_start_matches([' ', '\t']).bytes().next();
            before && matches!(next, Some(b'.' | b'=' | b'(' | b'+'))
        })
    })
}

/// The Detekt tasks a build text registers or configures.
fn detekt_tasks_declared(text: &str, file: &str, keys: &[&str]) -> Vec<Task> {
    let mut out = Vec::new();
    // The statement's text before `at`, from its first line (`register("detektAll",\n    Detekt::class.java)`),
    // and to the end of `at`'s line.
    let line_of = |at: usize| {
        let mut start = text[..at].rfind('\n').map_or(0, |j| j + 1);
        while start > 0 && text[..start - 1].trim_end_matches([' ', '\t', '\r']).ends_with(['(', ',']) {
            start = text[..start - 1].rfind('\n').map_or(0, |j| j + 1);
        }
        let end = text[at..].find('\n').map_or(text.len(), |j| at + j);
        (&text[start..at], &text[start..end])
    };
    // By its type: `register<Detekt>("x")`, `val x by tasks.registering(Detekt::class)`,
    // `task x(type: Detekt)`, `named<Detekt>("detektMain")`, `withType<Detekt>`.
    for (at, _) in text.match_indices("Detekt") {
        let b = text.as_bytes();
        let end = at + "Detekt".len();
        if (at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_')) || b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
            continue;
        }
        let (before, line) = line_of(at);
        let typed = sets_classpath(block_after(&text[end..]), keys);
        let (name, defined) = if before.contains("withType") {
            (String::new(), false)
        } else if before.contains("registering") || before.contains("creating") {
            let Some(v) = before.trim_start().strip_prefix("val ") else { continue };
            (v.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or("").to_string(), true)
        } else if before.contains("register") || before.contains("create") {
            match super::quoted(line).first() {
                Some(n) => (n.to_string(), true),
                None => continue,
            }
        } else if before.contains("named") || before.contains("getByName") {
            match super::quoted(line).first() {
                Some(n) => (n.to_string(), false),
                None => continue,
            }
        } else if let Some(t) = before.trim_start().strip_prefix("task ") {
            (t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or("").to_string(), true)
        } else {
            continue;
        };
        // One configured without a classpath keeps the one the plugin gives it.
        if defined || typed {
            out.push(Task { name, defined, typed, file: file.to_string() });
        }
    }
    // By name: `tasks.named("detekt") { … }`, `tasks.detekt { … }`, `getByName('detektMain')`.
    for key in ["named(", "getByName(", "tasks."] {
        for (at, _) in text.match_indices(key) {
            let rest = &text[at + key.len()..];
            let name: String = if key == "tasks." {
                rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect()
            } else {
                match rest.trim_start().strip_prefix(['"', '\'']) {
                    Some(r) => r.chars().take_while(|c| c.is_ascii_alphanumeric()).collect(),
                    None => continue,
                }
            };
            if !name.starts_with("detekt") || name.len() > 6 && !name[6..].starts_with(|c: char| c.is_ascii_uppercase()) {
                continue;
            }
            if sets_classpath(block_after(rest), keys) {
                out.push(Task { name, defined: false, typed: true, file: file.to_string() });
            }
        }
    }
    out
}

/// Which modules a script's exclude holds in: the script's own (`Own`), or, in a
/// `subprojects { }` block, the modules under it (`Sub`), or in `allprojects { }` both (`All`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Scope {
    Own,
    Sub,
    All,
}

/// An exclude a script gives every Detekt task, or ktlint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Exclude {
    /// The pattern, as written: relative to a source directory.
    pub pattern: String,
    pub scope: Scope,
    /// Not under a condition (`if (…)`, `when`, `pluginManager.withPlugin("com.android.library")`,
    /// `.matching { … }`), which may hold for some modules only.
    pub sure: bool,
    /// The function it is in (`fun Project.configureQuality() { … }`), other than a plugin
    /// class's `override fun apply`: it holds where that function is called.
    pub function: Option<String>,
}

/// Extract simple `val FOO = listOf("a", "b")` / `setOf(...)` / `arrayOf(...)` string-list
/// constants from a Kotlin/Gradle source (supporting multiline lists).
pub(super) fn string_list_consts(text: &str) -> std::collections::HashMap<String, Vec<String>> {
    let mut map = std::collections::HashMap::new();
    let code = mask_in_place(text);
    for (at, _) in code.match_indices("val ") {
        let b = text.as_bytes();
        if at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_') {
            continue;
        }
        let rest = text[at + 4..].trim_start();
        let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if name.is_empty() {
            continue;
        }
        let after = rest[name.len()..].trim_start();
        // Skip optional `: Type`
        let after = if let Some(r) = after.strip_prefix(':') {
            match r.find('=') {
                Some(i) => &r[i..],
                None => continue,
            }
        } else {
            after
        };
        let Some(rhs) = after.strip_prefix('=').filter(|r| !r.starts_with('=')) else { continue };
        let rhs = rhs.trim_start();
        let Some(open) = ["listOf(", "setOf(", "mutableListOf(", "mutableSetOf(", "arrayOf("]
            .iter()
            .find_map(|p| rhs.strip_prefix(p).map(|_| p.len() - 1))
        else {
            continue;
        };
        let args = balanced(&rhs[open..], b'(', b')');
        let items: Vec<String> = super::quoted(args).into_iter().filter(|s| !s.is_empty() && !s.contains('$')).map(str::to_string).collect();
        if !items.is_empty() {
            map.insert(name, items);
        }
    }
    map
}

/// Extract literal strings and string-list constant references from an argument list or RHS.
fn patterns_from_args(args: &str, consts: &std::collections::HashMap<String, Vec<String>>) -> Vec<String> {
    let mut out: Vec<String> = super::quoted(args).into_iter().map(str::to_string).collect();
    if !consts.is_empty() {
        let masked = mask_strings(args);
        for word in masked.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| !w.is_empty()) {
            if let Some(items) = consts.get(word) {
                for item in items {
                    if !out.contains(item) {
                        out.push(item.clone());
                    }
                }
            }
        }
    }
    out
}

/// The list whose items a call of `exclude` takes one by one, from the text `before` the word
/// `exclude` and that `after` it: `exclusions.forEach(this::exclude)` (or `::exclude`), or
/// `exclusions.forEach { exclude(it) }` (`forEach { e -> exclude(e) }`). `None` for any other call.
fn for_each_receiver<'t>(before: &'t str, after: &str) -> Option<&'t str> {
    let receiver = |head: &'t str| -> Option<&'t str> {
        let head = head.trim_end().strip_suffix(".forEach")?;
        let start = head.char_indices().rev().find(|&(_, c)| !(c.is_alphanumeric() || c == '_' || c == '.')).map_or(0, |(i, c)| i + c.len_utf8());
        let r = &head[start..];
        (!r.is_empty() && !r.starts_with('.')).then_some(r)
    };
    if let Some(head) = before.strip_suffix("::").map(|b| b.strip_suffix("this").unwrap_or(b)) {
        if !after.trim_start().starts_with(')') {
            return None;
        }
        return receiver(head.trim_end().strip_suffix('(')?);
    }
    if !after.starts_with('(') {
        return None;
    }
    let arg = balanced(after, b'(', b')');
    let arg = arg.trim_start_matches('(').trim_end_matches(')').trim();
    if arg.is_empty() || !arg.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    // The innermost `{` open before the call: a `forEach` lambda whose parameter is `arg`.
    let mut depth = 0i32;
    let open = before.char_indices().rev().find_map(|(i, c)| {
        match c {
            '}' => depth += 1,
            '{' if depth == 0 => return Some(i),
            '{' => depth -= 1,
            _ => {}
        }
        None
    })?;
    let body = before[open + 1..].trim_start();
    let param = match body.split_once("->") {
        Some((p, _)) if p.trim().chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !p.trim().is_empty() => p.trim(),
        _ => "it",
    };
    if arg != param {
        return None;
    }
    receiver(&before[..open])
}

/// What a script excludes from every Detekt task (`withType<Detekt>().configureEach {
/// exclude("org/x/**") }`, `withType(Detekt::class.java) { … }`) and from ktlint (the ktlint
/// plugin's `filter { exclude("…") }`, kotlinter's `withType<LintTask> { exclude("…") }`), each
/// with where it holds. Not an `exclude { element -> … }`, which is code, nor one for some tasks
/// only (`withType<Detekt>().named("detektTest") { … }`).
#[cfg(test)]
pub(super) fn convention_excludes(text: &str) -> (Vec<Exclude>, Vec<Exclude>) {
    convention_excludes_with_consts(text, &std::collections::HashMap::new())
}

pub(super) fn convention_excludes_with_consts(
    text: &str,
    extra_consts: &std::collections::HashMap<String, Vec<String>>,
) -> (Vec<Exclude>, Vec<Exclude>) {
    let code = mask_in_place(text);
    let mut consts = extra_consts.clone();
    consts.extend(string_list_consts(text));
    let excludes = |block: &str, into: &mut Vec<Exclude>| {
        let offset = block.as_ptr() as usize - text.as_ptr() as usize;
        let b = block.as_bytes();
        let record = |abs: usize, args: &str, into: &mut Vec<Exclude>| {
            let heads = block_heads(&code, abs);
            // `if (…) exclude(…)` without braces: the statement before it.
            let statement_start = code[..abs].rfind(['{', '}', ';', '\n']).map_or(0, |j| j + 1);
            // An early `return@configureEach` in the block before it is a condition too.
            let guarded = innermost_open(&code, abs).is_some_and(|open| code[open..abs].contains("return"));
            let sure = !heads.iter().any(|h| conditional(h)) && !conditional(&code[statement_start..abs]) && !guarded;
            let scope = if heads.iter().any(|h| has_word(h, "allprojects")) {
                Scope::All
            } else if heads.iter().any(|h| has_word(h, "subprojects")) {
                Scope::Sub
            } else {
                Scope::Own
            };
            let function = function_in(&heads);
            for p in patterns_from_args(args, &consts) {
                if p.is_empty() || p.contains(['$', '"', '\'', '[', ']']) || p.starts_with('/') || into.iter().any(|o| o.pattern == p && o.scope == scope && o.function == function) {
                    continue;
                }
                into.push(Exclude { pattern: p, scope, sure, function: function.clone() });
            }
        };
        for kw in ["exclude", "setExcludes", "excludes"] {
            for (at, _) in block.match_indices(kw) {
                if at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_') || b.get(at + kw.len()).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                    continue;
                }
                // Code, not a comment or a string.
                if !code[offset + at..].starts_with(kw) {
                    continue;
                }
                let rest = &block[at + kw.len()..];
                // A list handed to `exclude` one item at a time: `exclusions.forEach(this::exclude)`,
                // `exclusions.forEach { exclude(it) }`: the list.
                if kw == "exclude" {
                    if let Some(list) = for_each_receiver(&block[..at], rest) {
                        record(offset + at, list, into);
                        continue;
                    }
                }
                let args = match kw {
                    "exclude" => {
                        if rest.starts_with('(') {
                            balanced(rest, b'(', b')')
                        } else if rest.starts_with([' ', '\t']) {
                            // Groovy: `exclude '**/gen/**', 'b/**'`: its quoted strings, not those after them.
                            groovy_arguments(rest)
                        } else {
                            continue;
                        }
                    }
                    "setExcludes" => {
                        if rest.starts_with('(') {
                            balanced(rest, b'(', b')')
                        } else {
                            continue;
                        }
                    }
                    _ => {
                        // `excludes.add(...)`, `excludes.addAll(...)`, `excludes += ...`, `excludes = ...`
                        let r = rest.trim_start_matches([' ', '\t']);
                        if let Some(a) = r.strip_prefix(".addAll").or_else(|| r.strip_prefix(".add")).filter(|a| a.starts_with('(')) {
                            balanced(a, b'(', b')')
                        } else if let Some(a) = r.strip_prefix("+=").or_else(|| r.strip_prefix('=').filter(|x| !x.starts_with('='))) {
                            let a = a.trim_start_matches([' ', '\t']);
                            let mut depth = 0i32;
                            let mut end = a.len();
                            for (i, c) in a.char_indices() {
                                match c {
                                    '(' | '[' => depth += 1,
                                    ')' | ']' => depth -= 1,
                                    '\n' if depth <= 0 => {
                                        end = i;
                                        break;
                                    }
                                    _ => {}
                                }
                            }
                            &a[..end]
                        } else {
                            continue;
                        }
                    }
                };
                record(offset + at, args, into);
            }
        }
    };
    // `withType<T>`, `withType(T::class.java)`, `withType(T)`, then `{`, `.configureEach {` or
    // `.all {`, on its line or the next (`withType<Detekt>()\n    .configureEach {`).
    let for_every = |ty: &str| -> Vec<Exclude> {
        let mut out = Vec::new();
        for (at, _) in code.match_indices(ty) {
            let b = text.as_bytes();
            let end = at + ty.len();
            if (at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_')) || b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                continue;
            }
            let line_start = text[..at].rfind('\n').map_or(0, |j| j + 1);
            if !text[line_start..at].contains("withType") {
                continue;
            }
            let rest = &text[end..];
            let Some(brace) = rest.find('{') else { continue };
            let between: String = rest[..brace].replace("::class", "").replace(".java", "").chars().filter(|c| !matches!(c, '>' | '(' | ')') && !c.is_whitespace()).collect();
            if !(between.is_empty() || between == ".configureEach" || between == ".all") {
                continue;
            }
            excludes(balanced(&rest[brace..], b'{', b'}'), &mut out);
        }
        out
    };
    let detekt = for_every("Detekt");
    let mut ktlint = for_every("LintTask");
    // The ktlint plugin's extension: `configure<KtlintExtension> {`, `configure(KtlintExtension::class.java) {`,
    // Groovy's `configure(KtlintExtension) {`, or `ktlint {`.
    for key in ["KtlintExtension", "ktlint"] {
        for (at, _) in code.match_indices(key) {
            let b = text.as_bytes();
            let end = at + key.len();
            if (at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_' || b[at - 1] == b'.')) || b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                continue;
            }
            let rest = &text[end..];
            let Some(brace) = rest.find('{') else { continue };
            let between: String = rest[..brace].replace("::class", "").replace(".java", "").chars().filter(|c| !matches!(c, '>' | '(' | ')' | ' ' | '\t')).collect();
            if !between.is_empty() {
                continue;
            }
            let block = block_after(rest);
            if let Some(i) = block.find("filter") {
                let filter = block_after(&block[i + "filter".len()..]);
                if !filter.is_empty() {
                    excludes(filter, &mut ktlint);
                }
            }
        }
    }
    (detekt, ktlint)
}

/// The quoted strings that open `text`, separated by commas (Groovy's `exclude 'a/**', 'b/**'`).
fn groovy_arguments(text: &str) -> &str {
    let b = text.as_bytes();
    let mut i = 0;
    loop {
        while b.get(i).is_some_and(|c| matches!(c, b' ' | b'\t' | b',')) {
            i += 1;
        }
        let Some(&q) = b.get(i).filter(|c| matches!(c, b'"' | b'\'')) else { break };
        match text[i + 1..].find(q as char) {
            Some(close) if !text[i + 1..i + 1 + close].contains('\n') => i += close + 2,
            _ => break,
        }
    }
    &text[..i]
}

/// The heads of the blocks around `at` in `code` (`tasks.withType<Detekt>().configureEach`,
/// `if (x)`, `fun Project.configureQuality()`), outermost first: each the statement that opens
/// the block, from its first line (a call chain's lines that start with `.` are one statement).
fn block_heads(code: &str, at: usize) -> Vec<&str> {
    let mut open: Vec<usize> = Vec::new();
    for (i, c) in code.as_bytes()[..at].iter().enumerate() {
        match c {
            b'{' => open.push(i),
            b'}' => {
                open.pop();
            }
            _ => {}
        }
    }
    open.iter()
        .map(|&o| {
            let floor = code[..o].rfind(['{', '}', ';']).map_or(0, |j| j + 1);
            let mut start = code[floor..o].rfind('\n').map_or(floor, |j| floor + j + 1);
            // Back over the lines this one continues: `)`, `.configureEach`, or after `(`, `,`, `=`.
            while start > floor {
                let line = code[start..o].trim_start();
                let prev_end = start - 1;
                let prev_start = code[floor..prev_end].rfind('\n').map_or(floor, |j| floor + j + 1);
                let prev = code[prev_start..prev_end].trim_end();
                if line.starts_with(['.', ')', '?', ':']) || prev.ends_with(['(', ',', '.', '=', '&', '|']) || prev.ends_with("->") {
                    start = prev_start;
                } else {
                    break;
                }
            }
            code[start..o].trim()
        })
        .collect()
}

/// Where the innermost block around `at` in `code` opens (its `{`).
fn innermost_open(code: &str, at: usize) -> Option<usize> {
    let mut open: Vec<usize> = Vec::new();
    for (i, c) in code.as_bytes()[..at].iter().enumerate() {
        match c {
            b'{' => open.push(i),
            b'}' => {
                open.pop();
            }
            _ => {}
        }
    }
    open.pop()
}

/// The function `at` is in, other than a plugin class's `override fun apply`
/// (`fun Project.configureDetektAndroid() { … }`), as [`Exclude::function`] names it.
fn function_in(heads: &[&str]) -> Option<String> {
    heads.iter().rev().find(|h| has_word(h, "fun")).and_then(|h| {
        if has_word(h, "override") {
            return None;
        }
        let sig = &h[h.find("fun ")? + 4..];
        let sig = sig.split('(').next()?.trim();
        let sig = if sig.starts_with('<') { sig.split_once('>')?.1.trim() } else { sig };
        Some(sig.rsplit('.').next()?.to_string()).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
    })
}

/// Whether a convention plugin applies a tool once, for every module it is applied to: one place
/// names the tool (`needles`: its ids, `DetektPlugin`), at the top of a precompiled script or in
/// its one plugin class's `apply`, not in a function of its own (`fun Project.configureDetektJvm()`,
/// which some of its callers may call and others not).
pub(super) fn applies_once(text: &str, needles: &[&str]) -> bool {
    let code = mask_in_place(text);
    let mut sites = needles.iter().flat_map(|n| text.match_indices(n).map(|(i, _)| i)).filter(|&i| {
        let line_start = text[..i].rfind('\n').map_or(0, |j| j + 1);
        let before = text[line_start..i].trim_start();
        if before.starts_with("import ") {
            return false;
        }
        let trimmed = before.trim_end();
        if ["withPlugin(", "hasPlugin(", "findPlugin(", "withId(", "getPlugin("].iter().any(|w| trimmed.ends_with(w)) {
            return false;
        }
        before.contains("apply") || before.contains("id(") || before.contains("id ") || before.contains("alias(") || before.contains("alias ")
    });
    let (Some(site), None) = (sites.next(), sites.next()) else { return false };
    let classes = code.matches("Plugin<Project>").count();
    if classes > 1 {
        return false;
    }
    let heads = block_heads(&code, site);
    match function_in(&heads) {
        None => true,
        // A private/internal helper function called unconditionally from `override fun apply(...)`
        // inside the same plugin class still applies the tool once to every project.
        Some(fun_name) => classes == 1 && !heads.iter().any(|h| conditional(h)) && calls(&code, &fun_name),
    }
}

/// Whether a block's head (or a statement's start) makes what is in it hold for some modules
/// only: `if`, `when`, `else`, `?.let`, `.matching { … }`, `.named(…)`, or reacting to a plugin
/// other than the tools (`pluginManager.withPlugin("com.android.library")`, `plugins.withType<AppPlugin>`).
fn conditional(head: &str) -> bool {
    let words: Vec<&str> = head.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect();
    let tool = ["detekt", "ktlint", "kotlinter", "Detekt", "Ktlint"].iter().any(|t| head.contains(t));
    // Some of the projects: `configure(subprojects - project(":app"))`, `subprojects.filter { … }`.
    let some_projects = (head.contains("subprojects") || head.contains("allprojects"))
        && (head.contains('-') || head.contains('!') || words.iter().any(|w| matches!(*w, "filter" | "filterNot" | "minus" | "findAll" | "except" | "exclude")));
    some_projects
        || words.iter().any(|w| matches!(*w, "if" | "when" | "else" | "matching" | "named" | "takeIf" | "takeUnless" | "onlyIf"))
        || (head.contains("?.") && words.iter().any(|w| matches!(*w, "let" | "run" | "also" | "apply")))
        || (!tool && (head.contains("withPlugin") || head.contains("withId") || head.contains("plugins.withType") || head.contains("hasPlugin")))
}

/// The arguments of each call of `keys` in `text` (`setSource(files(projectDir))`), across lines,
/// with where each starts.
fn calls_of<'a>(text: &'a str, code: &str, keys: &[&str]) -> Vec<(usize, &'a str)> {
    let mut out = Vec::new();
    for key in keys {
        for (at, _) in code.match_indices(key) {
            let b = code.as_bytes();
            if at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_') {
                continue;
            }
            out.push((at, balanced(&text[at + key.len() - 1..], b'(', b')')));
        }
    }
    out
}

/// Whether a build text gives a Detekt task, or a source set, sources other than the source
/// sets' own directories (`setSource(files(projectDir))`, `kotlin.srcDir("src")`), where an
/// exclude is matched relative to another directory than `src/<set>/kotlin`. Not a generated
/// directory added to a source set (`srcDir("build/generated/ksp")`).
pub(super) fn custom_source(text: &str) -> bool {
    let code = mask_in_place(text);
    let script_blocks = detekt_build_script_tasks(text);
    let keys = ["setSource(", "source.setFrom(", "source.from(", "source = files(", "source(files(", "source = fileTree(", "source(fileTree(", "srcDir(", "srcDirs(", "setSrcDirs("];
    const NON_CODE_RECV: &[&str] = &["res.", "assets.", "jniLibs.", "aidl.", "shaders.", "renderscript.", "resources."];
    calls_of(text, &code, &keys).iter().any(|(at, args)| {
        let before = code[..*at].trim_end();
        if NON_CODE_RECV.iter().any(|r| before.ends_with(r)) {
            return false;
        }
        !script_blocks.iter().any(|t| *at >= t.start && *at < t.end)
            && !args.contains("src/")
            && !["build", "generated", "Generated"].iter().any(|g| args.contains(g))
    })
}

/// Whether a module script gives a task every source in the repository: one over the root
/// directory (`setSource(files(rootDir))`), or the root script's over its own directory
/// (`setSource(files(projectDir))`), not in `subprojects { }`.
pub(super) fn sources_whole_repository(text: &str, root_script: bool) -> bool {
    let code = mask_in_place(text);
    let script_blocks = detekt_build_script_tasks(text);
    let keys = ["setSource(", "source.setFrom(", "source.from(", "source = files(", "source(files(", "source = fileTree(", "source(fileTree("];
    calls_of(text, &code, &keys).iter().any(|(at, args)| {
        if script_blocks.iter().any(|t| *at >= t.start && *at < t.end) {
            return false;
        }
        let own = args.contains("projectDir") || args.contains("files(\".\")") || args.contains("file(\".\")") || args.contains("layout.projectDirectory");
        args.contains("rootDir") || args.contains("rootProject") || root_script && own && !block_heads(&code, *at).iter().any(|h| has_word(h, "subprojects"))
    })
}

/// A Gradle build-script Detekt task (such as `detektBuildScripts`) found in a build script or
/// convention plugin.
pub(super) struct ScriptDetektTask {
    pub name: String,
    pub block: String,
    pub disabled: bool,
    /// True when the task targets `build.gradle.kts` / `buildFile` specifically (not `*.gradle.kts`
    /// or `settings.gradle.kts`).
    pub build_gradle_only: bool,
    /// True when the task is registered only for subprojects (e.g. `subprojects { }` or
    /// `project != rootProject`).
    pub subprojects_only: bool,
    /// Registered (`register`, `create`) by the build, not an existing task it configures.
    pub registered: bool,
    pub start: usize,
    pub end: usize,
}

fn classify_build_script_task(code: &str, block_start: usize, block: &str) -> (bool, bool, bool) {
    let disabled = block.lines().any(|l| {
        let t = l.trim();
        t == "enabled = false" || t == "isEnabled = false" || t.contains("enabled.set(false)")
    });
    let qs = super::quoted(block);
    let includes_wildcard_kts = qs.iter().any(|q| *q == "*.gradle.kts" || *q == "**/*.gradle.kts" || *q == "*.kts" || *q == "**/*.kts");
    let mentions_build_gradle = block.contains("buildFile")
        || qs.iter().any(|q| *q == "build.gradle.kts" || q.ends_with("/build.gradle.kts"));
    let excludes_settings = block.contains("settings.gradle.kts") && block.contains("exclude");
    let build_gradle_only = (mentions_build_gradle && !includes_wildcard_kts) || excludes_settings;
    let heads = block_heads(code, block_start);
    let subprojects_only = heads.iter().any(|h| {
        has_word(h, "subprojects")
            || ((h.contains("!= ") || h.contains("!=")) && h.contains("rootProject"))
    });
    (disabled, build_gradle_only, subprojects_only)
}

/// Extract `detektBuildScripts` (or any registered `Detekt` task whose block includes
/// `*.gradle.kts` / `**/*.gradle.kts` / `build.gradle.kts`) from `text`.
pub(super) fn detekt_build_script_tasks(text: &str) -> Vec<ScriptDetektTask> {
    let mut out = Vec::new();
    let code = mask_in_place(text);
    for (at, _) in code.match_indices("Detekt") {
        let b = text.as_bytes();
        let end = at + "Detekt".len();
        if (at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_'))
            || b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        {
            continue;
        }
        let line_start = text[..at].rfind('\n').map_or(0, |j| j + 1);
        let prefix = &text[line_start..at];
        if !(prefix.contains("register") || prefix.contains("create") || prefix.contains("named")) {
            continue;
        }
        // Look around the registration call for the task name and configuration block.
        let tail = &text[line_start..];
        let Some(brace) = tail.find('{') else { continue };
        let header = &tail[..brace];
        let Some(name) = super::quoted(header).into_iter().next() else { continue };
        let block_start = line_start + brace;
        let block = balanced(&text[block_start..], b'{', b'}');
        let targets_kts = name == "detektBuildScripts"
            || name.to_ascii_lowercase().contains("buildscript")
            || super::quoted(block).iter().any(|q| q.ends_with(".gradle.kts") || *q == "*.kts")
            || block.contains("buildFile");
        if !targets_kts {
            continue;
        }
        let (disabled, build_gradle_only, subprojects_only) = classify_build_script_task(&code, block_start, block);
        if !out.iter().any(|t: &ScriptDetektTask| t.name == name) {
            out.push(ScriptDetektTask {
                name: name.to_string(),
                block: block.to_string(),
                disabled,
                build_gradle_only,
                subprojects_only,
                registered: prefix.contains("register") || prefix.contains("create"),
                start: block_start,
                end: block_start + block.len(),
            });
        }
    }
    // Also catch `tasks.register("detektBuildScripts", Detekt::class...)` where `"detektBuildScripts"` came before `Detekt` or `named("detektBuildScripts")` without type arg.
    for needle in ["\"detektBuildScripts\"", "'detektBuildScripts'"] {
        for (at, _) in text.match_indices(needle) {
            if out.iter().any(|t| t.name == "detektBuildScripts") {
                break;
            }
            let tail = &text[at..];
            let Some(brace) = tail.find('{') else { continue };
            if tail[..brace].contains('\n') && tail[..brace].matches('\n').count() > 3 {
                continue;
            }
            let block_start = at + brace;
            let block = balanced(&text[block_start..], b'{', b'}');
            let (disabled, build_gradle_only, subprojects_only) = classify_build_script_task(&code, block_start, block);
            let line_start = text[..at].rfind('\n').map_or(0, |j| j + 1);
            let prefix = &text[line_start..at];
            out.push(ScriptDetektTask {
                name: "detektBuildScripts".into(),
                block: block.to_string(),
                disabled,
                build_gradle_only,
                subprojects_only,
                registered: prefix.contains("register") || prefix.contains("create"),
                start: block_start,
                end: block_start + block.len(),
            });
        }
    }
    out
}

/// Extract `ignoredBuildTypes`, `ignoredFlavors`, and `ignoredVariants` from a build script or
/// convention plugin, returning `(sure, globs)` entries matching `src/engine.rs` source-set globs.
pub(super) fn detekt_ignored_variant_globs(
    text: &str,
    extra_consts: &std::collections::HashMap<String, Vec<String>>,
) -> Vec<(bool, Vec<String>)> {
    let mut out = Vec::new();
    let code = mask_in_place(text);
    let mut consts = extra_consts.clone();
    consts.extend(string_list_consts(text));
    // Android build-type/flavor ignores only apply to Android source sets (`src/release/**`,
    // `src/*Release/**`), so reacting to an Android plugin (`withPlugin("com.android...")` or
    // `plugins.withType<BasePlugin>`) does not make them partial for non-Android modules.
    let conditional_for_variant = |head: &str| -> bool {
        if !conditional(head) {
            return false;
        }
        let off = head.as_ptr() as usize - code.as_ptr() as usize;
        let orig = text.get(off..off + head.len()).unwrap_or(head);
        let android_plugin_guard = (orig.contains("withPlugin") || orig.contains("withId") || orig.contains("plugins.withType"))
            && (orig.contains("com.android.") || orig.contains("Android") || orig.contains("BasePlugin") || orig.contains("AppPlugin") || orig.contains("LibraryPlugin"));
        // Asking whether the module is an Android one, not reacting to its plugin:
        // `if (pluginManager.hasPlugin("com.android.application"))`, `if (isAndroidModule)`,
        // `extensions.findByType<CommonExtension<*, *, *, *, *, *>>()?.let { … }`,
        // `extensions.findByName("android")?.let { … }`. Not its negation, nor an `else`.
        let words: Vec<&str> = orig.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect();
        let asks = ["hasPlugin", "findPlugin", "findByType", "findByName"].iter().any(|k| orig.contains(k));
        let android = orig.contains("com.android.")
            || orig.contains("\"android\"")
            || ["BasePlugin", "AppPlugin", "LibraryPlugin", "CommonExtension", "BaseExtension", "ApplicationExtension", "LibraryExtension", "TestedExtension", "AndroidComponentsExtension"].iter().any(|k| words.contains(k));
        let named = words.iter().any(|w| w.starts_with("isAndroid") || w.starts_with("hasAndroid"));
        let android_question = ((asks && android) || named) && !orig.contains('!') && !words.contains(&"else");
        // `extensions.findByType<DetektExtension>()?.apply { … }`: where detekt is applied, which is
        // where its files are.
        let tool_question = orig.contains("?.") && orig.contains("DetektExtension") && !orig.contains('!') && !words.iter().any(|w| matches!(*w, "if" | "when" | "else" | "takeIf" | "takeUnless"));
        !(android_plugin_guard || android_question || tool_question)
    };
    for (key, kind) in [("ignoredBuildTypes", 0u8), ("ignoredFlavors", 1u8), ("ignoredVariants", 2u8)] {
        for (at, _) in code.match_indices(key) {
            let b = text.as_bytes();
            let end = at + key.len();
            if (at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_'))
                || b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
            {
                continue;
            }
            let rest = text[end..].trim_start_matches([' ', '\t']);
            let is_assign = rest.starts_with('=') && !rest.starts_with("==")
                || rest.starts_with(".set(")
                || rest.starts_with(".add(")
                || rest.starts_with(".addAll(")
                || rest.starts_with(".convention(")
                || rest.starts_with("+=");
            if !is_assign {
                continue;
            }
            // Grab statement through balanced parens/brackets until newline.
            let mut depth = 0i32;
            let mut stmt_end = rest.len();
            for (i, c) in rest.char_indices() {
                match c {
                    '(' | '[' => depth += 1,
                    ')' | ']' => depth -= 1,
                    '\n' if depth <= 0 => {
                        stmt_end = i;
                        break;
                    }
                    _ => {}
                }
            }
            let stmt = &rest[..stmt_end];
            let heads = block_heads(&code, at);
            let statement_start = code[..at].rfind(['{', '}', ';', '\n']).map_or(0, |j| j + 1);
            let guarded = innermost_open(&code, at).is_some_and(|open| code[open..at].contains("return"));
            let sure = !heads.iter().any(|h| conditional_for_variant(h)) && !conditional_for_variant(&code[statement_start..at]) && !guarded;
            let mut globs = Vec::new();
            for raw in patterns_from_args(stmt, &consts) {
                let name = raw.trim();
                if name.is_empty() || name.contains(['$', '/', '\\', '*']) {
                    continue;
                }
                let mut chars = name.chars();
                let Some(first) = chars.next() else { continue };
                let cap = format!("{}{}", first.to_ascii_uppercase(), chars.as_str());
                match kind {
                    0 => {
                        for g in [
                            format!("**/src/{name}/**"),
                            format!("**/src/*{cap}/**"),
                            format!("**/src/test{cap}/**"),
                            format!("**/src/androidTest{cap}/**"),
                        ] {
                            if !globs.contains(&g) {
                                globs.push(g);
                            }
                        }
                    }
                    1 => {
                        for g in [
                            format!("**/src/{name}/**"),
                            format!("**/src/{name}*/**"),
                            format!("**/src/*{cap}/**"),
                            format!("**/src/*{cap}*/**"),
                        ] {
                            if !globs.contains(&g) {
                                globs.push(g);
                            }
                        }
                    }
                    _ => {
                        for g in [
                            format!("**/src/{name}/**"),
                            format!("**/src/test{cap}/**"),
                            format!("**/src/androidTest{cap}/**"),
                        ] {
                            if !globs.contains(&g) {
                                globs.push(g);
                            }
                        }
                    }
                }
            }
            if !globs.is_empty() {
                out.push((sure, globs));
            }
        }
    }
    out
}

/// The globs greenlight matches for a Gradle exclude pattern, relative to a source directory:
/// `p/**` too when it can name a directory (Gradle does not walk into an excluded directory:
/// `org/x`, `gen/`). None for a pattern with braces, which Gradle (unlike greenlight) takes as
/// written, not as a choice (`**/{generated,build}/**` matches a directory named that).
pub(super) fn exclude_globs(p: &str) -> Vec<String> {
    let p = p.trim_start_matches("./");
    if p.is_empty() || p.contains(['{', '}']) {
        return Vec::new();
    }
    if let Some(dir) = p.strip_suffix('/') {
        return vec![format!("{dir}/**")];
    }
    let last = p.rsplit('/').next().unwrap_or(p);
    if p.ends_with("**") || last.contains('.') {
        vec![p.to_string()]
    } else {
        vec![p.to_string(), format!("{p}/**")]
    }
}

/// Whether `caller` calls the function `name` (`configureQuality()`, `project.configureQuality()`),
/// other than where it defines it. Not a name Gradle's own API has (`apply`, `configure`), which
/// a call there means.
pub(super) fn calls(caller: &str, name: &str) -> bool {
    if matches!(name, "apply" | "configure" | "execute" | "invoke" | "create" | "register" | "named" | "all" | "configureEach" | "dependsOn" | "exclude" | "include" | "filter") {
        return false;
    }
    caller.match_indices(name).any(|(i, _)| {
        let b = caller.as_bytes();
        let end = i + name.len();
        if (i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')) || b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
            return false;
        }
        if !caller[end..].trim_start_matches([' ', '\t']).starts_with('(') || caller[..i].trim_end().ends_with("fun") {
            return false;
        }
        // `project.configureQuality()`, `target.configureQuality()`: a receiver, not another
        // object's member (`pluginManager.apply(…)`).
        match caller[..i].strip_suffix('.') {
            None => true,
            Some(before) => {
                let receiver: String = before.chars().rev().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
                matches!(receiver.as_str(), "project" | "target" | "this" | "it" | "rootProject" | "subproject")
            }
        }
    })
}

/// Whether CI, a hook or a script runs ktlint's or detekt's command line (`ktlint "**/*.kt"`,
/// `java -jar detekt-cli.jar`, a pre-commit hook `id: ktlint`), which checks whatever directory
/// it is given: build logic too. A command, not a job's name (`ktlint:`) or `needs: [ktlint]`.
pub(super) fn ci_runs_cli(root: &Path, files: &[String]) -> bool {
    let is_tool = |w: &str| {
        let w = w.trim_matches(['"', '\'', '`']);
        let base = w.rsplit('/').next().unwrap_or(w);
        base == "ktlint" || base == "detekt" || base.starts_with("detekt-cli") || base.starts_with("ktlint-") && base.ends_with(".jar")
    };
    ci_files(root, files).iter().any(|(f, text)| {
        let pre_commit = f.ends_with(".pre-commit-config.yaml") || f.ends_with(".pre-commit-config.yml");
        let lines: Vec<&str> = text.lines().collect();
        lines.iter().enumerate().any(|(n, line)| {
            let item = line.trim_start().starts_with("- ");
            let t = line.trim_start().trim_start_matches("- ").trim_start();
            if pre_commit && ["id:", "entry:"].iter().any(|k| t.starts_with(k)) && t.split_once(':').is_some_and(|(_, v)| is_tool(v.trim()) || v.contains("ktlint") || v.contains("detekt") || v.contains("pretty-format-kotlin")) {
                return true;
            }
            // An action that runs one of them over the repository (`uses: ScaCap/action-ktlint@master`).
            if let Some(action) = t.strip_prefix("uses:") {
                let name = action.trim().split('@').next().unwrap_or("").rsplit('/').next().unwrap_or("");
                return name.contains("ktlint") || name.contains("detekt");
            }
            // A list's item of one word names a job (`stages:\n  - detekt`, `needs:\n  - ktlint`), unless
            // the list is of commands (`script:\n  - ktlint`).
            let indent = line.len() - line.trim_start().len();
            let parent = lines[..n].iter().rev().find(|l| !l.trim().is_empty() && l.len() - l.trim_start().len() < indent).map_or("", |l| l.trim());
            let commands = ["script:", "before_script:", "after_script:", "run:", "commands:", "command:", "entry:"].iter().any(|k| parent.trim_start_matches("- ").starts_with(k));
            if is_yaml_label(line) || item && !commands && !t.contains(char::is_whitespace) && !t.contains(':') {
                return false;
            }
            let t = ["run:", "script:", "command:", "entry:", "cmd:", "sh "].iter().find_map(|k| t.strip_prefix(k)).unwrap_or(t);
            t.split(|c| matches!(c, ';' | '|' | '&')).any(|segment| {
                let mut words = segment.split_whitespace().skip_while(|w| ["npx", "sudo", "exec", "time", "command", "$(", "("].contains(w) || w.contains('='));
                match words.next() {
                    Some("java") => segment.contains("-jar") && segment.split_whitespace().any(|w| is_tool(w.trim_end_matches(".jar")) || w.contains("detekt-cli") || w.contains("ktlint")),
                    Some(w) => is_tool(w) && !w.ends_with(':'),
                    None => false,
                }
            })
        })
    })
}

/// The version alias a catalog accessor names (`libs.versions.min.sdk.get()`,
/// `libs.findVersion("minSdk").get().requiredVersion`), lowercased without separators (`minsdk`).
fn catalog_version(expr: &str) -> Option<String> {
    let alias = if let Some((_, r)) = expr.split_once("findVersion(") {
        super::quoted(r).first()?.to_string()
    } else {
        let (_, r) = expr.split_once("versions.")?;
        let r = r.split(".get(").next()?;
        let r = r.split(".asProvider").next()?;
        let r = r.split(".map").next()?;
        r.split(".toInt").next()?.to_string()
    };
    let alias = alias.replace(['-', '_', '.'], "").to_ascii_lowercase();
    (!alias.is_empty() && alias.chars().all(|c| c.is_ascii_alphanumeric())).then_some(alias)
}

/// The constants a build logic source declares with a level (`const val MIN_SDK = 24`), for
/// [`logic_min_sdks`] to read the lines that name them by.
pub(super) fn level_constants(text: &str) -> Vec<(String, u32)> {
    let mut constants = Vec::new();
    for line in text.lines() {
        let t = line.trim().trim_start_matches("private ").trim_start_matches("internal ").trim_start_matches("public ");
        if let Some(rest) = t.strip_prefix("const val ").or_else(|| t.strip_prefix("val ")) {
            let (name, value) = rest.split_once('=').unwrap_or((rest, ""));
            let name = name.split(':').next().unwrap_or("").trim();
            if let Ok(v) = value.trim().parse::<u32>() {
                if !name.is_empty() && (1..=99).contains(&v) {
                    constants.push((name.to_string(), v));
                }
            }
        }
    }
    constants
}

/// The minSdk levels a build logic source sets, each line that sets it with the levels it can be,
/// or None when it cannot be read here (`minSdk = if (isWear) 26 else 21`, `minSdk =
/// libs.versions.minSdk.get().toInt()`): a number (`minSdk = 24`, `minSdkVersion(24)`,
/// `minSdk.set(24)`), a constant of `constants` (`minSdk = Config.MIN_SDK`), or a build option's
/// choice (`fun minSdk(isEnterpriseBuild: Boolean) = if (isEnterpriseBuild) MIN_SDK_ENTERPRISE else
/// MIN_SDK_FOSS`). A line calling such a function (`minSdk = Versions.minSdk(…)`) is that
/// function's, when the build logic defines one (`min_sdk_fun`).
pub(super) fn logic_min_sdks(text: &str, constants: &[(String, u32)], min_sdk_fun: bool) -> Vec<Option<Vec<u32>>> {
    let constant = |name: &str| -> Option<u32> {
        let values: Vec<u32> = constants.iter().filter(|(n, _)| n == name).map(|(_, v)| *v).collect();
        values.first().copied().filter(|v| values.iter().all(|x| x == v))
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        let Some(i) = t.find("minSdk") else { continue };
        if i > 0 && (t.as_bytes()[i - 1].is_ascii_alphanumeric() || t.as_bytes()[i - 1] == b'_') {
            continue;
        }
        // A declaration (`const val minSdk = 23`, a constant [`level_constants`] reads), not a setting.
        let declaration = t[..i].split_whitespace().any(|w| matches!(w, "val" | "var"));
        if declaration {
            continue;
        }
        let after = &t[i + "minSdk".len()..];
        let after = after.strip_prefix("Version").unwrap_or(after);
        let a = after.trim_start();
        let fun = t.starts_with("fun minSdk(") || t.contains(" fun minSdk(");
        // Setting it: `= 24`, `(24)`, `.set(24)`, `: Int = 24`, Groovy's `minSdkVersion 24`; not `minSdk == 24`.
        let expr = if fun {
            match a.split_once(") =") {
                Some((_, r)) => r,
                None => continue,
            }
        } else if let Some(r) = a.strip_prefix('=').filter(|r| !r.starts_with('=')) {
            r
        } else if let Some(r) = a.strip_prefix('(').or_else(|| a.strip_prefix(".set(")) {
            r
        } else if a.starts_with(':') {
            match a.split_once('=') {
                Some((_, r)) if !r.starts_with('=') => r,
                _ => continue,
            }
        } else if after.starts_with([' ', '\t']) && a.starts_with(|c: char| c.is_ascii_digit()) {
            a
        } else {
            continue;
        };
        let expr = expr.split([';', '}']).next().unwrap_or("").trim().trim_end_matches(')').trim();
        // Self-forwarding inside a helper function (`defaultConfig { minSdk = minSdk }`): the
        // helper's parameter default or caller gives the concrete value.
        if expr == "minSdk" || expr == "minSdkVersion" {
            continue;
        }
        let is_path = !expr.is_empty() && expr.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
        let group = if let Ok(v) = expr.parse::<u32>() {
            Some(vec![v]).filter(|_| (1..=99).contains(&v))
        } else if let Some(alias) = catalog_version(expr) {
            // `libs.versions.minSdk.get().toInt()`, `libs.findVersion("minSdk").get()…`: the catalog's.
            constant(&format!("versions:{alias}")).map(|v| vec![v])
        } else if is_path && !expr.starts_with(|c: char| c.is_ascii_digit()) {
            constant(expr.rsplit('.').next().unwrap_or(expr)).map(|v| vec![v])
        } else if fun {
            // A build option's choice: `fun minSdk(enterprise: Boolean) = if (enterprise) A else B`.
            let param = t.split_once("minSdk(").and_then(|(_, r)| r.split_once(':')).map(|(p, _)| p.trim()).unwrap_or("");
            let choice = !param.is_empty() && t.contains(": Boolean)") && (expr.starts_with(&format!("if ({param})")) || expr.starts_with(&format!("if (!{param})")));
            let mut levels: Option<Vec<u32>> = Some(Vec::new());
            for word in expr.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| !w.is_empty() && *w != param && *w != "if" && *w != "else") {
                let level = word.parse::<u32>().ok().or_else(|| constant(word));
                levels = levels.zip(level).map(|(mut l, v)| {
                    if !l.contains(&v) {
                        l.push(v);
                    }
                    l
                });
            }
            levels.filter(|l| choice && !l.is_empty())
        } else if expr.contains("minSdk(") && min_sdk_fun {
            // `Versions.minSdk(project.isEnterpriseBuild)`: the function's own line says.
            continue;
        } else {
            None
        };
        out.push(group.map(|mut g| {
            g.sort_unstable();
            g
        }));
    }
    out
}

/// The detekt tasks a script registers without a type (`tasks.register("detektFull")`,
/// `val detektAll by tasks.registering { … }`, Groovy's `task detektAll { … }`).
fn aggregates_registered(text: &str) -> Vec<String> {
    let is_detekt = |n: &str| n.len() > 6 && n.starts_with("detekt") && n[6..].starts_with(|c: char| c.is_ascii_uppercase());
    let ident = |s: &str| s.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>();
    // The call's arguments, across lines: `register("detektAll",\n    Detekt::class.java)`.
    let arguments = |open: usize| balanced(&text[open..], b'(', b')');
    let mut out = Vec::new();
    for key in ["register(", "create("] {
        for (at, _) in text.match_indices(key) {
            let b = text.as_bytes();
            if at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_') {
                continue;
            }
            let rest = text[at + key.len()..].trim_start();
            let Some(r) = rest.strip_prefix(['"', '\'']) else { continue };
            let name = ident(r);
            // `register("detektAll", Detekt::class)` is a Detekt task: read by its type.
            if is_detekt(&name) && r[name.len()..].starts_with(['"', '\'']) && !has_word(arguments(at + key.len() - 1), "Detekt") {
                out.push(name);
            }
        }
    }
    for line in text.lines() {
        let t = line.trim_start();
        if let Some(v) = t.strip_prefix("val ").filter(|v| v.contains(" by tasks.registering") && !has_word(v, "Detekt")) {
            out.push(ident(v));
        }
        if let Some(v) = t.strip_prefix("task ").filter(|v| !v.contains("type:")) {
            out.push(ident(v));
        }
    }
    out.retain(|n| is_detekt(n));
    out
}

/// The detekt tasks the aggregate `name` depends on: those in a `dependsOn(…)` (or
/// `finalizedBy`) of a block that configures it (`tasks.register("detektFull") { … }`,
/// `detektFull.configure { … }`), and those passed to a helper of the same script whose body has
/// it depend on what it is given (Element X's `dependOnDetektTasks("detektDebug", …)`, whose body
/// is `detektFull.configure { dependsOn(tasks.named { it in names }) }`). Not a name the script
/// writes elsewhere (`tasks.matching { it.name == "detektMain" }.configureEach { enabled = false }`).
fn aggregate_dependencies(text: &str, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut blocks = Vec::new();
    for (at, _) in text.match_indices(name) {
        let b = text.as_bytes();
        let end = at + name.len();
        if (at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_')) || b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
            continue;
        }
        let rest = text[end..].trim_start_matches(['"', '\'', ')']);
        let block = block_after(rest);
        if !block.is_empty() {
            blocks.push(block);
        }
    }
    // A span's detekt task names, and those of a value it names (`val typed = listOf("detektMain")`,
    // `dependsOn(typed)`).
    let names_in = |span: &str| -> Vec<String> {
        let mut names: Vec<String> = detekt_tasks_in(span).into_iter().map(|(_, n)| n).collect();
        for word in span.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| !w.is_empty() && w.starts_with(|c: char| c.is_ascii_lowercase())) {
            for key in [format!("val {word} ="), format!("val {word}:")] {
                if let Some(at) = text.find(&key) {
                    let value = &text[at + key.len()..];
                    let value = match value.find(['(', '\n']) {
                        Some(i) if value.as_bytes()[i] == b'(' => &value[..i + balanced(&value[i..], b'(', b')').len()],
                        Some(i) => &value[..i],
                        None => value,
                    };
                    names.extend(detekt_tasks_in(value).into_iter().map(|(_, n)| n));
                }
            }
        }
        names
    };
    for block in &blocks {
        for span in dependency_spans(block) {
            out.extend(names_in(span));
        }
    }
    // Helpers: `fun dependOnDetektTasks(vararg names: String) { detektFull.configure { dependsOn(…) } }`.
    for (at, _) in text.match_indices("fun ") {
        if at > 0 && (text.as_bytes()[at - 1].is_ascii_alphanumeric() || text.as_bytes()[at - 1] == b'_') {
            continue;
        }
        let sig = &text[at + 4..];
        let Some(open) = sig.find('(') else { continue };
        let helper = sig[..open].rsplit('.').next().unwrap_or("").trim();
        if helper.is_empty() || !helper.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let params_text = balanced(&sig[open..], b'(', b')');
        let body = block_after(&sig[open + params_text.len()..]);
        // The aggregate depends on what the helper is given: a parameter in its `dependsOn(…)`.
        let params: Vec<&str> = params_text.trim_matches(['(', ')']).split(',').filter_map(|p| p.split(':').next()).map(|p| p.trim().trim_start_matches("vararg ").trim()).filter(|p| !p.is_empty()).collect();
        if !(has_word(body, name) && dependency_spans(body).iter().any(|span| params.iter().any(|p| has_word(span, p)))) {
            continue;
        }
        for (call, _) in text.match_indices(helper) {
            let b = text.as_bytes();
            let end = call + helper.len();
            if (call > 0 && (b[call - 1].is_ascii_alphanumeric() || b[call - 1] == b'_')) || b.get(end) != Some(&b'(') || text[..call].trim_end().ends_with("fun") {
                continue;
            }
            out.extend(detekt_tasks_in(balanced(&text[end..], b'(', b')')).into_iter().map(|(_, n)| n));
        }
    }
    out
}

/// The Android build types and flavors a script declares (`create("staging")`,
/// `buildTypes.create("staging")`, Groovy's `staging { … }` in `buildTypes { … }`), whose
/// variants' detekt tasks run with type resolution.
fn declared_variants(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    // `val benchmark by sourceSets.creating`
    for key in ["sourceSets.creating", "sourceSets.registering"] {
        for (i, _) in text.match_indices(key) {
            let head = text[..i].trim_end().strip_suffix("by").map(str::trim_end).unwrap_or("");
            let ident = &head[head.len() - head.bytes().rev().take_while(|c| c.is_ascii_alphanumeric() || *c == b'_').count()..];
            if text[..i].trim_end().ends_with("by") && !ident.is_empty() {
                out.push(ident.to_string());
            }
        }
    }
    for key in ["buildTypes", "productFlavors", "sourceSets"] {
        for (i, _) in text.match_indices(key) {
            let rest = text[i + key.len()..].trim_start();
            if let Some(call) = rest.strip_prefix('.') {
                if ["create(", "register(", "maybeCreate(", "getByName("].iter().any(|c| call.starts_with(c)) {
                    if let Some(n) = super::quoted(call.lines().next().unwrap_or("")).first() {
                        out.push(n.to_string());
                    }
                }
                continue;
            }
            if !rest.starts_with('{') {
                continue;
            }
            let body = balanced(rest, b'{', b'}');
            let inner = body.strip_prefix('{').unwrap_or(body);
            let inner = inner.strip_suffix('}').unwrap_or(inner);
            for call in ["create(", "register(", "maybeCreate(", "getByName("] {
                for (j, _) in inner.match_indices(call) {
                    if let Some(n) = super::quoted(inner[j..].lines().next().unwrap_or("")).first() {
                        out.push(n.to_string());
                    }
                }
            }
            // Groovy: `staging {` at the block's own level.
            let mut depth = 0usize;
            for (j, c) in inner.bytes().enumerate() {
                match c {
                    b'{' => {
                        if depth == 0 {
                            let head = inner[..j].trim_end();
                            let ident = &head[head.len() - head.bytes().rev().take_while(|c| c.is_ascii_alphanumeric() || *c == b'_').count()..];
                            if ident.starts_with(|c: char| c.is_ascii_lowercase()) && !["all", "configureEach", "named", "matching", "getByName", "create", "register", "maybeCreate", "dependencies", "kotlin", "java", "resources", "getting", "creating", "languageSettings", "configure"].contains(&ident) {
                                out.push(ident.to_string());
                            }
                        }
                        depth += 1;
                    }
                    b'}' => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
    }
    out.retain(|v| !v.is_empty() && v.is_ascii());
    out
}

/// The Kotlin targets a script declares by name: the JVM and Android ones (`jvm("desktop")`),
/// whose compilations' detekt 2.0 tasks (`detektMainDesktop`, `detektDevDesktop`) run with type
/// resolution, and the others (`js("web")`), whose detekt 1.23 tasks (`detektWebMain`) do not.
fn declared_targets(text: &str) -> (Vec<String>, Vec<String>) {
    const OTHER: &[&str] = &["js", "wasm", "ios", "macos", "linux", "mingw", "tvos", "watchos", "androidNative"];
    let (mut jvm, mut other) = (Vec::new(), Vec::new());
    for (i, _) in text.match_indices('(') {
        let head = &text[..i];
        let ident = &head[head.len() - head.bytes().rev().take_while(|c| c.is_ascii_alphanumeric() || *c == b'_').count()..];
        let Some(r) = text[i + 1..].trim_start().strip_prefix(['"', '\'']) else { continue };
        let name: String = r.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if name.is_empty() {
            continue;
        }
        if ident == "jvm" || ident == "androidTarget" {
            jvm.push(name);
        } else if OTHER.iter().any(|o| ident.starts_with(o)) && !ident.contains("Main") && !ident.contains("Test") {
            other.push(name);
        }
    }
    (jvm, other)
}

/// Every file below `dir` (`rel` from the root), hidden directories included, but not build
/// output, dependencies or symbolic links.
fn walk_all(dir: &Path, rel: &str, depth: usize, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let Ok(name) = e.file_name().into_string() else { continue };
        let Ok(ty) = e.file_type() else { continue };
        let child = format!("{rel}/{name}");
        if ty.is_dir() {
            // `build-logic/src/main/kotlin/com/example/build` is a package.
            let skip = SKIP.contains(&name.as_str()) && (name != "build" || crate::skipped::Skipped::default().is_output(dir, &child));
            if depth < 32 && !skip {
                walk_all(&e.path(), &child, depth + 1, out);
            }
        } else if ty.is_file() {
            out.push(child);
        }
    }
}

/// A file's text, if it is not too big to be a script or configuration (bytes that are not UTF-8
/// replaced).
fn read_lossy(path: &Path) -> Option<String> {
    if std::fs::metadata(path).ok()?.len() > 1 << 20 {
        return None;
    }
    Some(String::from_utf8_lossy(&std::fs::read(path).ok()?).into_owned())
}

/// Kotlin or Groovy with its comments (`//`, `/* */`) blanked, not those in strings
/// (`"src/**/*.kt"`), lines kept.
fn strip_code_comments(text: &str) -> String {
    scan_code(text, false)
}

/// Kotlin or Groovy with the contents of its strings blanked (their quotes kept).
fn mask_strings(text: &str) -> String {
    scan_code(text, true)
}

fn scan_code(text: &str, mask: bool) -> String {
    scan(text, mask, false)
}

/// `text` with its comments and the contents of its strings blanked, byte for byte: an offset
/// in it is the same one in `text`.
fn mask_in_place(text: &str) -> String {
    scan(text, true, true)
}

fn scan(text: &str, mask: bool, keep_offsets: bool) -> String {
    let b = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                if keep_offsets {
                    out.push(b' ');
                }
                i += 1;
            }
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            let (start, pushed) = (i, out.len());
            i += 2;
            while i < b.len() && !(b[i] == b'*' && b.get(i + 1) == Some(&b'/')) {
                if b[i] == b'\n' {
                    out.push(b'\n');
                } else if keep_offsets {
                    out.push(b' ');
                }
                i += 1;
            }
            i = (i + 2).min(b.len());
            if keep_offsets {
                while out.len() - pushed < i - start {
                    out.push(b' ');
                }
            } else {
                out.push(b' ');
            }
        } else if c == b'"' || c == b'\'' {
            let triple = b[i..].starts_with(b"\"\"\"") || b[i..].starts_with(b"'''");
            let q = if triple { &b[i..i + 3] } else { &b[i..i + 1] };
            out.extend_from_slice(q);
            i += q.len();
            while i < b.len() && !b[i..].starts_with(q) && (triple || b[i] != b'\n') {
                if b[i] == b'\\' && !triple && i + 1 < b.len() && b[i + 1] != b'\n' {
                    out.extend_from_slice(if mask { b"  " } else { &b[i..i + 2] });
                    i += 2;
                    continue;
                }
                out.push(if mask && b[i] != b'\n' { b' ' } else { b[i] });
                i += 1;
            }
            if b[i..].starts_with(q) {
                out.extend_from_slice(q);
                i += q.len();
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// Whether a quote at `i` opens a string: at the start of a token, not an apostrophe (`detekt's`).
fn opens_quote(b: &[u8], i: usize) -> bool {
    i == 0 || b[i - 1].is_ascii_whitespace() || b"=:([{,$".contains(&b[i - 1])
}

/// A YAML, shell, make or Ruby file with its `#` comments blanked (one that starts a line or
/// follows a space, not inside quotes).
fn strip_hash_comments(text: &str) -> String {
    strip_line_comments_where(text, |b, i| b[i] == b'#' && (i == 0 || b[i - 1].is_ascii_whitespace()))
}

/// A Groovy (Jenkinsfile) or Kotlin file with its `//` comments blanked: not inside quotes, single
/// or double, nor a URL's (`https://`).
fn strip_slash_comments(text: &str) -> String {
    strip_line_comments_where(text, |b, i| b[i] == b'/' && b.get(i + 1) == Some(&b'/') && (i == 0 || b[i - 1].is_ascii_whitespace()))
}

fn strip_line_comments_where(text: &str, starts: impl Fn(&[u8], usize) -> bool) -> String {
    text.lines()
        .map(|l| {
            let (mut single, mut double) = (false, false);
            let b = l.as_bytes();
            for i in 0..b.len() {
                match b[i] {
                    b'\'' if !double && (single || opens_quote(b, i)) => single = !single,
                    b'"' if !single && (double || opens_quote(b, i)) => double = !double,
                    _ if !single && !double && starts(b, i) => return &l[..i],
                    _ => {}
                }
            }
            l
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(text: &str) -> Build {
        Build::read(&[("build.gradle.kts".to_string(), strip_code_comments(text))], &["classpath", "libraries"])
    }

    /// Build logic often has a package named `build`; the directory of that name beside the build
    /// script is output.
    #[test]
    fn build_logic_in_a_package_named_build_is_read() {
        let root = std::env::temp_dir().join(format!("greenlight-init-build-package-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for rel in ["build-logic/src/main/kotlin/com/example/build/Detekt.kt", "build-logic/build/generated/G.kt"] {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "class A\n").unwrap();
        }
        let texts = build_texts(&root, &[], &["build-logic".to_string()]);
        let files: Vec<&str> = texts.iter().map(|(f, _)| f.as_str()).collect();
        assert_eq!(files, ["build-logic/src/main/kotlin/com/example/build/Detekt.kt"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn typed_detekt_tasks_are_a_compilations_or_a_variants() {
        let b = build("android {\n  buildTypes {\n    create(\"staging\") { }\n  }\n  productFlavors { register(\"prod\") }\n}\nkotlin { jvm(\"desktop\") }\n");
        // detekt 1.x and 2.0's JVM and Android tasks, 1.23's KMP JVM targets, 2.0's KMP
        // compilations (compilation, then target), variants of declared build types and flavors.
        for name in [
            "detektMain", "detektTest", "detektDebug", "detektRelease", "detektDebugUnitTest", "detektTestFixtures", "detektJvmMain", "detektAndroidDebug", "detektMainJvm", "detektTestJvm", "detektMainAndroid",
            "detektHostTestAndroid", "detektStaging", "detektProdBenchmark", "detektDevDesktop", "detekt$",
        ] {
            assert!(b.is_typed(name), "{name}");
        }
        // Plain detekt, 2.0's source-set tasks, 1.23's non-JVM KMP targets, the plugin's other
        // tasks, and names that are not tasks of its.
        for name in [
            "detekt", "detektCommonMainSourceSet", "detektMetadataMain", "detektJsMain", "detektIosArm64Main", "detektWasmJsTest", "detektBaselineMain", "detektGenerateConfig", "detektReportMerge",
            "detektPlugins", "detektAll", "detektBenchmark", "detektCheck", "detektDesktop",
        ] {
            assert!(!b.is_typed(name), "{name}");
        }
    }

    #[test]
    fn the_builds_own_detekt_tasks_run_with_type_resolution_when_given_a_classpath() {
        let b = build("tasks.register<Detekt>(\"detektAll\") {\n    classpath.setFrom(files())\n}\ntasks.register<Detekt>(\"detektMainFast\") { source(files()) }\nval detektLibs by tasks.registering(Detekt::class) {\n    libraries.from(x)\n}\ntask detektGroovy(type: Detekt) {\n    classpath = files()\n}\n");
        assert!(b.is_typed("detektAll") && b.is_typed("detektLibs") && b.is_typed("detektGroovy"));
        assert!(!b.is_typed("detektMainFast"));
        // Configuring one of the plugin's leaves it as the plugin made it.
        let b = build("tasks.named<Detekt>(\"detektMain\") { exclude(\"**/generated/**\") }\ntasks.named<Detekt>(\"detekt\") { jvmTarget = \"17\" }\n");
        assert!(b.is_typed("detektMain") && !b.is_typed("detekt"));
        assert!(b.tasks.is_empty(), "{:?}", b.tasks);
        // Every Detekt task, or plain detekt, given a classpath, by type or by name.
        for text in [
            "tasks.withType(Detekt).configureEach {\n    it.classpath.from(x)\n}\n",
            "tasks.withType<io.gitlab.arturbosch.detekt.Detekt>().configureEach { libraries.setFrom(x) }\n",
            "tasks.detekt {\n    classpath.setFrom(sourceSets.main.get().compileClasspath)\n}\n",
            "tasks.named('detekt').configure {\n    classpath.setFrom(sourceSets.main.compileClasspath)\n}\n",
        ] {
            assert!(build(text).tasks.iter().any(|t| t.typed && (t.name.is_empty() || t.name == "detekt")), "{text}");
        }
        // Not a classpath: one in a string or a comment, or another task's.
        for text in [
            "tasks.withType<Detekt>().configureEach { exclude(\"**/libraries/**\") }\n",
            "tasks.withType<Detekt>().configureEach {\n    /* no classpath = slow */ jvmTarget = \"17\"\n}\n",
            "import io.gitlab.arturbosch.detekt.Detekt\ntasks.register<PreviewServerPrepare>(\"x\") { classpath.from(y) }\n",
        ] {
            assert!(!build(text).tasks.iter().any(|t| t.typed), "{text}");
        }
    }

    #[test]
    fn tasks_are_read_where_they_run() {
        let tasks = |line: &str| detekt_tasks_in(line).into_iter().map(|(w, n)| format!("{w}={n}")).collect::<Vec<_>>();
        assert_eq!(tasks("./gradlew detekt :core:detektMain --continue"), ["detekt=detekt", ":core:detektMain=detektMain"]);
        assert_eq!(tasks("check { dependsOn(tasks.detektMain) }"), ["detektMain=detektMain"]);
        assert_eq!(tasks("dependsOn(\"detekt${variant.name.capitalize()}\")"), ["detekt=detekt$"]);
        assert_eq!(tasks("dependsOn(\"detekt\" + variant.name.capitalize())"), ["detekt=detekt$"]);
        // Files, packages, identifiers and excluded tasks are not run.
        assert!(tasks("config/detekt.yml detekt-cli io.gitlab.arturbosch.detekt mydetektMain build/reports/detekt/").is_empty());
        assert_eq!(tasks("./gradlew build -x detektMain --exclude-task detektTest"), Vec::<String>::new());
        assert_eq!(mask_echo("./gradlew detekt || { echo \"run ./gradlew detektMain\"; exit 1; }"), format!("./gradlew detekt || {{ echo{}; exit 1; }}", " ".repeat(" \"run ./gradlew detektMain\"".len())));
        assert!(is_yaml_label("  - name: detektMain is too slow") && !is_yaml_label("    run: ./gradlew detektMain"));
        assert_eq!(dependency_spans("check { dependsOn(\"detektMain\", tasks.named(\"lint\")) }\ncheck.dependsOn 'detektTest'\nmustRunAfterdependsOn(x)\n"), ["(\"detektMain\", tasks.named(\"lint\"))", " 'detektTest'"]);
        assert_eq!(declared_variants("android {\n  buildTypes {\n    create(\"staging\") { }\n    getByName(\"release\") { }\n  }\n  productFlavors { register(\"prod\") }\n}"), ["staging", "release", "prod"]);
        assert_eq!(declared_variants("android {\n  buildTypes {\n    staging {\n      minifyEnabled true\n    }\n    all { }\n  }\n}"), ["staging"]);
        assert_eq!(declared_variants("android { buildTypes.create(\"qa\") { initWith(buildTypes.getByName(\"debug\")) } }"), ["qa", "debug"]);
        // Unclosed blocks, at the end of the file or of a multibyte character: no panic.
        for text in ["android {\n  buildTypes {", "android { buildTypes { release { x(\"{{\") } } }\nprintln(\"ü\"+ü", "buildTypes", "buildTypes {ü"] {
            let _ = declared_variants(text);
            let _ = detekt_tasks_declared(text, "f", &["classpath"]);
            let _ = dependency_spans(text);
        }
    }

    #[test]
    fn third_review_round() {
        // A bare reference to detekt, then another task's block: not detekt's.
        for text in ["check.dependsOn tasks.detekt\ntasks.register('runTool', JavaExec) {\n    classpath = sourceSets.main.runtimeClasspath\n}\n", "val d = tasks.named(\"detekt\")\ntasks.register<JavaExec>(\"run\") { classpath = x }\n"] {
            assert!(build(text).tasks.is_empty(), "{text}");
        }
        // But a block that opens the next line is the statement's.
        assert!(build("tasks.withType<Detekt>().configureEach\n{\n    libraries.from(x)\n}\n").tasks.iter().any(|t| t.typed));
        // detekt 2.0 ignores the deprecated classpath; 1.x has no libraries.
        let text = strip_code_comments("tasks.withType<Detekt>().configureEach { classpath.setFrom(x) }\n");
        assert!(!Build::read(&[("b".to_string(), text.clone())], &["libraries"]).tasks.iter().any(|t| t.typed));
        assert!(Build::read(&[("b".to_string(), text)], &["classpath"]).tasks.iter().any(|t| t.typed));
        // Registered without a classpath, given one by name.
        assert!(build("val detektAll by tasks.registering(Detekt::class) { setSource(files(\"src\")) }\ntasks.named<Detekt>(\"detektAll\") { classpath.setFrom(x) }\n").is_typed("detektAll"));
        // A JVM source set's task; a named non-JVM KMP target's (1.23).
        let b = build("sourceSets { create(\"benchmark\") }\nval jmh by sourceSets.creating\nkotlin { js(\"web\") { browser() } }\n");
        assert!(b.is_typed("detektBenchmark") && b.is_typed("detektJmh") && !b.is_typed("detektWebMain"));
        assert!(has_word("withType<Detekt>()", "Detekt") && !has_word("withType<DetektCreateBaselineTask>()", "Detekt"));
        // echo's text, to the end of its command outside quotes; not what it writes for later.
        assert_eq!(mask_echo("x || { echo \"failed; run detektMain\"; exit 1; }"), format!("x || {{ echo{}; exit 1; }}", " ".repeat(" \"failed; run detektMain\"".len())));
        let out = "echo \"tasks=$(ls | sed 's/$/:detektMain/')\" >> \"$GITHUB_OUTPUT\"";
        assert_eq!(mask_echo(out), out);
        assert_eq!(mask_heredocs("cat <<'MSG'\nrun ./gradlew detektMain\nMSG\n./gradlew detekt\nbash <<EOF\n./gradlew detektTest\nEOF"), "cat <<'MSG'\n\n\n./gradlew detekt\nbash <<EOF\n./gradlew detektTest\nEOF");
    }

    #[test]
    fn comments_are_not_read() {
        assert_eq!(strip_hash_comments("run: ./gradlew detekt # not detektMain\n# detektTest\nname: \"a # b\" x#y\n- name: Run detekt's checks # detektMain"), "run: ./gradlew detekt \n\nname: \"a # b\" x#y\n- name: Run detekt's checks ");
        assert_eq!(strip_slash_comments("sh 'curl https://x.org/a; ./gradlew detektMain' // detektTest\n// all"), "sh 'curl https://x.org/a; ./gradlew detektMain' \n");
        assert_eq!(strip_code_comments("a /* dependsOn(\"detektMain\")\n */ b // c\ninclude(\"src/**/*.kt\") // d"), "a \n  b \ninclude(\"src/**/*.kt\") ");
        assert_eq!(mask_strings("exclude(\"**/libraries/**\") + 'x' + \"\"\"a\nb\"\"\""), format!("exclude(\"{}\") + ' ' + \"\"\" \n \"\"\"", " ".repeat("**/libraries/**".len())));
    }

    #[test]
    fn a_convention_plugins_excludes_and_min_sdk() {
        let text = strip_code_comments(concat!(
            "tasks.withType<Detekt>().configureEach {\n    exclude(\"org/x/**\", \"**/Gen.kt\")\n    exclude { it.file.path.contains(\"build\") }\n    // exclude(\"commented/**\")\n}\n",
            "tasks.withType(Detekt::class.java) { exclude(\"c/**\") }\n",
            "tasks.withType(Detekt) {\n    exclude 'g/**'\n}\n",
            // One task, or under a condition: not every Detekt task's.
            "tasks.named<Detekt>(\"detektMain\") { exclude(\"only/main/**\") }\n",
            "tasks.withType<Detekt>().named(\"detektTest\") { exclude(\"fixtures/**\") }\n",
            "tasks.withType<Detekt>().configureEach { if (name.contains(\"Test\")) exclude(\"t/**\") }\n",
            "extensions.configure<KtlintExtension> {\n    filter { exclude(\"**/A.kt\") }\n}\n",
            "configure(KtlintExtension::class.java) { filter { exclude(\"k/**\") } }\n",
            "ktlint {\n    filter { exclude(\"b/**\") }\n}\n",
            "tasks.withType<LintTask>().configureEach { exclude(\"l/**\") }\n",
            "sourceSets { exclude(\"not/a/tool/**\") }\n",
        ));
        let (detekt, ktlint) = convention_excludes(&text);
        let sure = |e: &[Exclude]| e.iter().filter(|e| e.sure).map(|e| e.pattern.clone()).collect::<Vec<_>>();
        assert_eq!(sure(&detekt), ["org/x/**", "**/Gen.kt", "c/**", "g/**"]);
        assert_eq!(detekt.iter().filter(|e| !e.sure).map(|e| e.pattern.as_str()).collect::<Vec<_>>(), ["t/**"]);
        assert_eq!(sure(&ktlint), ["l/**", "**/A.kt", "k/**", "b/**"]);
        // Groovy's arguments, not what follows them; a chain across lines; an unrelated `if` in the block.
        let (detekt, _) = convention_excludes("tasks.withType(Detekt).configureEach { exclude '**/generated/**'; include '**/*.kt' }\ntasks.withType<Detekt>()\n    .configureEach {\n        jvmTarget = if (x) \"11\" else \"1.8\"\n        exclude(\"gen/**\")\n    }\n");
        assert_eq!(sure(&detekt), ["**/generated/**", "gen/**"]);
        // A condition around the block, in `subprojects { }`, in a function.
        let (detekt, _) = convention_excludes("if (project.path.startsWith(\":legacy\")) {\n    tasks.withType<Detekt>().configureEach { exclude(\"ui/**\") }\n}\npluginManager.withPlugin(\"com.android.library\") {\n    tasks.withType<Detekt>().configureEach { exclude(\"a/**\") }\n}\nsubprojects {\n    tasks.withType<Detekt>().configureEach { exclude(\"s/**\") }\n}\nfun Project.excludeLegacy() {\n    tasks.withType<Detekt>().configureEach { exclude(\"f/**\") }\n}\nclass P : Plugin<Project> {\n    override fun apply(target: Project) {\n        with(target) { tasks.withType<Detekt>().configureEach { exclude(\"o/**\") } }\n    }\n}\n");
        let found: Vec<(&str, bool, Scope, Option<&str>)> = detekt.iter().map(|e| (e.pattern.as_str(), e.sure, e.scope, e.function.as_deref())).collect();
        assert_eq!(found, [("ui/**", false, Scope::Own, None), ("a/**", false, Scope::Own, None), ("s/**", true, Scope::Sub, None), ("f/**", true, Scope::Own, Some("excludeLegacy")), ("o/**", true, Scope::Own, None)]);
        // A local list handed to `exclude` item by item.
        let (detekt, _) = convention_excludes("fun Project.q() {\n    val exclusions = listOf(\"**/gen/**\", \"**/di/**\")\n    val more = setOf(\"**/x/**\")\n    tasks.withType<Detekt>().configureEach {\n        exclusions.forEach(this::exclude)\n        more.forEach { p -> exclude(p) }\n    }\n}\nclass P : Plugin<Project> {\n    override fun apply(target: Project) {\n        val skip = listOf(\"**/s/**\")\n        target.tasks.withType(Detekt::class.java).configureEach { skip.forEach { exclude(it) } }\n        target.tasks.withType(Detekt::class.java).configureEach { skip.forEach { exclude(other) } }\n    }\n}\n");
        let found: Vec<(&str, bool, Option<&str>)> = detekt.iter().map(|e| (e.pattern.as_str(), e.sure, e.function.as_deref())).collect();
        assert_eq!(found, [("**/gen/**", true, Some("q")), ("**/di/**", true, Some("q")), ("**/x/**", true, Some("q")), ("**/s/**", true, None)]);
        assert_eq!(for_each_receiver("a.b.forEach(::", ")"), Some("a.b"));
        assert_eq!(for_each_receiver("x.forEach { e -> ", "(e)"), Some("x"));
        assert_eq!(for_each_receiver("x.forEach { e -> ", "(it)"), None);
        assert_eq!(for_each_receiver("x.map { ", "(it)"), None);
        // A non-ASCII character before the list: no panic, and a Unicode identifier read whole.
        assert_eq!(for_each_receiver("é listeÉtendue.forEach(::", ")"), Some("listeÉtendue"));
        // Plain detekt turned off: in code, by the task's own block.
        assert!(disables_plain_detekt("tasks.named(\"detekt\") { enabled = false }\n"));
        assert!(disables_plain_detekt("tasks.named<Detekt>(\"detekt\").configure {\n    isEnabled = false\n}\n"));
        assert!(!disables_plain_detekt("// tasks.named(\"detekt\") { enabled = false }\n"));
        assert!(!disables_plain_detekt("tasks.named(\"detekt\") {\n    reports {\n        html {\n            enabled = false\n        }\n    }\n}\n"));
        assert!(!disables_plain_detekt("if (ci) {\n    tasks.named(\"detekt\") { enabled = false }\n}\n"));
        assert_eq!(with_type_detekt_blocks("tasks.withType<Detekt>().configureEach {\n    buildUponDefaultConfig = true\n}\ntasks.withType<DetektCreateBaselineTask> { x() }\n"), ["{\n    buildUponDefaultConfig = true\n}"]);
        // Gradle's patterns: a directory's subtree; braces as written (no file has them).
        assert_eq!(exclude_globs("org/x"), ["org/x", "org/x/**"]);
        assert_eq!(exclude_globs("gen/"), ["gen/**"]);
        assert_eq!(exclude_globs("**/Gen.kt"), ["**/Gen.kt"]);
        assert_eq!(mask_in_place("a /* b\n c */ \"d\" // e\nf").len(), "a /* b\n c */ \"d\" // e\nf".len());
        assert_eq!(exclude_globs("**/*.kt"), ["**/*.kt"]);
        assert!(exclude_globs("**/{generated,build}/**").is_empty());
        // A function is called: not Gradle's `apply`, nor another object's member.
        assert!(calls("configureQuality()\n", "configureQuality"));
        assert!(calls("project.configureQuality()\n", "configureQuality"));
        assert!(!calls("pluginManager.apply(\"dev.detekt\")\n", "apply"));
        assert!(!calls("fun configureQuality() {}\n", "configureQuality"));
        // Sources from elsewhere than the source sets' directories.
        assert!(custom_source("tasks.withType<Detekt>().configureEach { setSource(files(projectDir)) }"));
        assert!(custom_source("sourceSets.main { kotlin.srcDir(\"src\") }"));
        assert!(!custom_source("sourceSets.main { kotlin.srcDir(\"build/generated/ksp/main/kotlin\") }\nsetSource(files(\"src/main/kotlin\"))"));
        assert!(sources_whole_repository("tasks.register<Detekt>(\"detektAll\") {\n    setSource(\n        files(projectDir)\n    )\n}\n", true));
        assert!(!sources_whole_repository("subprojects {\n    tasks.withType<Detekt>().configureEach { setSource(files(projectDir)) }\n}\n", true));
        assert!(!sources_whole_repository("tasks.withType<Detekt>().configureEach { setSource(files(projectDir)) }\n", false));
        // Each line that sets minSdk, with the levels it can be, or None where it cannot be read.
        let element_x = "object Versions {\n    private const val MIN_SDK_FOSS = 24\n    private const val MIN_SDK_ENTERPRISE = 33\n    const val MIN_SDK_FOR_CHANNELS = 26\n    fun minSdk(isEnterpriseBuild: Boolean) = if (isEnterpriseBuild) MIN_SDK_ENTERPRISE else MIN_SDK_FOSS\n}\n";
        let consts = level_constants(element_x);
        assert_eq!(logic_min_sdks(element_x, &consts, true), [Some(vec![24, 33])]);
        assert_eq!(logic_min_sdks("minSdk = Versions.minSdk(project.isEnterpriseBuild)\n", &consts, true), []);
        assert_eq!(logic_min_sdks("android { defaultConfig { minSdk = 23; minSdkPreview = \"x\" } }\nminSdkVersion(21)\nminSdk.set(26)\nconst val minSdk = 22\nif (Build.VERSION.SDK_INT >= MIN_SDK_FOR_CHANNELS) {}\ncheck(minSdk == 21)\n", &[], false), [Some(vec![23]), Some(vec![21]), Some(vec![26])]);
        // A declaration is a constant: `Config.minSdk` and `Config.wearMinSdk` are two levels.
        let config = level_constants("object Config {\n    const val minSdk = 23\n    const val wearMinSdk = 26\n}\n");
        assert_eq!(logic_min_sdks("minSdk = Config.minSdk\nminSdk = Config.wearMinSdk\n", &config, false), [Some(vec![23]), Some(vec![26])]);
        // A constant from another file; one that is not known; a condition on the module.
        let config = level_constants("object Config {\n    const val MIN_SDK = 21\n    const val TARGET_SDK = 35\n}\n");
        assert_eq!(logic_min_sdks("defaultConfig { minSdk = Config.MIN_SDK; targetSdk = Config.TARGET_SDK }\n", &config, false), [Some(vec![21])]);
        assert_eq!(logic_min_sdks("minSdk = Other.MIN\nminSdk = if (isWear) 26 else 21\nminSdk = libs.versions.minSdk.get().toInt()\n", &config, false), [None, None, None]);
        assert_eq!(logic_min_sdks("minSdk = libs.versions.min.sdk.get().toInt()\n", &[("versions:minsdk".to_string(), 23)], false), [Some(vec![23])]);
        // ktlint's or detekt's command line in CI, not a job named after it.
        let dir = std::env::temp_dir().join(format!("greenlight-ci-cli-{}", std::process::id()));
        let ci = |name: &str, text: &str| {
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join(".github/workflows")).unwrap();
            std::fs::write(dir.join(name), text).unwrap();
            ci_runs_cli(&dir, &[name.to_string()])
        };
        assert!(!ci(".github/workflows/q.yml", "jobs:\n  ktlint:\n    steps:\n      - name: ktlint report\n        run: ./gradlew ktlintCheck\n  all:\n    needs: [lint, ktlint, detekt]\n"));
        assert!(ci(".github/workflows/q.yml", "jobs:\n  k:\n    steps:\n      - run: curl -sSLO https://x/ktlint && chmod a+x ktlint && ./ktlint \"**/*.kt\"\n"));
        assert!(ci(".github/workflows/q.yml", "jobs:\n  k:\n    steps:\n      - run: java -jar detekt-cli-1.23.8-all.jar --input .\n"));
        assert!(ci(".pre-commit-config.yaml", "repos:\n  - repo: https://x\n    hooks:\n      - id: ktlint\n"));
        // A list's one-word item names a job; in a list of commands it is one.
        assert!(!ci(".gitlab-ci.yml", "stages:\n  - build\n  - detekt\n  - ktlint\n"));
        assert!(ci(".gitlab-ci.yml", "lint:\n  script:\n    - ktlint\n"));
        assert!(ci(".github/workflows/q.yml", "jobs:\n  k:\n    steps:\n      - uses: ScaCap/action-ktlint@master\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_aggregate_over_typed_tasks_is_typed() {
        // Element X: `detektFull` depends, through a helper, on each module's typed task.
        let element_x = "val detektFull = tasks.register(\"detektFull\") {\n    group = \"verification\"\n}\nfun dependOnDetektTasks(vararg names: String) {\n    detektFull.configure { dependsOn(tasks.named { it in names }) }\n}\npluginManager.withPlugin(\"com.android.library\") {\n    dependOnDetektTasks(\"detektDebug\", \"detektDebugUnitTest\")\n}\n";
        assert!(build(element_x).is_typed("detektFull"));
        assert!(build("val detektAll by tasks.registering {\n    dependsOn(\"detektMain\")\n}\n").is_typed("detektAll"));
        assert!(build("task detektAll {\n    dependsOn 'detektRelease'\n}\n").is_typed("detektAll"));
        assert!(build("tasks.register(\"detektAll\") { dependsOn(tasks.named(\"detektMain\")) }\n").is_typed("detektAll"));
        // Over untyped tasks, or naming a typed one only to configure it: not typed.
        assert!(!build("tasks.register(\"detektAll\") { dependsOn(\"detekt\", \"detektBaselineMain\") }\n").is_typed("detektAll"));
        assert!(!build("tasks.register(\"detektAll\") { dependsOn(\"detekt\") }\ntasks.named<Detekt>(\"detektMain\") { exclude(\"x\") }\n").is_typed("detektAll"));
        assert!(!build("tasks.register(\"detektAll\", Detekt::class) { source(\"detektMain\") }\n").is_typed("detektAll"));
        // A typed name elsewhere in the file: one it disables, or excludes from the build.
        assert!(!build("tasks.register(\"detektAll\") {\n    dependsOn(subprojects.map { \"${it.path}:detekt\" })\n}\nsubprojects {\n    tasks.matching { it.name == \"detektMain\" }.configureEach { enabled = false }\n}\n").is_typed("detektAll"));
        assert!(!build("tasks.register(\"detektAll\") { dependsOn(\"detekt\") }\ngradle.startParameter.excludedTaskNames += \"detektMain\"\n").is_typed("detektAll"));
        // A Detekt task registered across lines is read by its type, not as an aggregate.
        assert!(aggregates_registered("tasks.register(\"detektAll\",\n    Detekt::class.java) {\n    setSource(files(\"src\"))\n}\n").is_empty());
        // `detektAll.configure { dependsOn(…) }` configures the aggregate too.
        assert!(build("val detektAll = tasks.register(\"detektAll\")\ndetektAll.configure { dependsOn(\"detektDebug\") }\n").is_typed("detektAll"));
        // Through a value; not through a helper whose parameter never reaches `dependsOn`.
        assert!(build("val typedTasks = listOf(\"detektMain\", \"detektTest\")\ntasks.register(\"detektAll\") { dependsOn(typedTasks) }\n").is_typed("detektAll"));
        assert!(!build("val detektAll = tasks.register(\"detektAll\") { dependsOn(\"detekt\") }\nfun quiet(vararg names: String) {\n    detektAll.configure { dependsOn(\":lintKotlin\") }\n    tasks.matching { it.name in names }.configureEach { enabled = false }\n}\nquiet(\"detektMain\")\n").is_typed("detektAll"));
        // A Detekt task registered across lines, with a classpath.
        assert!(build("tasks.register(\"detektAll\",\n    Detekt::class.java) {\n    setSource(files(projectDir))\n    classpath.setFrom(configurations.getByName(\"detektClasspath\"))\n}\n").is_typed("detektAll"));
        assert_eq!(aggregates_registered("tasks.register(\"detektFull\")\ntasks.register<Detekt>(\"detektX\")\ntask detektY(type: Detekt) {}\nval detektZ by tasks.registering\nfoo.register(\"lint\")\n"), ["detektFull", "detektZ"]);
    }

    #[test]
    fn ignored_build_types_are_sure_under_a_question_only_android_modules_answer() {
        let consts = std::collections::HashMap::new();
        let sure = |text: &str| -> Vec<bool> { detekt_ignored_variant_globs(text, &consts).into_iter().map(|(s, _)| s).collect() };
        let set = "extensions.configure<DetektExtension> {\n        ignoredBuildTypes.set(listOf(\"release\", \"benchmark\"))\n    }\n";
        // Unconditional, reacting to an Android plugin, and asking whether the module is one.
        assert_eq!(sure(set), [true]);
        assert_eq!(sure(&format!("pluginManager.withPlugin(\"com.android.base\") {{\n    {set}}}\n")), [true]);
        assert_eq!(sure(&format!("if (pluginManager.hasPlugin(\"com.android.application\") || pluginManager.hasPlugin(\"com.android.library\")) {{\n    {set}}}\n")), [true]);
        assert_eq!(sure(&format!("if (isAndroidModule) {{\n    {set}}}\n")), [true]);
        assert_eq!(sure(&format!("extensions.findByType<CommonExtension<*, *, *, *, *, *>>()?.let {{\n    {set}}}\n")), [true]);
        assert_eq!(sure(&format!("extensions.findByName(\"android\")?.let {{\n    {set}}}\n")), [true]);
        assert_eq!(sure(&format!("extensions.findByType<DetektExtension>()?.apply {{\n    {set}}}\n")), [true]);
        // Some Android modules only, a negation, an `else`: not sure.
        assert_eq!(sure(&format!("if (name != \"app\") {{\n    {set}}}\n")), [false]);
        assert_eq!(sure(&format!("if (!pluginManager.hasPlugin(\"com.android.application\")) {{\n    {set}}}\n")), [false]);
        assert_eq!(sure(&format!("if (isAndroidModule) {{\n}} else {{\n    {set}}}\n")), [false]);
        assert_eq!(sure(&format!("when (rootProject.name) {{\n    \"a\" -> {{\n    {set}}}\n}}\n")), [false]);
        let globs = detekt_ignored_variant_globs(set, &consts);
        assert!(globs[0].1.contains(&"**/src/release/**".to_string()) && globs[0].1.contains(&"**/src/benchmark/**".to_string()), "{globs:?}");
    }
}
