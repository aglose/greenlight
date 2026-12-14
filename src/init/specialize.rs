//! Specialize convention plugin Kotlin sources for the current Gradle composite project.
//!
//! Multi-composite monorepos commonly share a single convention-plugin build (e.g.
//! `includeBuild("${rootDir.parent}/gradle-utilities")`) that branches per composite on
//! `rootProject.name` or `rootDir.name` (directly, via helper `val`/`fun`, or via an enum):
//!
//! ```kotlin
//! when (target.rootProject.name) {
//!     "app-a" -> config.setFrom(rootDir.resolve("../detekt.yml"), rootDir.resolve("detekt.yml"))
//!     "app-b" -> config.setFrom(rootDir.resolve("../detekt.yml"))
//! }
//! if (target.rootProject.name == "app-a") {
//!     error += "ConvertToWebp"
//! }
//! ```
//!
//! Before `greenlight init` extracts detekt configs, `buildUponDefaultConfig`, excludes, `minSdk`,
//! and convention `lint {}` options, this pass prunes `when` and `if` branches whose condition is
//! provably decided by the current composite's root project/directory name. Subproject-level
//! conditions (`project.name`, `target.name`, `project.path`) are never evaluated.

use crate::kotlin::{KtFile, KtWorkspace, K, T};
use crate::rules::psi;
use std::collections::HashMap;
use std::path::Path;

/// Known identity of the current composite project and helper definitions gathered across its
/// convention-plugin sources.
#[derive(Debug, Default)]
pub(super) struct CompositeEnv {
    /// Candidate names for the current composite (e.g. `rootProject.name` from `settings.gradle.kts`
    /// and the root directory's basename).
    names: Vec<String>,
    /// String constants (`const val APP_A = "app-a"`) visible in convention sources.
    str_consts: HashMap<String, String>,
    /// String collection constants (`val APPS = setOf("app-a", "app-b")`).
    list_consts: HashMap<String, Vec<String>>,
    /// Helper properties/functions that evaluate to the current composite's name string
    /// (e.g. `val Project.compositeName get() = rootProject.name`).
    name_helpers: Vec<String>,
    /// Helper properties/functions that evaluate to a known boolean for the current composite
    /// (e.g. `val Project.isAppA get() = rootProject.name == "app-a"`).
    bool_helpers: HashMap<String, bool>,
    /// Enum types whose entries map to composite names (`enum class App(val dir: String)` ->
    /// active entry name for this composite, e.g. `"APP_A"`).
    active_enums: HashMap<String, String>,
    /// All known enum entry names belonging to composite enums (`"APP_A"` -> `"App"`), so bare
    /// imported enum entries in `when` arms resolve cleanly.
    enum_entries: HashMap<String, String>,
    /// Helper properties/functions returning an active composite enum entry (`projectType` ->
    /// `("App", "APP_A")`).
    enum_helpers: HashMap<String, (String, String)>,
}

impl CompositeEnv {
    /// Build a specialization environment from the current composite's names and all convention
    /// plugin sources in the build.
    pub(super) fn build(names: Vec<String>, conventions: &[&(String, String)], root: &Path) -> Self {
        let mut env = CompositeEnv { names, ..CompositeEnv::default() };
        if env.names.is_empty() {
            return env;
        }
        // Pass 1: collect string constants, list constants, and composite enums.
        for (file, text) in conventions {
            env.collect_constants_and_enums(text.as_bytes(), file);
        }
        // Pass 2: collect helper properties/functions returning composite name, bool, or enum
        // (two rounds so helpers calling other helpers resolve).
        for _ in 0..2 {
            for (file, text) in conventions {
                env.collect_helpers(text.as_bytes(), file, root);
            }
        }
        env
    }

    fn matches_name(&self, s: &str, ignore_case: bool) -> bool {
        if ignore_case {
            self.names.iter().any(|n| n.eq_ignore_ascii_case(s))
        } else {
            self.names.iter().any(|n| n == s)
        }
    }

    fn primary_name(&self) -> Option<&str> {
        self.names.first().map(String::as_str)
    }

    fn collect_constants_and_enums(&mut self, src: &[u8], file: &str) {
        let mut ws = KtWorkspace::default();
        parse_source(&mut ws, src, file);
        let f = KtFile::with_root(file, src, &ws.lexed, &ws.tree, "", file.ends_with(".kts"));
        let tree = f.tree;

        // Top-level / companion string & string-list `val` constants.
        for n in 0..tree.len() {
            if tree.k(n) != K::Property {
                continue;
            }
            let Some(name_b) = f.name(n) else { continue };
            let Ok(name) = std::str::from_utf8(name_b) else { continue };
            let Some(init) = property_initializer(&f, n) else { continue };
            if let Some(s) = literal_string(&f, init) {
                self.str_consts.entry(name.to_string()).or_insert(s);
            } else if let Some(list) = literal_string_list(&f, init, &self.str_consts) {
                self.list_consts.entry(name.to_string()).or_insert(list);
            }
        }

        // Enum classes whose entries carry a composite name argument or whose entry names match
        // one of the current composite's names (when the enum or its companion inspects
        // `rootProject.name` / `rootDir.name`).
        for n in 0..tree.len() {
            if tree.k(n) != K::Class {
                continue;
            }
            let raw = f.text_str(n);
            if !raw.contains("enum ") {
                continue;
            }
            let Some(enum_name_b) = f.name(n) else { continue };
            let Ok(enum_name) = std::str::from_utf8(enum_name_b) else { continue };
            let Some(body) = tree.child(n, K::ClassBody) else { continue };
            let mut entries: Vec<(String, Vec<String>)> = Vec::new();
            for ch in tree.children(body) {
                if tree.k(ch) != K::EnumEntry {
                    continue;
                }
                let Some(en_b) = f.name(ch) else { continue };
                let Ok(en) = std::str::from_utf8(en_b) else { continue };
                let mut strings = Vec::new();
                for sub in tree.descendants(ch) {
                    if tree.k(sub) == K::StringTemplate {
                        if let Some(s) = literal_string(&f, sub) {
                            strings.push(s);
                        }
                    }
                }
                entries.push((en.to_string(), strings));
            }
            if entries.is_empty() {
                continue;
            }
            let mentions_root = raw.contains("rootProject") || raw.contains("rootDir") || raw.contains("settingsDir");
            let mut matched: Option<String> = None;
            for (en, args) in &entries {
                if args.iter().any(|a| self.matches_name(a, true)) {
                    matched = Some(en.clone());
                    break;
                }
            }
            if matched.is_none() && mentions_root {
                for (en, _) in &entries {
                    let norm = en.replace('_', "-");
                    if self.matches_name(en, true) || self.matches_name(&norm, true) {
                        matched = Some(en.clone());
                        break;
                    }
                }
            }
            if let Some(active) = matched {
                // Only register as a composite enum if it mentions rootDir/rootProject OR at least
                // two entries have string args (looks like a project-directory table).
                let looks_like_composite_table = mentions_root || entries.iter().filter(|(_, a)| !a.is_empty()).count() >= 2;
                if looks_like_composite_table {
                    for (en, _) in &entries {
                        self.enum_entries.insert(en.clone(), enum_name.to_string());
                    }
                    self.active_enums.insert(enum_name.to_string(), active);
                }
            }
        }
    }

    fn collect_helpers(&mut self, src: &[u8], file: &str, root: &Path) {
        let mut ws = KtWorkspace::default();
        parse_source(&mut ws, src, file);
        let f = KtFile::with_root(file, src, &ws.lexed, &ws.tree, "", file.ends_with(".kts"));
        let tree = f.tree;

        for n in 0..tree.len() {
            match tree.k(n) {
                K::Property => {
                    let Some(name_b) = f.name(n) else { continue };
                    let Ok(name) = std::str::from_utf8(name_b) else { continue };
                    let expr = property_initializer(&f, n).or_else(|| property_getter_expr(&f, n));
                    let Some(expr) = expr else { continue };
                    self.register_helper(name, &f, expr, root);
                }
                K::Fun => {
                    // Zero-parameter helper functions: `fun Project.isAppA() = rootProject.name == "app-a"`.
                    let has_params = tree
                        .child(n, K::ValueParameterList)
                        .is_some_and(|pl| tree.children(pl).any(|c| tree.k(c) == K::ValueParameter));
                    if has_params {
                        continue;
                    }
                    let Some(name_b) = f.name(n) else { continue };
                    let Ok(name) = std::str::from_utf8(name_b) else { continue };
                    let Some(expr) = function_single_expr(&f, n) else { continue };
                    self.register_helper(name, &f, expr, root);
                }
                _ => {}
            }
        }
    }

    fn register_helper(&mut self, name: &str, f: &KtFile, expr: u32, root: &Path) {
        if self.is_composite_name_expr(f, expr) {
            if !self.name_helpers.iter().any(|h| h == name) {
                self.name_helpers.push(name.to_string());
            }
            return;
        }
        if let Some(b) = self.eval_bool(f, expr, &HashMap::new(), &HashMap::new(), root) {
            self.bool_helpers.insert(name.to_string(), b);
            return;
        }
        if let Some((enum_ty, active)) = self.eval_enum_expr(f, expr, &HashMap::new()) {
            self.enum_helpers.insert(name.to_string(), (enum_ty, active));
        }
    }

    /// Specialize `text` for the current composite, removing non-matching composite `when` / `if`
    /// branches and unwrapping matching branches.
    pub(super) fn specialize(&self, text: &str, file: &str, root: &Path) -> String {
        if self.names.is_empty() {
            return text.to_string();
        }
        let mut current = text.to_string();
        for _ in 0..3 {
            let next = self.specialize_once(&current, file, root);
            if next == current {
                break;
            }
            current = next;
        }
        current
    }

    fn specialize_once(&self, text: &str, file: &str, root: &Path) -> String {
        let src = text.as_bytes();
        let mut ws = KtWorkspace::default();
        parse_source(&mut ws, src, file);
        let f = KtFile::with_root(file, src, &ws.lexed, &ws.tree, "", file.ends_with(".kts"));
        let tree = f.tree;

        // Collect local `val` bindings in this file (e.g. `val isAppA = target.rootProject.name == "app-a"`
        // or `val rootName = target.rootDir.name`).
        let mut local_bools: HashMap<String, bool> = HashMap::new();
        let mut local_names: HashMap<String, ()> = HashMap::new();
        let mut local_enums: HashMap<String, (String, String)> = HashMap::new();
        for n in 0..tree.len() {
            if tree.k(n) != K::Property {
                continue;
            }
            let Some(name_b) = f.name(n) else { continue };
            let Ok(name) = std::str::from_utf8(name_b) else { continue };
            let Some(init) = property_initializer(&f, n) else { continue };
            if self.is_composite_name_expr(&f, init) {
                local_names.insert(name.to_string(), ());
            } else if let Some(b) = self.eval_bool(&f, init, &local_bools, &local_names, root) {
                local_bools.insert(name.to_string(), b);
            } else if let Some(ev) = self.eval_enum_expr(&f, init, &local_names) {
                local_enums.insert(name.to_string(), ev);
            }
        }

        // Collect non-overlapping top-most edits `(start_byte, end_byte, replacement)`.
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        for n in 0..tree.len() {
            let kind = tree.k(n);
            if !matches!(kind, K::When | K::If) {
                continue;
            }
            let (s, e) = f.span(n);
            let (s, e) = (s as usize, e as usize);
            if edits.iter().any(|(es, ee, _)| s >= *es && e <= *ee) {
                continue;
            }
            let in_block = tree.parent_of(n).is_some_and(|p| matches!(tree.k(p), K::Block | K::File));
            let replacement = match kind {
                K::When => self.eval_when(&f, n, in_block, &local_bools, &local_names, &local_enums, root),
                K::If => self.eval_if(&f, n, in_block, &local_bools, &local_names, root),
                _ => None,
            };
            if let Some(rep) = replacement {
                edits.push((s, e, rep));
            }
        }

        if edits.is_empty() {
            return text.to_string();
        }
        edits.sort_by(|a, b| b.0.cmp(&a.0));
        let mut out = text.to_string();
        for (s, e, rep) in edits {
            if s <= e && e <= out.len() {
                out.replace_range(s..e, &rep);
            }
        }
        out
    }

    fn eval_if(
        &self,
        f: &KtFile,
        n: u32,
        in_block: bool,
        local_bools: &HashMap<String, bool>,
        local_names: &HashMap<String, ()>,
        root: &Path,
    ) -> Option<String> {
        let tree = f.tree;
        let cond_node = tree.child(n, K::Condition)?;
        let cond_expr = tree.first_child(cond_node)?;
        let val = self.eval_bool(f, cond_expr, local_bools, local_names, root)?;
        if val {
            let then_node = tree.child(n, K::Then)?;
            let body = tree.first_child(then_node)?;
            Some(extract_branch_body(f, body, in_block))
        } else if let Some(else_node) = tree.child(n, K::Else) {
            let body = tree.first_child(else_node)?;
            Some(extract_branch_body(f, body, in_block))
        } else if in_block {
            Some(String::new())
        } else {
            None
        }
    }

    fn eval_when(
        &self,
        f: &KtFile,
        n: u32,
        in_block: bool,
        local_bools: &HashMap<String, bool>,
        local_names: &HashMap<String, ()>,
        local_enums: &HashMap<String, (String, String)>,
        root: &Path,
    ) -> Option<String> {
        let tree = f.tree;
        let entries: Vec<u32> = tree.children(n).filter(|&c| tree.k(c) == K::WhenEntry).collect();
        if entries.is_empty() {
            return None;
        }
        let subject = tree.children(n).find(|&c| tree.k(c) != K::WhenEntry);

        enum SubjectKind {
            None,
            CompositeName { ignore_case: bool },
            CompositeEnum { enum_ty: String, active: String },
        }

        let subj_kind = match subject {
            None => SubjectKind::None,
            Some(sub) => {
                let expr = if tree.k(sub) == K::Property { property_initializer(f, sub)? } else { sub };
                if let Some(ignore_case) = self.composite_name_subject(f, expr, local_names) {
                    SubjectKind::CompositeName { ignore_case }
                } else if let Some((enum_ty, active)) = self.composite_enum_subject(f, expr, local_names, local_enums) {
                    SubjectKind::CompositeEnum { enum_ty, active }
                } else {
                    return None;
                }
            }
        };

        let mut else_body: Option<u32> = None;
        let mut any_decided = false;

        for entry in entries {
            if tree.child(entry, K::WhenGuard).is_some() {
                return None;
            }
            let conds: Vec<u32> = tree
                .children(entry)
                .filter(|&c| matches!(tree.k(c), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern))
                .collect();
            let body = tree
                .children(entry)
                .filter(|&c| !matches!(tree.k(c), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern | K::WhenGuard))
                .last();
            if conds.is_empty() {
                else_body = body;
                continue;
            }
            let mut matched_arm = false;
            let mut unknown_in_arm = false;
            for cond in conds {
                match (&subj_kind, tree.k(cond)) {
                    (SubjectKind::None, K::WhenConditionExpr) => {
                        let Some(e) = tree.first_child(cond) else {
                            unknown_in_arm = true;
                            continue;
                        };
                        match self.eval_bool(f, e, local_bools, local_names, root) {
                            Some(true) => {
                                any_decided = true;
                                matched_arm = true;
                                break;
                            }
                            Some(false) => {
                                any_decided = true;
                            }
                            None => {
                                unknown_in_arm = true;
                            }
                        }
                    }
                    (SubjectKind::CompositeName { ignore_case }, K::WhenConditionExpr) => {
                        let Some(e) = tree.first_child(cond) else {
                            unknown_in_arm = true;
                            continue;
                        };
                        if let Some(s) = self.resolve_string(f, e) {
                            any_decided = true;
                            if self.matches_name(&s, *ignore_case) {
                                matched_arm = true;
                                break;
                            }
                        } else {
                            unknown_in_arm = true;
                        }
                    }
                    (SubjectKind::CompositeName { ignore_case }, K::WhenConditionInRange) => {
                        let op_neg = f.text_str(cond).trim_start().starts_with('!');
                        let Some(e) = tree.children(cond).find(|&c| tree.k(c) != K::OperationRef) else {
                            unknown_in_arm = true;
                            continue;
                        };
                        if let Some(list) = literal_string_list(f, e, &self.str_consts).or_else(|| self.resolve_string_list(f, e)) {
                            any_decided = true;
                            let hit = list.iter().any(|item| self.matches_name(item, *ignore_case));
                            if hit ^ op_neg {
                                matched_arm = true;
                                break;
                            }
                        } else {
                            unknown_in_arm = true;
                        }
                    }
                    (SubjectKind::CompositeEnum { enum_ty, active }, K::WhenConditionExpr) => {
                        let Some(e) = tree.first_child(cond) else {
                            unknown_in_arm = true;
                            continue;
                        };
                        if let Some(entry_name) = match_enum_entry_ref(f, e, enum_ty) {
                            any_decided = true;
                            if entry_name == *active {
                                matched_arm = true;
                                break;
                            }
                        } else {
                            unknown_in_arm = true;
                        }
                    }
                    _ => {
                        unknown_in_arm = true;
                    }
                }
            }
            if matched_arm {
                return body.map(|b| extract_branch_body(f, b, in_block));
            }
            if unknown_in_arm {
                // An earlier arm's condition could not be evaluated; don't guess later arms.
                return None;
            }
        }

        if !any_decided {
            return None;
        }
        if let Some(b) = else_body {
            Some(extract_branch_body(f, b, in_block))
        } else if in_block {
            Some(String::new())
        } else {
            None
        }
    }

    /// Whether `expr` evaluates to the composite's root project / root directory name, returning
    /// `Some(ignore_case)` (true when `.lowercase()` / `.uppercase()` is applied).
    fn composite_name_subject(&self, f: &KtFile, expr: u32, local_names: &HashMap<String, ()>) -> Option<bool> {
        let e = psi::deparenthesize(f, expr);
        if self.is_composite_name_expr(f, e) {
            return Some(false);
        }
        if f.tree.k(e) == K::NameRef {
            if let Ok(id) = std::str::from_utf8(f.text(e)) {
                if local_names.contains_key(id) || self.name_helpers.iter().any(|h| h == id) {
                    return Some(false);
                }
            }
        }
        if matches!(f.tree.k(e), K::DotQualified | K::SafeQualified) {
            if let Some((recv, sel)) = psi::qualified_parts(f, e) {
                if f.tree.k(sel) == K::Call {
                    let callee = psi::callee_name(f, sel)?;
                    if matches!(callee, b"lowercase" | b"toLowerCase" | b"uppercase" | b"toUpperCase") {
                        return self.composite_name_subject(f, recv, local_names).map(|_| true);
                    }
                    if callee == b"trim" {
                        return self.composite_name_subject(f, recv, local_names);
                    }
                }
                if f.tree.k(sel) == K::NameRef {
                    if let Ok(id) = std::str::from_utf8(f.text(sel)) {
                        if self.name_helpers.iter().any(|h| h == id) {
                            return Some(false);
                        }
                    }
                }
            }
        }
        None
    }

    fn is_composite_name_expr(&self, f: &KtFile, expr: u32) -> bool {
        let e = psi::deparenthesize(f, expr);
        let raw: String = f.text_str(e).chars().filter(|c| !c.is_whitespace()).collect();
        let norm = raw.trim_end_matches("()");
        // Never match plain `project.name` or `target.name` (those are submodule names).
        if norm == "rootProject.name"
            || norm == "rootDir.name"
            || norm == "settingsDir.name"
            || norm.ends_with(".rootProject.name")
            || norm.ends_with(".rootDir.name")
            || norm.ends_with(".rootProject.projectDir.name")
            || norm.ends_with(".rootProject.rootDir.name")
            || norm.ends_with(".settingsDir.name")
        {
            return true;
        }
        // Zero-arg helper property/call registered in `name_helpers` (e.g. `project.compositeName`).
        let tail = norm.rsplit('.').next().unwrap_or(norm);
        self.name_helpers.iter().any(|h| h == tail)
    }

    fn composite_enum_subject(
        &self,
        f: &KtFile,
        expr: u32,
        local_names: &HashMap<String, ()>,
        local_enums: &HashMap<String, (String, String)>,
    ) -> Option<(String, String)> {
        let e = psi::deparenthesize(f, expr);
        if f.tree.k(e) == K::NameRef {
            if let Ok(id) = std::str::from_utf8(f.text(e)) {
                if let Some(v) = local_enums.get(id).or_else(|| self.enum_helpers.get(id)) {
                    return Some(v.clone());
                }
            }
        }
        if matches!(f.tree.k(e), K::DotQualified | K::SafeQualified) {
            if let Some((_, sel)) = psi::qualified_parts(f, e) {
                let tail = match f.tree.k(sel) {
                    K::NameRef => std::str::from_utf8(f.text(sel)).ok(),
                    K::Call => psi::callee_name(f, sel).and_then(|b| std::str::from_utf8(b).ok()),
                    _ => None,
                };
                if let Some(id) = tail {
                    if let Some(v) = self.enum_helpers.get(id) {
                        return Some(v.clone());
                    }
                }
            }
        }
        self.eval_enum_expr(f, e, local_names)
    }

    fn eval_enum_expr(&self, f: &KtFile, expr: u32, local_names: &HashMap<String, ()>) -> Option<(String, String)> {
        let e = psi::deparenthesize(f, expr);
        // e.g. `ProjectType.fromRootDir(target.rootDir)` / `ProjectType.fromName(rootProject.name)` /
        // `ProjectType.entries.first { it.dir == rootDir.name }`.
        let raw = f.text_str(e);
        if raw.contains("rootProject") || raw.contains("rootDir") || local_names.keys().any(|k| raw.contains(k)) {
            for (enum_ty, active) in &self.active_enums {
                if raw.contains(enum_ty) {
                    return Some((enum_ty.clone(), active.clone()));
                }
            }
        }
        None
    }

    fn eval_bool(
        &self,
        f: &KtFile,
        expr: u32,
        local_bools: &HashMap<String, bool>,
        local_names: &HashMap<String, ()>,
        root: &Path,
    ) -> Option<bool> {
        let tree = f.tree;
        let e = psi::deparenthesize(f, expr);
        match tree.k(e) {
            K::Prefix => {
                if f.op_kind(e) == T::Excl {
                    let inner = tree.children(e).find(|&c| tree.k(c) != K::OperationRef)?;
                    return self.eval_bool(f, inner, local_bools, local_names, root).map(|b| !b);
                }
                None
            }
            K::Binary => {
                let (Some(l), Some(r)) = (tree.first_child(e), tree.last_child(e)) else { return None };
                match f.op_kind(e) {
                    T::AndAnd => {
                        let lb = self.eval_bool(f, l, local_bools, local_names, root);
                        let rb = self.eval_bool(f, r, local_bools, local_names, root);
                        match (lb, rb) {
                            (Some(false), _) | (_, Some(false)) => Some(false),
                            (Some(true), Some(true)) => Some(true),
                            _ => None,
                        }
                    }
                    T::OrOr => {
                        let lb = self.eval_bool(f, l, local_bools, local_names, root);
                        let rb = self.eval_bool(f, r, local_bools, local_names, root);
                        match (lb, rb) {
                            (Some(true), _) | (_, Some(true)) => Some(true),
                            (Some(false), Some(false)) => Some(false),
                            _ => None,
                        }
                    }
                    T::EqEq | T::ExclEq => {
                        let neg = f.op_kind(e) == T::ExclEq;
                        if let Some(ic) = self.composite_name_subject(f, l, local_names) {
                            let rhs = self.resolve_string(f, r)?;
                            return Some(self.matches_name(&rhs, ic) ^ neg);
                        }
                        if let Some(ic) = self.composite_name_subject(f, r, local_names) {
                            let lhs = self.resolve_string(f, l)?;
                            return Some(self.matches_name(&lhs, ic) ^ neg);
                        }
                        if let Some((et, active)) = self.composite_enum_subject(f, l, local_names, &HashMap::new()) {
                            let rhs = match_enum_entry_ref(f, r, &et)?;
                            return Some((rhs == active) ^ neg);
                        }
                        if let Some((et, active)) = self.composite_enum_subject(f, r, local_names, &HashMap::new()) {
                            let lhs = match_enum_entry_ref(f, l, &et)?;
                            return Some((lhs == active) ^ neg);
                        }
                        None
                    }
                    T::In | T::NotIn => {
                        let neg = f.op_kind(e) == T::NotIn;
                        let ic = self.composite_name_subject(f, l, local_names)?;
                        let list = literal_string_list(f, r, &self.str_consts).or_else(|| self.resolve_string_list(f, r))?;
                        let hit = list.iter().any(|item| self.matches_name(item, ic));
                        Some(hit ^ neg)
                    }
                    _ => None,
                }
            }
            K::DotQualified | K::SafeQualified => {
                let (recv, sel) = psi::qualified_parts(f, e)?;
                match tree.k(sel) {
                    K::NameRef => {
                        let id = std::str::from_utf8(f.text(sel)).ok()?;
                        self.bool_helpers.get(id).copied()
                    }
                    K::Call => {
                        let callee = psi::callee_name(f, sel)?;
                        if callee == b"equals" {
                            let ic_subj = self.composite_name_subject(f, recv, local_names)?;
                            let mut args = psi::value_args(f, sel).filter_map(|a| psi::arg_expression(f, a));
                            let arg0 = args.next()?;
                            let rhs = self.resolve_string(f, arg0)?;
                            let ic = ic_subj || f.text_str(sel).contains("true");
                            return Some(self.matches_name(&rhs, ic));
                        }
                        if callee == b"startsWith" || callee == b"endsWith" {
                            let ic_subj = self.composite_name_subject(f, recv, local_names)?;
                            let arg0 = psi::value_args(f, sel).next().and_then(|a| psi::arg_expression(f, a))?;
                            let rhs = self.resolve_string(f, arg0)?;
                            let ic = ic_subj || f.text_str(sel).contains("true");
                            let name = self.primary_name()?;
                            let (n_cmp, r_cmp) = if ic { (name.to_ascii_lowercase(), rhs.to_ascii_lowercase()) } else { (name.to_string(), rhs) };
                            return Some(if callee == b"startsWith" { n_cmp.starts_with(&r_cmp) } else { n_cmp.ends_with(&r_cmp) });
                        }
                        if callee == b"contains" {
                            if let Some(list) = literal_string_list(f, recv, &self.str_consts).or_else(|| self.resolve_string_list(f, recv)) {
                                let arg0 = psi::value_args(f, sel).next().and_then(|a| psi::arg_expression(f, a))?;
                                if let Some(ic) = self.composite_name_subject(f, arg0, local_names) {
                                    return Some(list.iter().any(|item| self.matches_name(item, ic)));
                                }
                            }
                        }
                        if callee == b"exists" {
                            if let Some(rel) = root_dir_resolved_path(f, recv) {
                                return Some(root.join(rel).exists());
                            }
                        }
                        // Zero-arg helper function call: `project.isAppA()`.
                        if psi::value_args(f, sel).next().is_none() {
                            if let Ok(id) = std::str::from_utf8(callee) {
                                return self.bool_helpers.get(id).copied();
                            }
                        }
                        None
                    }
                    _ => None,
                }
            }
            K::NameRef => {
                let id = std::str::from_utf8(f.text(e)).ok()?;
                local_bools.get(id).or_else(|| self.bool_helpers.get(id)).copied()
            }
            K::Call => {
                if psi::value_args(f, e).next().is_none() {
                    let id = std::str::from_utf8(psi::callee_name(f, e)?).ok()?;
                    return self.bool_helpers.get(id).copied();
                }
                None
            }
            _ => None,
        }
    }

    fn resolve_string(&self, f: &KtFile, expr: u32) -> Option<String> {
        let e = psi::deparenthesize(f, expr);
        if let Some(s) = literal_string(f, e) {
            return Some(s);
        }
        match f.tree.k(e) {
            K::NameRef => std::str::from_utf8(f.text(e)).ok().and_then(|k| self.str_consts.get(k).cloned()),
            K::DotQualified => {
                let (_, sel) = psi::qualified_parts(f, e)?;
                std::str::from_utf8(f.text(sel)).ok().and_then(|k| self.str_consts.get(k).cloned())
            }
            _ => None,
        }
    }

    fn resolve_string_list(&self, f: &KtFile, expr: u32) -> Option<Vec<String>> {
        let e = psi::deparenthesize(f, expr);
        match f.tree.k(e) {
            K::NameRef => std::str::from_utf8(f.text(e)).ok().and_then(|k| self.list_consts.get(k).cloned()),
            K::DotQualified => {
                let (_, sel) = psi::qualified_parts(f, e)?;
                std::str::from_utf8(f.text(sel)).ok().and_then(|k| self.list_consts.get(k).cloned())
            }
            _ => None,
        }
    }
}

/// Extract `rootProject.name = "..."` from `settings.gradle(.kts)` and pair it with the root
/// directory's basename.
pub(super) fn composite_names(root: &Path, scripts: &[(&String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    for (f, text) in scripts {
        if *f != "settings.gradle.kts" && *f != "settings.gradle" {
            continue;
        }
        for line in text.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("rootProject.name") {
                let rest = rest.trim_start();
                if let Some(rhs) = rest.strip_prefix('=') {
                    if let Some(name) = super::quoted(rhs).into_iter().next() {
                        if !name.is_empty() && !name.contains('$') && !out.iter().any(|n| n == name) {
                            out.push(name.to_string());
                        }
                    }
                }
            }
        }
    }
    let dir_name = crate::paths::canonical(root)
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .or_else(|| root.file_name().map(|n| n.to_string_lossy().into_owned()));
    if let Some(d) = dir_name {
        if !d.is_empty() && d != "." && !out.iter().any(|n| n == &d) {
            out.push(d);
        }
    }
    out
}

fn parse_source(ws: &mut KtWorkspace, src: &[u8], file: &str) {
    if file.ends_with(".kts") {
        ws.parse_script(src);
    } else {
        ws.parse(src);
    }
}

fn property_initializer(f: &KtFile, prop: u32) -> Option<u32> {
    let tree = f.tree;
    let name_node = f.name_node(prop)?;
    tree.children(prop)
        .skip_while(|&c| c != name_node)
        .skip(1)
        .find(|&c| !matches!(tree.k(c), K::TypeReference | K::TypeConstraintList | K::PropertyDelegate | K::PropertyAccessor))
}

fn property_getter_expr(f: &KtFile, prop: u32) -> Option<u32> {
    let tree = f.tree;
    for ch in tree.children(prop) {
        if tree.k(ch) == K::PropertyAccessor && f.text_str(ch).trim_start().starts_with("get") {
            return single_body_expr(f, ch);
        }
    }
    None
}

fn function_single_expr(f: &KtFile, func: u32) -> Option<u32> {
    single_body_expr(f, func)
}

fn single_body_expr(f: &KtFile, owner: u32) -> Option<u32> {
    let tree = f.tree;
    if let Some(block) = tree.child(owner, K::Block) {
        let mut stmts = tree.children(block);
        let first = stmts.next()?;
        if stmts.next().is_some() {
            return None;
        }
        if tree.k(first) == K::Return {
            return tree.first_child(first);
        }
        return Some(first);
    }
    // Expression-body (`= expr`): last child after parameter list / type reference.
    tree.children(owner)
        .filter(|&c| !matches!(tree.k(c), K::ValueParameterList | K::TypeReference | K::TypeParameterList | K::ModifierList | K::NameRef | K::Name))
        .last()
}

fn literal_string(f: &KtFile, expr: u32) -> Option<String> {
    let e = psi::deparenthesize(f, expr);
    if f.tree.k(e) != K::StringTemplate {
        return None;
    }
    let raw = f.text_str(e);
    if raw.contains('$') {
        return None;
    }
    raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')).map(str::to_string)
}

fn literal_string_list(f: &KtFile, expr: u32, str_consts: &HashMap<String, String>) -> Option<Vec<String>> {
    let e = psi::deparenthesize(f, expr);
    if f.tree.k(e) != K::Call {
        return None;
    }
    let callee = psi::callee_name(f, e)?;
    if !matches!(callee, b"listOf" | b"setOf" | b"mutableListOf" | b"mutableSetOf" | b"arrayOf") {
        return None;
    }
    let mut out = Vec::new();
    for arg in psi::value_args(f, e) {
        let ae = psi::deparenthesize(f, psi::arg_expression(f, arg)?);
        if let Some(s) = literal_string(f, ae) {
            out.push(s);
        } else if f.tree.k(ae) == K::NameRef {
            let k = std::str::from_utf8(f.text(ae)).ok()?;
            out.push(str_consts.get(k)?.clone());
        } else {
            return None;
        }
    }
    Some(out)
}

fn match_enum_entry_ref(f: &KtFile, expr: u32, enum_ty: &str) -> Option<String> {
    let e = psi::deparenthesize(f, expr);
    match f.tree.k(e) {
        K::NameRef => std::str::from_utf8(f.text(e)).ok().map(str::to_string),
        K::DotQualified => {
            let (recv, sel) = psi::qualified_parts(f, e)?;
            let r = f.text_str(recv);
            if r == enum_ty || r.ends_with(&format!(".{enum_ty}")) {
                std::str::from_utf8(f.text(sel)).ok().map(str::to_string)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn root_dir_resolved_path(f: &KtFile, expr: u32) -> Option<String> {
    let e = psi::deparenthesize(f, expr);
    let raw = f.text_str(e);
    if !(raw.contains("rootDir") || raw.contains("rootProject")) {
        return None;
    }
    if !(raw.contains(".resolve(") || raw.contains(".file(") || raw.contains("File(")) {
        return None;
    }
    let s = super::quoted(raw).into_iter().next()?;
    let parent = raw.contains("rootDir.parent") || raw.contains("rootDir.parentFile");
    let (dir, rooted) = if parent && !s.contains('$') { ("..", false) } else { ("", true) };
    super::resolve_script_path(s, dir, rooted)
}

fn extract_branch_body(f: &KtFile, body: u32, in_block: bool) -> String {
    let raw = f.text_str(body);
    if in_block && f.tree.k(body) == K::Block {
        if let Some(inner) = raw.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            return inner.to_string();
        }
    }
    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specializes_when_and_if_for_current_composite_only() {
        let src = r#"
class LinterPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        val configs = when (target.rootProject.name) {
            "app-a" -> listOf(target.rootDir.resolve("../detekt.yml"), target.rootDir.resolve("detekt-a.yml"))
            "app-b" -> listOf(target.rootDir.resolve("../detekt.yml"), target.rootDir.resolve("detekt-b.yml"))
            else -> listOf(target.rootDir.resolve("../detekt.yml"))
        }
        target.android {
            lint {
                warningsAsErrors = true
                if (target.rootProject.name == "app-a") {
                    error += "ConvertToWebp"
                }
                if (target.name == "special-module") {
                    error += "UnusedResources"
                }
            }
        }
    }
}
"#;
        let f = ("LinterPlugin.kt".to_string(), src.to_string());
        let env_a = CompositeEnv::build(vec!["app-a".into()], &[&f], Path::new("."));
        let out_a = env_a.specialize(src, "LinterPlugin.kt", Path::new("."));
        assert!(out_a.contains("detekt-a.yml"), "{out_a}");
        assert!(!out_a.contains("detekt-b.yml"), "{out_a}");
        assert!(out_a.contains("error += \"ConvertToWebp\""), "{out_a}");
        assert!(!out_a.contains("target.rootProject.name == \"app-a\""), "{out_a}");
        // Per-module condition MUST remain intact!
        assert!(out_a.contains("if (target.name == \"special-module\")"), "{out_a}");

        let env_b = CompositeEnv::build(vec!["app-b".into()], &[&f], Path::new("."));
        let out_b = env_b.specialize(src, "LinterPlugin.kt", Path::new("."));
        assert!(out_b.contains("detekt-b.yml"), "{out_b}");
        assert!(!out_b.contains("detekt-a.yml"), "{out_b}");
        assert!(!out_b.contains("ConvertToWebp"), "{out_b}");
    }

    #[test]
    fn specializes_cross_file_helpers_and_composite_enums() {
        let helper = r#"
enum class Composite(val dirName: String) {
    ALPHA("alpha"),
    BETA("beta"),
}
val Project.isBeta: Boolean get() = rootDir.name == "beta"
val Project.composite: Composite get() = Composite.entries.first { it.dirName == rootDir.name }
"#;
        let plugin = r#"
class P : Plugin<Project> {
    override fun apply(target: Project) {
        when (target.composite) {
            Composite.ALPHA -> minSdk = 28
            Composite.BETA -> minSdk = 29
        }
        if (target.isBeta) {
            error += "ConvertToWebp"
        }
    }
}
"#;
        let f1 = ("Helpers.kt".to_string(), helper.to_string());
        let f2 = ("P.kt".to_string(), plugin.to_string());
        let env = CompositeEnv::build(vec!["beta".into()], &[&f1, &f2], Path::new("."));
        let out = env.specialize(plugin, "P.kt", Path::new("."));
        assert!(out.contains("minSdk = 29"), "{out}");
        assert!(!out.contains("minSdk = 28"), "{out}");
        assert!(out.contains("error += \"ConvertToWebp\""), "{out}");
        assert!(!out.contains("if (target.isBeta)"), "{out}");
    }
}
