//! Gradle version catalogs: `gradle/*.versions.toml`.
//!
//! A catalog names versions (`[versions]`), libraries (`[libraries]`), plugins (`[plugins]`) and
//! groups of libraries (`[bundles]`); a build script then says `libs.androidx.core` for the
//! alias `androidx-core`. This reads all of Gradle's forms:
//!
//! ```toml
//! [versions]
//! agp = "8.7.0"
//! guava = { strictly = "[30, 32[", prefer = "31.1" }   # rich: require, strictly, prefer,
//!                                                      # reject, rejectAll; "1.0!!" is strictly
//! [libraries]
//! a = "g:n:1.0"
//! b = { module = "g:n", version.ref = "agp" }
//! c = { group = "g", name = "n", version = "1.0" }     # no version: a platform (BOM) gives it
//! [libraries.d]                                        # TOML's other spellings read the same
//! module = "g:n"
//! [plugins]
//! application = { id = "com.android.application", version.ref = "agp" }
//! jvm = "org.jetbrains.kotlin.jvm:2.0.0"
//! [bundles]
//! both = ["a", "b"]
//! ```
//!
//! Each entry keeps where it is written, for the checks that report on the catalog itself. What
//! is not understood (a malformed line, an entry without the parts it needs) is left out, never
//! guessed; Gradle itself rejects such a catalog.
//!
//! Checks over the whole project get the catalogs from `Project::version_catalogs`.

use std::collections::HashMap;
use std::path::Path;

/// Line and column in the catalog, both from 1; the column counts characters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

#[derive(Debug, Default)]
pub struct Catalog {
    /// The accessor the build scripts use: the file's name without `.versions.toml` (`libs`).
    pub name: String,
    /// The file, relative to the project root.
    pub path: String,
    pub versions: Vec<VersionEntry>,
    pub libraries: Vec<Library>,
    pub plugins: Vec<Plugin>,
    pub bundles: Vec<Bundle>,
    /// Whether every line of the file was read, and it has no array of tables (`[[x]]`): what lint's
    /// own, forgiving TOML parser makes of the rest is not known.
    pub plain: bool,
    /// The sections (`libraries`, `versions`, …) not written as `[section]` and one `alias = value`
    /// per alias: a `[section.alias]` table, a dotted key (`alias.module = …`, `section.alias = …`)
    /// or an alias given twice. lint's TOML parser reads those otherwise than Gradle does: each
    /// `[libraries.x]` header replaces the whole `libraries` table, `alias.version.ref = …` replaces
    /// the alias's table (`DefaultLintTomlParser.TomlMapValue.ensure`).
    pub irregular: Vec<String>,
    /// The file's text, as `read_all` read it (empty after `parse`).
    pub text: String,
}

/// A version constraint, as Gradle's rich versions state it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Version {
    pub require: Option<String>,
    pub strictly: Option<String>,
    pub prefer: Option<String>,
    pub reject: Vec<String>,
    pub reject_all: bool,
    /// Where its value is written.
    pub at: Pos,
}

impl Version {
    /// The one version the constraint names: what it requires, strictly or not; where that is a
    /// range or nothing, what it prefers.
    pub fn named(&self) -> Option<&str> {
        let bound = self.strictly.as_deref().or(self.require.as_deref());
        match (bound, self.prefer.as_deref()) {
            (Some(b), Some(p)) if is_range(b) => Some(p),
            (Some(b), _) => Some(b),
            (None, p) => p,
        }
    }
}

fn is_range(v: &str) -> bool {
    v.starts_with(['[', ']', '(']) || v.ends_with('+')
}

#[derive(Debug, PartialEq)]
pub struct VersionEntry {
    /// As written (`androidx-core`).
    pub alias: String,
    pub at: Pos,
    pub version: Version,
    /// For an entry that is a string, that string as written, and the byte offset of its opening
    /// quote, where lint places it. `None` where lint may read the section otherwise than Gradle
    /// does (see `LintEntry`).
    pub lint: Option<(usize, String)>,
}

/// How a library or plugin states its version.
#[derive(Debug, PartialEq)]
pub enum VersionDecl {
    /// In place.
    Literal(Version),
    /// `version.ref = "x"`: the `[versions]` entry of that name.
    Ref { name: String, at: Pos },
}

#[derive(Debug, PartialEq)]
pub struct Library {
    pub alias: String,
    pub at: Pos,
    pub group: String,
    pub name: String,
    /// `None` when a platform is to give the version.
    pub version: Option<VersionDecl>,
    /// Where lint places the entry: see `LintEntry`.
    pub lint: Option<LintEntry>,
}

#[derive(Debug, PartialEq)]
pub struct Plugin {
    pub alias: String,
    pub at: Pos,
    pub id: String,
    pub version: Option<VersionDecl>,
    /// Where lint places the entry: see `LintEntry`.
    pub lint: Option<LintEntry>,
}

/// A `[libraries]` or `[plugins]` entry as lint reads it (`Lint.getLibraryFromTomlEntry`,
/// `getPluginFromTomlEntry` of lint-checks' `TomlUtilities.kt`): only for an entry written as one
/// `alias = value` under its section's own header, in a file read whole (`Catalog::plain`) and a
/// section lint reads as Gradle does (not in `Catalog::irregular`).
#[derive(Debug, PartialEq)]
pub struct LintEntry {
    /// The byte offset of the entry's value, where lint locates it: the opening quote of a string,
    /// or just after the `{` of an inline table.
    pub value_at: usize,
    /// lint's coordinate for the entry, when greenlight can tell it: a string as written, trimmed
    /// (`g:n:v`, `id:v`); for an inline table, `module` (or `group:name`) or `id`, then `:` and
    /// its version, all trimmed. The version is `version`, or the `[versions]` entry `version.ref`
    /// names exactly, or for a rich version (in place or named) its first value. `None` where lint
    /// has none (no version) or greenlight cannot say which.
    pub coordinate: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Bundle {
    pub alias: String,
    pub at: Pos,
    /// Library aliases, as written.
    pub libraries: Vec<String>,
}

/// Whether an alias and an accessor (or two aliases) name the same entry: Gradle's accessors
/// turn `-`, `_` and `.` into `.` (`androidx-core_ktx` is `libs.androidx.core.ktx`).
pub fn same_alias(a: &str, b: &str) -> bool {
    let normal = |c: u8| if c == b'-' || c == b'_' { b'.' } else { c };
    a.len() == b.len() && a.bytes().map(normal).eq(b.bytes().map(normal))
}

impl Catalog {
    /// Every `gradle/*.versions.toml` of the project at `root`, in name order.
    pub fn read_all(root: &Path) -> Vec<Catalog> {
        let Ok(dir) = std::fs::read_dir(root.join("gradle")) else { return Vec::new() };
        let mut files: Vec<String> = dir.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.ends_with(".versions.toml")).collect();
        files.sort();
        files
            .iter()
            .filter_map(|file| {
                let text = std::fs::read_to_string(root.join("gradle").join(file)).ok()?;
                let mut c = Catalog::parse(&text);
                c.name = file.trim_end_matches(".versions.toml").to_string();
                c.path = format!("gradle/{file}");
                c.text = text;
                Some(c)
            })
            .collect()
    }

    /// Read a catalog's text; `name` and `path` are left empty.
    pub fn parse(text: &str) -> Catalog {
        let (entries, shape) = entries(text);
        let mut c = Catalog { plain: shape.plain, irregular: shape.irregular, ..Catalog::default() };
        let regular = |section: &str| !c.irregular.iter().any(|s| s == section);
        // How lint reads the entries (`LintEntry`): only for a section the checks read so, in a
        // file read whole.
        let (lint_libraries, lint_plugins) = (c.plain && regular("libraries"), c.plain && regular("plugins"));
        // What lint takes for each `[versions]` entry (`getVersion`), by its exact alias: its
        // string, or the first value of its table; `None` for anything else. Only when lint reads
        // the section as Gradle does. An alias is one entry: `entries` gathers what it is given.
        let lint_versions: Option<HashMap<&str, Option<&str>>> = ((lint_libraries || lint_plugins) && regular("versions")).then(|| {
            entries
                .iter()
                .filter(|e| e.section == "versions")
                .map(|e| {
                    let first = match e.fields.first() {
                        Some((name, Value::Str(s), _)) if !name.contains('.') => Some(s.as_str()),
                        _ => None,
                    };
                    (e.alias.as_str(), first)
                })
                .collect()
        });
        let lint_entry = |e: &Entry, plugin: bool| -> Option<LintEntry> {
            if !(if plugin { lint_plugins } else { lint_libraries }) {
                return None;
            }
            let value_at = e.value_at?;
            Some(LintEntry { value_at, coordinate: lint_coordinate(e, plugin, lint_versions.as_ref()) })
        };
        let plain_versions = c.plain && regular("versions");
        for e in &entries {
            match e.section.as_str() {
                "versions" => {
                    let at = e.at;
                    let version = match e.field("") {
                        Some((Value::Str(s), p)) => Some(version_string(s, *p)),
                        _ => rich_version(e, ""),
                    };
                    let lint = match e.field("") {
                        Some((Value::Str(s), _)) if plain_versions => e.value_at.map(|at| (at, s.clone())),
                        _ => None,
                    };
                    if let Some(version) = version {
                        c.versions.push(VersionEntry { alias: e.alias.clone(), at, version, lint });
                    }
                }
                "libraries" => {
                    if let Some((Value::Str(s), p)) = e.field("") {
                        // `group:name` or `group:name:version`.
                        let mut parts = s.splitn(3, ':');
                        let (Some(group), Some(name)) = (parts.next(), parts.next()) else { continue };
                        let version = parts.next().map(|v| VersionDecl::Literal(version_string(v, *p)));
                        c.libraries.push(Library { group: group.into(), name: name.into(), version, at: e.at, alias: e.alias.clone(), lint: lint_entry(e, false) });
                        continue;
                    }
                    let module = match e.str("module") {
                        Some(m) => m.split_once(':').map(|(g, n)| (g.to_string(), n.to_string())),
                        None => e.str("group").zip(e.str("name")).map(|(g, n)| (g.to_string(), n.to_string())),
                    };
                    let Some((group, name)) = module else { continue };
                    let version = declared_version(e);
                    c.libraries.push(Library { group, name, version, at: e.at, alias: e.alias.clone(), lint: lint_entry(e, false) });
                }
                "plugins" => {
                    if let Some((Value::Str(s), p)) = e.field("") {
                        let (id, version) = match s.split_once(':') {
                            Some((id, v)) => (id.to_string(), Some(VersionDecl::Literal(version_string(v, *p)))),
                            None => (s.clone(), None),
                        };
                        c.plugins.push(Plugin { id, version, at: e.at, alias: e.alias.clone(), lint: lint_entry(e, true) });
                        continue;
                    }
                    let Some(id) = e.str("id").map(str::to_string) else { continue };
                    let version = declared_version(e);
                    c.plugins.push(Plugin { id, version, at: e.at, alias: e.alias.clone(), lint: lint_entry(e, true) });
                }
                "bundles" => {
                    if let Some((Value::List(l), _)) = e.field("") {
                        let libraries = l.clone();
                        c.bundles.push(Bundle { libraries, at: e.at, alias: e.alias.clone() });
                    }
                }
                // `[metadata]` and anything newer.
                _ => {}
            }
        }
        c
    }

    pub fn version(&self, alias: &str) -> Option<&VersionEntry> {
        self.versions.iter().find(|e| same_alias(&e.alias, alias))
    }

    pub fn library(&self, alias: &str) -> Option<&Library> {
        self.libraries.iter().find(|e| same_alias(&e.alias, alias))
    }

    pub fn plugin(&self, alias: &str) -> Option<&Plugin> {
        self.plugins.iter().find(|e| same_alias(&e.alias, alias))
    }

    pub fn bundle(&self, alias: &str) -> Option<&Bundle> {
        self.bundles.iter().find(|e| same_alias(&e.alias, alias))
    }

    /// The first library of `group:name`.
    pub fn library_of(&self, group: &str, name: &str) -> Option<&Library> {
        self.libraries.iter().find(|l| l.group == group && l.name == name)
    }

    /// The constraint a declaration stands for, following a `version.ref`.
    pub fn resolve<'a>(&'a self, decl: &'a VersionDecl) -> Option<&'a Version> {
        match decl {
            VersionDecl::Literal(v) => Some(v),
            VersionDecl::Ref { name, .. } => self.version(name).map(|e| &e.version),
        }
    }
}

/// A version written as a string: `1.0` requires it, `1.0!!` strictly, and
/// `[1.0, 2.0[!!1.5` strictly the range, preferring `1.5`.
fn version_string(s: &str, at: Pos) -> Version {
    let some = |s: &str| (!s.is_empty()).then(|| s.to_string());
    match s.split_once("!!") {
        Some((strictly, prefer)) => Version { strictly: some(strictly), prefer: some(prefer), at, ..Version::default() },
        None => Version { require: some(s), at, ..Version::default() },
    }
}

/// The rich version in the fields under `prefix` (`""` or `version.`), if there is one.
fn rich_version(e: &Entry, prefix: &str) -> Option<Version> {
    let mut v = Version::default();
    let mut found = false;
    for (field, value, at) in &e.fields {
        let Some(key) = field.strip_prefix(prefix) else { continue };
        match (key, value) {
            ("require", Value::Str(s)) => v.require = Some(s.clone()),
            ("strictly", Value::Str(s)) => v.strictly = Some(s.clone()),
            ("prefer", Value::Str(s)) => v.prefer = Some(s.clone()),
            ("reject", Value::List(l)) => v.reject = l.clone(),
            ("reject", Value::Str(s)) => v.reject = vec![s.clone()],
            ("rejectAll", Value::Other(s)) => v.reject_all = s == "true",
            _ => continue,
        }
        if !found {
            v.at = *at;
            found = true;
        }
    }
    found.then_some(v)
}

/// A library's or plugin's `version`, `version.ref` or `version = { … }`.
fn declared_version(e: &Entry) -> Option<VersionDecl> {
    if let Some((Value::Str(s), at)) = e.field("version.ref") {
        return Some(VersionDecl::Ref { name: s.clone(), at: *at });
    }
    match e.field("version") {
        Some((Value::Str(s), at)) => Some(VersionDecl::Literal(version_string(s, *at))),
        _ => rich_version(e, "version.").map(VersionDecl::Literal),
    }
}

/// `getLibraryFromTomlEntry` / `getPluginFromTomlEntry`: the coordinate lint reads from an entry
/// (see `LintEntry::coordinate`). `versions` is what lint takes for each `[versions]` entry, by its
/// exact alias (`None` when lint would not read the section as Gradle does).
fn lint_coordinate(e: &Entry, plugin: bool, versions: Option<&HashMap<&str, Option<&str>>>) -> Option<String> {
    if let Some((value, _)) = e.field("") {
        return match value {
            Value::Str(s) => Some(s.trim().to_string()),
            _ => None,
        };
    }
    // A key given twice in one table: lint keeps the last, Gradle refuses the catalog.
    if e.fields.iter().enumerate().any(|(i, f)| e.fields[..i].iter().any(|g| g.0 == f.0)) {
        return None;
    }
    // The first field below `name` (`version.ref` below `version`).
    let under = |name: &str| e.fields.iter().find(|f| f.0.strip_prefix(name).is_some_and(|r| r.starts_with('.')));
    // `getVersion`: `version` itself, or the table it is.
    let version = match e.field("version") {
        Some((Value::Str(v), _)) if under("version").is_none() => v.as_str(),
        Some(_) => return None,
        None => match e.field("version.ref") {
            Some((Value::Str(name), _)) => {
                let name = name.trim();
                // lint looks a dotted name up as a path of tables.
                if name.contains('.') {
                    return None;
                }
                (*versions?.get(name)?)?
            }
            Some(_) => return None,
            // A rich version in place: its first value.
            None => match under("version") {
                Some((field, Value::Str(v), _)) if !field["version.".len()..].contains('.') => v.as_str(),
                _ => return None,
            },
        },
    };
    let version = version.trim();
    let str_of = |name: &str| match e.field(name) {
        Some((Value::Str(s), _)) if under(name).is_none() => Some(s.trim()),
        _ => None,
    };
    Some(if plugin {
        format!("{}:{version}", str_of("id")?)
    } else if e.field("module").is_some() {
        format!("{}:{version}", str_of("module")?)
    } else {
        format!("{}:{}:{version}", str_of("group")?, str_of("name")?)
    })
}

// --- as much TOML as a catalog uses ----------------------------------------------------------

#[derive(Debug, Clone)]
enum Value {
    Str(String),
    /// The strings of an array.
    List(Vec<String>),
    /// A bare scalar (`true`, a number).
    Other(String),
}

/// All that is said about one alias of one section.
struct Entry {
    section: String,
    alias: String,
    at: Pos,
    /// For an entry written as one `alias = value` under `[section]`: the byte offset of its value,
    /// just after the `{` of an inline table.
    value_at: Option<usize>,
    /// Dotted names below the alias (`""` when the alias itself has the value), with values and
    /// where each is written. Inline tables are flattened into them.
    fields: Vec<(String, Value, Pos)>,
}

impl Entry {
    fn field(&self, name: &str) -> Option<(&Value, &Pos)> {
        self.fields.iter().find(|f| f.0 == name).map(|f| (&f.1, &f.2))
    }

    fn str(&self, name: &str) -> Option<&str> {
        match self.field(name) {
            Some((Value::Str(s), _)) => Some(s),
            _ => None,
        }
    }
}

/// How the document is written, beyond its entries: `Catalog::plain` and `Catalog::irregular`.
struct Shape {
    plain: bool,
    irregular: Vec<String>,
}

/// The document's entries, in the order their aliases first appear.
fn entries(text: &str) -> (Vec<Entry>, Shape) {
    let mut p = Toml { text, i: 0, line: 1, line_start: 0, found: Vec::new(), numeric_key: false };
    let mut shape = Shape { plain: true, irregular: Vec::new() };
    let irregular = |shape: &mut Shape, section: &str| {
        if !shape.irregular.iter().any(|s| s == section) {
            shape.irregular.push(section.to_string());
        }
    };
    // The entries written as one `alias = value` under `[section]`: where each value starts.
    let mut plain_values: HashMap<(String, String), usize> = HashMap::new();
    let mut table: Vec<String> = Vec::new();
    loop {
        p.skip_blank();
        p.numeric_key = false;
        let Some(c) = p.peek() else { break };
        if c == b'[' {
            p.i += 1;
            // An array of tables (`[[x]]`) is nothing a catalog has: its keys are dropped.
            let array = p.eat(b'[');
            p.skip_space();
            let header = p.key();
            p.skip_space();
            table = match header {
                Some(h) if p.eat(b']') && !array => h,
                _ => {
                    shape.plain = false;
                    vec![String::new()]
                }
            };
            if table.len() > 1 || p.numeric_key {
                irregular(&mut shape, &table[0]);
            }
            p.skip_line();
            continue;
        }
        let at = p.pos();
        let Some(key) = p.key() else {
            shape.plain = false;
            p.skip_line();
            continue;
        };
        p.skip_space();
        if !p.eat(b'=') {
            shape.plain = false;
            p.skip_line();
            continue;
        }
        p.skip_space();
        let value_at = p.i + usize::from(p.peek() == Some(b'{'));
        let one_key = key.len() == 1;
        let mut path = table.clone();
        path.extend(key);
        let before = p.found.len();
        let parsed = p.value(&path, at, 0).is_some();
        // A key lint splits (`-lib`), here or in an inline table: the section is not Gradle's to it.
        if p.numeric_key {
            irregular(&mut shape, &path[0]);
        }
        if !parsed {
            p.found.truncate(before);
            shape.plain = false;
        } else if let [section, alias, ..] = path.as_slice() {
            if table.len() == 1 && one_key {
                if plain_values.insert((section.clone(), alias.clone()), value_at).is_some() {
                    irregular(&mut shape, section);
                }
            } else {
                irregular(&mut shape, section);
            }
        }
        p.skip_line();
    }
    let mut out: Vec<Entry> = Vec::new();
    let mut index: HashMap<(String, String), usize> = HashMap::new();
    for (path, value, key_at, value_at) in p.found {
        let mut parts = path.into_iter();
        let (Some(section), Some(alias)) = (parts.next(), parts.next()) else { continue };
        let mut rest: Vec<String> = parts.collect();
        let field = if rest.len() == 1 { rest.pop().unwrap_or_default() } else { rest.join(".") };
        let key = (section, alias);
        let i = match index.get(&key) {
            Some(&i) => i,
            None => {
                let value_at = plain_values.get(&key).copied();
                out.push(Entry { section: key.0.clone(), alias: key.1.clone(), at: key_at, value_at, fields: Vec::new() });
                index.insert(key, out.len() - 1);
                out.len() - 1
            }
        };
        out[i].fields.push((field, value, value_at));
    }
    (out, shape)
}

struct Toml<'a> {
    text: &'a str,
    i: usize,
    line: u32,
    line_start: usize,
    /// Every value: its full dotted path, itself, and where its key and it are.
    found: Vec<(Vec<String>, Value, Pos, Pos)>,
    /// A bare key lint reads otherwise was seen (see `key`): `entries` resets it per line.
    numeric_key: bool,
}

/// `isNumberOrDateLiteralChar` of lint's `DefaultLintTomlParser`.
fn lint_number_char(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '.' | '+' | '-' | '_' | 'o' | 'x' | 'a'..='f' | 'A'..='F' | ':' | 'T' | 'Z')
}

impl Toml<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.i).copied()
    }

    fn rest(&self) -> &str {
        &self.text[self.i..]
    }

    fn eat(&mut self, c: u8) -> bool {
        let is = self.peek() == Some(c);
        if is {
            self.i += 1;
        }
        is
    }

    fn pos(&self) -> Pos {
        Pos { line: self.line, col: self.text[self.line_start..self.i].chars().count() as u32 + 1 }
    }

    fn newline(&mut self) {
        self.i += 1;
        self.line += 1;
        self.line_start = self.i;
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r')) {
            self.i += 1;
        }
    }

    /// White space, line ends and comments.
    fn skip_blank(&mut self) {
        loop {
            self.skip_space();
            match self.peek() {
                Some(b'\n') => self.newline(),
                Some(b'#') => self.i += self.rest().find('\n').unwrap_or(self.rest().len()),
                _ => return,
            }
        }
    }

    /// Past the end of the line.
    fn skip_line(&mut self) {
        match self.rest().find('\n') {
            Some(n) => {
                self.i += n;
                self.newline();
            }
            None => self.i = self.text.len(),
        }
    }

    /// A key, dotted or not: bare and quoted parts.
    fn key(&mut self) -> Option<Vec<String>> {
        let mut parts = Vec::new();
        loop {
            self.skip_space();
            match self.peek() {
                Some(b'"' | b'\'') => parts.push(self.string()?),
                _ => {
                    let n = self.rest().bytes().take_while(|&c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_').count();
                    if n == 0 {
                        return None;
                    }
                    let bare = self.rest()[..n].to_string();
                    // lint's parser reads a bare key that starts like a number as one, up to the
                    // first character no number or date has: `-lib` is `-` and `lib` to it.
                    if bare.starts_with(|c: char| c == '-' || c.is_ascii_digit()) && !bare.chars().all(lint_number_char) {
                        self.numeric_key = true;
                    }
                    parts.push(bare);
                    self.i += n;
                }
            }
            self.skip_space();
            if !self.eat(b'.') {
                return Some(parts);
            }
        }
    }

    /// A string in any of TOML's four forms.
    fn string(&mut self) -> Option<String> {
        let quote = self.peek()? as char;
        let triple: String = [quote; 3].iter().collect();
        let long = self.rest().starts_with(&triple);
        self.i += if long { 3 } else { 1 };
        // A line end right after the opening quotes is not part of the string.
        if long {
            self.eat(b'\r');
            if self.peek() == Some(b'\n') {
                self.newline();
            }
        }
        let mut out = String::new();
        loop {
            if long && self.rest().starts_with(&triple) {
                self.i += 3;
                return Some(out);
            }
            let c = self.rest().chars().next()?;
            if !long && c == quote {
                self.i += 1;
                return Some(out);
            }
            if c == '\n' {
                if !long {
                    return None;
                }
                out.push(c);
                self.newline();
                continue;
            }
            self.i += c.len_utf8();
            if c == '\\' && quote == '"' {
                let e = self.rest().chars().next()?;
                if e == '\n' || e == '\r' {
                    // A line ending backslash: the white space up to the next word goes.
                    while let Some(w) = self.peek().filter(|w| w.is_ascii_whitespace()) {
                        if w == b'\n' {
                            self.newline();
                        } else {
                            self.i += 1;
                        }
                    }
                    continue;
                }
                self.i += e.len_utf8();
                match e {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'u' | 'U' => {
                        let n = if e == 'u' { 4 } else { 8 };
                        let hex = self.rest().get(..n)?;
                        out.push(char::from_u32(u32::from_str_radix(hex, 16).ok()?)?);
                        self.i += n;
                    }
                    other => out.push(other),
                }
                continue;
            }
            out.push(c);
        }
    }

    /// The value of `path`; `None` if it cannot be read.
    fn value(&mut self, path: &[String], key_at: Pos, depth: u32) -> Option<()> {
        self.skip_space();
        let at = self.pos();
        match self.peek()? {
            b'"' | b'\'' => {
                let s = self.string()?;
                self.found.push((path.to_vec(), Value::Str(s), key_at, at));
            }
            b'[' => {
                self.i += 1;
                let mut items = Vec::new();
                loop {
                    self.skip_blank();
                    if self.eat(b']') {
                        break;
                    }
                    match self.peek()? {
                        b'"' | b'\'' => items.push(self.string()?),
                        _ => return None,
                    }
                    self.skip_blank();
                    if !self.eat(b',') && self.peek() != Some(b']') {
                        return None;
                    }
                }
                self.found.push((path.to_vec(), Value::List(items), key_at, at));
            }
            b'{' => {
                if depth > 8 {
                    return None;
                }
                self.i += 1;
                loop {
                    self.skip_blank();
                    if self.eat(b'}') {
                        break;
                    }
                    let mut inner = path.to_vec();
                    inner.extend(self.key()?);
                    self.skip_space();
                    if !self.eat(b'=') {
                        return None;
                    }
                    self.value(&inner, key_at, depth + 1)?;
                    self.skip_blank();
                    if !self.eat(b',') && self.peek() != Some(b'}') {
                        return None;
                    }
                }
            }
            _ => {
                let n = self.rest().find([',', '}', ']', '#', '\n']).unwrap_or(self.rest().len());
                let word = self.rest()[..n].trim().to_string();
                if word.is_empty() {
                    return None;
                }
                self.i += n;
                self.found.push((path.to_vec(), Value::Other(word), key_at, at));
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOG: &str = r#"# A catalog
[versions]
agp = "8.7.0"   # the plugin
android-minSdk = "24"
guava = { strictly = "[30, 32[", prefer = "31.1-jre" }
strict = "1.0!!"
ranged = "[1.0,2.0[!!1.5"
no-three = { require = "2.0", reject = ["3.0", "3.1"] }
none = { rejectAll = true }

[libraries]
short = "com.example:short:1.2"
bare = "com.example:bare"
with-ref = { module = "com.example:with-ref", version.ref = "agp" }
parts = { group = "com.example", name = "parts", version = "3" }
nested = { module = "com.example:nested", version = { ref = "guava" } }
rich = { module = "com.example:rich", version = { strictly = "1", prefer = "1.1" } }
from-bom = { module = "com.example:from-bom" }
"quoted_one" = { module = 'com.example:quoted', version.ref = 'android.minSdk' }
broken = { module = }
no-module = { version = "1" }

[libraries.tabled]
module = "com.example:tabled"
version.ref = "agp"

[bundles]
two = ["short", "with-ref"]
many = [
    "short", # one
    "parts",
]

[plugins]
android-application = { id = "com.android.application", version.ref = "agp" }
kotlin_jvm = "org.jetbrains.kotlin.jvm:2.0.0"
bare = { id = "java-library" }
"#;

    fn named<'a>(c: &'a Catalog, alias: &str) -> Option<&'a str> {
        c.library(alias)?.version.as_ref().and_then(|v| c.resolve(v)).and_then(Version::named)
    }

    #[test]
    fn versions_plain_and_rich() {
        let c = Catalog::parse(CATALOG);
        let v = |a: &str| c.version(a).unwrap().version.clone();
        assert_eq!(v("agp").require.as_deref(), Some("8.7.0"));
        assert_eq!(v("agp").at, Pos { line: 3, col: 7 });
        assert_eq!(c.version("agp").unwrap().at, Pos { line: 3, col: 1 });
        assert_eq!(c.version("android.minSdk").unwrap().alias, "android-minSdk");
        assert_eq!((v("guava").strictly.as_deref(), v("guava").prefer.as_deref()), (Some("[30, 32["), Some("31.1-jre")));
        assert_eq!(v("guava").named(), Some("31.1-jre"));
        assert_eq!((v("strict").strictly.as_deref(), v("strict").require.as_deref()), (Some("1.0"), None));
        assert_eq!((v("ranged").strictly.as_deref(), v("ranged").named()), (Some("[1.0,2.0["), Some("1.5")));
        assert_eq!((v("no-three").named(), v("no-three").reject.len()), (Some("2.0"), 2));
        assert!(v("none").reject_all && v("none").named().is_none());
    }

    #[test]
    fn libraries_in_every_form() {
        let c = Catalog::parse(CATALOG);
        let aliases: Vec<&str> = c.libraries.iter().map(|l| l.alias.as_str()).collect();
        assert_eq!(aliases, ["short", "bare", "with-ref", "parts", "nested", "rich", "from-bom", "quoted_one", "tabled"]);
        for l in &c.libraries {
            assert_eq!(l.group, "com.example", "{}", l.alias);
        }
        assert_eq!(named(&c, "short"), Some("1.2"));
        assert_eq!(named(&c, "bare"), None);
        assert_eq!(named(&c, "with.ref"), Some("8.7.0"));
        assert_eq!(named(&c, "parts"), Some("3"));
        assert_eq!(named(&c, "nested"), Some("31.1-jre"));
        assert_eq!(named(&c, "rich"), Some("1"));
        assert_eq!(c.library("from.bom").unwrap().version, None);
        assert_eq!(named(&c, "quoted.one"), Some("24"));
        assert_eq!(named(&c, "tabled"), Some("8.7.0"));
        assert_eq!(c.library_of("com.example", "parts").unwrap().alias, "parts");
        assert!(matches!(&c.library("with-ref").unwrap().version, Some(VersionDecl::Ref { name, at: Pos { line: 14, col: 61 } }) if name == "agp"));
    }

    #[test]
    fn plugins_and_bundles() {
        let c = Catalog::parse(CATALOG);
        let p = |a: &str| c.plugin(a).unwrap();
        assert_eq!(p("android.application").id, "com.android.application");
        assert_eq!(p("android.application").version.as_ref().and_then(|v| c.resolve(v)).and_then(Version::named), Some("8.7.0"));
        assert_eq!(p("kotlin.jvm").id, "org.jetbrains.kotlin.jvm");
        assert_eq!(p("kotlin.jvm").version.as_ref().and_then(|v| c.resolve(v)).and_then(Version::named), Some("2.0.0"));
        assert_eq!((p("bare").id.as_str(), &p("bare").version), ("java-library", &None));
        assert_eq!(c.bundle("two").unwrap().libraries, ["short", "with-ref"]);
        assert_eq!(c.bundle("many").unwrap().libraries, ["short", "parts"]);
    }

    #[test]
    fn dotted_headers_and_crlf() {
        let c = Catalog::parse("versions.a = \"1\"\r\n[versions.b]\r\nprefer = \"2\"\r\n[metadata]\r\nformat = { version = \"1.1\" }\r\n");
        assert_eq!(c.version("a").unwrap().version.named(), Some("1"));
        assert_eq!(c.version("b").unwrap().version.named(), Some("2"));
        assert!(c.libraries.is_empty() && c.plugins.is_empty());
    }

    #[test]
    fn entries_as_lint_reads_them() {
        let text = "[versions]\nv = \"1.0\"\nr = { strictly = \"2\", prefer = \"3\" }\nx = { reject = [\"1\"] }\n\
[libraries]\na = ' g:a:1 '\nb = {module=\"g:b\",version.ref=\"r\"}\nc = { group = \"g\", name = \"c\", version.require = \"4\" }\n\
d = { module = \"g:d\" }\ne = { module = \"g:e\", version.ref = \"x\" }\nf = { module = \"g:f\", version.ref = \"nope\" }\n\
[plugins]\np = \"com.p:1\"\nq = { id = \" com.q \", version.ref = \"v\" }\n";
        let c = Catalog::parse(text);
        assert!(c.plain && c.irregular.is_empty());
        let lint = |a: &str| c.library(a).unwrap().lint.as_ref().map(|l| (&text[l.value_at..l.value_at + 1], l.coordinate.as_deref()));
        assert_eq!(lint("a"), Some(("'", Some("g:a:1"))));
        assert_eq!(lint("b"), Some(("m", Some("g:b:2"))));
        assert_eq!(lint("c"), Some((" ", Some("g:c:4"))));
        assert_eq!(lint("d"), Some((" ", None)));
        assert_eq!(lint("e"), Some((" ", None)));
        assert_eq!(lint("f"), Some((" ", None)));
        let plugin = |a: &str| c.plugin(a).unwrap().lint.as_ref().and_then(|l| l.coordinate.clone());
        assert_eq!(plugin("p").as_deref(), Some("com.p:1"));
        assert_eq!(plugin("q").as_deref(), Some("com.q:1.0"));
        let version = |a: &str| c.version(a).unwrap().lint.as_ref().map(|(at, s)| (&text[*at..], s.as_str()));
        assert!(version("v").is_some_and(|(rest, s)| rest.starts_with("\"1.0\"\n") && s == "1.0"));
        assert_eq!(version("r"), None);
    }

    #[test]
    fn what_lint_reads_otherwise_is_marked() {
        let c = Catalog::parse("[libraries]\na = \"g:a:1\"\n[libraries.b]\nmodule = \"g:b\"\n[plugins]\np.id = \"x\"\n");
        assert_eq!(c.irregular, ["libraries", "plugins"]);
        assert!(c.plain);
        assert!(c.library("b").unwrap().lint.is_none());
        let c = Catalog::parse("versions.v = \"1\"\n[libraries]\na = \"g:a:1\"\na = \"g:a:2\"\n");
        assert_eq!(c.irregular, ["versions", "libraries"]);
        assert!(c.version("v").unwrap().lint.is_none());
        assert!(!Catalog::parse("[[libraries]]\na = 1\n").plain);
        assert!(!Catalog::parse("[libraries]\na =\n  \"g:a:1\"\n").plain);
        // lint reads a key that starts like a number as one, as far as its characters go: `1a`
        // and `2-b_c` whole, `-lib` as `-` and `lib`.
        assert!(Catalog::parse("[libraries]\n1a = \"g:a:1\"\n2-b_c = \"g:a:2\"\nab-1 = \"g:a:3\"\n").irregular.is_empty());
        assert_eq!(Catalog::parse("[libraries]\n-lib = \"g:a:1\"\n[plugins]\np = \"x:1\"\n").irregular, ["libraries"]);
        assert_eq!(Catalog::parse("[versions]\nv = { 9z = \"1\" }\n[libraries]\na = \"g:a:1\"\n").irregular, ["versions"]);
    }

    #[test]
    fn nonsense_is_left_out() {
        for text in ["[versions\na = \"1\"", "[versions]\na = \"unclosed\nb = [1,\n", "[libraries]\nx = { a = { b = ", "= = =\n[[t]]\n", "[versions]\na = \"\\u12\"\n"] {
            Catalog::parse(text);
        }
        let c = Catalog::parse("[versions]\nbad = \"unclosed\ngood = \"1\"\n");
        assert_eq!(c.versions.len(), 1);
    }

    #[test]
    fn reads_every_catalog_of_a_project() {
        let dir = std::env::temp_dir().join(format!("greenlight-catalog-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("gradle")).unwrap();
        std::fs::write(dir.join("gradle/libs.versions.toml"), "[versions]\na = \"1\"\n").unwrap();
        std::fs::write(dir.join("gradle/build.versions.toml"), "[bundles]\nb = []\n").unwrap();
        std::fs::write(dir.join("gradle/other.toml"), "").unwrap();
        let all = Catalog::read_all(&dir);
        assert_eq!(all.iter().map(|c| (c.name.as_str(), c.path.as_str())).collect::<Vec<_>>(), [("build", "gradle/build.versions.toml"), ("libs", "gradle/libs.versions.toml")]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
