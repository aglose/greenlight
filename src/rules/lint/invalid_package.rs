//! Android lint 9.6 InvalidPackageDetector. Only library class files participate.
use crate::classpath::classfile::{mutf8, ClassFile};
use std::path::Path;
use crate::classpath::zip::{Store, Zip};
use crate::classpath::ApiDb;
use crate::engine::FileKind;
use crate::rules::prelude::*;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

pub const IMPLEMENTED: bool = true;
pub static INVALID_PACKAGE: RuleMeta = RuleMeta {
    id: "InvalidPackage",
    origin: Origin::Lint,
    set: "Correctness",
    severity: Severity::Error,
    default_active: false,
    default_excludes: &[],
    aliases: &[],
};
pub static ISSUES: &[&RuleMeta] = &[&INVALID_PACKAGE];
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check {
    cache: Option<PathBuf>,
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.cache = cfg.lib_cache.map(PathBuf::from);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let mut jars = Vec::new();
        for (i, file) in p.files.iter().enumerate() {
            let Some((dir, name)) = file.rel.rsplit_once('/') else { continue };
            if file.kind == FileKind::Blob && dir.rsplit('/').next() == Some("libs") && name.ends_with(".jar") && !p.in_test_sources(i as u32) {
                jars.push(i as u32);
            }
        }
        if jars.is_empty() {
            return;
        }
        let Some(data) = platform_data_dir(p.sdk_home.as_deref(), &[], &p.classpath, p.compile_sdk) else { return };
        let api = ApiDb::new(&data.join("api-versions.xml"), self.cache.as_deref());
        if !api.available() {
            return;
        }
        jars.sort_by_key(|&i| (p.module(i), p.lint_rank(i)));
        for files in jars.chunk_by(|&a, &b| p.module(a) == p.module(b)) {
            let mut scan = Scan::default();
            for &file in files {
                let Ok(f) = std::fs::File::open(p.root.join(p.path(file))) else { continue };
                let Ok(meta) = f.metadata() else { continue };
                let Ok(jar) = Zip::open(Store::File(f, meta.len())) else { continue };
                for (at, path) in jar.entries() {
                    if !path.ends_with(b".class") {
                        continue;
                    }
                    let entry = jar.entry(at);
                    // Bound the allocation before inflating an untrusted class entry.
                    if entry.size > 64 << 20 || entry.compressed > 64 << 20 {
                        continue;
                    }
                    if let Ok(bytes) = jar.read(at, &mut 0) {
                        scan.class(&api, file, path, &bytes);
                    }
                }
            }
            scan.report(p, out);
        }
    }
}

#[derive(Default)]
struct Scan {
    provided: HashSet<String>,
    valid: HashMap<String, bool>,
    candidates: Vec<Candidate>,
}

struct Candidate {
    file: u32,
    path: Vec<u8>,
    caller: String,
    owner: String,
}

impl Scan {
    fn class(&mut self, api: &ApiDb, file: u32, path: &[u8], bytes: &[u8]) {
        let Ok(class) = ClassFile::parse(bytes) else { return };
        let Ok(name) = class.name() else { return };
        let Ok((parent, _)) = class.supers() else { return };
        if class.access & 0x2000 != 0 || parent.is_some_and(|s| s.starts_with(b"javax/annotation/")) {
            return;
        }
        let mut owners = BTreeSet::new();
        let result = class.references(|owner| {
            if !(owner.starts_with(b"java/") || owner.starts_with(b"javax/"))
                || owner.starts_with(b"javax/annotation/")
                || owner.starts_with(b"javax/lang/model")
                || owner.contains(&b'$')
            {
                return;
            }
            let owner = mutf8(owner);
            let Some((pkg, _)) = owner.rsplit_once('/') else { return };
            let valid = match self.valid.get(pkg) {
                Some(&v) => v,
                None => {
                    let v = api.has_package(pkg);
                    self.valid.insert(pkg.to_owned(), v);
                    v
                }
            };
            if !valid {
                owners.insert(owner.into_owned());
            }
        });
        if result.is_err() {
            return;
        }
        if name.starts_with(b"javax/") {
            self.provided.insert(mutf8(name).into_owned());
        }
        for owner in owners {
            self.candidates.push(Candidate {
                file,
                path: path.iter().map(|&b| if b == b'.' { 0 } else { b }).collect(),
                caller: mutf8(name).replace(['/', '$'], "."),
                owner,
            });
        }
    }

    fn report(mut self, p: &Project, out: &mut ProjectSink) {
        // ClassEntry.compareTo orders class paths across jars, with '.' before '$'
        // so the enclosing class wins. A later jar can supply an earlier reference.
        self.candidates.sort_by(|a, b| a.path.cmp(&b.path));
        let mut seen = HashSet::new();
        for c in &self.candidates {
            if self.provided.contains(&c.owner) {
                continue;
            }
            let Some((pkg, _)) = c.owner.rsplit_once('/') else { continue };
            if !seen.insert(pkg) {
                continue;
            }
            let jar = p.path(c.file).rsplit('/').next().unwrap_or_default();
            if jar.starts_with("junit-")
                || (pkg == "javax/inject" && (jar.starts_with("dagger-") || jar.starts_with("guice-")))
                || (pkg == "java/lang/instrument" && jar.starts_with("kotlinx-coroutines-core-"))
            {
                continue;
            }
            let pkg = pkg.replace('/', ".");
            out.report_file(
                &INVALID_PACKAGE,
                c.file,
                format!("Invalid package reference in library; not included in Android: `{pkg}`. Referenced from `{}`.", c.caller),
            );
        }
    }
}

pub(crate) fn platform_data_dir(
    explicit_sdk_home: Option<&Path>,
    module_boot: &[PathBuf],
    classpath: &[PathBuf],
    compile_sdk: Option<u32>,
) -> Option<PathBuf> {
    if let Some(sdk) = explicit_sdk_home {
        return platform_data(sdk, compile_sdk);
    }
    if let Some(jar) = module_boot.iter().chain(classpath).find(|e| e.file_name().is_some_and(|n| n == "android.jar")) {
        return Some(jar.parent()?.join("data"));
    }
    platform_data(&default_sdk_home()?, compile_sdk)
}

fn default_sdk_home() -> Option<PathBuf> {
    for env in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(v) = std::env::var_os(env).filter(|v| !v.is_empty()) {
            let p = PathBuf::from(v);
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    if cfg!(target_os = "macos") {
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            let p = PathBuf::from(home).join("Library/Android/sdk");
            if p.is_dir() {
                return Some(p);
            }
        }
    } else if cfg!(target_os = "windows") {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            let p = PathBuf::from(local).join("Android").join("Sdk");
            if p.is_dir() {
                return Some(p);
            }
        }
    } else if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(home).join("Android/Sdk");
        if p.is_dir() {
            return Some(p);
        }
    }
    for fallback in ["/opt/android-sdk", "/usr/local/lib/android/sdk"] {
        let p = PathBuf::from(fallback);
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

/// Resolve `<sdk>/platforms/<platform>/data` for `compile_sdk` (or the
/// highest installed platform when `compile_sdk` is `None`).
fn platform_data(sdk: &Path, compile_sdk: Option<u32>) -> Option<PathBuf> {
    let platforms = sdk.join("platforms");
    if !platforms.is_dir() {
        return None;
    }
    if let Some(api) = compile_sdk {
        let exact = platforms.join(format!("android-{api}"));
        if exact.is_dir() {
            return Some(exact.join("data"));
        }
    }
    // Match minor and preview platforms by feature level. Without a requested API
    // lint uses the highest platform, even if that platform lacks the data file.
    let (_, dir) = std::fs::read_dir(platforms).ok()?.flatten().filter_map(|entry| {
        let dir = entry.path();
        let level = platform_dir_level(&dir)?;
        (dir.is_dir() && compile_sdk.is_none_or(|api| level.0 == api)).then_some((level, dir))
    }).max()?;
    Some(dir.join("data"))
}

/// Parse `(feature_level, minor)` for a platform directory (`android-38`, `android-38.1`, or
/// preview directory via `source.properties`).
fn platform_dir_level(dir: &Path) -> Option<(u32, u32)> {
    let name = dir.file_name()?.to_str()?;
    let rest = name.strip_prefix("android-")?;
    if let Ok(major) = rest.parse::<u32>() {
        return Some((major, 0));
    }
    if let Some((maj, min)) = rest.split_once('.') {
        if let (Ok(major), Ok(minor)) = (maj.parse::<u32>(), min.parse::<u32>()) {
            return Some((major, minor));
        }
    }
    // Preview platform (e.g. `android-D`): inspect `source.properties`.
    let props = std::fs::read_to_string(dir.join("source.properties")).ok()?;
    let mut api: Option<u32> = None;
    let mut minor: u32 = 0;
    let mut has_codename = false;
    for line in props.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("AndroidVersion.ApiLevel=") {
            let v = v.trim();
            if let Some((a, b)) = v.split_once('.') {
                api = a.parse().ok();
                minor = b.parse().unwrap_or(0);
            } else {
                api = v.parse().ok();
            }
        } else if let Some(v) = line.strip_prefix("AndroidVersion.CodeName=") {
            if !v.trim().is_empty() {
                has_codename = true;
            }
        }
    }
    let level = api?.checked_add(u32::from(has_codename))?;
    Some((level, minor))
}
