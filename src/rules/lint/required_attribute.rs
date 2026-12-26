//! lint's `RequiredAttributeDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/RequiredAttributeDetector.java`.
//! Issues: RequiredSize (off by default).
//!
//! A view in a layout without `android:layout_width` or `android:layout_height`. Whether one is
//! really missing takes the rest of the project: a style may set it, the `<include>` that pulls
//! the layout in may, code may inflate the layout with no parent. lint walks the resources twice,
//! gathering first; here each element that lacks a size is noted as a fact, with what the
//! project says about sizes, and `finish` decides.
//!
//! lint's quirks, kept:
//!
//! - **A theme silences everything.** If any style that has a `parent` attribute is a theme (its
//!   name, a parent's or a dotted prefix's contains `Theme`), lint assumes the theme may set both
//!   sizes and reports nothing in the whole project.
//! - Styles are looked up by bare name: `@style/X`, `@android:style/X` and `X` are the same style.
//! - A style's items count only when written `android:layout_width` / `android:layout_height`.
//!
//! A view's own sizes are found by namespace (`hasAttributeNS(ANDROID_URI, …)`, any prefix), the
//! percent sizes in the res-auto namespace; names and values are the DOM's (references decoded).
//! - A layout that is included both with and without a size is reported as certain, unless the
//!   layout has variations in other `layout*` folders, when the sizes "*may* be missing".
//!
//! Kotlin: `inflate(R.layout.x, null)` (any function called `inflate`: lint asks no more than
//! that the call resolves) counts as an include that gives both sizes. lint also follows a
//! layout id through local variables and annotations to the call; greenlight sees only an
//! `R.layout.x` written in the argument list. Java sources are not read.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static REQUIRED_SIZE: RuleMeta = RuleMeta {
    id: "RequiredSize",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&REQUIRED_SIZE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// `<style name="a" parent="b">`.
const STYLE_PARENT: u16 = 1;
/// A style sets a size: `a` is the style's name; `n` is `WIDTH` or `HEIGHT`.
const STYLE_SIZE: u16 = 2;
/// A layout is included (or inflated without a parent): `a` is the layout as written
/// (`@layout/x`); `n` says which sizes the include gives.
const INCLUDE: u16 = 3;
/// An element without one of the sizes, at the place lint reports it: `a` is its `style`
/// attribute; `n` says which sizes it has, and the flags below.
const CANDIDATE: u16 = 4;

const WIDTH: u64 = 1;
const HEIGHT: u64 = 2;
/// The element is the layout's root, or a child of a root `<merge>`: an include may size it.
const ROOT: u64 = 4;
/// The parent is a percent layout, where `layout_widthPercent` would do as well.
const PERCENT: u64 = 8;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Layout, XmlKind::Values]
    }

    fn elements(&self) -> &'static [&'static str] {
        ALL
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        // `element.getAttribute(name)`: decoded, empty when absent.
        let get = |e: u32, name: &[u8]| f.value_of(e, name).unwrap_or(std::borrow::Cow::Borrowed(&b""[..]));
        if f.kind == XmlKind::Values {
            let tag = f.name(e);
            if tag == b"style" {
                let parent = get(e, b"parent");
                let name = get(e, b"name");
                if !parent.is_empty() && !name.is_empty() {
                    out.fact(STYLE_PARENT, e, f.elem(e).start, &name, &parent, b"", 0);
                }
            } else if tag == b"item" {
                let Some(style) = f.parent(e).filter(|&p| f.name(p) == b"style") else { return };
                let n = match &*get(e, b"name") {
                    b"android:layout_width" => WIDTH,
                    b"android:layout_height" => HEIGHT,
                    _ => return,
                };
                out.fact(STYLE_SIZE, e, f.elem(e).start, &get(style, b"name"), b"", b"", n);
            }
            return;
        }

        let mut has = 0;
        if f.attr_uri(e, ANDROID_URI, b"layout_width").is_some() {
            has |= WIDTH;
        }
        if f.attr_uri(e, ANDROID_URI, b"layout_height").is_some() {
            has |= HEIGHT;
        }
        let tag = f.name(e);
        if tag == b"include" {
            // What an include gives the layout it includes.
            let layout = get(e, b"layout");
            if !layout.is_empty() {
                out.fact(INCLUDE, e, f.elem(e).start, &layout, b"", b"", has);
            }
            return;
        }
        if has == WIDTH | HEIGHT {
            return;
        }
        // Not views: `<merge>`, and the marker tags (`<requestFocus/>`, `<tag/>`, data binding's,
        // `<aapt:attr>`), which lint knows by their local name (and the last by its namespace).
        if matches!(tag, b"merge") || is_layout_marker(f, e) {
            return;
        }
        let parent = f.parent(e);
        let parent_tag = parent.map(|p| f.name(p)).unwrap_or(b"");
        // These give their children a size.
        if matches!(parent_tag, b"TableLayout" | b"TableRow" | b"GridLayout" | b"android.support.v7.widget.GridLayout" | b"androidx.gridlayout.widget.GridLayout") {
            return;
        }
        let mut flags = 0;
        if parent_tag.starts_with(b"android.support.percent.Percent") {
            flags |= PERCENT;
            if f.attr_uri(e, AUTO_URI, b"layout_widthPercent").is_some() {
                has |= WIDTH;
            }
            if f.attr_uri(e, AUTO_URI, b"layout_heightPercent").is_some() {
                has |= HEIGHT;
            }
            if has == WIDTH | HEIGHT {
                return;
            }
        }
        if parent.is_none() || (parent == f.root() && parent_tag == b"merge") {
            flags |= ROOT;
        }
        // `getElementLocation`: the element if it fits on one line, else its tag name.
        out.fact(CANDIDATE, e, f.element_location(e), &get(e, b"style"), b"", b"", has | flags);
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"inflate")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        // The first argument that is a layout, and a `null` right after it: the view root.
        let mut layout: Option<u32> = None;
        for arg in value_args(f, n) {
            let Some(x) = arg_expression(f, arg) else { continue };
            match layout {
                Some(l) => {
                    if f.tree.k(x) == K::Null {
                        let text = f.text(l);
                        let name = &text[text.iter().rposition(|&b| b == b'.').map_or(0, |i| i + 1)..];
                        let mut url = Vec::with_capacity(16 + name.len());
                        url.extend_from_slice(if text.starts_with(b"android.R.") { b"@android:layout/" } else { b"@layout/" });
                        url.extend_from_slice(name);
                        out.fact(INCLUDE, n, f.span(n).0, &url, b"", b"", WIDTH | HEIGHT);
                    }
                    return;
                }
                None => {
                    if is_layout_ref(f, x) {
                        layout = Some(x);
                    }
                }
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        use std::collections::{HashMap, HashSet};
        let candidates = p.own(CANDIDATE);
        if candidates.is_empty() {
            return;
        }
        // Per module, as lint runs per project. Modules with a candidate, in order.
        let mut modules: Vec<u32> = Vec::new();
        for c in candidates {
            let m = p.module(c.file);
            if !modules.contains(&m) {
                modules.push(m);
            }
        }
        for module in modules {
            // The last definition lint meets wins; it meets a `res` folder's directories by
            // name and their files by name (`values` before `values-night`).
            let mut parents_in_order: Vec<&Fact> = p.own(STYLE_PARENT).iter().filter(|s| p.module(s.file) == module).collect();
            parents_in_order.sort_by(|a, b| visit_order(p.path(a.file)).cmp(&visit_order(p.path(b.file))).then(a.off.cmp(&b.off)));
            let mut parents: HashMap<&[u8], &[u8]> = HashMap::new();
            for s in parents_in_order {
                parents.insert(p.s(s.a), p.s(s.b));
            }
            // A theme may set the sizes for everything: nothing is certain, nothing is reported.
            let mut known: HashMap<&[u8], bool> = HashMap::new();
            if parents.keys().any(|style| is_theme(strip_style_prefix(style), &parents, &mut known, 0)) {
                continue;
            }
            let mut width_styles: HashSet<&[u8]> = HashSet::new();
            let mut height_styles: HashSet<&[u8]> = HashSet::new();
            for s in p.own(STYLE_SIZE).iter().filter(|s| p.module(s.file) == module) {
                if s.n == WIDTH { &mut width_styles } else { &mut height_styles }.insert(p.s(s.a));
            }
            // Layouts included with and without each size.
            let mut with: [HashSet<&[u8]>; 2] = [HashSet::new(), HashSet::new()];
            let mut without: [HashSet<&[u8]>; 2] = [HashSet::new(), HashSet::new()];
            for i in p.own(INCLUDE).iter().filter(|i| p.module(i.file) == module) {
                for (k, bit) in [WIDTH, HEIGHT].into_iter().enumerate() {
                    if i.n & bit != 0 { &mut with[k] } else { &mut without[k] }.insert(p.s(i.a));
                }
            }

            for c in candidates.iter().filter(|c| p.module(c.file) == module) {
                let mut has = [c.n & WIDTH != 0, c.n & HEIGHT != 0];
                let mut certain = true;
                if c.n & ROOT != 0 {
                    let path = p.path(c.file);
                    let file_name = path.rsplit('/').next().unwrap_or(path);
                    let name = format!("@layout/{}", file_name.split('.').next().unwrap_or(file_name));
                    for k in 0..2 {
                        if !has[k] && !with[k].is_empty() {
                            has[k] = with[k].contains(name.as_bytes());
                            if without[k].contains(name.as_bytes()) {
                                // Also included without: missing, unless another variation of
                                // the layout is the one that gets the size.
                                has[k] = false;
                                certain = !has_layout_variations(p, path);
                            }
                        }
                    }
                }
                let style = p.s(c.a);
                if !style.is_empty() {
                    if !has[0] {
                        has[0] = is_size_style(style, &width_styles, &parents);
                    }
                    if !has[1] {
                        has[1] = is_size_style(style, &height_styles, &parents);
                    }
                }
                if has[0] && has[1] {
                    continue;
                }
                let percent = c.n & PERCENT != 0;
                let width = if percent { "`layout_width` or `layout_widthPercent`" } else { "`layout_width`" };
                let height = if percent { "`layout_height` or `layout_heightPercent`" } else { "`layout_height`" };
                let message = if !has[0] && !has[1] {
                    format!("The required {width} and {height} attributes {} missing", if certain { "are" } else { "*may* be" })
                } else {
                    format!("The required {} attribute {} missing", if has[0] { height } else { width }, if certain { "is" } else { "*may* be" })
                };
                out.report(&REQUIRED_SIZE, c, message);
            }
        }
    }
}

/// lint's `isLayoutMarkerTag(element)`: by the element's local name, `<requestFocus>`, `<tag>`
/// and data binding's `<layout>`, `<variable>`, `<data>`, `<import>`; and `<attr>` in the aapt
/// namespace.
fn is_layout_marker(f: &XmlFile, e: u32) -> bool {
    const AAPT_URI: &[u8] = b"http://schemas.android.com/aapt";
    let name = f.name(e);
    let (prefix, local) = match name.iter().position(|&b| b == b':') {
        Some(i) => (&name[..i], &name[i + 1..]),
        None => (&name[..0], name),
    };
    match local {
        b"requestFocus" | b"tag" | b"layout" | b"variable" | b"data" | b"import" => true,
        b"attr" => f.ns_uri(e, prefix) == Some(AAPT_URI),
        _ => false,
    }
}

/// `R.layout.name`, with or without a package in front (`android.R.layout.name`).
fn is_layout_ref(f: &KtFile, x: u32) -> bool {
    if f.tree.k(x) != K::DotQualified {
        return false;
    }
    let text = f.text(x);
    let mut parts = text.rsplit(|&b| b == b'.');
    let (Some(name), Some(ty), Some(r)) = (parts.next(), parts.next(), parts.next()) else { return false };
    !name.is_empty() && ty == b"layout" && r == b"R"
}

fn strip_style_prefix(style: &[u8]) -> &[u8] {
    style.strip_prefix(b"@style/").or_else(|| style.strip_prefix(b"@android:style/")).unwrap_or(style)
}

/// Whether a style is a theme: `Theme` in its name, in a parent's, or in a dotted prefix's.
fn is_theme<'a>(style: &'a [u8], parents: &std::collections::HashMap<&'a [u8], &'a [u8]>, known: &mut std::collections::HashMap<&'a [u8], bool>, depth: u32) -> bool {
    if depth == 30 {
        return false;
    }
    if let Some(&k) = known.get(style) {
        return k;
    }
    if style.windows(5).any(|w| w == b"Theme") {
        known.insert(style, true);
        return true;
    }
    if let Some(&parent) = parents.get(style) {
        if is_theme(strip_style_prefix(parent), parents, known, depth + 1) {
            known.insert(style, true);
            return true;
        }
    }
    if let Some(dot) = style.iter().rposition(|&b| b == b'.').filter(|&i| i > 0) {
        let result = is_theme(&style[..dot], parents, known, depth + 1);
        known.insert(style, result);
        return result;
    }
    false
}

/// Whether a style, one it inherits from (by `parent` or by its dotted name) or one of the
/// framework's known ones sets the size.
fn is_size_style(style: &[u8], sizes: &std::collections::HashSet<&[u8]>, parents: &std::collections::HashMap<&[u8], &[u8]>) -> bool {
    if style == b"?android:attr/listSeparatorTextViewStyle" || style == b"?android/listSeparatorTextViewStyle" || style.starts_with(b"?android:attr/quickContactBadgeStyle") {
        return true;
    }
    if sizes.is_empty() {
        return false;
    }
    fn walk(style: &[u8], sizes: &std::collections::HashSet<&[u8]>, parents: &std::collections::HashMap<&[u8], &[u8]>, depth: u32) -> bool {
        if depth == 30 {
            return false;
        }
        if sizes.contains(style) {
            return true;
        }
        if let Some(&parent) = parents.get(style) {
            if walk(strip_style_prefix(parent), sizes, parents, depth + 1) {
                return true;
            }
        }
        match style.iter().rposition(|&b| b == b'.').filter(|&i| i > 0) {
            Some(dot) => walk(&style[..dot], sizes, parents, depth + 1),
            None => false,
        }
    }
    walk(strip_style_prefix(style), sizes, parents, 0)
}

/// Whether another `layout*` folder beside this file's holds a file of the same name.
fn has_layout_variations(p: &Project, path: &str) -> bool {
    let Some((dir, name)) = path.rsplit_once('/') else { return false };
    let Some((res, _)) = dir.rsplit_once('/') else { return false };
    p.files.iter().any(|f| {
        let other = f.rel.as_str();
        let Some((other_dir, other_name)) = other.rsplit_once('/') else { return false };
        let Some((other_res, folder)) = other_dir.rsplit_once('/') else { return false };
        other_name == name && other_res == res && other_dir != dir && folder.starts_with("layout")
    })
}

/// A resource file's place in lint's walk: its `res` folder, then its directory by name, then
/// its own name (so `values` comes before `values-night`, which a plain path order reverses).
fn visit_order(path: &str) -> (&str, &str, &str) {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    let (res, folder) = dir.rsplit_once('/').unwrap_or(("", dir));
    (res, folder, name)
}
