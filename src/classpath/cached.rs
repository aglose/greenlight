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

use super::sha256;
use super::store::{self, Loaded, R, W};
use super::{function_class, hash, parallel, slashed, threads, Ann, AnnotatedNames, ByName, Callable, Class, ClassAnns, Failure, Jars, RawMember, Stats, StdlibFunNames, TopAnns, Totals, Ty, TypeAlias, MEMO_SHARDS};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How [`Classpath::open_cached`] resolved the on-disk index.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CacheHit {
    #[default]
    Miss,
    /// Matched via the cheap local path-and-stamp fast path without hashing archive bytes.
    Local,
    /// Matched via verified SHA-256 content identity (e.g. moved checkout, restored runner cache,
    /// or shifted timestamps).
    Relocated,
}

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
    /// Local fast-path pointer written alongside `file` when saved.
    local_ptr: Option<LocalPtr>,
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
    stat_cache_hit: CacheHit,
    stat_hashed: u64,
    stat_open_nanos: u64,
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

/// Local filesystem identity of a file, used strictly for the local fast-path and never
/// trusted across runners or for recently-modified ("racy-clean") files.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct FileStamp {
    pub len: u64,
    pub mtime_secs: u64,
    pub mtime_nanos: u32,
    pub ino: u64,
}

impl FileStamp {
    pub(crate) fn of(path: &Path) -> Option<FileStamp> {
        let m = std::fs::metadata(path).ok()?;
        let t = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        #[cfg(unix)]
        let ino = std::os::unix::fs::MetadataExt::ino(&m);
        #[cfg(not(unix))]
        let ino = 0u64;
        Some(FileStamp { len: m.len(), mtime_secs: t.as_secs(), mtime_nanos: t.subsec_nanos(), ino })
    }

    /// True if `mtime` is close enough to (or after) `ref_secs` that a same-tick equal-size
    /// overwrite could share this stamp. Such files are always verified by content hash.
    pub(crate) fn is_racy(self, ref_secs: u64) -> bool {
        self.mtime_secs.saturating_add(2) >= ref_secs
    }

    fn write_to(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.len.to_le_bytes());
        out.extend_from_slice(&self.mtime_secs.to_le_bytes());
        out.extend_from_slice(&self.mtime_nanos.to_le_bytes());
        out.extend_from_slice(&self.ino.to_le_bytes());
    }

    fn read_from(b: &[u8], at: &mut usize) -> Option<FileStamp> {
        if *at + 28 > b.len() {
            return None;
        }
        let len = u64::from_le_bytes(b[*at..*at + 8].try_into().ok()?);
        let mtime_secs = u64::from_le_bytes(b[*at + 8..*at + 16].try_into().ok()?);
        let mtime_nanos = u32::from_le_bytes(b[*at + 16..*at + 20].try_into().ok()?);
        let ino = u64::from_le_bytes(b[*at + 20..*at + 28].try_into().ok()?);
        *at += 28;
        Some(FileStamp { len, mtime_secs, mtime_nanos, ino })
    }
}

pub(crate) fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Process-wide memo of verified SHA-256 digests for non-racy files so sub-classpaths opened in
/// the same check (e.g. per-variant `MissingClass` classpaths) never re-hash the same JAR.
fn digest_memo() -> &'static RwLock<HashMap<(PathBuf, FileStamp), ([u8; 32], u64)>> {
    static MEMO: OnceLock<RwLock<HashMap<(PathBuf, FileStamp), ([u8; 32], u64)>>> = OnceLock::new();
    MEMO.get_or_init(|| RwLock::new(HashMap::new()))
}

pub(crate) fn lookup_memo_digest(path: &Path, stamp: FileStamp) -> Option<[u8; 32]> {
    let guard = digest_memo().read().unwrap_or_else(|e| e.into_inner());
    let &(digest, recorded_at) = guard.get(&(path.to_path_buf(), stamp))?;
    (!stamp.is_racy(recorded_at)).then_some(digest)
}

pub(crate) fn store_memo_digest(path: &Path, stamp: FileStamp, digest: [u8; 32], recorded_at: u64) {
    if !stamp.is_racy(recorded_at) {
        digest_memo().write().unwrap_or_else(|e| e.into_inner()).insert((path.to_path_buf(), stamp), (digest, recorded_at));
    }
}

/// The layout of the kept file's answers; raised when a change to the program alters what an
/// answer holds without altering the sources' hash (it never should).
const STORE_FORMAT: u32 = 2;

/// What the files kept between runs must have been written by: the program's version, the
/// commit and sources it was built from (not the executable's mtime, which every rebuild or
/// reinstall changes), and the store's format.
pub(crate) fn build_id() -> String {
    format!("greenlight {} {} {} fmt{}", env!("CARGO_PKG_VERSION"), env!("GREENLIGHT_GIT_SHA"), env!("GREENLIGHT_SRC_HASH"), STORE_FORMAT)
}

fn archive_kind(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case("aar") {
        "aar"
    } else if ext.eq_ignore_ascii_case("jmod") {
        "jmod"
    } else {
        "jar"
    }
}

struct EntryStat {
    stamp: Option<FileStamp>,
    sdk_ann: Option<(PathBuf, Option<FileStamp>)>,
}

fn stat_entries(entries: &[PathBuf]) -> Vec<EntryStat> {
    parallel(entries, threads(), |e| {
        let stamp = FileStamp::of(e);
        let sdk_ann = super::annotations::sdk_annotations_zip(e).map(|zip| {
            let zst = FileStamp::of(&zip);
            (zip, zst)
        });
        EntryStat { stamp, sdk_ann }
    })
}

fn build_local_key(entries: &[PathBuf], stats: &[EntryStat]) -> Vec<u8> {
    let mut key = format!("{}\n", build_id()).into_bytes();
    for (e, st) in entries.iter().zip(stats) {
        key.extend_from_slice(e.as_os_str().as_encoded_bytes());
        key.push(0);
        match st.stamp {
            Some(s) => {
                key.push(1);
                s.write_to(&mut key);
            }
            None => key.push(0),
        }
        if let Some((zip, zst)) = &st.sdk_ann {
            key.push(2);
            key.extend_from_slice(zip.as_os_str().as_encoded_bytes());
            key.push(0);
            match zst {
                Some(s) => {
                    key.push(1);
                    s.write_to(&mut key);
                }
                None => key.push(0),
            }
        }
        key.push(b'\n');
    }
    key
}

fn local_file_name(entries: &[PathBuf]) -> String {
    let mut paths = Vec::new();
    for e in entries {
        paths.extend_from_slice(e.as_os_str().as_encoded_bytes());
        paths.push(0);
    }
    format!("local-{:016x}.idx", hash(&paths))
}

fn content_file_name(content_key: &[u8]) -> String {
    format!("libs-{:016x}.bin", hash(content_key))
}

const LOCAL_MAGIC: &[u8; 8] = b"glcloc01";

struct LocalPtr {
    path: PathBuf,
    local_key: Vec<u8>,
    content_name: String,
    content_key: Vec<u8>,
    /// Verified `(path, stamp, sha256)` pairs for archives and SDK annotations zips.
    digests: Vec<(PathBuf, FileStamp, [u8; 32])>,
    saved_secs: u64,
}

fn write_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_u32(b: &[u8], at: &mut usize) -> Option<u32> {
    if *at + 4 > b.len() {
        return None;
    }
    let v = u32::from_le_bytes(b[*at..*at + 4].try_into().ok()?);
    *at += 4;
    Some(v)
}

fn read_bytes<'a>(b: &'a [u8], at: &mut usize) -> Option<&'a [u8]> {
    let n = read_u32(b, at)? as usize;
    if *at + n > b.len() {
        return None;
    }
    let slice = &b[*at..*at + n];
    *at += n;
    Some(slice)
}

fn read_local_ptr(path: &Path) -> Option<LocalPtr> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 24 || &bytes[..8] != LOCAL_MAGIC {
        return None;
    }
    let stored_sum = u64::from_le_bytes(bytes[8..16].try_into().ok()?);
    if hash(&bytes[16..]) != stored_sum {
        return None;
    }
    let saved_secs = u64::from_le_bytes(bytes[16..24].try_into().ok()?);
    let mut at = 24usize;
    let local_key = read_bytes(&bytes, &mut at)?.to_vec();
    let content_name = std::str::from_utf8(read_bytes(&bytes, &mut at)?).ok()?.to_string();
    if !is_libs_file_name(&content_name) {
        return None;
    }
    let content_key = read_bytes(&bytes, &mut at)?.to_vec();
    let n_digests = read_u32(&bytes, &mut at)? as usize;
    let mut digests = Vec::with_capacity(n_digests.min(1024));
    for _ in 0..n_digests {
        let pbytes = read_bytes(&bytes, &mut at)?;
        // Safety: only written from `OsStr::as_encoded_bytes` on the same platform, validated via checksum.
        let p = PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(pbytes) });
        let st = FileStamp::read_from(&bytes, &mut at)?;
        if at + 32 > bytes.len() {
            return None;
        }
        let mut d = [0u8; 32];
        d.copy_from_slice(&bytes[at..at + 32]);
        at += 32;
        digests.push((p, st, d));
    }
    if at != bytes.len() {
        return None;
    }
    Some(LocalPtr { path: path.to_path_buf(), local_key, content_name, content_key, digests, saved_secs })
}

fn write_local_ptr(ptr: &LocalPtr) -> bool {
    let mut out = Vec::with_capacity(24 + ptr.local_key.len() + ptr.content_name.len() + ptr.content_key.len() + ptr.digests.len() * 80);
    out.extend_from_slice(LOCAL_MAGIC);
    out.extend_from_slice(&[0u8; 8]); // checksum placeholder
    out.extend_from_slice(&ptr.saved_secs.to_le_bytes());
    let Ok(lk) = u32::try_from(ptr.local_key.len()) else { return false };
    write_u32(&mut out, lk);
    out.extend_from_slice(&ptr.local_key);
    let Ok(cn) = u32::try_from(ptr.content_name.len()) else { return false };
    write_u32(&mut out, cn);
    out.extend_from_slice(ptr.content_name.as_bytes());
    let Ok(ck) = u32::try_from(ptr.content_key.len()) else { return false };
    write_u32(&mut out, ck);
    out.extend_from_slice(&ptr.content_key);
    let Ok(nd) = u32::try_from(ptr.digests.len()) else { return false };
    write_u32(&mut out, nd);
    for (p, st, d) in &ptr.digests {
        let pb = p.as_os_str().as_encoded_bytes();
        let Ok(pl) = u32::try_from(pb.len()) else { return false };
        write_u32(&mut out, pl);
        out.extend_from_slice(pb);
        st.write_to(&mut out);
        out.extend_from_slice(d);
    }
    let sum = hash(&out[16..]);
    out[8..16].copy_from_slice(&sum.to_le_bytes());

    let Some(dir) = ptr.path.parent() else { return false };
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let mut tmp = ptr.path.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let ok = File::create(&tmp).and_then(|mut f| f.write_all(&out)).and_then(|_| std::fs::rename(&tmp, &ptr.path));
    if ok.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    ok.is_ok()
}

fn is_libs_file_name(name: &str) -> bool {
    name.strip_prefix("libs-").and_then(|n| n.strip_suffix(".bin")).is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn is_local_file_name(name: &str) -> bool {
    name.strip_prefix("local-").and_then(|n| n.strip_suffix(".idx")).is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn touch_if_stale(path: &Path) {
    let stale = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age > MARK);
    if stale {
        if let Ok(f) = std::fs::OpenOptions::new().write(true).open(path) {
            let _ = f.set_modified(SystemTime::now());
        }
    }
}

const SINGLE_LOCAL_MAGIC: &[u8; 8] = b"glsfld01";

/// Looks up a single-file verified SHA-256 digest from `local_path` when the file's `(path, stamp)`
/// is unchanged and non-racy; otherwise computes the SHA-256 from disk and updates `local_path`
/// (and the in-process memo). Used by `ApiDb` and `PrivateApiDb` for relocatable content caching
/// with a cheap local fast-path.
pub(crate) fn single_file_verified_digest(cache_dir: &Path, prefix: &str, file: &Path) -> Option<[u8; 32]> {
    let stamp = FileStamp::of(file)?;
    let local_path = cache_dir.join(format!("{prefix}-local-{:016x}.idx", hash(file.as_os_str().as_encoded_bytes())));
    let file_bytes = file.as_os_str().as_encoded_bytes();
    if let Ok(raw) = std::fs::read(&local_path) {
        if raw.len() == 8 + 8 + 8 + 28 + 32 + 4 + file_bytes.len() && &raw[..8] == SINGLE_LOCAL_MAGIC {
            let stored_sum = u64::from_le_bytes(raw[8..16].try_into().ok()?);
            if hash(&raw[16..]) == stored_sum {
                let saved_secs = u64::from_le_bytes(raw[16..24].try_into().ok()?);
                let mut at = 24usize;
                if let Some(prev_stamp) = FileStamp::read_from(&raw, &mut at) {
                    let mut digest = [0u8; 32];
                    digest.copy_from_slice(&raw[at..at + 32]);
                    at += 32;
                    let plen = u32::from_le_bytes(raw[at..at + 4].try_into().ok()?) as usize;
                    at += 4;
                    if plen == file_bytes.len() && &raw[at..] == file_bytes && prev_stamp == stamp && !stamp.is_racy(saved_secs) {
                        return Some(digest);
                    }
                }
            }
        }
    }
    let now = now_secs();
    let digest = lookup_memo_digest(file, stamp).or_else(|| {
        let d = sha256::sha256_file(file)?;
        store_memo_digest(file, stamp, d, now);
        Some(d)
    })?;
    if let Ok(plen) = u32::try_from(file_bytes.len()) {
        let mut out = Vec::with_capacity(8 + 8 + 8 + 28 + 32 + 4 + file_bytes.len());
        out.extend_from_slice(SINGLE_LOCAL_MAGIC);
        out.extend_from_slice(&[0u8; 8]);
        out.extend_from_slice(&now_secs().to_le_bytes());
        stamp.write_to(&mut out);
        out.extend_from_slice(&digest);
        out.extend_from_slice(&plen.to_le_bytes());
        out.extend_from_slice(file_bytes);
        let sum = hash(&out[16..]);
        out[8..16].copy_from_slice(&sum.to_le_bytes());
        if std::fs::create_dir_all(cache_dir).is_ok() {
            let mut tmp = local_path.as_os_str().to_owned();
            tmp.push(format!(".{}.tmp", std::process::id()));
            let tmp = PathBuf::from(tmp);
            if File::create(&tmp).and_then(|mut f| f.write_all(&out)).and_then(|_| std::fs::rename(&tmp, &local_path)).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }
    Some(digest)
}

/// Removes the files of this kind in `dir` that nothing has used for a long time, `keep` aside.
fn sweep(dir: &Path, keep_bin: &Path, keep_local: Option<&Path>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for entry in read.flatten() {
        let path = entry.path();
        if path == keep_bin || keep_local.is_some_and(|k| path == k) {
            continue;
        }
        let managed = entry.file_name().to_str().is_some_and(|n| is_libs_file_name(n) || is_local_file_name(n));
        if !managed {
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
            local_ptr: None,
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
            stat_cache_hit: CacheHit::Miss,
            stat_hashed: 0,
            stat_open_nanos: 0,
        }
    }

    /// The archives, with what is asked of them kept in a file in `dir` for the next run, and
    /// taken from there if an earlier run left it. Without a `dir` this is `open`.
    ///
    /// Ordinary same-root runs hit the cheap local path-and-stamp pointer (`local-*.idx`) without
    /// reading archive bytes. When paths or timestamps changed (e.g. a classpath moved between CI
    /// runners or restored from cache), every archive's bytes are verified by SHA-256 (reusing
    /// locally verified digests for unchanged non-racy files) and matched against the relocatable
    /// content-addressed index (`libs-*.bin`).
    pub fn open_cached(entries: &[PathBuf], dir: Option<&Path>) -> Classpath {
        let (Some(dir), false) = (dir, entries.is_empty()) else { return Classpath::open(entries) };
        let start = Instant::now();
        let mut cp = Classpath::closed(entries);
        let entry_stats = stat_entries(entries);
        let local_key = build_local_key(entries, &entry_stats);
        let local_path = dir.join(local_file_name(entries));
        let prev_local = read_local_ptr(&local_path);

        // 1. Cheap local fast-path: exact local key match, no racy-clean files, valid content store.
        if let Some(ref ptr) = prev_local {
            let any_racy = entry_stats.iter().any(|es| {
                es.stamp.is_some_and(|s| s.is_racy(ptr.saved_secs))
                    || es.sdk_ann.as_ref().and_then(|(_, s)| *s).is_some_and(|s| s.is_racy(ptr.saved_secs))
            });
            if !any_racy && ptr.local_key == local_key {
                let file = dir.join(&ptr.content_name);
                if let Some(l) = Loaded::open(&file, &ptr.content_key) {
                    cp.builtin_names = std::str::from_utf8(l.builtins()).unwrap_or("").lines().map(Box::from).collect();
                    touch_if_stale(&file);
                    touch_if_stale(&local_path);
                    cp.loaded = Some(l);
                    cp.file = Some(file);
                    cp.key = ptr.content_key.clone();
                    cp.local_ptr = prev_local;
                    cp.stat_cache_hit = CacheHit::Local;
                    let elapsed = start.elapsed().as_nanos() as u64;
                    cp.stat_open_nanos = elapsed;
                    cp.stat_nanos.fetch_add(elapsed, Ordering::Relaxed);
                    return cp;
                }
            }
        }

        // 2. Relocatable content-verified path: reuse verified local digests only for unchanged,
        // non-racy files at the exact same path; SHA-256 hash everything else in parallel.
        let mut reusable: HashMap<(PathBuf, FileStamp), [u8; 32]> = HashMap::new();
        if let Some(ref ptr) = prev_local {
            for (p, st, d) in &ptr.digests {
                if !st.is_racy(ptr.saved_secs) {
                    reusable.insert((p.clone(), *st), *d);
                }
            }
        }
        let now = now_secs();
        let hashed_count = AtomicU64::new(0);
        let resolve_digest = |path: &Path, stamp: Option<FileStamp>| -> Option<[u8; 32]> {
            let st = stamp?;
            if let Some(&d) = reusable.get(&(path.to_path_buf(), st)) {
                return Some(d);
            }
            if let Some(d) = lookup_memo_digest(path, st) {
                return Some(d);
            }
            let d = sha256::sha256_file(path)?;
            hashed_count.fetch_add(1, Ordering::Relaxed);
            store_memo_digest(path, st, d, now);
            Some(d)
        };
        // Schedule largest archives first so `android.jar` and `java.base.jmod` never sit at the
        // tail end of parallel work stealing.
        let mut jobs: Vec<usize> = (0..entries.len()).collect();
        jobs.sort_unstable_by(|&a, &b| {
            let sa = entry_stats[a].stamp.map_or(0, |s| s.len);
            let sb = entry_stats[b].stamp.map_or(0, |s| s.len);
            sb.cmp(&sa)
        });
        let hashed_jobs: Vec<(usize, Option<[u8; 32]>, Option<Option<[u8; 32]>>)> = parallel(&jobs, threads(), |&i| {
            let e = &entries[i];
            let es = &entry_stats[i];
            let d = resolve_digest(e, es.stamp);
            let z = es.sdk_ann.as_ref().map(|(zip, zst)| resolve_digest(zip, *zst));
            (i, d, z)
        });
        let mut resolved: Vec<(Option<[u8; 32]>, Option<Option<[u8; 32]>>)> = vec![(None, None); entries.len()];
        for (i, d, z) in hashed_jobs {
            resolved[i] = (d, z);
        }

        let mut content_key = format!("{}\n", build_id()).into_bytes();
        let mut digests: Vec<(PathBuf, FileStamp, [u8; 32])> = Vec::with_capacity(entries.len());
        for (i, (e, es)) in entries.iter().zip(&entry_stats).enumerate() {
            let (d, z) = &resolved[i];
            content_key.extend_from_slice(archive_kind(e).as_bytes());
            content_key.push(b' ');
            match (d, es.stamp) {
                (Some(digest), Some(st)) => {
                    content_key.extend_from_slice(sha256::hex(digest).as_bytes());
                    digests.push((e.clone(), st, *digest));
                }
                _ => content_key.extend_from_slice(b"missing"),
            }
            if let (Some((zip, zst)), Some(zd)) = (&es.sdk_ann, z) {
                content_key.extend_from_slice(b" sdk_ann:");
                match (zd, zst) {
                    (Some(digest), Some(st)) => {
                        content_key.extend_from_slice(sha256::hex(digest).as_bytes());
                        digests.push((zip.clone(), *st, *digest));
                    }
                    _ => content_key.extend_from_slice(b"missing"),
                }
            }
            content_key.push(b'\n');
        }

        let content_name = content_file_name(&content_key);
        let file = dir.join(&content_name);
        let ptr = LocalPtr {
            path: local_path.clone(),
            local_key,
            content_name,
            content_key: content_key.clone(),
            digests,
            saved_secs: now_secs(),
        };
        cp.loaded = Loaded::open(&file, &content_key);
        if let Some(l) = &cp.loaded {
            cp.builtin_names = std::str::from_utf8(l.builtins()).unwrap_or("").lines().map(Box::from).collect();
            touch_if_stale(&file);
            // Record the local fast-path pointer so subsequent runs on this runner skip hashing.
            let _ = write_local_ptr(&ptr);
            cp.stat_cache_hit = CacheHit::Relocated;
        }
        cp.file = Some(file);
        cp.key = content_key;
        cp.local_ptr = Some(ptr);
        cp.stat_hashed = hashed_count.load(Ordering::Relaxed);
        let elapsed = start.elapsed().as_nanos() as u64;
        cp.stat_open_nanos = elapsed;
        cp.stat_nanos.fetch_add(elapsed, Ordering::Relaxed);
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

    /// Build an archive mask for a module's compile classpath paths.
    pub fn mask_for(&self, paths: &[PathBuf]) -> super::ArchiveMask {
        self.jars().mask_for(paths)
    }

    /// See `Jars::class_in`: uses the fast global cache when `mask` is `None` or allows the
    /// global winning archive, falling back to masked archive resolution otherwise.
    pub fn class_in(&self, fq: &str, mask: Option<&super::ArchiveMask>) -> Option<Arc<Class>> {
        let Some(mask) = mask else {
            return self.class(fq);
        };
        if self.jars().class_winner_allowed(fq, mask) {
            return self.class(fq);
        }
        self.jars().class_in(fq, mask)
    }

    /// See `Jars::callables_in`.
    pub fn callables_in(&self, package: &str, name: &str, mask: Option<&super::ArchiveMask>) -> Arc<[Callable]> {
        match mask {
            None => self.callables(package, name),
            Some(mask) => self.jars().callables_in(package, name, mask),
        }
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
        if written {
            if let Some(ptr) = &self.local_ptr {
                let updated = LocalPtr {
                    path: ptr.path.clone(),
                    local_key: ptr.local_key.clone(),
                    content_name: ptr.content_name.clone(),
                    content_key: ptr.content_key.clone(),
                    digests: ptr.digests.clone(),
                    saved_secs: now_secs(),
                };
                let _ = write_local_ptr(&updated);
            }
            if self.loaded.is_none() {
                if let Some(dir) = path.parent() {
                    sweep(dir, path, self.local_ptr.as_ref().map(|p| p.path.as_path()));
                }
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
            s.cache_hit = self.stat_cache_hit;
            s.hashed_archives = self.stat_hashed;
            s.open_nanos = self.stat_open_nanos;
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
