//! Portable paths in the model: a path under the Gradle user home, the Android SDK, the JDK or the
//! project itself is written with a placeholder for that directory, and read back under the
//! reading machine's own.
//!
//! | Placeholder         | Read from                                    | Default when unset                    |
//! |---------------------|----------------------------------------------|---------------------------------------|
//! | `$GRADLE_USER_HOME` | `GRADLE_USER_HOME`                           | `~/.gradle`                           |
//! | `$ANDROID_HOME`     | `ANDROID_HOME`, else `ANDROID_SDK_ROOT`      | Android Studio's: `~/Library/Android/sdk` (macOS), `~/Android/Sdk` (Linux), `%LOCALAPPDATA%\Android\Sdk` (Windows) |
//! | `$JAVA_HOME`        | `JAVA_HOME`                                  | none                                  |
//! | `$ROOT`             | the project's root (where the model is)      | -                                     |
//!
//! `~` is `HOME` (`USERPROFILE` on Windows, then `HOME`). An empty variable counts as unset, and a
//! relative one (`GRADLE_USER_HOME=.gradle`) is taken from the current directory.
//!
//! A path is written with the placeholder of the first of these directories (in the order above)
//! it starts with, as a whole path component: a JDK Gradle downloaded into `~/.gradle/jdks` is
//! `$GRADLE_USER_HOME/jdks/…`, whose name says which JDK it is, even when it is also `JAVA_HOME`.
//! What follows is written with `/`. Windows paths (a drive letter, or `\\server`) match whatever
//! their case and separators: `C:\Users\x\.gradle` matches `c:/users/x/.gradle/caches/…`. Other
//! paths are written as they are, and a model of absolute paths only (as every model before
//! format version 2) reads as before. The model also records the writer's own directories (its
//! `home` records).
//!
//! On reading ([`Homes::resolve`]), `$NAME/rest` becomes the reader's directory followed by
//! `rest`, with the directory's separator (`\` when it has one), when that file exists; else the
//! writer's directory followed by `rest`, when that one exists (the same machine, run with another
//! environment: a hook without `JAVA_HOME`); else the reader's, which `check` then reports as gone.
//! A placeholder that neither machine has a directory for stays as it is written: the file is then
//! not found, and `check` says which variable is missing.
//!
//! ```
//! use greenlight::model::portable::Homes;
//! use std::path::Path;
//!
//! let writer = Homes::from_lookup(|name| (name == "GRADLE_USER_HOME").then(|| "/home/ci/.gradle".to_string()), false);
//! let reader = Homes::from_lookup(|name| (name == "GRADLE_USER_HOME").then(|| r"C:\Users\me\.gradle".to_string()), true);
//! let written = writer.portable(Path::new("/home/ci/.gradle/caches/a.jar"));
//! assert_eq!(written, "$GRADLE_USER_HOME/caches/a.jar");
//! assert_eq!(reader.expand(&written), Path::new(r"C:\Users\me\.gradle\caches\a.jar"));
//! ```

use std::path::{Path, PathBuf};

/// The placeholders, in the order a path is matched against them.
pub const NAMES: [&str; 4] = ["GRADLE_USER_HOME", "ANDROID_HOME", "JAVA_HOME", "ROOT"];

/// The placeholders whose files a library bundle holds, each in a directory of that name: the
/// project's own (`$ROOT`) come with its checkout.
pub const BUNDLED: [&str; 3] = ["GRADLE_USER_HOME", "ANDROID_HOME", "JAVA_HOME"];

/// The placeholder a path as [`Homes::portable`] writes it starts with, and the rest after it
/// (from its `/`).
pub fn split(field: &str) -> Option<(&'static str, &str)> {
    placeholder(field)
}

/// The directories the placeholders stand for on one machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Homes {
    /// Each known directory: its placeholder name, the directory as the environment says it, and
    /// other spellings of it a path may start with (its canonical form, when that differs).
    homes: Vec<(&'static str, String, Vec<String>)>,
}

impl Homes {
    /// No directory known: paths are written and read as they are.
    pub fn none() -> Homes {
        Homes::default()
    }

    /// This process's environment, with the defaults above for this platform. A relative
    /// directory is taken from the current directory; one that exists is also matched under its
    /// canonical path (a `JAVA_HOME` that is a symbolic link).
    pub fn from_env() -> Homes {
        let cwd = std::env::current_dir().ok();
        Homes::from_lookup_on(|name| std::env::var(name).ok(), Os::this()).absolute(cwd.as_deref())
    }

    /// Each directory made absolute against `cwd` (a relative one is dropped when there is no
    /// `cwd`), with its canonical spelling added when it exists and differs.
    fn absolute(mut self, cwd: Option<&Path>) -> Homes {
        self.homes.retain_mut(|(_, dir, _)| {
            // Absolute in either platform's spelling (on Windows `/jdk` is not `is_absolute`).
            if dir.starts_with(['/', '\\']) || Path::new(dir.as_str()).is_absolute() || is_windows_path(dir) {
                return true;
            }
            match cwd {
                Some(cwd) => {
                    // Joined in the current directory's own style (`Path::join` would put a `\` after
                    // a `/`-spelled directory on Windows).
                    let base = cwd.to_string_lossy();
                    let sep = if is_windows_path(&base) && !base.contains('/') { '\\' } else { '/' };
                    let rel = dir.trim_start_matches("./").trim_start_matches(".\\");
                    *dir = format!("{}{sep}{rel}", base.trim_end_matches(['/', '\\']));
                    true
                }
                None => false,
            }
        });
        for (_, dir, also) in &mut self.homes {
            also.extend(canonical_spelling(dir));
        }
        self
    }

    /// The same directories, and `root` as `$ROOT`: the project's own files (`files("libs/x.jar")`)
    /// are then read under the reader's checkout, wherever it is.
    pub fn with_root(mut self, root: &Path) -> Homes {
        self.homes.retain(|(n, _, _)| *n != "ROOT");
        let dir = root.to_string_lossy().into_owned();
        let also = canonical_spelling(&dir).into_iter().collect();
        self.homes.push(("ROOT", dir, also));
        self
    }

    /// The directories as the variables `var` looks up say, with the defaults of Windows
    /// (`windows`) or of Linux. For tests, and for reading another machine's model.
    pub fn from_lookup(var: impl Fn(&str) -> Option<String>, windows: bool) -> Homes {
        Homes::from_lookup_on(var, if windows { Os::Windows } else { Os::Linux })
    }

    fn from_lookup_on(var: impl Fn(&str) -> Option<String>, os: Os) -> Homes {
        let var = |name: &str| var(name).filter(|v| !v.trim().is_empty());
        let user_home = match os {
            Os::Windows => var("USERPROFILE").or_else(|| var("HOME")),
            _ => var("HOME"),
        };
        let under = |base: &str, parts: &[&str]| {
            let sep = if base.contains('\\') || (os == Os::Windows && !base.contains('/')) { "\\" } else { "/" };
            let mut s = base.trim_end_matches(['/', '\\']).to_string();
            for p in parts {
                s.push_str(sep);
                s.push_str(p);
            }
            s
        };
        let gradle = var("GRADLE_USER_HOME").or_else(|| user_home.as_deref().map(|h| under(h, &[".gradle"])));
        let android = var("ANDROID_HOME").or_else(|| var("ANDROID_SDK_ROOT")).or_else(|| match os {
            Os::Windows => var("LOCALAPPDATA").map(|l| under(&l, &["Android", "Sdk"])),
            Os::Mac => user_home.as_deref().map(|h| under(h, &["Library", "Android", "sdk"])),
            Os::Linux => user_home.as_deref().map(|h| under(h, &["Android", "Sdk"])),
        });
        let java = var("JAVA_HOME");
        let mut homes = Homes::default();
        for (name, dir) in NAMES.into_iter().zip([gradle, android, java]) {
            if let Some(dir) = dir {
                homes.add(name, dir);
            }
        }
        homes
    }

    /// The writer's directories, as the model's `home` records give them (placeholder name and
    /// directory; a name that is not a placeholder is skipped).
    pub fn from_records<'a>(records: impl IntoIterator<Item = (&'a str, &'a str)>) -> Homes {
        let mut homes = Homes::default();
        for (name, dir) in records {
            if let Some(name) = NAMES.into_iter().find(|n| *n == name) {
                if homes.get(name).is_none() {
                    homes.add(name, dir.to_string());
                }
            }
        }
        homes
    }

    fn add(&mut self, name: &'static str, dir: String) {
        // A root (`/`, `C:\`) would stand for every path.
        let t = trimmed(&dir);
        if !(t.is_empty() || (t.len() == 2 && is_windows_path(t))) {
            self.homes.push((name, dir, Vec::new()));
        }
    }

    /// A library bundle's directories (`greenlight model --bundle DIR`): each placeholder of
    /// [`BUNDLED`] stands for `dir/<NAME>`.
    pub fn bundle(dir: &Path) -> Homes {
        let mut h = Homes::default();
        for name in BUNDLED {
            h.homes.push((name, dir.join(name).to_string_lossy().into_owned(), Vec::new()));
        }
        h
    }

    /// The directory placeholder `name` (`"JAVA_HOME"`) stands for here, if any.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.homes.iter().find(|(n, _, _)| *n == name).map(|(_, d, _)| d.as_str())
    }

    /// Each placeholder known here and its directory, for the model's `home` records.
    pub fn records(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.homes.iter().map(|(n, d, _)| (*n, d.as_str()))
    }

    /// `path` as the model writes it: with the placeholder of the first directory (in the order
    /// of [`NAMES`]) it is under, the rest with `/`; else as it is.
    pub fn portable(&self, path: &Path) -> String {
        let text = path.to_string_lossy();
        for name in NAMES {
            for (_, dir, also) in self.homes.iter().filter(|(n, _, _)| *n == name) {
                if let Some(rest) = std::iter::once(dir).chain(also).find_map(|d| strip_dir(&text, d)) {
                    return format!("${name}{}", rest.replace('\\', "/"));
                }
            }
        }
        text.into_owned()
    }

    /// A path field of the model as this machine reads it: a placeholder replaced by its
    /// directory, if it is known here.
    pub fn expand(&self, field: &str) -> PathBuf {
        self.expand_known(field).unwrap_or_else(|| PathBuf::from(field))
    }

    /// `field` with its placeholder replaced, when that is known here; `field` itself when it has
    /// no placeholder.
    fn expand_known(&self, field: &str) -> Option<PathBuf> {
        let Some((name, rest)) = placeholder(field) else { return Some(PathBuf::from(field)) };
        let dir = self.get(name)?;
        let base = dir.trim_end_matches(['/', '\\']);
        let rest = if dir.contains('\\') { rest.replace('/', "\\") } else { rest.to_string() };
        Some(PathBuf::from(format!("{base}{rest}")))
    }

    /// A path field of the model as this machine reads it, `writer` being the directories the
    /// model records for the machine that wrote it: under this machine's directory when `exists`
    /// says the file is there, else under the writer's when it is there, else under this
    /// machine's (a file that is gone), else as written (a placeholder known to neither).
    pub fn resolve(&self, field: &str, writer: &Homes, exists: impl Fn(&Path) -> bool) -> PathBuf {
        let here = self.expand_known(field);
        let Some(there) = placeholder(field).and_then(|_| writer.expand_known(field)) else {
            return here.unwrap_or_else(|| PathBuf::from(field));
        };
        if here.as_deref() == Some(there.as_path()) {
            return there;
        }
        if let Some(p) = here.as_deref().filter(|p| exists(p)) {
            return p.to_path_buf();
        }
        if exists(&there) {
            return there;
        }
        here.unwrap_or_else(|| PathBuf::from(field))
    }

    /// The placeholder a path field starts with, if this machine has no directory for it.
    pub fn unknown(&self, field: &str) -> Option<&'static str> {
        placeholder(field).map(|(name, _)| name).filter(|name| self.get(name).is_none())
    }
}

/// The placeholder a path read from a model still starts with: one neither machine had a
/// directory for.
pub fn unresolved(path: &Path) -> Option<&'static str> {
    placeholder(path.to_str()?).map(|(name, _)| name)
}

/// The Java release of the JDK whose `java.base` is at `java_base` (`…/jmods/java.base.jmod`,
/// `…/jre/lib/rt.jar`): the `JAVA_VERSION` of its `release` file (`21.0.2`, `1.8.0_392`).
pub fn jdk_release(java_base: &Path) -> Option<String> {
    java_base.ancestors().skip(1).take(3).find_map(|dir| {
        let text = std::fs::read_to_string(dir.join("release")).ok()?;
        text.lines().find_map(|l| Some(l.strip_prefix("JAVA_VERSION=")?.trim().trim_matches('"').to_string()))
    })
}

/// The feature release of a `JAVA_VERSION` (`21.0.2` → `21`, `1.8.0_392` → `8`): the JDKs of one
/// feature release have the same `java.base` API.
pub fn java_feature(version: &str) -> &str {
    let v = version.strip_prefix("1.").unwrap_or(version);
    v.split(|c: char| !c.is_ascii_digit()).next().unwrap_or(v)
}

/// The canonical spelling of an existing directory, when it differs from `dir`.
fn canonical_spelling(dir: &str) -> Option<String> {
    let c = crate::paths::canonical(Path::new(dir)).ok()?.to_string_lossy().into_owned();
    (c != dir).then_some(c)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Os {
    Windows,
    Mac,
    Linux,
}

impl Os {
    fn this() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Mac
        } else {
            Os::Linux
        }
    }
}

/// `$NAME` and what follows it (empty, or starting with a separator), for a known placeholder.
fn placeholder(field: &str) -> Option<(&'static str, &str)> {
    let after = field.strip_prefix('$')?;
    NAMES.into_iter().find_map(|name| {
        let rest = after.strip_prefix(name)?;
        (rest.is_empty() || rest.starts_with(['/', '\\'])).then_some((name, rest))
    })
}

fn trimmed(dir: &str) -> &str {
    dir.trim_end_matches(['/', '\\'])
}

/// A Windows path: a drive letter (`C:`) or a UNC path (`\\server`).
fn is_windows_path(p: &str) -> bool {
    let b = p.as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':') || p.starts_with("\\\\") || p.starts_with("//")
}

/// What follows directory `dir` in `path` (empty, or starting with a separator), if `path` is
/// `dir` or under it. Windows paths compare without case, `/` and `\` alike.
fn strip_dir<'p>(path: &'p str, dir: &str) -> Option<&'p str> {
    let dir = trimmed(dir);
    if dir.is_empty() {
        return None;
    }
    let windows = is_windows_path(dir);
    let (pb, db) = (path.as_bytes(), dir.as_bytes());
    if pb.len() < db.len() {
        return None;
    }
    let same = |a: u8, b: u8| {
        if windows {
            let sep = |c: u8| c == b'/' || c == b'\\';
            (sep(a) && sep(b)) || a.eq_ignore_ascii_case(&b)
        } else {
            a == b
        }
    };
    if !pb.iter().zip(db).all(|(&a, &b)| same(a, b)) {
        return None;
    }
    let rest = &path[dir.len()..];
    let boundary = rest.is_empty() || rest.starts_with('/') || (windows && rest.starts_with('\\'));
    boundary.then_some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string())
    }

    #[test]
    fn the_three_homes_and_their_defaults() {
        let h = Homes::from_lookup_on(env(&[("HOME", "/home/me")]), Os::Linux);
        assert_eq!(h.get("GRADLE_USER_HOME"), Some("/home/me/.gradle"));
        assert_eq!(h.get("ANDROID_HOME"), Some("/home/me/Android/Sdk"));
        assert_eq!(h.get("JAVA_HOME"), None);
        let h = Homes::from_lookup_on(env(&[("HOME", "/Users/me/")]), Os::Mac);
        assert_eq!(h.get("GRADLE_USER_HOME"), Some("/Users/me/.gradle"));
        assert_eq!(h.get("ANDROID_HOME"), Some("/Users/me/Library/Android/sdk"));
        let h = Homes::from_lookup_on(env(&[("USERPROFILE", r"C:\Users\me"), ("HOME", "/c/Users/me"), ("LOCALAPPDATA", r"C:\Users\me\AppData\Local")]), Os::Windows);
        assert_eq!(h.get("GRADLE_USER_HOME"), Some(r"C:\Users\me\.gradle"));
        assert_eq!(h.get("ANDROID_HOME"), Some(r"C:\Users\me\AppData\Local\Android\Sdk"));
        // The variables over the defaults; ANDROID_SDK_ROOT when ANDROID_HOME is not set; empty is unset.
        let h = Homes::from_lookup_on(env(&[("HOME", "/h"), ("GRADLE_USER_HOME", "/g"), ("ANDROID_HOME", ""), ("ANDROID_SDK_ROOT", "/sdk"), ("JAVA_HOME", "/jdk")]), Os::Linux);
        assert_eq!((h.get("GRADLE_USER_HOME"), h.get("ANDROID_HOME"), h.get("JAVA_HOME")), (Some("/g"), Some("/sdk"), Some("/jdk")));
        // A root would stand for every path.
        let h = Homes::from_lookup_on(env(&[("GRADLE_USER_HOME", "/"), ("JAVA_HOME", "C:\\")]), Os::Linux);
        assert_eq!(h, Homes::none());
        // ROOT is the project's, never a variable.
        assert_eq!(Homes::from_lookup_on(env(&[("ROOT", "/r")]), Os::Linux).get("ROOT"), None);
    }

    #[test]
    fn unix_paths_round_trip() {
        let h = Homes::from_lookup_on(env(&[("HOME", "/home/me"), ("ANDROID_HOME", "/opt/sdk"), ("JAVA_HOME", "/opt/jdk-21")]), Os::Linux).with_root(Path::new("/work/app"));
        let cases = [
            ("/home/me/.gradle/caches/modules-2/files-2.1/g/a/1/x/a-1.jar", "$GRADLE_USER_HOME/caches/modules-2/files-2.1/g/a/1/x/a-1.jar"),
            ("/opt/sdk/platforms/android-35/android.jar", "$ANDROID_HOME/platforms/android-35/android.jar"),
            ("/opt/jdk-21/jmods/java.base.jmod", "$JAVA_HOME/jmods/java.base.jmod"),
            ("/work/app/libs/local.jar", "$ROOT/libs/local.jar"),
            // A whole component only.
            ("/home/me/.gradle-old/a.jar", "/home/me/.gradle-old/a.jar"),
            ("/opt/sdk2/a.jar", "/opt/sdk2/a.jar"),
            ("/work/app2/a.jar", "/work/app2/a.jar"),
            ("/elsewhere/libs/a.jar", "/elsewhere/libs/a.jar"),
            ("/opt/sdk", "$ANDROID_HOME"),
        ];
        for (path, written) in cases {
            assert_eq!(h.portable(Path::new(path)), written, "{path}");
            assert_eq!(h.expand(written), PathBuf::from(path), "{written}");
        }
    }

    #[test]
    fn the_first_placeholder_wins_not_the_longest() {
        // A JDK Gradle downloaded is `$GRADLE_USER_HOME/jdks/…`, even when it is JAVA_HOME: its
        // directory's name says which JDK it is, and JAVA_HOME changes from shell to shell.
        let h = Homes::from_lookup_on(env(&[("HOME", "/home/me"), ("JAVA_HOME", "/home/me/.gradle/jdks/jdk-21")]), Os::Linux);
        assert_eq!(h.portable(Path::new("/home/me/.gradle/jdks/jdk-21/jmods/java.base.jmod")), "$GRADLE_USER_HOME/jdks/jdk-21/jmods/java.base.jmod");
        // A Gradle home kept in the checkout (a CI cache) is the Gradle home.
        let h = Homes::from_lookup_on(env(&[("GRADLE_USER_HOME", "/work/app/.gradle")]), Os::Linux).with_root(Path::new("/work/app"));
        assert_eq!(h.portable(Path::new("/work/app/.gradle/caches/a.jar")), "$GRADLE_USER_HOME/caches/a.jar");
        assert_eq!(h.portable(Path::new("/work/app/libs/b.jar")), "$ROOT/libs/b.jar");
    }

    #[test]
    fn relative_directories_are_taken_from_the_current_directory() {
        let h = Homes::from_lookup_on(env(&[("GRADLE_USER_HOME", ".gradle"), ("JAVA_HOME", "/jdk")]), Os::Linux);
        let at = h.clone().absolute(Some(Path::new("/work/app")));
        assert_eq!(at.get("GRADLE_USER_HOME"), Some("/work/app/.gradle"));
        assert_eq!(at.get("JAVA_HOME"), Some("/jdk"));
        assert_eq!(at.portable(Path::new("/work/app/.gradle/caches/a.jar")), "$GRADLE_USER_HOME/caches/a.jar");
        // Read back as an absolute path, whatever the reader's current directory.
        assert_eq!(at.expand("$GRADLE_USER_HOME/caches/a.jar"), PathBuf::from("/work/app/.gradle/caches/a.jar"));
        // With no current directory a relative one is not used at all.
        assert_eq!(h.absolute(None).get("GRADLE_USER_HOME"), None);
    }

    #[test]
    fn a_model_moves_between_machines() {
        let ci = Homes::from_lookup_on(env(&[("HOME", "/home/runner"), ("ANDROID_HOME", "/usr/local/lib/android/sdk"), ("JAVA_HOME", "/opt/hostedtoolcache/jdk/21")]), Os::Linux)
            .with_root(Path::new("/home/runner/work/app/app"));
        let mac = Homes::from_lookup_on(env(&[("HOME", "/Users/me"), ("JAVA_HOME", "/Library/Java/jdk-21/Contents/Home")]), Os::Mac).with_root(Path::new("/Users/me/src/app"));
        let win = Homes::from_lookup_on(env(&[("USERPROFILE", r"C:\Users\me"), ("LOCALAPPDATA", r"C:\Users\me\AppData\Local"), ("JAVA_HOME", r"C:\jdk-21\")]), Os::Windows);
        let jar = ci.portable(Path::new("/home/runner/.gradle/caches/a.jar"));
        let boot = ci.portable(Path::new("/usr/local/lib/android/sdk/platforms/android-35/android.jar"));
        let jdk = ci.portable(Path::new("/opt/hostedtoolcache/jdk/21/jmods/java.base.jmod"));
        let local = ci.portable(Path::new("/home/runner/work/app/app/libs/x.jar"));
        assert_eq!(local, "$ROOT/libs/x.jar");
        assert_eq!(mac.expand(&jar), PathBuf::from("/Users/me/.gradle/caches/a.jar"));
        assert_eq!(mac.expand(&boot), PathBuf::from("/Users/me/Library/Android/sdk/platforms/android-35/android.jar"));
        assert_eq!(mac.expand(&jdk), PathBuf::from("/Library/Java/jdk-21/Contents/Home/jmods/java.base.jmod"));
        assert_eq!(mac.expand(&local), PathBuf::from("/Users/me/src/app/libs/x.jar"));
        assert_eq!(win.expand(&jar), PathBuf::from(r"C:\Users\me\.gradle\caches\a.jar"));
        assert_eq!(win.expand(&boot), PathBuf::from(r"C:\Users\me\AppData\Local\Android\Sdk\platforms\android-35\android.jar"));
        assert_eq!(win.expand(&jdk), PathBuf::from(r"C:\jdk-21\jmods\java.base.jmod"));
        let win = win.with_root(Path::new(r"D:\a\app"));
        assert_eq!(win.expand(&local), PathBuf::from(r"D:\a\app\libs\x.jar"));
    }

    #[test]
    fn the_writers_directory_is_used_when_the_file_is_not_under_the_readers() {
        let writer = Homes::from_lookup_on(env(&[("GRADLE_USER_HOME", "/custom/gradle"), ("JAVA_HOME", "/jdks/a")]), Os::Linux);
        let records: Vec<(&str, &str)> = writer.records().collect();
        assert_eq!(records, [("GRADLE_USER_HOME", "/custom/gradle"), ("JAVA_HOME", "/jdks/a")]);
        let recorded = Homes::from_records(records.iter().copied().chain([("NOT_A_HOME", "/x")]));
        assert_eq!(recorded, writer);
        // The same machine, run from a hook with only HOME set: neither variable is.
        let hook = Homes::from_lookup_on(env(&[("HOME", "/home/me")]), Os::Linux);
        let on_disk = |p: &Path| p.starts_with("/custom/gradle") || p.starts_with("/jdks/a");
        assert_eq!(hook.resolve("$GRADLE_USER_HOME/caches/a.jar", &recorded, on_disk), PathBuf::from("/custom/gradle/caches/a.jar"));
        assert_eq!(hook.resolve("$JAVA_HOME/jmods/java.base.jmod", &recorded, on_disk), PathBuf::from("/jdks/a/jmods/java.base.jmod"));
        // The reader's own directory first, when the file is there.
        let elsewhere = Homes::from_lookup_on(env(&[("HOME", "/home/me")]), Os::Linux);
        let both = |p: &Path| on_disk(p) || p.starts_with("/home/me/.gradle");
        assert_eq!(elsewhere.resolve("$GRADLE_USER_HOME/caches/a.jar", &recorded, both), PathBuf::from("/home/me/.gradle/caches/a.jar"));
        // Neither there: the reader's (reported gone), or as written when the reader has none.
        let nowhere = |_: &Path| false;
        assert_eq!(hook.resolve("$GRADLE_USER_HOME/caches/a.jar", &recorded, nowhere), PathBuf::from("/home/me/.gradle/caches/a.jar"));
        assert_eq!(hook.resolve("$JAVA_HOME/jmods/java.base.jmod", &recorded, nowhere), PathBuf::from("$JAVA_HOME/jmods/java.base.jmod"));
        assert_eq!(unresolved(Path::new("$JAVA_HOME/jmods/java.base.jmod")), Some("JAVA_HOME"));
        assert_eq!(unresolved(Path::new("/jdks/a/jmods/java.base.jmod")), None);
        // An absolute path is itself.
        assert_eq!(hook.resolve("/abs/a.jar", &recorded, nowhere), PathBuf::from("/abs/a.jar"));
    }

    #[test]
    fn a_jdks_release_and_feature_version() {
        let dir = std::env::temp_dir().join(format!("greenlight-jdk-release-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("jdk21/jmods")).unwrap();
        std::fs::create_dir_all(dir.join("jdk8/jre/lib")).unwrap();
        std::fs::write(dir.join("jdk21/release"), "IMPLEMENTOR=\"Eclipse Adoptium\"\nJAVA_VERSION=\"21.0.2\"\n").unwrap();
        std::fs::write(dir.join("jdk8/release"), "JAVA_VERSION=\"1.8.0_392\"\n").unwrap();
        assert_eq!(jdk_release(&dir.join("jdk21/jmods/java.base.jmod")).as_deref(), Some("21.0.2"));
        assert_eq!(jdk_release(&dir.join("jdk8/jre/lib/rt.jar")).as_deref(), Some("1.8.0_392"));
        assert_eq!(jdk_release(&dir.join("none/jmods/java.base.jmod")), None);
        assert_eq!((java_feature("21.0.2"), java_feature("1.8.0_392"), java_feature("17"), java_feature("22-ea")), ("21", "8", "17", "22"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn windows_paths_of_either_separator_and_any_case() {
        let back = Homes::from_lookup_on(env(&[("USERPROFILE", r"C:\Users\x")]), Os::Windows);
        let fwd = Homes::from_lookup_on(env(&[("GRADLE_USER_HOME", "C:/Users/x/.gradle")]), Os::Windows);
        for h in [&back, &fwd] {
            for path in [r"C:\Users\x\.gradle\caches\a.jar", "C:/Users/x/.gradle/caches/a.jar", r"c:\users\X\.GRADLE\caches\a.jar", r"C:\Users\x\.gradle/caches\a.jar"] {
                assert_eq!(h.portable(Path::new(path)), "$GRADLE_USER_HOME/caches/a.jar", "{path}");
            }
            assert_eq!(h.portable(Path::new(r"C:\Users\x\.gradlew\a.jar")), r"C:\Users\x\.gradlew\a.jar");
            assert_eq!(h.portable(Path::new(r"D:\Users\x\.gradle\a.jar")), r"D:\Users\x\.gradle\a.jar");
        }
        // Read back with the directory's own separator.
        assert_eq!(back.expand("$GRADLE_USER_HOME/caches/a.jar"), PathBuf::from(r"C:\Users\x\.gradle\caches\a.jar"));
        assert_eq!(fwd.expand("$GRADLE_USER_HOME/caches/a.jar"), PathBuf::from("C:/Users/x/.gradle/caches/a.jar"));
        // A model written on Windows reads on Linux.
        let linux = Homes::from_lookup_on(env(&[("HOME", "/home/x")]), Os::Linux);
        assert_eq!(linux.expand(&back.portable(Path::new(r"C:\Users\x\.gradle\caches\a.jar"))), PathBuf::from("/home/x/.gradle/caches/a.jar"));
        // Unix directories compare exactly.
        let unix = Homes::from_lookup_on(env(&[("GRADLE_USER_HOME", "/Home/x/.gradle")]), Os::Linux);
        assert_eq!(unix.portable(Path::new("/home/x/.gradle/a.jar")), "/home/x/.gradle/a.jar");
    }

    #[test]
    fn placeholders_that_are_not_known_here_stay() {
        let h = Homes::from_lookup_on(env(&[("HOME", "/home/me")]), Os::Linux);
        assert_eq!(h.expand("$JAVA_HOME/jmods/java.base.jmod"), PathBuf::from("$JAVA_HOME/jmods/java.base.jmod"));
        assert_eq!(h.unknown("$JAVA_HOME/jmods/java.base.jmod"), Some("JAVA_HOME"));
        assert_eq!(h.unknown("$GRADLE_USER_HOME/a.jar"), None);
        assert_eq!(h.unknown("/abs/a.jar"), None);
        // Not a placeholder: another name, or one that runs on.
        assert_eq!(h.expand("$GRADLE_USER_HOMES/a.jar"), PathBuf::from("$GRADLE_USER_HOMES/a.jar"));
        assert_eq!(h.expand("$HOME/a.jar"), PathBuf::from("$HOME/a.jar"));
        assert_eq!(h.unknown("$HOME/a.jar"), None);
        // Nothing known: as written.
        assert_eq!(Homes::none().portable(Path::new("/home/me/.gradle/a.jar")), "/home/me/.gradle/a.jar");
    }
}
