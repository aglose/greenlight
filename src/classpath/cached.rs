//! The classpath as the rest of the program asks it: from what earlier runs learned where that
//! is kept, from the archives otherwise.
//!
//! Without a place to keep answers this is the archives and nothing more (`Classpath::open`).
//! With one (`Classpath::open_cached`), a run that finds a file for exactly these archives opens
//! none of them: a question an earlier run asked is answered from the file, and "no such class"
//! or "no such package" from the file's hashes of every name there is. The archives are opened
//! the first time neither can answer, and what they say is added to the file when the run ends
//! (`save`). The answers are the same either way: the file holds what the archives said, under
//! the question that was asked.

use super::store::{self, Loaded, R, W};
use super::{function_class, hash, parallel, slashed, threads, Ann, AnnotatedNames, ByName, Callable, Class, ClassAnns, Failure, Jars, RawMember, Stats, StdlibFunNames, TopAnns, Totals, Ty, TypeAlias, MEMO_SHARDS};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant, SystemTime};

/// A top-level name is a function or property.
pub(crate) const NAME_CALLABLE: u8 = 1;
/// A top-level name is a type alias.
pub(crate) const NAME_ALIAS: u8 = 2;

/// A file nothing has used for this long is removed when another is written.
const UNUSED: Duration = Duration::from_secs(30 * 24 * 3600);
/// A file in use is marked as used this often.
const MARK: Duration = Duration::from_secs(7 * 24 * 3600);

/// What is known of one package's top-level declarations.
#[derive(Default)]
struct Pkg {
    /// Every name it declares in Kotlin, with `NAME_CALLABLE` and `NAME_ALIAS`.
    names: OnceLock<ByName<u8>>,
    callables: RwLock<ByName<Arc<[Callable]>>>,
    aliases: RwLock<ByName<Option<Arc<TypeAlias>>>>,
}

pub struct Classpath {
    entries: Vec<PathBuf>,
    jars: OnceLock<Jars>,
    /// Where the answers are kept between runs; `None`: nowhere, and all else below is unused.
    file: Option<PathBuf>,
    key: Vec<u8>,
    loaded: Option<Loaded>,
    builtin_names: HashSet<Box<str>>,
    /// What this run had to ask the archives: the key and the answer, as the file keeps them.
    fresh: Mutex<Vec<(Vec<u8>, Vec<u8>)>>,
    classes: Vec<RwLock<ByName<Option<Arc<Class>>>>>,
    pkgs: Vec<RwLock<ByName<Arc<Pkg>>>>,
    /// The annotations asked for so far: of classes, of top-level declarations (by package,
    /// a NUL and the name) and of packages.
    class_anns: Vec<RwLock<ByName<Option<Arc<ClassAnns>>>>>,
    top_anns: RwLock<ByName<Arc<[Option<TopAnns>]>>>,
    package_anns: RwLock<ByName<Arc<[Ann]>>>,
    /// By the annotations asked for, joined. Held while one is made: it is made once.
    annotated_names: Mutex<ByName<Arc<AnnotatedNames>>>,
    stdlib_funs: OnceLock<Arc<StdlibFunNames>>,
    no_callables: Arc<[Callable]>,
    serial: AtomicBool,
    stat_cached: AtomicU64,
    stat_nanos: AtomicU64,
}

fn key1(kind: u8, a: &str) -> Vec<u8> {
    let mut k = Vec::with_capacity(1 + a.len());
    k.push(kind);
    k.extend_from_slice(a.as_bytes());
    k
}

fn key2(kind: u8, a: &str, b: &str) -> Vec<u8> {
    let mut k = Vec::with_capacity(2 + a.len() + b.len());
    k.push(kind);
    k.extend_from_slice(a.as_bytes());
    k.push(0);
    k.extend_from_slice(b.as_bytes());
    k
}

/// A file's size and the time it was last written (whole seconds, so tar-based CI caches like
/// `actions/cache` that truncate sub-second mtime stay warm), as text; `None` if it cannot be asked.
fn stamp(path: &Path) -> Option<String> {
    let m = std::fs::metadata(path).ok()?;
    let t = m.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    Some(format!("{} {}", m.len(), t.as_secs()))
}

/// The layout of the kept file's answers; raised when a change to the program alters what an
/// answer holds without altering the sources' hash (it never should).
const STORE_FORMAT: u32 = 1;

/// What the files kept between runs must have been written by: the program's version, the
/// commit and sources it was built from (not the executable's mtime, which every rebuild or
/// reinstall changes), and the store's format.
pub(crate) fn build_id() -> String {
    format!("greenlight {} {} {} fmt{}", env!("CARGO_PKG_VERSION"), env!("GREENLIGHT_GIT_SHA"), env!("GREENLIGHT_SRC_HASH"), STORE_FORMAT)
}

/// What a kept file must have been written for: this build of the program, and these archives
/// in this order, each as it is now.
fn file_key(entries: &[PathBuf]) -> Option<Vec<u8>> {
    let mut key = format!("{}\n", build_id()).into_bytes();
    // Asking the file system about several hundred archives one after the other is most of
    // what a run that reads none of them would spend on them.
    let stamps = parallel(entries, threads(), |e| stamp(e));
    for (e, stamp) in entries.iter().zip(&stamps) {
        key.extend_from_slice(e.as_os_str().as_encoded_bytes());
        key.push(0);
        key.extend_from_slice(stamp.as_deref().unwrap_or("missing").as_bytes());
        key.push(b'\n');
        // The SDK's external annotations are read with its `android.jar`.
        if let Some(zip) = super::annotations::sdk_annotations_zip(e) {
            key.extend_from_slice(self::stamp(&zip).as_deref().unwrap_or("missing").as_bytes());
            key.push(b'\n');
        }
    }
    Some(key)
}

/// The file for a list of archives: named by their paths, so that a new version of an archive
/// or of the program replaces the file and does not add one.
fn file_name(entries: &[PathBuf]) -> String {
    let mut paths = Vec::new();
    for e in entries {
        paths.extend_from_slice(e.as_os_str().as_encoded_bytes());
        paths.push(0);
    }
    format!("libs-{:016x}.bin", hash(&paths))
}

fn is_file_name(name: &str) -> bool {
    name.strip_prefix("libs-").and_then(|n| n.strip_suffix(".bin")).is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Removes the files of this kind in `dir` that nothing has used for a long time, `keep` aside.
fn sweep(dir: &Path, keep: &Path) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for entry in read.flatten() {
        let path = entry.path();
        if path == keep || !entry.file_name().to_str().is_some_and(is_file_name) {
            continue;
        }
        let old = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| now.duration_since(t).ok()).is_some_and(|age| age > UNUSED);
        if old {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// FNV-1a hash of `s` with `.` replaced by `/`, avoiding a heap allocation for typical names.
#[inline]
fn hash_slashed(s: &str) -> u64 {
    let bytes = s.as_bytes();
    if bytes.len() <= 256 {
        let mut buf = [0u8; 256];
        for (dst, &b) in buf[..bytes.len()].iter_mut().zip(bytes) {
            *dst = if b == b'.' { b'/' } else { b };
        }
        hash(&buf[..bytes.len()])
    } else {
        hash(&slashed(s))
    }
}

/// Whether the kept file says for certain that no archive has the class `fq`.
fn no_such_class_in(l: &Loaded, fq: &str) -> bool {
    let bytes = fq.as_bytes();
    if bytes.len() <= 256 {
        let mut buf = [0u8; 256];
        let name = &mut buf[..bytes.len()];
        for (dst, &b) in name.iter_mut().zip(bytes) {
            *dst = if b == b'.' { b'/' } else { b };
        }
        loop {
            if l.may_have_class(hash(name)) != Some(false) {
                return false;
            }
            match name.iter().rposition(|&b| b == b'/') {
                Some(last) => name[last] = b'$',
                None => return true,
            }
        }
    }
    let mut name = slashed(fq);
    loop {
        if l.may_have_class(hash(&name)) != Some(false) {
            return false;
        }
        match name.iter().rposition(|&b| b == b'/') {
            Some(last) => name[last] = b'$',
            None => return true,
        }
    }
}

impl Classpath {
    /// The archives, with nothing kept between runs. See `Jars::open`.
    pub fn open(entries: &[PathBuf]) -> Classpath {
        let cp = Classpath::closed(entries);
        cp.jars.get_or_init(|| Jars::open(entries));
        cp
    }

    fn closed(entries: &[PathBuf]) -> Classpath {
        Classpath {
            entries: entries.to_vec(),
            jars: OnceLock::new(),
            file: None,
            key: Vec::new(),
            loaded: None,
            builtin_names: HashSet::new(),
            fresh: Mutex::new(Vec::new()),
            classes: (0..MEMO_SHARDS).map(|_| RwLock::default()).collect(),
            pkgs: (0..MEMO_SHARDS).map(|_| RwLock::default()).collect(),
            class_anns: (0..MEMO_SHARDS).map(|_| RwLock::default()).collect(),
            top_anns: RwLock::default(),
            package_anns: RwLock::default(),
            annotated_names: Mutex::default(),
            stdlib_funs: OnceLock::new(),
            no_callables: Arc::from(Vec::new()),
            serial: AtomicBool::new(false),
            stat_cached: AtomicU64::new(0),
            stat_nanos: AtomicU64::new(0),
        }
    }

    /// The archives, with what is asked of them kept in a file in `dir` for the next run, and
    /// taken from there if an earlier run left it. Without a `dir` this is `open`.
    pub fn open_cached(entries: &[PathBuf], dir: Option<&Path>) -> Classpath {
        let (Some(dir), false) = (dir, entries.is_empty()) else { return Classpath::open(entries) };
        let Some(key) = file_key(entries) else { return Classpath::open(entries) };
        let start = Instant::now();
        let mut cp = Classpath::closed(entries);
        let file = dir.join(file_name(entries));
        cp.loaded = Loaded::open(&file, &key);
        if let Some(l) = &cp.loaded {
            cp.builtin_names = std::str::from_utf8(l.builtins()).unwrap_or("").lines().map(Box::from).collect();
            // So that a file in use is not taken for one left behind.
            let stale = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|age| age > MARK);
            if stale {
                if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&file) {
                    let _ = f.set_modified(SystemTime::now());
                }
            }
        }
        cp.file = Some(file);
        cp.key = key;
        cp.stat_nanos.fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
        cp
    }

    /// The archives, opened on the first call.
    fn jars(&self) -> &Jars {
        self.jars.get_or_init(|| {
            let jars = Jars::open(&self.entries);
            jars.set_serial(self.serial.load(Ordering::Relaxed));
            jars
        })
    }

    /// Whether the archives have been opened.
    pub fn opened(&self) -> bool {
        self.jars.get().is_some()
    }

    fn record(&self, key: Vec<u8>, answer: Vec<u8>) {
        self.fresh.lock().unwrap_or_else(|e| e.into_inner()).push((key, answer));
    }

    /// The answer an earlier run left under `key`, read by `read`; `None` if there is none or
    /// it does not read.
    fn kept<T>(&self, key: &[u8], read: impl FnOnce(&mut R) -> T) -> Option<T> {
        let blob = self.loaded.as_ref()?.get(key)?;
        let mut r = R::new(blob);
        let answer = read(&mut r);
        if !r.ok() {
            return None;
        }
        self.stat_cached.fetch_add(1, Ordering::Relaxed);
        Some(answer)
    }

    fn timed<T>(&self, f: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let out = f();
        self.stat_nanos.fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
        out
    }

    /// Whether the kept file says for certain that no archive has the class `fq`.
    fn no_such_class(&self, fq: &str) -> bool {
        let Some(l) = &self.loaded else { return false };
        if self.builtin_names.contains(fq) || function_class(fq).is_some() {
            return false;
        }
        no_such_class_in(l, fq)
    }

    /// See `Jars::class`.
    pub fn class(&self, fq: &str) -> Option<Arc<Class>> {
        if self.file.is_none() {
            return self.jars().class(fq);
        }
        let shard = &self.classes[(hash(fq.as_bytes()) >> 58) as usize % MEMO_SHARDS];
        if let Some(known) = shard.read().unwrap_or_else(|e| e.into_inner()).get(fq) {
            return known.clone();
        }
        let class = self.timed(|| {
            let key = key1(b'C', fq);
            let kept = self.kept(&key, |r| match r.u() {
                0 => None,
                _ => Some(Arc::new(r.class())),
            });
            if let Some(class) = kept {
                return class;
            }
            if self.no_such_class(fq) {
                return None;
            }
            let class = self.jars().class(fq);
            let mut w = W::new();
            match &class {
                Some(c) => {
                    w.u(1);
                    w.class(c);
                }
                None => w.u(0),
            }
            self.record(key, w.finish());
            class
        });
        shard.write().unwrap_or_else(|e| e.into_inner()).entry(fq.into()).or_insert(class).clone()
    }

    fn pkg(&self, package: &str) -> Arc<Pkg> {
        let shard = &self.pkgs[(hash(package.as_bytes()) >> 58) as usize % MEMO_SHARDS];
        if let Some(known) = shard.read().unwrap_or_else(|e| e.into_inner()).get(package) {
            return known.clone();
        }
        shard.write().unwrap_or_else(|e| e.into_inner()).entry(package.into()).or_default().clone()
    }

    /// The names `package` declares in Kotlin at its top level, and what each is.
    fn names<'a>(&self, pkg: &'a Pkg, package: &str) -> &'a ByName<u8> {
        pkg.names.get_or_init(|| {
            self.timed(|| {
                let key = key1(b'P', package);
                let kept = self.kept(&key, |r| {
                    let n = r.len();
                    (0..n).map(|_| (r.s(), r.u() as u8)).collect::<ByName<u8>>()
                });
                if let Some(names) = kept {
                    return names;
                }
                let mut names = self.jars().package_names(package);
                names.sort_unstable();
                let mut w = W::new();
                w.u(names.len() as u64);
                for (name, bits) in &names {
                    w.s(name);
                    w.u(*bits as u64);
                }
                self.record(key, w.finish());
                names.into_iter().collect()
            })
        })
    }

    /// See `Jars::callables`.
    pub fn callables(&self, package: &str, name: &str) -> Arc<[Callable]> {
        if self.file.is_none() {
            return self.jars().callables(package, name);
        }
        if !self.has_package(package) {
            return self.no_callables.clone();
        }
        let pkg = self.pkg(package);
        if self.names(&pkg, package).get(name).is_none_or(|bits| bits & NAME_CALLABLE == 0) {
            return self.no_callables.clone();
        }
        if let Some(known) = pkg.callables.read().unwrap_or_else(|e| e.into_inner()).get(name) {
            return known.clone();
        }
        let found = self.timed(|| {
            let key = key2(b'F', package, name);
            let kept = self.kept(&key, |r| {
                let n = r.len();
                (0..n).map(|_| r.callable()).collect::<Arc<[Callable]>>()
            });
            if let Some(found) = kept {
                return found;
            }
            let found = self.jars().callables(package, name);
            let mut w = W::new();
            w.u(found.len() as u64);
            found.iter().for_each(|c| w.callable(c));
            self.record(key, w.finish());
            found
        });
        let kept = pkg.callables.write().unwrap_or_else(|e| e.into_inner()).entry(name.into()).or_insert(found).clone();
        kept
    }

    /// See `Jars::has_package`.
    pub fn has_package(&self, package: &str) -> bool {
        match &self.loaded {
            Some(l) => l.has_package(hash_slashed(package)),
            None => self.jars().has_package(package),
        }
    }

    /// See `Jars::has_classifier`. Asked of the archives each time.
    pub fn has_classifier(&self, package: &str, simple: &str) -> bool {
        self.jars().has_classifier(package, simple)
    }

    /// See `Jars::names_in`.
    pub fn names_in(&self, package: &str) -> Vec<Box<str>> {
        if self.file.is_none() {
            return self.jars().names_in(package);
        }
        if !self.has_package(package) {
            return Vec::new();
        }
        self.timed(|| {
            let key = key1(b'N', package);
            if let Some(names) = self.kept(&key, |r| r.names()) {
                return names;
            }
            let names = self.jars().names_in(package);
            let mut w = W::new();
            w.names(&names);
            self.record(key, w.finish());
            names
        })
    }

    /// See `Jars::typealias_decl`.
    pub fn typealias_decl(&self, fq: &str) -> Option<Arc<TypeAlias>> {
        if self.file.is_none() {
            return self.jars().typealias_decl(fq);
        }
        let (package, name) = fq.rsplit_once('.').unwrap_or(("", fq));
        if !self.has_package(package) {
            return None;
        }
        let pkg = self.pkg(package);
        if self.names(&pkg, package).get(name).is_none_or(|bits| bits & NAME_ALIAS == 0) {
            return None;
        }
        if let Some(known) = pkg.aliases.read().unwrap_or_else(|e| e.into_inner()).get(name) {
            return known.clone();
        }
        let found = self.timed(|| {
            let key = key1(b'A', fq);
            let kept = self.kept(&key, |r| match r.u() {
                0 => None,
                _ => Some(Arc::new(r.alias())),
            });
            if let Some(found) = kept {
                return found;
            }
            let found = self.jars().typealias_decl(fq);
            let mut w = W::new();
            match &found {
                Some(a) => {
                    w.u(1);
                    w.alias(a);
                }
                None => w.u(0),
            }
            self.record(key, w.finish());
            found
        });
        let kept = pkg.aliases.write().unwrap_or_else(|e| e.into_inner()).entry(name.into()).or_insert(found).clone();
        kept
    }

    /// See `Jars::class_anns`.
    pub fn class_anns(&self, fq: &str) -> Option<Arc<ClassAnns>> {
        let shard = &self.class_anns[(hash(fq.as_bytes()) >> 58) as usize % MEMO_SHARDS];
        if let Some(known) = shard.read().unwrap_or_else(|e| e.into_inner()).get(fq) {
            return known.clone();
        }
        let found = if self.file.is_none() {
            self.jars().class_anns(fq)
        } else {
            self.timed(|| {
                let key = key1(b'X', fq);
                let kept = self.kept(&key, |r| match r.u() {
                    0 => None,
                    _ => Some(Arc::new(r.class_anns())),
                });
                if let Some(found) = kept {
                    return found;
                }
                if self.no_such_class(fq) {
                    return None;
                }
                let found = self.jars().class_anns(fq);
                let mut w = W::new();
                match &found {
                    Some(c) => {
                        w.u(1);
                        w.class_anns(c);
                    }
                    None => w.u(0),
                }
                self.record(key, w.finish());
                found
            })
        };
        shard.write().unwrap_or_else(|e| e.into_inner()).entry(fq.into()).or_insert(found).clone()
    }

    /// See `Jars::callable_anns`: one for each of `callables(package, name)`.
    pub fn callable_anns(&self, package: &str, name: &str) -> Arc<[Option<TopAnns>]> {
        let memo = format!("{package}\0{name}");
        if let Some(known) = self.top_anns.read().unwrap_or_else(|e| e.into_inner()).get(&*memo) {
            return known.clone();
        }
        let found = if self.file.is_none() {
            self.jars().callable_anns(package, name)
        } else if self.callables(package, name).is_empty() {
            Arc::from(Vec::new())
        } else {
            self.timed(|| {
                let key = key2(b'Y', package, name);
                if let Some(found) = self.kept(&key, |r| Arc::from(r.top_anns())) {
                    return found;
                }
                let found = self.jars().callable_anns(package, name);
                let mut w = W::new();
                w.top_anns(&found);
                self.record(key, w.finish());
                found
            })
        };
        self.top_anns.write().unwrap_or_else(|e| e.into_inner()).entry(memo.into()).or_insert(found).clone()
    }

    /// See `Jars::package_anns`.
    pub fn package_anns(&self, package: &str) -> Arc<[Ann]> {
        if let Some(known) = self.package_anns.read().unwrap_or_else(|e| e.into_inner()).get(package) {
            return known.clone();
        }
        let found = if self.file.is_none() {
            self.jars().package_anns(package)
        } else if !self.has_package(package) {
            Arc::from(Vec::new())
        } else {
            self.timed(|| {
                let key = key1(b'K', package);
                if let Some(found) = self.kept(&key, |r| Arc::from(r.anns())) {
                    return found;
                }
                let found = self.jars().package_anns(package);
                let mut w = W::new();
                w.anns(&found);
                self.record(key, w.finish());
                found
            })
        };
        self.package_anns.write().unwrap_or_else(|e| e.into_inner()).entry(package.into()).or_insert(found).clone()
    }

    /// See `Jars::annotated_names`. It takes reading every archive once, so it is made only
    /// where it can be kept: without a file to keep answers in, the list is not complete and
    /// says so (every name may be annotated, which is true and costs the caller its shortcut).
    pub fn annotated_names(&self, wanted: &[&str]) -> Arc<AnnotatedNames> {
        let memo = wanted.join("\0");
        let mut known = self.annotated_names.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = known.get(&*memo) {
            return found.clone();
        }
        let found = if self.file.is_none() {
            AnnotatedNames::default()
        } else {
            self.timed(|| {
                let key = key1(b'o', &memo);
                let kept = self.kept(&key, |r| AnnotatedNames { complete: r.u() == 1, names: r.names(), packages: r.names(), classes: r.names(), owners: r.names(), ..Default::default() });
                if let Some(found) = kept {
                    return found;
                }
                let found = self.jars().annotated_names(wanted);
                let mut w = W::new();
                w.u(found.complete as u64);
                w.names(&found.names);
                w.names(&found.packages);
                w.names(&found.classes);
                w.names(&found.owners);
                self.record(key, w.finish());
                found
            })
        };
        let found = Arc::new(found);
        known.insert(memo.into(), found.clone());
        found
    }

    /// Pre-compute multiple `annotated_names` queries in a single pass over the classpath
    /// archives (skipping any already in memory or in the on-disk library cache).
    pub fn prefetch_annotated_names(&self, sets: &[&[&str]]) {
        if self.file.is_none() || sets.is_empty() {
            return;
        }
        let mut known = self.annotated_names.lock().unwrap_or_else(|e| e.into_inner());
        let mut missing: Vec<(String, &[&str], Vec<u8>)> = Vec::new();
        for &wanted in sets {
            let memo = wanted.join("\0");
            if known.contains_key(&*memo) || missing.iter().any(|(m, _, _)| m == &memo) {
                continue;
            }
            let key = key1(b'o', &memo);
            let kept = self.timed(|| self.kept(&key, |r| AnnotatedNames { complete: r.u() == 1, names: r.names(), packages: r.names(), classes: r.names(), owners: r.names(), ..Default::default() }));
            if let Some(found) = kept {
                known.insert(memo.into(), Arc::new(found));
            } else {
                missing.push((memo, wanted, key));
            }
        }
        if missing.is_empty() {
            return;
        }
        let batch_wanted: Vec<&[&str]> = missing.iter().map(|(_, w, _)| *w).collect();
        let results = self.timed(|| self.jars().annotated_names_batch(&batch_wanted));
        for ((memo, _, key), found) in missing.into_iter().zip(results) {
            let mut w = W::new();
            w.u(found.complete as u64);
            w.names(&found.names);
            w.names(&found.packages);
            w.names(&found.classes);
            w.names(&found.owners);
            self.record(key, w.finish());
            known.insert(memo.into(), Arc::new(found));
        }
    }

    /// Function names declared in `kotlin`, `kotlin.*` and `kotlinx.coroutines.*` whose return
    /// type is not concrete `Unit`/`Nothing` (and those matching default `returnValueTypes`).
    pub fn stdlib_fun_names(&self) -> Arc<StdlibFunNames> {
        self.stdlib_funs
            .get_or_init(|| {
                if self.file.is_none() {
                    let (all, def) = self.jars().stdlib_fun_names();
                    return Arc::new(StdlibFunNames {
                        all: all.into_iter().collect(),
                        default_ret: def.into_iter().collect(),
                    });
                }
                let (all, def) = self.timed(|| {
                    let key = key1(b'I', "stdlib_funs");
                    if let Some(pair) = self.kept(&key, |r| (r.names(), r.names())) {
                        return pair;
                    }
                    let (all, def) = self.jars().stdlib_fun_names();
                    let mut w = W::new();
                    w.names(&all);
                    w.names(&def);
                    self.record(key, w.finish());
                    (all, def)
                });
                Arc::new(StdlibFunNames {
                    all: all.into_iter().collect(),
                    default_ret: def.into_iter().collect(),
                })
            })
            .clone()
    }

    /// See `Jars::typealias`.
    pub fn typealias(&self, fq: &str) -> Option<Ty> {
        self.typealias_decl(fq).map(|a| a.expansion.clone())
    }

    /// See `Jars::set_serial`.
    pub fn set_serial(&self, on: bool) {
        self.serial.store(on, Ordering::Relaxed);
        if let Some(jars) = self.jars.get() {
            jars.set_serial(on);
        }
    }

    /// Adds what this run asked the archives to the kept file, so that the next run need not.
    /// `true` if a file was written; nothing is, when nothing new was asked.
    pub fn save(&self) -> bool {
        let Some(path) = &self.file else { return false };
        let fresh = std::mem::take(&mut *self.fresh.lock().unwrap_or_else(|e| e.into_inner()));
        if fresh.is_empty() && (self.loaded.is_some() || !self.opened()) {
            return false;
        }
        // What was asked now before what was kept, so that of two answers to one question the
        // one from the archives stays.
        let mut answers: Vec<(&[u8], &[u8])> = fresh.iter().map(|(k, a)| (&k[..], &a[..])).collect();
        if let Some(l) = &self.loaded {
            answers.extend(l.answers());
        }
        answers.sort_by(|a, b| a.0.cmp(b.0));
        answers.dedup_by(|later, first| later.0 == first.0);
        let written = match self.loaded.as_ref().and_then(|l| Some((l, l.class_names()?))) {
            Some((l, classes)) => store::write(path, &store::Contents { key: &self.key, packages: l.packages(), builtins: l.builtins(), answers: &answers, classes }),
            None => {
                let index = self.jars().index();
                let builtins = index.builtins.join("\n");
                let classes = store::class_table(index.classes.iter().copied(), index.classes.len());
                store::write(path, &store::Contents { key: &self.key, packages: store::Packages::Hashes(&index.packages), builtins: builtins.as_bytes(), answers: &answers, classes: &classes })
            }
        };
        if written && self.loaded.is_none() {
            if let Some(dir) = path.parent() {
                sweep(dir, path);
            }
        }
        written
    }

    pub fn stats(&self) -> Stats {
        let mut s = self.jars.get().map(|j| j.stats()).unwrap_or_default();
        if self.file.is_some() {
            // The time in the archives is part of the time the questions took.
            s.decode_nanos = self.stat_nanos.load(Ordering::Relaxed);
            s.cached = self.stat_cached.load(Ordering::Relaxed);
            s.kept = self.loaded.as_ref().map_or(0, |l| l.answer_count() as u64);
        }
        s
    }

    /// See `Jars::failures`.
    pub fn failures(&self) -> u64 {
        self.jars().failures()
    }

    /// See `Jars::raw_members`.
    pub fn raw_members(&self, fq: &str) -> Option<Vec<RawMember>> {
        self.jars().raw_members(fq)
    }

    /// See `Jars::has_class_file`. A class `class` finds is one; one the kept file says no
    /// archive has is not, without opening them.
    pub fn has_class_file(&self, fq: &str) -> bool {
        if self.class(fq).is_some() {
            return true;
        }
        if self.no_such_class(fq) {
            return false;
        }
        self.timed(|| self.jars().has_class_file(fq))
    }

    /// See `Jars::class_file_names`.
    pub fn class_file_names(&self) -> Vec<(PathBuf, String)> {
        self.jars().class_file_names()
    }

    /// See `Jars::decode_everything`.
    pub fn decode_everything(&self, threads: usize, check: bool, failed: &(dyn Fn(&Failure) + Sync)) -> Totals {
        self.jars().decode_everything(threads, check, failed)
    }
}

#[cfg(test)]
mod build_id_tests {
    use super::build_id;

    /// The kept files are for a version, a commit, a source hash and a store format: not for the
    /// executable file, which a rebuild or reinstall of the same code replaces.
    #[test]
    fn build_id_names_the_build_not_the_executable() {
        let id = build_id();
        assert_eq!(id, build_id());
        assert!(id.contains(env!("CARGO_PKG_VERSION")) && id.contains(env!("GREENLIGHT_SRC_HASH")) && id.contains(env!("GREENLIGHT_GIT_SHA")), "{id}");
        assert!(!id.contains('\n'));
    }
}
