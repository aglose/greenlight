//! lint's `NegativeMarginDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/NegativeMarginDetector.java`.
//! Issues:
//! - NegativeMargin: Negative Margins (xml-local, off by default)
//!
//! A margin is negative when its value, trimmed, starts with `-`. lint looks at:
//! - the seven `layout_margin…` attributes it lists (not `layout_marginHorizontal` or
//!   `layout_marginVertical`), in any namespace or none;
//! - the items of a `<style>` whose name starts with `android:layout_margin` (which does take in
//!   `android:layout_marginHorizontal`), reported at the item's text;
//! - either of those given as `@dimen/x`, where a definition of `x` is negative: the use and the
//!   negative definitions are noted as facts and matched in `finish`. lint names the first
//!   negative definition its resource repository lists: the module's own (`values` first, then
//!   the other folders by name), then those of the project modules it depends on, then the
//!   libraries'. `px_usage::DimenLookup` says where greenlight can tell which.
//!
//! Quirk kept: a `<style>` is no longer looked at after a margin item whose first node is not
//! text, or whose text is followed by a comment or element (lint's loop `return`s).
//!
//! Dimensions defined in a library (AAR) are not looked up, nor in a module where `DimenLookup`
//! cannot tell which definition lint takes.

use super::px_usage::{decoded, defines_dimen, display_path, first_node, resource_value, text_location, trim, DimenLookup, FirstNode};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static NEGATIVE_MARGIN: RuleMeta = RuleMeta {
    id: "NegativeMargin",
    origin: Origin::Lint,
    set: "Usability",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&NEGATIVE_MARGIN];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A margin given as `@dimen/NAME`: `a` the name.
const USE: u16 = 1;
/// A dimension with a negative value: `a` its name, `b` its value.
const DEFINITION: u16 = 2;

const MESSAGE: &str = "Margin values should not be negative";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Layout, XmlKind::Values]
    }

    fn attributes(&self) -> &'static [&'static str] {
        &["layout_margin", "layout_marginLeft", "layout_marginTop", "layout_marginRight", "layout_marginBottom", "layout_marginStart", "layout_marginEnd"]
    }

    fn elements(&self) -> &'static [&'static str] {
        &["style", "dimen", "item"]
    }

    fn attribute(&self, f: &XmlFile, e: u32, a: &Attr, out: &mut Sink) {
        let v = f.attr_value(a);
        if trim(v).starts_with(b"-") {
            out.report_attr(&NEGATIVE_MARGIN, e, a, MESSAGE);
        } else if let Some(dimen) = v.strip_prefix(b"@dimen/") {
            out.fact(USE, e, a.name_start, dimen, b"", b"", 0);
        }
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        if f.kind != XmlKind::Values {
            return;
        }
        if f.name(e) != b"style" {
            // A dimension a margin may refer to.
            if let Some(name) = defines_dimen(f, e) {
                let value = resource_value(f, e);
                if trim(&value).starts_with(b"-") {
                    out.fact(DEFINITION, e, name.name_start, f.attr_value(name), &value, b"", 0);
                }
            }
            return;
        }
        for item in f.children(e) {
            if f.name(item) != b"item" {
                continue;
            }
            let is_margin = f.attr_str(item, b"name").and_then(|n| n.strip_prefix(b"android:")).is_some_and(|n| n.starts_with(b"layout_margin"));
            if !is_margin {
                continue;
            }
            match first_node(f, item) {
                FirstNode::None => {}
                FirstNode::Other => return,
                FirstNode::Text { raw, start, alone } => {
                    let text = decoded(raw);
                    if trim(&text).starts_with(b"-") {
                        out.report(&NEGATIVE_MARGIN, item, text_location(raw, start), MESSAGE);
                    } else if let Some(dimen) = text.strip_prefix(b"@dimen/") {
                        // Not trimmed: a reference on a line of its own names nothing.
                        out.fact(USE, item, start, dimen, b"", b"", 0);
                    }
                    if !alone {
                        return;
                    }
                }
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let uses = p.own(USE);
        if uses.is_empty() {
            return;
        }
        let mut lookup = DimenLookup::new(p, p.own(DEFINITION), |_: &Fact| false);
        for u in uses {
            let Some(d) = lookup.find(p.module(u.file), p.s(u.a)) else { continue };
            // The parenthesis is not closed in lint's message either.
            out.report(
                &NEGATIVE_MARGIN,
                u,
                format!("{MESSAGE} (`@dimen/{}` is defined as `{}` in `{}`", p.str(u.a), p.str(d.b), display_path(p.path(d.file))),
            );
        }
    }
}
