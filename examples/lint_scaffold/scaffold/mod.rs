//! The scaffold behind `examples/lint_scaffold`: read, analyse, write.

mod analyze;
mod eval;
pub mod model;
mod report;
mod rust_out;
mod source;
mod text;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub use model::Model;

/// The files a run writes, by name relative to the output directory, and the model they came from.
pub struct Generated {
    pub model: Model,
    pub files: BTreeMap<String, String>,
}

/// Scan the Kotlin sources under `inputs` and render everything; writes nothing.
pub fn generate(inputs: &[PathBuf]) -> Result<Generated, String> {
    let loaded = source::load(inputs)?;
    let model = analyze::analyze(&loaded);
    let mut files = BTreeMap::new();
    files.insert("INVENTORY.md".to_string(), report::markdown(&model));
    files.insert("inventory.json".to_string(), report::json(&model).render());
    for det in &model.detectors {
        if let Some(name) = &det.rust_file {
            files.insert(name.clone(), rust_out::render(&model, det));
        }
    }
    Ok(Generated { model, files })
}

/// The path as it will be once created: its longest existing ancestor, resolved, and the rest.
fn resolve_new(p: &Path) -> Result<PathBuf, String> {
    let abs = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().map_err(|e| e.to_string())?.join(p) };
    let mut rest = Vec::new();
    let mut cur = abs.as_path();
    loop {
        if let Ok(c) = cur.canonicalize() {
            let mut full = c;
            for part in rest.iter().rev() {
                full.push(part);
            }
            return Ok(full);
        }
        match (cur.file_name(), cur.parent()) {
            (Some(n), Some(parent)) => {
                rest.push(n.to_os_string());
                cur = parent;
            }
            _ => return Err(format!("{}: cannot resolve the output directory", p.display())),
        }
    }
}

/// Write the files into `out`. The scanned project is never written to: `out` may not be a
/// directory the inputs are scanned from (the input itself for a directory, the directory holding
/// it for a file: the same root `source::load` uses) or lie inside one. A directory above the
/// scanned ones is fine: nothing lands in a scanned directory. A refusal creates nothing. Starters
/// of an earlier run that this run no longer produces are removed (only files that begin with the
/// tool's marker).
pub fn write(out: &Path, inputs: &[PathBuf], files: &BTreeMap<String, String>) -> Result<(), String> {
    let target = resolve_new(out)?;
    for i in inputs {
        let root = source::scan_root(i)?;
        if target.starts_with(&root) {
            return Err(format!("the output directory {} is, or is inside, the directory scanned for {}: nothing is written into the scanned project", out.display(), i.display()));
        }
    }
    std::fs::create_dir_all(&target).map_err(|e| format!("{}: {e}", out.display()))?;
    if let Ok(rd) = std::fs::read_dir(&target) {
        let mut stale: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "rs")).collect();
        stale.sort();
        for p in stale {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if files.contains_key(name) {
                continue;
            }
            if std::fs::read_to_string(&p).is_ok_and(|t| t.starts_with(rust_out::MARKER)) {
                std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            }
        }
    }
    for (name, content) in files {
        let p = target.join(name);
        std::fs::write(&p, content).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(())
}

/// A few lines for the terminal: counts, and where the work is. No paths of the machine.
pub fn summary(g: &Generated) -> String {
    use model::DiagKind::*;
    let m = &g.model;
    let n = |k| m.diags.iter().filter(|d| d.kind == k).count();
    let starters = m.detectors.iter().filter(|d| d.rust_file.is_some()).count();
    format!(
        "{} Kotlin source(s), {} Java/Groovy file(s) not read\n{} issue(s), {} detector(s), {} starter(s) written\n{} unresolved, {} unsupported, {} note(s): see INVENTORY.md\n",
        m.kotlin_files.len(),
        m.skipped.len(),
        m.issues.len(),
        m.detectors.len(),
        starters,
        n(Unresolved),
        n(Unsupported),
        n(Note)
    )
}
