//! What ktlint's import rules ask of an import directive (`KtImportDirective.importPath`), and the
//! patterns of `ij_kotlin_imports_layout` / `ij_kotlin_packages_to_use_import_on_demand`
//! (`PatternEntry`, `parseImportsLayout`).

use crate::kotlin::{KtFile, K, T};

/// An import's path, as the compiler gives it: the segments of the imported name (backticks
/// removed), whether it ends in `.*`, and its alias.
pub struct ImportPath {
    pub segments: Vec<String>,
    pub all_under: bool,
    pub alias: Option<String>,
}

/// The hard keywords (`KeywordStringsGenerated.KEYWORDS`): names the compiler renders in backticks.
#[inline]
fn is_keyword(name: &str) -> bool {
    matches!(
        name,
        "package"
            | "as"
            | "typealias"
            | "class"
            | "this"
            | "super"
            | "val"
            | "var"
            | "fun"
            | "for"
            | "null"
            | "true"
            | "false"
            | "is"
            | "in"
            | "throw"
            | "return"
            | "break"
            | "continue"
            | "object"
            | "if"
            | "try"
            | "else"
            | "while"
            | "do"
            | "when"
            | "interface"
            | "typeof"
    )
}

#[inline]
fn needs_backticks(name: &str) -> bool {
    let b = name.as_bytes();
    if b.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_') {
        b.len() >= 2 && b.len() <= 9 && is_keyword(name)
    } else {
        is_keyword(name) || name.chars().any(|c| !c.is_alphanumeric() && c != '_')
    }
}

impl ImportPath {
    /// `ImportPath.pathStr`: the name as the compiler renders it, with `.*` when it imports
    /// everything under it.
    pub fn path_str(&self) -> String {
        let cap: usize = self.segments.iter().map(|n| n.len() + 1).sum::<usize>() + if self.all_under { 2 } else { 0 };
        let mut s = String::with_capacity(cap);
        for (i, seg) in self.segments.iter().enumerate() {
            if i > 0 {
                s.push('.');
            }
            if needs_backticks(seg) {
                s.push('`');
                s.push_str(seg);
                s.push('`');
            } else {
                s.push_str(seg);
            }
        }
        if self.all_under {
            s.push_str(".*");
        }
        s
    }

    /// `ImportPath.toString()`: the path, and ` as Alias`.
    pub fn display(&self) -> String {
        match &self.alias {
            Some(a) => format!("{} as {a}", self.path_str()),
            None => self.path_str(),
        }
    }
}

#[inline]
fn unquote(s: &[u8]) -> String {
    let inner = if s.len() >= 2 && s[0] == b'`' && s[s.len() - 1] == b'`' {
        &s[1..s.len() - 1]
    } else {
        s
    };
    match std::str::from_utf8(inner) {
        Ok(t) => t.to_string(),
        Err(_) => String::from_utf8_lossy(inner).into_owned(),
    }
}

/// The path of an import directive, `None` where the compiler has none (no name after `import`)
/// or where greenlight does not know it as the compiler does (a directive with an error or a
/// comment inside).
pub fn import_path(f: &KtFile, n: u32) -> Option<ImportPath> {
    let tree = f.tree;
    if tree.descendants(n).any(|d| tree.k(d) == K::Error) {
        return None;
    }
    let toks = f.tok_range(n);
    let (s, e) = f.span(n);
    if !crate::kotlin::leaves::comments_in(f, s, e).is_empty() {
        return None;
    }
    let mut segments: Vec<String> = Vec::with_capacity(8);
    let mut all_under = false;
    let mut alias = None;
    let mut it = toks.skip(1).peekable();
    let mut expect_name = true;
    while let Some(t) = it.next() {
        match f.tok(t).kind {
            T::Ident if expect_name => {
                segments.push(unquote(f.tok_text(t)));
                expect_name = false;
            }
            T::Dot if !expect_name => {
                if it.peek().is_some_and(|&n| f.tok(n).kind == T::Mul) {
                    it.next();
                    all_under = true;
                } else {
                    expect_name = true;
                }
            }
            T::As => {
                let a = it.next()?;
                if f.tok(a).kind != T::Ident {
                    return None;
                }
                alias = Some(unquote(f.tok_text(a)));
            }
            T::Semi => {}
            _ => return None,
        }
    }
    if segments.is_empty() || expect_name {
        return None;
    }
    Some(ImportPath { segments, all_under, alias })
}

/// One entry of an import layout (`PatternEntry`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PatternEntry {
    pub package: String,
    pub with_subpackages: bool,
    pub has_alias: bool,
}

impl PatternEntry {
    pub fn new(package: &str, with_subpackages: bool, has_alias: bool) -> PatternEntry {
        PatternEntry { package: package.strip_suffix(".*").unwrap_or(package).to_string(), with_subpackages, has_alias }
    }

    pub fn blank_line() -> PatternEntry {
        PatternEntry::new("|", true, false)
    }

    pub fn all_other() -> PatternEntry {
        PatternEntry::new("*", true, false)
    }

    pub fn all_other_alias() -> PatternEntry {
        PatternEntry::new("^", true, true)
    }

    /// `== all_other()`, without making one.
    fn is_all_other(&self) -> bool {
        self.package == "*" && self.with_subpackages && !self.has_alias
    }

    /// `== all_other_alias()`, without making one.
    fn is_all_other_alias(&self) -> bool {
        self.package == "^" && self.with_subpackages && self.has_alias
    }

    fn matches_package_name(&self, other: &str) -> bool {
        if self.is_all_other() || self.is_all_other_alias() {
            return true;
        }
        if self.package == "|" && self.with_subpackages && !self.has_alias {
            return false;
        }
        if let Some(rest) = other.strip_prefix(self.package.as_str()) {
            if rest.is_empty() {
                return true;
            }
            if self.with_subpackages && rest.starts_with('.') {
                return true;
            }
        }
        false
    }

    pub fn matches(&self, import: &ImportPath) -> bool {
        let p = import.path_str();
        self.matches_package_name(p.strip_suffix(".*").unwrap_or(&p))
    }

    /// Whether this entry fits the import (`has_alias`, its path) better than `entry` does
    /// (`PatternEntry.isBetterMatchForPackageThan`).
    fn is_better_match_for(&self, entry: Option<&PatternEntry>, has_alias: bool, path: &str) -> bool {
        if self.has_alias != has_alias || !self.matches_package_name(path) {
            return false;
        }
        let Some(entry) = entry else { return true };
        if entry.has_alias != self.has_alias {
            false
        } else if self.is_all_other() {
            false
        } else if entry.is_all_other() {
            true
        } else if entry.with_subpackages != self.with_subpackages {
            !self.with_subpackages
        } else {
            entry.package.matches('.').count() < self.package.matches('.').count()
        }
    }
}

/// `ij_kotlin_packages_to_use_import_on_demand` (`NoWildcardImportsRule.parseAllowedWildcardImports`):
/// split on `,` without trimming; `a.**` is `a` with its subpackages.
pub fn parse_allowed_wildcard_imports(v: &str) -> Vec<PatternEntry> {
    v.split(',')
        .map(|it| match it.strip_suffix("**") {
            Some(p) => PatternEntry::new(&format!("{p}*"), true, false),
            None => PatternEntry::new(it, false, false),
        })
        .collect()
}

/// `parseImportsLayout`: `None` where ktlint finds the layout invalid (no `*`, or `|` first or
/// last).
pub fn parse_imports_layout(v: &str) -> Option<Vec<PatternEntry>> {
    let list: Vec<&str> = v.split(',').map(|s| s.trim()).collect();
    if list.first() == Some(&"|") || list.last() == Some(&"|") || !list.contains(&"*") {
        return None;
    }
    Some(
        list.iter()
            .map(|&it| {
                if it == "|" {
                    return PatternEntry::blank_line();
                }
                let mut s = it;
                let mut has_alias = false;
                let mut with_subpackages = false;
                if let Some(r) = s.strip_prefix('^') {
                    s = r.trim();
                    has_alias = true;
                }
                let owned;
                if s.ends_with("**") {
                    owned = s[..s.len() - 1].to_string();
                    s = &owned;
                    with_subpackages = true;
                }
                if s == "*" {
                    PatternEntry::all_other()
                } else if s.is_empty() && has_alias {
                    PatternEntry::all_other_alias()
                } else {
                    PatternEntry::new(s, with_subpackages, has_alias)
                }
            })
            .collect(),
    )
}

/// `ImportSorter.findImportIndex`: the index of the layout entry an import belongs to.
pub fn find_import_index(patterns: &[PatternEntry], path: &ImportPath) -> i32 {
    let mut best: i32 = -1;
    let mut best_entry: Option<&PatternEntry> = None;
    let mut all_other_alias = -1;
    let mut all_other = -1;
    let p = path.path_str();
    for (i, e) in patterns.iter().enumerate() {
        if e.is_all_other_alias() {
            all_other_alias = i as i32;
        }
        if e.is_all_other() {
            all_other = i as i32;
        }
        if e.is_better_match_for(best_entry, path.alias.is_some(), &p) {
            best_entry = Some(e);
            best = i as i32;
        }
    }
    if best == -1 && path.alias.is_some() && all_other_alias == -1 && all_other != -1 {
        best = all_other;
    }
    best
}
