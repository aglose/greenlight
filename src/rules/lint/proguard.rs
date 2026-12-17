//! lint's `ProguardDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ProguardDetector.java`.
//! Issues:
//! - ProguardSplit: Proguard.cfg file contains generic Android rules (gradle)
//! - Proguard: Using obsolete ProGuard configuration (gradle)
//!
//! lint runs this detector on the project's ProGuard files (`Scope.PROGUARD_FILE`). The engine
//! lists possible ProGuard files (`FileKind::Text`) and `finish` reads the ones lint analyses:
//! - a Gradle module: the debug variant's (what `./gradlew lint` checks): the files the build
//!   script names with `proguardFiles(…)` in `defaultConfig { }` or the `debug` build type, and a
//!   library's `consumerProguardFiles(…)` (`ModuleInfo::proguard_files`; checked against
//!   `./gradlew lint` on a two-module project: release-only files are not analysed);
//! - lint's command-line layout (no Gradle module): the files `project.properties`'
//!   `proguard.config` names (split at `:` and `;`, entries containing `${` skipped, relative to
//!   the project directory), else `proguard.cfg` and `proguard-project.txt` in the project
//!   directory.
//!
//! The checks, on the file's text:
//! - `Proguard`: the ADT-era rule `-keepclasseswithmembernames class * {\n    public
//!   <init>(android.` appears: reported at its start;
//! - `ProguardSplit`: `-keep public class * extends android.app.Activity` appears, and a
//!   `project.properties` beside the file mentions `proguard.config` on a line that has no `#`
//!   before it: reported at its start, naming the file.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static PROGUARD_SPLIT: RuleMeta = RuleMeta {
    id: "ProguardSplit",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static PROGUARD: RuleMeta = RuleMeta {
    id: "Proguard",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&PROGUARD_SPLIT, &PROGUARD];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let (wrong_keep, split) = (out.is_enabled(&PROGUARD), out.is_enabled(&PROGUARD_SPLIT));
        // The command-line layout's list, read once: `project.properties` at the root.
        let root_props = std::fs::read(p.root.join("project.properties")).ok();
        let cli_list = root_props.as_deref().and_then(proguard_config);
        for (file, sf) in p.files.iter().enumerate() {
            if sf.kind != FileKind::Text {
                continue;
            }
            let rel = sf.rel.as_str();
            let (dir, name) = rel.rsplit_once('/').unwrap_or(("", rel));
            let analysed = match p.module(file as u32) {
                u32::MAX => {
                    dir.is_empty()
                        && match &cli_list {
                            Some(list) => list.iter().any(|e| e.trim_start_matches("./") == name),
                            None => name == "proguard.cfg" || name == "proguard-project.txt",
                        }
                }
                m => p.module_info.get(m as usize).is_some_and(|mi| mi.proguard_files.iter().any(|f| f == rel)),
            };
            if !analysed {
                continue;
            }
            let path = p.root.join(rel);
            let Ok(contents) = std::fs::read(&path) else { continue };
            let props = std::fs::read(path.with_file_name("project.properties")).ok();
            for found in check(name, &contents, props.as_deref(), wrong_keep, split) {
                let (line, col) = line_col(&contents, found.off);
                out.report_at(found.issue, file as u32, line, col, found.msg);
            }
        }
    }
}

/// The entries of `proguard.config` in a `project.properties`, as lint's command-line project
/// reads them; `None` when the property is not there.
fn proguard_config(props: &[u8]) -> Option<Vec<String>> {
    let text = String::from_utf8_lossy(props);
    for line in text.lines() {
        let line = line.trim_start();
        let Some(rest) = line.strip_prefix("proguard.config") else { continue };
        let rest = rest.trim_start();
        let Some(value) = rest.strip_prefix('=').or_else(|| rest.strip_prefix(':')) else { continue };
        return Some(value.trim().split([':', ';']).filter(|e| !e.contains("${") && !e.is_empty()).map(|e| e.trim().to_string()).collect());
    }
    None
}

/// Line and column (1-based, UTF-16 columns) of a byte offset, as `Location.create(file,
/// contents, offset, offset)`.
pub(crate) fn line_col(text: &[u8], off: usize) -> (u32, u32) {
    let line = text[..off].iter().filter(|&&c| c == b'\n').count() as u32 + 1;
    let start = text[..off].iter().rposition(|&c| c == b'\n').map_or(0, |n| n + 1);
    (line, String::from_utf8_lossy(&text[start..off]).encode_utf16().count() as u32 + 1)
}

/// Where each line of a text starts, for many `line_col`s of one text: the same answers, without
/// reading the text from its start each time.
pub(crate) struct LineStarts(Vec<usize>);

impl LineStarts {
    pub(crate) fn new(text: &[u8]) -> LineStarts {
        LineStarts(std::iter::once(0).chain(text.iter().enumerate().filter(|&(_, &c)| c == b'\n').map(|(i, _)| i + 1)).collect())
    }

    /// `line_col(text, off)`, `text` the one this was made of.
    pub(crate) fn line_col(&self, text: &[u8], off: usize) -> (u32, u32) {
        // The lines that start at or before `off`: one more than the line ends before it.
        let line = self.0.partition_point(|&start| start <= off);
        let start = self.0[line - 1];
        (line as u32, String::from_utf8_lossy(&text[start..off]).encode_utf16().count() as u32 + 1)
    }
}

/// A finding in a ProGuard file: the issue, the byte offset in the file's text, the message.
pub(crate) struct Found {
    pub issue: &'static RuleMeta,
    pub off: usize,
    pub msg: String,
}

/// `ProguardDetector.run` on one ProGuard file: `file_name` its name, `contents` its text,
/// `project_properties` the text of the `project.properties` in the same directory, if there is
/// one; `wrong_keep` / `split` whether each issue is enabled (`context.isEnabled`).
pub(crate) fn check(file_name: &str, contents: &[u8], project_properties: Option<&[u8]>, wrong_keep: bool, split: bool) -> Vec<Found> {
    let mut out = Vec::new();
    if wrong_keep {
        if let Some(i) = find(contents, b"-keepclasseswithmembernames class * {\n    public <init>(android.") {
            out.push(Found { issue: &PROGUARD, off: i, msg: "Obsolete ProGuard file; use `-keepclasseswithmembers` instead of `-keepclasseswithmembernames`".into() });
        }
    }
    if split {
        if let Some(i) = find(contents, b"-keep public class * extends android.app.Activity") {
            // Only when project.properties actually hooks the file up, not in a comment.
            if let Some(props) = project_properties {
                if let Some(p) = find(props, b"proguard.config") {
                    let line_start = props[..p].iter().rposition(|&c| c == b'\n').map_or(0, |n| n + 1);
                    if !props[line_start..=p].contains(&b'#') {
                        out.push(Found {
                            issue: &PROGUARD_SPLIT,
                            off: i,
                            msg: format!(
                                "Local ProGuard configuration contains general Android configuration: Inherit these settings instead? Modify `project.properties` to define `proguard.config=${{sdk.dir}}/tools/proguard/proguard-android.txt:{file_name}` and then keep only project-specific configuration here"
                            ),
                        });
                    }
                }
            }
        }
    }
    out
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Line and column of an offset as `Location.create(file, contents, offset, offset)`.
    fn line_col(text: &[u8], off: usize) -> (u32, u32) {
        let line = text[..off].iter().filter(|&&c| c == b'\n').count() as u32 + 1;
        let start = text[..off].iter().rposition(|&c| c == b'\n').map_or(0, |n| n + 1);
        (line, std::str::from_utf8(&text[start..off]).unwrap().encode_utf16().count() as u32 + 1)
    }

    fn fixture(case: &str, file: &str) -> (Vec<u8>, Option<Vec<u8>>) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint/proguard").join(case);
        (std::fs::read(dir.join(file)).unwrap(), std::fs::read(dir.join("project.properties")).ok())
    }

    /// What lint reported for `tests/fixtures/lint/proguard/cli` (its `expected.xml`).
    #[test]
    fn hooked_up() {
        let (text, props) = fixture("cli", "proguard.cfg");
        let found = check("proguard.cfg", &text, props.as_deref(), true, true);
        let got: Vec<(&str, (u32, u32), &str)> = found.iter().map(|f| (f.issue.id, line_col(&text, f.off), f.msg.as_str())).collect();
        assert_eq!(
            got,
            vec![
                ("Proguard", (7, 1), "Obsolete ProGuard file; use `-keepclasseswithmembers` instead of `-keepclasseswithmembernames`"),
                ("ProguardSplit", (2, 1), "Local ProGuard configuration contains general Android configuration: Inherit these settings instead? Modify `project.properties` to define `proguard.config=${sdk.dir}/tools/proguard/proguard-android.txt:proguard.cfg` and then keep only project-specific configuration here"),
            ]
        );
    }

    /// `tests/fixtures/lint/proguard/commented`: `#proguard.config=…` does not count.
    #[test]
    fn commented_out() {
        let (text, props) = fixture("commented", "proguard-project.txt");
        let found = check("proguard-project.txt", &text, props.as_deref(), true, true);
        let got: Vec<(&str, (u32, u32))> = found.iter().map(|f| (f.issue.id, line_col(&text, f.off))).collect();
        assert_eq!(got, vec![("Proguard", (7, 1))]);
        assert!(check("proguard-project.txt", &text, None, true, true).iter().all(|f| f.issue.id == "Proguard"));
    }

    #[test]
    fn line_starts_answer_as_line_col() {
        for text in ["", "a", "\n", "\n\n", "ab\ncd\r\n\nx", "é𝄞a\n☃𝄞b\n", "x\n\u{fffd}\n"] {
            let t = text.as_bytes();
            let lines = LineStarts::new(t);
            for off in (0..=t.len()).filter(|&i| text.is_char_boundary(i)) {
                assert_eq!(lines.line_col(t, off), super::line_col(t, off), "{text:?} at {off}");
            }
        }
    }
}
