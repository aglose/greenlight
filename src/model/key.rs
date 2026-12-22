//! The model's staleness key: a hash of what the build files say, as far as it can change what
//! Gradle resolves.
//!
//! The files:
//!
//! - `build.gradle(.kts)`, `settings.gradle(.kts)`, `gradle.properties` and lockfiles
//!   (`*.lockfile`);
//! - script plugins (other `*.gradle` / `*.gradle.kts` files) that some build file names;
//! - version catalogs (`*.versions.toml`);
//! - the wrapper's and the daemon JVM's `gradle-*.properties`;
//! - the sources of build logic: `buildSrc` and the builds `pluginManagement` includes, where
//!   convention plugins say what each module depends on.
//!
//! What each says (`hash_text`), not its bytes: a Kotlin script or source is its tokens
//! (comments and layout do not count), a version catalog its entries in any order,
//! `gradle.properties` its entries without those that only tune the daemon (`-Xmx`, parallelism,
//! caches, the console), the wrapper's file its `distributionUrl`. Anything else (Groovy, Java,
//! lockfiles) counts byte for byte, CR LF read as LF.
//!
//! Left out, because Gradle does not read them: a script plugin no build file names (unless a
//! script is applied from a computed path: then all of them stay), and, when
//! `settings.gradle(.kts)` lists its projects as string literals and nothing else can add one, the
//! build files of directories that are not projects. Whenever that cannot be told, the file is in.
//!
//! Names (relative to the root) and contents both count, so a checkout on another machine has the
//! same key. Build output, hidden directories and the modules' own `src` trees are not walked.
//! Not seen: files outside the root other than the included builds, and `~/.gradle`.
//!
//! The model keeps the hash of each file beside the key ([`Snapshot`]), so that a later run can
//! say which file changed and whether the change is confined to some modules
//! ([`Snapshot::confined_to`]).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// Mixed into the key: bumped when what a file's hash covers changes, so that a model made by a
/// release that hashed differently reads as out of date rather than as changed in every file.
const KEY_VERSION: &[u8] = b"greenlight key 3\0";

/// The key of the project at `root`, 32 hex digits. A file that cannot be read counts as empty.
pub fn staleness_key(root: &Path) -> String {
    Snapshot::of(root).key()
}

/// The files the key is made of: name relative to the root (with `/`), and path; sorted by name.
pub fn key_files(root: &Path) -> BTreeMap<String, PathBuf> {
    read(root).0.into_iter().map(|f| (f.name, f.path)).collect()
}

/// The build files of a project and what each says, when it was taken.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// A file's name relative to the root (with `/`) and the hash of what it says, 32 hex digits.
    pub hashes: BTreeMap<String, String>,
    /// The directories of build logic (`buildSrc`, the builds `pluginManagement` includes),
    /// relative to the root.
    pub logic: Vec<String>,
    /// The module build scripts that, as they read now, configure projects other than their
    /// own and those under them (`configures_others`): a change to one is not confined.
    pub cross: BTreeSet<String>,
}

impl Snapshot {
    pub fn of(root: &Path) -> Snapshot {
        let (files, logic) = read(root);
        let cross = files.iter().filter(|f| f.cross).map(|f| f.name.clone()).collect();
        Snapshot { hashes: files.into_iter().map(|f| (f.name, f.hash)).collect(), logic, cross }
    }

    /// The key: 32 hex digits over every file's name and hash.
    pub fn key(&self) -> String {
        key_of(&self.hashes)
    }

    /// The directory a change of the build file `name` is confined to: its module, the modules
    /// under it, and those that depend on them. `None` when every module may be affected: the
    /// root's own files, settings, catalogs, script plugins, the wrapper, build logic, and a
    /// build outside the root.
    pub fn confined_to<'n>(&self, name: &'n str) -> Option<&'n str> {
        if self.cross.contains(name) {
            return None;
        }
        let (dir, file) = name.rsplit_once('/')?;
        let of_a_project = matches!(file, "build.gradle.kts" | "build.gradle" | "gradle.properties") || file.ends_with(".lockfile");
        let in_logic = self.logic.iter().any(|l| dir == l || dir.strip_prefix(l.as_str()).is_some_and(|r| r.starts_with('/')));
        (of_a_project && !in_logic && !dir.starts_with("..")).then_some(dir)
    }
}

/// The key of a set of files: 32 hex digits over each name and hash.
pub fn key_of(hashes: &BTreeMap<String, String>) -> String {
    let mut hash = Fnv::new();
    hash.add(KEY_VERSION);
    for (name, h) in hashes {
        hash.add(name.as_bytes());
        hash.add(&[0]);
        hash.add(h.as_bytes());
        hash.add(&[0]);
    }
    hash.hex()
}

struct KeyFile {
    name: String,
    path: PathBuf,
    hash: String,
    /// A build script that configures other projects ([`configures_others`]).
    cross: bool,
}

/// Every key file, read once: its hash, and (by name) whether a script plugin is one a build file
/// names. Also the build-logic directories.
fn read(root: &Path) -> (Vec<KeyFile>, Vec<String>) {
    let (files, logic) = collect(root);
    let items: Vec<(String, PathBuf)> = files.into_iter().collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(items.len());
    let mut named: HashSet<Vec<u8>> = HashSet::new();
    let mut computed = false;
    let process = |(name, path): &(String, PathBuf), local_named: &mut HashSet<Vec<u8>>| -> (KeyFile, bool) {
        let mut text = std::fs::read(path).unwrap_or_default();
        text.retain(|&b| b != b'\r');
        let file = name.rsplit('/').next().unwrap_or(name);
        let c = if is_script(file) || is_source(file) { script_references(&text, local_named) } else { false };
        let cross = matches!(file, "build.gradle.kts" | "build.gradle") && configures_others(&text);
        (KeyFile { hash: hash_text(file, &text), cross, name: name.clone(), path: path.clone() }, c)
    };
    let mut out = if threads <= 1 || items.len() < 16 {
        let mut v = Vec::with_capacity(items.len());
        for item in &items {
            let (kf, c) = process(item, &mut named);
            computed |= c;
            v.push(kf);
        }
        v
    } else {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let parts: Vec<(Vec<(usize, KeyFile)>, HashSet<Vec<u8>>, bool)> = std::thread::scope(|s| {
            let workers: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let mut done = Vec::new();
                        let mut local_named = HashSet::new();
                        let mut local_computed = false;
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(item) = items.get(i) else {
                                return (done, local_named, local_computed);
                            };
                            let (kf, c) = process(item, &mut local_named);
                            local_computed |= c;
                            done.push((i, kf));
                        }
                    })
                })
                .collect();
            workers.into_iter().map(|w| w.join().unwrap()).collect()
        });
        let mut indexed = Vec::with_capacity(items.len());
        for (done, local_named, local_computed) in parts {
            indexed.extend(done);
            named.extend(local_named);
            computed |= local_computed;
        }
        indexed.sort_unstable_by_key(|&(i, _)| i);
        indexed.into_iter().map(|(_, kf)| kf).collect()
    };
    if !computed {
        // A script plugin nothing names is not applied. One under build logic's `src` is a
        // precompiled plugin, applied by its id.
        out.retain(|f| {
            let file = f.name.rsplit('/').next().unwrap_or(&f.name);
            let precompiled = f.name.contains("/src/") && logic.iter().any(|l| f.name.strip_prefix(l.as_str()).is_some_and(|r| r.starts_with('/')));
            !is_script_plugin(file) || precompiled || named.contains(file.as_bytes())
        });
    }
    (out, logic)
}

/// The candidates, before script plugins nothing names are dropped, and the build-logic
/// directories.
fn collect(root: &Path) -> (BTreeMap<String, PathBuf>, Vec<String>) {
    let mut out = BTreeMap::new();
    let mut logic: Vec<String> = vec!["buildSrc".into()];
    let mut ext: Vec<String> = Vec::new();
    let mut projects: Option<HashSet<String>> = None;
    let mut settings_read = 0;
    for settings in ["settings.gradle.kts", "settings.gradle"] {
        if let Ok(text) = std::fs::read_to_string(root.join(settings)) {
            let builds = include_builds(&text);
            projects = static_projects(&text).filter(|_| !builds.computed && settings_read == 0);
            settings_read += 1;
            logic.extend(builds.logic);
            ext.extend(builds.other);
        }
    }
    logic.sort();
    logic.dedup();
    walk(root, "", false, projects.as_ref(), &mut out);
    for dir in &logic {
        let path = root.join(dir);
        if path.is_dir() {
            walk(&path, dir, true, None, &mut out);
        }
    }
    for dir in ext {
        if dir.starts_with("..") {
            let path = root.join(&dir);
            if path.is_dir() {
                walk(&path, &dir, false, None, &mut out);
            }
        }
    }
    logic.retain(|l| root.join(l).is_dir());
    (out, logic)
}

/// `projects`: the directories of the build's projects when they are known; then the build files
/// of other directories are not the build's.
fn walk(dir: &Path, rel: &str, logic: bool, mut projects: Option<&HashSet<String>>, out: &mut BTreeMap<String, PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let entries: Vec<_> = entries.flatten().collect();
    let has = |names: [&str; 2]| entries.iter().any(|e| names.iter().any(|n| e.file_name() == *n));
    // A module's `src` holds sources, not build files; elsewhere `src` is just a name.
    let module = has(["build.gradle.kts", "build.gradle"]);
    // Another build (an included one, or one that just lies there): its projects are its own
    // settings' to say.
    if !rel.is_empty() && has(["settings.gradle.kts", "settings.gradle"]) {
        projects = None;
    }
    let is_project = projects.is_none_or(|p| p.contains(rel));
    for e in entries {
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        let Ok(ft) = e.file_type() else { continue };
        let child = if rel.is_empty() { name.to_string() } else { format!("{rel}/{name}") };
        if ft.is_dir() {
            if name.starts_with('.') || name == "build" || name == "node_modules" {
                continue;
            }
            // Build logic's sources are build files; its tests are not.
            let skip = if logic { name.starts_with("test") && rel.ends_with("src") } else { module && name == "src" };
            if !skip {
                walk(&e.path(), &child, logic, projects, out);
            }
        } else if logic && is_source(name) && child.contains("/src/") {
            out.insert(child, e.path());
        } else if is_build_file(name) && (is_project || !is_of_a_project(name)) {
            out.insert(child, e.path());
        }
    }
}

fn is_script(name: &str) -> bool {
    name.ends_with(".gradle") || name.ends_with(".gradle.kts")
}

fn is_build_file(name: &str) -> bool {
    is_script(name)
        || name.ends_with(".versions.toml")
        || name.ends_with(".lockfile")
        || matches!(name, "gradle.properties" | "gradle-wrapper.properties" | "gradle-daemon-jvm.properties")
}

/// A file Gradle reads because of the project directory it is in.
fn is_of_a_project(name: &str) -> bool {
    matches!(name, "build.gradle.kts" | "build.gradle" | "gradle.properties") || name.ends_with(".lockfile")
}

/// A script Gradle reads only when another applies it.
fn is_script_plugin(name: &str) -> bool {
    is_script(name) && !matches!(name, "build.gradle.kts" | "build.gradle" | "settings.gradle.kts" | "settings.gradle")
}

fn is_source(name: &str) -> bool {
    [".kt", ".kts", ".java", ".groovy"].iter().any(|x| name.ends_with(x))
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// Where the word `word` starts in `text` at or after `from`, as a whole word.
fn find_word(text: &[u8], word: &[u8], mut from: usize) -> Option<usize> {
    while let Some(at) = text.get(from..)?.windows(word.len()).position(|w| w == word).map(|p| p + from) {
        let end = at + word.len();
        if (at == 0 || !is_word(text[at - 1])) && text.get(end).is_none_or(|&c| !is_word(c)) {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

/// The script file names the string literals of `text` end with (`"$rootDir/gradle/deps.gradle"`
/// names `deps.gradle`), added to `named`. Returns whether a script is applied from a path that is
/// not such a literal (`apply(from = scriptFile)`, `apply from: "${it}.gradle"`, `apply { … }`):
/// then any script may be the one.
fn script_references(text: &[u8], named: &mut HashSet<Vec<u8>>) -> bool {
    // A literal's end `….gradle"` or `….gradle.kts"`: the name back to the quote or the last `/`.
    let literals = |text: &[u8], named: &mut HashSet<Vec<u8>>| -> usize {
        let mut plain = 0;
        let mut from = 0;
        while let Some(at) = text[from..].windows(7).position(|w| w == b".gradle").map(|p| p + from) {
            from = at + 7;
            let end = if text[from..].starts_with(b".kts") { from + 4 } else { from };
            if !matches!(text.get(end), Some(b'"' | b'\'')) {
                continue;
            }
            let start = text[..at].iter().rposition(|&c| matches!(c, b'"' | b'\'' | b'/' | b'\n')).map_or(0, |p| p + 1);
            let stem = &text[start..at];
            if !stem.is_empty() && stem.iter().all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')) {
                named.insert(text[start..end].to_vec());
                plain += 1;
            }
        }
        plain
    };
    literals(text, named);
    // Whether the path after a `from` is something else than such a literal, to its line's end.
    let unread = |at: usize| {
        let end = text[at..].iter().position(|&c| c == b'\n').map_or(text.len(), |p| at + p);
        literals(&text[at..end], &mut HashSet::new()) == 0
    };
    let mut computed = false;
    let mut from = 0;
    while let Some(apply) = find_word(text, b"apply", from) {
        from = apply + 5;
        let line_end = text[from..].iter().position(|&c| c == b'\n').map_or(text.len(), |p| from + p);
        let next = text[from..].iter().position(|c| !c.is_ascii_whitespace()).map(|p| from + p);
        if let Some(open) = next.filter(|&p| text[p] == b'{') {
            // `apply { from(…) }`, and Kotlin's `x.apply { … }`: any `from` in the block.
            let mut depth = 0;
            let close = text[open..].iter().position(|&c| {
                depth += (c == b'{') as i32 - (c == b'}') as i32;
                depth == 0
            });
            let block = &text[open..close.map_or(text.len(), |p| open + p)];
            let mut at = 0;
            while let Some(f) = find_word(block, b"from", at) {
                computed |= unread(open + f);
                at = f + 4;
            }
        } else if let Some(f) = find_word(&text[from..line_end], b"from", 0) {
            computed |= unread(from + f);
        }
    }
    computed
}

/// Whether a build script reaches into projects other than its own and those under it:
/// `allprojects`, `evaluationDependsOn`, `configure(…)`, `gradle.` hooks, or a block on another
/// project (`project(":x") { … }`). A script that only depends on another
/// (`implementation(project(":x"))`) does not.
fn configures_others(text: &[u8]) -> bool {
    if [&b"allprojects"[..], b"evaluationDependsOn", b"configure", b"gradle", b"rootProject"].iter().any(|w| {
        let mut from = 0;
        while let Some(at) = find_word(text, w, from) {
            from = at + w.len();
            let next = text[from..].iter().position(|c| !c.is_ascii_whitespace()).map(|p| text[from + p]);
            // `rootProject.file(…)`, `rootProject.name` and `gradle.properties`-like reads are
            // common and harmless; only a block or a call counts, or a hook on `gradle`.
            let hit = match *w {
                b"gradle" | b"rootProject" => next == Some(b'.') && {
                    let rest = &text[from..];
                    let rest = &rest[rest.iter().position(|&c| c == b'.').map_or(0, |p| p + 1)..];
                    ["allprojects", "subprojects", "projectsEvaluated", "afterProject", "beforeProject", "lifecycle", "childProjects", "project("].iter().any(|h| rest.starts_with(h.as_bytes()))
                },
                _ => matches!(next, Some(b'{' | b'(')),
            };
            if hit {
                return true;
            }
        }
        false
    }) {
        return true;
    }
    // `project(":x") {` or `project(':x').afterEvaluate`, … : a block or a member on another
    // project, rather than an argument.
    let mut from = 0;
    while let Some(at) = find_word(text, b"project", from) {
        from = at + 7;
        let Some(open) = text[from..].iter().position(|c| !c.is_ascii_whitespace()).map(|p| from + p).filter(|&p| text[p] == b'(') else { continue };
        let Some(close) = text[open..].iter().position(|&c| c == b')' || c == b'\n').map(|p| open + p).filter(|&p| text[p] == b')') else { continue };
        let next = text[close + 1..].iter().position(|c| !matches!(c, b' ' | b'\t')).map(|p| text[close + 1 + p]);
        if matches!(next, Some(b'{' | b'.')) {
            return true;
        }
    }
    false
}

/// The directories of the projects a settings script includes (`""` for the root), when they are
/// all string literals and nothing else can add a project or name its build file: no script
/// applied, no settings plugin but those known to add none.
fn static_projects(settings: &str) -> Option<HashSet<String>> {
    let b = settings.as_bytes();
    if find_word(b, b"apply", 0).is_some() || settings.contains("buildFileName") {
        return None;
    }
    // `plugins { id("…") version "…" }`: every id a plugin that includes no project.
    const PLAIN: &[&str] = &[
        "com.gradle.develocity",
        "com.gradle.enterprise",
        "com.gradle.common-custom-user-data-gradle-plugin",
        "org.gradle.toolchains.foojay-resolver",
        "org.gradle.toolchains.foojay-resolver-convention",
    ];
    let mut from = 0;
    while let Some(at) = find_word(b, b"plugins", from) {
        from = at + 7;
        let rest = settings[from..].trim_start();
        let Some(body) = rest.strip_prefix('{') else { continue };
        let body = &body[..body.find('}')?];
        let mut words = body.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '"' | '\''))).filter(|w| !w.is_empty());
        while let Some(w) = words.next() {
            match w {
                "id" => {
                    let id = words.next()?.trim_matches(['"', '\'']);
                    if !PLAIN.contains(&id) {
                        return None;
                    }
                }
                "version" => {
                    words.next()?;
                }
                _ => return None,
            }
        }
    }
    crate::project::settings_project_dirs(settings).map(|dirs| dirs.into_iter().collect())
}

/// The hash of what the key file named `name` (its last part) says in `text`, 32 hex digits.
/// `text` has no CR.
pub(crate) fn hash_text(name: &str, text: &[u8]) -> String {
    let mut h = Fnv::new();
    if name.ends_with(".kts") || name.ends_with(".kt") {
        h.add(b"kotlin\0");
        let mut lexed = crate::kotlin::Lexed::default();
        crate::kotlin::lex(text, &mut lexed);
        // What the parser reads: each token's kind, whether a newline comes before it, its text.
        // The first token starts a line whatever is above it.
        for (i, t) in lexed.toks.iter().filter(|t| t.kind != crate::kotlin::T::Eof).enumerate() {
            let aux = if i == 0 { t.aux | crate::kotlin::token::NL_BEFORE } else { t.aux };
            h.add(&[t.kind as u8, aux]);
            h.add(&(t.end - t.start).to_le_bytes());
            h.add(t.text(text));
        }
        return h.hex();
    }
    let entries = match name {
        "gradle.properties" => Some(gradle_properties(text)),
        "gradle-daemon-jvm.properties" => Some(properties(text)),
        "gradle-wrapper.properties" => Some(properties(text).into_iter().filter(|(k, _)| k == "distributionUrl").collect()),
        _ if name.ends_with(".versions.toml") => catalog_entries(text),
        _ => None,
    };
    match entries {
        Some(mut entries) => {
            entries.sort();
            h.add(b"entries\0");
            for (k, v) in entries {
                h.add(k.as_bytes());
                h.add(&[0]);
                h.add(v.as_bytes());
                h.add(&[0]);
            }
        }
        None => {
            h.add(b"bytes\0");
            h.add(text);
        }
    }
    h.hex()
}

/// The entries of a Java properties file, comments and blank lines left out. A key set twice has
/// its last value, once.
pub(crate) fn properties(text: &[u8]) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(text);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let line = line.trim_start_matches([' ', '\t', '\x0c']);
        if line.is_empty() || line.starts_with(['#', '!']) {
            continue;
        }
        // A line ending in an odd number of backslashes goes on in the next, less its indent.
        let mut logical = line.to_string();
        while logical.bytes().rev().take_while(|&c| c == b'\\').count() % 2 == 1 {
            logical.pop();
            match lines.next() {
                Some(next) => logical.push_str(next.trim_start_matches([' ', '\t', '\x0c'])),
                None => break,
            }
        }
        // The key ends at the first `=`, `:` or blank that no backslash escapes.
        let mut chars = logical.char_indices();
        let mut i = logical.len();
        while let Some((at, c)) = chars.next() {
            if matches!(c, '=' | ':' | ' ' | '\t' | '\x0c') {
                i = at;
                break;
            }
            if c == '\\' {
                chars.next();
            }
        }
        let key = logical[..i].to_string();
        let rest = logical[i..].trim_start_matches([' ', '\t', '\x0c']);
        let rest = rest.strip_prefix(['=', ':']).unwrap_or(rest);
        let value = rest.trim_start_matches([' ', '\t', '\x0c']).to_string();
        out.retain(|(k, _)| *k != key);
        out.push((key, value));
    }
    out
}

/// The entries of `gradle.properties` that can change what the build resolves: all but those
/// that only say how the daemon and the build run. Of `org.gradle.jvmargs`, the system properties
/// (`-Dname=value`) stay, which build logic can read; heap sizes and collector flags do not.
fn gradle_properties(text: &[u8]) -> Vec<(String, String)> {
    const TUNING: &[&str] = &[
        "org.gradle.caching",
        "org.gradle.configuration-cache",
        "org.gradle.configureondemand",
        "org.gradle.console",
        "org.gradle.daemon",
        "org.gradle.parallel",
        "org.gradle.priority",
        "org.gradle.unsafe.configuration-cache",
        "org.gradle.warning.mode",
        "org.gradle.welcome",
        "org.gradle.workers.max",
        "kotlin.code.style",
        "kotlin.compiler.execution.strategy",
        "kotlin.incremental",
    ];
    const TUNING_UNDER: &[&str] = &[
        "org.gradle.caching.",
        "org.gradle.configuration-cache.",
        "org.gradle.daemon.",
        "org.gradle.logging.",
        "org.gradle.unsafe.configuration-cache.",
        "org.gradle.vfs.",
        "kotlin.daemon.",
        "kotlin.incremental.",
    ];
    let mut out = Vec::new();
    for (key, value) in properties(text) {
        if TUNING.contains(&key.as_str()) || TUNING_UNDER.iter().any(|p| key.starts_with(p)) {
            continue;
        }
        if key == "org.gradle.jvmargs" {
            let mut defines: Vec<&str> = value.split_whitespace().map(|a| a.trim_matches(['"', '\''])).filter(|a| a.starts_with("-D")).collect();
            defines.sort();
            if !defines.is_empty() {
                out.push((key, defines.join(" ")));
            }
            continue;
        }
        out.push((key, value));
    }
    out
}

/// The entries of a version catalog: (`[table]` and key, value), comments left out and blanks
/// outside strings removed, so that their order and layout do not count. `None` for what this
/// does not read (a multi-line string, a line that is neither a table nor `key = value`): the
/// file then counts byte for byte.
fn catalog_entries(text: &[u8]) -> Option<Vec<(String, String)>> {
    let text = std::str::from_utf8(text).ok()?;
    if text.contains("\"\"\"") || text.contains("'''") {
        return None;
    }
    // `line` without its comment and without blanks outside strings; the depth of `[` and `{` it
    // leaves open; where its first `=` outside strings and brackets is.
    let squeeze = |line: &str, depth: &mut i32| -> Option<(String, Option<usize>)> {
        let mut out = String::with_capacity(line.len());
        let mut eq = None;
        let mut quote: Option<char> = None;
        let mut escaped = false;
        for c in line.chars() {
            if let Some(q) = quote {
                out.push(c);
                if escaped {
                    escaped = false;
                } else if c == '\\' && q == '"' {
                    escaped = true;
                } else if c == q {
                    quote = None;
                }
                continue;
            }
            match c {
                '#' => break,
                ' ' | '\t' => continue,
                '"' | '\'' => quote = Some(c),
                '[' | '{' => *depth += 1,
                ']' | '}' => *depth -= 1,
                '=' if *depth == 0 && eq.is_none() => eq = Some(out.len()),
                _ => {}
            }
            out.push(c);
        }
        // A string does not go on in the next line.
        quote.is_none().then_some((out, eq))
    };
    let mut out: Vec<(String, String)> = Vec::new();
    let mut table = String::new();
    let mut open = false;
    let mut depth = 0;
    for line in text.lines() {
        if open {
            // A value's array or table, gone on from the line before.
            let (more, _) = squeeze(line, &mut depth)?;
            out.last_mut()?.1.push_str(&more);
            open = depth > 0;
            continue;
        }
        depth = 0;
        let (line, eq) = squeeze(line, &mut depth)?;
        if line.is_empty() {
            continue;
        }
        match eq {
            Some(eq) => {
                out.push((format!("{table}\t{}", &line[..eq]), line[eq + 1..].to_string()));
                open = depth > 0;
            }
            // `[versions]`: a table's header closes its bracket on its line.
            None if line.starts_with('[') && line.ends_with(']') && depth == 0 => table = line,
            None => return None,
        }
        if depth < 0 {
            return None;
        }
    }
    (!open).then_some(out)
}

/// The builds a settings script includes.
#[derive(Debug, Default, PartialEq)]
struct IncludedBuilds {
    /// Those `pluginManagement { includeBuild("…") }` names: build logic.
    logic: Vec<String>,
    /// Those a top-level `includeBuild("…")` names. One starting with `..` lies outside the root,
    /// where the walk does not go by itself.
    other: Vec<String>,
    /// An `includeBuild` of something else than a string literal: a build may be anywhere.
    computed: bool,
}

fn include_builds(settings: &str) -> IncludedBuilds {
    let mut out = IncludedBuilds::default();
    let b = settings.as_bytes();
    let mut i = 0;
    let mut depth = 0u32;
    // The depth `pluginManagement`'s brace opened at, while inside it.
    let mut inside: Option<u32> = None;
    let mut pending = false;
    while i < b.len() {
        let rest = &b[i..];
        if rest.starts_with(b"//") {
            i += rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len());
            continue;
        }
        if rest.starts_with(b"/*") {
            i += rest.windows(2).position(|w| w == b"*/").map(|p| p + 2).unwrap_or(rest.len());
            continue;
        }
        match b[i] {
            q @ (b'"' | b'\'') => {
                let mut j = i + 1;
                while j < b.len() && b[j] != q && b[j] != b'\n' {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                i = j + 1;
                continue;
            }
            b'{' => {
                depth += 1;
                if pending {
                    inside = Some(depth);
                    pending = false;
                }
            }
            b'}' => {
                if inside == Some(depth) {
                    inside = None;
                }
                depth = depth.saturating_sub(1);
            }
            c if c.is_ascii_alphabetic() => {
                let end = i + rest.iter().position(|c| !is_word(*c)).unwrap_or(rest.len());
                match &b[i..end] {
                    b"pluginManagement" => pending = true,
                    b"includeBuild" => {
                        // `includeBuild("x")` or Groovy's `includeBuild 'x'`.
                        let after = settings[end..].trim_start().trim_start_matches('(').trim_start();
                        let dir = after.chars().next().filter(|&c| c == '"' || c == '\'').and_then(|q| after[1..].find(q).map(|close| &after[1..1 + close]));
                        let dir = dir.map(|d| d.trim_start_matches("./").trim_end_matches('/')).filter(|d| !d.is_empty() && !d.contains('$') && !Path::new(d).is_absolute());
                        match dir {
                            Some(dir) if inside.is_some() => out.logic.push(dir.to_string()),
                            Some(dir) if depth == 0 => out.other.push(dir.to_string()),
                            Some(_) => {}
                            None => out.computed = true,
                        }
                    }
                    _ => {}
                }
                i = end;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// FNV-1a, 128 bits: stable across versions and machines, and enough to notice a change.
struct Fnv(u128);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0x6c62272e07bb014262b821756295c58d)
    }

    fn add(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u128).wrapping_mul(0x0000000001000000000000000000013b);
        }
    }

    fn hex(&self) -> String {
        format!("{:032x}", self.0)
    }
}

/// The names of `changed` between two snapshots' hashes: files whose hash differs, that are new,
/// or that are gone; sorted.
pub fn changed(then: &BTreeMap<String, String>, now: &BTreeMap<String, String>) -> Vec<String> {
    let mut out: BTreeSet<&String> = BTreeSet::new();
    out.extend(then.iter().filter(|(name, hash)| now.get(*name) != Some(hash)).map(|(name, _)| name));
    out.extend(now.keys().filter(|name| !then.contains_key(*name)));
    out.into_iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("greenlight-key-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in files {
            write(&dir, path, text);
        }
        dir
    }

    fn write(dir: &Path, path: &str, text: &str) {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    const PROJECT: &[(&str, &str)] = &[
        ("settings.gradle.kts", "pluginManagement {\n  repositories { includeBuild(\"logic\") }\n}\nincludeBuild(\"lib-build\")\n"),
        ("build.gradle.kts", ""),
        ("gradle.properties", "a=1\n"),
        ("gradle/libs.versions.toml", "[versions]\n"),
        ("gradle/wrapper/gradle-wrapper.properties", "distributionUrl=x\n"),
        ("app/build.gradle.kts", "plugins {}\n"),
        ("app/gradle.lockfile", "empty=\n"),
        ("app/src/main/kotlin/A.kt", "class A\n"),
        ("app/src/test/resources/fixture.gradle.kts", "x\n"),
        ("app/build/generated/x.gradle", "x\n"),
        (".gradle/config.gradle", "x\n"),
        ("local.properties", "sdk.dir=/x\n"),
        ("logic/settings.gradle.kts", ""),
        ("logic/convention/build.gradle.kts", ""),
        ("logic/convention/src/main/kotlin/Plugin.kt", "class P\n"),
        ("logic/convention/src/main/kotlin/my.convention.gradle.kts", "plugins {}\n"),
        ("logic/convention/src/test/kotlin/PluginTest.kt", "class T\n"),
        ("lib-build/build.gradle.kts", ""),
        ("lib-build/src/main/kotlin/Lib.kt", "class L\n"),
        ("buildSrc/src/main/java/Deps.java", "class D {}\n"),
    ];

    #[test]
    fn the_key_covers_the_build_files() {
        let dir = tree("files", PROJECT);
        let names: Vec<String> = key_files(&dir).into_keys().collect();
        assert_eq!(
            names,
            [
                "app/build.gradle.kts",
                "app/gradle.lockfile",
                "build.gradle.kts",
                "buildSrc/src/main/java/Deps.java",
                "gradle.properties",
                "gradle/libs.versions.toml",
                "gradle/wrapper/gradle-wrapper.properties",
                "lib-build/build.gradle.kts",
                "logic/convention/build.gradle.kts",
                "logic/convention/src/main/kotlin/Plugin.kt",
                "logic/convention/src/main/kotlin/my.convention.gradle.kts",
                "logic/settings.gradle.kts",
                "settings.gradle.kts",
            ]
        );
        assert_eq!(Snapshot::of(&dir).logic, ["buildSrc", "logic"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_key_changes_with_the_build_and_only_with_it() {
        let dir = tree("changes", PROJECT);
        let key = staleness_key(&dir);
        assert_eq!(key.len(), 32);
        std::fs::write(dir.join("app/src/main/kotlin/A.kt"), "class B\n").unwrap();
        std::fs::write(dir.join("local.properties"), "sdk.dir=/y\n").unwrap();
        std::fs::write(dir.join("gradle.properties"), "a=1\r\n").unwrap();
        assert_eq!(staleness_key(&dir), key);
        for (path, text) in [
            ("app/build.gradle.kts", "plugins { id(\"x\") }\n"),
            ("gradle/libs.versions.toml", "[versions]\nx = \"1\"\n"),
            ("logic/convention/src/main/kotlin/Plugin.kt", "class Q\n"),
            ("logic/convention/src/main/kotlin/my.convention.gradle.kts", "plugins { id(\"y\") }\n"),
            ("buildSrc/src/main/java/Deps.java", "class D { }\n"),
            ("app/gradle.lockfile", "a:b:1=x\nempty=\n"),
            ("gradle.properties", "a=2\n"),
            ("new/build.gradle", ""),
        ] {
            let before = staleness_key(&dir);
            write(&dir, path, text);
            assert_ne!(staleness_key(&dir), before, "{path}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The four edits measured on a real build to change the key though nothing Gradle resolves
    /// can change, and their counterparts that must.
    #[test]
    fn the_key_is_of_what_the_files_say() {
        let dir = tree(
            "says",
            &[
                ("settings.gradle.kts", "pluginManagement {\n    includeBuild(\"plugins\")\n}\nfun projects(dir: File) = dir.listFiles()\nprojects(rootDir).forEach { include(\":${it.name}\") }\n"),
                ("build.gradle.kts", "plugins {\n    alias(libs.plugins.kotlin) apply false\n}\n"),
                ("gradle.properties", "org.gradle.jvmargs=-Xmx8g -Dfile.encoding=UTF-8 -XX:+UseG1GC\nandroid.useAndroidX=true\norg.gradle.parallel=true\n"),
                ("gradle/libs.versions.toml", "[versions]\nkotlin = \"2.1.0\"\ncore = \"1.13.0\"\n\n[libraries]\ncore = { module = \"androidx.core:core-ktx\", version.ref = \"core\" }\n"),
                ("gradle/wrapper/gradle-wrapper.properties", "distributionBase=GRADLE_USER_HOME\ndistributionUrl=https\\://services.gradle.org/distributions/gradle-8.11.1-bin.zip\ndistributionSha256Sum=aa\n"),
                ("app/build.gradle.kts", "plugins { id(\"com.android.application\") }\ndependencies {\n    implementation(libs.core)\n}\n"),
                ("plugins/settings.gradle.kts", ""),
                ("plugins/src/main/kotlin/Versions.kt", "object Versions {\n    const val MIN = 24\n}\n"),
            ],
        );
        let key = staleness_key(&dir);
        let same = |what: &str| assert_eq!(staleness_key(&dir), key, "{what}");

        write(&dir, "gradle/libs.versions.toml", "# The versions.\n[versions]\ncore=\"1.13.0\"   # androidx\nkotlin = \"2.1.0\"\n[libraries]\n\ncore = {\n  module = \"androidx.core:core-ktx\",\n  version.ref = \"core\" }\n");
        same("a comment, another order and layout in the version catalog");
        write(&dir, "gradle.properties", "# Memory.\norg.gradle.jvmargs=-Xmx6g -XX:+UseParallelGC -Dfile.encoding=UTF-8\norg.gradle.parallel=false\norg.gradle.caching=true\nkotlin.daemon.jvmargs=-Xmx2g\n\nandroid.useAndroidX = true\n");
        same("-Xmx and other tuning in gradle.properties");
        write(&dir, "docs/sample.gradle.kts", "plugins { id(\"sample\") }\n");
        write(&dir, "gradle/unused.gradle", "ext.x = 1\n");
        same("script plugins no build file names");
        write(&dir, "plugins/src/main/kotlin/Versions.kt", "/** The versions. */\nobject Versions {\n    // The lowest.\n    const val MIN = 24\n}\n");
        same("a comment in a build-logic source");
        write(&dir, "app/build.gradle.kts", "// The app.\nplugins { id(\"com.android.application\") }\n\ndependencies {\n        implementation(libs.core) /* core */\n}\n");
        same("comments and indentation in a build script");
        write(&dir, "gradle/wrapper/gradle-wrapper.properties", "distributionUrl=https\\://services.gradle.org/distributions/gradle-8.11.1-bin.zip\ndistributionSha256Sum=bb\nnetworkTimeout=10000\n");
        same("the wrapper's checksum and timeout");

        let last = std::cell::RefCell::new(key.clone());
        let differs = |what: &str| {
            let now = staleness_key(&dir);
            assert_ne!(now, *last.borrow(), "{what}");
            *last.borrow_mut() = now;
        };
        write(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\ndependencies {\n    implementation(libs.core)\n    implementation(\"a:b:1\")\n}\n");
        differs("a dependency");
        write(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\ndependencies {\n    implementation(libs.core)\n    implementation(\"a:b:1\") // not c\n}\n");
        assert_eq!(staleness_key(&dir), *last.borrow(), "a comment after it");
        write(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\ndependencies {\n    implementation(libs.core)\n    implementation(\"a:b:1\") { exclude(\"x\") }\n}\n");
        differs("a lambda");
        write(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\ndependencies {\n    implementation(libs.core)\n    implementation(\"a:b:1\")\n    { exclude(\"x\") }\n}\n");
        differs("a line break that makes the lambda another statement");
        write(&dir, "gradle/libs.versions.toml", "[versions]\nkotlin = \"2.1.0\"\ncore = \"1.15.0\"\n[libraries]\ncore = { module = \"androidx.core:core-ktx\", version.ref = \"core\" }\n");
        differs("a version in the catalog");
        write(&dir, "gradle/libs.versions.toml", "[versions]\nkotlin = \"2.1.0\"\ncore = \"1.15.0\"\n[libraries]\ncore = { module = \"androidx.core:core-ktx # not a comment\", version.ref = \"core\" }\n");
        differs("a `#` inside a catalog string");
        write(&dir, "gradle.properties", "org.gradle.jvmargs=-Xmx6g\nandroid.useAndroidX=false\n");
        differs("a property the build reads");
        write(&dir, "gradle.properties", "org.gradle.jvmargs=-Xmx6g -Dflavor=beta\nandroid.useAndroidX=false\n");
        differs("a system property in the JVM arguments");
        write(&dir, "plugins/src/main/kotlin/Versions.kt", "object Versions {\n    const val MIN = 26\n}\n");
        differs("a value in a build-logic source");
        write(&dir, "gradle/wrapper/gradle-wrapper.properties", "distributionUrl=https\\://services.gradle.org/distributions/gradle-8.12-bin.zip\n");
        differs("the Gradle version");
        write(&dir, "build.gradle.kts", "plugins {\n    alias(libs.plugins.kotlin) apply false\n}\napply(from = \"gradle/unused.gradle\")\n");
        differs("the root script");
        write(&dir, "gradle/unused.gradle", "ext.x = 2\n");
        differs("a script plugin that is now applied");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_script_plugin_counts_when_a_build_file_may_apply_it() {
        let named = |text: &str| {
            let mut names = HashSet::new();
            let computed = script_references(text.as_bytes(), &mut names);
            let mut names: Vec<String> = names.into_iter().map(|n| String::from_utf8(n).unwrap()).collect();
            names.sort();
            (names.join(" "), computed)
        };
        assert_eq!(named("apply(from = \"deps.gradle.kts\")"), ("deps.gradle.kts".into(), false));
        assert_eq!(named("apply from: \"$rootDir/gradle/publish.gradle\"\napply from: rootProject.file('x-y.gradle')"), ("publish.gradle x-y.gradle".into(), false));
        assert_eq!(named("val s = \"tools/a.gradle.kts\"\nsourceSets { include(\"**/*.gradle.kts\") }"), ("a.gradle.kts".into(), false));
        // A path this cannot read: any script may be the one.
        assert!(named("apply(from = script)").1);
        assert!(named("apply from: \"${it}.gradle\"").1);
        assert!(named("apply from: name + \".gradle\"").1);
        assert!(named("apply {\n  from(x)\n}").1);
        assert!(named("project.apply {\n  from(\"$dir/$name.gradle\")\n}").1);
        assert_eq!(named("apply {\n  from(\"gradle/a.gradle\")\n}"), ("a.gradle".into(), false));
        assert!(!named("val p = Properties().apply { load(stream) }").1);
        assert!(!named("apply(plugin = \"kotlin\")\npluginManager.apply(\"x\")\ncopy { from(\"dir\") }").1);

        let dir = tree("scripts", &[("settings.gradle", "include ':app'\n"), ("build.gradle", "apply from: file\n"), ("gradle/a.gradle", "x\n"), ("docs/b.gradle.kts", "y\n")]);
        let names: Vec<String> = key_files(&dir).into_keys().collect();
        assert_eq!(names, ["build.gradle", "docs/b.gradle.kts", "gradle/a.gradle", "settings.gradle"]);
        write(&dir, "build.gradle", "apply from: 'gradle/a.gradle'\n");
        let names: Vec<String> = key_files(&dir).into_keys().collect();
        assert_eq!(names, ["build.gradle", "gradle/a.gradle", "settings.gradle"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn build_files_outside_the_projects_count_only_when_the_projects_are_not_known() {
        let files = &[
            ("settings.gradle.kts", "plugins { id(\"org.gradle.toolchains.foojay-resolver-convention\") version \"0.8.0\" }\ninclude(\":app\", \":core:ui\")\nincludeBuild(\"tools/gen\")\n"),
            ("build.gradle.kts", ""),
            ("app/build.gradle.kts", ""),
            ("core/build.gradle.kts", ""),
            ("core/ui/build.gradle.kts", ""),
            ("core/ui/gradle.properties", "a=1\n"),
            ("templates/module/build.gradle.kts", ""),
            ("templates/module/gradle.properties", "a=1\n"),
            ("templates/module/gradle.lockfile", ""),
            ("tools/gen/settings.gradle.kts", ""),
            ("tools/gen/build.gradle.kts", ""),
            ("tools/gen/cli/build.gradle.kts", ""),
        ];
        let dir = tree("projects", files);
        let names = |dir: &Path| key_files(dir).into_keys().collect::<Vec<_>>().join(" ");
        let known = "app/build.gradle.kts build.gradle.kts core/build.gradle.kts core/ui/build.gradle.kts core/ui/gradle.properties settings.gradle.kts tools/gen/build.gradle.kts tools/gen/cli/build.gradle.kts tools/gen/settings.gradle.kts";
        assert_eq!(names(&dir), known);
        let all = "app/build.gradle.kts build.gradle.kts core/build.gradle.kts core/ui/build.gradle.kts core/ui/gradle.properties settings.gradle.kts templates/module/build.gradle.kts templates/module/gradle.lockfile templates/module/gradle.properties tools/gen/build.gradle.kts tools/gen/cli/build.gradle.kts tools/gen/settings.gradle.kts";
        for settings in [
            // Projects found by code, a script that may include more, a plugin that may, a build
            // file under another name, a build somewhere this cannot read.
            "include(\":app\")\nrootDir.listFiles().forEach { include(it.name) }\n",
            "include(\":app\", \":core:ui\")\napply(from = \"more.gradle.kts\")\n",
            "plugins { id(\"com.example.auto-include\") }\ninclude(\":app\", \":core:ui\")\n",
            "include(\":app\", \":core:ui\")\nrootProject.children.forEach { it.buildFileName = \"build.gradle.kts\" }\n",
            "include(\":app\", \":core:ui\")\nincludeBuild(file(where))\n",
        ] {
            write(&dir, "settings.gradle.kts", settings);
            assert_eq!(names(&dir), all, "{settings}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_script_that_configures_other_projects_is_not_confined() {
        for text in [
            "allprojects { repositories { google() } }",
            "evaluationDependsOn(\":core\")",
            "configure(subprojects.filter { it.name != \"x\" }) { }",
            "rootProject.allprojects { }",
            "gradle.projectsEvaluated { }",
            "project(\":core\") {\n  dependencies { }\n}",
            "project(\":core\").afterEvaluate { }",
        ] {
            assert!(configures_others(text.as_bytes()), "{text}");
        }
        for text in [
            "plugins { id(\"x\") }\ndependencies {\n  implementation(project(\":core\"))\n  testImplementation(project(\":testing\")) // one\n}",
            "android { namespace = \"a\" }\nval f = rootProject.file(\"x\")\nval n = rootProject.name\nsubprojects { }",
            "tasks.register(\"configureThings\")\nval gradleVersion = gradle.gradleVersion",
        ] {
            assert!(!configures_others(text.as_bytes()), "{text}");
        }
        let dir = tree("cross", &[("settings.gradle.kts", "include(\":app\", \":lib\")\n"), ("app/build.gradle.kts", "allprojects { }\n"), ("lib/build.gradle.kts", "dependencies { implementation(project(\":app\")) }\n")]);
        let s = Snapshot::of(&dir);
        assert_eq!(s.confined_to("app/build.gradle.kts"), None);
        assert_eq!(s.confined_to("lib/build.gradle.kts"), Some("lib"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_change_is_confined_to_a_module_or_not() {
        let s = Snapshot { hashes: BTreeMap::new(), logic: vec!["buildSrc".into(), "plugins".into()], cross: BTreeSet::new() };
        assert_eq!(s.confined_to("app/build.gradle.kts"), Some("app"));
        assert_eq!(s.confined_to("core/ui/build.gradle"), Some("core/ui"));
        assert_eq!(s.confined_to("core/ui/gradle.lockfile"), Some("core/ui"));
        assert_eq!(s.confined_to("core/ui/gradle.properties"), Some("core/ui"));
        for global in [
            "build.gradle.kts",
            "gradle.properties",
            "settings.gradle.kts",
            "gradle.lockfile",
            "gradle/libs.versions.toml",
            "gradle/wrapper/gradle-wrapper.properties",
            "gradle/deps.gradle",
            "app/settings.gradle.kts",
            "plugins/build.gradle.kts",
            "plugins/convention/build.gradle.kts",
            "plugins/src/main/kotlin/Versions.kt",
            "buildSrc/build.gradle.kts",
            "../shared/build.gradle.kts",
        ] {
            assert_eq!(s.confined_to(global), None, "{global}");
        }
    }

    #[test]
    fn properties_and_catalogs_are_read_as_their_entries() {
        let p = |t: &str| properties(t.as_bytes());
        assert_eq!(p("# c\n! c\n\n a = 1\nb:2\nc 3\nd\\=e=4\nlong=x\\\n   y\na=5\n"), [("b".into(), "2".into()), ("c".into(), "3".into()), ("d\\=e".into(), "4".into()), ("long".into(), "xy".into()), ("a".into(), "5".into())]);
        let c = |t: &str| catalog_entries(t.as_bytes());
        assert_eq!(
            c("[versions] # v\nagp = \"8.1\"\n[ libraries ]\na-b = { module = \"g:a\", version.ref = \"agp\" }\n[bundles]\nall = [\n  \"a-b\", # one\n  \"c\"\n]\n"),
            Some(vec![("[versions]\tagp".into(), "\"8.1\"".into()), ("[libraries]\ta-b".into(), "{module=\"g:a\",version.ref=\"agp\"}".into()), ("[bundles]\tall".into(), "[\"a-b\",\"c\"]".into())])
        );
        assert_eq!(c("[versions]\nx = \"a = b # c\"\n"), Some(vec![("[versions]\tx".into(), "\"a = b # c\"".into())]));
        // What this does not read counts byte for byte.
        assert_eq!(c("[versions]\nx = \"\"\"\nmany\n\"\"\"\n"), None);
        assert_eq!(c("[versions]\nnonsense\n"), None);
        assert_eq!(c("[versions]\nx = [\n"), None);
        assert_ne!(hash_text("libs.versions.toml", b"[versions]\nnonsense\n"), hash_text("libs.versions.toml", b"[versions]\nnonsense \n"));
    }

    #[test]
    fn included_builds_are_read_from_the_settings() {
        let s = "// includeBuild(\"no\")\npluginManagement {\n  includeBuild('./build-logic/')\n  repositories { google() }\n}\n/* includeBuild(\"no\") */\nincludeBuild(\"lib\")\n";
        assert_eq!(include_builds(s), IncludedBuilds { logic: vec!["build-logic".into()], other: vec!["lib".into()], computed: false });
        assert_eq!(include_builds("pluginManagement { repositories { includeBuild \"p\" } }"), IncludedBuilds { logic: vec!["p".into()], other: vec![], computed: false });
        assert!(include_builds("includeBuild(dir)").computed);
        assert!(include_builds("includeBuild(\"$x/y\")").computed);
    }

    #[test]
    fn external_include_build_hashes_build_scripts_only() {
        let root = std::env::temp_dir().join(format!("greenlight-ext-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let app = root.join("app");
        let shared = root.join("shared");
        std::fs::create_dir_all(shared.join("src/main/kotlin")).unwrap();
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("settings.gradle.kts"), "includeBuild(\"../shared\")\n").unwrap();
        std::fs::write(shared.join("build.gradle.kts"), "plugins { kotlin(\"jvm\") }\n").unwrap();
        std::fs::write(shared.join("src/main/kotlin/Foo.kt"), "class Foo\n").unwrap();

        let k0 = staleness_key(&app);
        std::fs::write(shared.join("src/main/kotlin/Foo.kt"), "class Bar\n").unwrap();
        assert_eq!(staleness_key(&app), k0, "external non-plugin Kotlin source changes must not invalidate key");

        std::fs::write(shared.join("build.gradle.kts"), "plugins { kotlin(\"android\") }\n").unwrap();
        assert_ne!(staleness_key(&app), k0, "external build script change must invalidate key");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn changed_names_the_files_that_differ_are_new_or_gone() {
        let map = |e: &[(&str, &str)]| e.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>();
        let then = map(&[("a", "1"), ("b", "1"), ("c", "1")]);
        let now = map(&[("a", "1"), ("b", "2"), ("d", "1")]);
        assert_eq!(changed(&then, &now), ["b", "c", "d"]);
        assert!(changed(&then, &then).is_empty());
    }
}
