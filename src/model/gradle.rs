//! `greenlight model`: run the project's Gradle wrapper with an init script and write the model.

use super::{key, Artifact, GeneratedField, Model, Module, Placeholder, MODEL_FILE};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const INIT_SCRIPT: &str = include_str!("classpath.init.gradle");
const TASK: &str = "greenlightModel";

/// The arguments every run needs (isolated-projects flags are omitted with `--isolated-projects`).
const GRADLE_COMMON_ARGS: &[&str] = &[
    // One module that fails does not keep the others out of the model.
    "--continue",
    // Each module's `greenlightModel` task only resolves its own classpaths, so they can run
    // side by side even when the build itself does not opt in (about 2x on the resolution
    // phase of a 270-module build). `-- --no-parallel` comes later and still wins.
    "--parallel",
    "--quiet",
    "--console=plain",
];

const GRADLE_NO_IP_ARGS: &[&str] = &[
    "-Dorg.gradle.unsafe.isolated-projects=false",
    "-Dorg.gradle.isolated-projects=false",
];

const USAGE: &str = "\
Usage: greenlight model [ROOT] [options] [-- GRADLE_ARGS…]

Runs ROOT's Gradle wrapper and writes ROOT/.greenlight/model: each module's compile classpaths,
android.jar, the JDK, lint/detekt configuration, library lint.jars, and source sets, for `check`.
Run it again when the build files change (`check` says when). No project code is compiled; Gradle
may download what the build's dependencies need. When Gradle cannot resolve something, what it could
is written and the exit status is 1; the summary names the incomplete modules and why.

  --build-type NAME         Only resolve Android configurations for this build type (e.g. debug; may repeat or comma-separate)
  --variant NAME            Only resolve Android configurations for this variant (e.g. freeDebug; may repeat or comma-separate)
  --no-manifests            Skip Android runtime classpaths, AAR manifests, and library lint.jars (faster for detekt-only runs)
  --no-tests                Skip test compile classpaths (unit tests, Android tests, test fixtures): faster, but
                            the rules that need types know less of the libraries only tests use
  --detekt-only             Alias for --no-manifests
  --print-key               Print ROOT's 32-hex staleness key (for CI cache keys) and exit 0 without running Gradle
  --if-stale                Exit 0 without running Gradle if ROOT/.greenlight/model is already fresh and complete
  --only-stale              Resolve again only the modules whose own build files changed since the model was made
                            (and the modules under them and depending on them), keeping the rest of the model.
                            When a file every module depends on changed, or there is no model, every module is
                            resolved. Pass the options the model was made with (--no-tests, --variant, ...)
  --lint-jars               List the library lint.jars recorded in ROOT/.greenlight/model, with which of
                            their issues greenlight ports, and the build's own lint checks (lintChecks /
                            lintPublish projects, libraries and files(...) jars); exit 0
  --bundle DIR              Then copy every library file the model names into DIR, under its placeholder
                            (DIR/GRADLE_USER_HOME/…, DIR/ANDROID_HOME/…, DIR/JAVA_HOME/…), for a CI cache:
                            `check --libraries DIR` reads them there, wherever the runner's caches are
  --print-init-script       Print a Gradle init script that piggybacks `greenlightModel` onto normal
                            compilation/assembly/lint builds (`./gradlew assembleDebug -I FILE`), then exit 0
  --ingest PATH             Assemble ROOT/.greenlight/model from TSV file(s) already emitted into PATH
                            (directory or single file) without invoking Gradle
  --merge                   With --ingest: merge the ingested modules into an existing ROOT/.greenlight/model
  --isolated-projects       Keep Gradle Isolated Projects enabled instead of disabling it for the run
  --no-configuration-cache  Pass --no-configuration-cache to Gradle (default: use the build's own setting, with automatic fallback)
  --gradlew PATH            Path to the Gradle wrapper (`gradlew` / `gradlew.bat`), else searched in ROOT and ancestors
  --java-home DIR           JAVA_HOME for Gradle, if the build wants another JDK than the environment's
  --quiet                   Print only warnings and errors
  -- GRADLE_ARGS            Passed to Gradle as they are (`-- --offline --stacktrace`)
";

struct Args {
    root: PathBuf,
    gradlew: Option<PathBuf>,
    java_home: Option<PathBuf>,
    build_types: Vec<String>,
    variants: Vec<String>,
    no_manifests: bool,
    no_tests: bool,
    print_key: bool,
    print_init_script: bool,
    ingest: Option<PathBuf>,
    merge: bool,
    isolated_projects: bool,
    if_stale: bool,
    only_stale: bool,
    lint_jars: bool,
    no_configuration_cache: bool,
    bundle: Option<PathBuf>,
    quiet: bool,
    gradle: Vec<String>,
}

fn push_csv(dst: &mut Vec<String>, val: &str) {
    for part in val.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if !dst.iter().any(|x| x.eq_ignore_ascii_case(part)) {
            dst.push(part.to_string());
        }
    }
}

/// The command line after `model`. Returns the exit code: 0 for a complete model, 1 for one
/// written with parts missing; an error when none was written.
pub fn command(args: &[String]) -> Result<i32, String> {
    let mut a = Args {
        root: PathBuf::from("."),
        gradlew: None,
        java_home: None,
        build_types: Vec::new(),
        variants: Vec::new(),
        no_manifests: false,
        no_tests: false,
        print_key: false,
        print_init_script: false,
        ingest: None,
        merge: false,
        isolated_projects: false,
        if_stale: false,
        only_stale: false,
        lint_jars: false,
        no_configuration_cache: false,
        bundle: None,
        quiet: false,
        gradle: Vec::new(),
    };
    let mut it = args.iter();
    let mut root_set = false;
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--" => a.gradle.extend(it.by_ref().cloned()),
            "--gradlew" => a.gradlew = Some(PathBuf::from(it.next().ok_or("--gradlew needs a value")?)),
            "--java-home" => a.java_home = Some(PathBuf::from(it.next().ok_or("--java-home needs a value")?)),
            "--build-type" => push_csv(&mut a.build_types, it.next().ok_or("--build-type needs a value")?),
            "--variant" => push_csv(&mut a.variants, it.next().ok_or("--variant needs a value")?),
            "--no-manifests" | "--detekt-only" => a.no_manifests = true,
            "--no-tests" => a.no_tests = true,
            "--print-key" => a.print_key = true,
            "--print-init-script" => a.print_init_script = true,
            "--ingest" => a.ingest = Some(PathBuf::from(it.next().ok_or("--ingest needs a path")?)),
            "--merge" => a.merge = true,
            "--isolated-projects" => a.isolated_projects = true,
            "--if-stale" => a.if_stale = true,
            "--only-stale" => a.only_stale = true,
            "--lint-jars" => a.lint_jars = true,
            "--no-configuration-cache" => a.no_configuration_cache = true,
            "--bundle" => a.bundle = Some(PathBuf::from(it.next().ok_or("--bundle needs a directory")?)),
            "--quiet" => a.quiet = true,
            "--help" | "-h" => {
                print!("{USAGE}");
                return Ok(0);
            }
            _ if arg.starts_with('-') => return Err(format!("unknown option `{arg}` (Gradle's own go after `--`)")),
            _ if !root_set => {
                a.root = PathBuf::from(arg);
                root_set = true;
            }
            _ => return Err(format!("unexpected argument `{arg}`")),
        }
    }
    if a.merge && a.ingest.is_none() {
        return Err("--merge goes with `greenlight model --ingest PATH`".into());
    }
    if a.print_init_script {
        if a.ingest.is_some() || a.bundle.is_some() || a.only_stale || a.if_stale {
            return Err("--print-init-script cannot be combined with --ingest, --bundle, --only-stale or --if-stale".into());
        }
        print!("{}", render_piggyback_init_script(&a));
        return Ok(0);
    }
    if a.print_key {
        let root = crate::paths::plain(a.root.canonicalize().map_err(|e| format!("{}: {e}", a.root.display()))?);
        println!("{}", key::staleness_key(&root));
        return Ok(0);
    }
    if a.lint_jars {
        return print_lint_jars(&a);
    }
    let code = if a.ingest.is_some() { ingest(&a)? } else { generate(&a)? };
    if let Some(dir) = &a.bundle {
        let root = crate::paths::plain(a.root.canonicalize().map_err(|e| format!("{}: {e}", a.root.display()))?);
        bundle(&root, dir, a.quiet)?;
    }
    Ok(code)
}

/// Renders an init script for piggybacking `greenlightModel` onto a normal Gradle build
/// (`./gradlew compileDebugKotlin -I greenlight-piggyback.init.gradle`).
fn render_piggyback_init_script(a: &Args) -> String {
    let mut header = String::from("// Generated by `greenlight model --print-init-script`.\n");
    header.push_str("// Attach with `./gradlew <task> -I <this-file>`, then run:\n");
    header.push_str("//   greenlight model --ingest .greenlight/model.out\n");
    header.push_str("if (System.getProperty('greenlight.piggyback') == null) { System.setProperty('greenlight.piggyback', 'true') }\n");
    if !a.build_types.is_empty() {
        let v = a.build_types.join(",").replace('\'', "");
        header.push_str(&format!("if (System.getProperty('greenlight.buildTypes') == null) {{ System.setProperty('greenlight.buildTypes', '{v}') }}\n"));
    }
    if !a.variants.is_empty() {
        let v = a.variants.join(",").replace('\'', "");
        header.push_str(&format!("if (System.getProperty('greenlight.variants') == null) {{ System.setProperty('greenlight.variants', '{v}') }}\n"));
    }
    if a.no_manifests {
        header.push_str("if (System.getProperty('greenlight.noManifests') == null) { System.setProperty('greenlight.noManifests', 'true') }\n");
    }
    if a.no_tests {
        header.push_str("if (System.getProperty('greenlight.noTests') == null) { System.setProperty('greenlight.noTests', 'true') }\n");
    }
    header.push('\n');
    header.push_str(INIT_SCRIPT);
    header
}

/// Assemble `ROOT/.greenlight/model` from TSV files already written to `a.ingest` without running
/// Gradle. Leaves the input directory/file untouched so callers manage its lifecycle.
fn ingest(a: &Args) -> Result<i32, String> {
    let t = Instant::now();
    let root = crate::paths::plain(a.root.canonicalize().map_err(|e| format!("{}: {e}", a.root.display()))?);
    let src = a.ingest.as_ref().unwrap();
    let src = if src.is_absolute() { src.clone() } else { std::env::current_dir().map(|d| d.join(src)).unwrap_or_else(|_| src.clone()) };
    let raw = if src.is_dir() {
        read_out_dir(&src)
    } else if src.is_file() {
        std::fs::read_to_string(&src).map_err(|e| format!("{}: {e}", src.display()))?
    } else {
        return Err(format!("{}: not a file or directory", src.display()));
    };
    let (mut model, java_home) = read_raw(&raw, &root);
    if src.is_dir() {
        note_missing(&mut model, &src);
    }
    if model.modules.is_empty() {
        return Err(format!("{}: no module records found to ingest", src.display()));
    }
    let snapshot = key::Snapshot::of(&root);
    let key = snapshot.key();
    let mut old_jdk = None;
    let redone = model.modules.len();
    if a.merge {
        let existing = root.join(MODEL_FILE);
        if let Ok(text) = std::fs::read_to_string(&existing) {
            let homes = super::portable::Homes::from_env().with_root(&root);
            if let Ok(old) = Model::parse_with(&text, &homes) {
                old_jdk = old.jdk.clone();
                let paths: Vec<String> = model.modules.iter().map(|m| m.path.clone()).collect();
                model = merge(old, model, &paths);
            }
        }
    }
    model.key = key;
    model.key_files = snapshot.hashes;
    let fallback_jdk = a.java_home.as_deref().and_then(java_base).or_else(|| std::env::var_os("JAVA_HOME").map(PathBuf::from).as_deref().and_then(java_base));
    model.jdk = java_home.as_deref().and_then(java_base).or(old_jdk).or(fallback_jdk);
    model.jdk_release = model.jdk.as_deref().and_then(super::portable::jdk_release);
    if model.jdk.is_none() {
        let at = java_home.map(|p| p.display().to_string()).unwrap_or_default();
        model.failed.push(("java.base".into(), format!("no jmods/java.base.jmod or rt.jar in the JDK {at}")));
    }

    let meta_dir = root.join(".greenlight");
    std::fs::create_dir_all(&meta_dir).map_err(|e| format!("{}: {e}", meta_dir.display()))?;
    let ignore = meta_dir.join(".gitignore");
    if !ignore.exists() {
        std::fs::write(&ignore, "*\n").map_err(|e| format!("{}: {e}", ignore.display()))?;
    }
    let target = root.join(MODEL_FILE);
    write_model(&target, &model, &root)?;

    let complete = model.failed.is_empty();
    if !a.quiet {
        let android = model.modules.iter().filter(|m| !m.boot.is_empty()).count();
        let merged_note = if a.merge { format!(", {redone} ingested") } else { String::new() };
        eprintln!(
            "greenlight: ingested {}: {} modules ({android} Android){merged_note}, {} compile classpaths, {} library files, in {:.1} ms",
            target.display(),
            model.modules.len(),
            model.modules.iter().map(|m| m.classpaths.len()).sum::<usize>(),
            model.artifacts.len(),
            t.elapsed().as_secs_f64() * 1e3,
        );
    }
    if !complete {
        eprint!("{}", incomplete_summary_with_wrapper(&model, !a.no_manifests, super::default_wrapper()));
        return Ok(1);
    }
    Ok(0)
}

/// Copies the library files ROOT's model names into `dir`, each under its placeholder as the
/// model writes it (`$GRADLE_USER_HOME/caches/x.jar` to `dir/GRADLE_USER_HOME/caches/x.jar`),
/// with the JDK's `release` file beside its `java.base`. A file already there with the same size
/// is kept. The project's own files (`$ROOT`) come with its checkout; any other is left out, and
/// said. An error when one of the files is not on disk: the bundle would be incomplete.
pub fn bundle(root: &Path, dir: &Path, quiet: bool) -> Result<(), String> {
    bundle_with(root, dir, &super::portable::Homes::from_env().with_root(root), quiet)
}

/// [`bundle`], with this machine's directories `homes`.
fn bundle_with(root: &Path, dir: &Path, homes: &super::portable::Homes, quiet: bool) -> Result<(), String> {
    use super::portable::{self, BUNDLED};
    let path = root.join(MODEL_FILE);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let model = Model::parse_with(&text, homes).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut files: Vec<PathBuf> = model.artifacts.iter().chain(&model.lib_manifests).chain(&model.lint_jars).map(|a| a.path.clone()).collect();
    for m in &model.modules {
        files.extend(m.boot.iter().cloned());
        files.extend(m.lint_check_jars.iter().map(|a| a.path.clone()));
    }
    if let Some(jdk) = &model.jdk {
        files.push(jdk.clone());
        // `jdk-release` is checked against the JDK's `release` file.
        if let Some(release) = jdk.ancestors().skip(1).take(3).map(|d| d.join("release")).find(|r| r.is_file()) {
            files.push(release);
        }
    }
    files.sort();
    files.dedup();
    let (mut copied, mut kept, mut bytes) = (0usize, 0usize, 0u64);
    let (mut gone, mut outside) = (Vec::new(), Vec::new());
    let mut to_copy: Vec<(&PathBuf, PathBuf, u64)> = Vec::new();
    let mut dirs: Vec<PathBuf> = Vec::new();
    for f in &files {
        let written = homes.portable(f);
        let Some((name, rest)) = portable::split(&written) else {
            outside.push(f.display().to_string());
            continue;
        };
        if !BUNDLED.contains(&name) {
            continue;
        }
        let Ok(meta) = std::fs::metadata(f) else {
            gone.push(f.display().to_string());
            continue;
        };
        let dest = rest.trim_start_matches(['/', '\\']).split(['/', '\\']).fold(dir.join(name), |d, c| d.join(c));
        if std::fs::metadata(&dest).is_ok_and(|d| d.len() == meta.len()) {
            kept += 1;
            continue;
        }
        if let Some(parent) = dest.parent() {
            dirs.push(parent.to_path_buf());
        }
        to_copy.push((f, dest, meta.len()));
    }
    if !outside.is_empty() {
        eprintln!(
            "greenlight: warning: {} library files are under none of GRADLE_USER_HOME, ANDROID_HOME and JAVA_HOME, and are not in the bundle (first: {})",
            outside.len(),
            outside[0]
        );
    }
    if !gone.is_empty() {
        return Err(format!("{} of the model's library files are not on disk (first: {}): run `greenlight model` again, then bundle", gone.len(), gone[0]));
    }
    dirs.sort_unstable();
    dirs.dedup();
    for parent in &dirs {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(to_copy.len());
    if threads <= 1 {
        for (f, dest, len) in &to_copy {
            std::fs::copy(f, dest).map_err(|e| format!("{} to {}: {e}", f.display(), dest.display()))?;
            copied += 1;
            bytes += *len;
        }
    } else {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let err: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        std::thread::scope(|s| {
            for _ in 0..threads {
                let (next, to_copy, err) = (&next, &to_copy, &err);
                s.spawn(move || loop {
                    if err.lock().unwrap().is_some() {
                        break;
                    }
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((f, dest, _)) = to_copy.get(i) else { break };
                    if let Err(e) = std::fs::copy(f, dest) {
                        let mut g = err.lock().unwrap();
                        if g.is_none() {
                            *g = Some(format!("{} to {}: {e}", f.display(), dest.display()));
                        }
                        break;
                    }
                });
            }
        });
        if let Some(e) = err.into_inner().unwrap() {
            return Err(e);
        }
        copied = to_copy.len();
        bytes = to_copy.iter().map(|(_, _, len)| *len).sum();
    }
    if !quiet {
        eprintln!("greenlight: bundled the model's libraries in {}: {copied} copied ({:.1} MB), {kept} already there", dir.display(), bytes as f64 / 1e6);
    }
    Ok(())
}

fn print_lint_jars(a: &Args) -> Result<i32, String> {
    let root = crate::paths::plain(a.root.canonicalize().map_err(|e| format!("{}: {e}", a.root.display()))?);
    let path = root.join(MODEL_FILE);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e} (run `greenlight model` first)", path.display()))?;
    let homes = super::portable::Homes::from_env().with_root(&root);
    let model = Model::parse_with(&text, &homes).map_err(|e| format!("{}: {e}", path.display()))?;
    print!("{}", crate::lintjars::print_inventory(&model, &root));
    if !a.quiet {
        eprintln!("greenlight: {} in {}", crate::lintjars::jar_counts(&model), path.display());
    }
    Ok(0)
}

fn is_fresh_complete_model(root: &Path, expected_key: &str) -> bool {
    let path = root.join(MODEL_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else { return false };
    let homes = super::portable::Homes::from_env().with_root(root);
    let Ok(model) = Model::parse_with(&text, &homes) else { return false };
    if model.key != expected_key || model.modules.is_empty() || !model.failed.is_empty() || model.jdk_mismatch().is_some() {
        return false;
    }
    model.union_classpath().iter().all(|p| p.is_file())
}

fn find_wrapper(root: &Path, explicit: Option<&Path>) -> Result<PathBuf, String> {
    let name = if cfg!(windows) { "gradlew.bat" } else { "gradlew" };
    if let Some(p) = explicit {
        let cand = if p.is_file() { p.to_path_buf() } else { root.join(p) };
        if !cand.is_file() {
            return Err(format!("{}: Gradle wrapper not found", p.display()));
        }
        return Ok(cand.canonicalize().map(crate::paths::plain).unwrap_or(cand));
    }
    let mut dir = Some(root);
    while let Some(d) = dir {
        let cand = d.join(name);
        if cand.is_file() {
            return Ok(cand);
        }
        dir = d.parent();
    }
    Err(format!(
        "{}: no Gradle wrapper in this directory or its ancestors; pass --gradlew PATH or run `greenlight model` on the directory of the Gradle build",
        root.join(name).display()
    ))
}

fn read_out_dir(dir: &Path) -> String {
    let Ok(rd) = std::fs::read_dir(dir) else { return String::new() };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "tsv") && p.is_file())
        .collect();
    files.sort();
    let mut raw = String::new();
    for f in files {
        if let Ok(text) = std::fs::read_to_string(&f) {
            raw.push_str(&text);
            if !raw.ends_with('\n') {
                raw.push('\n');
            }
        }
    }
    raw
}

fn generate(a: &Args) -> Result<i32, String> {
    let root = crate::paths::plain(a.root.canonicalize().map_err(|e| format!("{}: {e}", a.root.display()))?);
    // Taken before Gradle runs: a build file edited meanwhile makes the model stale.
    let snapshot = key::Snapshot::of(&root);
    let key = snapshot.key();
    if a.if_stale && is_fresh_complete_model(&root, &key) {
        if !a.quiet {
            eprintln!("greenlight: {} is up to date (key {key})", root.join(MODEL_FILE).display());
        }
        return Ok(0);
    }

    // `--only-stale`: the model on disk and the project paths to resolve again.
    let mut update: Option<(Model, Vec<String>)> = None;
    if a.only_stale {
        match only_stale(&root, &snapshot) {
            OnlyStale::Fresh => {
                if !a.quiet {
                    eprintln!("greenlight: {} is up to date (key {key}): no module to resolve again", root.join(MODEL_FILE).display());
                }
                return Ok(0);
            }
            OnlyStale::Modules(old, paths) => update = Some((old, paths)),
            OnlyStale::All(why) => {
                if !a.quiet {
                    eprintln!("greenlight: --only-stale: {why}: resolving every module");
                }
            }
        }
    }

    let wrapper = find_wrapper(&root, a.gradlew.as_deref())?;
    if let Some(j) = &a.java_home {
        if !j.join("bin").is_dir() {
            return Err(format!("{}: not a JDK (no bin/ in it)", j.display()));
        }
    }

    // Keep the init script and output directory at stable paths under `ROOT/.greenlight/` so
    // Gradle's configuration cache can store and reuse the task graph across runs.
    let meta_dir = root.join(".greenlight");
    std::fs::create_dir_all(&meta_dir).map_err(|e| format!("{}: {e}", meta_dir.display()))?;
    let ignore = meta_dir.join(".gitignore");
    if !ignore.exists() {
        std::fs::write(&ignore, "*\n").map_err(|e| format!("{}: {e}", ignore.display()))?;
    }
    let script = meta_dir.join("init.gradle");
    if std::fs::read_to_string(&script).ok().as_deref() != Some(INIT_SCRIPT) {
        std::fs::write(&script, INIT_SCRIPT).map_err(|e| format!("{}: {e}", script.display()))?;
    }
    let out_dir = meta_dir.join("model.out");

    let build_args = |force_no_cc: bool| -> Vec<String> {
        let mut args: Vec<String> = vec!["--init-script".into(), script.display().to_string()];
        if let Some((old, paths)) = &update {
            if let Some(tasks) = targeted_stale_tasks(&root, old, paths) {
                args.extend(tasks);
            } else {
                args.push(TASK.into());
            }
        } else {
            args.push(TASK.into());
        }
        args.push(format!("-Dgreenlight.outDir={}", out_dir.display()));
        if !a.build_types.is_empty() {
            args.push(format!("-Dgreenlight.buildTypes={}", a.build_types.join(",")));
        }
        if !a.variants.is_empty() {
            args.push(format!("-Dgreenlight.variants={}", a.variants.join(",")));
        }
        if a.no_manifests {
            args.push("-Dgreenlight.noManifests=true".into());
        }
        if a.no_tests {
            args.push("-Dgreenlight.noTests=true".into());
        }
        if let Some((_, paths)) = &update {
            args.push(format!("-Dgreenlight.only={}", paths.join(",")));
        }
        if a.isolated_projects {
            args.push("-Dgreenlight.isolatedProjects=true".into());
        } else {
            args.extend(GRADLE_NO_IP_ARGS.iter().map(|s| s.to_string()));
        }
        args.extend(GRADLE_COMMON_ARGS.iter().map(|s| s.to_string()));
        if force_no_cc || a.no_configuration_cache {
            args.push("--no-configuration-cache".into());
        }
        args.extend(a.gradle.iter().cloned());
        args
    };

    let mut launched = std::time::SystemTime::now();
    let mut run_gradle = |args: &[String]| -> Result<std::process::ExitStatus, String> {
        launched = std::time::SystemTime::now();
        let _ = std::fs::remove_dir_all(&out_dir);
        std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
        let mut cmd = launch(&wrapper);
        cmd.args(args).current_dir(&root);
        if let Some(j) = &a.java_home {
            cmd.env("JAVA_HOME", j);
        }
        cmd.status().map_err(|e| format!("{}: {e}", wrapper.display()))
    };

    let mut args = build_args(false);
    if !a.quiet {
        match &update {
            Some((_, paths)) => eprintln!(
                "greenlight: running Gradle in {} to resolve {} out-of-date module{} again ({}); the rest of the model is kept",
                root.display(),
                paths.len(),
                if paths.len() == 1 { "" } else { "s" },
                shorten(&paths.join(", "), 200)
            ),
            None => eprintln!("greenlight: running Gradle in {} (it configures every module, which can take minutes)", root.display()),
        }
    }
    let t = Instant::now();
    let mut status = run_gradle(&args)?;
    let mut raw = read_out_dir(&out_dir);
    let mut timing = Timing::read(&out_dir, &raw);
    let (mut model, mut java_home) = read_raw(&raw, &root);

    // If Gradle failed before writing any module (or exited non-zero after every expected module
    // wrote cleanly, e.g. a configuration-cache problem reported at the end of the build) and
    // configuration cache wasn't explicitly disabled, retry once with `--no-configuration-cache`.
    let explicit_no_cc = a.no_configuration_cache
        || a.isolated_projects
        || a.gradle.iter().any(|g| g == "--no-configuration-cache");
    let mut cc_retry_ms: Option<u64> = None;
    let should_retry_no_cc = if !status.success() && !explicit_no_cc {
        model.modules.is_empty() || (model.failed.is_empty() && !has_missing(&model, &out_dir))
    } else {
        false
    };
    if should_retry_no_cc {
        cc_retry_ms = Some(t.elapsed().as_millis() as u64);
        if !a.quiet {
            eprintln!("greenlight: Gradle failed; retrying with --no-configuration-cache");
        }
        args = build_args(true);
        status = run_gradle(&args)?;
        raw = read_out_dir(&out_dir);
        timing = Timing::read(&out_dir, &raw);
        (model, java_home) = read_raw(&raw, &root);
    }
    // A module whose task never ran, or wrote nothing (a task it depends on failed, or Gradle
    // stopped first): not in the model, and said to be missing.
    note_missing(&mut model, &out_dir);
    let took = t.elapsed().as_secs_f64();
    let ended = std::time::SystemTime::now();

    let wrapper_cmd = if wrapper.parent() == Some(root.as_path()) { super::default_wrapper().to_string() } else { quote(&wrapper.display().to_string()) };
    let rerun = || {
        let env = a.java_home.as_ref().map(|j| format!("JAVA_HOME={} ", quote(&j.display().to_string()))).unwrap_or_default();
        let mut line = format!("cd {} && {env}{wrapper_cmd}", quote(&root.display().to_string()));
        for arg in args.iter().filter(|a| *a != "--quiet") {
            line.push(' ');
            line.push_str(&quote(arg));
        }
        line
    };
    // The modules resolved again can all come back empty (none resolves anything now): the
    // others are kept all the same. A failed run that wrote nothing changes nothing.
    let updated = update.is_some() && (status.success() || !model.modules.is_empty());
    if model.modules.is_empty() && !updated {
        let why = if status.success() {
            "Gradle ran, but no project has a compile classpath".to_string()
        } else {
            format!("Gradle failed ({status}); its messages are above. If it asks for another Java version, pass --java-home")
        };
        return Err(format!("no model written: {why}.\nTo run Gradle again by hand:\n  {}", rerun()));
    }
    let redone = model.modules.len();
    let mut old_jdk = None;
    if let (true, Some((old, paths))) = (updated, update.take()) {
        old_jdk = old.jdk.clone();
        model = merge(old, model, &paths);
    }
    model.key = key;
    model.key_files = snapshot.hashes;
    model.jdk = java_home.as_deref().and_then(java_base).or(old_jdk);
    model.jdk_release = model.jdk.as_deref().and_then(super::portable::jdk_release);
    if model.jdk.is_none() {
        let at = java_home.map(|p| p.display().to_string()).unwrap_or_default();
        model.failed.push(("java.base".into(), format!("no jmods/java.base.jmod or rt.jar in the JDK {at}")));
    }

    // A task can fail without saying what it could not resolve; the model is partial all the same.
    if !status.success() && model.failed.is_empty() {
        model.failed.push(("Gradle".into(), format!("failed ({status}) before every module was read")));
    }

    let target = root.join(MODEL_FILE);
    write_model(&target, &model, &root)?;
    let _ = std::fs::remove_dir_all(&out_dir);

    let complete = model.failed.is_empty();
    if !a.quiet {
        let android = model.modules.iter().filter(|m| !m.boot.is_empty()).count();
        let lint_note = if model.lint_jars.is_empty() && crate::lintjars::own_jar_count(&model) == 0 { String::new() } else { format!(", {}", crate::lintjars::jar_counts(&model)) };
        let redone = if updated { format!(", {redone} resolved again") } else { String::new() };
        eprintln!(
            "greenlight: wrote {}: {} modules ({android} Android){redone}, {} compile classpaths, {} library files{lint_note}, in {took:.0} s",
            target.display(),
            model.modules.len(),
            model.modules.iter().map(|m| m.classpaths.len()).sum::<usize>(),
            model.artifacts.len(),
        );
    }
    if !a.quiet {
        if let Some(line) = timing.line(launched, ended) {
            eprintln!("greenlight: {line}");
        }
        let unique_artifacts = model.artifacts.len() + model.lib_manifests.len() + model.lint_jars.len();
        for detail in timing.details(unique_artifacts, cc_retry_ms) {
            eprintln!("greenlight: {detail}");
        }
    }
    if key::staleness_key(&root) != model.key {
        eprintln!("greenlight: warning: build files changed while Gradle ran; `check` will call the model out of date");
    }
    if !complete {
        if !status.success() {
            eprintln!("greenlight: warning: Gradle failed ({status}); its messages are above");
        }
        eprint!("{}", incomplete_summary_with_wrapper(&model, !a.no_manifests, &wrapper_cmd));
        eprintln!("greenlight: the model is incomplete; the libraries it lacks are unknown to `check`. To run Gradle again by hand:\n  {}", rerun());
        return Ok(1);
    }
    Ok(0)
}

/// The `why` of a module whose `greenlightModel` task wrote nothing.
const MISSING: &str = "the task did not run, or wrote nothing; Gradle's output says why";

/// Whether any expected project in `_projects.txt` is absent from `model`.
fn has_missing(model: &Model, out_dir: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(out_dir.join("_projects.txt")) else { return false };
    let have: std::collections::HashSet<&str> = model.modules.iter().map(|m| m.path.as_str()).collect();
    text.lines().map(str::trim).any(|p| !p.is_empty() && !have.contains(p))
}

/// A `failed` record for each project the init script expected a module record of
/// (`_projects.txt` in `out_dir`) that the model lacks. Without the file (a configuration cache
/// hit), nothing is known of them and nothing is said.
fn note_missing(model: &mut Model, out_dir: &Path) {
    let Ok(text) = std::fs::read_to_string(out_dir.join("_projects.txt")) else { return };
    let have: std::collections::HashSet<&str> = model.modules.iter().map(|m| m.path.as_str()).collect();
    let mut missing: Vec<(String, String)> =
        text.lines().map(str::trim).filter(|p| !p.is_empty() && !have.contains(p)).map(|p| (format!("{p} {TASK}"), MISSING.to_string())).collect();
    if missing.is_empty() {
        return;
    }
    model.failed.append(&mut missing);
    model.failed.sort();
    model.failed.dedup();
}

/// How many modules a summary lists, and how many records of each.
const LIST_MODULES: usize = 10;
const LIST_PER_MODULE: usize = 3;

/// What `model` says of a model with `failed` records: which of its modules are incomplete, and
/// for each what failed and why (shortened, at most `LIST_MODULES` of them), which of them have
/// no lint.jars recorded as a result (`lint_jars_asked`: runtime classpaths were asked for), and
/// what failed for the build as a whole. Empty for a complete model.
#[cfg(test)]
fn incomplete_summary(model: &Model, lint_jars_asked: bool) -> String {
    incomplete_summary_with_wrapper(model, lint_jars_asked, super::default_wrapper())
}

fn incomplete_summary_with_wrapper(model: &Model, lint_jars_asked: bool, wrapper: &str) -> String {
    use super::{brief_why, some_names};
    let by = model.failed_by_module();
    let mut out = String::new();
    if !by.modules.is_empty() {
        let absent = by.modules.iter().filter(|(p, _)| !model.modules.iter().any(|m| m.path == *p)).count();
        out.push_str(&format!(
            "greenlight: warning: {} of {} modules are incomplete (what Gradle could not resolve, or nothing at all):\n",
            by.modules.len(),
            model.modules.len() + absent
        ));
        for (path, records) in by.modules.iter().take(LIST_MODULES) {
            out.push_str(&format!("  {path}\n"));
            for (what, why) in records.iter().take(LIST_PER_MODULE) {
                let what = if what.is_empty() { String::new() } else { format!("{what}: ") };
                out.push_str(&format!("    {what}{}\n", brief_why(why)));
            }
            if records.len() > LIST_PER_MODULE {
                out.push_str(&format!("    … and {} more\n", records.len() - LIST_PER_MODULE));
            }
        }
        if by.modules.len() > LIST_MODULES {
            out.push_str(&format!("  … and {} more modules\n", by.modules.len() - LIST_MODULES));
        }
        // An Android module that lost its runtime classpaths, or one not in the model at all: no
        // lint.jar of its libraries is known (`check` and the lint hand-off then cannot tell
        // which libraries' lint checks it has).
        let android = model.modules.iter().any(|m| m.kind.is_some());
        let unknown: Vec<&str> = by
            .modules
            .iter()
            .map(|(p, _)| *p)
            .filter(|p| model.modules.iter().find(|m| m.path == *p).is_none_or(|m| m.kind.is_some() && m.lint_jars.is_none()))
            .collect();
        if lint_jars_asked && android && !unknown.is_empty() {
            out.push_str(&format!("  no lint.jars recorded for {} of them: {}\n", unknown.len(), some_names(&unknown, LIST_MODULES)));
        }
    }
    if !by.build.is_empty() {
        let n = by.build.len();
        out.push_str(&format!("greenlight: warning: {n} {} could not be resolved for the build as a whole:\n", if n == 1 { "thing" } else { "things" }));
        for (what, why) in &by.build {
            out.push_str(&format!("  {what}: {}\n", brief_why(why)));
        }
    }
    if model.failed.len() > by.modules.iter().take(LIST_MODULES).map(|(_, r)| r.len().min(LIST_PER_MODULE)).sum::<usize>() + by.build.len() {
        out.push_str("  (all of it, in full: the `failed` lines of the model)\n");
    }
    if let Some(edge) = model.first_binary_store_edge_error() {
        out.push_str(&format!(
            "greenlight: note: Gradle failed while writing its dependency graph (missing target nodes); first affected edge:\n  {} {}: {}\n  To inspect with Gradle directly:\n    {}\n",
            edge.project,
            edge.configuration,
            edge.edge,
            edge.diagnostic_command(wrapper),
        ));
    }
    out
}

/// What `model --only-stale` is to do.
enum OnlyStale {
    /// The model on disk is up to date.
    Fresh,
    /// The model on disk, and the project paths of the modules it is out of date for.
    Modules(Model, Vec<String>),
    /// Every module is to be resolved, for this reason.
    All(String),
}

/// How the model on disk stands to the build files (`snapshot`), for `--only-stale`.
fn only_stale(root: &Path, snapshot: &key::Snapshot) -> OnlyStale {
    let path = root.join(MODEL_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else { return OnlyStale::All(format!("no {MODEL_FILE}")) };
    let homes = super::portable::Homes::from_env().with_root(root);
    let Ok(old) = Model::parse_with(&text, &homes) else { return OnlyStale::All(format!("{MODEL_FILE} cannot be read")) };
    match super::staleness(&old, snapshot) {
        super::Staleness::Fresh => OnlyStale::Fresh,
        super::Staleness::Global { files } if files.is_empty() => {
            OnlyStale::All(format!("{MODEL_FILE} does not say which build files it was made of (an older greenlight made it)"))
        }
        super::Staleness::Global { files } => OnlyStale::All(format!("{} changed, which every module can depend on", files.join(", "))),
        super::Staleness::Modules { dirs, .. } => {
            // A directory the model has no module for: one that resolved nothing then, whose
            // project path the model cannot say.
            if let Some(d) = dirs.iter().find(|d| !old.modules.iter().any(|m| &m.dir == *d)) {
                return OnlyStale::All(format!("{d} has no module in {MODEL_FILE}"));
            }
            if old.modules.iter().any(|m| m.path.contains(',')) {
                return OnlyStale::All("a project path has a comma in it".into());
            }
            let paths = old.modules.iter().filter(|m| dirs.contains(&m.dir)).map(|m| m.path.clone()).collect();
            OnlyStale::Modules(old, paths)
        }
    }
}

/// A library file by name: coordinates and path.
type Lib = (String, String);

fn lib_of(a: &Artifact) -> Lib {
    (a.coordinates.clone(), a.path.to_string_lossy().into_owned())
}

/// A module with its libraries named instead of numbered: its classpaths', its manifests' and
/// its lint.jars.
type Named = (Module, Vec<Vec<Lib>>, Vec<Vec<Lib>>, Option<Vec<Lib>>);

fn named(m: Module, artifacts: &[Artifact], manifests: &[Artifact], lint_jars: &[Artifact]) -> Named {
    let cps = m.classpaths.iter().map(|(_, ids)| ids.iter().map(|&i| lib_of(&artifacts[i])).collect()).collect();
    let mfs = m.manifests.iter().map(|(_, ids)| ids.iter().map(|&i| lib_of(&manifests[i])).collect()).collect();
    let jars = m.lint_jars.as_ref().map(|ids| ids.iter().map(|&i| lib_of(&lint_jars[i])).collect());
    (m, cps, mfs, jars)
}

/// The model `old` with the modules `paths` resolved again in `new`: theirs from `new` (one of
/// them that `new` lacks resolves nothing now and is left out), the others' as they were. The
/// library tables are numbered again as `read_raw` numbers them; key, key files and JDK are the
/// caller's.
fn merge(old: Model, new: Model, paths: &[String]) -> Model {
    let redone: std::collections::HashSet<String> = paths.iter().cloned().chain(new.modules.iter().map(|m| m.path.clone())).collect();
    // A library lint.jar of the old model stays unless only modules resolved again had it.
    let had = |m: &Module, j: usize| m.lint_jars.as_ref().is_some_and(|ids| ids.contains(&j));
    let mut lint_jars: Vec<Lib> = new.lint_jars.iter().map(lib_of).collect();
    for (j, jar) in old.lint_jars.iter().enumerate() {
        let by_redone = old.modules.iter().any(|m| redone.contains(&m.path) && had(m, j));
        let by_kept = old.modules.iter().any(|m| !redone.contains(&m.path) && had(m, j));
        if by_kept || !by_redone {
            lint_jars.push(lib_of(jar));
        }
    }
    // What failed in a module resolved again, or in the run as a whole, is said again or not.
    let mut failed: Vec<(String, String)> = old
        .failed
        .iter()
        .filter(|(what, _)| what.split(' ').next().is_none_or(|w| !redone.contains(w) && w != "Gradle" && w != "java.base"))
        .cloned()
        .chain(new.failed.iter().cloned())
        .collect();
    failed.sort();
    failed.dedup();

    let mut modules: Vec<Named> = Vec::new();
    let Model { modules: old_modules, artifacts, lib_manifests, lint_jars: old_jars, .. } = old;
    modules.extend(old_modules.into_iter().filter(|m| !redone.contains(&m.path)).map(|m| named(m, &artifacts, &lib_manifests, &old_jars)));
    let Model { modules: new_modules, artifacts, lib_manifests, lint_jars: new_jars, .. } = new;
    modules.extend(new_modules.into_iter().map(|m| named(m, &artifacts, &lib_manifests, &new_jars)));
    modules.sort_by(|a, b| a.0.path.cmp(&b.0.path));

    let table = |libs: Vec<Lib>| {
        let mut libs = libs;
        libs.sort();
        libs.dedup();
        libs
    };
    let artifacts = table(modules.iter().flat_map(|n| n.1.iter().flatten().cloned()).collect());
    let manifests = table(modules.iter().flat_map(|n| n.2.iter().flatten().cloned()).collect());
    lint_jars.extend(modules.iter().flat_map(|n| n.3.iter().flatten().cloned()));
    let lint_jars = table(lint_jars);
    let number = |table: &[Lib], lib: &Lib| table.binary_search(lib).expect("in the table");
    let to_artifacts = |libs: &[Lib]| libs.iter().map(|(c, p)| Artifact { coordinates: c.clone(), path: PathBuf::from(p) }).collect::<Vec<_>>();
    let mut model = Model {
        artifacts: to_artifacts(&artifacts),
        lib_manifests: to_artifacts(&manifests),
        lint_jars: to_artifacts(&lint_jars),
        failed,
        ..Model::default()
    };
    model.modules = modules
        .into_iter()
        .map(|(mut m, cps, mfs, jars)| {
            for ((_, ids), libs) in m.classpaths.iter_mut().zip(&cps) {
                *ids = libs.iter().map(|l| number(&artifacts, l)).collect();
            }
            for ((_, ids), libs) in m.manifests.iter_mut().zip(&mfs) {
                *ids = libs.iter().map(|l| number(&manifests, l)).collect();
            }
            m.lint_jars = jars.map(|libs| {
                let mut ids: Vec<usize> = libs.iter().map(|l| number(&lint_jars, l)).collect();
                ids.sort_unstable();
                ids.dedup();
                ids
            });
            m
        })
        .collect();
    model
}

/// Whether every stale module in `paths` is a root-build subproject still present on disk, so
/// `--only-stale` can pass targeted `<path>:greenlightModel` tasks instead of bare `greenlightModel`
/// (avoiding scheduling/configuring untouched modules under configure-on-demand).
fn targeted_stale_tasks(root: &Path, old: &Model, paths: &[String]) -> Option<Vec<String>> {
    if paths.is_empty() || paths.len() >= old.modules.len() {
        return None;
    }
    let mut tasks = Vec::with_capacity(paths.len());
    for path in paths {
        if path == ":" || !path.starts_with(':') {
            return None;
        }
        let m = old.modules.iter().find(|m| m.path == *path)?;
        if m.dir.is_empty() || m.dir == "." || m.dir.starts_with("..") || Path::new(&m.dir).is_absolute() {
            return None;
        }
        let mod_dir = root.join(&m.dir);
        if !mod_dir.is_dir() {
            return None;
        }
        // Any intermediate directory with its own `settings.gradle(.kts)` is an included build,
        // whose projects are addressed through the root build's `greenlightModel` task.
        let mut cur = mod_dir.as_path();
        while let Some(rel) = cur.strip_prefix(root).ok().filter(|r| !r.as_os_str().is_empty()) {
            let _ = rel;
            if cur.join("settings.gradle.kts").is_file() || cur.join("settings.gradle").is_file() {
                return None;
            }
            let Some(parent) = cur.parent() else { break };
            cur = parent;
        }
        tasks.push(format!("{path}:{TASK}"));
    }
    Some(tasks)
}

/// Per-project resolution detail emitted by `GreenlightModelTask`.
#[derive(Debug, Default, PartialEq, Eq)]
struct ProjectTiming {
    path: String,
    start_ms: u64,
    end_ms: u64,
    configs: u64,
    views: u64,
    raw_artifacts: u64,
    skipped_views: u64,
}

/// Per-project hook detail emitted during `projectsEvaluated`.
#[derive(Debug, Default, PartialEq, Eq)]
struct ProjectHookTiming {
    path: String,
    dur_ms: u64,
    compile_configs: u64,
    runtime_configs: u64,
    skipped_configs: u64,
}

/// When Gradle's phases ran, as the init script recorded them (epoch milliseconds).
#[derive(Debug, Default, PartialEq)]
struct Timing {
    /// When the init script ran: Gradle has started, and configuration begins.
    init: Option<u64>,
    /// Each build's `projectsEvaluated` hook: start and end.
    hooks: Vec<(u64, u64)>,
    /// Each `greenlightModel` task's run, which resolves its project's classpaths.
    tasks: Vec<(u64, u64)>,
    /// Per-project task timing and view/artifact counts.
    projects: Vec<ProjectTiming>,
    /// Per-project hook configuration timings and filtered-out configuration counts.
    project_hooks: Vec<ProjectHookTiming>,
}

impl Timing {
    /// From `_timing.txt` in `out_dir` and the `timing` lines of the model's raw lines.
    fn read(out_dir: &Path, raw: &str) -> Timing {
        let mut t = Timing::default();
        let file = std::fs::read_to_string(out_dir.join("_timing.txt")).unwrap_or_default();
        for line in file.lines().chain(raw.lines()) {
            let f: Vec<&str> = line.split('\t').collect();
            let n = |i: usize| f.get(i).and_then(|v| v.parse::<u64>().ok());
            match (f[0], f.len()) {
                ("init", 2) => t.init = t.init.into_iter().chain(n(1)).min(),
                ("hook", 3) => t.hooks.extend(n(1).zip(n(2))),
                ("timing", 4) if f[1] == "resolve" => t.tasks.extend(n(2).zip(n(3))),
                ("timing-detail", 8) => {
                    if let (Some(start_ms), Some(end_ms), Some(configs), Some(views), Some(raw_artifacts), Some(skipped_views)) =
                        (n(2), n(3), n(4), n(5), n(6), n(7))
                    {
                        t.projects.push(ProjectTiming { path: f[1].to_string(), start_ms, end_ms, configs, views, raw_artifacts, skipped_views });
                    }
                }
                ("project-hook", 6) => {
                    if let (Some(dur_ms), Some(compile_configs), Some(runtime_configs), Some(skipped_configs)) = (n(2), n(3), n(4), n(5)) {
                        t.project_hooks.push(ProjectHookTiming { path: f[1].to_string(), dur_ms, compile_configs, runtime_configs, skipped_configs });
                    }
                }
                _ => {}
            }
        }
        t
    }

    /// "Gradle started in 2.1 s, configured in 8.0 s (greenlight's hook 1.2 s), resolved in
    /// 5.3 s (48.1 s summed over 272 tasks), finished in 0.6 s": the phases between `launched` and
    /// `ended`. `None` when the tasks recorded nothing.
    fn line(&self, launched: std::time::SystemTime, ended: std::time::SystemTime) -> Option<String> {
        let ms = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_millis() as u64);
        let (launched, ended) = (ms(launched)?, ms(ended)?);
        let first = self.tasks.iter().map(|t| t.0).min()?;
        let last = self.tasks.iter().map(|t| t.1).max()?;
        let s = |a: u64, b: u64| b.saturating_sub(a) as f64 / 1e3;
        let summed: u64 = self.tasks.iter().map(|(a, b)| b.saturating_sub(*a)).sum();
        let hook: u64 = self.hooks.iter().map(|(a, b)| b.saturating_sub(*a)).sum();
        let before = match self.init {
            // Configured this run: how long Gradle took to start, then to configure the build.
            Some(init) => format!(
                "started in {:.1} s, configured in {:.1} s (greenlight's hook {:.1} s)",
                s(launched, init),
                s(init, first),
                hook as f64 / 1e3
            ),
            // The configuration cache's: no configuration ran.
            None => format!("started and loaded the configuration cache in {:.1} s", s(launched, first)),
        };
        Some(format!(
            "Gradle {before}, resolved in {:.1} s ({:.1} s summed over {} tasks), finished in {:.1} s",
            s(first, last),
            summed as f64 / 1e3,
            self.tasks.len(),
            s(last, ended)
        ))
    }

    /// Detailed breakdown: expensive projects, duplicated artifact resolution, and time spent
    /// retrying without the configuration cache.
    fn details(&self, unique_artifacts: usize, cc_retry_ms: Option<u64>) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(ms) = cc_retry_ms {
            out.push(format!("configuration-cache fallback: spent {:.1} s before retrying with --no-configuration-cache", ms as f64 / 1e3));
        }
        if !self.projects.is_empty() {
            let total_configs: u64 = self.projects.iter().map(|p| p.configs).sum();
            let total_views: u64 = self.projects.iter().map(|p| p.views).sum();
            let skipped_views: u64 = self.projects.iter().map(|p| p.skipped_views).sum();
            let raw_artifacts: u64 = self.projects.iter().map(|p| p.raw_artifacts).sum();
            let skipped_configs: u64 = self.project_hooks.iter().map(|h| h.skipped_configs).sum();
            let dup = if unique_artifacts > 0 { format!(" ({:.1}x across configs)", raw_artifacts as f64 / unique_artifacts as f64) } else { String::new() };
            let skipped_note = if skipped_views > 0 || skipped_configs > 0 {
                format!(", skipped {skipped_views} empty views and {skipped_configs} filtered configs")
            } else {
                String::new()
            };
            out.push(format!(
                "artifact resolution: {total_views} views across {total_configs} configs, {raw_artifacts} records for {unique_artifacts} unique artifacts{dup}{skipped_note}"
            ));
            let mut by_dur: Vec<(&ProjectTiming, u64)> = self.projects.iter().map(|p| (p, p.end_ms.saturating_sub(p.start_ms))).collect();
            by_dur.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.path.cmp(&b.0.path)));
            let top: Vec<String> = by_dur
                .iter()
                .take(5)
                .map(|(p, d)| format!("{} {:.1} s ({} configs, {} views)", p.path, *d as f64 / 1e3, p.configs, p.views))
                .collect();
            if !top.is_empty() {
                out.push(format!("slowest projects: {}", top.join(", ")));
            }
        }
        out
    }
}

pub(super) fn shorten(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// `s` as one word of a POSIX shell.
pub(crate) fn quote(s: &str) -> String {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./=:,+@".contains(&b)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

fn launch(wrapper: &Path) -> Command {
    if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.arg("/c").arg(wrapper);
        return c;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // A wrapper checked out without its executable bit is still a shell script.
        if std::fs::metadata(wrapper).is_ok_and(|m| m.permissions().mode() & 0o111 == 0) {
            let mut c = Command::new("sh");
            c.arg(wrapper);
            return c;
        }
    }
    Command::new(wrapper)
}

/// The JDK's `java.base` in a Java home: its jmod, or a Java 8's `rt.jar`.
fn java_base(home: &Path) -> Option<PathBuf> {
    ["jmods/java.base.jmod", "jre/lib/rt.jar", "lib/rt.jar"].iter().map(|p| home.join(p)).find(|p| p.is_file())
}

#[derive(Default)]
struct RawModule {
    dir: String,
    kind: Option<String>,
    agp: Option<String>,
    gradle_plugin: bool,
    min_sdk: Option<u32>,
    target_sdk: Option<u32>,
    boot: Vec<PathBuf>,
    project_deps: Vec<String>,
    test_project_deps: Vec<String>,
    /// Configuration → its artifacts' numbers, in the order given.
    classpaths: BTreeMap<String, Vec<usize>>,
    /// Compile classpath configuration → the project modules on it.
    classpath_projects: BTreeMap<String, Vec<String>>,
    namespace: Option<String>,
    codegen: Option<Vec<String>>,
    variant_api: Option<Vec<String>>,
    /// Configuration → its library manifests' numbers, in the order given.
    manifests: BTreeMap<String, Vec<usize>>,
    compile_sdk: Option<u32>,
    variant_sdks: Vec<(String, Option<u32>, Option<u32>)>,
    res_configs: Vec<String>,
    placeholders: Vec<Placeholder>,
    res_values: Vec<GeneratedField>,
    build_config_fields: Vec<GeneratedField>,
    lint: crate::lintopts::LintOptions,
    vector_support_lib: Option<bool>,
    desugaring: Option<bool>,
    desugaring_libs: Vec<String>,
    java_source: Option<u32>,
    source_dirs: Vec<super::SourceDir>,
    jvm_source_dirs: Vec<super::SourceDir>,
    detekt: Vec<super::DetektModel>,
}

fn rel_path(raw: &str, root: &Path) -> String {
    let p = Path::new(raw);
    match p.strip_prefix(root) {
        Ok(r) if r.as_os_str().is_empty() => ".".into(),
        Ok(r) => r.to_string_lossy().replace('\\', "/"),
        Err(_) => raw.replace('\\', "/"),
    }
}

/// Several artifact views may fail on the same missing graph edge, each with a
/// different temporary store. Normalize only that path so the existing per-configuration
/// deduplication keeps distinct causes, affected configurations and modules.
fn failure_message(why: &str) -> String {
    const PREFIX: &str = "Problems writing to Binary store in ";
    if let Some((before, tail)) = why.split_once(PREFIX) {
        if let Some((file, after)) = tail.split_once(" (exist: ") {
            if file.ends_with(".bin") && after.contains(" has no target nodes") {
                return format!("{before}{PREFIX}<temporary file> (exist: {after}");
            }
        }
    }
    why.to_string()
}

/// What the init script wrote (its header says what), as a model without a key or JDK, and the
/// daemon's Java home. Lines come in whatever order the projects ran; the model does not
/// depend on it.
fn read_raw(raw: &str, root: &Path) -> (Model, Option<PathBuf>) {
    let mut java_home = None;
    let mut modules: BTreeMap<&str, RawModule> = BTreeMap::new();
    let mut ids: HashMap<(&str, &str), usize> = HashMap::new();
    let mut artifacts: Vec<(&str, &str)> = Vec::new();
    let mut manifest_ids: HashMap<(&str, &str), usize> = HashMap::new();
    let mut lib_manifests: Vec<(&str, &str)> = Vec::new();
    let mut lint_jars: Vec<(&str, &str)> = Vec::new();
    // Per module: its lint.jars, the dependencies it declares on detekt plugins and lint checks,
    // and the external lint-check jars.
    let mut module_lint_jars: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
    let mut module_declared: HashMap<&str, Vec<(String, String, String)>> = HashMap::new();
    let mut module_check_jars: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
    let mut model = Model::default();
    let detekt_of = |m: &mut RawModule, task: &str| -> usize {
        if let Some(i) = m.detekt.iter().position(|d| d.task == task) {
            i
        } else {
            m.detekt.push(super::DetektModel { task: task.to_string(), ..Default::default() });
            m.detekt.len() - 1
        }
    };
    for line in raw.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match (f.first().copied(), f.len()) {
            (Some("jdk"), 2) => java_home = Some(PathBuf::from(f[1])),
            (Some("module"), 3) => {
                modules.entry(f[1]).or_default().dir = rel_path(f[2], root);
            }
            (Some("kind"), 3) => {
                modules.entry(f[1]).or_default().kind = Some(f[2].into());
            }
            (Some("agp"), 3) if !f[2].is_empty() => {
                modules.entry(f[1]).or_default().agp = Some(f[2].into());
            }
            (Some("gradle-plugin"), 2) => {
                modules.entry(f[1]).or_default().gradle_plugin = true;
            }
            (Some("sdk"), n) if n >= 4 => {
                let m = modules.entry(f[1]).or_default();
                if let Ok(v) = f[2].parse() {
                    m.min_sdk = Some(v);
                }
                if let Ok(v) = f[3].parse() {
                    m.target_sdk = Some(v);
                }
                if let Some(Ok(v)) = f.get(4).map(|s| s.parse()) {
                    m.compile_sdk = Some(v);
                }
            }
            (Some("variant-sdk"), n) if n >= 5 => {
                let entry = (f[2].into(), f[3].parse().ok(), f[4].parse().ok());
                let list = &mut modules.entry(f[1]).or_default().variant_sdks;
                if !list.contains(&entry) {
                    list.push(entry);
                }
            }
            (Some("res-config"), 3) => {
                let list = &mut modules.entry(f[1]).or_default().res_configs;
                for v in f[2].split(' ').filter(|s| !s.is_empty()) {
                    if !list.iter().any(|x| x == v) {
                        list.push(v.to_string());
                    }
                }
            }
            (Some("placeholder"), n) if n >= 4 => {
                let p = Placeholder { scope: f[2].into(), name: f[3].into(), value: f.get(4).copied().unwrap_or("").into() };
                let list = &mut modules.entry(f[1]).or_default().placeholders;
                if !list.contains(&p) {
                    list.push(p);
                }
            }
            (Some(which @ ("res-value" | "build-config-field")), n) if n >= 5 => {
                let g = GeneratedField { scope: f[2].into(), kind: f[3].into(), name: f[4].into(), value: f.get(5).copied().unwrap_or("").into() };
                let m = modules.entry(f[1]).or_default();
                let list = if which == "res-value" { &mut m.res_values } else { &mut m.build_config_fields };
                if !list.contains(&g) {
                    list.push(g);
                }
            }
            (Some("lint-flag"), 4) => {
                if let Ok(v) = f[3].parse::<bool>() {
                    let lint = &mut modules.entry(f[1]).or_default().lint;
                    match f[2] {
                        "warningsAsErrors" => lint.warnings_as_errors = Some(v),
                        "ignoreWarnings" => lint.ignore_warnings = Some(v),
                        "checkAllWarnings" => lint.check_all_warnings = Some(v),
                        "ignoreTestSources" => lint.ignore_test_sources = Some(v),
                        "ignoreTestFixturesSources" => lint.ignore_test_fixtures_sources = Some(v),
                        "checkTestSources" => lint.check_test_sources = Some(v),
                        "checkDependencies" => lint.check_dependencies = Some(v),
                        "abortOnError" => lint.abort_on_error = Some(v),
                        "checkReleaseBuilds" => lint.check_release_builds = Some(v),
                        _ => {}
                    }
                }
            }
            (Some("lint-list"), n) if n >= 3 => {
                let ids: Vec<String> = f.get(3).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                let lint = &mut modules.entry(f[1]).or_default().lint;
                match f[2] {
                    "disable" => lint.disable.extend(ids),
                    "enable" => lint.enable.extend(ids),
                    name => lint.add(name, &ids),
                }
            }
            (Some("lint-file"), 4) => {
                let path = rel_path(f[3], root);
                let lint = &mut modules.entry(f[1]).or_default().lint;
                match f[2] {
                    "lintConfig" if !lint.lint_config.contains(&path) => lint.lint_config.push(path),
                    "baseline" => lint.baseline = Some(path),
                    _ => {}
                }
            }
            (Some("vector-support"), 3) => {
                if let Ok(v) = f[2].parse::<bool>() {
                    modules.entry(f[1]).or_default().vector_support_lib = Some(v);
                }
            }
            (Some("desugar"), n) if n >= 3 => {
                if let Ok(v) = f[2].parse::<bool>() {
                    let m = modules.entry(f[1]).or_default();
                    m.desugaring = Some(v);
                    m.desugaring_libs = f.get(3).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                }
            }
            (Some("java-source"), 3) => {
                if let Ok(v) = f[2].parse::<u32>() {
                    modules.entry(f[1]).or_default().java_source = Some(v);
                }
            }
            (Some(record @ ("src-dir" | "jvm-src-dir")), 5) => {
                let sd = super::SourceDir { set: f[2].into(), kind: f[3].into(), path: rel_path(f[4], root) };
                let m = modules.entry(f[1]).or_default();
                let list = if record == "src-dir" { &mut m.source_dirs } else { &mut m.jvm_source_dirs };
                if !list.contains(&sd) {
                    list.push(sd);
                }
            }
            (Some("detekt-config"), 4) => {
                let path = rel_path(f[3], root);
                let m = modules.entry(f[1]).or_default();
                let i = detekt_of(m, f[2]);
                if !m.detekt[i].config.contains(&path) {
                    m.detekt[i].config.push(path);
                }
            }
            (Some("detekt-include"), 4) => {
                let m = modules.entry(f[1]).or_default();
                let i = detekt_of(m, f[2]);
                if !m.detekt[i].includes.iter().any(|s| s == f[3]) {
                    m.detekt[i].includes.push(f[3].into());
                }
            }
            (Some("detekt-exclude"), 4) => {
                let m = modules.entry(f[1]).or_default();
                let i = detekt_of(m, f[2]);
                if !m.detekt[i].excludes.iter().any(|s| s == f[3]) {
                    m.detekt[i].excludes.push(f[3].into());
                }
            }
            (Some("detekt-flag"), 5) => {
                if let Ok(v) = f[4].parse::<bool>() {
                    let m = modules.entry(f[1]).or_default();
                    let i = detekt_of(m, f[2]);
                    match f[3] {
                        "buildUponDefaultConfig" => m.detekt[i].build_upon_default_config = Some(v),
                        "allRules" => m.detekt[i].all_rules = Some(v),
                        "enabled" => m.detekt[i].enabled = Some(v),
                        _ => {}
                    }
                }
            }
            (Some("detekt-ignored-build-type"), 4) => {
                let m = modules.entry(f[1]).or_default();
                let i = detekt_of(m, f[2]);
                if !m.detekt[i].ignored_build_types.iter().any(|s| s == f[3]) {
                    m.detekt[i].ignored_build_types.push(f[3].into());
                }
            }
            (Some("detekt-ignored-flavor"), 4) => {
                let m = modules.entry(f[1]).or_default();
                let i = detekt_of(m, f[2]);
                if !m.detekt[i].ignored_flavors.iter().any(|s| s == f[3]) {
                    m.detekt[i].ignored_flavors.push(f[3].into());
                }
            }
            (Some("detekt-ignored-variant"), 4) => {
                let m = modules.entry(f[1]).or_default();
                let i = detekt_of(m, f[2]);
                if !m.detekt[i].ignored_variants.iter().any(|s| s == f[3]) {
                    m.detekt[i].ignored_variants.push(f[3].into());
                }
            }
            (Some("detekt-baseline"), 4) => {
                let path = rel_path(f[3], root);
                let m = modules.entry(f[1]).or_default();
                let i = detekt_of(m, f[2]);
                m.detekt[i].baseline = Some(path);
            }
            (Some("boot"), 3) => modules.entry(f[1]).or_default().boot.push(f[2].into()),
            (Some("project-dep"), 3) => {
                modules.entry(f[1]).or_default().project_deps.push(f[2].into());
            }
            (Some("test-project-dep"), 3) => {
                modules.entry(f[1]).or_default().test_project_deps.push(f[2].into());
            }
            (Some("classpath-projects"), 3) => {
                modules.entry(f[1]).or_default().classpath_projects.entry(f[2].into()).or_default();
            }
            (Some("classpath-project-dep"), 4) => {
                modules.entry(f[1]).or_default().classpath_projects.entry(f[2].into()).or_default().push(f[3].into());
            }
            (Some("namespace"), 3) if !f[2].is_empty() => modules.entry(f[1]).or_default().namespace = Some(f[2].into()),
            (Some("codegen"), n) if n >= 2 => {
                let what = f.get(2).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string);
                let m = modules.entry(f[1]).or_default();
                let list = m.codegen.get_or_insert_with(Vec::new);
                for w in what {
                    if !list.contains(&w) {
                        list.push(w);
                    }
                }
            }
            (Some("variant-api"), n) if n >= 2 => {
                let what = f.get(2).copied().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
                modules.entry(f[1]).or_default().variant_api = Some(what);
            }
            (Some("config"), 3) => {
                modules.entry(f[1]).or_default().classpaths.entry(f[2].into()).or_default();
            }
            (Some("artifact"), 5) => {
                let next = artifacts.len();
                let id = *ids.entry((f[3], f[4])).or_insert(next);
                if id == next {
                    artifacts.push((f[3], f[4]));
                }
                modules.entry(f[1]).or_default().classpaths.entry(f[2].into()).or_default().push(id);
            }
            (Some("manifest-config"), 3) => {
                modules.entry(f[1]).or_default().manifests.entry(f[2].into()).or_default();
            }
            (Some("manifest"), 5) => {
                let next = lib_manifests.len();
                let id = *manifest_ids.entry((f[3], f[4])).or_insert(next);
                if id == next {
                    lib_manifests.push((f[3], f[4]));
                }
                modules.entry(f[1]).or_default().manifests.entry(f[2].into()).or_default().push(id);
            }
            (Some("lint-jar"), 5) => {
                lint_jars.push((f[3], f[4]));
                module_lint_jars.entry(f[1]).or_default().push((f[3], f[4]));
            }
            (Some("declared-dep"), 5) => {
                let d = (f[2].to_string(), f[3].to_string(), f[4].to_string());
                let list = module_declared.entry(f[1]).or_default();
                if !list.contains(&d) {
                    list.push(d);
                }
            }
            (Some("lint-checks-jar"), 5) => {
                let list = module_check_jars.entry(f[1]).or_default();
                if !list.contains(&(f[3], f[4])) {
                    list.push((f[3], f[4]));
                }
            }
            (Some("error"), n) if n >= 3 => model.failed.push((format!("{} {}", f[1], f[2]), failure_message(f.get(3).copied().unwrap_or("")))),
            _ => {}
        }
    }
    // Numbered by name, so that two runs of the same build write the same file.
    let mut order: Vec<usize> = (0..artifacts.len()).collect();
    order.sort_by_key(|&i| artifacts[i]);
    let mut number = vec![0; order.len()];
    for (new, &old) in order.iter().enumerate() {
        number[old] = new;
    }
    model.artifacts = order.iter().map(|&i| Artifact { coordinates: artifacts[i].0.into(), path: artifacts[i].1.into() }).collect();

    let mut m_order: Vec<usize> = (0..lib_manifests.len()).collect();
    m_order.sort_by_key(|&i| lib_manifests[i]);
    let mut m_number = vec![0; m_order.len()];
    for (new, &old) in m_order.iter().enumerate() {
        m_number[old] = new;
    }
    model.lib_manifests = m_order.iter().map(|&i| Artifact { coordinates: lib_manifests[i].0.into(), path: lib_manifests[i].1.into() }).collect();

    lint_jars.sort();
    lint_jars.dedup();
    model.lint_jars = lint_jars.into_iter().map(|(c, p)| Artifact { coordinates: c.into(), path: p.into() }).collect();

    model.modules = modules
        .into_iter()
        .map(|(path, mut m)| {
            m.project_deps.sort();
            m.project_deps.dedup();
            // Those the module's own classpaths have are not the tests' alone.
            m.test_project_deps.sort();
            m.test_project_deps.dedup();
            m.test_project_deps.retain(|d| m.project_deps.binary_search(d).is_err());
            Module {
                path: path.into(),
                dir: m.dir,
                kind: m.kind,
                agp: m.agp,
                gradle_plugin: m.gradle_plugin,
                min_sdk: m.min_sdk,
                target_sdk: m.target_sdk,
                compile_sdk: m.compile_sdk,
                variant_sdks: m.variant_sdks,
                res_configs: m.res_configs,
                boot: m.boot,
                project_deps: m.project_deps,
                test_project_deps: m.test_project_deps,
                classpaths: m.classpaths.into_iter().map(|(n, ids)| (n, ids.into_iter().map(|i| number[i]).collect())).collect(),
                classpath_projects: m
                    .classpath_projects
                    .into_iter()
                    .map(|(n, mut deps)| {
                        deps.sort();
                        deps.dedup();
                        (n, deps)
                    })
                    .collect(),
                namespace: m.namespace,
                codegen: m.codegen.map(|mut w| {
                    w.sort();
                    w
                }),
                variant_api: m.variant_api,
                manifests: m.manifests.into_iter().map(|(n, ids)| (n, ids.into_iter().map(|i| m_number[i]).collect())).collect(),
                placeholders: m.placeholders,
                res_values: m.res_values,
                build_config_fields: m.build_config_fields,
                lint: m.lint,
                vector_support_lib: m.vector_support_lib,
                desugaring: m.desugaring,
                desugaring_libs: m.desugaring_libs,
                java_source: m.java_source,
                source_dirs: m.source_dirs,
                jvm_source_dirs: m.jvm_source_dirs,
                detekt: m.detekt,
                ..Module::default()
            }
        })
        .collect();
    // A module whose runtime classpaths were asked for has its lint.jars said, none included.
    for md in &mut model.modules {
        let path = md.path.as_str();
        if !md.manifests.is_empty() || module_lint_jars.contains_key(path) {
            let mut ids: Vec<usize> = module_lint_jars
                .get(path)
                .into_iter()
                .flatten()
                .filter_map(|(c, p)| model.lint_jars.iter().position(|a| a.coordinates == *c && a.path == Path::new(p)))
                .collect();
            ids.sort_unstable();
            ids.dedup();
            md.lint_jars = Some(ids);
        }
        md.declared = module_declared.remove(path).unwrap_or_default();
        md.lint_check_jars = module_check_jars.remove(path).unwrap_or_default().into_iter().map(|(c, p)| Artifact { coordinates: c.into(), path: p.into() }).collect();
    }
    model.failed.sort();
    model.failed.dedup();
    (model, java_home)
}

/// Write `model` to `target`, its paths portable: under this environment's homes, or `root`.
fn write_model(target: &Path, model: &Model, root: &Path) -> Result<(), String> {
    let homes = super::portable::Homes::from_env().with_root(root);
    let dir = target.parent().expect("the model file is in a directory");
    let fail = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    std::fs::create_dir_all(dir).map_err(|e| fail(dir, e))?;
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        std::fs::write(&ignore, "*\n").map_err(|e| fail(&ignore, e))?;
    }
    // Written beside it and renamed: a `check` meanwhile reads the old model or the new one.
    let partial = dir.join(format!("model.{}.tmp", std::process::id()));
    std::fs::write(&partial, model.write_with(&homes)).map_err(|e| fail(&partial, e))?;
    std::fs::rename(&partial, target).map_err(|e| fail(target, e))
}

#[cfg(test)]
mod tests {
    /// Without the configuration cache, Gradle refuses to read a `resolvedArtifacts.map(...)`
    /// provider before the tasks that build the configuration's own files ran (a test classpath
    /// holds its module's classes), and every module of a KMP or JVM build failed. Artifacts are
    /// read through a plain provider instead. (Five views: lint-checks jars, compile jars or AARs,
    /// #186's directories of classes, manifests, lint.jars.)
    #[test]
    fn artifacts_are_not_read_through_a_provider_that_waits_for_tasks() {
        assert!(!super::INIT_SCRIPT.contains(".resolvedArtifacts.map(new"));
        assert_eq!(super::INIT_SCRIPT.matches("artifactLines(").count(), 5);
    }

    /// #186: the project modules on each compile classpath, the namespace and what generates code
    /// are read per module; a module the script said nothing of has them unknown (`None`, no
    /// configuration), and one with no generator has an empty list.
    #[test]
    fn classpath_projects_namespace_and_codegen_are_read() {
        use super::read_raw;
        use std::path::Path;
        let raw = "module\t:app\t/p/app\n\
                   config\t:app\tdebugCompileClasspath\n\
                   classpath-projects\t:app\tdebugCompileClasspath\n\
                   classpath-project-dep\t:app\tdebugCompileClasspath\t:lib\n\
                   classpath-project-dep\t:app\tdebugCompileClasspath\t:core\n\
                   classpath-project-dep\t:app\tdebugCompileClasspath\t:lib\n\
                   classpath-projects\t:app\treleaseCompileClasspath\n\
                   namespace\t:app\tcom.example.app\n\
                   codegen\t:app\tksp\n\
                   codegen\t:app\tdataBinding kapt\n\
                   codegen\t:app\tksp\n\
                   variant-api\t:app\tmanifest sdk\n\
                   module\t:lib\t/p/lib\n\
                   codegen\t:lib\t\n\
                   variant-api\t:lib\t\n\
                   namespace\t:lib\t\n\
                   module\t:old\t/p/old\n";
        let model = read_raw(raw, Path::new("/p")).0;
        let m = |path: &str| model.modules.iter().find(|m| m.path == path).unwrap();
        assert_eq!(m(":app").classpath_projects, vec![("debugCompileClasspath".to_string(), vec![":core".to_string(), ":lib".to_string()]), ("releaseCompileClasspath".to_string(), Vec::new())]);
        assert_eq!(m(":app").namespace.as_deref(), Some("com.example.app"));
        assert_eq!(m(":app").codegen, Some(vec!["dataBinding".to_string(), "kapt".to_string(), "ksp".to_string()]));
        assert_eq!((m(":lib").codegen.clone(), m(":lib").namespace.clone()), (Some(Vec::new()), None));
        assert_eq!((m(":app").variant_api.clone(), m(":lib").variant_api.clone(), m(":old").variant_api.clone()), (Some(vec!["manifest".to_string(), "sdk".to_string()]), Some(Vec::new()), None));
        assert_eq!((m(":old").codegen.clone(), m(":old").classpath_projects.len()), (None, 0));
        // The init script writes the lines it is read for.
        for line in ["\"classpath-projects\"", "\"classpath-project-dep\"", "\"namespace\"", "\"codegen\"", "\"variant-api\""] {
            assert!(super::INIT_SCRIPT.contains(line), "{line}");
        }
    }

    /// `--only-stale`: the modules resolved again replace theirs, and the model is the one a full
    /// run would have written.
    #[test]
    fn resolving_some_modules_again_merges_into_the_model() {
        use super::{merge, read_raw};
        use std::path::Path;
        let app = "jdk\t/jdk\n\
                   module\t:app\t/p/app\n\
                   agp\t:app\t9.3.2\n\
                   project-dep\t:app\t:lib\n\
                   config\t:app\tdebugCompileClasspath\n\
                   artifact\t:app\tdebugCompileClasspath\tm:m:1\t/c/m.jar\n\
                   artifact\t:app\tdebugCompileClasspath\ta:a:1\t/c/a.jar\n\
                   manifest-config\t:app\tdebugRuntimeClasspath\n\
                   manifest\t:app\tdebugRuntimeClasspath\tx:core:1\t/c/core/AndroidManifest.xml\n\
                   lint-jar\t:app\tdebugRuntimeClasspath\tx:lint:1\t/c/lint.jar\n\
                   error\t:app\treleaseCompileClasspath: q:q:1\tnot found\n";
        let lib_then = "jdk\t/jdk\n\
                        module\t:lib\t/p/lib\n\
                        agp\t:lib\t9.1.0\n\
                        config\t:lib\tcompileClasspath\n\
                        artifact\t:lib\tcompileClasspath\ta:a:1\t/c/a.jar\n\
                        artifact\t:lib\tcompileClasspath\tb:b:1\t/c/b.jar\n\
                        manifest-config\t:lib\truntimeClasspath\n\
                        lint-jar\t:lib\truntimeClasspath\told:lint:1\t/c/old-lint.jar\n\
                        error\t:lib\tcompileClasspath: r:r:1\tnot found\n";
        let lib_now = "jdk\t/jdk\n\
                       module\t:lib\t/p/lib\n\
                       agp\t:lib\t9.3.2\n\
                       config\t:lib\tcompileClasspath\n\
                       artifact\t:lib\tcompileClasspath\tb:b:2\t/c/b2.jar\n\
                       artifact\t:lib\tcompileClasspath\t0:first:1\t/c/0.jar\n\
                       manifest-config\t:lib\truntimeClasspath\n\
                       lint-jar\t:lib\truntimeClasspath\tx:lint:1\t/c/lint.jar\n";
        let other = "jdk\t/jdk\n\
                     module\t:other\t/p/other\n\
                     config\t:other\tcompileClasspath\n\
                     artifact\t:other\tcompileClasspath\tz:z:1\t/c/z.jar\n";
        let root = Path::new("/p");
        let old = read_raw(&[app, lib_then, other].concat(), root).0;
        let merged = merge(old, read_raw(lib_now, root).0, &[":lib".to_string()]);
        let full = read_raw(&[app, lib_now, other].concat(), root).0;
        assert_eq!(merged, full);
        assert_eq!(merged.artifacts.iter().map(|a| a.coordinates.as_str()).collect::<Vec<_>>(), ["0:first:1", "a:a:1", "b:b:2", "m:m:1", "z:z:1"]);
        assert_eq!(merged.lint_jars.iter().map(|a| a.coordinates.as_str()).collect::<Vec<_>>(), ["x:lint:1"]);
        assert_eq!(merged.failed.len(), 1);
        // The module resolved again has its AGP version from the new run.
        assert_eq!(merged.modules.iter().map(|m| m.agp.as_deref()).collect::<Vec<_>>(), [Some("9.3.2"), Some("9.3.2"), None]);

        // A module resolved again that now resolves nothing is left out; the rest stay.
        let old = read_raw(&[app, lib_then, other].concat(), root).0;
        let mut merged = merge(old, read_raw("", root).0, &[":lib".to_string()]);
        assert_eq!(merged, read_raw(&[app, other].concat(), root).0);
        merged.key = "0123456789abcdef0123456789abcdef".into();
        // The model written and read back is the same.
        assert_eq!(super::Model::parse(&merged.write()).unwrap().modules, merged.modules);
    }

    /// #187: a module whose task wrote nothing is a `failed` record; the summary groups what
    /// failed by module, with the root cause of each, and says which have no lint.jars recorded.
    #[test]
    fn missing_and_failed_modules_are_summed_up_by_module() {
        use super::{incomplete_summary, note_missing, read_raw};
        let dir = std::env::temp_dir().join(format!("greenlight-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = "module\t:app\t/p/app\n\
                   kind\t:app\tapp\n\
                   config\t:app\tdebugCompileClasspath\n\
                   manifest-config\t:app\tdebugRuntimeClasspath\n\
                   module\t:inc:bad\t/p/inc/bad\n\
                   kind\t:inc:bad\tlib\n\
                   config\t:inc:bad\tdebugCompileClasspath\n\
                   error\t:inc:bad\tdebugRuntimeClasspath\tCould not resolve all dependencies for configuration ':inc:bad:debugRuntimeClasspath'.; caused by: Problems writing to Binary store in /t/gradle1.bin (exist: true); caused by: java.nio.channels.ClosedByInterruptException\n\
                   error\t:inc:bad\tdebugCompileClasspath: g:absent:1\tCould not find g:absent:1.\n";
        let root = Path::new("/p");
        let (mut model, _) = read_raw(raw, root);
        // No `_projects.txt` (a configuration cache hit): nothing known, nothing said.
        note_missing(&mut model, &dir);
        assert_eq!(model.failed.len(), 2);
        std::fs::write(dir.join("_projects.txt"), ":inc:bad\n:app\n:inc:lib\n:inc:lib\n").unwrap();
        note_missing(&mut model, &dir);
        assert_eq!(model.failed[2], (":inc:lib greenlightModel".to_string(), super::MISSING.to_string()));
        assert_eq!(model.failed.len(), 3);
        assert_eq!(model.incomplete_modules(), [":inc:bad", ":inc:lib"]);
        assert_eq!(
            incomplete_summary(&model, true),
            "greenlight: warning: 2 of 3 modules are incomplete (what Gradle could not resolve, or nothing at all):\n  \
             :inc:bad\n    \
             debugCompileClasspath: g:absent:1: Could not find g:absent:1.\n    \
             debugRuntimeClasspath: Could not resolve all dependencies for configuration ':inc:bad:debugRuntimeClasspath'. … caused by: java.nio.channels.ClosedByInterruptException\n  \
             :inc:lib\n    \
             greenlightModel: the task did not run, or wrote nothing; Gradle's output says why\n  \
             no lint.jars recorded for 2 of them: :inc:bad, :inc:lib\n"
        );
        // --no-manifests: no lint.jar is recorded anywhere, and that is not said.
        assert!(!incomplete_summary(&model, false).contains("lint.jars"));
        // The build's own failures apart; past the caps, counts and where the rest is.
        model.failed.push(("java.base".into(), "no jmods/java.base.jmod or rt.jar in the JDK /no/jdk".into()));
        for i in 0..12 {
            model.failed.push((format!(":m{i:02} compileClasspath"), "boom".into()));
            model.failed.push((format!(":m{i:02} testCompileClasspath"), "boom".into()));
        }
        for c in ["a", "b", "c"] {
            model.failed.push((format!(":inc:lib {c}CompileClasspath"), "boom".into()));
        }
        model.failed.sort();
        let s = incomplete_summary(&model, true);
        assert!(s.starts_with("greenlight: warning: 14 of 15 modules are incomplete"), "{s}");
        assert!(s.contains("    … and 1 more\n") && s.contains("  … and 4 more modules\n"), "{s}");
        assert!(s.contains("greenlight: warning: 1 thing could not be resolved for the build as a whole:\n  java.base: no jmods"), "{s}");
        assert!(s.ends_with("  (all of it, in full: the `failed` lines of the model)\n"), "{s}");
        assert_eq!(incomplete_summary(&Model::default(), true), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `--only-stale`: a module resolved again whose task now writes nothing is said to be
    /// missing, and its old part is gone; what failed in it before is not said again.
    #[test]
    fn a_module_missing_when_resolved_again_is_said_to_be() {
        use super::{merge, read_raw};
        let root = Path::new("/p");
        let old = "module\t:app\t/p/app\nconfig\t:app\tcompileClasspath\n\
                   module\t:lib\t/p/lib\nconfig\t:lib\tcompileClasspath\nerror\t:lib\tcompileClasspath\tboom\n";
        let mut new = read_raw("", root).0;
        new.failed.push((":lib greenlightModel".into(), super::MISSING.into()));
        let merged = merge(read_raw(old, root).0, new, &[":lib".to_string()]);
        assert_eq!(merged.modules.iter().map(|m| m.path.as_str()).collect::<Vec<_>>(), [":app"]);
        assert_eq!(merged.failed, [(":lib greenlightModel".to_string(), super::MISSING.to_string())]);
    }

    #[test]
    fn the_timing_line_says_how_long_each_phase_took() {
        let dir = std::env::temp_dir().join(format!("greenlight-timing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let at = |ms: u64| std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms);
        let raw = "module\t:a\t/a\ntiming\tresolve\t10000\t13000\ntiming\tresolve\t11000\t15000\n";
        // Under the configuration cache no hook ran.
        let t = super::Timing::read(&dir, raw);
        assert_eq!(t.tasks, [(10000, 13000), (11000, 15000)]);
        assert_eq!(t.line(at(1000), at(15500)).unwrap(), "Gradle started and loaded the configuration cache in 9.0 s, resolved in 5.0 s (7.0 s summed over 2 tasks), finished in 0.5 s");
        std::fs::write(dir.join("_timing.txt"), "init\t3000\nhook\t8000\t8500\ninit\t3200\nhook\t8600\t9100\n").unwrap();
        let t = super::Timing::read(&dir, raw);
        assert_eq!(t.line(at(1000), at(15500)).unwrap(), "Gradle started in 2.0 s, configured in 7.0 s (greenlight's hook 1.0 s), resolved in 5.0 s (7.0 s summed over 2 tasks), finished in 0.5 s");
        assert_eq!(super::Timing::read(&dir, "").line(at(0), at(1)), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn timing_details_report_expensive_projects_duplication_and_cc_fallback() {
        let dir = std::env::temp_dir().join(format!("greenlight-timing-details-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("_timing.txt"),
            "init\t1000\nhook\t2000\t2400\nproject-hook\t:app\t120\t3\t1\t4\nproject-hook\t:core\t40\t2\t1\t2\n",
        )
        .unwrap();
        let raw = "timing\tresolve\t5000\t7500\n\
                   timing-detail\t:app\t5000\t7500\t4\t5\t120\t1\n\
                   timing\tresolve\t5200\t5800\n\
                   timing-detail\t:core\t5200\t5800\t3\t3\t60\t2\n";
        let t = super::Timing::read(&dir, raw);
        let details = t.details(30, Some(12_400));
        assert_eq!(details.len(), 3, "{details:?}");
        assert_eq!(details[0], "configuration-cache fallback: spent 12.4 s before retrying with --no-configuration-cache");
        assert!(details[1].contains("8 views across 7 configs, 180 records for 30 unique artifacts (6.0x across configs)"), "{}", details[1]);
        assert!(details[1].contains("skipped 3 empty views and 6 filtered configs"), "{}", details[1]);
        assert_eq!(details[2], "slowest projects: :app 2.5 s (4 configs, 5 views), :core 0.6 s (3 configs, 3 views)");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn targeted_stale_tasks_only_targets_existing_root_build_subprojects() {
        let dir = std::env::temp_dir().join(format!("greenlight-targeted-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::create_dir_all(dir.join("inc/core")).unwrap();
        std::fs::write(dir.join("inc/settings.gradle.kts"), "rootProject.name = \"inc\"\n").unwrap();
        let model = Model {
            modules: vec![
                Module { path: ":app".into(), dir: "app".into(), ..Default::default() },
                Module { path: ":lib".into(), dir: "lib".into(), ..Default::default() },
                Module { path: ":inc:core".into(), dir: "inc/core".into(), ..Default::default() },
                Module { path: ":gone".into(), dir: "gone".into(), ..Default::default() },
            ],
            ..Default::default()
        };
        assert_eq!(
            targeted_stale_tasks(&dir, &model, &[":app".into()]),
            Some(vec![":app:greenlightModel".into()])
        );
        assert_eq!(
            targeted_stale_tasks(&dir, &model, &[":inc:core".into()]),
            None,
            "included build module must fall back to root greenlightModel"
        );
        assert_eq!(
            targeted_stale_tasks(&dir, &model, &[":gone".into()]),
            None,
            "removed module directory must fall back"
        );
        assert_eq!(
            targeted_stale_tasks(&dir, &model, &[":app".into(), ":lib".into(), ":inc:core".into(), ":gone".into()]),
            None,
            "all modules stale should use bare task"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    use super::*;

    /// A bundle holds the model's libraries under their placeholders, and a model read from it
    /// (`check --libraries`) finds them there from any other directory, and nowhere else: not
    /// under the writer's directories when the bundle lacks one.
    #[test]
    fn a_bundle_holds_the_libraries_and_is_read_from_anywhere() {
        use super::super::portable::Homes;
        let dir = std::env::temp_dir().join(format!("greenlight-model-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = |rel: &str, text: &str| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, text).unwrap();
            p
        };
        let jar = file("gradle/caches/a.jar", "jar");
        let jmod = file("jdk/jmods/java.base.jmod", "jmod");
        file("jdk/release", "JAVA_VERSION=\"21.0.2\"\n");
        let outside = file("elsewhere/b.jar", "b");
        let root = dir.join("project");
        let d = |rel: &str| dir.join(rel).to_string_lossy().into_owned();
        let (gradle, jdk) = (d("gradle"), d("jdk"));
        let homes = Homes::from_lookup(|n| match n {
            "GRADLE_USER_HOME" => Some(gradle.clone()),
            "JAVA_HOME" => Some(jdk.clone()),
            _ => None,
        }, cfg!(windows))
        .with_root(&root);
        let m = Model {
            key: "k".into(),
            jdk: Some(jmod.clone()),
            jdk_release: Some("21.0.2".into()),
            artifacts: vec![Artifact { coordinates: "g:a:1".into(), path: jar.clone() }, Artifact { coordinates: "g:b:1".into(), path: outside }],
            ..Model::default()
        };
        let text = m.write_with(&homes);
        std::fs::create_dir_all(root.join(".greenlight")).unwrap();
        std::fs::write(root.join(MODEL_FILE), &text).unwrap();
        let bundle = dir.join("bundle");
        bundle_with(&root, &bundle, &homes, true).unwrap();
        assert!(bundle.join("GRADLE_USER_HOME/caches/a.jar").is_file());
        assert!(bundle.join("JAVA_HOME/jmods/java.base.jmod").is_file() && bundle.join("JAVA_HOME/release").is_file());
        // Moved, and read: the bundle's copies, wherever it is.
        let moved = dir.join("moved");
        std::fs::rename(&bundle, &moved).unwrap();
        let read = Model::parse_bundled(&text, &Homes::bundle(&moved)).unwrap();
        assert_eq!(read.artifacts[0].path, moved.join("GRADLE_USER_HOME").join("caches").join("a.jar"));
        assert!(read.artifacts[0].path.is_file() && read.jdk.as_deref().is_some_and(Path::is_file));
        // A bundle without the jar: gone, though the writer's directory has it.
        std::fs::remove_file(moved.join("GRADLE_USER_HOME/caches/a.jar")).unwrap();
        let read = Model::parse_bundled(&text, &Homes::bundle(&moved)).unwrap();
        assert!(!read.artifacts[0].path.is_file(), "{:?}", read.artifacts[0].path);
        assert!(Model::parse_with(&text, &Homes::bundle(&moved)).unwrap().artifacts[0].path.is_file());
        // A library file gone from disk: no bundle.
        std::fs::remove_file(&jar).unwrap();
        assert!(bundle_with(&root, &dir.join("again"), &homes, true).unwrap_err().contains("1 of the model's library files are not on disk"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gradle_output_becomes_a_model() {
        let raw = "jdk\t/jdk\n\
                   module\t:lib\t/p/lib\n\
                   kind\t:lib\tlib\n\
                   sdk\t:lib\t24\t\n\
                   config\t:lib\tcompileClasspath\n\
                   artifact\t:lib\tcompileClasspath\tz:z:1\t/c/z.jar\n\
                   artifact\t:lib\tcompileClasspath\ta:a:1\t/c/a.jar\n\
                   jdk\t/jdk\n\
                   module\t:\t/p\n\
                   module\t:app\t/p/app\n\
                   kind\t:app\tapp\n\
                   sdk\t:app\t24\t35\n\
                   boot\t:app\t/sdk/platforms/android-36/android.jar\n\
                   project-dep\t:app\t:lib\n\
                   project-dep\t:app\t:lib\n\
                   test-project-dep\t:app\t:lib\n\
                   test-project-dep\t:app\t:testing\n\
                   config\t:app\tdebugCompileClasspath\n\
                   artifact\t:app\tdebugCompileClasspath\ta:a:1\t/c/a.jar\n\
                   config\t:app\treleaseCompileClasspath\n\
                   manifest-config\t:app\tdebugRuntimeClasspath\n\
                   manifest\t:app\tdebugRuntimeClasspath\tandroidx.core:core:1.13.0\t/c/core/AndroidManifest.xml\n\
                   error\t:app\treleaseCompileClasspath: x:y:1\tnot found\n\
                   a line cut short";
        let (m, home) = read_raw(raw, Path::new("/p"));
        assert_eq!(home, Some(PathBuf::from("/jdk")));
        assert_eq!(m.artifacts.iter().map(|a| a.coordinates.as_str()).collect::<Vec<_>>(), ["a:a:1", "z:z:1"]);
        assert_eq!(m.lib_manifests.iter().map(|a| a.coordinates.as_str()).collect::<Vec<_>>(), ["androidx.core:core:1.13.0"]);
        assert_eq!(m.modules.iter().map(|m| (m.path.as_str(), m.dir.as_str())).collect::<Vec<_>>(), [(":", "."), (":app", "app"), (":lib", "lib")]);
        assert_eq!(m.modules[1].kind.as_deref(), Some("app"));
        assert_eq!(m.modules[1].min_sdk, Some(24));
        assert_eq!(m.modules[1].target_sdk, Some(35));
        assert_eq!(m.modules[1].project_deps, vec![":lib"]);
        assert_eq!(m.modules[1].test_project_deps, vec![":testing"]);
        assert_eq!(m.modules[1].boot.len(), 1);
        assert_eq!(m.modules[1].classpaths, [("debugCompileClasspath".to_string(), vec![0]), ("releaseCompileClasspath".to_string(), vec![])]);
        assert_eq!(m.modules[1].manifests, [("debugRuntimeClasspath".to_string(), vec![0])]);
        assert_eq!(m.modules[2].kind.as_deref(), Some("lib"));
        assert_eq!(m.modules[2].min_sdk, Some(24));
        assert_eq!(m.modules[2].target_sdk, None);
        assert_eq!(m.modules[2].classpaths, [("compileClasspath".to_string(), vec![1, 0])]);
        assert_eq!(m.failed, [(":app releaseCompileClasspath: x:y:1".to_string(), "not found".to_string())]);
    }

    #[test]
    fn placeholders_res_values_and_build_config_fields_are_kept_per_scope() {
        let raw = "module\t:app\t/p/app\n\
                   placeholder\t:app\tdefaultConfig\tauthority\tcom.example\n\
                   placeholder\t:app\tflavor:paid\tauthority\tcom.example.paid\n\
                   placeholder\t:app\tbuildType:debug\tblank\t\n\
                   placeholder\t:app\tdefaultConfig\tauthority\tcom.example\n\
                   res-value\t:app\tdefaultConfig\tstring\thost\texample.com\n\
                   res-value\t:app\tflavor:paid\tstring\thost\tpaid.example.com\n\
                   build-config-field\t:app\tdefaultConfig\tString\tHOST\t\"example.com\"\n\
                   build-config-field\t:app\tbuildType:release\tboolean\tVERBOSE\tfalse\n\
                   placeholder\t:app\ttoo-short";
        let (m, _) = read_raw(raw, Path::new("/p"));
        let app = &m.modules[0];
        // In the order given, each once; an empty value stays.
        assert_eq!(app.placeholders.len(), 3);
        assert_eq!(app.placeholder("authority"), Some("com.example"));
        assert_eq!(app.placeholders_named("authority").map(|p| p.scope.as_str()).collect::<Vec<_>>(), ["defaultConfig", "flavor:paid"]);
        assert_eq!(app.placeholders[2], Placeholder { scope: "buildType:debug".into(), name: "blank".into(), value: String::new() });
        assert_eq!(app.placeholder("blank"), None);
        assert_eq!(app.res_values_named("host").map(|g| g.value.as_str()).collect::<Vec<_>>(), ["example.com", "paid.example.com"]);
        assert_eq!(app.build_config_fields_named("HOST").next().map(|g| (g.kind.as_str(), g.value.as_str())), Some(("String", "\"example.com\"")));
        assert_eq!(app.build_config_fields.len(), 2);
        // They survive the model file.
        let again = Model::parse(&Model { key: "k".into(), ..m }.write()).unwrap();
        assert_eq!(again.modules[0].placeholders.len(), 3);
        assert_eq!(again.modules[0].res_values.len(), 2);
        assert_eq!(again.modules[0].build_config_fields[1].scope, "buildType:release");
    }

    #[test]
    fn rerun_words_are_quoted_for_a_shell() {
        assert_eq!(quote("-Dgreenlight.out=/tmp/a.tsv"), "-Dgreenlight.out=/tmp/a.tsv");
        assert_eq!(quote("/My Projects/it's"), "'/My Projects/it'\\''s'");
    }

    #[test]
    fn find_wrapper_walks_ancestors_and_honors_explicit_path() {
        let base = std::env::temp_dir().join(format!("greenlight-gradlew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let name = if cfg!(windows) { "gradlew.bat" } else { "gradlew" };
        let sub = base.join("composite/sub");
        let other = base.join("other");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let root_gw = base.join(name);
        let custom_gw = other.join("custom-gw");
        std::fs::write(&root_gw, "#!/bin/sh\n").unwrap();
        std::fs::write(&custom_gw, "#!/bin/sh\n").unwrap();

        assert_eq!(find_wrapper(&sub, None).unwrap(), root_gw);
        assert_eq!(find_wrapper(&sub, Some(&custom_gw)).unwrap(), custom_gw.canonicalize().map(crate::paths::plain).unwrap());
        let err = find_wrapper(&sub, Some(Path::new("missing-gw"))).unwrap_err();
        assert!(err.contains("Gradle wrapper not found"), "{err}");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn read_raw_parses_the_desugar_record() {
        // As the init script writes it: the libraries joined by spaces, an empty field for none.
        let raw = "module\t:app\t/p/app\nmodule\t:lib\t/p/lib\ndesugar\t:app\ttrue\tcom.android.tools:desugar_jdk_libs_nio:2.1.5\ndesugar\t:lib\tfalse\t\n";
        let (m, _) = read_raw(raw, Path::new("/p"));
        let by = |p: &str| m.modules.iter().find(|x| x.path == p).unwrap();
        assert_eq!(by(":app").desugaring, Some(true));
        assert_eq!(by(":app").desugaring_libs, vec!["com.android.tools:desugar_jdk_libs_nio:2.1.5"]);
        assert_eq!(by(":lib").desugaring, Some(false));
        assert!(by(":lib").desugaring_libs.is_empty());
    }

    #[test]
    fn read_raw_parses_the_java_source_record() {
        let raw = "module\t:app\t/p/app\nmodule\t:lib\t/p/lib\njava-source\t:app\t17\njava-source\t:lib\t\n";
        let (m, _) = read_raw(raw, Path::new("/p"));
        let by = |p: &str| m.modules.iter().find(|x| x.path == p).unwrap().java_source;
        assert_eq!((by(":app"), by(":lib")), (Some(17), None));
    }

    #[test]
    fn read_raw_parses_the_agp_record() {
        // A module the record names before its `module` record is the same module; an empty
        // version is no version.
        let raw = "agp\t:app\t9.3.2\nmodule\t:app\t/p/app\nmodule\t:lib\t/p/lib\nagp\t:lib\t\nmodule\t:jvm\t/p/jvm\nagp\t:jvm\t9.6.0-alpha02\n";
        let (m, _) = read_raw(raw, Path::new("/p"));
        let by = |p: &str| m.modules.iter().find(|x| x.path == p).unwrap();
        assert_eq!(by(":app").agp.as_deref(), Some("9.3.2"));
        assert_eq!(by(":lib").agp, None);
        assert_eq!(by(":jvm").agp.as_deref(), Some("9.6.0-alpha02"));
    }

    #[test]
    fn read_raw_parses_the_gradle_plugin_record() {
        let raw = "module\t:app\t/p/app\nmodule\t:plugins\t/p/plugins\ngradle-plugin\t:plugins\n";
        let (m, _) = read_raw(raw, Path::new("/p"));
        assert_eq!(m.modules.iter().map(|x| (x.path.as_str(), x.gradle_plugin)).collect::<Vec<_>>(), [(":app", false), (":plugins", true)]);
    }

    #[test]
    fn read_raw_parses_lint_vector_source_dirs_and_detekt_records() {
        let raw = "\
module\t:app\t/p/app
lint-flag\t:app\twarningsAsErrors\ttrue
lint-flag\t:app\tcheckDependencies\ttrue
lint-list\t:app\tdisable\tHardcodedText IconLocation
lint-list\t:app\tfatal\tMissingPermission
lint-file\t:app\tlintConfig\t/p/app/lint.xml
lint-file\t:app\tbaseline\t/p/app/lint-baseline.xml
vector-support\t:app\ttrue
src-dir\t:app\tmain\tres\t/p/app/custom-res
src-dir\t:app\tmain\tmanifest\t/p/app/CustomManifest.xml
src-dir\t:app\ttest\tjava\t/p/app/custom-tests
detekt-config\t:app\textension\t/p/config/detekt.yml
detekt-include\t:app\textension\t**/*.kt
detekt-exclude\t:app\textension\t**/generated/**
detekt-flag\t:app\textension\tbuildUponDefaultConfig\ttrue
detekt-flag\t:app\textension\tallRules\tfalse
detekt-baseline\t:app\textension\t/p/app/detekt-baseline.xml
project-dep\t:app\t:shared:core
";
        let (m, _) = read_raw(raw, Path::new("/p"));
        let app = &m.modules[0];
        assert_eq!(app.lint.warnings_as_errors, Some(true));
        assert_eq!(app.lint.check_dependencies, Some(true));
        assert_eq!(app.lint.disable, vec!["HardcodedText", "IconLocation"]);
        assert_eq!(app.lint.fatal, vec!["MissingPermission"]);
        assert_eq!(app.lint.lint_config, vec!["app/lint.xml"]);
        assert_eq!(app.lint.baseline.as_deref(), Some("app/lint-baseline.xml"));
        assert_eq!(app.vector_support_lib, Some(true));
        assert_eq!(app.source_dirs.len(), 3);
        assert_eq!(app.source_dirs[0], super::super::SourceDir { set: "main".into(), kind: "res".into(), path: "app/custom-res".into() });
        assert_eq!(app.source_dirs[1], super::super::SourceDir { set: "main".into(), kind: "manifest".into(), path: "app/CustomManifest.xml".into() });
        assert_eq!(app.source_dirs[2], super::super::SourceDir { set: "test".into(), kind: "java".into(), path: "app/custom-tests".into() });
        assert_eq!(app.detekt.len(), 1);
        assert_eq!(app.detekt[0].config, vec!["config/detekt.yml"]);
        assert_eq!(app.detekt[0].includes, vec!["**/*.kt"]);
        assert_eq!(app.detekt[0].excludes, vec!["**/generated/**"]);
        assert_eq!(app.detekt[0].build_upon_default_config, Some(true));
        assert_eq!(app.detekt[0].all_rules, Some(false));
        assert_eq!(app.detekt[0].baseline.as_deref(), Some("app/detekt-baseline.xml"));
        assert_eq!(app.project_deps, vec![":shared:core"]);
    }

    #[test]
    fn read_raw_parses_lint_jars_and_detekt_enabled_and_ignored_variants() {
        let raw = "\
module\t:app\t/p/app
detekt-flag\t:app\tdetekt\tenabled\tfalse
detekt-flag\t:app\tdetektDebug\tenabled\ttrue
detekt-config\t:app\tdetektDebug\t/p/detekt.yml
detekt-ignored-build-type\t:app\textension\trelease
detekt-ignored-build-type\t:app\textension\tbenchmark
detekt-ignored-flavor\t:app\textension\tdemo
detekt-ignored-variant\t:app\textension\tdemoRelease
lint-jar\t:app\tdebugRuntimeClasspath\tz:z:1.0\t/c/z/lint.jar
lint-jar\t:app\tdebugRuntimeClasspath\ta:a:2.0\t/c/a/lint.jar
lint-jar\t:app\tdebugRuntimeClasspath\ta:a:2.0\t/c/a/lint.jar
";
        let (m, _) = read_raw(raw, Path::new("/p"));
        assert_eq!(
            m.lint_jars.iter().map(|a| (a.coordinates.as_str(), a.path.to_str().unwrap())).collect::<Vec<_>>(),
            vec![("a:a:2.0", "/c/a/lint.jar"), ("z:z:1.0", "/c/z/lint.jar")]
        );
        let app = &m.modules[0];
        let detekt = app.detekt.iter().find(|d| d.task == "detekt").unwrap();
        assert_eq!(detekt.enabled, Some(false));
        let debug = app.detekt.iter().find(|d| d.task == "detektDebug").unwrap();
        assert_eq!(debug.enabled, Some(true));
        assert_eq!(debug.config, vec!["detekt.yml"]);
        let ext = app.detekt.iter().find(|d| d.task == "extension").unwrap();
        assert_eq!(ext.ignored_build_types, vec!["release", "benchmark"]);
        assert_eq!(ext.ignored_flavors, vec!["demo"]);
        assert_eq!(ext.ignored_variants, vec!["demoRelease"]);
    }

    #[test]
    fn read_raw_keeps_each_modules_lint_jars_and_declared_checks() {
        let raw = "\
module\t:app\t/p/app
module\t:lib\t/p/lib
module\t:jvm\t/p/jvm
manifest-config\t:lib\tdebugRuntimeClasspath
lint-jar\t:app\tdebugRuntimeClasspath\tz:z:1.0\t/c/z/lint.jar
lint-jar\t:app\treleaseRuntimeClasspath\ta:a:2.0\t/c/a/lint.jar
lint-jar\t:app\tdebugRuntimeClasspath\ta:a:2.0\t/c/a/lint.jar
declared-dep\t:app\tlintChecks\tproject\t:lint-rules
declared-dep\t:app\tlintChecks\tmodule\tcom.slack.lint:slack-lint-checks:0.9.0
declared-dep\t:app\tdetektPlugins\tmodule\tio.nlopez.compose.rules:detekt:0.6.2
declared-dep\t:app\tdetektPlugins\tmodule\tio.nlopez.compose.rules:detekt:0.6.2
lint-checks-jar\t:app\tlintChecks\tcom.slack.lint:slack-lint-checks:0.9.0\t/c/slack.jar
declared-dep\t:app\tlintChecks\tfile\tfile:checks.jar
lint-checks-jar\t:app\tlintChecks\tfile:checks.jar\t/p/app/libs/checks.jar
";
        let (m, _) = read_raw(raw, Path::new("/p"));
        let by = |p: &str| m.modules.iter().find(|md| md.path == p).unwrap();
        // Numbered among the model's lint.jars, sorted: a:a is 0, z:z is 1.
        assert_eq!(by(":app").lint_jars, Some(vec![0, 1]));
        // Runtime classpaths asked for, no lint.jar: none, said.
        assert_eq!(by(":lib").lint_jars, Some(vec![]));
        // Not asked for: not known.
        assert_eq!(by(":jvm").lint_jars, None);
        assert_eq!(by(":app").declared.len(), 4);
        assert_eq!(by(":app").declared[3], ("lintChecks".to_string(), "file".to_string(), "file:checks.jar".to_string()));
        assert_eq!(
            by(":app").lint_check_jars,
            vec![
                Artifact { coordinates: "com.slack.lint:slack-lint-checks:0.9.0".into(), path: "/c/slack.jar".into() },
                Artifact { coordinates: "file:checks.jar".into(), path: "/p/app/libs/checks.jar".into() },
            ]
        );
        assert_eq!(m.compose_rules_version(), Some(crate::config::ComposeRulesVersion(0, 6, 2)));
        // What is written reads back the same.
        let text = m.write_with(&crate::model::portable::Homes::none());
        assert!(text.contains("lint-jar-set\t0-1\n") && text.contains("lint-jar-set\t\n"), "{text}");
        let mut keyed = text.replace("key\t\n", "key\tk\n");
        if !keyed.contains("key\tk") {
            keyed = keyed.replacen('\n', "\nkey\tk\n", 1);
        }
        let back = Model::parse_with(&keyed, &crate::model::portable::Homes::none()).unwrap();
        assert_eq!(back.modules, m.modules);
    }

    /// #220: the init script resolves compile classpaths before runtime-usage configurations
    /// (`lintChecks`/`lintPublish` and `*RuntimeClasspath`), isolates each provider inside
    /// `GreenlightPart.read()`, and only queries the plain-jar fallback on Android when the AAR
    /// view returns no artifacts (no extra resolution pass on successful builds).
    #[test]
    fn init_script_isolates_compile_from_runtime_and_avoids_eager_fallback() {
        let script = super::INIT_SCRIPT;
        let compile_pos = script.find("wanted.each { c ->").expect("compile loop");
        let lint_checks_pos = script.find("[\"detektPlugins\", \"lintChecks\", \"lintPublish\"].each").expect("lintChecks loop");
        let runtime_pos = script.find("runtimeWanted.each { c ->").expect("runtime loop");
        assert!(compile_pos < lint_checks_pos && lint_checks_pos < runtime_pos, "compile must run before runtime configurations");
        // No eager `.zip(plainJars, fallbackCombiner)` that would always run a second view.
        assert!(!script.contains(".zip(plainJars"));
        assert!(script.contains("primary.any { it.startsWith(\"artifact\\t\") }"));
        // Per-provider isolation in `GreenlightPart.read()` with error deduplication.
        let part_start = script.find("class GreenlightPart").expect("GreenlightPart");
        let part_end = script[part_start..].find("abstract class GreenlightModelTask").expect("GreenlightModelTask");
        let part_body = &script[part_start..part_start + part_end];
        let loop_pos = part_body.find("for (Provider<List<String>> p : lines)").expect("provider loop");
        let try_pos = part_body.find("try {").expect("try block");
        assert!(loop_pos < try_pos, "try/catch must be inside the per-provider loop");
        assert!(part_body.contains("if (!out.contains(err))"));
    }

    #[test]
    fn repeated_binary_store_paths_do_not_multiply_graph_failures() {
        let cause = "Could not resolve configuration ':lib:debugRuntimeClasspath'.; caused by: Problems writing to Binary store in /tmp/gradle1.bin (exist: true); caused by: Edge 'project :lib' -> example:api:1 has no target nodes.";
        let line = format!("error\t:lib\tdebugCompileClasspath\t{cause}\n");
        let mut raw = line.clone();
        raw.push_str(&line.replace("gradle1.bin", "gradle2.bin"));
        raw.push_str(&line.replace("debugCompile", "debugRuntime"));
        raw.push_str(&line.replace("example:api", "example:ui"));
        let (model, _) = read_raw(&raw, Path::new("/p"));
        assert_eq!(model.failed.len(), 3);
        assert_eq!(model.incomplete_modules(), [":lib"]);
        assert!(model.failed.iter().all(|(_, msg)| !msg.contains("/tmp/")));
        let edge = model.first_binary_store_edge_error().unwrap();
        assert_eq!(edge.configuration, "debugRuntimeClasspath");
        let io = "Problems writing to Binary store in /tmp/gradle1.bin (exist: true); caused by: IOException";
        assert_eq!(failure_message(io), io);
    }

    /// #220: when a runtime classpath fails with Gradle's binary-store missing-target-nodes error,
    /// compile classpaths in the same module stay intact and `incomplete_summary` surfaces the
    /// first affected edge and a targeted Gradle diagnostic command.
    #[test]
    fn binary_store_runtime_failure_keeps_compile_classpath_and_surfaces_diagnostic() {
        let raw = "\
module\t:included:lib\t/p/included/lib
kind\t:included:lib\tlib
config\t:included:lib\tdebugCompileClasspath
classpath-projects\t:included:lib\tdebugCompileClasspath
artifact\t:included:lib\tdebugCompileClasspath\tandroidx.core:core:1.13.0\t/c/core.jar
error\t:included:lib\tdebugRuntimeClasspath\tCould not resolve all dependencies for configuration ':included:lib:debugRuntimeClasspath'.; caused by: Problems writing to Binary store in /tmp/gradle1.bin (exist: true); caused by: java.lang.IllegalStateException: Edge 'project :included:lib' (debugRuntimeElements) -> androidx.transition:transition:1.6.0 has no target nodes.
";
        let (model, _) = read_raw(raw, Path::new("/p"));
        let lib = model.modules.iter().find(|m| m.path == ":included:lib").unwrap();
        assert_eq!(lib.classpaths, vec![("debugCompileClasspath".to_string(), vec![0])]);
        assert_eq!(lib.manifests, vec![]);
        assert_eq!(lib.lint_jars, None);
        assert_eq!(model.failed.len(), 1);

        let summary = incomplete_summary_with_wrapper(&model, true, "./gradlew");
        assert!(
            summary.contains(
                "greenlight: note: Gradle failed while writing its dependency graph (missing target nodes); first affected edge:\n  \
                 :included:lib debugRuntimeClasspath: 'project :included:lib' (debugRuntimeElements) -> androidx.transition:transition:1.6.0\n  \
                 To inspect with Gradle directly:\n    \
                 ./gradlew :included:lib:dependencyInsight --configuration debugRuntimeClasspath --dependency androidx.transition:transition:1.6.0\n"
            ),
            "{summary}"
        );
    }

    #[test]
    fn print_init_script_and_ingest_round_trip() {
        let dir = std::env::temp_dir().join(format!("greenlight-p12-ingest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::create_dir_all(dir.join("out")).unwrap();
        let dir = crate::paths::canonical(&dir).unwrap();
        std::fs::write(dir.join("settings.gradle.kts"), "include(\":app\", \":lib\")\n").unwrap();

        let args = Args {
            root: dir.clone(),
            gradlew: None,
            java_home: None,
            build_types: vec!["debug".into()],
            variants: Vec::new(),
            no_manifests: true,
            no_tests: false,
            print_key: false,
            print_init_script: true,
            ingest: None,
            merge: false,
            isolated_projects: false,
            if_stale: false,
            only_stale: false,
            lint_jars: false,
            no_configuration_cache: false,
            bundle: None,
            quiet: true,
            gradle: Vec::new(),
        };
        let script = render_piggyback_init_script(&args);
        assert!(script.contains("greenlight.piggyback"), "{script}");
        assert!(script.contains("greenlight.buildTypes"), "{script}");
        assert!(script.contains("greenlight.noManifests"), "{script}");
        assert!(script.contains("lifecycle.beforeProject"), "{script}");
        assert!(script.contains("task.finalizedBy(glTask)"), "{script}");

        // Write a piggybacked single-module TSV and ingest it.
        let app_tsv = format!(
            "module\t:app\t{}\nkind\t:app\tapp\nconfig\t:app\tdebugCompileClasspath\nartifact\t:app\tdebugCompileClasspath\torg.example:a:1.0\t/c/a.jar\nsrc-dir\t:app\tmain\tkotlin\t{}\nsrc-dir\t:app\tdebug\tkotlin\t{}\nsrc-dir\t:app\trelease\tkotlin\t{}\n",
            dir.join("app").display(),
            dir.join("app/src/main/kotlin").display(),
            dir.join("app/src/debug/kotlin").display(),
            dir.join("app/src/release/kotlin").display(),
        );
        std::fs::write(dir.join("out/_app.tsv"), &app_tsv).unwrap();

        let ing = command(&[
            dir.to_string_lossy().into_owned(),
            "--ingest".into(),
            dir.join("out").to_string_lossy().into_owned(),
            "--quiet".into(),
        ]);
        // May return 0 or 1 depending on JAVA_HOME availability; model file must be written either way.
        assert!(ing.is_ok(), "{ing:?}");
        assert!(dir.join("out/_app.tsv").exists(), "--ingest must not delete the caller's TSV directory");

        let written = std::fs::read_to_string(dir.join(MODEL_FILE)).unwrap();
        let homes = crate::model::portable::Homes::from_env().with_root(&dir);
        let m = Model::parse_with(&written, &homes).expect("model parses");
        assert_eq!(m.modules.len(), 1);
        assert_eq!(m.modules[0].path, ":app");
        // Variant source-set filtering: debug is active by default, release is inactive.
        assert!(!m.source_set_inactive_for_lint("app/src/main/kotlin/A.kt", None, None));
        assert!(!m.source_set_inactive_for_lint("app/src/debug/kotlin/D.kt", None, None));
        assert!(m.source_set_inactive_for_lint("app/src/release/kotlin/R.kt", None, None));

        // Partial piggyback merge adds `:lib` without dropping `:app`.
        let lib_tsv = format!(
            "module\t:lib\t{}\nkind\t:lib\tlib\nconfig\t:lib\tdebugCompileClasspath\nartifact\t:lib\tdebugCompileClasspath\torg.example:b:1.0\t/c/b.jar\n",
            dir.join("lib").display(),
        );
        let single = dir.join("lib.tsv");
        std::fs::write(&single, &lib_tsv).unwrap();
        let merged = command(&[
            dir.to_string_lossy().into_owned(),
            "--ingest".into(),
            single.to_string_lossy().into_owned(),
            "--merge".into(),
            "--quiet".into(),
        ]);
        assert!(merged.is_ok(), "{merged:?}");
        let written2 = std::fs::read_to_string(dir.join(MODEL_FILE)).unwrap();
        let m2 = Model::parse_with(&written2, &homes).expect("merged model parses");
        let paths: Vec<&str> = m2.modules.iter().map(|md| md.path.as_str()).collect();
        assert!(paths.contains(&":app") && paths.contains(&":lib"), "{paths:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
