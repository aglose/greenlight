//! WorkManager 2.12's PeriodicEnqueueIssueDetector locates the resolved PsiMethod.
//! Each matching call produces a separate incident, even under @Suppress on the caller.
//! A compiled method has only a jar entry location, with no line or column.

use super::types::Typed;
use crate::classpath::zip::{Store, Zip};
use crate::rules::prelude::*;
use crate::sem::ty::{self, Ty};
use std::path::PathBuf;

pub const IMPLEMENTED: bool = true;
pub static BAD_PERIODIC_WORK_REQUEST_ENQUEUE: RuleMeta = RuleMeta {
    id: "BadPeriodicWorkRequestEnqueue",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};
pub static ISSUES: &[&RuleMeta] = &[&BAD_PERIODIC_WORK_REQUEST_ENQUEUE];
pub static UNPORTED: &[(&str, &str)] = &[];

const MESSAGE: &str = "Use `enqueueUniquePeriodicWork()` instead of `enqueue()`";
const MANAGER: &str = "androidx.work.WorkManager";
const PERIODIC: &str = "androidx.work.PeriodicWorkRequest";
const ENTRY: &str = "androidx/work/WorkManager.class";

/// Only a real jar entry has a stable path. Lint unpacks AARs into a temporary
/// directory whose name cannot be recovered from the original AAR.
pub(crate) fn declaration(classpath: &[PathBuf]) -> Option<PathBuf> {
    for path in classpath {
        if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("jar")) {
            continue;
        }
        let Ok(file) = std::fs::File::open(path) else { continue };
        let Ok(meta) = file.metadata() else { continue };
        let Ok(zip) = Zip::open(Store::File(file, meta.len())) else { continue };
        if zip.entries().any(|(_, name)| name == ENTRY.as_bytes()) {
            return Some(path.clone());
        }
    }
    None
}

// Kotlin's read-only List maps to the two wildcarded java.util.List types
// checked by the detector. MutableList has no extends wildcard.
fn matches_request(t: &Ty) -> bool {
    if ty::is_class(t, PERIODIC) {
        return true;
    }
    let Ty::Class { fq, args, .. } = t else { return false };
    fq.as_ref() == "kotlin.collections.List" && args.len() == 1 && matches!(ty::fq_of(&args[0].ty), Some(PERIODIC | "androidx.work.WorkRequest"))
}

const METHOD: u16 = 1;
const CALL: u16 = 2;
const LIBRARY: u64 = u64::MAX;

fn method_key(file: u32, node: u32) -> u64 {
    (u64::from(file) << 32) | u64::from(node)
}

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::Fun]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        if f.tree.k(n) == K::Fun {
            if cx.sem.fs.package.as_ref() == "androidx.work" && f.name_node(n).is_some_and(|name| matches!(f.text(name), b"enqueue" | b"`enqueue`")) {
                out.fact(METHOD, n, f.span(n).0, b"", b"", b"", method_key(cx.sem.fs.file, n));
            }
            return;
        }
        if !matches!(callee_name(f, n), Some(b"enqueue" | b"`enqueue`")) || cx.is_test_source() {
            return;
        }
        let Some(key) = cx.for_all_callees(n, |cx, c| {
            if !c.sig.member || c.sig.owner.as_ref() != MANAGER {
                return None;
            }
            Some(match c.sig.decl {
                Some(id) => method_key(cx.sem.w.files[id.0 as usize].file, cx.sem.w.decl(id).node),
                None => LIBRARY,
            })
        }) else { return };
        if value_args(f, n).filter_map(|a| arg_expression(f, a)).any(|arg| matches_request(&cx.sem.type_of(arg))) {
            out.fact(CALL, n, f.span(n).0, b"", b"", b"", key);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let issue = &BAD_PERIODIC_WORK_REQUEST_ENQUEUE;
        let library = std::cell::LazyCell::new(|| p.files.iter().position(|f| f.rel.ends_with("!/androidx/work/WorkManager.class")));
        for call in p.own(CALL) {
            if call.n == LIBRARY {
                if let Some(file) = *library {
                    out.report_file(issue, file as u32, MESSAGE);
                }
            } else if let Some(method) = p.own(METHOD).iter().find(|m| m.n == call.n) {
                out.report(issue, method, MESSAGE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::engine::Engine;
    use crate::oracle;
    use std::fs;
    use std::path::Path;

    #[test]
    fn compiled_work_manager() {
        let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else { return };
        let entries = fs::read_to_string(cp).unwrap();
        let mut paths = entries.lines().map(PathBuf::from);
        let Some(aar) = paths.find(|p| p.file_name().is_some_and(|s| s.to_string_lossy().starts_with("work-runtime-") && p.extension().is_some_and(|x| x == "aar"))) else { return };
        let zip = Zip::open(Store::Mem(fs::read(aar).unwrap())).unwrap();
        let (entry, _) = zip.entries().find(|(_, n)| *n == b"classes.jar").unwrap();

        // Reproduce the oracle's stable --libraries path without checking in a jar.
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/periodic_work/compiled");
        let root = std::env::temp_dir().join(format!("greenlight-periodic-{}", std::process::id()));
        fs::create_dir_all(root.join("libs")).unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        for file in ["AndroidManifest.xml", "src/Test.kt"] {
            fs::copy(fixture.join(file), root.join(file)).unwrap();
        }
        let jar = root.join("libs/work.jar");
        fs::write(&jar, zip.read(entry, &mut 0).unwrap()).unwrap();
        let mut cfg = Config::new(root.clone());
        cfg.only = vec![BAD_PERIODIC_WORK_REQUEST_ENQUEUE.id.into()];
        cfg.detekt_enabled = false;
        cfg.classpath = entries.lines().map(PathBuf::from).filter(|p| {
            p.file_name().is_some_and(|s| s == "android.jar" || s.to_string_lossy().starts_with("kotlin-stdlib"))
        }).collect();
        cfg.classpath.push(jar);
        let run = Engine::new(cfg).run();
        fs::remove_dir_all(root).unwrap();
        let expected = oracle::read_lint(&fixture.join("expected.xml"), &fixture, Some("")).unwrap();
        assert_eq!(run.findings.len(), expected.len());
        for (actual, want) in run.findings.iter().zip(expected) {
            assert_eq!(run.files[actual.file as usize].rel, want.file);
            assert_eq!((actual.line, actual.col), (want.line, want.col));
            assert_eq!(actual.msg, want.msg);
            assert_eq!(run.severity(actual), Severity::Warning);
        }
    }
}
