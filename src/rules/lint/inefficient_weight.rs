//! lint's `InefficientWeightDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/InefficientWeightDetector.java`.
//! Issues:
//! - DisableBaselineAlignment: Missing baselineAligned attribute (xml-local)
//! - InefficientWeight: Inefficient layout weight (xml-local)
//! - NestedWeights: Nested layout weights (xml-local)
//! - Orientation: Missing explicit orientation (xml-local)
//! - Suspicious0dp: Suspicious 0dp dimension (xml-local)
//!
//! Everything is decided from the `LinearLayout` and its children, except where lint asks what a
//! `style` sets: whether the style of an empty layout gives it an orientation, and what size the
//! style of the one weighted child gives it. Those two are noted as facts, every `<style>` of the
//! project is noted too, and `finish` walks the styles the way lint's `getStyleAttributes` does.
//!
//! lint looks styles up in the project's resources and those of its dependencies. greenlight has the
//! project's sources only, so a style that comes from a library is, to it, a style that does not
//! exist: lint's answer for a style it cannot find. That is what lint itself says unless the
//! library's style sets the very attribute asked for (see the notes on `style_values`).

use crate::rules::prelude::*;
use crate::rules::IssuePhases;

pub const IMPLEMENTED: bool = true;

pub static DISABLE_BASELINE_ALIGNMENT: RuleMeta = RuleMeta {
    id: "DisableBaselineAlignment",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static INEFFICIENT_WEIGHT: RuleMeta = RuleMeta {
    id: "InefficientWeight",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static NESTED_WEIGHTS: RuleMeta = RuleMeta {
    id: "NestedWeights",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ORIENTATION: RuleMeta = RuleMeta {
    id: "Orientation",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static SUSPICIOUS0DP: RuleMeta = RuleMeta {
    id: "Suspicious0dp",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&DISABLE_BASELINE_ALIGNMENT, &INEFFICIENT_WEIGHT, &NESTED_WEIGHTS, &ORIENTATION, &SUSPICIOUS0DP];

/// The phases that serve each of `ISSUES` (`LintCheck::issue_phases`). DisableBaselineAlignment,
/// NestedWeights and Suspicious0dp are reported from the layout alone; InefficientWeight and
/// Orientation also by `finish`, from the layouts' facts and the values files' styles. A run of the
/// first three only (`fix --lint`'s DisableBaselineAlignment) then reads no values file, keeps no
/// fact, and has no project check: a targeted run narrows to its files.
const LAYOUT_ONLY: IssuePhases = IssuePhases { kotlin: false, typed: false, project: false, xml: 1 << XmlKind::Layout as u32, gradle: false, gradle_calls: false };
const WITH_STYLES: IssuePhases = IssuePhases { project: true, xml: 1 << XmlKind::Layout as u32 | 1 << XmlKind::Values as u32, ..LAYOUT_ONLY };
static PHASES: &[IssuePhases] = &[LAYOUT_ONLY, WITH_STYLES, LAYOUT_ONLY, WITH_STYLES, LAYOUT_ONLY];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A `<style>` in a values file: `a` its name, `b` its `parent` attribute, `c` what it sets
/// `android:layout_width` and `android:layout_height` to, separated by a NUL; `n` says which of
/// those (and `parent`, and `android:orientation`) it has.
const STYLE: u16 = 1;
/// An empty `LinearLayout` with an id, no orientation, and a style: `a` the style.
const EMPTY_WITH_STYLE: u16 = 2;
/// The only weighted child of a `LinearLayout`, with a style and without a size in the layout's
/// direction: `a` the style; `n` is 1 when the direction is vertical.
const WEIGHTED_WITH_STYLE: u16 = 3;

const HAS_PARENT: u64 = 1;
const HAS_ORIENTATION: u64 = 2;
const HAS_WIDTH: u64 = 4;
const HAS_HEIGHT: u64 = 8;

/// Where lint's `getElementLocation(element)` points: at the element (its `<`) when the whole of
/// it, end tag included, is on one line, and otherwise at its tag name.
#[inline]
fn element_location(f: &XmlFile, e: u32) -> u32 {
    let el = f.elem(e);
    if f.line_of(el.start) == f.line_of(el.close_end) {
        el.start
    } else {
        el.name_start
    }
}

/// lint's `DefaultSdkInfo.isLayout`, as the baseline check uses it: a RadioGroup is a layout that
/// may well want its baselines aligned, and `<fragment>` and `<include>` count as layouts.
fn counts_as_layout(tag: &[u8]) -> bool {
    match tag {
        b"RadioGroup" => false,
        b"fragment" | b"include" => true,
        b"TabHost" | b"HorizontalScrollView" | b"ViewSwitcher" | b"TabWidget" | b"ViewAnimator" | b"ScrollView" | b"GridView" | b"TableRow"
        | b"ListView" | b"ExpandableListView" | b"MediaController" | b"DialerFilter" | b"ViewFlipper" | b"SlidingDrawer" | b"StackView"
        | b"SearchView" | b"TextSwitcher" | b"AdapterViewFlipper" | b"ImageSwitcher" => true,
        _ => tag.ends_with(b"Layout"),
    }
}

#[inline]
fn has_weight(f: &XmlFile, e: u32) -> bool {
    f.android(e, b"layout_weight").is_some()
}

/// Whether lint has this element down as "inside a weight" when it comes to visit it.
///
/// lint keeps a map from element to flag. Visiting a LinearLayout, it marks each weighted child
/// as inside; and if the layout itself is marked inside it reports the first weighted child and
/// stops marking the rest (it "doesn't warn again" by turning the whole nesting check off for
/// this layout, marking included). So an element is marked when it has a weight, its parent is a
/// LinearLayout, and that parent either is not marked itself or has this element as its first
/// weighted child. The mark is not inherited: a layout without a weight of its own starts afresh.
fn inside_weight(f: &XmlFile, e: u32) -> bool {
    if !has_weight(f, e) {
        return false;
    }
    let Some(parent) = f.parent(e) else { return false };
    if f.name(parent) != b"LinearLayout" {
        return false;
    }
    !inside_weight(f, parent) || f.children(parent).find(|&c| has_weight(f, c)) == Some(e)
}

#[derive(Default)]
pub struct Check;

impl Check {
    fn linear_layout(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        let orientation = f.android_str(e, b"orientation").unwrap_or(b"");
        let vertical = orientation == b"vertical";
        let mut count = 0u32;
        let mut weight_child = None;
        let mut multiple_weights = false;
        for child in f.children(e) {
            count += 1;
            if has_weight(f, child) {
                if weight_child.is_some() {
                    multiple_weights = true;
                } else {
                    weight_child = Some(child);
                }
            }
        }

        if let Some(child) = weight_child {
            if inside_weight(f, e) {
                if let Some(a) = f.android(child, b"layout_weight") {
                    out.report_attr(&NESTED_WEIGHTS, child, a, "Nested weights are bad for performance");
                }
            }
        }

        if orientation.is_empty() {
            if count >= 2 {
                // A child other than the last that fills the width (and has no weight to share it
                // by) pushes the ones after it off screen in a horizontal layout.
                if f.attr(e, b"style").is_none() {
                    let mut left = count - 1;
                    let fills = f.children(e).any(|child| {
                        if left == 0 {
                            return false;
                        }
                        left -= 1;
                        matches!(f.android_str(child, b"layout_width"), Some(b"match_parent" | b"fill_parent")) && !has_weight(f, child)
                    });
                    if fills {
                        out.report(
                            &ORIENTATION,
                            e,
                            f.elem(e).name_start,
                            "Wrong orientation? No orientation specified, and the default is horizontal, yet this layout has multiple children where at least one has `layout_width=\"match_parent\"`",
                        );
                    }
                }
            } else if count == 0 && f.android(e, b"id").is_some() {
                match f.attr_str(e, b"style") {
                    // Whether the style sets the orientation is known when every style is.
                    Some(style) => out.fact(EMPTY_WITH_STYLE, e, f.elem(e).name_start, style, b"", b"", 0),
                    None => out.report(&ORIENTATION, e, f.elem(e).name_start, EMPTY_MESSAGE),
                }
            }
        }

        let Some(weight_child) = weight_child else {
            self.wrong_0dp(f, e, vertical, out);
            return;
        };

        if !vertical && f.android(e, b"baselineAligned").is_none() && f.children(e).all(|child| counts_as_layout(f.name(child))) {
            out.report(&DISABLE_BASELINE_ALIGNMENT, e, f.elem(e).name_start, "Set `android:baselineAligned=\"false\"` on this element for better performance");
        }

        if !multiple_weights {
            let dimension: &[u8] = if vertical { b"layout_height" } else { b"layout_width" };
            match f.android(weight_child, dimension) {
                Some(size) => {
                    let value = f.attr_value(size);
                    if !value.starts_with(b"0") {
                        out.report_attr(&INEFFICIENT_WEIGHT, weight_child, size, weight_message(vertical, value));
                    }
                }
                None => match f.attr_str(weight_child, b"style") {
                    Some(style) => out.fact(WEIGHTED_WITH_STYLE, weight_child, element_location(f, weight_child), style, b"", b"", vertical as u64),
                    None => out.report(&INEFFICIENT_WEIGHT, weight_child, element_location(f, weight_child), weight_message(vertical, b"(undefined)")),
                },
            }
        }

        self.wrong_0dp(f, e, vertical, out);
    }

    /// A size of 0 in the direction the layout does not distribute: the child is invisible.
    fn wrong_0dp(&self, f: &XmlFile, e: u32, vertical: bool, out: &mut Sink) {
        for child in f.children(e) {
            let tag = f.name(child);
            // lint's quirk, throughout this loop: where it means "skip this child" it returns,
            // so the children after a spacer `View`, a custom view, a `Space`, a child hidden on
            // purpose, or simply a child with no zero size, are never looked at.
            if tag == b"View" || tag == b"view" || tag.contains(&b'.') {
                return;
            }
            let width = f.android(child, b"layout_width");
            let height = f.android(child, b"layout_height");
            // Anything that starts with a zero is a zero to lint (`0dp`, `0px`, `0.5dp`).
            let no_width = width.is_some_and(|a| f.attr_value(a).starts_with(b"0"));
            let no_height = height.is_some_and(|a| f.attr_value(a).starts_with(b"0"));
            if !no_height && !no_width {
                return;
            }
            if tag == b"Space" || (no_width && no_height) {
                return;
            }
            let weighted = has_weight(f, child);
            // Exactly one of the two is zero; lint points at that attribute.
            let (zero, opposite) = if no_width { (width, vertical) } else { (height, !vertical) };
            let Some(zero) = zero else { continue };
            if !weighted {
                out.report_attr(&SUSPICIOUS0DP, child, zero, "Suspicious size: this will make the view invisible, should be used with `layout_weight`");
            } else if opposite {
                let intended = if no_width { "layout_height" } else { "layout_width" };
                out.report_attr(&SUSPICIOUS0DP, child, zero, format!("Suspicious size: this will make the view invisible, probably intended for `{intended}`"));
            }
        }
    }

    /// Note a `<style>` of a values file: lint's resource repository, as far as this check asks.
    fn style(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        if f.elem(e).depth != 1 {
            return;
        }
        let Some(name) = f.attr_str(e, b"name") else { return };
        let mut flags = 0;
        let parent = match f.attr_str(e, b"parent") {
            Some(parent) => {
                flags |= HAS_PARENT;
                parent
            }
            None => b"",
        };
        // A later item of the same name replaces an earlier one.
        let (mut width, mut height): (&[u8], &[u8]) = (b"", b"");
        for item in f.children(e) {
            match f.attr_str(item, b"name") {
                Some(b"android:orientation") => flags |= HAS_ORIENTATION,
                Some(b"android:layout_width") => {
                    flags |= HAS_WIDTH;
                    width = f.text(item);
                }
                Some(b"android:layout_height") => {
                    flags |= HAS_HEIGHT;
                    height = f.text(item);
                }
                _ => {}
            }
        }
        if flags & (HAS_WIDTH | HAS_HEIGHT) == 0 {
            out.fact(STYLE, e, f.elem(e).start, name, parent, b"", flags);
        } else {
            let mut sizes = Vec::with_capacity(width.len() + height.len() + 1);
            sizes.extend_from_slice(width);
            sizes.push(0);
            sizes.extend_from_slice(height);
            out.fact(STYLE, e, f.elem(e).start, name, parent, &sizes, flags);
        }
    }
}

const EMPTY_MESSAGE: &str = "No orientation specified, and the default is horizontal. This is a common source of bugs when children are added dynamically.";

fn weight_message(vertical: bool, size: &[u8]) -> String {
    let dimension = if vertical { "layout_height" } else { "layout_width" };
    format!("Use a `{dimension}` of `0dp` instead of `{}` for better performance", String::from_utf8_lossy(size))
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn issue_phases(&self) -> Option<&[IssuePhases]> {
        Some(PHASES)
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Layout, XmlKind::Values]
    }

    fn elements(&self) -> &'static [&'static str] {
        &["LinearLayout", "style"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        match (f.kind, f.name(e)) {
            (XmlKind::Layout, b"LinearLayout") => self.linear_layout(f, e, out),
            (XmlKind::Values, b"style") => self.style(f, e, out),
            _ => {}
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let empties = p.own(EMPTY_WITH_STYLE);
        let weighted = p.own(WEIGHTED_WITH_STYLE);
        if empties.is_empty() && weighted.is_empty() {
            return;
        }
        let styles = Styles::new(p);
        for fact in empties {
            // Reported when the style, and every style it inherits from, is found and none of
            // them sets the orientation.
            if styles.values(p.s(fact.a), Asked::Orientation).is_some_and(|v| v.is_empty()) {
                out.report(&ORIENTATION, fact, EMPTY_MESSAGE);
            }
        }
        for fact in weighted {
            let vertical = fact.n == 1;
            let mut size: &[u8] = b"(undefined)";
            if let Some(values) = styles.values(p.s(fact.a), if vertical { Asked::Height } else { Asked::Width }) {
                // lint's quirk: the last value found wins, and parents come after the style that
                // names them, so a size the style overrides is the one in the message.
                for v in values {
                    size = v;
                    if v.starts_with(b"0") {
                        break;
                    }
                }
            }
            if !size.starts_with(b"0") {
                out.report(&INEFFICIENT_WEIGHT, fact, weight_message(vertical, size));
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Asked {
    Orientation,
    Width,
    Height,
}

/// The project's styles by name, each name's definitions in the order lint's repository holds
/// them: folder by folder (`values`, `values-land`, `values-v21`), file by file.
struct Styles<'p> {
    p: &'p Project<'p>,
    by_name: std::collections::HashMap<&'p [u8], Vec<&'p Fact>>,
}

impl<'p> Styles<'p> {
    fn new(p: &'p Project<'p>) -> Styles<'p> {
        let mut facts: Vec<&Fact> = p.own(STYLE).iter().collect();
        facts.sort_by_key(|x| {
            let path = p.path(x.file);
            let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
            let (res, folder) = dir.rsplit_once('/').unwrap_or(("", dir));
            (!res.ends_with("main/res"), res, folder, file, x.off)
        });
        let mut by_name: std::collections::HashMap<&[u8], Vec<&Fact>> = std::collections::HashMap::new();
        for fact in facts {
            by_name.entry(p.s(fact.a)).or_default().push(fact);
        }
        Styles { p, by_name }
    }

    /// lint's `getStyleAttributes(project, client, styleUrl, ANDROID_URI, attribute)`: the values
    /// the style and the styles it inherits from give an attribute, or `None` where lint returns
    /// null: the reference is not one, it is the framework's, or something on the way is not
    /// found.
    ///
    /// Its ways, kept:
    /// - a parent is followed only when written as a reference (`parent="@style/Base"`); the
    ///   usual `parent="Base"` is not a resource URL to lint and ends the walk there, as does
    ///   `parent=""` and `parent="@android:style/…"`; only `@*android:…` gives up (null);
    /// - without a `parent` attribute the dotted name's prefix is the parent, and must exist;
    /// - a reference to something that is not a style (`?attr/x`, `@layout/y`) and exists in the
    ///   project is "found, sets nothing";
    /// - only items named `android:<attribute>` count.
    fn values(&self, style: &[u8], asked: Asked) -> Option<Vec<&'p [u8]>> {
        let p = self.p;
        let url = parse_ref(style)?;
        if url.is_framework() {
            return None;
        }
        let mut result: Vec<&[u8]> = Vec::new();
        let mut seen: Vec<&[u8]> = Vec::new();
        let mut queue: std::collections::VecDeque<(&[u8], &[u8])> = std::collections::VecDeque::new();
        queue.push_back((url.ty, url.name));
        let mut count = 0;
        while count < 30 {
            let Some((ty, name)) = queue.pop_front() else { break };
            if !seen.contains(&name) {
                seen.push(name);
            }
            if ty != b"style" {
                // Something else by that name: found if the project defines it, and no style.
                if !p.core(core::RES_DEF).iter().any(|d| p.s(d.a) == ty && p.s(d.b) == name) {
                    return None;
                }
                count += 1;
                continue;
            }
            let definitions = self.by_name.get(name)?;
            for def in definitions {
                let (bit, value) = match asked {
                    Asked::Orientation => (HAS_ORIENTATION, &b""[..]),
                    Asked::Width => (HAS_WIDTH, p.s(def.c).split(|&b| b == 0).next().unwrap_or(b"")),
                    Asked::Height => (HAS_HEIGHT, p.s(def.c).split(|&b| b == 0).nth(1).unwrap_or(b"")),
                };
                if def.n & bit != 0 && !result.contains(&value) {
                    result.push(value);
                }
                let parent = p.s(def.b);
                if def.n & HAS_PARENT != 0 {
                    if !parent.starts_with(b"@android:") {
                        if let Some(up) = parse_ref(parent) {
                            if up.is_framework() {
                                return None;
                            }
                            // Whatever type the reference names, lint looks for a style.
                            if !seen.contains(&up.name) {
                                seen.push(up.name);
                                queue.push_back((b"style", up.name));
                            }
                        }
                    }
                } else if let Some(dot) = name.iter().rposition(|&b| b == b'.').filter(|&i| i > 0) {
                    let implicit = &name[..dot];
                    if !seen.contains(&implicit) {
                        seen.push(implicit);
                        queue.push_back((b"style", implicit));
                    }
                }
            }
            count += 1;
        }
        Some(result)
    }
}
