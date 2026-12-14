//! `lint_scaffold`: an offline developer tool that reads a local Kotlin `IssueRegistry` and Android
//! Lint detector sources and writes a reviewable inventory and Rust starter code for a hand port to
//! `greenlight::api::lint` (issue #193). It is a cargo example: it is not part of the `greenlight`
//! binary, `greenlight check` never runs it, and it needs no JVM.
//!
//! ```text
//! cargo run --example lint_scaffold -- --out OUT_DIR PATH...
//! ```
//!
//! Each `PATH` is a Kotlin file or a directory searched recursively (hidden directories are skipped;
//! `.java` and `.groovy`/`.gradle` files are listed and never read). `OUT_DIR` receives:
//!
//! - `INVENTORY.md`: per issue the id, descriptions, category, priority, severity, enabled by
//!   default, detector, scopes and overridden callbacks, plus every unresolved expression,
//!   unsupported shape and note with `file:line:column`;
//! - `inventory.json`: the same, for tools;
//! - one `<detector>.rs` starter per detector of a supported shape (a method visitor, a UAST
//!   handler, an XML attribute visitor, or a Kotlin `build.gradle.kts` Gradle dependency/call
//!   scanner): the `Issue` statics, `issues()` and the `applicable_*` / `wants_gradle_*` hooks
//!   filled from literals, and hook bodies that report nothing, each with the original Kotlin
//!   beside a TODO.
//!
//! A starter is not registered anywhere, does not touch the lint handoff and does not disable the
//! original detector: review it, port the bodies, check it with `greenlight parity --custom`
//! against a real Android Lint report, and register it by hand. A value that is not a literal the
//! tool can read with certainty becomes a `compile_error!` in the starter and an **UNRESOLVED**
//! entry in the inventory. The same input gives byte-identical output. Nothing is written into the
//! scanned sources: `OUT_DIR` may not be a scanned directory (for a file `PATH`, the directory that
//! holds it) or lie inside one; a directory above them is allowed.

mod scaffold;

use std::path::PathBuf;

fn main() {
    let mut out: Option<PathBuf> = None;
    let mut inputs: Vec<PathBuf> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("usage: lint_scaffold --out OUT_DIR PATH...\n\nReads Kotlin lint detectors and an IssueRegistry under PATH (files or directories) and writes\nINVENTORY.md, inventory.json and one Rust starter per supported detector into OUT_DIR.\n\nOUT_DIR may not be a directory that is scanned (for a file PATH, the directory holding it) or lie\ninside one: nothing is written into the scanned sources, and a refused run creates nothing. A\ndirectory above the scanned ones is allowed.");
                return;
            }
            "--out" | "-o" => match args.next() {
                Some(d) => out = Some(PathBuf::from(d)),
                None => fail("--out needs a directory"),
            },
            s if s.starts_with('-') => fail(&format!("unknown option {s}")),
            _ => inputs.push(PathBuf::from(a)),
        }
    }
    let Some(out) = out else { fail("--out OUT_DIR is required") };
    if inputs.is_empty() {
        fail("give at least one Kotlin file or directory");
    }
    let generated = match scaffold::generate(&inputs) {
        Ok(g) => g,
        Err(e) => fail(&e),
    };
    if let Err(e) = scaffold::write(&out, &inputs, &generated.files) {
        fail(&e);
    }
    print!("{}", scaffold::summary(&generated));
}

fn fail(msg: &str) -> ! {
    eprintln!("lint_scaffold: {msg}");
    std::process::exit(2);
}
