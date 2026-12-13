//! Reading the input: Kotlin files are parsed with greenlight's own parser; Java and Groovy
//! files are recorded and never read.

use greenlight::kotlin::{KtFile, KtWorkspace};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One Kotlin file, parsed.
pub struct SourceFile {
    /// Relative to the directory the inputs share (the input itself, for one directory),
    /// `/`-separated: the same on every machine.
    pub path: String,
    /// The text the compiler sees: no byte-order mark, line breaks as `\n`.
    pub src: Vec<u8>,
    pub ws: KtWorkspace,
}

impl SourceFile {
    pub fn file(&self) -> KtFile<'_> {
        KtFile::new(&self.path, &self.src, &self.ws.lexed, &self.ws.tree)
    }

    /// 1-based line and column (UTF-16 units, as lint reports them) of a byte offset.
    pub fn line_col(&self, off: u32) -> (u32, u32) {
        self.ws.lexed.line_col(&self.src, off)
    }
}

/// A file that is listed and never parsed.
pub struct Skipped {
    pub path: String,
    pub what: &'static str,
}

pub struct Inputs {
    pub kotlin: Vec<SourceFile>,
    pub skipped: Vec<Skipped>,
}

enum Kind {
    Kotlin,
    Java,
    Groovy,
}

fn kind_of(p: &Path) -> Option<Kind> {
    match p.extension()?.to_str()? {
        "kt" => Some(Kind::Kotlin),
        "java" => Some(Kind::Java),
        "groovy" | "gradle" => Some(Kind::Groovy),
        _ => None,
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let hidden = p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'));
        if hidden {
            continue;
        }
        if p.is_dir() {
            walk(&p, out)?;
        } else if kind_of(&p).is_some() {
            out.push(p);
        }
    }
    Ok(())
}

/// The text the Kotlin compiler sees: no byte-order mark, and `\r\n` and `\r` as `\n`.
pub fn normalize(raw: &[u8]) -> Vec<u8> {
    let raw = raw.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(raw);
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'\r' {
            out.push(b'\n');
            if raw.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
        } else {
            out.push(raw[i]);
        }
        i += 1;
    }
    out
}

/// The directory an input is scanned from: the input itself for a directory, the directory that
/// holds it for a file. Output may not go into it or below it.
pub fn scan_root(input: &Path) -> Result<PathBuf, String> {
    let canon = input.canonicalize().map_err(|e| format!("{}: {e}", input.display()))?;
    Ok(if canon.is_dir() { canon } else { canon.parent().map(Path::to_path_buf).unwrap_or_default() })
}

/// Load the Kotlin sources under `inputs` (files or directories), in the order of their paths
/// relative to the directory the inputs share.
pub fn load(inputs: &[PathBuf]) -> Result<Inputs, String> {
    let mut found: BTreeMap<PathBuf, ()> = BTreeMap::new();
    let mut roots: Vec<PathBuf> = Vec::new();
    for input in inputs {
        let canon = input.canonicalize().map_err(|e| format!("{}: {e}", input.display()))?;
        roots.push(scan_root(input)?);
        if canon.is_dir() {
            let mut files = Vec::new();
            walk(&canon, &mut files)?;
            for f in files {
                found.insert(f, ());
            }
        } else if kind_of(&canon).is_some() {
            found.insert(canon, ());
        } else {
            return Err(format!("{}: not a Kotlin (.kt) source", input.display()));
        }
    }
    let files: Vec<PathBuf> = found.into_keys().collect();
    if files.is_empty() {
        return Err("no .kt sources found in the given paths".into());
    }
    let base = common_dir(&roots);
    let mut rel: Vec<(String, PathBuf)> = files.into_iter().map(|f| (display(&f, &base), f)).collect();
    rel.sort();
    let mut kotlin = Vec::new();
    let mut skipped = Vec::new();
    for (path, full) in rel {
        match kind_of(&full) {
            Some(Kind::Kotlin) => {
                let raw = std::fs::read(&full).map_err(|e| format!("{}: {e}", full.display()))?;
                let src = normalize(&raw);
                let mut ws = KtWorkspace::default();
                ws.parse(&src);
                kotlin.push(SourceFile { path, src, ws });
            }
            Some(Kind::Java) => skipped.push(Skipped { path, what: "Java source" }),
            Some(Kind::Groovy) => skipped.push(Skipped { path, what: "Groovy source" }),
            None => {}
        }
    }
    if kotlin.is_empty() {
        return Err("no .kt sources found in the given paths (Java and Groovy are not read)".into());
    }
    Ok(Inputs { kotlin, skipped })
}

/// The directory all the given directories lie in (or are).
fn common_dir(dirs: &[PathBuf]) -> PathBuf {
    let mut base: Vec<_> = dirs[0].components().collect();
    for d in &dirs[1..] {
        let comps: Vec<_> = d.components().collect();
        let n = base.iter().zip(comps.iter()).take_while(|(a, b)| a == b).count();
        base.truncate(n);
    }
    base.iter().collect()
}

fn display(file: &Path, base: &Path) -> String {
    let rel = file.strip_prefix(base).unwrap_or(file);
    rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}
