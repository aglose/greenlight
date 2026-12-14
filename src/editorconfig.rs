//! `.editorconfig`, read as ktlint reads it (through ec4j): the files from a source file's directory
//! upward, stopping at one that says `root = true`; in each, the sections whose glob matches the
//! file; nearer files override farther ones, and within a file a later section overrides an
//! earlier one. A property set to `unset` reads as absent (`get`), but stays visible (`raw`): some
//! of ktlint's rules turn themselves off on `indent_size = unset`.
//!
//! Glob syntax (the EditorConfig specification, as ec4j implements it): `*` any characters but
//! `/`, `**` any characters, `?` one character but `/`, `[abc]` / `[!abc]` / `[a-z]`, `{a,b}`
//! (nested), `{n1..n2}` an integer in a range, `\` escapes. A glob without `/` matches the file's
//! name in any directory below the `.editorconfig`; one with `/` is anchored at that directory.
//!
//! Each `.editorconfig` is parsed once per run and kept; the properties of a file are resolved
//! when the file is checked.

use crate::sem::fx::FxMap;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// One parsed `.editorconfig`.
pub struct EcFile {
    pub root: bool,
    sections: Vec<Section>,
    any_anchored: bool,
}

struct Section {
    /// Fast matcher pre-classified from the glob; `None` when the glob could not be read.
    matcher: Option<FastGlob>,
    props: Vec<(String, String)>,
}

/// Fast representation of an EditorConfig glob for common patterns (`*`, `*.ext`, `exact`,
/// `**/dir/**`), falling back to the general [`Glob`] matcher for everything else.
enum FastGlob {
    Always,
    /// Unanchored list of exact filenames and/or `*.suffix` patterns (no `/` in any alt).
    NameSuffixes {
        exact: Vec<Box<str>>,
        suffixes: Vec<Box<str>>,
    },
    /// Anchored `**/dir/**` (matches when `rel` has path component `dir` followed by `/`).
    DirContains {
        mid: Box<str>,
        prefix: Box<str>,
    },
    General(Glob),
}

impl FastGlob {
    fn from_glob(g: Glob) -> FastGlob {
        if !g.anchored {
            if g.alts.iter().any(|a| matches!(a.as_slice(), [Pat::Star] | [Pat::StarStar])) {
                return FastGlob::Always;
            }
            let mut exact = Vec::new();
            let mut suffixes = Vec::new();
            let mut all_simple = true;
            for alt in &g.alts {
                if alt.iter().all(|p| matches!(p, Pat::Lit(_))) {
                    let s: String = alt.iter().filter_map(|p| if let Pat::Lit(c) = p { Some(*c) } else { None }).collect();
                    exact.push(s.into_boxed_str());
                } else if matches!(alt.first(), Some(Pat::Star)) && alt[1..].iter().all(|p| matches!(p, Pat::Lit(_))) {
                    let s: String = alt[1..].iter().filter_map(|p| if let Pat::Lit(c) = p { Some(*c) } else { None }).collect();
                    suffixes.push(s.into_boxed_str());
                } else {
                    all_simple = false;
                    break;
                }
            }
            if all_simple {
                return FastGlob::NameSuffixes { exact, suffixes };
            }
        } else if g.alts.len() == 1 {
            let alt = &g.alts[0];
            // Detect `**/dir/**` (`[StarStar, Lit('/'), Lit(..)+, Lit('/'), StarStar]`).
            if alt.len() >= 5
                && matches!(alt[0], Pat::StarStar)
                && matches!(alt[1], Pat::Lit('/'))
                && matches!(alt[alt.len() - 2], Pat::Lit('/'))
                && matches!(alt[alt.len() - 1], Pat::StarStar)
                && alt[2..alt.len() - 2].iter().all(|p| matches!(p, Pat::Lit(c) if *c != '/'))
            {
                let seg: String = alt[2..alt.len() - 2].iter().filter_map(|p| if let Pat::Lit(c) = p { Some(*c) } else { None }).collect();
                let mid = format!("/{seg}/").into_boxed_str();
                let prefix = format!("{seg}/").into_boxed_str();
                return FastGlob::DirContains { mid, prefix };
            }
        }
        FastGlob::General(g)
    }

    #[inline]
    fn matches(&self, rel: &str, name: &str) -> bool {
        match self {
            FastGlob::Always => true,
            FastGlob::NameSuffixes { exact, suffixes } => {
                suffixes.iter().any(|s| name.ends_with(s.as_ref())) || exact.iter().any(|e| name == e.as_ref())
            }
            FastGlob::DirContains { mid, prefix } => rel.starts_with(prefix.as_ref()) || rel.contains(mid.as_ref()),
            FastGlob::General(g) => g.matches(rel),
        }
    }
}

/// The properties in effect for one file: keys lowercased, values as written (trimmed).
#[derive(Default)]
pub struct Props {
    map: FxMap<Box<str>, Box<str>>,
    pub(crate) ktlint_cache: OnceLock<crate::rules::ktlint::EcCached>,
}

impl Clone for Props {
    fn clone(&self) -> Self {
        Props { map: self.map.clone(), ktlint_cache: OnceLock::new() }
    }
}

impl std::fmt::Debug for Props {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Props").field("map", &self.map).finish()
    }
}

impl PartialEq for Props {
    fn eq(&self, other: &Self) -> bool {
        self.map == other.map
    }
}

impl Props {
    /// A property's value; `None` when absent or `unset`.
    #[inline]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.raw(key).filter(|v| !v.eq_ignore_ascii_case("unset"))
    }

    /// A property's value as written, `unset` included.
    #[inline]
    pub fn raw(&self, key: &str) -> Option<&str> {
        self.map.get(key).map(|v| v.as_ref())
    }

    pub fn set(&mut self, key: &str, value: &str) {
        self.ktlint_cache = OnceLock::new();
        if let Some(slot) = self.map.get_mut(key) {
            *slot = Box::from(value);
        } else {
            self.map.insert(Box::from(key), Box::from(value));
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.map.iter().map(|(k, v)| (k.as_ref(), v.as_ref()))
    }
}

impl EcFile {
    pub fn parse(text: &str) -> EcFile {
        let mut f = EcFile { root: false, sections: Vec::new(), any_anchored: false };
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                let glob = &line[1..line.len() - 1];
                let parsed = Glob::new(glob);
                if parsed.as_ref().is_some_and(|g| g.anchored) {
                    f.any_anchored = true;
                }
                f.sections.push(Section { matcher: parsed.map(FastGlob::from_glob), props: Vec::new() });
                continue;
            }
            let Some(eq) = line.find('=') else { continue };
            let key = line[..eq].trim().to_ascii_lowercase();
            let value = line[eq + 1..].trim().to_string();
            match f.sections.last_mut() {
                Some(s) => s.props.push((key, value)),
                None => {
                    if key == "root" {
                        f.root = value.eq_ignore_ascii_case("true");
                    }
                }
            }
        }
        for s in &mut f.sections {
            apply_defaults(&mut s.props);
        }
        f
    }

    /// Apply this file's sections that match `rel` (the path from this file's directory, with `/`).
    fn apply(&self, rel: &str, props: &mut Props) {
        let name = rel.rsplit('/').next().unwrap_or(rel);
        for s in &self.sections {
            if s.matcher.as_ref().is_some_and(|g| g.matches(rel, name)) {
                for (k, v) in &s.props {
                    props.set(k, v);
                }
            }
        }
    }
}

/// What ec4j adds to a section when it ends (`Section.Builder.applyDefaults`), from the section's
/// own properties alone: `indent_style = tab` without an `indent_size` sets `indent_size = tab`; an
/// `indent_size` other than `tab` without a `tab_width` sets `tab_width` to it; and `indent_size =
/// tab` with a `tab_width` takes the width's value (`unset` too). `tab` is compared as written.
fn apply_defaults(props: &mut Vec<(String, String)>) {
    let last = |props: &[(String, String)], key: &str| props.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    let style = last(props, "indent_style");
    let mut size = last(props, "indent_size");
    let mut width = last(props, "tab_width");
    if style.as_deref() == Some("tab") && size.is_none() {
        size = Some("tab".to_string());
        props.push(("indent_size".to_string(), "tab".to_string()));
    }
    if let Some(s) = size.as_ref().filter(|s| *s != "tab") {
        if width.is_none() {
            width = Some(s.clone());
            props.push(("tab_width".to_string(), s.clone()));
        }
    }
    if size.as_deref() == Some("tab") {
        if let Some(w) = width {
            props.push(("indent_size".to_string(), w));
        }
    }
}

struct ChainEntry {
    id: usize,
    /// Nearest `.editorconfig` first.
    files: Vec<(PathBuf, Arc<EcFile>)>,
    total_sections: usize,
}

/// The `.editorconfig` files of a run, each read once.
#[derive(Default)]
pub struct EditorConfigs {
    files: RwLock<FxMap<PathBuf, Option<Arc<EcFile>>>>,
    /// For each directory, the `.editorconfig` files that apply to what is in it, nearest first.
    chains: RwLock<FxMap<PathBuf, Arc<ChainEntry>>>,
    next_chain_id: AtomicUsize,
    /// Fast cache for chains with <= 64 total sections: `(chain_id, matched_section_mask) -> Arc<Props>`.
    by_mask: RwLock<FxMap<(usize, u64), Arc<Props>>>,
    /// Resolved properties, shared between files that get the same.
    interned: Mutex<Vec<Arc<Props>>>,
}

fn rel_slash<'a>(path: &'a Path, dir: &Path) -> Option<Cow<'a, str>> {
    let rel = path.strip_prefix(dir).ok()?;
    match rel.to_str() {
        Some(s) if !s.contains('\\') => Some(Cow::Borrowed(s)),
        Some(s) => Some(Cow::Owned(s.replace('\\', "/"))),
        None => Some(Cow::Owned(rel.to_string_lossy().replace('\\', "/"))),
    }
}

impl EditorConfigs {
    fn file_in(&self, dir: &Path) -> Option<Arc<EcFile>> {
        if let Some(f) = self.files.read().unwrap().get(dir) {
            return f.clone();
        }
        let parsed = std::fs::read_to_string(dir.join(".editorconfig")).ok().map(|t| Arc::new(EcFile::parse(&t)));
        self.files.write().unwrap().insert(dir.to_path_buf(), parsed.clone());
        parsed
    }

    fn chain(&self, dir: &Path) -> Arc<ChainEntry> {
        if let Some(c) = self.chains.read().unwrap().get(dir) {
            return c.clone();
        }
        let mut files: Vec<(PathBuf, Arc<EcFile>)> = Vec::new();
        let mut at = Some(dir);
        while let Some(d) = at {
            if let Some(f) = self.file_in(d) {
                let root = f.root;
                files.push((d.to_path_buf(), f));
                if root {
                    break;
                }
            }
            at = d.parent();
        }
        let total_sections: usize = files.iter().map(|(_, f)| f.sections.len()).sum();
        let mut w = self.chains.write().unwrap();
        if let Some(c) = w.get(dir) {
            return c.clone();
        }
        // Reuse an existing chain entry if the exact same `(PathBuf, Arc<EcFile>)` chain was
        // already built for a sibling/parent directory (shares `id` in `by_mask`!).
        let existing = w.values().find(|c| {
            c.files.len() == files.len()
                && c.files.iter().zip(&files).all(|((p1, f1), (p2, f2))| p1 == p2 && Arc::ptr_eq(f1, f2))
        }).cloned();
        let entry = existing.unwrap_or_else(|| {
            let id = self.next_chain_id.fetch_add(1, Ordering::Relaxed);
            Arc::new(ChainEntry { id, files, total_sections })
        });
        w.insert(dir.to_path_buf(), entry.clone());
        entry
    }

    fn intern(&self, props: Props) -> Arc<Props> {
        let mut interned = self.interned.lock().unwrap();
        if let Some(p) = interned.iter().find(|p| ***p == props) {
            return p.clone();
        }
        let p = Arc::new(props);
        interned.push(p.clone());
        p
    }

    /// The properties in effect for the file at `path` (absolute).
    pub fn props_for(&self, path: &Path) -> Arc<Props> {
        let Some(dir) = path.parent() else {
            return self.intern(Props::default());
        };
        let chain = self.chain(dir);
        if chain.files.is_empty() {
            let hit = self.by_mask.read().unwrap().get(&(chain.id, 0)).cloned();
            return match hit {
                Some(p) => p,
                None => {
                    let p = self.intern(Props::default());
                    self.by_mask.write().unwrap().insert((chain.id, 0), p.clone());
                    p
                }
            };
        }
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if chain.total_sections <= 64 {
            let mut mask = 0u64;
            let mut bit = 0u32;
            for (d, f) in chain.files.iter().rev() {
                let rel_opt = if f.any_anchored { rel_slash(path, d) } else { Some(Cow::Borrowed(file_name)) };
                let Some(rel) = rel_opt else {
                    bit += f.sections.len() as u32;
                    continue;
                };
                for s in &f.sections {
                    if s.matcher.as_ref().is_some_and(|g| g.matches(&rel, file_name)) {
                        mask |= 1u64 << bit;
                    }
                    bit += 1;
                }
            }
            if let Some(p) = self.by_mask.read().unwrap().get(&(chain.id, mask)) {
                return p.clone();
            }
            let mut props = Props::default();
            let mut b = 0u32;
            for (_, f) in chain.files.iter().rev() {
                for s in &f.sections {
                    if (mask >> b) & 1 != 0 {
                        for (k, v) in &s.props {
                            props.set(k, v);
                        }
                    }
                    b += 1;
                }
            }
            let p = self.intern(props);
            self.by_mask.write().unwrap().insert((chain.id, mask), p.clone());
            return p;
        }
        let mut props = Props::default();
        for (d, f) in chain.files.iter().rev() {
            let Some(rel) = rel_slash(path, d) else { continue };
            f.apply(&rel, &mut props);
        }
        self.intern(props)
    }
}

/// An EditorConfig glob, its `{…}` groups expanded into alternatives once, matched without a
/// regular expression: a glob without `/` against the file's name (equivalent to matching it in
/// any directory), one with `/` against the whole path from the `.editorconfig`'s directory.
pub struct Glob {
    anchored: bool,
    alts: Vec<Vec<Pat>>,
}

#[derive(Clone, Debug, PartialEq)]
enum Pat {
    Lit(char),
    /// `*`: any characters but `/`.
    Star,
    /// `**`: any characters.
    StarStar,
    /// `?`: one character but `/`.
    Any,
    /// `[…]`: (negated, ranges).
    Class(bool, Vec<(char, char)>),
}

impl Glob {
    pub fn new(glob: &str) -> Option<Glob> {
        let anchored = glob.contains('/');
        let body = glob.strip_prefix('/').unwrap_or(glob);
        let chars: Vec<char> = body.chars().collect();
        let mut alts = Vec::new();
        expand(&chars, &mut Vec::new(), &mut alts, 0)?;
        Some(Glob { anchored, alts })
    }

    /// Whether the path (relative to the `.editorconfig`'s directory, with `/`) matches.
    pub fn matches(&self, rel: &str) -> bool {
        let target = if self.anchored { rel } else { rel.rsplit('/').next().unwrap_or(rel) };
        let t: Vec<char> = target.chars().collect();
        self.alts.iter().any(|p| match_at(p, &t))
    }
}

/// Expand `chars` (with `{a,b}` and `{n1..n2}` groups) into plain patterns, appending each to
/// `out` after `prefix`. `None` when a group never closes or there are too many alternatives.
fn expand(chars: &[char], prefix: &mut Vec<Pat>, out: &mut Vec<Vec<Pat>>, depth: usize) -> Option<()> {
    if depth > 16 || out.len() > 10_000 {
        return None;
    }
    let mut i = 0;
    let base = prefix.len();
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' if i + 1 < chars.len() => {
                prefix.push(Pat::Lit(chars[i + 1]));
                i += 2;
                continue;
            }
            '*' => {
                if i + 1 < chars.len() && chars[i + 1] == '*' {
                    prefix.push(Pat::StarStar);
                    i += 2;
                    continue;
                }
                prefix.push(Pat::Star);
            }
            '?' => prefix.push(Pat::Any),
            '[' => {
                // A class runs to the next unescaped `]`; one that holds a `/` or never closes is
                // literal text.
                let mut j = i + 1;
                let neg = j < chars.len() && (chars[j] == '!' || chars[j] == '^');
                if neg {
                    j += 1;
                }
                let mut items: Vec<char> = Vec::new();
                let mut closed = false;
                while j < chars.len() {
                    match chars[j] {
                        ']' if !items.is_empty() => {
                            closed = true;
                            break;
                        }
                        '/' => break,
                        '\\' if j + 1 < chars.len() => {
                            items.push(chars[j + 1]);
                            j += 1;
                        }
                        ch => items.push(ch),
                    }
                    j += 1;
                }
                if closed {
                    let mut ranges = Vec::new();
                    let mut k = 0;
                    while k < items.len() {
                        if k + 2 < items.len() && items[k + 1] == '-' {
                            ranges.push((items[k], items[k + 2]));
                            k += 3;
                        } else {
                            ranges.push((items[k], items[k]));
                            k += 1;
                        }
                    }
                    prefix.push(Pat::Class(neg, ranges));
                    i = j + 1;
                    continue;
                }
                prefix.push(Pat::Lit('['));
            }
            '{' => {
                // The matching `}` at this level, and the top-level commas inside.
                let mut d = 0;
                let mut close = None;
                let mut commas = Vec::new();
                let mut k = i + 1;
                while k < chars.len() {
                    match chars[k] {
                        '\\' => k += 1,
                        '{' => d += 1,
                        '}' if d == 0 => {
                            close = Some(k);
                            break;
                        }
                        '}' => d -= 1,
                        ',' if d == 0 => commas.push(k),
                        _ => {}
                    }
                    k += 1;
                }
                let close = close?;
                let inner: String = chars[i + 1..close].iter().collect();
                let rest = &chars[close + 1..];
                if let Some((a, b)) = inner.split_once("..") {
                    if let (Ok(a), Ok(b)) = (a.parse::<i64>(), b.parse::<i64>()) {
                        let (lo, hi) = (a.min(b), a.max(b));
                        if hi - lo > 1000 {
                            return None;
                        }
                        for n in lo..=hi {
                            let mut p = prefix.clone();
                            p.extend(n.to_string().chars().map(Pat::Lit));
                            expand(rest, &mut p, out, depth + 1)?;
                        }
                        prefix.truncate(base);
                        return Some(());
                    }
                }
                if commas.is_empty() {
                    // `{single}` is literal.
                    prefix.push(Pat::Lit('{'));
                    i += 1;
                    continue;
                }
                let mut bounds = vec![i];
                bounds.extend(&commas);
                bounds.push(close);
                for w in bounds.windows(2) {
                    let mut alt: Vec<char> = chars[w[0] + 1..w[1]].to_vec();
                    alt.extend_from_slice(rest);
                    let mut p = prefix.clone();
                    expand(&alt, &mut p, out, depth + 1)?;
                }
                prefix.truncate(base);
                return Some(());
            }
            c => prefix.push(Pat::Lit(c)),
        }
        i += 1;
    }
    out.push(prefix.clone());
    prefix.truncate(base);
    Some(())
}

/// A plain pattern against the whole of `t`.
fn match_at(p: &[Pat], t: &[char]) -> bool {
    match p.first() {
        None => t.is_empty(),
        Some(Pat::Lit(c)) => t.first() == Some(c) && match_at(&p[1..], &t[1..]),
        Some(Pat::Any) => t.first().is_some_and(|&c| c != '/') && match_at(&p[1..], &t[1..]),
        Some(Pat::Class(neg, ranges)) => {
            t.first().is_some_and(|&c| c != '/' && ranges.iter().any(|&(a, b)| a <= c && c <= b) != *neg) && match_at(&p[1..], &t[1..])
        }
        Some(Pat::Star) => {
            let mut k = 0;
            loop {
                if match_at(&p[1..], &t[k..]) {
                    return true;
                }
                if k == t.len() || t[k] == '/' {
                    return false;
                }
                k += 1;
            }
        }
        Some(Pat::StarStar) => (0..=t.len()).any(|k| match_at(&p[1..], &t[k..])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(glob: &str, path: &str) -> bool {
        Glob::new(glob).is_some_and(|g| g.matches(path))
    }

    #[test]
    fn globs() {
        assert!(m("*", "a/b/C.kt"));
        assert!(m("*.{kt,kts}", "src/main/A.kt"));
        assert!(m("*.{kt,kts}", "build.gradle.kts"));
        assert!(!m("*.{kt,kts}", "A.java"));
        assert!(m("src/**/*.kt", "src/main/kotlin/A.kt"));
        assert!(!m("src/*.kt", "src/main/A.kt"));
        assert!(m("/src/*.kt", "src/A.kt"));
        assert!(m("**/test/**.kt", "app/src/test/x/A.kt"));
        assert!(m("[ab].kt", "x/a.kt"));
        assert!(!m("[!ab].kt", "x/a.kt"));
        assert!(m("file{1..3}.kt", "file2.kt"));
        assert!(!m("file{1..3}.kt", "file4.kt"));
        assert!(m("{a,{b,c}}.kt", "c.kt"));
        assert!(m("{single}.kt", "{single}.kt"));
        assert!(m("{*.gradle.kts,*.kt,*.kts,*.main.kts}", "app/build.gradle.kts"));
        assert!(m("**/generated/**", "a/generated/b/C.kt"));
        assert!(!m("**/generated/**", "a/gen/C.kt"));
        assert!(m("{a,b}{1..2}.kt", "b2.kt"));
        assert!(m("[a-c]?.kt", "bx.kt"));
        assert!(!m("[a-c]?.kt", "dx.kt"));
    }

    #[test]
    fn a_section_s_indent_defaults() {
        let of = |text: &str| {
            let mut p = Props::default();
            EcFile::parse(text).apply("A.kt", &mut p);
            (p.raw("indent_size").map(str::to_string), p.raw("tab_width").map(str::to_string))
        };
        let s = |a: &str, b: &str| (Some(a.to_string()), Some(b.to_string()));
        assert_eq!(of("[*]\nindent_size = tab\ntab_width = 2\n"), s("2", "2"));
        assert_eq!(of("[*]\ntab_width = unset\nindent_size = tab\n"), s("unset", "unset"));
        assert_eq!(of("[*]\nindent_size = TAB\ntab_width = 2\n"), s("TAB", "2"));
        assert_eq!(of("[*]\nindent_size = 3\n"), s("3", "3"));
        // Each section by itself: the width of another section does not count, and a tab style
        // sets the size over an earlier section's.
        assert_eq!(of("[*]\ntab_width = 2\n[*.kt]\nindent_size = tab\n"), s("tab", "2"));
        assert_eq!(of("[*]\nindent_size = unset\n[*.kt]\nindent_style = tab\n"), s("tab", "unset"));
        assert_eq!(of("[*]\nindent_style = tab\nindent_size = unset\n"), s("unset", "unset"));
    }

    #[test]
    fn sections_and_precedence() {
        let f = EcFile::parse("root = true\n[*]\nindent_size = 2\nmax_line_length = 80\n[*.kt]\nindent_size = 4\nmax_line_length = unset\n");
        assert!(f.root);
        let mut p = Props::default();
        f.apply("a/B.kt", &mut p);
        assert_eq!(p.get("indent_size"), Some("4"));
        assert_eq!(p.get("max_line_length"), None);
        assert_eq!(p.raw("max_line_length"), Some("unset"));
    }
}
