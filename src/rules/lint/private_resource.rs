//! lint's `PrivateResourceDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/PrivateResourceDetector.java` and
//! `sdk-common` `com/android/ide/common/repository/ResourceVisibilityLookup.java`.
//! Issues:
//! - PrivateResource: Using private resources (kotlin + xml + files + project model)
//!
//! Flags references to (`@string/x`, `?attr/x`, `R.string.x`) and overrides of (`<string name="x">`
//! without `tools:override="true"`, or unqualified `res/<folder>/<name>.xml`/bitmap files)
//! resources marked private by an external AAR library in `.greenlight/model`. A library resource
//! is private when the AAR ships a `public.txt` (even empty), declares the resource in `R.txt`,
//! and omits it from `public.txt` (and no other dependency exposes it as public).
//! Stays silent when `.greenlight/model` is absent (matching CLI lint's `ResourceVisibilityLookup.NONE`).

use crate::classpath::zip::{Store, Zip};
use crate::engine::FileKind;
use crate::project::core;
use crate::rules::prelude::*;
use crate::sem::fx::{FxMap, FxSet};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

pub const IMPLEMENTED: bool = true;

pub static PRIVATE_RESOURCE: RuleMeta = RuleMeta {
    id: "PrivateResource",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&PRIVATE_RESOURCE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A Kotlin `R.<type>.<name>` reference (`a` = type, `b` = name, `c` = explicit/imported R package if foreign-candidate).
const KT_REF: u16 = 1;
/// An XML attribute resource reference (`a` = type, `b` = name, `n` = line << 32 | col).
const XML_ATTR_REF: u16 = 2;
/// An XML `<resources>` direct-child declaration (`a` = type, `b` = field_name, `c` = "1" if `tools:override="true"`, `n` = line << 32 | col).
const XML_VALUE_OVERRIDE: u16 = 3;
/// An XML `<style>`/`<array>`/`<plurals>` item text reference (`a` = type, `b` = name, `n` = line << 32 | col).
const XML_TEXT_REF: u16 = 4;
/// A manifest `package` attribute (`a` = package name).
const MANIFEST_PKG: u16 = 5;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::DotQualified]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if !out.is_enabled(&PRIVATE_RESOURCE) {
            return;
        }
        // Match `<recv>.<type>.<name>` where `<recv>` is `R` or `<pkg>.R`.
        let tree = f.tree;
        let Some((lhs, name_node)) = qualified_parts(f, n) else { return };
        if tree.k(name_node) != K::NameRef || tree.k(lhs) != K::DotQualified {
            return;
        }
        let Some((r_node, ty_node)) = qualified_parts(f, lhs) else { return };
        if tree.k(ty_node) != K::NameRef {
            return;
        }
        let ty = f.text(ty_node);
        if ty == b"id" || !is_r_class_type(ty) {
            return;
        }
        let name = f.text(name_node);
        if name.is_empty() {
            return;
        }
        let file_pkg = package_name(f);
        let foreign_pkg: &[u8] = if tree.k(r_node) == K::NameRef && f.text(r_node) == b"R" {
            // Unqualified `R`: skip if `android.R` is imported; otherwise check imported `*.R`.
            if let Some(imp) = imported(f, b"R") {
                if imp == b"android.R" {
                    return;
                }
                let imp_pkg = imp.strip_suffix(b".R").unwrap_or(b"");
                if !imp_pkg.is_empty() && !same_or_prefix_pkg(imp_pkg, file_pkg) {
                    imp_pkg
                } else {
                    b""
                }
            } else {
                b""
            }
        } else if tree.k(r_node) == K::DotQualified {
            let Some((pkg_node, r_sel)) = qualified_parts(f, r_node) else { return };
            if tree.k(r_sel) != K::NameRef || f.text(r_sel) != b"R" {
                return;
            }
            let pkg = f.text(pkg_node);
            if pkg == b"android" {
                return;
            }
            if !same_or_prefix_pkg(pkg, file_pkg) {
                pkg
            } else {
                b""
            }
        } else {
            return;
        };
        // lint's location is the whole reference (`R.string.name`, `pkg.R.string.name`).
        out.fact(KT_REF, n, f.span(n).0, ty, name, foreign_pkg, 0);
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        ALL_XML
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        if !out.is_enabled(&PRIVATE_RESOURCE) {
            return;
        }
        let Some(root) = f.root() else { return };
        if f.kind == XmlKind::Manifest {
            if let Some(a) = f.attr(root, b"package") {
                let pkg = f.value(a);
                if !pkg.is_empty() {
                    out.fact(MANIFEST_PKG, root, a.name_start, &pkg, b"", b"", 0);
                }
            }
            return;
        }
        for e in f.elems() {
            for a in f.attrs(e) {
                let val = f.value(a);
                if let Some(r) = parse_ref(&val) {
                    if !r.is_framework() && r.ty != b"id" && is_resource_type(r.ty) {
                        let (line, col) = f.value_line_col(a);
                        out.fact(XML_ATTR_REF, e, a.value_start, r.ty, r.name, b"", (line as u64) << 32 | col as u64);
                    }
                }
            }
            let tag = f.name(e);
            if tag == b"resources" {
                for child in f.children(e) {
                    let Some(name_attr) = f.attr(child, b"name") else { continue };
                    let Some(ty) = value_type(f, child) else { continue };
                    if ty == b"id" || !is_resource_type(ty) {
                        continue;
                    }
                    let raw_name = f.value(name_attr);
                    let fname = field_name(&raw_name);
                    let tools_override = f.tools_attr(child, b"override").is_some_and(|a| f.value(a).as_ref() == b"true");
                    let (line, col) = f.value_line_col(name_attr);
                    let flag_bytes: &[u8] = if tools_override { b"1" } else { b"" };
                    out.fact(
                        XML_VALUE_OVERRIDE,
                        child,
                        name_attr.value_start,
                        ty,
                        &fname,
                        flag_bytes,
                        (line as u64) << 32 | col as u64,
                    );
                }
            } else if matches!(tag, b"style" | b"array" | b"string-array" | b"integer-array" | b"plurals") {
                for child in f.children(e) {
                    for tn in f.text_nodes(child) {
                        let val = f.node_value(&tn);
                        if let Some(idx) = val.windows(6).position(|w| w == b"?attr/") {
                            let attr_name = java_trim(&val[idx + 6..]);
                            if !attr_name.is_empty() {
                                let pos = f.text_location(&tn);
                                out.fact(XML_TEXT_REF, child, pos.off, b"attr", attr_name, b"", (pos.line as u64) << 32 | pos.col as u64);
                            }
                        } else if let Some(first) = val.iter().find(|b| !b.is_ascii_whitespace()) {
                            if *first == b'@' {
                                let trimmed = java_trim(&val);
                                if let Some(r) = parse_ref(trimmed) {
                                    if !r.is_framework() && r.ty != b"id" && is_resource_type(r.ty) {
                                        let pos = f.text_location(&tn);
                                        out.fact(XML_TEXT_REF, child, pos.off, r.ty, r.name, b"", (pos.line as u64) << 32 | pos.col as u64);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        if !out.is_enabled(&PRIVATE_RESOURCE) {
            return;
        }
        let Some(model) = p.model.as_deref() else { return };
        if p.modules.is_empty() {
            return;
        }

        // Build per-module resource visibility lookups from AAR `public.txt` / `R.txt`.
        let loads = Loads::preload(model, p.modules);
        let mut vis_by_module: Vec<Option<ModuleVisibility>> = Vec::with_capacity(p.modules.len());
        let mut any_private = false;
        for dir in p.modules {
            let v = model.find_module(dir).and_then(|mm| ModuleVisibility::load(model, mm, &loads));
            if v.as_ref().is_some_and(|mv| !mv.is_empty()) {
                any_private = true;
            }
            vis_by_module.push(v);
        }
        if !any_private {
            return;
        }

        // Fast global filter: hash of every `(ty_idx, name)` that is private in at least one
        // library on any module's classpath. Any reference not in this set cannot be private in
        // any module, avoiding per-library lookups and unnecessary `local_defs` construction.
        let mut global_private: FxSet<u64> = FxSet::default();
        let mut seen_pairs: FxSet<(usize, usize)> = FxSet::default();
        for vis in vis_by_module.iter().flatten() {
            for lib in &vis.libs {
                let (Some(public), Some(all)) = (&lib.public, &lib.all) else { continue };
                let pair = (Arc::as_ptr(all) as usize, Arc::as_ptr(public) as usize);
                if !seen_pairs.insert(pair) {
                    continue;
                }
                for (ty_idx, names) in all.0.iter().enumerate() {
                    if names.is_empty() {
                        continue;
                    }
                    let pub_names = &public.0[ty_idx];
                    for name in names {
                        if !pub_names.contains(name) {
                            global_private.insert(res_key(ty_idx, name));
                        }
                    }
                }
            }
        }
        if global_private.is_empty() {
            return;
        }

        // Per-module manifest package names (to avoid classifying own-module `import pkg.R` as foreign).
        let mut mod_pkgs: FxMap<u32, HashSet<Vec<u8>>> = FxMap::default();
        for fact in p.own(MANIFEST_PKG) {
            if !p.in_test_sources(fact.file) {
                mod_pkgs.entry(p.module(fact.file)).or_default().insert(p.s(fact.a).to_vec());
            }
        }

        // Resources defined in each module (local RES_DEF + value overrides) to match `referencedInMain`.
        // Only resources that could possibly hit `global_private` ever need to be recorded.
        let mut local_defs: FxMap<u32, FxSet<(usize, Box<str>)>> = FxMap::default();
        for def in p.core(core::RES_DEF) {
            let Some(ty_idx) = res_type_idx(p.s(def.a)) else { continue };
            let raw_field = field_name(p.s(def.b));
            let name = String::from_utf8_lossy(&raw_field);
            if !global_private.contains(&res_key(ty_idx, &name)) {
                continue;
            }
            if p.in_test_sources(def.file) {
                continue;
            }
            let m = p.module(def.file);
            if m == u32::MAX {
                continue;
            }
            local_defs.entry(m).or_default().insert((ty_idx, name.into_owned().into_boxed_str()));
        }

        // Whether module `m` (with `itself`), or a module it depends on, directly or through
        // others, defines the resource.
        let defined_in = |m: u32, itself: bool, ty_idx: usize, name: &str| -> bool {
            let mut stack: Vec<u32> = if itself { vec![m] } else { p.module_info.get(m as usize).map(|mi| mi.dependencies.clone()).unwrap_or_default() };
            let mut seen = FxSet::default();
            let key: (usize, Box<str>) = (ty_idx, name.into());
            while let Some(cur) = stack.pop() {
                if !seen.insert(cur) {
                    continue;
                }
                if local_defs.get(&cur).is_some_and(|s| s.contains(&key)) {
                    return true;
                }
                if let Some(mi) = p.module_info.get(cur as usize) {
                    stack.extend(mi.dependencies.iter().copied());
                }
            }
            false
        };
        let defined_in_module_or_deps = |m: u32, ty_idx: usize, name: &str| defined_in(m, true, ty_idx, name);
        // `Project.getResourceVisibility`: the module's lookup is made of every library it depends
        // on, and the Android library modules it depends on are among them, with every resource
        // they define public (they declare none private). So what such a module defines is no
        // module's private resource (measured with AGP 9.3.2: a layout's reference to a library's
        // private resource that a dependency module also defines is not reported).
        let public_in_deps = |m: u32, ty_idx: usize, name: &str| defined_in(m, false, ty_idx, name);

        // Deliberate `tools:override="true"` value declarations in each module.
        let mut deliberate_overrides: FxMap<u32, FxSet<(usize, Box<str>)>> = FxMap::default();
        for fact in p.own(XML_VALUE_OVERRIDE) {
            if !p.s(fact.c).is_empty() && !p.in_test_sources(fact.file) {
                let Some(ty_idx) = res_type_idx(p.s(fact.a)) else { continue };
                let name = p.str(fact.b);
                if !global_private.contains(&res_key(ty_idx, name)) {
                    continue;
                }
                let m = p.module(fact.file);
                if m != u32::MAX {
                    deliberate_overrides
                        .entry(m)
                        .or_default()
                        .insert((ty_idx, name.into()));
                }
            }
        }
        let is_deliberate_override = |m: u32, ty_idx: usize, name: &str| -> bool {
            if deliberate_overrides.is_empty() {
                return false;
            }
            let mut stack = vec![m];
            let mut seen = FxSet::default();
            let key: (usize, Box<str>) = (ty_idx, name.into());
            while let Some(cur) = stack.pop() {
                if !seen.insert(cur) {
                    continue;
                }
                if deliberate_overrides.get(&cur).is_some_and(|s| s.contains(&key)) {
                    return true;
                }
                if let Some(mi) = p.module_info.get(cur as usize) {
                    stack.extend(mi.dependencies.iter().copied());
                }
            }
            false
        };

        // 1. XML attribute references.
        for fact in p.own(XML_ATTR_REF) {
            let (ty, raw_name) = (p.str(fact.a), p.str(fact.b));
            let Some(ty_idx) = res_type_idx(ty.as_bytes()) else { continue };
            let fname_cow = field_name_str(raw_name);
            if !global_private.contains(&res_key(ty_idx, &fname_cow)) {
                continue;
            }
            if p.in_test_sources(fact.file) || out.suppressed_at(&PRIVATE_RESOURCE, fact) {
                continue;
            }
            let m = p.module(fact.file);
            let Some(Some(vis)) = vis_by_module.get(m as usize) else { continue };
            if let Some(lib) = vis.private_in(ty_idx, &fname_cow) {
                if is_deliberate_override(m, ty_idx, &fname_cow) || public_in_deps(m, ty_idx, &fname_cow) {
                    continue;
                }
                let (line, col) = ((fact.n >> 32) as u32, fact.n as u32);
                out.report_at(&PRIVATE_RESOURCE, fact.file, line, col, usage_msg(ty, raw_name, lib));
            }
        }

        // 2. XML `<resources>` value overrides.
        for fact in p.own(XML_VALUE_OVERRIDE) {
            if !p.s(fact.c).is_empty() {
                continue;
            }
            let (ty, name) = (p.str(fact.a), p.str(fact.b));
            let Some(ty_idx) = res_type_idx(ty.as_bytes()) else { continue };
            if !global_private.contains(&res_key(ty_idx, name)) {
                continue;
            }
            if p.in_test_sources(fact.file) || out.suppressed_at(&PRIVATE_RESOURCE, fact) {
                continue;
            }
            let m = p.module(fact.file);
            let Some(Some(vis)) = vis_by_module.get(m as usize) else { continue };
            if let Some(lib) = vis.private_in(ty_idx, name).filter(|_| !public_in_deps(m, ty_idx, name)) {
                let (line, col) = ((fact.n >> 32) as u32, fact.n as u32);
                out.report_at(&PRIVATE_RESOURCE, fact.file, line, col, override_msg(ty, name, lib));
            }
        }

        // 3. XML `<style>`/`<array>`/`<plurals>` item text references.
        for fact in p.own(XML_TEXT_REF) {
            let (ty, raw_name) = (p.str(fact.a), p.str(fact.b));
            let Some(ty_idx) = res_type_idx(ty.as_bytes()) else { continue };
            let fname_cow = field_name_str(raw_name);
            if !global_private.contains(&res_key(ty_idx, &fname_cow)) {
                continue;
            }
            if p.in_test_sources(fact.file) || out.suppressed_at(&PRIVATE_RESOURCE, fact) {
                continue;
            }
            let m = p.module(fact.file);
            let Some(Some(vis)) = vis_by_module.get(m as usize) else { continue };
            if let Some(lib) = vis.private_in(ty_idx, &fname_cow) {
                if is_deliberate_override(m, ty_idx, &fname_cow) || public_in_deps(m, ty_idx, &fname_cow) {
                    continue;
                }
                let (line, col) = ((fact.n >> 32) as u32, fact.n as u32);
                out.report_at(&PRIVATE_RESOURCE, fact.file, line, col, usage_msg(ty, raw_name, lib));
            }
        }

        // 4. Kotlin `R.<type>.<name>` references.
        for fact in p.own(KT_REF) {
            let (ty, name) = (p.str(fact.a), p.str(fact.b));
            let Some(ty_idx) = res_type_idx(ty.as_bytes()) else { continue };
            if !global_private.contains(&res_key(ty_idx, name)) {
                continue;
            }
            if p.in_test_sources(fact.file) || out.suppressed_at(&PRIVATE_RESOURCE, fact) {
                continue;
            }
            let m = p.module(fact.file);
            let Some(Some(vis)) = vis_by_module.get(m as usize) else { continue };
            let Some(lib) = vis.private_in(ty_idx, name) else { continue };
            let r_pkg = p.s(fact.c);
            let is_foreign = !r_pkg.is_empty()
                && !mod_pkgs.values().any(|pkgs| pkgs.contains(r_pkg));
            if !is_foreign && defined_in_module_or_deps(m, ty_idx, name) {
                continue;
            }
            // `filterIncident` (lint run by the Android Gradle plugin, module by module): the main
            // project, or one of the modules it depends on, defining the resource drops it
            // (`referencedInMain`, `LOCAL_DEPENDENCIES`). The main project is the module, or each
            // one that checks it as a dependency (`checkDependencies`): reported if one would.
            if p.main_modules(fact.file).into_iter().all(|main| defined_in_module_or_deps(main, ty_idx, name)) {
                continue;
            }
            out.report(&PRIVATE_RESOURCE, fact, usage_msg(ty, name, lib));
        }

        // 5. File-based resource overrides (`beforeCheckFile`): unqualified `res/<folder>/<name>.xml` or bitmap.
        for (idx, sf) in p.files.iter().enumerate() {
            let file_idx = idx as u32;
            let eligible = match sf.kind {
                FileKind::Xml(k) => !matches!(k, XmlKind::Manifest | XmlKind::Values),
                FileKind::Asset => is_bitmap_file(&sf.rel),
                _ => false,
            };
            if !eligible {
                continue;
            }
            let Some((folder, file_name)) = res_folder_and_name(&sf.rel) else { continue };
            if folder.contains('-') || folder == "values" {
                continue;
            }
            let Some(ty) = folder_resource_type(folder) else { continue };
            let Some(ty_idx) = res_type_idx(ty.as_bytes()) else { continue };
            let base = lint_base_name(file_name);
            let fname_cow = field_name_str(base);
            if !global_private.contains(&res_key(ty_idx, &fname_cow)) {
                continue;
            }
            if p.in_test_sources(file_idx) {
                continue;
            }
            let m = p.module(file_idx);
            let Some(Some(vis)) = vis_by_module.get(m as usize) else { continue };
            if let Some(lib) = vis.private_in(ty_idx, &fname_cow).filter(|_| !public_in_deps(m, ty_idx, &fname_cow)) {
                if !out.ignored_at_file(&PRIVATE_RESOURCE, file_idx) {
                    out.report_file(&PRIVATE_RESOURCE, file_idx, override_msg(ty, &fname_cow, lib));
                }
            }
        }
    }
}

fn usage_msg(ty: &str, name: &str, lib: &str) -> String {
    format!("The resource `@{ty}/{name}` is marked as private in {lib}")
}

fn override_msg(ty: &str, name: &str, lib: &str) -> String {
    format!("Overriding `@{ty}/{name}` which is marked as private in {lib}. If deliberate, use tools:override=\"true\", otherwise pick a different name.")
}

fn same_or_prefix_pkg(pkg: &[u8], file_pkg: &[u8]) -> bool {
    pkg == file_pkg || file_pkg.strip_prefix(pkg).is_some_and(|rest| rest.starts_with(b"."))
}

fn is_bitmap_file(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".webp") || lower.ends_with(".gif") || lower.ends_with(".bmp")
}

fn res_folder_and_name(rel: &str) -> Option<(&str, &str)> {
    let (parent, name) = rel.rsplit_once('/')?;
    let (_, folder) = parent.rsplit_once('/').unwrap_or(("", parent));
    Some((folder, name))
}

fn lint_base_name(file_name: &str) -> &str {
    match file_name.find('.') {
        Some(0) | None => file_name,
        Some(i) => &file_name[..i],
    }
}

fn folder_resource_type(folder: &str) -> Option<&'static str> {
    Some(match folder {
        "anim" => "anim",
        "animator" => "animator",
        "color" => "color",
        "drawable" => "drawable",
        "font" => "font",
        "interpolator" => "interpolator",
        "layout" => "layout",
        "menu" => "menu",
        "mipmap" => "mipmap",
        "navigation" => "navigation",
        "raw" => "raw",
        "transition" => "transition",
        "xml" => "xml",
        _ => return None,
    })
}

fn res_type_idx(t: &[u8]) -> Option<usize> {
    Some(match t {
        b"anim" => 0,
        b"animator" => 1,
        b"array" => 2,
        b"attr" => 3,
        b"bool" => 4,
        b"color" => 5,
        b"dimen" => 6,
        b"drawable" => 7,
        b"font" => 8,
        b"fraction" => 9,
        b"id" => 10,
        b"integer" => 11,
        b"interpolator" => 12,
        b"layout" => 13,
        b"menu" => 14,
        b"mipmap" => 15,
        b"navigation" => 16,
        b"plurals" => 17,
        b"raw" => 18,
        b"string" => 19,
        b"style" => 20,
        b"styleable" => 21,
        b"transition" => 22,
        b"xml" => 23,
        _ => return None,
    })
}

fn is_resource_type(t: &[u8]) -> bool {
    res_type_idx(t).is_some()
}

fn is_r_class_type(t: &[u8]) -> bool {
    is_resource_type(t)
}

#[inline]
fn res_key(ty_idx: usize, name: &str) -> u64 {
    (ty_idx as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ crate::rules::name_hash(name.as_bytes())
}

fn field_name_str(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.as_bytes().iter().any(|&b| b == b'.' || b == b'-' || b == b':') {
        std::borrow::Cow::Borrowed(s)
    } else {
        std::borrow::Cow::Owned(String::from_utf8_lossy(&field_name(s.as_bytes())).into_owned())
    }
}

// --- AAR ResourceVisibilityLookup (public.txt + R.txt) ----------------------------------------

/// `(type, name)` pairs indexed by the 24 fixed Android resource types with `FxSet` buckets.
struct ResSet([FxSet<Box<str>>; 24]);

impl Default for ResSet {
    fn default() -> Self {
        Self(std::array::from_fn(|_| FxSet::default()))
    }
}

impl ResSet {
    #[inline]
    fn has(&self, ty_idx: usize, name: &str) -> bool {
        self.0[ty_idx].contains(name)
    }

    #[inline]
    fn insert(&mut self, ty_idx: usize, name: Box<str>) {
        self.0[ty_idx].insert(name);
    }
}

#[derive(Clone)]
struct LibVisibility {
    coordinates: String,
    /// `None` if `public.txt` does not exist (all library resources are public).
    public: Option<Arc<ResSet>>,
    /// `None` if `R.txt` does not exist.
    all: Option<Arc<ResSet>>,
}

impl LibVisibility {
    fn is_empty(&self) -> bool {
        self.public.is_none()
    }

    #[inline]
    fn is_known(&self, ty_idx: usize, name: &str) -> bool {
        self.all.as_ref().is_some_and(|a| a.has(ty_idx, name))
    }

    #[cfg(test)]
    fn is_private(&self, ty: &str, name: &str) -> bool {
        let Some(ty_idx) = res_type_idx(ty.as_bytes()) else { return false };
        let (Some(public), Some(all)) = (&self.public, &self.all) else { return false };
        all.has(ty_idx, name) && !public.has(ty_idx, name)
    }
}

struct ModuleVisibility {
    libs: Vec<LibVisibility>,
}

/// Preloaded `public.txt` / `R.txt` sets across all unique AARs and manifest directories,
/// indexed directly by `model.artifacts` / `model.lib_manifests` slot (O(1), zero `PathBuf` hashing).
#[derive(Default)]
struct Loads {
    libs: Vec<Option<LibVisibility>>,
    dirs: Vec<Option<LibVisibility>>,
}

impl Loads {
    fn preload(model: &crate::model::Model, modules: &[String]) -> Loads {
        let mut need_lib = vec![false; model.artifacts.len()];
        let mut need_dir = vec![false; model.lib_manifests.len()];
        for dir in modules {
            let Some(mm) = model.find_module(dir) else { continue };
            for (cfg, ids) in &mm.classpaths {
                if cfg.to_ascii_lowercase().contains("test") {
                    continue;
                }
                for &idx in ids {
                    if let Some(slot) = need_lib.get_mut(idx) {
                        *slot = true;
                    }
                }
            }
            for (cfg, ids) in &mm.manifests {
                if cfg.to_ascii_lowercase().contains("test") {
                    continue;
                }
                for &idx in ids {
                    if let Some(slot) = need_dir.get_mut(idx) {
                        *slot = true;
                    }
                }
            }
        }
        let lib_idxs: Vec<usize> = need_lib.iter().enumerate().filter_map(|(i, &b)| b.then_some(i)).collect();
        let dir_idxs: Vec<usize> = need_dir.iter().enumerate().filter_map(|(i, &b)| b.then_some(i)).collect();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);

        let mut libs: Vec<Option<LibVisibility>> = vec![None; model.artifacts.len()];
        if !lib_idxs.is_empty() {
            let t = threads.min(lib_idxs.len());
            let loaded: Vec<(usize, Option<LibVisibility>)> = if t <= 1 || lib_idxs.len() < 8 {
                lib_idxs.iter().map(|&idx| {
                    let art = &model.artifacts[idx];
                    (idx, load_lib_visibility(&art.coordinates, &art.path))
                }).collect()
            } else {
                let next = std::sync::atomic::AtomicUsize::new(0);
                std::thread::scope(|s| {
                    let mut hs = Vec::with_capacity(t);
                    for _ in 0..t {
                        let (next, lib_idxs) = (&next, &lib_idxs);
                        hs.push(s.spawn(move || {
                            let mut local = Vec::new();
                            loop {
                                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                let Some(&idx) = lib_idxs.get(i) else { return local };
                                let art = &model.artifacts[idx];
                                local.push((idx, load_lib_visibility(&art.coordinates, &art.path)));
                            }
                        }));
                    }
                    hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
                })
            };
            for (idx, lv) in loaded {
                libs[idx] = lv;
            }
        }

        let mut dirs: Vec<Option<LibVisibility>> = vec![None; model.lib_manifests.len()];
        if !dir_idxs.is_empty() {
            let t = threads.min(dir_idxs.len());
            let loaded: Vec<(usize, Option<LibVisibility>)> = if t <= 1 || dir_idxs.len() < 8 {
                dir_idxs.iter().map(|&idx| {
                    let art = &model.lib_manifests[idx];
                    let lv = art.path.parent().and_then(|p| load_dir_visibility(&art.coordinates, p));
                    (idx, lv)
                }).collect()
            } else {
                let next = std::sync::atomic::AtomicUsize::new(0);
                std::thread::scope(|s| {
                    let mut hs = Vec::with_capacity(t);
                    for _ in 0..t {
                        let (next, dir_idxs) = (&next, &dir_idxs);
                        hs.push(s.spawn(move || {
                            let mut local = Vec::new();
                            loop {
                                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                let Some(&idx) = dir_idxs.get(i) else { return local };
                                let art = &model.lib_manifests[idx];
                                let lv = art.path.parent().and_then(|p| load_dir_visibility(&art.coordinates, p));
                                local.push((idx, lv));
                            }
                        }));
                    }
                    hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
                })
            };
            for (idx, lv) in loaded {
                dirs[idx] = lv;
            }
        }

        Loads { libs, dirs }
    }

    #[inline]
    fn lib(&self, idx: usize) -> Option<&LibVisibility> {
        self.libs.get(idx).and_then(|v| v.as_ref())
    }

    #[inline]
    fn dir(&self, idx: usize) -> Option<&LibVisibility> {
        self.dirs.get(idx).and_then(|v| v.as_ref())
    }
}

impl ModuleVisibility {
    fn load(model: &crate::model::Model, mm: &crate::model::Module, loads: &Loads) -> Option<ModuleVisibility> {
        let mut libs: Vec<LibVisibility> = Vec::new();
        let mut seen_coords: FxSet<&str> = FxSet::default();

        // 1. Check artifacts on main compile classpaths (`.aar` zip archives or unpacked `classes.jar`).
        for (cfg, ids) in &mm.classpaths {
            if cfg.to_ascii_lowercase().contains("test") {
                continue;
            }
            for &idx in ids {
                let Some(art) = model.artifacts.get(idx) else { continue };
                if !art.coordinates.is_empty() && !seen_coords.insert(art.coordinates.as_str()) {
                    continue;
                }
                if let Some(lv) = loads.lib(idx) {
                    libs.push(lv.clone());
                }
            }
        }

        // 2. Also check unpacked AAR manifest directories in `lib_manifests` (where Gradle unpacks
        //    `public.txt` and `R.txt` beside `AndroidManifest.xml`).
        for (cfg, ids) in &mm.manifests {
            if cfg.to_ascii_lowercase().contains("test") {
                continue;
            }
            for &idx in ids {
                let Some(art) = model.lib_manifests.get(idx) else { continue };
                if let Some(lv) = loads.dir(idx) {
                    if let Some(existing) = libs.iter_mut().find(|l| l.coordinates == art.coordinates) {
                        if existing.public.is_none() && lv.public.is_some() {
                            existing.public = lv.public.clone();
                        }
                        if existing.all.is_none() && lv.all.is_some() {
                            existing.all = lv.all.clone();
                        }
                    } else {
                        libs.push(lv.clone());
                    }
                }
            }
        }

        (!libs.is_empty()).then_some(ModuleVisibility { libs })
    }

    fn is_empty(&self) -> bool {
        self.libs.iter().all(|l| l.is_empty())
    }

    /// Mirrors `ResourceVisibilityLookup.create(List)` (`LibraryResourceVisibility` for 1 lib,
    /// `MultipleLibraryResourceVisibility` for >1 libs), in a single pass over `self.libs`.
    fn private_in(&self, ty_idx: usize, name: &str) -> Option<&str> {
        if ty_idx == 10 || self.libs.is_empty() {
            return None;
        }
        let mut first_private: Option<&str> = None;
        for l in &self.libs {
            if l.is_known(ty_idx, name) {
                // If any library knows this resource and exposes it as public (or has no
                // `public.txt`), `MultipleLibraryResourceVisibility` treats it as public.
                if l.public.as_ref().is_none_or(|p| p.has(ty_idx, name)) {
                    return None;
                }
                if first_private.is_none() {
                    first_private = Some(if l.coordinates.is_empty() { "the library" } else { l.coordinates.as_str() });
                }
            }
        }
        first_private
    }
}

fn load_lib_visibility(coords: &str, path: &Path) -> Option<LibVisibility> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("aar")) && path.is_file() {
        let (public_bytes, r_bytes) = read_aar_visibility_entries(path)?;
        let public = public_bytes.as_deref().map(|b| Arc::new(parse_public_txt(b)));
        let all = r_bytes.as_deref().map(|b| Arc::new(parse_r_txt(b)));
        if public.is_none() && all.is_none() {
            return None;
        }
        return Some(LibVisibility { coordinates: coords.to_string(), public, all });
    }
    // Unpacked Gradle AAR transform (`.../transformed/<aar>/jars/classes.jar` or `.../classes.jar`).
    for ancestor in path.ancestors().skip(1).take(2) {
        if let Some(lv) = load_dir_visibility(coords, ancestor) {
            return Some(lv);
        }
    }
    None
}

fn load_dir_visibility(coords: &str, dir: &Path) -> Option<LibVisibility> {
    let pub_path = dir.join("public.txt");
    let r_path = dir.join("R.txt");
    let public = if pub_path.is_file() { std::fs::read(&pub_path).ok().map(|b| Arc::new(parse_public_txt(&b))) } else { None };
    let all = if r_path.is_file() { std::fs::read(&r_path).ok().map(|b| Arc::new(parse_r_txt(&b))) } else { None };
    if public.is_none() && all.is_none() {
        return None;
    }
    Some(LibVisibility { coordinates: coords.to_string(), public, all })
}

/// Parse `public.txt` (`ResourceVisibilityLookup$LibraryResourceVisibility.computeVisibilityMap`):
/// each line is `<type> <name>` (with `.` replaced by `_`).
fn parse_public_txt(bytes: &[u8]) -> ResSet {
    let mut set = ResSet::default();
    let text = String::from_utf8_lossy(bytes);
    for line in text.lines() {
        let Some((ty, rest)) = line.split_once(' ') else { continue };
        let Some(ty_idx) = res_type_idx(ty.as_bytes()) else { continue };
        let trimmed = rest.trim_end_matches('\r');
        if trimmed.is_empty() {
            continue;
        }
        let name: Box<str> = if trimmed.as_bytes().contains(&b'.') {
            trimmed.replace('.', "_").into_boxed_str()
        } else {
            Box::from(trimmed)
        };
        set.insert(ty_idx, name);
    }
    set
}

/// Parse `R.txt` (`ResourceVisibilityLookup.readSymbolFile`):
/// lines starting with `int <type> <name> ...` (skipping `int[] styleable ...`).
fn parse_r_txt(bytes: &[u8]) -> ResSet {
    let mut set = ResSet::default();
    let text = String::from_utf8_lossy(bytes);
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("int ") else { continue };
        let Some((ty, rest)) = rest.split_once(' ') else { continue };
        let Some(ty_idx) = res_type_idx(ty.as_bytes()) else { continue };
        let name = rest.split(' ').next().unwrap_or("").trim_end_matches('\r');
        if !name.is_empty() {
            set.insert(ty_idx, Box::from(name));
        }
    }
    set
}

/// Reads only `public.txt` and `R.txt` from an `.aar` archive via its ZIP central directory
/// (without reading the entire `.aar` file into memory).
fn read_aar_visibility_entries(path: &Path) -> Option<(Option<Vec<u8>>, Option<Vec<u8>>)> {
    let file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let zip = Zip::open(Store::File(file, len)).ok()?;
    let mut pub_at = None;
    let mut r_at = None;
    for (at, name) in zip.entries() {
        if name == b"public.txt" {
            pub_at = Some(at);
            if r_at.is_some() {
                break;
            }
        } else if name == b"R.txt" {
            r_at = Some(at);
            if pub_at.is_some() {
                break;
            }
        }
    }
    let mut inflated = 0u64;
    let public_txt = pub_at.and_then(|at| zip.read(at, &mut inflated).ok());
    let r_txt = r_at.and_then(|at| zip.read(at, &mut inflated).ok());
    Some((public_txt, r_txt))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal ZIP archive with DEFLATE (method 8) non-compressed deflate blocks so
    /// `extract_zip_entry` exercises `crate::classpath::inflate::inflate` deterministically.
    fn write_deflated_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, data) in entries {
            let mut defl = Vec::with_capacity(5 + data.len());
            let len = data.len() as u16;
            defl.push(0x01); // BFINAL=1, BTYPE=00 (stored deflate block)
            defl.extend_from_slice(&len.to_le_bytes());
            defl.extend_from_slice(&(!len).to_le_bytes());
            defl.extend_from_slice(data);

            let local_off = out.len() as u32;
            let name_b = name.as_bytes();
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&8u16.to_le_bytes()); // method = deflate
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(defl.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_b);
            out.extend_from_slice(&defl);

            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&8u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&(defl.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&local_off.to_le_bytes());
            cd.extend_from_slice(name_b);
        }
        let cd_off = out.len() as u32;
        let cd_size = cd.len() as u32;
        out.extend_from_slice(&cd);
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn reads_deflated_aar_public_and_r_txt() {
        let path = std::env::temp_dir().join(format!("greenlight-deflated-aar-{}.aar", std::process::id()));
        write_deflated_zip(
            &path,
            &[
                ("public.txt", b"string pub_one\nstyle Theme.App\n"),
                ("R.txt", b"int string pub_one 0x1\nint string priv_one 0x2\nint style Theme_App 0x3\nint[] styleable Foo { 0x1 }\n"),
            ],
        );
        let lv = load_lib_visibility("com.ex:lib:1.0.0", &path).unwrap();
        assert!(!lv.is_private("string", "pub_one"));
        assert!(lv.is_private("string", "priv_one"));
        assert!(!lv.is_private("style", "Theme_App"));
        assert!(!lv.is_private("styleable", "Foo"));
        let _ = std::fs::remove_file(&path);

        // If the CI lint classpath is present, also verify real Huffman-deflated `appcompat-*.aar`.
        if let Ok(cp) = std::env::var("GREENLIGHT_TEST_LINT_CLASSPATH") {
            if let Ok(text) = std::fs::read_to_string(cp) {
                if let Some(line) = text.lines().find(|l| l.contains("appcompat-") && l.ends_with(".aar")) {
                    let lv = load_lib_visibility("androidx.appcompat:appcompat:1.7.1", Path::new(line.trim())).unwrap();
                    assert!(!lv.is_empty());
                    assert!(!lv.is_private("attr", "colorPrimary"));
                    assert!(lv.is_private("bool", "abc_action_bar_embed_tabs"));
                }
            }
        }
    }
}
