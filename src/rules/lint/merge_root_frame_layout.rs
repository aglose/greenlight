//! lint's `MergeRootFrameLayoutDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/MergeRootFrameLayoutDetector.kt`.
//! Issues:
//! - MergeRootFrame: FrameLayout can be replaced with <merge> tag (xml-cross)
//!
//! A `<FrameLayout>` that is the root of a layout and adds nothing of its own (no background,
//! foreground, padding, `fitsSystemWindows`) can be a `<merge>`, but only where the layout is
//! used in a place that supplies the FrameLayout: lint warns only about layouts that some layout
//! of the module includes (`<include layout="@layout/x">`) or that code passes to a
//! `setContentView` call. Root frames, includes and calls are noted as facts and matched per
//! module in `finish`.
//!
//! In Kotlin the call is any call named `setContentView` with exactly one argument that is
//! written as `R.layout.x`, however `R` is qualified (`android.R.layout.x` counts too: lint goes
//! by the layout's name alone). References lint only finds by resolving (`import …R.layout.x`,
//! an import alias of `R`) are not seen, and Java sources are not read.
//!
//! A root frame with a `style` is left alone if the style, or a style it inherits from, sets
//! `android:fitsSystemWindows` to `true`. lint follows a `parent` only when it is written as a
//! reference (`@style/Base`; a plain `Base` or `android:Widget` ends the chain), and the dotted
//! name (`Base.Child`) only when there is no `parent` attribute. Styles are looked up among the
//! module's own, then among every module's.
//!
//! When a style of the chain is nowhere to be found, lint gives up on the whole chain and warns,
//! even if a style before it set `fitsSystemWindows`. lint reads the module's libraries too,
//! which greenlight cannot: in a Gradle module a style that is not in the sources is taken to be a
//! library's, setting nothing, and the chain ends there quietly, which is what lint does when it
//! finds the style in a library whose parent is written as a plain name. Only where there is no
//! build file, hence no dependency a style could come from, is a missing style missing for lint
//! as well, and the frame reported.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static MERGE_ROOT_FRAME: RuleMeta = RuleMeta {
    id: "MergeRootFrame",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&MERGE_ROOT_FRAME];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A layout that may be a `<merge>`: `a` the layout's name, `b` the root's `style` (`n` is 1 if
/// it has one).
const FRAME: u16 = 1;
/// A layout that is included or set as a content view: `a` its name.
const USED: u16 = 2;
/// A style: `a` its name, `b` its `parent` attribute, `n` the flags below.
const STYLE: u16 = 3;

const HAS_PARENT: u64 = 1;
const FITS: u64 = 2;

const BLOCKING: &[&[u8]] = &[b"background", b"foreground", b"padding", b"paddingLeft", b"paddingRight", b"paddingTop", b"paddingBottom"];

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
        &["include", "FrameLayout", "style"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        let el = f.elem(e);
        match f.name(e) {
            // Not in the `android:` namespace; layouts of the framework (`@android:layout/…`) are
            // not the module's.
            b"include" if f.kind == XmlKind::Layout => {
                if let Some(layout) = f.attr_str(e, b"layout").and_then(|v| v.strip_prefix(b"@layout/")) {
                    out.fact(USED, e, el.start, layout, b"", b"", 0);
                }
            }
            b"FrameLayout" if f.kind == XmlKind::Layout && f.parent(e).is_none() => {
                let mut gravity = false;
                let (mut width, mut height): (&[u8], &[u8]) = (b"", b"");
                for a in f.attrs(e) {
                    if !f.is_android(a) {
                        continue;
                    }
                    let name = f.local(a);
                    // lint's list of paddings has no `paddingStart`, `paddingEnd`,
                    // `paddingHorizontal` or `paddingVertical`.
                    if BLOCKING.contains(&name) || (name == b"fitsSystemWindows" && f.attr_value(a) == b"true") {
                        return;
                    }
                    match name {
                        b"layout_gravity" => gravity = true,
                        b"layout_width" => width = f.attr_value(a),
                        b"layout_height" => height = f.attr_value(a),
                        _ => {}
                    }
                }
                // A gravity matters unless the frame fills its parent anyway.
                let fills = |v: &[u8]| v == b"match_parent" || v == b"fill_parent";
                if gravity && !(fills(width) && fills(height)) {
                    return;
                }
                let style = f.attr_str(e, b"style");
                out.fact(FRAME, e, el.start, f.stem().as_bytes(), style.unwrap_or(b""), b"", style.is_some() as u64);
            }
            b"style" if f.kind == XmlKind::Values && el.depth == 1 && f.name(0) == b"resources" => {
                let Some(name) = f.attr_str(e, b"name") else { return };
                let parent = f.attr_str(e, b"parent");
                let mut flags = if parent.is_some() { HAS_PARENT } else { 0 };
                if el.has_child_elems
                    && f.children(e).any(|item| {
                        f.name(item) == b"item" && f.attr_str(item, b"name") == Some(b"android:fitsSystemWindows") && super::px_usage::resource_value(f, item).as_ref() == b"true"
                    })
                {
                    flags |= FITS;
                }
                out.fact(STYLE, e, el.start, name, parent.unwrap_or(b""), b"", flags);
            }
            _ => {}
        }
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"setContentView")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        // One argument in all, a trailing lambda being one too.
        let tree = &f.tree;
        let mut only = None;
        for c in tree.children(n) {
            match tree.k(c) {
                K::ValueArgumentList => {
                    for arg in tree.children(c) {
                        if tree.k(arg) == K::ValueArgument {
                            if only.is_some() {
                                return;
                            }
                            only = Some(arg);
                        }
                    }
                }
                K::LambdaArgument => return,
                _ => {}
            }
        }
        let Some(expr) = only.and_then(|arg| arg_expression(f, arg)) else { return };
        // `R.layout.name`, or the same after a package.
        if tree.k(expr) != K::DotQualified {
            return;
        }
        let Some((r_layout, name)) = qualified_parts(f, expr) else { return };
        if tree.k(name) != K::NameRef || tree.k(r_layout) != K::DotQualified {
            return;
        }
        let Some((r, layout)) = qualified_parts(f, r_layout) else { return };
        if tree.k(layout) != K::NameRef || f.text(layout) != b"layout" {
            return;
        }
        let r = match tree.k(r) {
            K::DotQualified => match qualified_parts(f, r) {
                Some((package, r)) if is_names(f, package) => r,
                _ => return,
            },
            _ => r,
        };
        if tree.k(r) == K::NameRef && f.text(r) == b"R" {
            out.fact(USED, n, f.span(n).0, f.text(name), b"", b"", 0);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let frames = p.own(FRAME);
        let used = p.own(USED);
        if frames.is_empty() || used.is_empty() {
            return;
        }
        let used: std::collections::HashSet<(u32, &[u8])> = used.iter().map(|u| (p.module(u.file), p.s(u.a))).collect();
        let mut styles: Option<std::collections::HashMap<&[u8], Vec<&Fact>>> = None;
        for frame in frames {
            let module = p.module(frame.file);
            if !used.contains(&(module, p.s(frame.a))) {
                continue;
            }
            if frame.n != 0 {
                let styles = styles.get_or_insert_with(|| {
                    let mut by_name: std::collections::HashMap<&[u8], Vec<&Fact>> = std::collections::HashMap::new();
                    for s in p.own(STYLE) {
                        by_name.entry(p.s(s.a)).or_default().push(s);
                    }
                    by_name
                });
                if fits_system_windows(p, styles, module, p.s(frame.b)) {
                    continue;
                }
            }
            out.report(&MERGE_ROOT_FRAME, frame, "This `<FrameLayout>` can be replaced with a `<merge>` tag");
        }
    }
}

/// A chain of plain names: `com.example`.
fn is_names(f: &KtFile, n: u32) -> bool {
    match f.tree.k(n) {
        K::NameRef => true,
        K::DotQualified => match qualified_parts(f, n) {
            Some((a, b)) => f.tree.k(b) == K::NameRef && is_names(f, a),
            None => false,
        },
        _ => false,
    }
}

/// lint's `getStyleAttributes(…, "fitsSystemWindows")` and `any { it.value == "true" }`: whether
/// the style a `style` attribute names, or one it inherits from, sets `android:fitsSystemWindows`.
fn fits_system_windows(p: &Project, styles: &std::collections::HashMap<&[u8], Vec<&Fact>>, module: u32, url: &[u8]) -> bool {
    // Only a reference to a style of the project can be followed: `@style/Name`.
    let Some(style) = parse_ref(url) else { return false };
    if style.is_framework() || style.ty != b"style" {
        return false;
    }
    let mut queue: std::collections::VecDeque<&[u8]> = std::collections::VecDeque::new();
    let mut seen: Vec<&[u8]> = vec![style.name];
    queue.push_back(style.name);
    let mut found = false;
    // lint looks at 30 styles at most.
    for _ in 0..30 {
        let Some(name) = queue.pop_front() else { break };
        let Some(all) = styles.get(name) else {
            // Not in the sources. Without a build file there are no libraries it could be in:
            // lint cannot resolve it either and gives up. Otherwise it is a library's.
            if module == u32::MAX {
                return false;
            }
            continue;
        };
        // Every definition of the name (one per configuration): the module's own, or failing
        // that whichever module has it.
        let own = all.iter().any(|s| p.module(s.file) == module);
        for s in all.iter().filter(|s| !own || p.module(s.file) == module) {
            found |= s.n & FITS != 0;
            if s.n & HAS_PARENT != 0 {
                let parent = p.s(s.b);
                if !parent.starts_with(b"@android:") {
                    if let Some(parent) = parse_ref(parent) {
                        // A private framework style (`@*android:style/…`): lint gives up.
                        if parent.is_framework() {
                            return false;
                        }
                        if !seen.contains(&parent.name) {
                            seen.push(parent.name);
                            queue.push_back(parent.name);
                        }
                    }
                }
            } else if let Some(dot) = name.iter().rposition(|&b| b == b'.').filter(|&i| i > 0) {
                let parent = &name[..dot];
                if !seen.contains(&parent) {
                    seen.push(parent);
                    queue.push_back(parent);
                }
            }
        }
    }
    found
}
