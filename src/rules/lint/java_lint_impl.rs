//! LintDetectorDetector.checkKotlin, only for JDK lint modules.
use super::java_source::{suppressed, visit, Token};
use crate::project::ModuleKind;
use crate::rules::prelude::*;
use std::collections::HashSet;

pub const IMPLEMENTED: bool = true;
pub static UNPORTED: &[(&str, &str)] = &[];
static USE_KOTLIN: RuleMeta = RuleMeta {
    id: "LintImplUseKotlin",
    origin: Origin::Lint,
    set: "Lint Implementation Issues",
    severity: Severity::Warning,
    default_active: false,
    default_excludes: &[],
    aliases: &[],
};
pub static ISSUES: &[&RuleMeta] = &[&USE_KOTLIN];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }
    fn wants_project(&self) -> bool {
        true
    }
    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        visit(p, out, |file, src, tokens, out| {
            let Some(info) = p.module_info(file) else { return };
            if info.kind != ModuleKind::Unknown || !info.plugins.iter().any(|id| id == "com.android.lint") {
                return;
            }
            // Upstream takes the first space-prefixed 20xx anywhere in the file.
            let year = src
                .find(" 20")
                .and_then(|at| src.get(at + 1..at + 5))
                .and_then(|s| s.parse::<u16>().ok());
            if year.is_some_and(|y| y >= 2020) {
                declarations(file, src, tokens, out);
            }
        });
    }
}

fn declarations(file: u32, src: &str, tokens: &[Token], out: &mut ProjectSink) {
    let mut bases = HashSet::new();
    let mut classes = Vec::new();
    for (i, tok) in tokens.iter().enumerate() {
        if tok.text == "import" {
            let path: String = tokens[i + 1..].iter().take_while(|t| t.text != ";").map(|t| t.text).collect();
            for (pkg, names) in [
                (
                    "com.android.tools.lint.detector.api.",
                    &["Detector", "LayoutDetector", "ResourceXmlDetector", "BinaryResourceDetector"][..],
                ),
                ("com.android.tools.lint.client.api.", &["IssueRegistry"][..]),
            ] {
                if let Some(name) = path.strip_prefix(pkg) {
                    bases.extend(names.iter().copied().filter(|&n| name == "*" || name == n));
                }
            }
        }
        if tok.text != "class" || tokens.get(i + 2).is_none_or(|t| t.text != "extends") {
            continue;
        }
        let Some(first) = tokens.get(i + 3) else { continue };
        let mut parent = first.text.to_string();
        let mut j = i + 4;
        while j + 1 < tokens.len() && tokens[j].text == "." {
            parent.push('.');
            parent.push_str(tokens[j + 1].text);
            j += 2;
        }
        classes.push((i, parent));
    }
    bases.extend([
        "com.android.tools.lint.detector.api.Detector",
        "com.android.tools.lint.client.api.IssueRegistry",
    ]);
    // Follow same-file subclasses, including forward references.
    loop {
        let before = bases.len();
        for (i, parent) in &classes {
            if bases.contains(parent.as_str()) {
                bases.insert(tokens[i + 1].text);
            }
        }
        if bases.len() == before {
            break;
        }
    }
    for (i, parent) in classes {
        if !bases.contains(parent.as_str()) {
            continue;
        }
        if suppressed(src, tokens, i, USE_KOTLIN.id) {
            continue;
        }
        let name = tokens[i + 1];
        out.report_at(
            &USE_KOTLIN,
            file,
            name.line,
            name.col,
            "New lint checks should be implemented in Kotlin to take advantage of a lot of Kotlin-specific mechanisms in the Lint API",
        );
    }
}
