//! Androidx recyclerview lint (RecyclerViewIssueRegistry): the checks that ship inside the library's AAR (its `lint.jar`).
//!
//! Source: androidx `recyclerview/recyclerview-lint` (`InvalidSetHasFixedSizeDetector`), checked
//! against recyclerview 1.4.0's `lint.jar` (`lint-args` beside each fixture's `expected.xml`).
//! Issues: InvalidSetHasFixedSize.
//!
//! The detector notes, from the module's layouts (visited before its sources), the ids of
//! `<androidx.recyclerview.widget.RecyclerView>`s declared `@+id/…` with `wrap_content` as width
//! or height. Then, for each `setHasFixedSize(true)` that resolves to RecyclerView's, it walks up
//! from the call's receiver (`parentsWithSelf`), visiting each ancestor's whole subtree for
//! `findViewById(…)` calls whose argument is one of those ids, and reports once for every such
//! call in the first ancestor that has any (so a call whose own block has none is reported once
//! for each match in the enclosing function, or class, or file), at the `setHasFixedSize` call.
//! Measured with lint 9.6: the subtree visit counts a call once even inside an assignment to a
//! Java bean property, takes in default parameter values, `init` blocks, getters, lambdas and
//! local functions, and leaves out a member property's delegate (`by lazy { … }`). The issue's
//! severity is fatal (an error here).
//!
//! greenlight decides the receiver's type only where the source spells it out (a name declared with
//! the type `RecyclerView`: see `androidx_appcompat::typed_receiver`), the argument when it is
//! the literal `true`, and a `findViewById` argument when it is `R.id.name` (any `R`, as lint's
//! `ResourceEvaluator` takes it); a `findViewById` with any other argument, or in another
//! delegate or a supertype's or delegating constructor's arguments, at or below the level where
//! lint would stop makes the count unknown, and greenlight reports nothing for that call. Layout ids
//! are matched within the module (lint keeps them per analysis). The library's presence is
//! implied by the receiver's type. Java sources are not parsed.

use super::androidx_appcompat::typed_receiver;
use super::chrome_os_source::{call_start, type_is_one_of, visit_count};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static INVALID_SET_HAS_FIXED_SIZE: RuleMeta = RuleMeta {
    id: "InvalidSetHasFixedSize",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&INVALID_SET_HAS_FIXED_SIZE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const RECYCLER_VIEW: &str = "androidx.recyclerview.widget.RecyclerView";
const MSG: &str = "When using `setHasFixedSize() in an `RecyclerView`, `wrap_content` cannot be used as a value for `size` in the scrolling direction.";

/// Facts. A layout's RecyclerView with a `wrap_content` size: `a` its id's name.
const WRAP_ID: u16 = 1;
/// A `setHasFixedSize(true)` on a RecyclerView: `a` the `findViewById` calls of the file, one per
/// line as `level name` (`level`: the first ancestor of the receiver, counted from it, whose
/// subtree holds the call; `name`: the id, or `?` when not known), `n` how many times lint visits
/// the call.
const FIXED_SIZE: u16 = 2;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Layout]
    }

    fn elements(&self) -> &'static [&'static str] {
        &[RECYCLER_VIEW]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        let Some(id) = f.attr_uri(e, ANDROID_URI, b"id") else { return };
        let value = |name: &[u8]| f.attr_uri(e, ANDROID_URI, name).map(|a| f.value(a));
        let wrap = |v: Option<std::borrow::Cow<[u8]>>| v.is_some_and(|v| v.as_ref() == b"wrap_content");
        if !(wrap(value(b"layout_height")) || wrap(value(b"layout_width"))) {
            return;
        }
        // `Regex("@\\+id/(.*)").matchEntire(id)`: `.` does not match a line terminator.
        let id = f.value(id);
        let Some(name) = id.strip_prefix(b"@+id/") else { return };
        if name.iter().any(|&b| matches!(b, b'\n' | b'\r')) || contains_java_line_terminator(name) {
            return;
        }
        out.fact(WRAP_ID, e, f.elem(e).start, name, b"", b"", 0);
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"setHasFixedSize")
    }

    fn node(&self, f: &KtFile, call: u32, out: &mut Sink) {
        if callee_name(f, call) != self.call_name() {
            return;
        }
        let Some(q) = f.tree.parent_of(call) else { return };
        if !matches!(f.tree.k(q), K::DotQualified | K::SafeQualified) || f.tree.last_child(q) != Some(call) {
            return;
        }
        let Some(recv) = f.tree.first_child(q) else { return };
        if !typed_receiver(f, recv).is_some_and(|t| type_is_one_of(f, t, &[RECYCLER_VIEW])) {
            return;
        }
        let mut args = value_args(f, call);
        let (Some(arg), None) = (args.next(), args.next()) else { return };
        let Some(arg) = arg_expression(f, arg) else { return };
        let arg = deparenthesize(f, arg);
        if f.tree.k(arg) != K::BoolConst || f.text(arg) != b"true" {
            return;
        }
        let Some(times) = visit_count(f, call) else { return };
        // The receiver and its ancestors, innermost first.
        let mut chain = vec![recv];
        let mut cur = recv;
        while let Some(p) = f.tree.parent_of(cur) {
            chain.push(p);
            cur = p;
        }
        let mut lines = Vec::new();
        for c in 0..f.tree.len() {
            if f.tree.k(c) != K::Call || callee_name(f, c) != Some(b"findViewById".as_slice()) {
                continue;
            }
            // The call and its ancestors; the first of the receiver's chain among them.
            let mut own = vec![c];
            let mut up = c;
            while let Some(p) = f.tree.parent_of(up) {
                own.push(p);
                up = p;
            }
            let Some(level) = chain.iter().position(|a| own.contains(a)) else { continue };
            // UAST leaves a member property's delegate out of the class (measured); elsewhere,
            // and in a supertype's or another constructor's arguments, greenlight does not know.
            let mut known = true;
            for &a in &own {
                match f.tree.k(a) {
                    K::PropertyDelegate => known = false,
                    K::SuperTypeCallEntry | K::DelegatedSuperTypeEntry | K::ConstructorDelegationCall => known = false,
                    _ => {}
                }
            }
            let member_delegate = own.iter().any(|&a| {
                f.tree.k(a) == K::PropertyDelegate
                    && f.tree.parent_of(a).and_then(|p| f.tree.parent_of(p)).is_some_and(|b| f.tree.k(b) == K::ClassBody)
            });
            if member_delegate {
                continue;
            }
            let name = if known {
                value_args(f, c).next().and_then(|a| arg_expression(f, a)).and_then(|a| id_name(f, deparenthesize(f, a)))
            } else {
                None
            };
            lines.extend_from_slice(level.to_string().as_bytes());
            lines.push(b' ');
            lines.extend_from_slice(name.unwrap_or(b"?"));
            lines.push(b'\n');
        }
        if lines.is_empty() {
            return;
        }
        out.fact(FIXED_SIZE, call, call_start(f, call), &lines, b"", b"", times as u64);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let ids = p.own(WRAP_ID);
        if ids.is_empty() {
            return;
        }
        for fact in p.own(FIXED_SIZE) {
            let m = p.module(fact.file);
            let wrapped = |name: &[u8]| ids.iter().any(|i| p.module(i.file) == m && p.s(i.a) == name);
            let calls: Vec<(usize, &[u8])> = p
                .s(fact.a)
                .split(|&b| b == b'\n')
                .filter(|l| !l.is_empty())
                .filter_map(|l| {
                    let sp = l.iter().position(|&b| b == b' ')?;
                    let level = std::str::from_utf8(&l[..sp]).ok()?.parse().ok()?;
                    Some((level, &l[sp + 1..]))
                })
                .collect();
            let Some(level) = calls.iter().filter(|(_, n)| *n != b"?" && wrapped(n)).map(|(l, _)| *l).min() else { continue };
            if calls.iter().any(|(l, n)| *l <= level && *n == b"?") {
                continue;
            }
            let count = calls.iter().filter(|(l, n)| *l == level && wrapped(n)).count() as u64;
            for _ in 0..count * fact.n {
                out.report(&INVALID_SET_HAS_FIXED_SIZE, fact, MSG);
            }
        }
    }
}

/// `R.id.name` (behind any qualifier: `android.R.id.name`, `pkg.R.id.name`): the name.
fn id_name<'a>(f: &KtFile<'a>, e: u32) -> Option<&'a [u8]> {
    if f.tree.k(e) != K::DotQualified {
        return None;
    }
    let (recv, sel) = qualified_parts(f, e)?;
    if f.tree.k(sel) != K::NameRef || f.tree.k(recv) != K::DotQualified {
        return None;
    }
    let (r, id) = qualified_parts(f, recv)?;
    if f.tree.k(id) != K::NameRef || f.text(id) != b"id" {
        return None;
    }
    let r_name = match f.tree.k(r) {
        K::NameRef => f.text(r),
        K::DotQualified => f.text(qualified_parts(f, r)?.1),
        _ => return None,
    };
    (r_name == b"R").then(|| f.text(sel))
}

/// Java's line terminators other than `\n` and `\r` (`.` in a pattern does not match them):
/// U+0085, U+2028, U+2029.
fn contains_java_line_terminator(s: &[u8]) -> bool {
    s.windows(2).any(|w| w == [0xC2, 0x85]) || s.windows(3).any(|w| w == [0xE2, 0x80, 0xA8] || w == [0xE2, 0x80, 0xA9])
}
