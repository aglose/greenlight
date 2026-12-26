//! lint's `LayoutInflationDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/LayoutInflationDetector.kt`.
//! Issues:
//! - InflateParams: Layout Inflation without a Parent (xml-cross)
//!
//! A call `x.inflate(R.<type>.<name>, null, …)` (any method named `inflate`, with a receiver and at
//! least two arguments, the second the `null` literal, the first a resource reference) is reported
//! at the `null` when a layout file of that name has a root element with an attribute whose local
//! name starts with `layout_` (in any namespace), unless the call is made for an alert dialog.
//! lint gathers both in a full analysis and decides after the root project
//! (`afterCheckRootProject`); here the calls and the layouts are facts decided in `finish`: on
//! lint's command line across the project, in a Gradle build (each module analysed on its own)
//! within the call's module.
//!
//! lint visits only calls it resolves. A call named `inflate` in code that compiles resolves to
//! some method of that name, and lint asks nothing of which one, so the name is taken as it is.
//!
//! `isUsedWithAlertDialog`: when the call is inside a variable's declaration, lint looks for that
//! variable passed to a `setView` call with a receiver in the enclosing method, and asks whether
//! the receiver's type is an alert dialog builder. That takes the receiver's type: where such a
//! `setView` is found the call is not decided (not reported). Not ported: a layout named by a
//! simple name imported from `R.layout` (lint resolves it), and Java sources (not parsed).

use crate::rules::prelude::*;

use super::remote_view::{call_location, r_reference};

pub const IMPLEMENTED: bool = true;

pub static INFLATE_PARAMS: RuleMeta = RuleMeta {
    id: "InflateParams",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&INFLATE_PARAMS];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// An `inflate` call passing `null` as the root, noted at the `null`: `a` the layout's name.
const CALL: u16 = 1;

/// A layout whose root element has layout parameters: `a` its base name.
const ROOT_PARAMS: u16 = 2;

const MESSAGE: &str = "Avoid passing `null` as the view root (needed to resolve layout parameters on the inflated layout's root element)";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"inflate")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() || call_location(f, n) == f.span(n).0 {
            // No receiver (`node.receiver ?: return`).
            return;
        }
        let args: Vec<u32> = value_args(f, n).collect();
        // A trailing lambda as the second argument is not `null`.
        if args.len() < 2 {
            return;
        }
        let (Some(first), Some(second)) = (arg_expression(f, args[0]), arg_expression(f, args[1])) else { return };
        if f.tree.k(second) != K::Null {
            return;
        }
        let Some(r) = r_reference(f, first) else { return };
        if used_with_setview(f, n) {
            return;
        }
        out.fact(CALL, n, f.span(second).0, &r.name, b"", b"", 0);
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Layout]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        let Some(root) = f.root() else { return };
        // `attribute.localName`: null for an unprefixed attribute.
        if f.attrs(root).iter().any(|a| f.dom_local_name(a).is_some_and(|l| l.starts_with(b"layout_"))) {
            let file = f.path.rsplit('/').next().unwrap_or(f.path);
            // `getBaseName`: up to the first `.`, if it is not the first character.
            let base = match file.find('.') {
                Some(i) if i > 0 => &file[..i],
                _ => file,
            };
            out.fact(ROOT_PARAMS, root, 0, base.as_bytes(), b"", b"", 0);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let calls = p.own(CALL);
        if calls.is_empty() {
            return;
        }
        let layouts = p.own(ROOT_PARAMS);
        for call in calls {
            let global = p.module_info(call.file).is_none();
            let module = p.module(call.file);
            if layouts.iter().any(|l| p.s(l.a) == p.s(call.a) && (global || p.module(l.file) == module)) {
                out.report(&INFLATE_PARAMS, call, MESSAGE);
            }
        }
    }
}

/// Whether `isUsedWithAlertDialog` would need a type: the call is in a variable's declaration, and
/// the method around that variable passes a reference of its name straight to a `setView` call
/// that has a receiver.
fn used_with_setview(f: &KtFile, call: u32) -> bool {
    // `getParentOfType(UVariable)`. A property accessor is a method of the class in UAST, not
    // part of its property: past one, its property is not a parent.
    let mut cur = f.tree.parent_of(call);
    let mut variable = None;
    while let Some(n) = cur {
        match f.tree.k(n) {
            K::Property | K::ValueParameter | K::DestructuringDeclaration => {
                variable = Some(n);
                break;
            }
            K::PropertyAccessor => {
                cur = f.tree.parent_of(n).and_then(|p| f.tree.parent_of(p));
                continue;
            }
            _ => {}
        }
        cur = f.tree.parent_of(n);
    }
    let Some(variable) = variable else { return false };
    // `getParentOfType(UMethod)` of the variable: a named function, a constructor, an accessor
    // (an anonymous function is a lambda in UAST). Init blocks and primary constructors go into
    // the constructor in UAST: their whole class is searched, which can only leave more undecided.
    let mut cur = f.tree.parent_of(variable);
    let mut scope = None;
    while let Some(n) = cur {
        match f.tree.k(n) {
            K::Fun if f.name(n).is_some() => {
                scope = Some(n);
                break;
            }
            K::SecondaryConstructor | K::PropertyAccessor => {
                scope = Some(n);
                break;
            }
            K::ClassInitializer | K::PrimaryConstructor => {
                scope = f.tree.ancestor(n, &[K::Class, K::ObjectDeclaration]);
                break;
            }
            _ => {}
        }
        cur = f.tree.parent_of(n);
    }
    let Some(scope) = scope else { return false };
    let names: Vec<&[u8]> = match f.tree.k(variable) {
        K::DestructuringDeclaration => f.tree.children(variable).filter(|&c| f.tree.k(c) == K::DestructuringEntry).filter_map(|c| f.name(c)).collect(),
        _ => f.name(variable).into_iter().collect(),
    };
    if names.is_empty() {
        return false;
    }
    for n in f.tree.descendants(scope) {
        if f.tree.k(n) != K::NameRef || !names.contains(&strip_ticks(f.text(n))) {
            continue;
        }
        // `node.uastParent as? UCallExpression`: a plain argument of the call.
        let Some(arg) = f.tree.parent_of(n).filter(|&a| f.tree.k(a) == K::ValueArgument) else { continue };
        let Some(c) = f.tree.parent_of(arg).and_then(|l| f.tree.parent_of(l)).filter(|&c| f.tree.k(c) == K::Call) else { continue };
        if callee_name(f, c) == Some(b"setView") && call_location(f, c) != f.span(c).0 {
            return true;
        }
    }
    false
}

fn strip_ticks(t: &[u8]) -> &[u8] {
    if t.len() > 2 && t[0] == b'`' {
        &t[1..t.len() - 1]
    } else {
        t
    }
}
