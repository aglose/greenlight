//! GradleDetector's Groovy-only checks. Keep offsets into the original script
//! and visit literal statements in their surrounding Gradle closures.
use crate::engine::FileKind;
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

const fn issue(id: &'static str) -> RuleMeta {
    RuleMeta {
        id,
        origin: Origin::Lint,
        set: "Correctness",
        severity: Severity::Error,
        default_active: false,
        default_excludes: &[],
        aliases: &[],
    }
}
static OCTAL: RuleMeta = issue("AccidentalOctal");
static GETTER: RuleMeta = issue("GradleGetter");
static INTERPOLATION: RuleMeta = issue("NotInterpolated");
static IDE: RuleMeta = RuleMeta {
    default_active: false,
    ..issue("GradleIdeError")
};
pub static ISSUES: &[&RuleMeta] = &[&OCTAL, &GETTER, &INTERPOLATION, &IDE];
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
        for (i, file) in p.files.iter().enumerate() {
            if file.kind != FileKind::Text || file.rel.rsplit('/').next() != Some("build.gradle") {
                continue;
            }
            let Ok(src) = std::fs::read_to_string(p.root.join(&file.rel)) else {
                continue;
            };
            let legacy = out.is_enabled(&IDE);
            scan(&src, i as u32, out, |blocks, tokens, findings| {
                if legacy {
                    if let Some(message) = legacy_property(blocks, tokens) {
                        findings.push((tokens[0].at, (&IDE, tokens[0].at, message.into())));
                    }
                }
                if let Some(finding) = statement(&src, blocks, tokens) {
                    findings.push((tokens[0].at, finding));
                }
            });
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Token<'a> {
    pub text: &'a str,
    pub at: usize,
}

type Finding = (&'static RuleMeta, usize, String);

pub(super) fn scan(src: &str, file: u32, out: &mut ProjectSink, mut visit: impl FnMut(&[&str], &[Token], &mut Vec<(usize, Finding)>)) {
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut depth = 0usize;
    let mut blocks = Vec::new();
    let mut tokens: Vec<Token> = Vec::new();
    let mut android = false;
    let mut findings = Vec::new();
    while i <= bytes.len() {
        let start = i;
        let ch = bytes.get(i).copied().unwrap_or(b'\n');
        i += 1;
        match ch {
            b'/' if bytes.get(i) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1
                }
                continue;
            }
            b'/' if bytes.get(i) == Some(&b'*') => {
                i += 1;
                while i < bytes.len() && !bytes[i..].starts_with(b"*/") {
                    i += 1
                }
                i = (i + 2).min(bytes.len());
                continue;
            }
            b'\'' | b'"' => {
                let width = if bytes[start..].starts_with(&[ch; 3]) { 3 } else { 1 };
                i = start + width;
                while i < bytes.len() && !bytes[i..].starts_with(&bytes[start..start + width]) {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                if i >= bytes.len() {
                    break;
                }
                i += width;
            }
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            b'\n' | b';' | b'{' | b'}' if depth == 0 => {
                if ch == b'{' {
                    let name = tokens.first().map_or("", |t| t.text);
                    android |= name == "android" && blocks.is_empty();
                    blocks.push(name);
                } else {
                    if let Some(first) = tokens.first() {
                        if blocks.last() == Some(&"plugins") && first.text == "id" || blocks.is_empty() && first.text == "apply" {
                            android |= !tokens.windows(2).any(|pair| pair[0].text == "apply" && pair[1].text == "false")
                                && tokens.iter().any(|t| t.text.trim_matches(['\'', '"']).starts_with("com.android."));
                        }
                        visit(&blocks, &tokens, &mut findings);
                    }
                    if ch == b'}' {
                        blocks.pop();
                    }
                }
                tokens.clear();
                continue;
            }
            _ if ch.is_ascii_whitespace() => continue,
            _ if ch.is_ascii_alphanumeric() || ch == b'_' || ch >= 128 => {
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] >= 128) {
                    i += 1
                }
            }
            _ => {}
        }
        tokens.push(Token {
            text: &src[start..i],
            at: start,
        });
    }
    if !android || findings.is_empty() {
        return;
    }
    let mut lines = vec![0];
    lines.extend(src.match_indices('\n').map(|(i, _)| i + 1));
    for (statement, (issue, at, msg)) in findings {
        if !out.is_enabled(issue) {
            continue;
        }
        let before = src[..statement].trim_end();
        if let Some((_, ids)) = before.rsplit('\n').next().unwrap_or("").rsplit_once("noinspection ") {
            if [issue.id, issue.set, "all"]
                .iter()
                .any(|id| crate::xml::directive_names(ids.as_bytes(), id))
            {
                continue;
            }
        }
        let line = lines.partition_point(|&off| off <= at);
        // Groovy counts code points, but lint slices the script by UTF-16 offsets.
        // Beyond a supplementary character that slice can miss the literal.
        let prefix = &src[lines[line - 1]..at];
        if prefix.chars().any(|c| c.len_utf16() > 1) {
            continue;
        }
        let col = prefix.chars().count() + 1;
        out.report_at(issue, file, line as u32, col as u32, msg);
    }
}

fn statement(src: &str, blocks: &[&str], tokens: &[Token]) -> Option<(&'static RuleMeta, usize, String)> {
    let parent = *blocks.last()?;
    let (name, mut args) = tokens.split_first()?;
    if name.text == "def" && args.get(1)?.text == "=" {
        args = &args[1..];
    }
    if args.first()?.text == "=" {
        args = &args[1..];
    } else if args.first()?.text == "(" && args.last()?.text == ")" {
        args = &args[1..args.len() - 1];
    }
    let first = args.first()?;
    let last = args.last()?;
    let value = &src[first.at..last.at + last.text.len()];
    if parent == "defaultConfig" || parent == "android" && matches!(name.text, "compileSdk" | "compileSdkVersion") {
        if value.starts_with('0') && (value.len() > 2 || matches!(value, "08" | "09")) {
            let suffix = match super::gradle::dsl::decode(value.as_bytes()) {
                Some(n) => format!("interpreted as {n}"),
                None => "and it is not a valid octal number".into(),
            };
            return Some((
                &OCTAL,
                first.at,
                format!("The leading 0 turns this number into octal which is probably not what was intended ({suffix})"),
            ));
        }
        // GradleDetector returns immediately after checking target/min SDK assignments.
        if parent == "defaultConfig"
            && !matches!(name.text, "minSdk" | "minSdkVersion" | "targetSdk" | "targetSdkVersion")
            && matches!(value, "getVersionCode" | "getVersionName")
        {
            return Some((&GETTER, name.at, "Bad method name: pick a unique method name which does not conflict with the implicit getters for the defaultConfig properties. For example, try using the prefix compute- instead of get-.".into()));
        }
    }
    let dependency = matches!(parent, "dependencies" | "declarativeDependencies")
        || name.text == "implementation" && blocks.iter().rev().nth(1) == Some(&"dependencies");
    if dependency && args.len() == 1 {
        let gav = value.strip_prefix('\'')?.strip_suffix('\'')?;
        let version = gav.split('@').next()?.split(':').nth(2)?;
        if version.contains('$') {
            return Some((&INTERPOLATION, name.at, "It looks like you are trying to substitute a version variable, but using single quotes ('). For Groovy string interpolation you must use double quotes (\").".into()));
        }
    }
    None
}

// AGP 0.12.0's GroovyGradleDetector only visits method calls. Its base
// GradleDetector (lint-checks 23.0.0) anchors both errors at the method name.
fn legacy_property(blocks: &[&str], tokens: &[Token]) -> Option<&'static str> {
    let (name, args) = tokens.split_first()?;
    let parent = *blocks.last()?;
    let arg = match args {
        [open, value, close] if open.text == "(" && close.text == ")" => value,
        [value] => value,
        _ => return None,
    };
    match name.text {
        "packageName" if parent == "defaultConfig" && arg.text.starts_with(['\'', '"']) => {
            Some("Deprecated: Replace 'packageName' with 'applicationId'")
        }
        "packageNameSuffix" if parent == "android" || blocks.iter().rev().nth(1) == Some(&"buildTypes") => {
            Some("Deprecated: Replace 'packageNameSuffix' with 'applicationIdSuffix'")
        }
        _ => None,
    }
}
