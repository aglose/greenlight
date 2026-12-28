//! lint's `LintDetectorDetector`: checks on lint checks.
//!
//! Source: lint-checks `com/android/tools/lint/checks/LintDetectorDetector.kt`.
//! Issues: LintImplIdFormat, LintImplBadUrl, LintImplTextFormat, LintImplTrimIndent,
//! LintImplUnexpectedDomain (off by default), LintImplDollarEscapes, LintImplUseUast,
//! LintImplPsiEquals (off by default), LintDocExample (off by default).
//!
//! These are `platforms = JDK_SET` issues: lint runs them only on a module that is not an Android
//! one, which under Gradle means a module applying `com.android.lint`. greenlight asks for that
//! plugin (by id, or through the version catalog) and no Android plugin.
//!
//! Left out (a miss, never an extra finding):
//! - strings held in a `val` or built by a function, and issues declared outside the class and
//!   registered through `issues`;
//! - spelling (lint's typo dictionary), so of `LintImplTextFormat`'s messages about words.

use super::types::Typed;
use crate::project::ModuleKind;
use crate::rules::prelude::*;
use crate::sem::ty::{self, Ty};
use std::collections::HashSet;

pub const IMPLEMENTED: bool = true;

const CATEGORY: &str = "Lint Implementation Issues";

const fn issue(id: &'static str, severity: Severity, default_active: bool) -> RuleMeta {
    RuleMeta { id, origin: Origin::Lint, set: CATEGORY, default_active, severity, default_excludes: &[], aliases: &[] }
}

pub static ID_FORMAT: RuleMeta = issue("LintImplIdFormat", Severity::Error, true);
pub static BAD_URL: RuleMeta = issue("LintImplBadUrl", Severity::Error, true);
pub static TEXT_FORMAT: RuleMeta = issue("LintImplTextFormat", Severity::Warning, true);
pub static TRIM_INDENT: RuleMeta = issue("LintImplTrimIndent", Severity::Error, true);
pub static UNEXPECTED_DOMAIN: RuleMeta = issue("LintImplUnexpectedDomain", Severity::Error, false);
pub static DOLLAR_ESCAPES: RuleMeta = issue("LintImplDollarEscapes", Severity::Error, true);
pub static USE_UAST: RuleMeta = issue("LintImplUseUast", Severity::Error, true);
pub static PSI_EQUALS: RuleMeta = issue("LintImplPsiEquals", Severity::Error, false);
pub static DOC_EXAMPLE: RuleMeta = issue("LintDocExample", Severity::Warning, false);

pub static ISSUES: &[&RuleMeta] = &[
    &ID_FORMAT,
    &BAD_URL,
    &TEXT_FORMAT,
    &TRIM_INDENT,
    &UNEXPECTED_DOMAIN,
    &DOLLAR_ESCAPES,
    &USE_UAST,
    &PSI_EQUALS,
    &DOC_EXAMPLE,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[
];

/// A main-source finding that waits to learn its module: `a` the message, `n` the issue (an index
/// into `ISSUES`).
const FINDING: u16 = 1;
/// A URL lint checks once for each class: `b` the URL, `n` the class's offset.
const URL: u16 = 2;
/// A test-scoped finding (`TEST_IMPLEMENTATION`: `LintImplDollarEscapes`, `LintDocExample`):
/// `a` the message, `n` the issue index in `ISSUES`.
const TEST_FINDING: u16 = 3;

const DETECTORS: &[&str] = &["Detector", "LayoutDetector", "ResourceXmlDetector", "BinaryResourceDetector"];
const CONTEXTS: &[&str] = &["Context", "JavaContext", "XmlContext", "GradleContext", "ClassContext", "ResourceContext"];
const API: &str = "com.android.tools.lint.detector.api.";
const DETECTOR_FQ: &str = "com.android.tools.lint.detector.api.Detector";
const ISSUE_REGISTRY_FQ: &str = "com.android.tools.lint.client.api.IssueRegistry";
const TEST_LINT_TASK_FQ: &str = "com.android.tools.lint.checks.infrastructure.TestLintTask";
const U_ELEMENT_FQ: &str = "org.jetbrains.uast.UElement";
const PSI_ELEMENT_FQ: &str = "com.intellij.psi.PsiElement";
const PSI_MEMBER_FQ: &str = "com.intellij.psi.PsiMember";
const PSI_METHOD_FQ: &str = "com.intellij.psi.PsiMethod";
const PSI_VARIABLE_FQ: &str = "com.intellij.psi.PsiVariable";
const PSI_TREE_UTIL_FQ: &str = "com.intellij.psi.util.PsiTreeUtil";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn node(&self, f: &KtFile, call: u32, out: &mut Sink) {
        let Some(name) = callee_name(f, call) else { return };
        if !matches!(name, b"create" | b"addMoreInfo" | b"report" | b"print" | b"println") || !imports_from(f, "com.android.tools.lint.") {
            return;
        }
        let Some(class) = detector_class(f, call) else { return };
        let mut found = Found { f, out, class };
        match name {
            b"create" => found.registration(call),
            b"addMoreInfo" => {
                let args: Vec<u32> = value_args(f, call).collect();
                if let [arg] = args[..] {
                    if let Some(e) = arg_expression(f, arg) {
                        if let Some(s) = string_of(f, e).filter(|s| !s.is_empty()) {
                            found.url(e, &s, &s);
                        }
                    }
                }
            }
            b"report" => found.report(call),
            _ => found.print(call, name),
        }
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::Binary]
    }

    fn sem_node(&self, cx: &mut Typed, node: u32, out: &mut Sink) {
        let use_uast_on = out.is_enabled(&USE_UAST);
        let psi_eq_on = out.is_enabled(&PSI_EQUALS);
        let dollar_on = out.is_enabled(&DOLLAR_ESCAPES);
        let doc_on = out.is_enabled(&DOC_EXAMPLE);
        if !use_uast_on && !psi_eq_on && !dollar_on && !doc_on {
            return;
        }
        let f = cx.f;
        match f.tree.k(node) {
            K::Call => {
                let Some(name) = callee_name(f, node) else { return };
                match name {
                    b"visitAnnotationUsage" if use_uast_on => check_super_visit_annotation_usage(cx, node, out),
                    b"files" | b"projects" if dollar_on => check_test_files_dollar(cx, node, out),
                    b"lint" if doc_on => check_doc_example_call(cx, node, out),
                    b"getBody" | b"getInitializer" | b"getParent" | b"getContainingClass" | b"getParentOfType" if use_uast_on => {
                        if in_detector_or_registry(cx, node) {
                            check_use_uast_call(cx, node, name, out);
                        }
                    }
                    b"equals" if psi_eq_on => {
                        if in_detector_or_registry(cx, node) {
                            check_psi_equals_call(cx, node, out);
                        }
                    }
                    _ => {}
                }
            }
            K::Binary if psi_eq_on => {
                if matches!(f.op_kind(node), T::EqEq | T::ExclEq) && in_detector_or_registry(cx, node) {
                    check_psi_equals_binary(cx, node, out);
                }
            }
            _ => {}
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let is_lint_plugin_module = |file: u32| {
            let m = p.module(file);
            m != u32::MAX && {
                let info = &p.module_info[m as usize];
                info.kind == ModuleKind::Unknown && info.plugins.iter().any(|x| x == "com.android.lint")
            }
        };
        let lint_module = |file: u32| !p.in_test_sources(file) && is_lint_plugin_module(file);
        for fact in p.own(FINDING) {
            if lint_module(fact.file) {
                out.report(ISSUES[fact.n as usize], fact, p.str(fact.a).to_string());
            }
        }
        let mut seen_doc: HashSet<(u32, u32)> = HashSet::new();
        for fact in p.own(TEST_FINDING) {
            if !is_lint_plugin_module(fact.file) {
                continue;
            }
            let issue = ISSUES[fact.n as usize];
            if std::ptr::eq(issue, &DOC_EXAMPLE) && !seen_doc.insert((fact.file, fact.off)) {
                continue;
            }
            out.report(issue, fact, p.str(fact.a).to_string());
        }
        let mut seen: HashSet<(u32, u64, &str)> = HashSet::new();
        for fact in p.own(URL) {
            if lint_module(fact.file) && seen.insert((fact.file, u64::from(fact.n), p.str(fact.b))) {
                let message = p.str(fact.a);
                if !message.is_empty() {
                    // The issue is the first byte.
                    let issue = if message.starts_with('B') { &BAD_URL } else { &UNEXPECTED_DOMAIN };
                    out.report(issue, fact, message[1..].to_string());
                }
            }
        }
    }
}

/// Whether the file imports `fq`'s class or its package.
fn names(f: &KtFile, simple: &str, package: &str) -> bool {
    refers_to(f, simple.as_bytes(), &format!("{package}{simple}"))
}

/// The outermost lint check or registry class around a node, as its offset: lint visits it whole.
fn detector_class(f: &KtFile, n: u32) -> Option<u32> {
    let tree = f.tree;
    let mut found = None;
    let mut cur = tree.parent_of(n);
    while let Some(c) = cur {
        if matches!(tree.k(c), K::Class | K::ObjectDeclaration) {
            if let Some(list) = tree.child(c, K::SuperTypeList) {
                let lint = tree.children(list).any(|entry| {
                    let text = f.text(entry);
                    let end = text.iter().position(|&b| !(b.is_ascii_alphanumeric() || b == b'.')).unwrap_or(text.len());
                    let Ok(name) = std::str::from_utf8(&text[..end]) else { return false };
                    DETECTORS.iter().any(|d| *d == name && names(f, d, API) || name.strip_prefix(API) == Some(d))
                        || name == "IssueRegistry" && names(f, "IssueRegistry", "com.android.tools.lint.client.api.")
                });
                if lint {
                    found = Some(f.span(c).0);
                }
            }
        }
        cur = tree.parent_of(c);
    }
    found
}

/// What `getString` makes of an expression the call writes out; `None` where lint would evaluate
/// something greenlight does not.
fn string_of(f: &KtFile, e: u32) -> Option<String> {
    let mut out = String::new();
    append(f, e, &mut out).then_some(out)
}

fn append(f: &KtFile, e: u32, out: &mut String) -> bool {
    let tree = f.tree;
    match tree.k(e) {
        K::StringTemplate => tree.children(e).all(|entry| append_entry(f, entry, out)),
        K::Binary if f.op_kind(e) == T::Plus => tree.children(e).filter(|&c| tree.k(c) != K::OperationRef).all(|c| append(f, c, out)),
        K::DotQualified => match qualified_parts(f, e) {
            Some((receiver, selector)) if tree.k(selector) == K::Call && callee_name(f, selector).is_some_and(|n| n.starts_with(b"trim")) => append(f, receiver, out),
            _ => false,
        },
        _ => false,
    }
}

fn append_entry(f: &KtFile, entry: u32, out: &mut String) -> bool {
    let tree = f.tree;
    let Ok(text) = std::str::from_utf8(f.text(entry)) else { return false };
    match tree.k(entry) {
        K::LiteralStringEntry => {
            out.push_str(text);
            !text.contains('\r')
        }
        K::EscapeStringEntry => {
            let c = match text.as_bytes().get(1) {
                Some(b'n') => '\n',
                Some(b't') => '\t',
                Some(b'b') => '\u{8}',
                Some(b'r') => '\r',
                Some(b'\'') => '\'',
                Some(b'"') => '"',
                Some(b'\\') => '\\',
                Some(b'$') => '$',
                Some(b'u') => match u32::from_str_radix(&text[2..], 16).ok().and_then(char::from_u32) {
                    Some(c) => c,
                    None => return false,
                },
                _ => return false,
            };
            out.push(c);
            true
        }
        // `$name` is nothing to lint's `getString`; `${…}` is the value of a literal.
        K::ShortTemplateEntry => true,
        K::LongTemplateEntry => {
            let Some(inner) = tree.first_child(entry) else { return true };
            match tree.k(inner) {
                K::StringTemplate => append(f, inner, out),
                K::CharConst | K::IntConst => {
                    let t = f.text(inner);
                    if tree.k(inner) == K::IntConst {
                        out.push_str(&String::from_utf8_lossy(t));
                        true
                    } else if t.len() == 3 {
                        out.push(t[1] as char);
                        true
                    } else {
                        false
                    }
                }
                K::NameRef | K::DotQualified => true,
                _ => false,
            }
        }
        _ => false,
    }
}

struct Found<'a, 'f> {
    f: &'a KtFile<'f>,
    out: &'a mut Sink,
    class: u32,
}

impl Found<'_, '_> {
    fn add(&mut self, issue: &'static RuleMeta, node: u32, off: u32, message: &str) {
        let index = ISSUES.iter().position(|m| std::ptr::eq(*m, issue)).unwrap_or(0);
        self.out.fact(FINDING, node, off, message.as_bytes(), b"", b"", index as _);
    }

    /// `getStringLocation`: where `needle` is written, looked for from the argument's start; one
    /// found past the argument gives way to an earlier one, and none to the argument itself.
    fn locate(&self, argument: u32, needle: &str, before: usize) -> u32 {
        let (start, end) = self.f.span(argument);
        let (src, needle) = (self.f.src, needle.as_bytes());
        let at = |i: usize| src.get(i..).is_some_and(|rest| rest.starts_with(needle));
        let Some(mut index) = (start as usize..src.len()).find(|&i| at(i)) else { return start };
        index += before;
        if index > end as usize {
            if let Some(earlier) = (0..=start as usize).rev().find(|&i| at(i)) {
                index = earlier;
            }
        }
        index as u32
    }

    /// `Issue.create(…)`.
    fn registration(&mut self, call: u32) {
        let f = self.f;
        let tree = f.tree;
        let Some(q) = tree.parent_of(call).filter(|&q| tree.k(q) == K::DotQualified) else { return };
        let Some((receiver, selector)) = qualified_parts(f, q) else { return };
        let issue_class = match f.text(receiver) {
            b"Issue" => names(f, "Issue", API),
            other => other == b"com.android.tools.lint.detector.api.Issue",
        };
        if selector != call || !issue_class {
            return;
        }
        for (position, arg) in value_args(f, call).enumerate() {
            let name = match f.tree.child(arg, K::ValueArgumentName) {
                Some(n) => f.text(n),
                None => match position {
                    0 => &b"id"[..],
                    1 => b"briefDescription",
                    2 => b"explanation",
                    _ => continue,
                },
            };
            let Some(e) = arg_expression(f, arg) else { continue };
            let Some(s) = string_of(f, e).filter(|s| !s.is_empty()) else { continue };
            match name {
                b"id" => self.id(e, &s),
                b"briefDescription" => self.summary(e, &s),
                b"explanation" => {
                    self.lint_string(e, &s);
                    self.trim_indent(e);
                    self.continuations(e, &s);
                }
                b"moreInfo" => self.url(e, &s, &s),
                _ => {}
            }
        }
    }

    fn id(&mut self, argument: u32, id: &str) {
        if matches!(id, "IncompatibleMediaBrowserServiceCompatVersion" | "PrivateMemberAccessBetweenOuterAndInnerClass" | "PermissionImpliesUnsupportedChromeOsHardware") {
            return;
        }
        let leaf = match id.rfind('.') {
            Some(i) if i + 2 < id.len() => &id[i + 1..],
            _ => id,
        };
        let Some(first) = leaf.chars().next() else { return };
        let message = if !first.is_uppercase() || !leaf.chars().any(char::is_lowercase) {
            "Lint issue IDs should use capitalized camel case, such as `MyIssueId`"
        } else if id.contains(' ') {
            "Lint issue IDs should not contain spaces, such as `MyIssueId`"
        } else if leaf.encode_utf16().count() >= 40 {
            "Lint issue IDs should be reasonably short (< 40 chars); they're used in suppress annotations etc"
        } else {
            return;
        };
        let at = self.f.span(argument).0;
        self.add(&ID_FORMAT, argument, at, message);
    }

    fn summary(&mut self, argument: u32, title: &str) {
        let at = self.locate(argument, title, 0);
        if title.encode_utf16().count() > 60 {
            self.add(&TEXT_FORMAT, argument, at, "The issue summary should be shorter; typically just a 3-6 words; it's used as a topic header in HTML reports and in the IDE inspections window");
        } else {
            if title.chars().next().is_some_and(char::is_lowercase) {
                self.add(&TEXT_FORMAT, argument, at, "The issue summary should be capitalized");
            }
            if title.ends_with('.') {
                self.add(&TEXT_FORMAT, argument, at, "The issue summary should *not* end with a period (think of it as a headline)");
            }
        }
    }

    /// `context.report(…)`: every string from the third argument on is a message.
    fn report(&mut self, call: u32) {
        let f = self.f;
        let tree = f.tree;
        let Some(q) = tree.parent_of(call).filter(|&q| tree.k(q) == K::DotQualified) else { return };
        let Some((receiver, selector)) = qualified_parts(f, q) else { return };
        if selector != call || tree.k(receiver) != K::NameRef || !is_context_parameter(f, call, f.text(receiver)) {
            return;
        }
        for arg in value_args(f, call).skip(2) {
            let Some(e) = arg_expression(f, arg) else { continue };
            // Only what is a `String` by how it is written.
            if !starts_with_string(f, e) {
                continue;
            }
            let Some(s) = string_of(f, e) else { continue };
            self.lint_string(e, &s);
            let without_last = match s.char_indices().last() {
                Some((i, _)) => &s[..i],
                None => "",
            };
            if s.ends_with('.') && !without_last.contains('.') && !without_last.contains('?') && !s.ends_with(" etc.") {
                let at = self.locate(e, &s, 0);
                self.add(&TEXT_FORMAT, e, at, "Single sentence error messages should not end with a period");
            }
        }
    }

    fn lint_string(&mut self, argument: u32, s: &str) {
        // `checkUrls`: every `http://` first, then the `https://` after the last of them.
        let mut start = 0;
        while let Some(index) = s[start..].find("http://").or_else(|| s[start..].find("https://")).map(|i| i + start) {
            let end = find_url_end(s.as_bytes(), index);
            let Some(url) = s.get(index..end) else { break };
            self.url(argument, url, url);
            start = end;
        }
        // A question mark after a space.
        let b = s.as_bytes();
        for index in 1..b.len() {
            if b[index] == b'?' && b[index - 1] == b' ' && !in_code_fragment(b, index) {
                let mut from = index.saturating_sub(5);
                while !s.is_char_boundary(from) {
                    from -= 1;
                }
                let window = format!("{}?", &s[from..index]);
                let at = self.locate_window(argument, &window, index - from, "?");
                self.add(&TEXT_FORMAT, argument, at, "Question marks should not be separated by a space");
            }
        }
        if s.contains('`') {
            return;
        }
        let fragment = xml_fragment(b)
            .map(|r| (r, "an XML reference"))
            .or_else(|| call_fragment(b).map(|r| (r, "a call")))
            .or_else(|| camel_case_fragment(b).map(|r| (r, "a code reference")));
        if let Some(((from, to), kind)) = fragment {
            if let Some(found) = s.get(from..to) {
                let at = self.locate(argument, found, 0);
                let message = format!("\"{found}\" looks like {kind}; surround with backtics in string to display as symbol, e.g. \\`{found}\\`");
                self.add(&TEXT_FORMAT, argument, at, &message);
            }
        }
        self.concatenations(argument, s);
    }

    /// `getStringLocation` with a window: `window` is searched for, and the finding is `caret`
    /// bytes into it.
    fn locate_window(&self, argument: u32, window: &str, caret: usize, string: &str) -> u32 {
        let (start, end) = self.f.span(argument);
        let src = self.f.src;
        let Some(found) = (start as usize..src.len()).find(|&i| src[i..].starts_with(window.as_bytes())) else { return start };
        let mut index = found + caret;
        if index > end as usize {
            if let Some(earlier) = (0..=start as usize).rev().find(|&i| src[i..].starts_with(string.as_bytes())) {
                index = earlier;
            }
        }
        index as u32
    }

    /// A line continuation with no space before it.
    fn concatenations(&mut self, argument: u32, string: &str) {
        let s = trim_indent(string);
        let b = s.as_bytes();
        let space = |i: usize| b[i].is_ascii_whitespace();
        let mut offset = 0;
        while let Some(i) = s[offset..].find("\\\n").map(|i| i + offset) {
            offset = i;
            // Words of other than ASCII are left alone.
            if offset > 0 && !space(offset - 1) && b[offset - 1].is_ascii() {
                let begin = s[..offset].rfind('\n').map_or(0, |i| i + 1);
                let mut word = offset - 1;
                while word > 0 && !space(word - 1) {
                    word -= 1;
                }
                let mut next = offset + 2;
                while next + 1 < b.len() && !space(next) {
                    next += 1;
                }
                if let (Some(window), Some(previous), Some(following), Some(pair)) = (s.get(begin..offset - 1), s.get(word..offset - 1), s.get(offset + 2..next), s.get(offset - 1..offset + 1)) {
                    let at = self.locate_window(argument, window, window.len(), pair);
                    let message = format!("This line continuation (**\\**) should probably be preceded by a space character, otherwise this will render as a single word \"{previous}{following}\", not \"{previous} {following}\"");
                    self.add(&TEXT_FORMAT, argument, at, &message);
                }
            }
            offset += 2;
        }
    }

    /// Lines of an explanation that look like one paragraph broken in two.
    fn continuations(&mut self, argument: u32, string: &str) {
        let lines: Vec<&str> = string.split('\n').collect();
        let mut preformatted = false;
        for pair in lines.windows(2) {
            let (line, next) = (pair[0].trim(), pair[1].trim());
            if line.is_empty() {
                continue;
            }
            if line.starts_with("```") {
                preformatted = !preformatted;
                continue;
            }
            if preformatted || line.ends_with('\\') || implies_new_line(line, next) {
                continue;
            }
            let at = self.locate(argument, line, 0);
            self.add(&TEXT_FORMAT, argument, at, "Multi-line issue explanation strings will interpret line separators as hard breaks, and this looks like a continuation of the same paragraph. Consider using \\ at the end of the previous line to indicate that the lines should be joined, or add a blank line between unrelated sentences, or suppress this issue type here.");
            return;
        }
    }

    fn trim_indent(&mut self, argument: u32) {
        let f = self.f;
        if f.tree.k(argument) != K::DotQualified {
            return;
        }
        let Some((_, selector)) = qualified_parts(f, argument) else { return };
        if f.tree.k(selector) != K::Call {
            return;
        }
        let Some(method @ (b"trimIndent" | b"trimMargin")) = callee_name(f, selector) else { return };
        let message = format!("No need to call `.{}()` in issue registration strings; they are already trimmed by indent by lint when displaying to users", String::from_utf8_lossy(method));
        let at = f.span(selector).0;
        self.add(&TRIM_INDENT, selector, at, &message);
    }

    fn url(&mut self, argument: u32, url: &str, needle: &str) {
        let at = self.locate(argument, needle, 0);
        let message = match check_url(url) {
            Some((issue, message)) => format!("{}{message}", if std::ptr::eq(issue, &BAD_URL) { 'B' } else { 'U' }),
            None => String::new(),
        };
        let class = self.class;
        self.out.fact(URL, argument, at, message.as_bytes(), url.as_bytes(), b"", class as _);
    }

    /// Printing to the console.
    fn print(&mut self, call: u32, name: &[u8]) {
        let f = self.f;
        let tree = f.tree;
        let mut whole = call;
        if let Some(q) = tree.parent_of(call).filter(|&q| tree.k(q) == K::DotQualified) {
            if let Some((receiver, selector)) = qualified_parts(f, q) {
                if selector == call {
                    if !matches!(f.text(receiver), b"System.out" | b"System.err") {
                        return;
                    }
                    whole = q;
                }
            }
        }
        if whole == call {
            // `kotlin.io`'s, not something else of that name.
            if imported(f, name).is_some() || (0..tree.len()).any(|n| tree.k(n) == K::Fun && f.name(n) == Some(name)) {
                return;
            }
            let mut cur = tree.parent_of(call);
            while let Some(c) = cur {
                match tree.k(c) {
                    // A lambda may have a receiver with a `print` of its own.
                    K::Lambda => return,
                    K::Fun if receiver_type(f, c).is_some() => return,
                    _ => {}
                }
                cur = tree.parent_of(c);
            }
        }
        let at = f.span(whole).0;
        self.add(&TEXT_FORMAT, call, at, "Lint checks should not be printing to console; use `LintClient.log` instead");
    }
}

/// Whether the name is a parameter of an enclosing function, typed with one of lint's contexts.
fn is_context_parameter(f: &KtFile, n: u32, name: &[u8]) -> bool {
    let tree = f.tree;
    let mut cur = tree.parent_of(n);
    while let Some(c) = cur {
        if tree.k(c) == K::Fun {
            if let Some(param) = value_params(f, c).find(|&p| f.name(p) == Some(name)) {
                let Some(t) = declared_type(f, param) else { return false };
                return CONTEXTS.iter().any(|class| f.text(t) == class.as_bytes() && names(f, class, API));
            }
        }
        cur = tree.parent_of(c);
    }
    false
}

fn starts_with_string(f: &KtFile, e: u32) -> bool {
    match f.tree.k(e) {
        K::StringTemplate => true,
        K::Binary if f.op_kind(e) == T::Plus => f.tree.first_child(e).is_some_and(|c| starts_with_string(f, c)),
        K::DotQualified => qualified_parts(f, e).is_some_and(|(receiver, selector)| callee_name(f, selector).is_some_and(|n| n.starts_with(b"trim")) && starts_with_string(f, receiver)),
        _ => false,
    }
}

/// lint's `TextFormat.findUrlEnd`.
fn find_url_end(s: &[u8], start: usize) -> usize {
    let mut end = start + if s[start..].starts_with(b"http://") { 7 } else { 8 };
    while end < s.len() {
        let d = s[end];
        if !(d.is_ascii_alphanumeric() || b"-_.*+%/#:@!$&'~[]();?=,".contains(&d)) {
            break;
        }
        if d == b')' && start > 0 && s[start - 1] == b'(' {
            break;
        }
        end += 1;
    }
    if matches!(s[end - 1], b'.' | b')' | b'!' | b',') {
        end -= 1;
    }
    end
}

/// lint's `checkUrl`: what is wrong with a link.
fn check_url(url: &str) -> Option<(&'static RuleMeta, String)> {
    if matches!(url, "http://schemas.android.com/apk/res-auto" | "http://schemas.android.com/apk/res/android" | "http://schemas.android.com/tools") {
        return None;
    }
    if url.contains("b.android.com") || url.contains("code.google.com/p/android/issues/") {
        return Some((&BAD_URL, "Don't point to old `http://b.android.com` links; should be using `https://issuetracker.google.com` instead".to_string()));
    }
    if url.starts_with("https://issuetracker.google.com/") {
        let length = url[url.rfind('/').map_or(0, |i| i + 1)..].encode_utf16().count();
        return (length < 9).then(|| (&BAD_URL, format!("Suspicious issue tracker length; expected a 9 digit issue id, but was {length}")));
    }
    // `java.net.URL`, for the plain forms.
    let Some((protocol, rest)) = url.split_once(':') else {
        return Some((&BAD_URL, format!("The URL `{url}` cannot be parsed: java.net.MalformedURLException: no protocol: {url}")));
    };
    let protocol = protocol.to_ascii_lowercase();
    match protocol.as_str() {
        "mailto" => return None,
        "http" | "https" => {}
        "ftp" | "file" => return Some((&BAD_URL, format!("Unexpected protocol `{protocol}` in `{url}`"))),
        _ => return None,
    }
    let rest = rest.strip_prefix("//")?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(authority_end);
    // User names, ports and addresses in brackets are not followed.
    let host = match authority.split_once(':') {
        Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
        Some(_) => return None,
        None => authority,
    };
    if host.contains(['@', '[']) {
        return None;
    }
    if host.contains("corp.google.com") || host.contains("googleplex.com") {
        return Some((&UNEXPECTED_DOMAIN, format!("Don't use internal Google links (`{url}`)")));
    }
    let allowed = [".google.com", ".android.com", ".wikipedia.org", ".groovy-lang.org", ".sqlite.org"].iter().any(|s| host.ends_with(s))
        || matches!(host, "goo.gle" | "android.com" | "android-developers.googleblog.com" | "android-developers.blogspot.com" | "g.co" | "material.io" | "android.github.io" | "stackoverflow.com" | "tools.ietf.org" | "kotlinlang.org" | "bugs.eclipse.org")
        || host == "medium.com" && path.starts_with("/androiddevelopers/");
    if !allowed {
        Some((&UNEXPECTED_DOMAIN, format!("Unexpected URL host `{host}`; for the builtin Android Lint checks make sure to use an authoritative link (`{url}`)")))
    } else if protocol == "http" {
        Some((&UNEXPECTED_DOMAIN, format!("Use https, not http, for more info links (`{url}`)")))
    } else {
        None
    }
}

fn in_code_fragment(s: &[u8], index: usize) -> bool {
    let (mut escaped, mut code) = (false, false);
    for &c in &s[..index] {
        if escaped {
            escaped = false;
        } else if c == b'`' {
            code = !code;
        } else if c == b'\\' {
            escaped = true;
        }
    }
    code
}

/// The first match of `<.+>`.
fn xml_fragment(s: &[u8]) -> Option<(usize, usize)> {
    (0..s.len()).filter(|&i| s[i] == b'<').find_map(|i| {
        let line_end = s[i..].iter().position(|&c| c == b'\n' || c == b'\r').map_or(s.len(), |n| i + n);
        let close = s[i..line_end].iter().rposition(|&c| c == b'>')? + i;
        (close >= i + 2).then_some((i, close + 1))
    })
}

/// The first match of `[a-zA-Z().=]+\(.*\)`.
fn call_fragment(s: &[u8]) -> Option<(usize, usize)> {
    let class = |c: u8| c.is_ascii_alphabetic() || b"().=".contains(&c);
    (0..s.len()).filter(|&i| class(s[i])).find_map(|i| {
        let run = s[i..].iter().position(|&c| !class(c)).map_or(s.len(), |n| i + n);
        // The greedy run gives back as little as it must: the last `(` with a `)` after it.
        (i + 1..run).rev().filter(|&open| s[open] == b'(').find_map(|open| {
            let line_end = s[open..].iter().position(|&c| c == b'\n' || c == b'\r').map_or(s.len(), |n| open + n);
            let close = s[open + 1..line_end].iter().rposition(|&c| c == b')')? + open + 1;
            Some((i, close + 1))
        })
    })
}

/// The first match of `[a-zA-Z]+[a-z]+[A-Z][a-z]+`.
fn camel_case_fragment(s: &[u8]) -> Option<(usize, usize)> {
    (0..s.len()).filter(|&i| s[i].is_ascii_alphabetic()).find_map(|i| {
        let run = s[i..].iter().position(|c| !c.is_ascii_alphabetic()).map_or(s.len(), |n| i + n);
        let capital = (i + 2..run.saturating_sub(1)).rev().find(|&k| s[k].is_ascii_uppercase() && s[k - 1].is_ascii_lowercase() && s[k + 1].is_ascii_lowercase())?;
        let end = s[capital + 1..].iter().position(|c| !c.is_ascii_lowercase()).map_or(s.len(), |n| capital + 1 + n);
        Some((i, end))
    })
}

/// Kotlin's `trimIndent`.
fn trim_indent(s: &str) -> String {
    let lines: Vec<&str> = s.split('\n').collect();
    let blank = |l: &str| l.chars().all(char::is_whitespace);
    let indent = lines.iter().filter(|l| !blank(l)).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let last = lines.len() - 1;
    lines
        .iter()
        .enumerate()
        .filter(|&(i, l)| !((i == 0 || i == last) && blank(l)))
        .map(|(_, l)| l.get(indent..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `line`, after `previous`, starts something of its own.
fn implies_new_line(previous: &str, line: &str) -> bool {
    let mut chars = line.chars();
    let Some(first) = chars.next() else { return true };
    if previous.ends_with(':') || line.starts_with('-') || line.starts_with('*') || line.starts_with("```") {
        return true;
    }
    // `(1) …` and `1. …`.
    if first == '(' {
        let inner = chars.as_str();
        let n = inner.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).unwrap_or(inner.len());
        return n > 0 && inner[n..].starts_with(')');
    }
    first.is_ascii_digit() && line.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with('.')
}

// --- Semantic checks: LintImplUseUast, LintImplPsiEquals, LintImplDollarEscapes, LintDocExample

fn issue_idx(meta: &'static RuleMeta) -> u64 {
    ISSUES.iter().position(|m| std::ptr::eq(*m, meta)).unwrap_or(0) as u64
}

fn emit_finding(out: &mut Sink, issue: &'static RuleMeta, node: u32, off: u32, msg: &str) {
    out.fact(FINDING, node, off, msg.as_bytes(), b"", b"", issue_idx(issue));
}

fn emit_test_finding(out: &mut Sink, issue: &'static RuleMeta, node: u32, off: u32, msg: &str) {
    out.fact(TEST_FINDING, node, off, msg.as_bytes(), b"", b"", issue_idx(issue));
}

/// Whole call span as UAST `context.getLocation(call: UCallExpression)` sees it: includes the
/// receiver for `a.foo()` / `a?.foo()`.
fn call_location_node(f: &KtFile, call: u32) -> u32 {
    if let Some(p) = f.tree.parent_of(call) {
        if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.last_child(p) == Some(call) {
            return p;
        }
    }
    call
}

fn call_receiver(f: &KtFile, call: u32) -> Option<u32> {
    let p = f.tree.parent_of(call)?;
    if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.last_child(p) == Some(call) {
        f.tree.first_child(p)
    } else {
        None
    }
}

fn unwrap_parens(f: &KtFile, mut e: u32) -> u32 {
    while f.tree.k(e) == K::Parenthesized {
        match f.tree.first_child(e) {
            Some(c) => e = c,
            None => break,
        }
    }
    e
}

fn is_null_literal(f: &KtFile, e: u32) -> bool {
    f.tree.k(unwrap_parens(f, e)) == K::Null
}

fn inherits_from(cx: &mut Typed, ty: &Ty, target: &str) -> bool {
    matches!(cx.sem.as_super(ty, target), Ok(Some(_)))
}

fn fq_inherits_from(cx: &mut Typed, fq: &str, target: &str) -> bool {
    if fq == target {
        return true;
    }
    let t = ty::cls(fq);
    inherits_from(cx, &t, target)
}

/// Whether `node` sits inside a class or object inheriting from `Detector` or `IssueRegistry`.
fn in_detector_or_registry(cx: &mut Typed, node: u32) -> bool {
    let tree = cx.f.tree;
    let mut cur = tree.parent_of(node);
    while let Some(c) = cur {
        if matches!(tree.k(c), K::Class | K::ObjectDeclaration) {
            if let Some(fq) = cx.sem.class_fq_of_node(c) {
                if fq_inherits_from(cx, &fq, DETECTOR_FQ) || fq_inherits_from(cx, &fq, ISSUE_REGISTRY_FQ) {
                    return true;
                }
            }
        }
        cur = tree.parent_of(c);
    }
    false
}

/// `super.visitAnnotationUsage(...)` with 4 parameters (`LintDetectorDetector.visitMethodCall`).
fn check_super_visit_annotation_usage(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let Some(recv) = call_receiver(f, call) else { return };
    if f.tree.k(recv) != K::Super {
        return;
    }
    let mut cur = f.tree.parent_of(call);
    let mut class = None;
    while let Some(c) = cur {
        if matches!(f.tree.k(c), K::Class | K::ObjectDeclaration | K::ObjectLiteral) {
            class = Some(c);
            break;
        }
        cur = f.tree.parent_of(c);
    }
    let Some(c) = class else { return };
    let matches_4_params = cx
        .super_callees(recv, call, c)
        .is_some_and(|sigs| !sigs.is_empty() && sigs.iter().all(|s| s.params.len() == 4));
    if matches_4_params {
        let loc_node = call_location_node(f, call);
        emit_finding(out, &USE_UAST, loc_node, f.span(loc_node).0, "Do not invoke `super.visitAnnotationUsage`");
    }
}

/// `LintDetectorVisitor.visitCallExpression` checks for `LintImplUseUast`.
fn check_use_uast_call(cx: &mut Typed, call: u32, name: &[u8], out: &mut Sink) {
    let f = cx.f;
    let (target_class, msg, check_uast): (&str, &str, bool) = match name {
        b"getBody" => (
            PSI_METHOD_FQ,
            "Don't call PsiMethod#getBody(); you must use UAST instead. If you don't have a UMethod call UastFacade.getMethodBody(method)",
            false,
        ),
        b"getInitializer" => (
            PSI_VARIABLE_FQ,
            "Don't call PsiField#getInitializer(); you must use UAST instead. If you don't have a UField call UastFacade.getInitializerBody(field)",
            false,
        ),
        b"getParent" => (
            PSI_ELEMENT_FQ,
            "Don't call `PsiElement#getParent()`; you should use UAST instead and call `getUastParent()`",
            true,
        ),
        b"getContainingClass" => (
            PSI_MEMBER_FQ,
            "Don't call `PsiMember#getContainingClass()`; you should use UAST instead and call `getContainingUClass()`",
            true,
        ),
        b"getParentOfType" => {
            let Some(first_arg) = value_args(f, call).next().and_then(|a| arg_expression(f, a)) else { return };
            let arg_ty = cx.sem.type_of(first_arg);
            if !inherits_from(cx, &arg_ty, U_ELEMENT_FQ) {
                return;
            }
            (
                PSI_TREE_UTIL_FQ,
                "Don't call `PsiTreeUtil#getParentOfType()`; you should use UAST instead and call `UElement.parentOfType`",
                false,
            )
        }
        _ => return,
    };

    if check_uast {
        if let Some(recv) = call_receiver(f, call) {
            let recv_ty = cx.sem.type_of(recv);
            if ty::fq_of(&recv_ty).is_some() && !inherits_from(cx, &recv_ty, U_ELEMENT_FQ) {
                return;
            }
        }
    }

    let ok = cx
        .for_all_callees(call, |cx, callee| {
            let owner = &*callee.sig.owner;
            Some(fq_inherits_from(cx, owner, target_class))
        })
        .unwrap_or(false);
    if ok {
        let loc_node = call_location_node(f, call);
        emit_finding(out, &USE_UAST, loc_node, f.span(loc_node).0, msg);
    }
}

const PSI_EQ_MSG: &str = "Don't compare PsiElements with `equals`, use `isEquivalentTo(PsiElement)` instead";

/// `LintDetectorVisitor.visitBinaryExpression` (`==` / `!=`) for `LintImplPsiEquals`.
fn check_psi_equals_binary(cx: &mut Typed, bin: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let mut exprs = tree.children(bin).filter(|&c| tree.k(c) != K::OperationRef);
    let (Some(left), Some(right)) = (exprs.next(), exprs.next()) else { return };
    if is_null_literal(f, left) || is_null_literal(f, right) {
        return;
    }
    let left_ty = cx.sem.type_of(left);
    if inherits_from(cx, &left_ty, PSI_ELEMENT_FQ) {
        emit_finding(out, &PSI_EQUALS, bin, f.span(bin).0, PSI_EQ_MSG);
    }
}

/// `LintDetectorVisitor.visitCallExpression` (`equals(...)`) for `LintImplPsiEquals`.
fn check_psi_equals_call(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let Some(recv) = call_receiver(f, call) else { return };
    let first_arg = value_args(f, call).next().and_then(|a| arg_expression(f, a));
    if is_null_literal(f, recv) || first_arg.is_some_and(|a| is_null_literal(f, a)) {
        return;
    }
    let recv_ty = cx.sem.type_of(recv);
    if inherits_from(cx, &recv_ty, PSI_ELEMENT_FQ) {
        let loc_node = call_location_node(f, call);
        emit_finding(out, &PSI_EQUALS, loc_node, f.span(loc_node).0, PSI_EQ_MSG);
    }
}

/// `LintDetectorDetector.visitMethodCall` (`files` / `projects` returning `TestLintTask`) for
/// `LintImplDollarEscapes`.
fn check_test_files_dollar(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let returns_task = cx
        .for_all_callees(call, |_, callee| Some(ty::fq_of(&callee.sig.ret) == Some(TEST_LINT_TASK_FQ)))
        .unwrap_or(false);
    if !returns_task {
        return;
    }
    for arg in value_args(f, call) {
        let Some(e) = arg_expression(f, arg) else { continue };
        check_test_file_arg_for_dollar(f, e, out);
    }
}

fn check_test_file_arg_for_dollar(f: &KtFile, expr: u32, out: &mut Sink) {
    let tree = f.tree;
    let e = unwrap_parens(f, expr);
    // `findSelector`: `a.b()` -> `b()`, `b()` -> `b()`.
    let sel = if matches!(tree.k(e), K::DotQualified | K::SafeQualified) {
        tree.last_child(e).unwrap_or(e)
    } else {
        e
    };
    if tree.k(sel) != K::Call {
        return;
    }
    let Some(method) = callee_name(f, sel) else { return };
    if !matches!(method, b"gradle" | b"java" | b"manifest" | b"xml" | b"kotlin" | b"kt" | b"kts") {
        return;
    }
    let args: Vec<u32> = value_args(f, sel).collect();
    let source_arg = if args.len() > 1 {
        args[1]
    } else if args.len() == 1 {
        args[0]
    } else {
        return;
    };
    let Some(source) = arg_expression(f, source_arg) else { return };
    let text = f.text_str(source);
    // Mirrors `checkDollarSubstitutions`: prefers `${"$"}` over `${'$'}`, reports once per
    // test file source expression at the start of the first matching escape.
    let idx = text.find("${\"$\"}").or_else(|| text.find("${'$'}"));
    if let Some(rel) = idx {
        let off = f.span(source).0 + rel as u32;
        emit_test_finding(
            out,
            &DOLLAR_ESCAPES,
            source,
            off,
            "In unit tests, use the fullwidth dollar sign, `＄`, instead of `$`, to avoid having to use cumbersome escapes. Lint will treat a `＄` as a `$`.",
        );
    }
}

/// `LintDetectorDetector.visitMethodCall` (`lint()` returning `TestLintTask`) for `LintDocExample`.
fn check_doc_example_call(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let returns_task = cx
        .for_all_callees(call, |_, callee| Some(ty::fq_of(&callee.sig.ret) == Some(TEST_LINT_TASK_FQ)))
        .unwrap_or(false);
    if !returns_task {
        return;
    }
    if copyright_year(f.src) < 2021 {
        return;
    }
    let tree = f.tree;
    let mut cur = tree.parent_of(call);
    let mut cls = None;
    while let Some(c) = cur {
        if matches!(tree.k(c), K::Class | K::ObjectDeclaration) {
            cls = Some(c);
            break;
        }
        cur = tree.parent_of(c);
    }
    let Some(class_node) = cls else { return };
    let Some(body) = tree.child(class_node, K::ClassBody) else { return };
    let mut first_test: Option<u32> = None;
    for child in tree.children(body) {
        if tree.k(child) != K::Fun {
            continue;
        }
        let Some(name) = f.name(child) else { continue };
        if name.starts_with(b"testDocumentationExample") {
            return;
        }
        if name.starts_with(b"test") && first_test.is_none() {
            first_test = Some(child);
        }
    }
    if let Some(first) = first_test {
        emit_test_finding(
            out,
            &DOC_EXAMPLE,
            first,
            f.span(first).0,
            "Expected to also find a documentation example test (`testDocumentationExample`) which shows a simple, typical scenario which triggers the test, and which will be extracted into lint's per-issue documentation pages",
        );
    }
}

/// `LintDetectorDetector.getCopyrightYear`: finds the first `" 20"` followed by two ASCII digits.
fn copyright_year(src: &[u8]) -> i32 {
    let Ok(text) = std::str::from_utf8(src) else { return -1 };
    let Some(idx) = text.find(" 20") else { return -1 };
    let Some(year) = text.get(idx + 1..idx + 5) else { return -1 };
    let b = year.as_bytes();
    if b.len() == 4 && b[2].is_ascii_digit() && b[3].is_ascii_digit() {
        year.parse::<i32>().unwrap_or(-1)
    } else {
        -1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::engine::Engine;

    #[test]
    fn opt_in_lint_detector_issues_are_disabled_by_default() {
        assert!(!PSI_EQUALS.default_active);
        assert!(!DOC_EXAMPLE.default_active);
        assert!(DOLLAR_ESCAPES.default_active);
        assert!(USE_UAST.default_active);
        let cfg = Config::new(std::path::PathBuf::from("."));
        let engine = Engine::new(cfg);
        for id in ["LintImplPsiEquals", "LintDocExample"] {
            let active = engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
            assert!(!active, "{id} must be disabled by default");
        }
    }
}
