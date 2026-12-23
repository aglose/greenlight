//! A rule module's Kotlin sources, parsed with greenlight's own parser and indexed by name.
//!
//! Discovery (and, in v0.3.0, the loader) resolves names the way a reader of the module does:
//! by simple name, helped by the file's package and imports. There is no type inference; a name
//! that could be two things is resolved to neither.

use super::spec::SrcLoc;
use crate::kotlin::{KtFile, KtWorkspace, Soft, K, T};
use std::collections::HashMap;
use std::path::Path;

/// One `import` line.
pub struct Import {
    /// The imported name, without `.*`.
    pub path: String,
    pub star: bool,
    pub alias: Option<String>,
}

impl Import {
    /// The name the import brings into the file.
    pub fn local_name(&self) -> &str {
        match &self.alias {
            Some(a) => a,
            None => self.path.rsplit('.').next().unwrap_or(&self.path),
        }
    }
}

/// One parsed source file of the module.
pub struct SrcFile {
    /// Path relative to the project root, with `/`.
    pub rel: String,
    pub src: Vec<u8>,
    pub ws: KtWorkspace,
    pub package: String,
    pub imports: Vec<Import>,
}

impl SrcFile {
    pub fn kt(&self) -> KtFile<'_> {
        KtFile::new(&self.rel, &self.src, &self.ws.lexed, &self.ws.tree)
    }

    pub fn loc(&self, node: u32) -> SrcLoc {
        let f = self.kt();
        let (line, col) = f.lexed.line_col(f.src, f.span(node).0);
        SrcLoc { file: self.rel.clone(), line, col }
    }

    /// Whether the file imports something from `package` or a package under it (by name or with
    /// `.*`).
    pub fn imports_from(&self, package: &str) -> bool {
        self.imports.iter().any(|i| i.path == package || i.path.strip_prefix(package).is_some_and(|rest| rest.starts_with('.')))
    }
}

/// One supertype of a class, as written.
pub struct SuperRef {
    /// The type's simple name (the last segment of `a.b.Rule`).
    pub name: String,
    /// The type as written, without type arguments' meaning: `a.b.Rule`.
    pub written: String,
    /// The `SuperTypeEntry` / `SuperTypeCallEntry` / `DelegatedSuperTypeEntry` node.
    pub entry: u32,
    /// The constructor call's `ValueArgumentList`, for a `SuperTypeCallEntry`.
    pub args: Option<u32>,
}

/// A class, interface or object of the module (nested ones included).
pub struct ClassDecl {
    pub file: u32,
    pub node: u32,
    /// The simple name; `Companion` for an unnamed companion object.
    pub name: String,
    pub outer: Option<u32>,
    pub object: bool,
    pub companion: bool,
    pub interface: bool,
    /// `abstract` or `sealed` (or an interface): never instantiated itself.
    pub abstract_: bool,
    pub supers: Vec<SuperRef>,
}

/// The module: its files and what they declare.
#[derive(Default)]
pub struct ModuleIndex {
    pub files: Vec<SrcFile>,
    pub classes: Vec<ClassDecl>,
    class_names: HashMap<String, Vec<u32>>,
    /// Top-level functions and properties by name: (file, node).
    top: HashMap<String, Vec<(u32, u32)>>,
    node_class: HashMap<(u32, u32), u32>,
}

/// Directories never read: hidden ones, build output beside a build file or a `src` directory
/// (a package may be called `build`: `build.wallet.detekt`), and the test source sets (their
/// rules and fixtures are not what detekt loads).
fn skipped_dir(name: &str, parent: &str, project_dir: bool) -> bool {
    if name.starts_with('.') || name == "node_modules" {
        return true;
    }
    if project_dir && matches!(name, "build" | "out" | "target") {
        return true;
    }
    if parent == "src" {
        return name == "test" || name == "androidTest" || name == "testFixtures" || name.ends_with("Test");
    }
    false
}

fn walk(dir: &Path, rel: &str, parent: &str, depth: usize, out: &mut Vec<String>) {
    if depth > 24 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let project_dir = crate::skipped::is_project_dir(dir);
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let path = e.path();
        let child = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        if path.is_dir() {
            if !skipped_dir(&name, parent, project_dir) {
                walk(&path, &child, &name, depth + 1, out);
            }
        } else {
            out.push(child);
        }
    }
}

/// Every file under a module directory that detekt's build would package (not the test source
/// sets, not build output), relative to the directory, sorted.
pub fn module_files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    // The directory may itself be `…/src`: its children are then source sets.
    let parent = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    walk(dir, "", &parent, 0, &mut out);
    out.sort();
    out
}

/// The `.kt` files of the module at `root/dir`: (path relative to the project root, content).
pub fn read_sources(root: &Path, dir: &str, problems: &mut Vec<String>) -> Vec<(String, Vec<u8>)> {
    let base = root.join(dir);
    let mut sources = Vec::new();
    for f in module_files(&base) {
        if !f.ends_with(".kt") {
            continue;
        }
        let rel = if dir.is_empty() || dir == "." { f.clone() } else { format!("{}/{f}", dir.trim_end_matches('/')) };
        match std::fs::read(base.join(&f)) {
            Ok(src) => sources.push((rel, src)),
            Err(e) => problems.push(format!("{rel}: {e}")),
        }
    }
    sources
}

fn parse_sources(sources: Vec<(String, Vec<u8>)>, problems: &mut Vec<String>) -> Vec<SrcFile> {
    let mut files = Vec::new();
    for (rel, mut src) in sources {
        crate::engine::normalize_line_ends(&mut src);
        let mut ws = KtWorkspace::default();
        ws.parse(&src);
        if ws.syntax_errors > 0 {
            problems.push(format!("{rel}: {} syntax error{} (read as far as it parses)", ws.syntax_errors, if ws.syntax_errors == 1 { "" } else { "s" }));
        }
        let mut file = SrcFile { rel, src, ws, package: String::new(), imports: Vec::new() };
        read_header(&mut file);
        files.push(file);
    }
    files
}

impl ModuleIndex {
    /// Read the Kotlin files (`.kt`) of the module at `root/dir`. A file with syntax errors is
    /// still indexed (what parsed is used) and noted in `problems`.
    pub fn read(root: &Path, dir: &str, problems: &mut Vec<String>) -> ModuleIndex {
        ModuleIndex::from_sources(read_sources(root, dir, problems), problems)
    }

    /// Add more files to the index (a helper module's, read beside the module's own). Their
    /// classes and top-level names are indexed after the existing ones, so every index already
    /// handed out stays valid. A file whose path is already in the index is skipped.
    pub fn extend(&mut self, sources: Vec<(String, Vec<u8>)>, problems: &mut Vec<String>) {
        let first = self.files.len();
        let fresh: Vec<(String, Vec<u8>)> = sources.into_iter().filter(|(rel, _)| !self.files.iter().any(|f| &f.rel == rel)).collect();
        self.files.extend(parse_sources(fresh, problems));
        for fi in first..self.files.len() {
            self.index_file(fi as u32);
        }
    }

    /// Index sources already in memory: (path relative to the project root, content).
    pub fn from_sources(sources: Vec<(String, Vec<u8>)>, problems: &mut Vec<String>) -> ModuleIndex {
        let mut idx = ModuleIndex { files: parse_sources(sources, problems), ..ModuleIndex::default() };
        for fi in 0..idx.files.len() {
            idx.index_file(fi as u32);
        }
        idx
    }

    fn index_file(&mut self, fi: u32) {
        let mut found: Vec<ClassDecl> = Vec::new();
        let mut tops: Vec<(String, u32)> = Vec::new();
        {
            let file = &self.files[fi as usize];
            let f = file.kt();
            let tree = f.tree;
            if tree.len() == 0 {
                return;
            }
            for n in 0..tree.len() {
                match tree.k(n) {
                    K::Class | K::ObjectDeclaration => {
                        let object = tree.k(n) == K::ObjectDeclaration;
                        let companion = object && f.has_modifier(n, Soft::Companion);
                        let name = match f.name(n) {
                            Some(name) => String::from_utf8_lossy(name).into_owned(),
                            None if companion => "Companion".to_string(),
                            None => continue,
                        };
                        let interface = !object && f.own_token(n, T::Interface).is_some();
                        let abstract_ = interface || f.has_modifier(n, Soft::Abstract) || f.has_modifier(n, Soft::Sealed);
                        let mut supers = Vec::new();
                        if let Some(list) = tree.child(n, K::SuperTypeList) {
                            for entry in tree.children(list) {
                                let Some(ty) = tree.child(entry, K::TypeReference) else { continue };
                                let Some(ut) = tree.child(ty, K::UserType) else { continue };
                                let Some(name_ref) = tree.child(ut, K::NameRef) else { continue };
                                // `a.b.Rule<T>`: the qualifier is a nested user type; the written
                                // name is everything up to this segment's own name.
                                let (start, _) = f.span(ut);
                                let (_, end) = f.span(name_ref);
                                let written: String = String::from_utf8_lossy(&f.src[start as usize..end as usize]).split_whitespace().collect();
                                supers.push(SuperRef { name: f.text_str(name_ref).trim_matches('`').to_string(), written, entry, args: tree.child(entry, K::ValueArgumentList) });
                            }
                        }
                        found.push(ClassDecl { file: fi, node: n, name, outer: None, object, companion, interface, abstract_, supers });
                    }
                    K::Fun | K::Property if tree.parent_of(n) == Some(0) => {
                        if let Some(name) = f.name(n) {
                            tops.push((String::from_utf8_lossy(name).into_owned(), n));
                        }
                    }
                    _ => {}
                }
            }
            // The enclosing class of each: the nearest class found earlier that contains it
            // (pre-order: an outer class comes before what it holds).
            let base = self.classes.len() as u32;
            for i in 0..found.len() {
                let n = found[i].node;
                let outer = found[..i].iter().rposition(|o| o.node < n && n < tree.end[o.node as usize]);
                found[i].outer = outer.map(|o| base + o as u32);
            }
        }
        for c in found {
            let ci = self.classes.len() as u32;
            self.class_names.entry(c.name.clone()).or_default().push(ci);
            self.node_class.insert((c.file, c.node), ci);
            self.classes.push(c);
        }
        for (name, n) in tops {
            self.top.entry(name).or_default().push((fi, n));
        }
    }

    pub fn file(&self, fi: u32) -> &SrcFile {
        &self.files[fi as usize]
    }

    pub fn class(&self, ci: u32) -> &ClassDecl {
        &self.classes[ci as usize]
    }

    pub fn loc(&self, fi: u32, node: u32) -> SrcLoc {
        self.files[fi as usize].loc(node)
    }

    /// The place of a class's name (or of the class, for an unnamed companion).
    pub fn class_loc(&self, ci: u32) -> SrcLoc {
        let c = self.class(ci);
        let f = self.file(c.file).kt();
        self.loc(c.file, f.name_node(c.node).unwrap_or(c.node))
    }

    /// The class a node declares, if it is one of the module's.
    pub fn class_at(&self, fi: u32, node: u32) -> Option<u32> {
        self.node_class.get(&(fi, node)).copied()
    }

    /// The nearest class a node is inside of.
    pub fn enclosing_class(&self, fi: u32, node: u32) -> Option<u32> {
        let tree = &self.files[fi as usize].ws.tree;
        let mut n = tree.parent_of(node);
        while let Some(x) = n {
            if let Some(ci) = self.class_at(fi, x) {
                return Some(ci);
            }
            n = tree.parent_of(x);
        }
        None
    }

    /// The qualified name of a class: package, enclosing classes, name.
    pub fn fq_name(&self, ci: u32) -> String {
        let c = self.class(ci);
        let mut parts = vec![c.name.as_str()];
        let mut o = c.outer;
        while let Some(x) = o {
            parts.push(self.class(x).name.as_str());
            o = self.class(x).outer;
        }
        let pkg = &self.file(c.file).package;
        if !pkg.is_empty() {
            parts.push(pkg);
        }
        parts.reverse();
        parts.join(".")
    }

    /// The module's class a simple name means in a file, if exactly one fits: the one the file
    /// imports by that name, else one of the file's package or of an enclosing scope, else one a
    /// `.*` import covers, else the only class of that name. A name the file imports from
    /// elsewhere is not the module's.
    pub fn resolve_class(&self, name: &str, from: u32) -> Option<u32> {
        let file = self.file(from);
        if let Some(imp) = file.imports.iter().find(|i| !i.star && i.local_name() == name) {
            let real = imp.path.rsplit('.').next().unwrap_or(&imp.path);
            return self.class_names.get(real)?.iter().copied().find(|&ci| self.fq_name(ci) == imp.path);
        }
        let all = self.class_names.get(name)?;
        let named: Vec<u32> = all.iter().copied().filter(|&ci| !self.class(ci).companion).collect();
        let same_pkg: Vec<u32> = named.iter().copied().filter(|&ci| self.file(self.class(ci).file).package == file.package).collect();
        if same_pkg.len() == 1 {
            return Some(same_pkg[0]);
        }
        if same_pkg.len() > 1 {
            // Two of the package: the one in this file, if only one is.
            let here: Vec<u32> = same_pkg.iter().copied().filter(|&ci| self.class(ci).file == from).collect();
            return if here.len() == 1 { Some(here[0]) } else { None };
        }
        let starred: Vec<u32> = named
            .iter()
            .copied()
            .filter(|&ci| {
                let fq = self.fq_name(ci);
                let owner = fq.rsplit_once('.').map_or("", |(o, _)| o);
                file.imports.iter().any(|i| i.star && i.path == owner)
            })
            .collect();
        if starred.len() == 1 {
            return Some(starred[0]);
        }
        if starred.is_empty() && named.len() == 1 {
            return Some(named[0]);
        }
        None
    }

    /// The top-level function or property a simple name means in a file: one of the file's
    /// package, else the one the file imports, else the only one of that name.
    pub fn resolve_top(&self, name: &str, from: u32) -> Option<(u32, u32)> {
        let all = self.top.get(name)?;
        let file = self.file(from);
        let same: Vec<(u32, u32)> = all.iter().copied().filter(|&(fi, _)| self.file(fi).package == file.package).collect();
        if !same.is_empty() {
            // Overloads of one name in one package: the first; callers only read constants.
            return Some(same[0]);
        }
        if let Some(imp) = file.imports.iter().find(|i| !i.star && i.local_name() == name) {
            let pkg = imp.path.rsplit_once('.').map_or("", |(p, _)| p);
            return all.iter().copied().find(|&(fi, _)| self.file(fi).package == pkg);
        }
        if all.len() == 1 {
            return Some(all[0]);
        }
        None
    }

    /// The direct members (the `ClassBody`'s children) of a class.
    pub fn members(&self, ci: u32) -> Vec<u32> {
        let c = self.class(ci);
        let tree = &self.file(c.file).ws.tree;
        match tree.child(c.node, K::ClassBody) {
            Some(body) => tree.children(body).collect(),
            None => Vec::new(),
        }
    }

    /// A direct member of a class by kind and name.
    pub fn member(&self, ci: u32, kind: K, name: &str) -> Option<u32> {
        let c = self.class(ci);
        let f = self.file(c.file).kt();
        self.members(ci).into_iter().find(|&m| f.tree.k(m) == kind && f.name(m) == Some(name.as_bytes()))
    }

    /// The companion object of a class.
    pub fn companion(&self, ci: u32) -> Option<u32> {
        let c = self.class(ci);
        self.members(ci).into_iter().filter_map(|m| self.class_at(c.file, m)).find(|&m| self.class(m).companion)
    }

    /// The primary constructor's parameters: name and node.
    pub fn primary_params(&self, ci: u32) -> Vec<(String, u32)> {
        let c = self.class(ci);
        let f = self.file(c.file).kt();
        let tree = f.tree;
        let Some(list) = tree.child(c.node, K::PrimaryConstructor).and_then(|p| tree.child(p, K::ValueParameterList)) else { return Vec::new() };
        tree.children(list)
            .filter(|&p| tree.k(p) == K::ValueParameter)
            .filter_map(|p| Some((String::from_utf8_lossy(f.name(p)?).into_owned(), p)))
            .collect()
    }

    /// The module's classes a class extends or implements, nearest first, each once.
    pub fn module_supers(&self, ci: u32) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        let mut at = 0;
        let mut cur = ci;
        loop {
            let c = self.class(cur);
            for s in &c.supers {
                if let Some(b) = self.resolve_class(&s.name, c.file) {
                    if b != ci && !out.contains(&b) {
                        out.push(b);
                    }
                }
            }
            if at >= out.len() {
                return out;
            }
            cur = out[at];
            at += 1;
        }
    }
}

/// The package and imports of a file, from its header's text.
fn read_header(file: &mut SrcFile) {
    let (mut package, mut imports) = (String::new(), Vec::new());
    {
        let f = file.kt();
        let tree = f.tree;
        if tree.len() == 0 {
            return;
        }
        let squash = |s: &str| -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") };
        if let Some(p) = tree.child(0, K::PackageDirective) {
            let text = squash(f.text_str(p));
            package = text.strip_prefix("package").unwrap_or(&text).replace([' ', '`'], "");
        }
        if let Some(list) = tree.child(0, K::ImportList) {
            for d in tree.children(list).filter(|&d| tree.k(d) == K::ImportDirective) {
                let text = squash(f.text_str(d));
                let body = text.strip_prefix("import").unwrap_or(&text).trim().trim_end_matches(';').trim();
                let (path, alias) = match body.split_once(" as ") {
                    Some((p, a)) => (p.trim(), Some(a.trim().trim_matches('`').to_string())),
                    None => (body, None),
                };
                let path = path.replace([' ', '`'], "");
                let (path, star) = match path.strip_suffix(".*") {
                    Some(p) => (p.to_string(), true),
                    None => (path, false),
                };
                imports.push(Import { path, star, alias });
            }
        }
    }
    file.package = package;
    file.imports = imports;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(files: &[(&str, &str)]) -> ModuleIndex {
        let mut problems = Vec::new();
        let idx = ModuleIndex::from_sources(files.iter().map(|(p, s)| (p.to_string(), s.as_bytes().to_vec())).collect(), &mut problems);
        assert!(problems.is_empty(), "{problems:?}");
        idx
    }

    #[test]
    fn header_and_classes_are_indexed() {
        let idx = index(&[(
            "m/A.kt",
            "package a.b\nimport x.y.*\nimport x.y.Z as Q\nabstract class Base(config: Config, val id: String) : x.y.Rule(config), Marker {\n  companion object { const val K = \"k\" }\n  class Inner\n}\ninterface Marker\nobject Solo : Base(c, \"s\")\nfun top() = 1\nval answer = 42\n",
        )]);
        let f = idx.file(0);
        assert_eq!(f.package, "a.b");
        assert_eq!(f.imports.len(), 2);
        assert!(f.imports[0].star && f.imports[0].path == "x.y");
        assert_eq!(f.imports[1].local_name(), "Q");
        assert!(f.imports_from("x.y") && f.imports_from("x") && !f.imports_from("x.yz"));
        let names: Vec<&str> = idx.classes.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Base", "Companion", "Inner", "Marker", "Solo"]);
        let base = idx.resolve_class("Base", 0).unwrap();
        assert!(idx.class(base).abstract_ && !idx.class(base).interface);
        assert_eq!(idx.class(base).supers.iter().map(|s| (s.name.as_str(), s.written.as_str(), s.args.is_some())).collect::<Vec<_>>(), [("Rule", "x.y.Rule", true), ("Marker", "Marker", false)]);
        assert_eq!(idx.fq_name(idx.resolve_class("Inner", 0).unwrap()), "a.b.Base.Inner");
        assert_eq!(idx.companion(base).map(|c| idx.class(c).name.as_str()), Some("Companion"));
        assert_eq!(idx.primary_params(base).iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["config", "id"]);
        let solo = idx.resolve_class("Solo", 0).unwrap();
        assert!(idx.class(solo).object);
        let marker = idx.resolve_class("Marker", 0).unwrap();
        assert_eq!(idx.module_supers(solo), [base, marker]);
        assert!(idx.resolve_top("top", 0).is_some() && idx.resolve_top("answer", 0).is_some() && idx.resolve_top("nope", 0).is_none());
        assert_eq!(idx.class_loc(base), SrcLoc { file: "m/A.kt".into(), line: 4, col: 16 });
    }

    #[test]
    fn a_name_imported_from_elsewhere_is_not_the_modules() {
        let idx = index(&[("m/A.kt", "package a\nclass Rule\n"), ("m/B.kt", "package b\nimport dev.detekt.api.Rule\nclass X : Rule()\n"), ("m/C.kt", "package c\nimport a.Rule\nclass Y : Rule()\n")]);
        assert_eq!(idx.resolve_class("Rule", 1), None);
        assert_eq!(idx.resolve_class("Rule", 2), Some(0));
    }

    #[test]
    fn two_classes_of_one_name_resolve_by_package_or_not_at_all() {
        let idx = index(&[("m/A.kt", "package a\nclass Dup\n"), ("m/B.kt", "package b\nclass Dup\n"), ("m/C.kt", "package c\nclass Z : Dup()\n"), ("m/D.kt", "package b\nclass W : Dup()\n")]);
        assert_eq!(idx.resolve_class("Dup", 2), None);
        assert_eq!(idx.resolve_class("Dup", 3), Some(1));
    }

    #[test]
    fn test_source_sets_and_build_output_are_not_module_files() {
        assert!(skipped_dir("test", "src", false) && skipped_dir("jvmTest", "src", true) && skipped_dir("testFixtures", "src", false) && skipped_dir("build", "x", true));
        assert!(!skipped_dir("main", "src", true) && !skipped_dir("test", "kotlin", false) && !skipped_dir("detektRules", "src", true));
        // A package called `build` (bitkey's `build.wallet.detekt.rules`) is read.
        assert!(!skipped_dir("build", "kotlin", false));
    }

    #[test]
    fn build_output_is_skipped_and_a_package_called_build_is_not() {
        let dir = std::env::temp_dir().join(format!("greenlight-rulesrc-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["build/generated", "src/main/kotlin/build/wallet", "src/test/kotlin"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        for f in ["build.gradle.kts", "build/generated/G.kt", "src/main/kotlin/build/wallet/R.kt", "src/test/kotlin/T.kt"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        assert_eq!(module_files(&dir), ["build.gradle.kts", "src/main/kotlin/build/wallet/R.kt"]);
        // Given the source root itself, the same file.
        assert_eq!(module_files(&dir.join("src/main/kotlin")), ["build/wallet/R.kt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
