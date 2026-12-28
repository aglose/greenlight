//! lint's options: what `lint { }` in an Android Gradle build (or `[lint]` in `greenlight.toml`)
//! says about which issues are reported, with which severity, and whether the run fails.
//!
//! The rules were measured against `./gradlew lintDebug` on small projects (AGP 9.6.0-alpha02, lint
//! 32.6.0-alpha02); `tests/fixtures/lint/gradle_options/` keeps their reports. For one issue:
//!
//! - `lint.xml` saying `ignore` turns it off, whatever else is set. Otherwise `disable` turns it
//!   off, unless the issue is also in one of the severity lists (`informational`, `warning`,
//!   `error`, `fatal`: then it is on, with that severity). `enable` and `disable` are two views of
//!   one set: whichever statement comes last wins. `ignore` is another name of `disable`.
//! - Its severity is the one `lint.xml` gives it, else the one a severity list gives it, else its
//!   own. Any of those three also turns an issue that is off by default on, as `enable` and
//!   `checkAllWarnings` do. `checkOnly` limits the issues to the ones it names (and the ones a
//!   severity list names).
//! - `ignoreWarnings` drops what is a warning by now, and informational findings; `warningsAsErrors`
//!   makes a warning an error, unless `lint.xml` stated that warning, and leaves an informational
//!   finding as it is.
//! - `ignoreTestSources` and `ignoreTestFixturesSources` drop every finding in those source sets,
//!   even the issues that look at tests whatever `checkTestSources` says.
//! - `abortOnError = false` makes the run pass whatever it found. Otherwise an error (or fatal)
//!   fails it, and warnings and informational findings never do.
//! - `baseline` drops the findings its entries name: same issue, file and message, no line
//!   numbers; an entry takes one finding, the first in the file.
//! - A `lint.xml` is looked for in the module's directory and every directory above it, the
//!   nearest first; `lintConfig` comes after the module's own `lint.xml`.
//! - A module with `checkDependencies = true` analyses the modules it depends on in its own run:
//!   its flags, its `lint.xml` and its baseline apply to their files too.
//!
//! Each module's options are read from its `build.gradle.kts` (the literal statements of its `lint`
//! block); a value computed elsewhere (a convention plugin, a variable) is out of reach and
//! reported as a warning. The `[lint]` keys of `greenlight.toml` apply to every module and are
//! layered under each module's own.

use crate::config::{Config, LintIssue};
use crate::engine::{Finding, Run, SourceFile};
use crate::kotlin::{KtFile, KtWorkspace, K, T};
use crate::rules::{psi, Origin, RuleMeta, Severity};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LintOptions {
    pub warnings_as_errors: Option<bool>,
    pub ignore_warnings: Option<bool>,
    pub check_all_warnings: Option<bool>,
    pub ignore_test_sources: Option<bool>,
    pub ignore_test_fixtures_sources: Option<bool>,
    pub check_test_sources: Option<bool>,
    pub check_dependencies: Option<bool>,
    pub abort_on_error: Option<bool>,
    /// Read, and without effect: it only decides whether `assembleRelease` runs lint.
    pub check_release_builds: Option<bool>,
    pub disable: Vec<String>,
    pub enable: Vec<String>,
    pub check_only: Vec<String>,
    pub informational: Vec<String>,
    pub warning: Vec<String>,
    pub error: Vec<String>,
    pub fatal: Vec<String>,
    /// `lintConfig` files, relative to the project root.
    pub lint_config: Vec<String>,
    /// lint's baseline file, relative to the project root.
    pub baseline: Option<String>,
}

fn add_unique(v: &mut Vec<String>, id: &str) {
    if !v.iter().any(|x| x == id) {
        v.push(id.to_string());
    }
}

impl LintOptions {
    pub fn is_empty(&self) -> bool {
        *self == LintOptions::default()
    }

    /// `o` applied on top of these options: its flags win, its lists are added, and what it
    /// enables or disables is enabled or disabled from here on.
    pub fn over(mut self, o: &LintOptions) -> LintOptions {
        macro_rules! flags {
            ($($f:ident),*) => { $( if o.$f.is_some() { self.$f = o.$f; } )* };
        }
        flags!(warnings_as_errors, ignore_warnings, check_all_warnings, ignore_test_sources, ignore_test_fixtures_sources, check_test_sources, check_dependencies, abort_on_error, check_release_builds);
        for id in &o.disable {
            self.enable.retain(|e| e != id);
            add_unique(&mut self.disable, id);
        }
        for id in &o.enable {
            self.disable.retain(|e| e != id);
            add_unique(&mut self.enable, id);
        }
        for (mine, theirs) in [
            (&mut self.check_only, &o.check_only),
            (&mut self.informational, &o.informational),
            (&mut self.warning, &o.warning),
            (&mut self.error, &o.error),
            (&mut self.fatal, &o.fatal),
            (&mut self.lint_config, &o.lint_config),
        ] {
            for id in theirs {
                add_unique(mine, id);
            }
        }
        if o.baseline.is_some() {
            self.baseline = o.baseline.clone();
        }
        self
    }

    fn list(&mut self, name: &str) -> Option<&mut Vec<String>> {
        Some(match name {
            "disable" => &mut self.disable,
            "enable" => &mut self.enable,
            "checkOnly" => &mut self.check_only,
            "informational" => &mut self.informational,
            "warning" => &mut self.warning,
            "error" => &mut self.error,
            "fatal" => &mut self.fatal,
            _ => return None,
        })
    }

    /// `disable += id`, `enable += id`: the other of the two forgets the id.
    pub fn add(&mut self, name: &str, ids: &[String]) {
        for id in ids {
            match name {
                "disable" => self.enable.retain(|e| e != id),
                "enable" => self.disable.retain(|e| e != id),
                _ => {}
            }
            if let Some(l) = self.list(name) {
                add_unique(l, id);
            }
        }
    }
}

/// One `lint.xml` of a module's chain.
#[derive(Clone, Debug)]
pub struct XmlConfig {
    /// The directory the file is in, relative to the root (`<ignore path>` is relative to it).
    pub dir: String,
    pub issues: Arc<Vec<LintIssue>>,
    /// The configuration given with `--lint-config` / `[lint] config`: its ignored paths are the
    /// rules' own scope already.
    pub global: bool,
}

/// What one module's build says.
#[derive(Clone, Debug, Default)]
pub struct LintScope {
    /// The module's directory, relative to the root (`""` for the root project).
    pub dir: String,
    pub opts: LintOptions,
    /// Its `lint.xml`s, nearest first.
    pub xml: Vec<XmlConfig>,
    /// The directories of the modules its build depends on (`project(":x")`).
    pub deps: Vec<String>,
}

/// What reading the build scripts found.
#[derive(Default)]
pub struct Found {
    /// Every directory with a build script, sorted.
    pub modules: Vec<String>,
    pub scopes: Vec<LintScope>,
    /// Ids that some module turns on that are not on by default, and whether some module checks
    /// everything or only some issues, or looks at test sources.
    pub forced_on: HashSet<String>,
    pub check_all: bool,
    pub tests: bool,
    /// Whether any module has options or a `lint.xml` of its own.
    pub active: bool,
}

// ---- Reading a build script ---------------------------------------------------------------

struct Script {
    opts: LintOptions,
    /// Gradle project paths (`:a:b`) of `project(":a:b")` and `projects.a.b`.
    deps: Vec<String>,
    warnings: Vec<String>,
}

fn normalize(name: &[u8]) -> Option<String> {
    let s = std::str::from_utf8(name).ok()?;
    // The old DSL's `isWarningsAsErrors = true`.
    let s = match s.strip_prefix("is") {
        Some(r) if r.chars().next().is_some_and(|c| c.is_ascii_uppercase()) => {
            let mut c = r.chars();
            let first = c.next()?.to_ascii_lowercase();
            format!("{first}{}", c.as_str())
        }
        // One set under two names.
        _ if s == "ignore" => "disable".to_string(),
        _ => s.to_string(),
    };
    Some(s)
}

fn join(dir: &str, path: &str) -> String {
    let mut parts: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn strings_of(f: &KtFile, e: u32) -> Option<Vec<String>> {
    let e = psi::deparenthesize(f, e);
    if let Some(s) = psi::plain_string(f, e) {
        return Some(vec![String::from_utf8_lossy(s).into_owned()]);
    }
    if f.tree.k(e) != K::Call {
        return None;
    }
    match psi::callee_name(f, e)? {
        b"setOf" | b"listOf" | b"mutableSetOf" | b"mutableListOf" | b"arrayOf" | b"hashSetOf" | b"linkedSetOf" | b"emptySet" | b"emptyList" => {}
        _ => return None,
    }
    let mut out = Vec::new();
    for a in psi::value_args(f, e) {
        let x = psi::arg_expression(f, a)?;
        out.push(String::from_utf8_lossy(psi::plain_string(f, x)?).into_owned());
    }
    Some(out)
}

/// `file("x")`, `project.file("x")` (the module's) or `rootProject.file("x")` (the root's), as a
/// path relative to the root.
fn file_of(f: &KtFile, e: u32, dir: &str) -> Option<String> {
    let e = psi::deparenthesize(f, e);
    let (call, root) = match f.tree.k(e) {
        K::Call => (e, false),
        K::DotQualified => {
            let (recv, sel) = psi::qualified_parts(f, e)?;
            let r = f.text(recv);
            if f.tree.k(sel) != K::Call || !matches!(r, b"project" | b"rootProject" | b"this") {
                return None;
            }
            (sel, r == b"rootProject")
        }
        _ => return None,
    };
    if !matches!(psi::callee_name(f, call)?, b"file" | b"File") {
        return None;
    }
    let mut args = psi::value_args(f, call);
    let (a, none) = (args.next()?, args.next());
    if none.is_some() {
        return None;
    }
    let p = std::str::from_utf8(psi::plain_string(f, psi::arg_expression(f, a)?)?).ok()?;
    if p.starts_with('/') {
        return None;
    }
    Some(join(if root { "" } else { dir }, p))
}

/// An issue list of lint's options set through `lint` outside a `lint { }` block, as a helper
/// function of a convention plugin does (`lint.disable += "ParcelCreator"`,
/// `android.lint.disable.add("X")`, `lintOptions.disable("X")`): the list's name, its ids, and
/// whether they replace it (`=`). `consts` are the file's string-list constants.
fn dotted_lint_list(f: &KtFile, n: u32, consts: &HashMap<String, Vec<String>>) -> Option<(String, Vec<String>, bool)> {
    let tree = f.tree;
    let is_lint = |r: u32| matches!(f.text(r).rsplit(|&b| b == b'.').next(), Some(b"lint" | b"lintOptions"));
    let list_name = |name: &[u8]| -> Option<String> {
        let name = normalize(name)?;
        matches!(name.as_str(), "disable" | "enable" | "checkOnly" | "informational" | "warning" | "error" | "fatal").then_some(name)
    };
    // `lint.disable` itself: (the list's name).
    let lint_list = |e: u32| -> Option<String> {
        if tree.k(e) != K::DotQualified {
            return None;
        }
        let (recv, sel) = psi::qualified_parts(f, e)?;
        if tree.k(sel) != K::NameRef || !is_lint(recv) {
            return None;
        }
        list_name(f.text(sel))
    };
    let ids = |e: u32| -> Option<Vec<String>> {
        strings_of(f, e).or_else(|| {
            let r = psi::deparenthesize(f, e);
            let key = match tree.k(r) {
                K::NameRef => std::str::from_utf8(f.text(r)).ok(),
                K::DotQualified => psi::qualified_parts(f, r).and_then(|(_, sel)| std::str::from_utf8(f.text(sel)).ok()),
                _ => None,
            }?;
            consts.get(key).cloned()
        })
    };
    match tree.k(n) {
        K::Binary if matches!(f.op_kind(n), T::Eq | T::PlusEq) => {
            let (l, r) = (tree.first_child(n)?, tree.last_child(n)?);
            Some((lint_list(l)?, ids(r)?, f.op_kind(n) == T::Eq))
        }
        K::DotQualified => {
            let (recv, sel) = psi::qualified_parts(f, n)?;
            if tree.k(sel) != K::Call {
                return None;
            }
            if let Some(name) = lint_list(recv) {
                // `lint.disable.add("X")`, `lint.disable.addAll(LIST)`.
                if !matches!(psi::callee_name(f, sel), Some(b"add" | b"addAll")) {
                    return None;
                }
                let e = psi::value_args(f, sel).next().and_then(|a| psi::arg_expression(f, a))?;
                return Some((name, ids(e)?, false));
            }
            // The old DSL's `lintOptions.disable("A", "B")`.
            if !is_lint(recv) {
                return None;
            }
            let name = list_name(psi::callee_name(f, sel)?)?;
            let mut all = Vec::new();
            for a in psi::value_args(f, sel) {
                all.extend(ids(psi::arg_expression(f, a)?)?);
            }
            Some((name, all, false))
        }
        _ => None,
    }
}

fn read_script(src: &[u8], dir: &str, file: &str) -> Script {
    let mut ws = KtWorkspace::default();
    ws.parse_script(src);
    let f = KtFile::with_root(file, src, &ws.lexed, &ws.tree, "", true);
    let tree = f.tree;
    let mut s = Script { opts: LintOptions::default(), deps: Vec::new(), warnings: Vec::new() };
    let in_call = |n: u32, name: &[u8]| {
        let mut p = tree.parent_of(n);
        while let Some(a) = p {
            if tree.k(a) == K::Call && psi::callee_name(&f, a) == Some(name) && tree.child(a, K::LambdaArgument).is_some() {
                return true;
            }
            p = tree.parent_of(a);
        }
        false
    };
    for n in 0..tree.len() {
        match tree.k(n) {
            K::Call if matches!(psi::callee_name(&f, n), Some(b"lint" | b"lintOptions")) => {
                let Some(block) = tree
                    .child(n, K::LambdaArgument)
                    .and_then(|l| tree.child(l, K::Lambda))
                    .and_then(|l| tree.child(l, K::FunctionLiteral))
                    .and_then(|l| tree.child(l, K::Block))
                else {
                    continue;
                };
                for st in tree.children(block) {
                    statement(&f, st, dir, &mut s);
                }
            }
            K::Binary | K::DotQualified if !in_call(n, b"lint") && !in_call(n, b"lintOptions") && !in_call(n, b"dependencies") => {
                if let Some((name, ids, assign)) = dotted_lint_list(&f, n, &HashMap::new()) {
                    if assign {
                        if let Some(l) = s.opts.list(&name) {
                            l.clear();
                        }
                    }
                    s.opts.add(&name, &ids);
                }
            }
            K::Call if psi::callee_name(&f, n) == Some(b"project") && in_call(n, b"dependencies") => {
                if let Some(p) = psi::value_args(&f, n).next().and_then(|a| psi::arg_expression(&f, a)).and_then(|e| psi::plain_string(&f, e)) {
                    s.deps.push(String::from_utf8_lossy(p).into_owned());
                }
            }
            K::DotQualified if tree.parent_of(n).map(|p| tree.k(p)) != Some(K::DotQualified) && in_call(n, b"dependencies") => {
                let text = f.text(n);
                if let Some(rest) = text.strip_prefix(b"projects.") {
                    if rest.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_') {
                        let mut path = String::new();
                        for seg in rest.split(|&b| b == b'.') {
                            path.push(':');
                            for &b in seg {
                                if b.is_ascii_uppercase() {
                                    path.push('-');
                                    path.push(b.to_ascii_lowercase() as char);
                                } else {
                                    path.push(b as char);
                                }
                            }
                        }
                        s.deps.push(path);
                    }
                }
            }
            _ => {}
        }
    }
    s
}

/// Extract unconditional literal `lint { ... }` / `lintOptions { ... }` / `lint.apply { ... }`
/// options from a convention plugin source (`.kt` or `.gradle.kts`) for `greenlight init`.
/// Conditional blocks (`if` / `when`) and module-relative paths (`baseline`, `lintConfig`) are
/// skipped so only build-wide literal settings are returned.
pub(crate) fn read_convention_lint_options(
    src: &[u8],
    file: &str,
    extra_consts: &HashMap<String, Vec<String>>,
) -> LintOptions {
    let mut ws = KtWorkspace::default();
    if file.ends_with(".kts") {
        ws.parse_script(src);
    } else {
        ws.parse(src);
    }
    let f = KtFile::with_root(file, src, &ws.lexed, &ws.tree, "", file.ends_with(".kts"));
    let tree = f.tree;
    // Collect simple `val FOO = setOf("A", "B")` / `listOf(...)` string-list constants in the file.
    let mut const_lists: HashMap<String, Vec<String>> = extra_consts.clone();
    for n in 0..tree.len() {
        if tree.k(n) != K::Property {
            continue;
        }
        let Some(name) = f.name(n).and_then(|b| std::str::from_utf8(b).ok()) else { continue };
        let Some(name_node) = f.name_node(n) else { continue };
        let init = tree
            .children(n)
            .skip_while(|&c| c != name_node)
            .skip(1)
            .find(|&c| !matches!(tree.k(c), K::TypeReference | K::TypeConstraintList | K::PropertyDelegate | K::PropertyAccessor));
        if let Some(v) = init.and_then(|e| strings_of(&f, e)) {
            const_lists.insert(name.to_string(), v);
        }
    }
    let is_conditional = |mut n: u32| -> bool {
        while let Some(p) = tree.parent_of(n) {
            if matches!(tree.k(p), K::If | K::When) {
                return true;
            }
            n = p;
        }
        false
    };
    let mut s = Script { opts: LintOptions::default(), deps: Vec::new(), warnings: Vec::new() };
    for n in 0..tree.len() {
        if tree.k(n) != K::Call || is_conditional(n) {
            continue;
        }
        let is_lint_call = matches!(psi::callee_name(&f, n), Some(b"lint" | b"lintOptions"))
            || (matches!(psi::callee_name(&f, n), Some(b"apply" | b"run" | b"also" | b"let"))
                && tree.parent_of(n).is_some_and(|p| {
                    matches!(tree.k(p), K::DotQualified | K::SafeQualified)
                        && psi::qualified_parts(&f, p)
                            .is_some_and(|(r, sel)| sel == n && matches!(f.text(r).rsplit(|&b| b == b'.').next(), Some(b"lint" | b"lintOptions")))
                }));
        if !is_lint_call {
            continue;
        }
        let Some(block) = tree
            .child(n, K::LambdaArgument)
            .and_then(|l| tree.child(l, K::Lambda))
            .and_then(|l| tree.child(l, K::FunctionLiteral))
            .and_then(|l| tree.child(l, K::Block))
        else {
            continue;
        };
        for st in tree.children(block) {
            let before = s.opts.clone();
            statement(&f, st, "", &mut s);
            if s.opts == before {
                // Handle `disable += CONST_LIST` / `disable.addAll(CONST_LIST)` where `CONST_LIST`
                // is a literal string collection in the same convention plugin file.
                let (name, rhs, assign) = match tree.k(st) {
                    K::Binary if matches!(f.op_kind(st), T::Eq | T::PlusEq) => {
                        let (Some(l), Some(r)) = (tree.first_child(st), tree.last_child(st)) else { continue };
                        if tree.k(l) != K::NameRef {
                            continue;
                        }
                        let Some(name) = normalize(f.text(l)) else { continue };
                        (name, r, f.op_kind(st) == T::Eq)
                    }
                    K::DotQualified => {
                        let Some((recv, sel)) = psi::qualified_parts(&f, st) else { continue };
                        if tree.k(recv) != K::NameRef || tree.k(sel) != K::Call || !matches!(psi::callee_name(&f, sel), Some(b"add" | b"addAll")) {
                            continue;
                        }
                        let Some(name) = normalize(f.text(recv)) else { continue };
                        let Some(e) = psi::value_args(&f, sel).next().and_then(|a| psi::arg_expression(&f, a)) else { continue };
                        (name, e, false)
                    }
                    _ => continue,
                };
                if !matches!(name.as_str(), "disable" | "enable" | "checkOnly" | "informational" | "warning" | "error" | "fatal") {
                    continue;
                }
                let r = psi::deparenthesize(&f, rhs);
                let key = match tree.k(r) {
                    K::NameRef => std::str::from_utf8(f.text(r)).ok(),
                    K::DotQualified => psi::qualified_parts(&f, r).and_then(|(_, sel)| std::str::from_utf8(f.text(sel)).ok()),
                    _ => None,
                };
                if let Some(ids) = key.and_then(|k| const_lists.get(k)) {
                    if assign {
                        if let Some(l) = s.opts.list(&name) {
                            l.clear();
                        }
                    }
                    s.opts.add(&name, ids);
                }
            }
        }
    }
    // Outside a `lint { }` block: a helper's `lint.disable += "ParcelCreator"`.
    for n in 0..tree.len() {
        if !matches!(tree.k(n), K::Binary | K::DotQualified) || is_conditional(n) {
            continue;
        }
        if let Some((name, ids, assign)) = dotted_lint_list(&f, n, &const_lists) {
            if assign {
                if let Some(l) = s.opts.list(&name) {
                    l.clear();
                }
            }
            s.opts.add(&name, &ids);
        }
    }
    s.opts.baseline = None;
    s.opts.lint_config.clear();
    s.opts
}

fn statement(f: &KtFile, st: u32, dir: &str, s: &mut Script) {
    let tree = f.tree;
    let unread = |s: &mut Script, name: &str| {
        s.warnings.push(format!("lint option `{name}` is not set from a literal: greenlight does not read it (set it in `[lint]` of greenlight.toml)"));
    };
    match tree.k(st) {
        K::Binary => {
            let (Some(l), Some(r)) = (tree.first_child(st), tree.last_child(st)) else { return };
            if tree.k(l) != K::NameRef {
                return;
            }
            let Some(name) = normalize(f.text(l)) else { return };
            let op = f.op_kind(st);
            if !matches!(op, T::Eq | T::PlusEq) {
                return;
            }
            set(f, &name, r, op == T::Eq, dir, s, &unread);
        }
        K::DotQualified => {
            // `disable.add("x")`, `error.addAll(setOf("x"))`.
            let Some((recv, sel)) = psi::qualified_parts(f, st) else { return };
            if tree.k(recv) != K::NameRef || tree.k(sel) != K::Call {
                return;
            }
            let Some(name) = normalize(f.text(recv)) else { return };
            if !matches!(psi::callee_name(f, sel), Some(b"add" | b"addAll")) {
                return;
            }
            if let Some(e) = psi::value_args(f, sel).next().and_then(|a| psi::arg_expression(f, a)) {
                set(f, &name, e, false, dir, s, &unread);
            }
        }
        K::Call => {
            // The old DSL's `disable("A", "B")`.
            let Some(name) = psi::callee_name(f, st).and_then(normalize) else { return };
            if !matches!(name.as_str(), "disable" | "enable" | "checkOnly" | "informational" | "warning" | "error" | "fatal") {
                return;
            }
            let mut ids = Vec::new();
            for a in psi::value_args(f, st) {
                match psi::arg_expression(f, a).and_then(|e| strings_of(f, e)) {
                    Some(v) => ids.extend(v),
                    None => return unread(s, &name),
                }
            }
            s.opts.add(&name, &ids);
        }
        _ => {}
    }
}

fn set(f: &KtFile, name: &str, value: u32, assign: bool, dir: &str, s: &mut Script, unread: &dyn Fn(&mut Script, &str)) {
    let boolean = |s: &mut Script, slot: fn(&mut LintOptions) -> &mut Option<bool>| {
        let v = psi::deparenthesize(f, value);
        if f.tree.k(v) == K::BoolConst {
            *slot(&mut s.opts) = Some(f.text(v) == b"true");
        } else {
            unread(s, name);
        }
    };
    match name {
        "warningsAsErrors" => boolean(s, |o| &mut o.warnings_as_errors),
        "ignoreWarnings" => boolean(s, |o| &mut o.ignore_warnings),
        "checkAllWarnings" => boolean(s, |o| &mut o.check_all_warnings),
        "ignoreTestSources" => boolean(s, |o| &mut o.ignore_test_sources),
        "ignoreTestFixturesSources" => boolean(s, |o| &mut o.ignore_test_fixtures_sources),
        "checkTestSources" => boolean(s, |o| &mut o.check_test_sources),
        "checkDependencies" => boolean(s, |o| &mut o.check_dependencies),
        "abortOnError" => boolean(s, |o| &mut o.abort_on_error),
        "checkReleaseBuilds" => boolean(s, |o| &mut o.check_release_builds),
        "disable" | "enable" | "checkOnly" | "informational" | "warning" | "error" | "fatal" => match strings_of(f, value) {
            Some(ids) => {
                if assign {
                    if let Some(l) = s.opts.list(name) {
                        l.clear();
                    }
                }
                s.opts.add(name, &ids);
            }
            None => unread(s, name),
        },
        "lintConfig" => match file_of(f, value, dir) {
            Some(p) => s.opts.lint_config.push(p),
            None => unread(s, name),
        },
        "baseline" => match file_of(f, value, dir) {
            Some(p) => s.opts.baseline = Some(p),
            None => unread(s, name),
        },
        _ => {}
    }
}

// ---- Finding what the build says -----------------------------------------------------------

/// The build's own layout, walked: the module directories (those with a build script), sorted,
/// with what each one's script says; and every directory listed, with whether it has an entry
/// named `lint.xml`. Not the source trees. Each directory is listed, and each script read, as
/// soon as it is met, on several threads once there is enough to share: a large build has
/// hundreds of directories, and listing one is a system call or two.
fn walk_modules(root: &Path) -> (Vec<(String, ModuleScript)>, HashMap<String, bool>) {
    // One directory: its subdirectories worth walking, and whether it has a build script and a
    // `lint.xml`.
    let list = |rel: &String, subs: &mut Vec<String>| -> (bool, bool) {
        let mut script = false;
        let mut xml = false;
        let Ok(rd) = std::fs::read_dir(root.join(rel)) else { return (false, false) };
        for e in rd.flatten() {
            let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                // A source tree holds no build script, and it is most of the directories: not
                // walking into `src` keeps this scan to the build's own layout.
                if !(name.starts_with('.') || name == "src" || crate::skipped::NAMES.contains(&name.as_str())) {
                    subs.push(if rel.is_empty() { name } else { format!("{rel}/{name}") });
                }
            } else if name == "build.gradle.kts" || name == "build.gradle" {
                script = true;
            } else if name == "lint.xml" {
                xml = true;
            }
        }
        (script, xml)
    };
    let mut out: Vec<(String, ModuleScript)> = Vec::new();
    let mut dirs: Vec<(String, bool)> = Vec::new();
    // The first levels on this thread, until there is enough to share.
    let mut todo = vec![String::new()];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    while !todo.is_empty() && (threads == 1 || todo.len() < 16) {
        let mut next = Vec::new();
        for dir in todo {
            let (script, xml) = list(&dir, &mut next);
            dirs.push((dir.clone(), xml));
            if script {
                let script = read_script_of(root, &dir);
                out.push((dir, script));
            }
        }
        todo = next;
    }
    if !todo.is_empty() {
        // The rest from one queue: a thread lists a directory, reads its script, and queues
        // its subdirectories for whichever thread is free.
        struct Queue {
            todo: Vec<String>,
            busy: usize,
        }
        let queue = Mutex::new(Queue { todo, busy: 0 });
        let ready = Condvar::new();
        let found = Mutex::new((Vec::new(), Vec::new()));
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    let (mut mine, mut listed) = (Vec::new(), Vec::new());
                    let mut subs = Vec::new();
                    loop {
                        let dir = {
                            let mut g = queue.lock().unwrap();
                            loop {
                                if let Some(d) = g.todo.pop() {
                                    g.busy += 1;
                                    break Some(d);
                                }
                                if g.busy == 0 {
                                    break None;
                                }
                                g = ready.wait(g).unwrap();
                            }
                        };
                        let Some(dir) = dir else { break };
                        let (script, xml) = list(&dir, &mut subs);
                        listed.push((dir.clone(), xml));
                        if script {
                            let script = read_script_of(root, &dir);
                            mine.push((dir, script));
                        }
                        let mut g = queue.lock().unwrap();
                        g.todo.append(&mut subs);
                        g.busy -= 1;
                        drop(g);
                        ready.notify_all();
                    }
                    let mut g = found.lock().unwrap();
                    g.0.append(&mut mine);
                    g.1.append(&mut listed);
                });
            }
        });
        let (mut more, mut listed) = found.into_inner().unwrap();
        out.append(&mut more);
        dirs.append(&mut listed);
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.dedup_by(|a, b| a.0 == b.0);
    (out, dirs.into_iter().collect())
}

fn parent_dir(d: &str) -> Option<&str> {
    if d.is_empty() {
        None
    } else {
        Some(d.rsplit_once('/').map_or("", |(p, _)| p))
    }
}

/// Read the build scripts of the project at the root: each module's `lint { }` options, its
/// `lint.xml`s and the modules it depends on. Does nothing for a project that is not a Gradle build.
pub fn scan(cfg: &mut Config) {
    // Read under `--only` too: the rules it names still take the severities the build gives them.
    if !cfg.lint_gradle || !cfg.lint_enabled {
        return;
    }
    let root = cfg.root.clone();
    let model = cfg.model.clone();
    let has_model_lint = model.as_deref().is_some_and(|m| m.modules.iter().any(|md| !md.dir.starts_with('/') && !md.dir.starts_with("..") && (!md.lint.is_empty() || !md.source_dirs.is_empty())));
    let is_gradle_root = ["build.gradle.kts", "build.gradle", "settings.gradle.kts", "settings.gradle"].iter().any(|n| root.join(n).is_file());
    if !is_gradle_root && !has_model_lint {
        return;
    }
    let (walked, listed) = if is_gradle_root { walk_modules(&root) } else { (Vec::new(), HashMap::new()) };
    let mut modules: Vec<String> = walked.iter().map(|(d, _)| d.clone()).collect();
    if let Some(m) = model.as_deref() {
        for md in &m.modules {
            let dir = if md.dir == "." { String::new() } else { md.dir.clone() };
            if !dir.starts_with('/') && !dir.starts_with("..") && !modules.contains(&dir) {
                modules.push(dir);
            }
        }
        modules.sort();
    }
    let mut found = Found { modules: modules.clone(), ..Found::default() };
    let mut xml_cache: HashMap<String, Option<Arc<Vec<LintIssue>>>> = HashMap::new();
    let mut warnings = Vec::new();
    let mut read_xml = |cfg_root: &Path, rel: &str, warnings: &mut Vec<String>| -> Option<Arc<Vec<LintIssue>>> {
        xml_cache
            .entry(rel.to_string())
            .or_insert_with(|| {
                // A `lint.xml` of a directory the walk listed is there only if the listing had it.
                if let Some(dir) = rel.strip_suffix("lint.xml").and_then(|d| if d.is_empty() { Some("") } else { d.strip_suffix('/') }) {
                    if listed.get(dir) == Some(&false) {
                        return None;
                    }
                }
                let p = if Path::new(rel).is_absolute() { std::path::PathBuf::from(rel) } else { cfg_root.join(rel) };
                if !p.is_file() {
                    return None;
                }
                match crate::config::parse_lint_xml(&p) {
                    Ok((issues, w)) => {
                        warnings.extend(w);
                        Some(Arc::new(issues))
                    }
                    Err(e) => {
                        warnings.push(e);
                        None
                    }
                }
            })
            .clone()
    };
    let mut groovy_dirs: Vec<String> = Vec::new();
    let mut parsed: HashSet<String> = HashSet::new();
    // The dependencies of a parsed script that sets nothing of lint's.
    let mut parsed_deps: HashMap<String, Vec<String>> = HashMap::new();
    // Each module's script read and, where it may set lint's options, parsed: on several threads,
    // since a large build has hundreds. The results are taken in module order below.
    for (dir, read) in walked {
        let dir = &dir;
        let script = match read {
            ModuleScript::None => continue,
            ModuleScript::Groovy(has_lint) => {
                if has_lint {
                    groovy_dirs.push(dir.clone());
                }
                continue;
            }
            ModuleScript::Kts(script, lintish) => {
                if lintish {
                    parsed.insert(dir.clone());
                }
                script
            }
        };
        let file = if dir.is_empty() { "build.gradle.kts".to_string() } else { format!("{dir}/build.gradle.kts") };
        warnings.extend(script.warnings.iter().map(|w| format!("{file}: {w}")));
        // The module's lint.xml, then its `lintConfig`, then those of the directories above.
        let mut xml: Vec<XmlConfig> = Vec::new();
        let own = if dir.is_empty() { "lint.xml".to_string() } else { format!("{dir}/lint.xml") };
        if let Some(i) = read_xml(&root, &own, &mut warnings) {
            xml.push(XmlConfig { dir: dir.clone(), issues: i, global: false });
        }
        for c in &script.opts.lint_config {
            if let Some(i) = read_xml(&root, c, &mut warnings) {
                xml.push(XmlConfig { dir: parent_dir(c).unwrap_or("").to_string(), issues: i, global: false });
            }
        }
        let mut up = parent_dir(dir);
        while let Some(d) = up {
            let p = if d.is_empty() { "lint.xml".to_string() } else { format!("{d}/lint.xml") };
            if let Some(i) = read_xml(&root, &p, &mut warnings) {
                xml.push(XmlConfig { dir: d.to_string(), issues: i, global: false });
            }
            up = parent_dir(d);
        }
        let deps: Vec<String> = script.deps.iter().filter_map(|p| module_of_path(&modules, p)).collect();
        let scope = LintScope { dir: dir.clone(), opts: script.opts, xml, deps };
        if !scope.opts.is_empty() || !scope.xml.is_empty() || !scope.deps.is_empty() && scope.opts.check_dependencies == Some(true) {
            found.scopes.push(scope);
        } else if !scope.deps.is_empty() {
            // Its dependencies still count, for a module that checks its own (below).
            parsed_deps.insert(dir.clone(), scope.deps);
        }
    }
    // `[[lint.modules]]`: what greenlight.toml says of a module stands for what a convention plugin
    // sets, so the module's own script (read above) and the model (below) are layered over it.
    for dir in &modules {
        let Some(lm) = cfg.lint_module(dir) else { continue };
        let mut opts = lm.opts.clone();
        let mut lint_xmls: Vec<XmlConfig> = Vec::new();
        for c in &opts.lint_config {
            if let Some(i) = read_xml(&root, c, &mut warnings) {
                lint_xmls.push(XmlConfig { dir: parent_dir(c).unwrap_or("").to_string(), issues: i, global: false });
            }
        }
        opts.lint_config.clear();
        if opts.is_empty() && lint_xmls.is_empty() {
            continue;
        }
        match found.scopes.iter_mut().find(|s| &s.dir == dir) {
            Some(s) => {
                s.opts = opts.over(&s.opts);
                s.xml.extend(lint_xmls);
            }
            // No scope: neither the module's script nor a lint.xml at or above it said anything.
            None => found.scopes.push(LintScope { dir: dir.clone(), opts, xml: lint_xmls, deps: Vec::new() }),
        }
    }
    // Layer resolved `android.lint {}` options and `project_deps` from `.greenlight/model`, covering
    // convention plugins and Groovy build scripts without warning.
    let mut from_model: HashSet<String> = HashSet::new();
    if let Some(model) = model.as_deref() {
        for md in &model.modules {
            let dir = if md.dir == "." { String::new() } else { md.dir.clone() };
            if dir.starts_with('/') || dir.starts_with("..") {
                continue;
            }
            let model_deps: Vec<String> = md
                .project_deps
                .iter()
                .filter_map(|p| model.modules.iter().find(|d| &d.path == p))
                .map(|d| if d.dir == "." { String::new() } else { d.dir.clone() })
                .filter(|d| !d.starts_with('/') && !d.starts_with(".."))
                .collect();
            if !md.lint.is_empty() {
                from_model.insert(dir.clone());
            }
            if md.lint.is_empty() && model_deps.is_empty() {
                continue;
            }
            let mut lint_xmls: Vec<XmlConfig> = Vec::new();
            for c in &md.lint.lint_config {
                if let Some(i) = read_xml(&root, c, &mut warnings) {
                    lint_xmls.push(XmlConfig { dir: parent_dir(c).unwrap_or("").to_string(), issues: i, global: false });
                }
            }
            if let Some(s) = found.scopes.iter_mut().find(|s| s.dir == dir) {
                s.opts = s.opts.clone().over(&md.lint);
                for xc in lint_xmls {
                    if !s.xml.iter().any(|x| x.dir == xc.dir && Arc::ptr_eq(&x.issues, &xc.issues)) {
                        s.xml.push(xc);
                    }
                }
                for dep in model_deps {
                    if !s.deps.contains(&dep) {
                        s.deps.push(dep);
                    }
                }
            } else if !md.lint.is_empty() || md.lint.check_dependencies == Some(true) {
                let mut xml: Vec<XmlConfig> = Vec::new();
                let own = if dir.is_empty() { "lint.xml".to_string() } else { format!("{dir}/lint.xml") };
                if let Some(i) = read_xml(&root, &own, &mut warnings) {
                    xml.push(XmlConfig { dir: dir.clone(), issues: i, global: false });
                }
                xml.extend(lint_xmls);
                let mut up = parent_dir(&dir);
                while let Some(d) = up {
                    let p = if d.is_empty() { "lint.xml".to_string() } else { format!("{d}/lint.xml") };
                    if let Some(i) = read_xml(&root, &p, &mut warnings) {
                        xml.push(XmlConfig { dir: d.to_string(), issues: i, global: false });
                    }
                    up = parent_dir(d);
                }
                found.scopes.push(LintScope { dir, opts: md.lint.clone(), xml, deps: model_deps });
            }
        }
    }
    if groovy_dirs.iter().any(|d| !from_model.contains(d)) {
        warnings.push("a build.gradle (Groovy) script has a lint block: only build.gradle.kts is read for lint's options".into());
    }
    // A module that checks dependencies reaches modules whose own scripts were not read for
    // dependencies (no `lint` in them): read those too, for the project(...) lines.
    if !cfg.lint_app_modules.is_empty() || found.scopes.iter().any(|s| s.opts.check_dependencies == Some(true)) {
        for dir in &modules {
            let deps: Vec<String> = if parsed.contains(dir) {
                match parsed_deps.remove(dir) {
                    Some(d) => d,
                    None => continue,
                }
            } else {
                let Ok(src) = std::fs::read(root.join(dir).join("build.gradle.kts")) else { continue };
                let file = if dir.is_empty() { "build.gradle.kts".to_string() } else { format!("{dir}/build.gradle.kts") };
                let script = read_script(&src, dir, &file);
                script.deps.iter().filter_map(|p| module_of_path(&modules, p)).collect()
            };
            if deps.is_empty() {
                continue;
            }
            match found.scopes.iter_mut().find(|s| &s.dir == dir) {
                Some(s) => {
                    for dep in deps {
                        if !s.deps.contains(&dep) {
                            s.deps.push(dep);
                        }
                    }
                }
                None => found.scopes.push(LintScope { dir: dir.clone(), opts: LintOptions::default(), xml: Vec::new(), deps }),
            }
        }
    }
    found.active = found.scopes.iter().any(|s| !s.opts.is_empty() || !s.xml.is_empty());
    for s in &found.scopes {
        let o = &s.opts;
        for id in o.enable.iter().chain(&o.informational).chain(&o.warning).chain(&o.error).chain(&o.fatal).chain(&o.check_only) {
            found.forced_on.insert(id.clone());
        }
        for x in &s.xml {
            for i in x.issues.iter() {
                if matches!(i.severity, Some(Some(_))) {
                    found.forced_on.insert(i.id.clone());
                }
            }
        }
        found.check_all |= o.check_all_warnings == Some(true);
        found.tests |= o.check_test_sources == Some(true);
    }
    cfg.warnings.extend(warnings);
    cfg.lint_found = found;
}

/// What a module's build script says, as far as the scan reads it.
enum ModuleScript {
    /// No build script that could be read.
    None,
    /// A Groovy script; whether it has a lint block, which is not read.
    Groovy(bool),
    /// A Kotlin script, parsed if it mentions lint at all (the flag).
    Kts(Script, bool),
}

/// What the build script of the module directory `dir` says.
fn read_script_of(root: &Path, dir: &str) -> ModuleScript {
    let Ok(src) = std::fs::read(root.join(dir).join("build.gradle.kts")) else {
        return match std::fs::read_to_string(root.join(dir).join("build.gradle")) {
            Ok(g) => ModuleScript::Groovy(g.contains("lintOptions") || g.contains("lint {")),
            Err(_) => ModuleScript::None,
        };
    };
    let lintish = src.windows(4).any(|w| w.eq_ignore_ascii_case(b"lint"));
    let file = if dir.is_empty() { "build.gradle.kts".to_string() } else { format!("{dir}/build.gradle.kts") };
    let script = if lintish { read_script(&src, dir, &file) } else { Script { opts: LintOptions::default(), deps: Vec::new(), warnings: Vec::new() } };
    ModuleScript::Kts(script, lintish)
}

/// The module directory a Gradle project path (`:core:ui`) is: `core/ui`, or the one module
/// directory named like its last part.
fn module_of_path(modules: &[String], path: &str) -> Option<String> {
    let dir = path.trim_start_matches(':').replace(':', "/");
    if modules.binary_search(&dir).is_ok() {
        return Some(dir);
    }
    let last = dir.rsplit('/').next()?;
    let mut hits = modules.iter().filter(|m| m.rsplit('/').next() == Some(last));
    let first = hits.next()?;
    hits.next().is_none().then(|| first.clone())
}

/// Whether any of lint's options is in play, from the configuration or a build script. When not,
/// nothing here touches a run. Under `--only` they are in play too: the rules it names run even
/// where the options turn them off (`Effective::resolve` with `forced`), but keep the severities
/// the options give them (`warningsAsErrors`, `error`, `lint.xml`, ...) and `abortOnError`.
pub fn in_play(cfg: &Config) -> bool {
    cfg.lint_enabled && (!cfg.lint_opts.is_empty() || cfg.lint_found.active || cfg.lint_issues.iter().any(|i| !i.ignore_regexps.is_empty()))
}

/// Whether a lint issue that is not on by default may be on somewhere (so its check must run).
pub fn may_be_enabled(cfg: &Config, id: &str) -> bool {
    cfg.lint_found.check_all || cfg.lint_opts.check_all_warnings == Some(true) || explicitly_enabled(cfg, id)
}

/// Names are significant for optional source analysis. A blanket checkAllWarnings
/// should not start a Java pass in a project which did not request one.
pub(crate) fn explicitly_enabled(cfg: &Config, id: &str) -> bool {
    let g = &cfg.lint_opts;
    cfg.lint_found.forced_on.contains(id)
        || [&g.enable, &g.check_only, &g.informational, &g.warning, &g.error, &g.fatal].iter().any(|l| l.iter().any(|x| x == id))
}

/// Whether some module looks at test sources for every issue (`checkTestSources`).
pub fn tests_anywhere(cfg: &Config) -> bool {
    cfg.lint_found.tests || cfg.lint_opts.check_test_sources == Some(true)
}

// ---- Resolving options for a file ----------------------------------------------------------

pub struct Effective {
    pub opts: LintOptions,
    xml: Vec<XmlConfig>,
    /// Baseline files, root-relative, the covering module's first.
    baselines: Vec<String>,
    /// The module that checks this one as a dependency (`checkDependencies = true`) and its
    /// baseline, if it has one: that baseline names this module's files relative to this module.
    cover: Option<(String, String)>,
    dir: String,
}

pub struct Resolved {
    pub on: bool,
    pub severity: Severity,
}

impl Effective {
    /// What `lint.xml` says about an issue: `Some(None)` is `ignore`.
    fn xml_severity(&self, id: &str) -> Option<Option<Severity>> {
        for x in &self.xml {
            let mut said = None;
            for i in x.issues.iter().filter(|i| i.id == id || i.id == "all") {
                if let Some(s) = i.severity {
                    said = Some(s);
                }
            }
            if said.is_some() {
                return said;
            }
        }
        None
    }

    /// The value of option `name` of issue `id` (`Configuration.getOption`): the nearest
    /// `lint.xml` of the chain that sets it wins, and within one file an option of the issue's own
    /// `<issue id>` is looked for before one of `<issue id="all">`. The value is as written
    /// (entities replaced, not trimmed). `None` when no file sets it: the check then uses its
    /// default.
    pub fn option(&self, id: &str, name: &str) -> Option<&str> {
        for x in &self.xml {
            for want in [id, "all"] {
                if let Some(v) = x.issues.iter().rev().filter(|i| i.id == want).find_map(|i| i.option(name)) {
                    return Some(v);
                }
            }
        }
        None
    }

    /// `option` read as a boolean (`true` / `false`, as lint's `BooleanOption` does); `None` when
    /// unset or not a boolean.
    pub fn option_bool(&self, id: &str, name: &str) -> Option<bool> {
        match self.option(id, name)? {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    /// `option` read as an integer; `None` when unset or not a number.
    pub fn option_int(&self, id: &str, name: &str) -> Option<i64> {
        self.option(id, name)?.trim().parse().ok()
    }

    /// Whether issue `meta` is on for this module and at what severity. `forced` (an issue `--only`
    /// names) keeps it on whatever turns it off, with the severity the options would give it.
    pub fn resolve(&self, meta: &RuleMeta, own: Option<Severity>, forced: bool) -> Resolved {
        let o = &self.opts;
        let id = meta.id;
        let off = Resolved { on: false, severity: meta.severity };
        let xml = self.xml_severity(id);
        if xml == Some(None) && !forced {
            return off;
        }
        let has = |l: &Vec<String>| l.iter().any(|x| x == id);
        let listed = if has(&o.fatal) || has(&o.error) {
            Some(Severity::Error)
        } else if has(&o.warning) {
            Some(Severity::Warning)
        } else if has(&o.informational) {
            Some(Severity::Info)
        } else {
            None
        };
        if has(&o.disable) && listed.is_none() && !forced {
            return off;
        }
        let explicit = xml.flatten();
        let on = if forced {
            true
        } else if !o.check_only.is_empty() {
            has(&o.check_only) || listed.is_some()
        } else {
            meta.default_active || xml.is_some() || listed.is_some() || has(&o.enable) || o.check_all_warnings == Some(true)
        };
        if !on {
            return off;
        }
        let mut severity = explicit.or(listed).unwrap_or_else(|| own.unwrap_or(meta.severity));
        if severity != Severity::Error && o.ignore_warnings == Some(true) && !forced {
            return off;
        }
        if severity == Severity::Warning && o.warnings_as_errors == Some(true) && explicit.is_none() {
            severity = Severity::Error;
        }
        Resolved { on: true, severity }
    }

    pub fn aborts(&self) -> bool {
        self.opts.abort_on_error != Some(false)
    }
}

/// Source sets: what lint's `ignoreTestSources` and `checkTestSources` look at.
#[derive(PartialEq)]
enum SourceSet {
    Main,
    Test,
    Fixtures,
}

fn source_set(rel_in_module: &str) -> SourceSet {
    let Some(set) = rel_in_module.strip_prefix("src/").and_then(|r| r.split('/').next()) else { return SourceSet::Main };
    if set.starts_with("testFixtures") {
        SourceSet::Fixtures
    } else if set.starts_with("test") || set.starts_with("androidTest") || set.ends_with("Test") {
        SourceSet::Test
    } else {
        SourceSet::Main
    }
}

pub struct Resolver<'a> {
    cfg: &'a Config,
    effs: Vec<Effective>,
    by_dir: HashMap<String, usize>,
    owners: HashMap<String, String>,
    baselines: HashMap<String, Arc<Vec<crate::oracle::Expected>>>,
    /// The module whose options apply to the version catalogs, once asked for.
    catalog_owner: Option<String>,
}

impl<'a> Resolver<'a> {
    pub fn new(cfg: &'a Config) -> Resolver<'a> {
        Resolver { cfg, effs: Vec::new(), by_dir: HashMap::new(), owners: HashMap::new(), baselines: HashMap::new(), catalog_owner: None }
    }

    fn base(&self) -> LintOptions {
        let c = self.cfg;
        let mut o = c.lint_opts.clone();
        let g = LintOptions { enable: c.lint_enable.clone(), disable: c.lint_disable.clone(), ..LintOptions::default() };
        // `[lint] enable` and `disable` name different ids; one in both is disabled.
        let o2 = LintOptions { enable: g.enable, ..LintOptions::default() };
        o = o.over(&o2);
        o = o.over(&LintOptions { disable: g.disable, ..LintOptions::default() });
        if o.check_test_sources.is_none() {
            o.check_test_sources = Some(c.lint_check_tests);
        }
        o
    }

    /// The module directory a file belongs to: the nearest above it with a build script.
    fn owner(&mut self, rel: &str) -> String {
        // The version catalogs are read in one module's run (`project::catalog_holder`), under its
        // options; the root's when that is every application module (the root, if one).
        if crate::engine::is_version_catalog(rel) {
            let cfg = self.cfg;
            return self
                .catalog_owner
                .get_or_insert_with(|| match crate::project::catalog_holder(&cfg.root, cfg.model.as_deref()) {
                    crate::project::CatalogHolder::Dir(dir) => dir,
                    _ => String::new(),
                })
                .clone();
        }
        if let Some((mm, _)) = self.cfg.model.as_deref().and_then(|m| m.source_dir_for_file(rel)) {
            return if mm.dir == "." { String::new() } else { mm.dir.clone() };
        }
        let dir = rel.rsplit_once('/').map_or("", |(d, _)| d);
        if let Some(o) = self.owners.get(dir) {
            return o.clone();
        }
        let modules = &self.cfg.lint_found.modules;
        let mut d = dir;
        let owner = loop {
            if modules.binary_search_by(|m| m.as_str().cmp(d)).is_ok() {
                break d.to_string();
            }
            match parent_dir(d) {
                Some(p) => d = p,
                None => break String::new(),
            }
        };
        self.owners.insert(dir.to_string(), owner.clone());
        owner
    }

    fn reaches(&self, from: &str, to: &str) -> bool {
        let scopes = &self.cfg.lint_found.scopes;
        let mut seen: HashSet<&str> = HashSet::new();
        let mut stack = vec![from];
        while let Some(d) = stack.pop() {
            if !seen.insert(d) {
                continue;
            }
            if let Some(s) = scopes.iter().find(|s| s.dir == d) {
                for dep in &s.deps {
                    if dep == to {
                        return true;
                    }
                    stack.push(dep);
                }
            }
        }
        false
    }

    fn effective(&mut self, rel: &str) -> usize {
        let dir = self.owner(rel);
        if let Some(&i) = self.by_dir.get(&dir) {
            return i;
        }
        let scopes = &self.cfg.lint_found.scopes;
        let scope = scopes.iter().find(|s| s.dir == dir);
        let cover = scopes.iter().find(|a| a.opts.check_dependencies == Some(true) && a.dir != dir && self.reaches(&a.dir, &dir));
        let mut opts = self.base();
        let mut xml: Vec<XmlConfig> = Vec::new();
        let mut baselines = Vec::new();
        if let Some(a) = cover {
            xml.extend(a.xml.iter().cloned());
            baselines.extend(a.opts.baseline.clone());
        }
        if let Some(s) = scope {
            opts = opts.over(&s.opts);
            xml.extend(s.xml.iter().cloned());
            baselines.extend(s.opts.baseline.clone());
        }
        if let Some(a) = cover {
            opts = opts.over(&LintOptions { baseline: None, ..a.opts.clone() });
        }
        baselines.extend(self.cfg.lint_opts.baseline.clone());
        baselines.dedup();
        if !self.cfg.lint_issues.is_empty() {
            xml.push(XmlConfig { dir: String::new(), issues: Arc::new(self.cfg.lint_issues.clone()), global: true });
        }
        let cover = cover.and_then(|a| a.opts.baseline.clone().map(|b| (a.dir.clone(), b)));
        self.effs.push(Effective { opts, xml, baselines, cover, dir: dir.clone() });
        self.by_dir.insert(dir, self.effs.len() - 1);
        self.effs.len() - 1
    }

    /// The value of option `name` of issue `id` for the file `rel` (root-relative): see
    /// `Effective::option`.
    pub fn option(&mut self, rel: &str, id: &str, name: &str) -> Option<String> {
        let i = self.effective(rel);
        self.effs[i].option(id, name).map(str::to_string)
    }

    /// Whether the run fails for an error in this file.
    pub fn aborts(&mut self, rel: &str) -> bool {
        let i = self.effective(rel);
        self.effs[i].aborts()
    }

    fn baseline(&mut self, path: &str) -> Arc<Vec<crate::oracle::Expected>> {
        if let Some(b) = self.baselines.get(path) {
            return b.clone();
        }
        let p = self.cfg.root.join(path);
        let entries = if p.is_file() { crate::oracle::read_lint(&p, &self.cfg.root, None).unwrap_or_default() } else { Vec::new() };
        let a = Arc::new(entries);
        self.baselines.insert(path.to_string(), a.clone());
        a
    }
}

/// `<ignore regexp>` as lint's `LintXmlConfiguration.isPatternIgnored`: a regexp that is found in
/// the message, or in the path relative to the `lint.xml`'s directory; one that starts with
/// `.*/` (or `^.*/`, `^.*?/`) is also tried against that path with a `/` before it.
fn ignored_by_regexp(eff: &Effective, id: &str, rel: &str, msg: &str) -> bool {
    for x in eff.xml.iter() {
        let path = if x.dir.is_empty() { rel } else { rel.strip_prefix(x.dir.as_str()).map_or(rel, |r| r.trim_start_matches('/')) };
        for i in x.issues.iter().filter(|i| i.id == id || i.id == "all") {
            for (_, re) in &i.ignore_regexps {
                if re.contains_match(msg) || re.contains_match(path) {
                    return true;
                }
            }
            if i.ignore_regexps.is_empty() {
                continue;
            }
            let slashed = format!("/{path}");
            if i.ignore_regexps.iter().any(|(p, re)| {
                p.contains('/') && (p.starts_with(".*/") || p.starts_with("^.*/") || p.starts_with("^.*?/")) && re.contains_match(&slashed)
            }) {
                return true;
            }
        }
    }
    false
}

fn ignored_by_path(eff: &Effective, id: &str, rel: &str) -> bool {
    for x in eff.xml.iter().filter(|x| !x.global) {
        for i in x.issues.iter().filter(|i| i.id == id || i.id == "all") {
            for p in &i.ignore_paths {
                let at = |q: &str| if x.dir.is_empty() { q.to_string() } else { format!("{}/{q}", x.dir) };
                let pats: Vec<String> = if p.contains('*') || p.contains('?') {
                    vec![at(p)]
                } else {
                    vec![at(p), at(&format!("{p}/**")), format!("**/{p}"), format!("**/{p}/**")]
                };
                if pats.iter().any(|g| crate::glob::glob_match(g.as_bytes(), rel.as_bytes())) {
                    return true;
                }
            }
        }
    }
    false
}

fn norm_mod_dir(dir: &str) -> String {
    if dir == "." { String::new() } else { dir.trim_matches('/').to_string() }
}

/// Which module directories each module directory depends on directly: `project(":x")` /
/// `projects.x` in the build scripts that were read (`scan`) and the model's `project-deps`.
fn dependency_edges(cfg: &Config) -> HashMap<String, Vec<String>> {
    let mut deps: HashMap<String, Vec<String>> = HashMap::new();
    for s in &cfg.lint_found.scopes {
        if !s.deps.is_empty() {
            let entry = deps.entry(s.dir.clone()).or_default();
            for d in &s.deps {
                if !entry.contains(d) {
                    entry.push(d.clone());
                }
            }
        }
    }
    if let Some(m) = cfg.model.as_deref() {
        let by_path: HashMap<&str, String> = m.modules.iter().map(|md| (md.path.as_str(), norm_mod_dir(&md.dir))).collect();
        for md in &m.modules {
            if md.dir.starts_with('/') || md.dir.starts_with("..") {
                continue;
            }
            let from = norm_mod_dir(&md.dir);
            let entry = deps.entry(from).or_default();
            for p in &md.project_deps {
                if let Some(to) = by_path.get(p.as_str()) {
                    if !entry.contains(to) {
                        entry.push(to.clone());
                    }
                }
            }
        }
    }
    deps
}

/// The build's modules and which depends on which.
#[derive(Default)]
pub struct ModuleGraph {
    /// The module directories, relative to the root (`""` for the root project), sorted.
    modules: Vec<String>,
    deps: HashMap<String, Vec<String>>,
}

impl ModuleGraph {
    /// Of a configuration whose build scripts were read (`scan`).
    pub fn of(cfg: &Config) -> ModuleGraph {
        let mut modules = cfg.lint_found.modules.clone();
        modules.sort();
        ModuleGraph { modules, deps: dependency_edges(cfg) }
    }

    /// Of the build at `root`, read here: every module's `project(…)` lines and, if the project
    /// has a current one, the model's `project-deps`. For a caller that has only the root (a
    /// baseline's entries are matched without the run's configuration).
    pub fn scan(root: &Path) -> ModuleGraph {
        let mut cfg = Config::new(root.to_path_buf());
        crate::model::apply_model_only(&mut cfg, None);
        // Every module's dependencies, not only those of the modules that set lint's options.
        cfg.lint_app_modules = vec!["*".into()];
        scan(&mut cfg);
        ModuleGraph::of(&cfg)
    }

    /// The module directories, relative to the root, sorted.
    pub fn modules(&self) -> &[String] {
        &self.modules
    }

    /// The module directory a file (a path relative to the root) is in: the nearest one above it.
    pub fn owner(&self, rel: &str) -> &str {
        let mut d = rel.rsplit_once('/').map_or("", |(d, _)| d);
        loop {
            if let Ok(i) = self.modules.binary_search_by(|m| m.as_str().cmp(d)) {
                return &self.modules[i];
            }
            match parent_dir(d) {
                Some(p) => d = p,
                None => return "",
            }
        }
    }

    /// Whether the module at `from` depends on the one at `to`, directly or through others.
    pub fn depends_on(&self, from: &str, to: &str) -> bool {
        let mut seen: HashSet<&str> = HashSet::new();
        let mut stack = vec![from];
        while let Some(d) = stack.pop() {
            if !seen.insert(d) {
                continue;
            }
            for dep in self.deps.get(d).into_iter().flatten() {
                if dep == to {
                    return true;
                }
                stack.push(dep);
            }
        }
        false
    }
}

/// The modules that check their dependencies (`checkDependencies = true`), each with the modules
/// it depends on, directly or through others: lint analyses those in the checking module's own
/// run, as part of that module (its minSdkVersion, its desugaring, its resources).
pub fn covers(cfg: &Config) -> Vec<(String, Vec<String>)> {
    if !cfg.lint_enabled {
        return Vec::new();
    }
    let graph = ModuleGraph::of(cfg);
    let mut out = Vec::new();
    for s in cfg.lint_found.scopes.iter().filter(|s| s.opts.check_dependencies == Some(true)) {
        let mut reached: Vec<String> = Vec::new();
        let mut stack: Vec<&str> = vec![s.dir.as_str()];
        while let Some(d) = stack.pop() {
            for dep in graph.deps.get(d).into_iter().flatten() {
                if *dep != s.dir && !reached.contains(dep) {
                    reached.push(dep.clone());
                    stack.push(dep);
                }
            }
        }
        out.push((s.dir.clone(), reached));
    }
    out
}

/// The set of module directories reachable from `[lint] app-modules` / `--app-modules` (each
/// selected app module plus its transitive project dependencies). `None` when no app-module
/// scoping is configured, or when `"*"` is requested and no app module is known yet.
pub fn app_reachable_dirs(cfg: &Config) -> Option<HashSet<String>> {
    if !cfg.lint_enabled || cfg.lint_app_modules.is_empty() {
        return None;
    }
    let deps = dependency_edges(cfg);
    let mut seeds: Vec<String> = Vec::new();
    let wildcard_only = cfg.lint_app_modules.iter().all(|s| matches!(s.trim(), "*" | "all"));
    for raw in &cfg.lint_app_modules {
        let sel = raw.trim();
        if sel.is_empty() {
            continue;
        }
        if matches!(sel, "*" | "all") {
            if let Some(m) = cfg.model.as_deref() {
                for md in &m.modules {
                    if md.kind.as_deref() == Some("app") && !md.dir.starts_with('/') && !md.dir.starts_with("..") {
                        let d = norm_mod_dir(&md.dir);
                        if !seeds.contains(&d) {
                            seeds.push(d);
                        }
                    }
                }
            }
            for s in &cfg.lint_found.scopes {
                if s.opts.check_dependencies == Some(true) && !seeds.contains(&s.dir) {
                    seeds.push(s.dir.clone());
                }
            }
            continue;
        }
        let mut matched = false;
        let sel_dir = if sel == "." || sel == ":" { String::new() } else { sel.trim_start_matches(':').replace(':', "/").trim_matches('/').to_string() };
        if let Some(m) = cfg.model.as_deref() {
            for md in &m.modules {
                if md.dir.starts_with('/') || md.dir.starts_with("..") {
                    continue;
                }
                let md_dir = norm_mod_dir(&md.dir);
                if md.path == sel || md_dir == sel_dir {
                    if !seeds.contains(&md_dir) {
                        seeds.push(md_dir);
                    }
                    matched = true;
                }
            }
        }
        if !matched {
            if let Some(d) = module_of_path(&cfg.lint_found.modules, sel) {
                if !seeds.contains(&d) {
                    seeds.push(d);
                }
                matched = true;
            }
        }
        if !matched && !seeds.contains(&sel_dir) {
            seeds.push(sel_dir);
        }
    }
    if seeds.is_empty() && wildcard_only {
        return None;
    }
    let mut reached: HashSet<String> = HashSet::new();
    let mut stack = seeds;
    while let Some(d) = stack.pop() {
        if !reached.insert(d.clone()) {
            continue;
        }
        if let Some(next) = deps.get(&d) {
            for dep in next {
                if !reached.contains(dep) {
                    stack.push(dep.clone());
                }
            }
        }
    }
    Some(reached)
}

/// A lint baseline entry that held a finding of the run (`apply`): the baseline file
/// (root-relative), the issue, the file the entry names (root-relative, as `oracle::read_lint`
/// reads it) and the entry's message. `baseline --import` reports these entries as held by the
/// module's own baseline, which every run reads.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Held {
    pub baseline: String,
    pub id: String,
    pub file: String,
    pub msg: String,
}

/// Apply the options to a run's findings (sorted by file, line and column): drop what the options
/// turn off, give each lint finding its severity, and drop what a baseline names (the entries
/// that did so are the second answer). Findings of other tools pass through.
pub fn apply(cfg: &Config, files: &[SourceFile], metas: &[&'static RuleMeta], findings: Vec<Finding>) -> (Vec<Finding>, Vec<Held>) {
    let play = in_play(cfg);
    let app_filter = app_reachable_dirs(cfg);
    if !play && app_filter.is_none() {
        return (findings, Vec::new());
    }
    let mut held: Vec<Held> = Vec::new();
    let mut r = Resolver::new(cfg);
    // Baseline entries still unused, per baseline file and issue/file: their messages.
    let mut left: HashMap<(String, String, String), Vec<String>> = HashMap::new();
    // Per baseline file and issue: the files its entries name, in the baseline's order.
    let mut named: HashMap<(String, String), Vec<String>> = HashMap::new();
    let mut loaded: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(findings.len());
    // Findings no entry names by its own path, in a module another one checks as a dependency:
    // (place in `out`, that module's baseline). Looked at again below.
    let mut in_dependency: Vec<(usize, String)> = Vec::new();
    for mut f in findings {
        let meta = metas[f.rule as usize];
        if meta.origin != Origin::Lint {
            out.push(f);
            continue;
        }
        let rel = files[f.file as usize].rel.as_str();
        if let Some(allowed) = &app_filter {
            let dir = r.owner(rel);
            if !allowed.contains(&dir) {
                continue;
            }
        }
        if !play {
            out.push(f);
            continue;
        }
        let ei = r.effective(rel);
        let eff = &r.effs[ei];
        let forced = cfg.only.iter().any(|o| o == meta.id);
        let res = eff.resolve(meta, f.severity, forced);
        if !res.on || ignored_by_path(eff, meta.id, rel) || ignored_by_regexp(eff, meta.id, rel, &f.msg) {
            continue;
        }
        let in_module = if eff.dir.is_empty() { rel } else { rel.strip_prefix(eff.dir.as_str()).map_or(rel, |r| r.trim_start_matches('/')) };
        let ss = if in_module.starts_with("src/") {
            source_set(in_module)
        } else if let Some((_, sd)) = r.cfg.model.as_deref().and_then(|m| m.source_dir_for_file(rel)) {
            if sd.set.starts_with("testFixtures") {
                SourceSet::Fixtures
            } else if sd.set.starts_with("test") || sd.set.starts_with("androidTest") || sd.set.ends_with("Test") {
                SourceSet::Test
            } else {
                SourceSet::Main
            }
        } else {
            source_set(in_module)
        };
        match ss {
            SourceSet::Main => {}
            set => {
                let ignore = if set == SourceSet::Test { eff.opts.ignore_test_sources } else { eff.opts.ignore_test_fixtures_sources };
                if ignore == Some(true) {
                    continue;
                }
                if eff.opts.check_test_sources != Some(true) && !crate::config::LINT_TEST_SCOPE.contains(&meta.id) {
                    continue;
                }
            }
        }
        f.severity = Some(res.severity);
        let baselines = eff.baselines.clone();
        let cover = eff.cover.clone().filter(|(dir, _)| *dir != eff.dir);
        let mut taken = false;
        for b in baselines {
            if loaded.insert(b.clone()) {
                for e in r.baseline(&b).iter() {
                    let files = named.entry((b.clone(), e.rule.clone())).or_default();
                    if !files.contains(&e.file) {
                        files.push(e.file.clone());
                    }
                    left.entry((b.clone(), e.rule.clone(), e.file.clone())).or_default().push(e.msg.clone());
                }
            }
            if let Some(entries) = left.get_mut(&(b.clone(), meta.id.to_string(), rel.to_string())) {
                if let Some(idx) = entry_for(entries, meta.id, &f.msg) {
                    let msg = entries.swap_remove(idx);
                    held.push(Held { baseline: b, id: meta.id.to_string(), file: rel.to_string(), msg });
                    taken = true;
                    break;
                }
            }
        }
        if !taken {
            if let Some((_, baseline)) = cover {
                in_dependency.push((out.len(), baseline));
            }
            out.push(f);
        }
    }
    // The baseline of a module that checks its dependencies names a dependency's file relative
    // to the dependency (`src/main/…`, which read from the baseline's own module is a file of
    // that module): lint takes any reported file whose path ends with the entry's
    // (`LintBaseline.isSamePathSuffix`). After the entries that name a file by its own path have
    // taken their findings, an entry left over takes a finding of a dependency so named.
    let mut dropped: HashSet<usize> = HashSet::new();
    for (at, baseline) in in_dependency {
        let f = &out[at];
        let id = metas[f.rule as usize].id;
        let rel = files[f.file as usize].rel.as_str();
        let Some(candidates) = named.get(&(baseline.clone(), id.to_string())) else { continue };
        // Where the baseline's relative paths were read from (`oracle::read_lint`): its own directory.
        let dir = baseline.rsplit_once('/').map_or("", |(d, _)| d);
        for file in candidates {
            let in_module = if dir.is_empty() { Some(file.as_str()) } else { file.strip_prefix(dir).and_then(|r| r.strip_prefix('/')) };
            let Some(in_module) = in_module.filter(|p| !p.is_empty()) else { continue };
            if rel.len() <= in_module.len() || !rel.ends_with(in_module) || rel.as_bytes()[rel.len() - in_module.len() - 1] != b'/' {
                continue;
            }
            let Some(entries) = left.get_mut(&(baseline.clone(), id.to_string(), file.clone())) else { continue };
            if let Some(idx) = entry_for(entries, id, &f.msg) {
                let msg = entries.swap_remove(idx);
                held.push(Held { baseline: baseline.clone(), id: id.to_string(), file: file.clone(), msg });
                dropped.insert(at);
                break;
            }
        }
    }
    if !dropped.is_empty() {
        let mut at = 0;
        out.retain(|_| {
            at += 1;
            !dropped.contains(&(at - 1))
        });
    }
    (out, held)
}

/// The baseline entry (one of `entries`, the messages of those still unused for the finding's
/// issue and file) that holds a finding with the message `msg`: one with that very message, else
/// one lint reads as the same (`LintBaseline.sameMessage`).
fn entry_for(entries: &[String], id: &str, msg: &str) -> Option<usize> {
    entries.iter().position(|old| old == msg).or_else(|| entries.iter().position(|old| crate::baseline_import::same_message(id, msg, old)))
}

/// Give a lint error in a module whose lint was told not to abort on errors
/// (`abortOnError = false`) the severity `warning`: it does not fail the run, so every report says
/// so as the exit code and the summary do. Returns how many findings were softened.
pub fn soften(run: &mut Run, cfg: &Config) -> usize {
    if !in_play(cfg) {
        return 0;
    }
    let mut r = Resolver::new(cfg);
    let mut n = 0;
    for i in 0..run.findings.len() {
        let f = &run.findings[i];
        if run.metas[f.rule as usize].origin != Origin::Lint || run.severity(f) != Severity::Error {
            continue;
        }
        if !r.aborts(&run.files[f.file as usize].rel) {
            run.findings[i].severity = Some(Severity::Warning);
            n += 1;
        }
    }
    n
}

/// How many of the findings at `indices` fail the run: errors, except in a module whose lint was
/// told not to abort on them (which `soften` has already made warnings).
pub fn failing(run: &Run, cfg: &Config, indices: &[usize]) -> usize {
    let mut r = Resolver::new(cfg);
    let play = in_play(cfg);
    indices
        .iter()
        .filter(|&&i| {
            let f = &run.findings[i];
            run.severity(f) == Severity::Error && (!play || run.metas[f.rule as usize].origin != Origin::Lint || r.aborts(&run.files[f.file as usize].rel))
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(src: &str) -> LintOptions {
        read_script(src.as_bytes(), "app", "app/build.gradle.kts").opts
    }

    #[test]
    fn reads_lint_lists_set_outside_a_lint_block() {
        let conv = |src: &str| read_convention_lint_options(src.as_bytes(), "build-logic/src/main/kotlin/Parcelize.kt", &HashMap::new());
        let o = conv("fun Project.kotlinParcelize() {\n    pluginManager.apply(\"kotlin-parcelize\")\n    android {\n        lint.disable += \"ParcelCreator\"\n        lint.enable.add(\"A\")\n        lintOptions.disable(\"B\", \"C\")\n        if (x) { lint.disable += \"Cond\" }\n        lint.error += setOf(\"E\")\n        other.disable += \"NotLint\"\n        lint.baseline = file(\"b.xml\")\n    }\n}\nval LIST = listOf(\"L1\", \"L2\")\nfun Project.more() { extensions.configure<LibraryExtension> { lint.disable.addAll(LIST) } }\n");
        assert_eq!(o.disable, ["ParcelCreator", "B", "C", "L1", "L2"]);
        assert_eq!(o.enable, ["A"]);
        assert_eq!(o.error, ["E"]);
        // In a module's script too.
        let m = opts("android {\n    lint.disable += \"X\"\n    lint { disable += \"Y\" }\n}\nandroid.lint.checkOnly.add(\"Z\")\n");
        assert_eq!(m.disable, ["X", "Y"]);
        assert_eq!(m.check_only, ["Z"]);
        // Type-safe project accessors in `dependencies { }` are still read.
        let s = read_script(b"dependencies {\n    implementation(projects.core.data)\n}\nandroid.lint.disable += \"W\"\n", "app", "app/build.gradle.kts");
        assert_eq!(s.deps, [":core:data"]);
        assert_eq!(s.opts.disable, ["W"]);
    }

    #[test]
    fn reads_the_literal_statements_of_a_lint_block() {
        let o = opts(
            r#"
android {
    lint {
        warningsAsErrors = true
        checkAllWarnings = false
        checkDependencies = isApp
        disable += setOf("A", "B")
        disable += "C"
        informational.add("D")
        warning += listOf("E")
        error.addAll(setOf("F"))
        fatal += "G"
        lintConfig = rootProject.file("tools/lint.xml")
        baseline = file("lint-baseline.xml")
        abortOnError = false
    }
}"#,
        );
        assert_eq!(o.warnings_as_errors, Some(true));
        assert_eq!(o.check_all_warnings, Some(false));
        assert_eq!(o.check_dependencies, None, "an expression is not read");
        assert_eq!(o.disable, ["A", "B", "C"]);
        assert_eq!(o.informational, ["D"]);
        assert_eq!(o.warning, ["E"]);
        assert_eq!(o.error, ["F"]);
        assert_eq!(o.fatal, ["G"]);
        assert_eq!(o.lint_config, ["tools/lint.xml"]);
        assert_eq!(o.baseline.as_deref(), Some("app/lint-baseline.xml"));
        assert_eq!(o.abort_on_error, Some(false));
    }

    #[test]
    fn the_old_dsl_and_the_last_of_enable_and_disable_win() {
        let o = opts("android { lintOptions { isWarningsAsErrors = true; disable(\"A\", \"B\"); enable += \"A\"; enable += \"C\"; disable += \"C\" } }");
        assert_eq!(o.warnings_as_errors, Some(true));
        assert_eq!(o.disable, ["B", "C"]);
        assert_eq!(o.enable, ["A"]);
    }

    #[test]
    fn project_dependencies_are_read() {
        let s = read_script(b"dependencies { implementation(project(\":core:ui\")); api(projects.coreUi.data) }", "app", "app/build.gradle.kts");
        assert_eq!(s.deps, [":core:ui", ":core-ui:data"]);
    }

    fn meta(id: &'static str, sev: Severity, on: bool) -> RuleMeta {
        RuleMeta { id, origin: Origin::Lint, set: "x", default_active: on, severity: sev, default_excludes: &[], aliases: &[] }
    }

    fn eff(o: LintOptions, xml: &str, sev: Option<Option<Severity>>) -> Effective {
        let issues = if xml.is_empty() { Vec::new() } else { vec![LintIssue { id: xml.to_string(), severity: sev, ignore_paths: Vec::new(), ignore_regexps: Vec::new(), options: Vec::new() }] };
        Effective { opts: o, xml: vec![XmlConfig { dir: String::new(), issues: Arc::new(issues), global: false }], baselines: Vec::new(), cover: None, dir: String::new() }
    }

    fn sev(e: &Effective, m: &RuleMeta) -> Option<Severity> {
        let r = e.resolve(m, None, false);
        r.on.then_some(r.severity)
    }

    #[test]
    fn severities_follow_what_lint_did_in_the_matrix() {
        use Severity::*;
        let warn = meta("W", Warning, true);
        let off = meta("O", Warning, false);
        let err = meta("E", Error, true);
        let mut o = LintOptions::default();
        assert_eq!((sev(&eff(o.clone(), "", None), &warn), sev(&eff(o.clone(), "", None), &off)), (Some(Warning), None));
        // warningsAsErrors: warnings become errors, informational findings and errors stay.
        o.warnings_as_errors = Some(true);
        o.informational = vec!["W2".into()];
        assert_eq!(sev(&eff(o.clone(), "", None), &warn), Some(Error));
        assert_eq!(sev(&eff(o.clone(), "", None), &meta("W2", Warning, true)), Some(Info));
        // lint.xml's own warning is not made an error, and an ignore beats everything.
        assert_eq!(sev(&eff(o.clone(), "W", Some(Some(Warning))), &warn), Some(Warning));
        o.error = vec!["W".into()];
        assert_eq!(sev(&eff(o.clone(), "W", Some(None)), &warn), None);
        // a severity list turns an issue on, and wins over disable; lint.xml's severity wins over the list.
        let mut o = LintOptions { disable: vec!["W".into(), "O".into()], informational: vec!["W".into()], ..LintOptions::default() };
        assert_eq!(sev(&eff(o.clone(), "", None), &warn), Some(Info));
        assert_eq!(sev(&eff(o.clone(), "", None), &off), None);
        assert_eq!(sev(&eff(LintOptions { warning: vec!["O".into()], ..LintOptions::default() }, "", None), &off), Some(Warning));
        assert_eq!(sev(&eff(LintOptions { warning: vec!["E".into()], ..LintOptions::default() }, "E", Some(Some(Error))), &err), Some(Error));
        // disable beats lint.xml's severity; enable and checkAllWarnings turn off-by-default issues on.
        o.informational.clear();
        assert_eq!(sev(&eff(o.clone(), "W", Some(Some(Error))), &warn), None);
        assert_eq!(sev(&eff(LintOptions { enable: vec!["O".into()], ..LintOptions::default() }, "", None), &off), Some(Warning));
        assert_eq!(sev(&eff(LintOptions { check_all_warnings: Some(true), disable: vec!["O".into()], ..LintOptions::default() }, "", None), &off), None);
        assert_eq!(sev(&eff(LintOptions { check_all_warnings: Some(true), ..LintOptions::default() }, "", None), &off), Some(Warning));
        // ignoreWarnings drops warnings, lint.xml's too, and informational findings, and keeps errors.
        let ig = LintOptions { ignore_warnings: Some(true), warnings_as_errors: Some(true), ..LintOptions::default() };
        assert_eq!(sev(&eff(ig.clone(), "W", Some(Some(Warning))), &warn), None);
        assert_eq!(sev(&eff(ig.clone(), "", None), &meta("I", Info, true)), None);
        assert_eq!(sev(&eff(ig, "", None), &err), Some(Error));
        // checkOnly names the issues, and a severity list adds to them.
        let only = LintOptions { check_only: vec!["O".into()], error: vec!["E".into()], ..LintOptions::default() };
        assert_eq!((sev(&eff(only.clone(), "", None), &off), sev(&eff(only.clone(), "", None), &warn), sev(&eff(only, "", None), &err)), (Some(Warning), None, Some(Error)));
    }

    #[test]
    fn enable_and_disable_are_one_set() {
        let a = LintOptions { disable: vec!["A".into()], ..LintOptions::default() };
        let b = a.over(&LintOptions { enable: vec!["A".into()], ..LintOptions::default() });
        assert_eq!((b.enable, b.disable), (vec!["A".to_string()], Vec::<String>::new()));
    }

    #[test]
    fn source_sets() {
        assert!(source_set("src/main/res/a.xml") == SourceSet::Main);
        assert!(source_set("src/test/java/a.kt") == SourceSet::Test);
        assert!(source_set("src/androidTest/kotlin/a.kt") == SourceSet::Test);
        assert!(source_set("src/commonTest/kotlin/a.kt") == SourceSet::Test);
        assert!(source_set("src/testFixtures/java/a.kt") == SourceSet::Fixtures);
        assert!(source_set("build.gradle.kts") == SourceSet::Main);
    }

    // ---- `<option name="..." value="..."/>` of lint.xml ----

    fn xml_file(tag: &str, text: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("greenlight-lintopts-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("lint.xml");
        std::fs::write(&p, text).unwrap();
        p
    }

    fn eff_xml(files: &[&str]) -> Effective {
        let xml = files
            .iter()
            .enumerate()
            .map(|(i, text)| {
                let p = xml_file(&format!("chain{i}-{}", text.len()), text);
                let (issues, _) = crate::config::parse_lint_xml(&p).unwrap();
                XmlConfig { dir: String::new(), issues: Arc::new(issues), global: false }
            })
            .collect();
        Effective { opts: LintOptions::default(), xml, baselines: Vec::new(), cover: None, dir: String::new() }
    }

    #[test]
    fn lint_xml_options_are_stored_per_issue() {
        let p = xml_file(
            "per-issue",
            r#"<?xml version="1.0" encoding="UTF-8"?>
<lint>
    <issue id="A">
        <option name="one" value="1" />
        <ignore path="x/**" />
        <option name="two" value="2" />
        <option name="one" value="uno" />
    </issue>
    <issue id="B,C" severity="error">
        <option name="shared" value="s" />
    </issue>
    <issue id="D" />
</lint>"#,
        );
        let (issues, warnings) = crate::config::parse_lint_xml(&p).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let by = |id: &str| issues.iter().find(|i| i.id == id).unwrap();
        // Several options, and an option set twice has the later value; ignores stay as they were.
        assert_eq!(by("A").options.len(), 3);
        assert_eq!((by("A").option("one"), by("A").option("two"), by("A").option("three")), (Some("uno"), Some("2"), None));
        assert_eq!(by("A").ignore_paths, vec!["x/**".to_string()]);
        // An element naming several issues sets the option for each.
        assert_eq!((by("B").option("shared"), by("C").option("shared")), (Some("s"), Some("s")));
        assert!(by("D").options.is_empty());
    }

    #[test]
    fn lint_xml_options_unescape_and_keep_the_value_as_written() {
        let p = xml_file(
            "escapes",
            r#"<lint><issue id="A">
    <option name="regex" value="a&lt;b&amp;&quot;c&quot;&#33;&#x21;" />
    <option name="spaces" value="  x  y " />
    <option name="list" value="a, b,c" />
</issue></lint>"#,
        );
        let (issues, warnings) = crate::config::parse_lint_xml(&p).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(issues[0].option("regex"), Some("a<b&\"c\"!!"));
        assert_eq!(issues[0].option("spaces"), Some("  x  y "));
        assert_eq!(issues[0].option("list"), Some("a, b,c"));
    }

    #[test]
    fn lint_xml_options_need_a_name_and_a_value() {
        let p = xml_file(
            "incomplete",
            r#"<lint><issue id="A">
    <option name="only-name" />
    <option value="only-value" />
    <option name="" value="v" />
    <option name="n" value="" />
    <option name="ok" value="yes" />
</issue></lint>"#,
        );
        let (issues, warnings) = crate::config::parse_lint_xml(&p).unwrap();
        assert_eq!(issues[0].options, vec![("ok".to_string(), "yes".to_string())]);
        assert_eq!(warnings.len(), 4, "{warnings:?}");
        assert!(warnings[0].contains("Must specify both name and value in <option> under A"), "{warnings:?}");
    }

    #[test]
    fn options_come_from_the_nearest_lint_xml_then_the_issue_all() {
        let near = r#"<lint>
    <issue id="all"><option name="n" value="near-all" /><option name="only-near" value="1" /></issue>
    <issue id="X"><option name="n" value="near-x" /></issue>
</lint>"#;
        let far = r#"<lint>
    <issue id="X"><option name="n" value="far-x" /><option name="far" value="f" /></issue>
    <issue id="Y"><option name="n" value="far-y" /></issue>
    <issue id="all"><option name="n" value="far-all" /><option name="all-far" value="af" /></issue>
</lint>"#;
        let e = eff_xml(&[near, far]);
        // The nearest file that sets the option wins; in it the issue's own entry beats `all`.
        assert_eq!(e.option("X", "n"), Some("near-x"));
        // `all` of the nearest file beats the specific entry of a farther one.
        assert_eq!(e.option("Y", "n"), Some("near-all"));
        assert_eq!(e.option("Z", "n"), Some("near-all"));
        // An option the nearest file lacks comes from the next.
        assert_eq!(e.option("X", "far"), Some("f"));
        assert_eq!(e.option("Y", "all-far"), Some("af"));
        assert_eq!(e.option("X", "only-near"), Some("1"));
        assert_eq!(e.option("X", "nothing"), None);
        // Without any lint.xml nothing is set.
        assert_eq!(eff_xml(&[]).option("X", "n"), None);
    }

    #[test]
    fn typed_options() {
        let e = eff_xml(&[r#"<lint><issue id="X">
    <option name="b" value="true" /><option name="f" value="false" /><option name="bad" value="yes" />
    <option name="i" value=" 42 " /><option name="neg" value="-3" /><option name="nan" value="4x" />
</issue></lint>"#]);
        assert_eq!((e.option_bool("X", "b"), e.option_bool("X", "f"), e.option_bool("X", "bad"), e.option_bool("X", "none")), (Some(true), Some(false), None, None));
        assert_eq!((e.option_int("X", "i"), e.option_int("X", "neg"), e.option_int("X", "nan"), e.option_int("X", "none")), (Some(42), Some(-3), None, None));
    }
    #[test]
    fn a_baseline_entry_takes_its_own_message_first_then_one_lint_reads_alike() {
        let entries = vec!["Call requires API level 29 (current min is 21): `a.B#c`".to_string(), "Call requires API level 29 (current min is 26): `a.B#c`".to_string()];
        assert_eq!(entry_for(&entries, "NewApi", "Call requires API level 29 (current min is 26): `a.B#c`"), Some(1));
        assert_eq!(entry_for(&entries[..1], "NewApi", "Call requires API level 29 (current min is 26): `a.B#c`"), Some(0));
        assert_eq!(entry_for(&entries[..1], "NewApi", "Call requires API level 29 (current min is 26): `a.B#d`"), None);
    }

}
