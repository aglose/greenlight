//! lint's `PxUsageDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/PxUsageDetector.java`.
//! Issues:
//! - SpUsage: Using dp instead of sp for text sizes (xml-cross)
//! - InOrMmUsage: Using mm or in dimensions (xml-local)
//! - PxUsage: Using 'px' dimension (xml-local)
//! - SmallSp: Text size is too small (xml-local)
//!
//! Three places are looked at, as in lint:
//! - every attribute of a layout or values file, whatever its namespace: a value that is a number
//!   and `px`, `mm` or `in`; and, for `textSize` (and `layout_height`, for small `sp`), `sp` below
//!   11 and `dp`. An attribute without a namespace has no local name in lint's DOM, so a bare
//!   `textSize="12dp"` is not a text size;
//! - the text of `<dimen>`, `<item type="dimen">` and of the items of a `<style>`, where the
//!   element's `name` says whether it is a text size. Here `android:textSize` counts for `dp` but,
//!   in lint, not for small `sp`, and the `px` message is quoted differently;
//! - `textSize="@dimen/x"` where `x` is defined in `dp`: the use and the definitions are noted as
//!   facts and matched in `finish`. lint takes the first definition its resource repository
//!   lists that is in `dp`: the module's own, folders in the order of their names (`values`
//!   first), files by name; then those of the project modules it depends on (`DimenLookup` says
//!   where greenlight can tell which: not where the module or a dependency defines the name in a
//!   source set other than `main`). If the module's own definition has
//!   `tools:ignore="SpUsage"` nothing is reported.
//!
//! Quirks kept: a `<style>` is no longer looked at after an item whose first node is not text or
//! whose text is followed by a comment or element (lint's loop `return`s); an `<item type="dimen">`
//! inside a style is reported twice, once as the style's item and once as a dimension.
//!
//! Not reproduced: lint crashes on a text size of more digits than an `int` holds
//! (`99999999999sp`) and then drops the rest of that file's findings; here that attribute is
//! skipped. Dimensions defined in a library (AAR) are not looked up (lint's `LOCAL_DEPENDENCIES`
//! does not either), nor in a module where `DimenLookup` cannot tell which definition lint takes:
//! see there. lint reports a dependency's definition that has `tools:ignore="SpUsage"` under
//! Gradle (measured); greenlight is silent there.

use super::resource_scope::in_main_res;
use crate::sem::fx::FxMap;
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static SP_USAGE: RuleMeta = RuleMeta {
    id: "SpUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static IN_OR_MM_USAGE: RuleMeta = RuleMeta {
    id: "InOrMmUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static PX_USAGE: RuleMeta = RuleMeta {
    id: "PxUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static SMALL_SP: RuleMeta = RuleMeta {
    id: "SmallSp",
    origin: Origin::Lint,
    set: "Usability",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&SP_USAGE, &IN_OR_MM_USAGE, &PX_USAGE, &SMALL_SP];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// `textSize="@dimen/NAME"`: `a` the name.
const USE: u16 = 1;
/// A dimension defined in `dp`: `a` its name, `b` its value.
const DEFINITION: u16 = 2;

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
        ALL
    }

    fn elements(&self) -> &'static [&'static str] {
        &["style", "dimen", "item"]
    }

    fn attribute(&self, f: &XmlFile, e: u32, a: &Attr, out: &mut Sink) {
        let v = f.attr_value(a);
        let n = v.len();
        if n < 3 {
            return;
        }
        match (v[n - 2], v[n - 1]) {
            (b'p', b'x') if is_number(&v[..n - 2]) => {
                // 0px is 0dp at any density, and 1px is how a hairline is drawn.
                if !is_zero(v) && v != b"1px" {
                    out.report_attr(&PX_USAGE, e, a, "Avoid using \"`px`\" as units; use \"`dp`\" instead");
                }
                return;
            }
            (b'm', b'm') | (b'i', b'n') if is_number(&v[..n - 2]) => {
                if !is_zero(v) {
                    out.report_attr(&IN_OR_MM_USAGE, e, a, in_or_mm_message(&v[n - 2..]));
                }
                return;
            }
            // What is left is about `sp`, `dp`, `dip` and `@dimen/…`.
            (_, last) if last != b'p' && v[0] != b'@' => return,
            _ => {}
        }
        let Some(name) = local_name(f, a) else { return };
        if v.ends_with(b"sp") && (name == b"textSize" || name == b"layout_height") && is_number(&v[..n - 2]) {
            if is_small(v) {
                out.report_attr(&SMALL_SP, e, a, small_message(v));
            }
            return;
        }
        if name != b"textSize" {
            return;
        }
        if is_dp(v) {
            out.report_attr(&SP_USAGE, e, a, "Should use \"`sp`\" instead of \"`dp`\" for text sizes");
        } else if let Some(dimen) = v.strip_prefix(b"@dimen/") {
            out.fact(USE, e, a.name_start, dimen, b"", b"", 0);
        }
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        if f.kind != XmlKind::Values {
            return;
        }
        let tag = f.name(e);
        if tag == b"style" {
            for item in f.children(e) {
                if f.name(item) != b"item" {
                    continue;
                }
                match first_node(f, item) {
                    FirstNode::None => {}
                    FirstNode::Other => return,
                    FirstNode::Text { raw, start, alone } => {
                        check_text(f, item, raw, start, out);
                        if !alone {
                            return;
                        }
                    }
                }
            }
        } else if tag == b"dimen" || f.attr_str(e, b"type") == Some(b"dimen") {
            if let FirstNode::Text { raw, start, .. } = first_node(f, e) {
                check_text(f, e, raw, start, out);
            }
            if let Some(name) = defines_dimen(f, e) {
                let value = resource_value(f, e);
                if is_dp(&value) {
                    out.fact(DEFINITION, e, name.name_start, f.attr_value(name), &value, b"", 0);
                }
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let uses = p.own(USE);
        if uses.is_empty() || !out.is_enabled(&SP_USAGE) {
            return;
        }
        // Suppressing the issue at the definition allows every use of it as a text size. (lint
        // does not see that in a dependency's definition under Gradle, as it reads a repository
        // the dependency's analysis wrote: greenlight then stays silent.)
        let ignored = |d: &Fact| p.s(d.ignore).split(|&b| b == b',').any(|id| id == b"SpUsage" || id.eq_ignore_ascii_case(b"all"));
        let mut lookup = DimenLookup::new(p, p.own(DEFINITION), ignored);
        for u in uses {
            let Some(d) = lookup.find(p.module(u.file), p.s(u.a)) else { continue };
            if ignored(d) {
                continue;
            }
            // The parenthesis is not closed in lint's message either.
            out.report(
                &SP_USAGE,
                u,
                format!(
                    "Should use \"`sp`\" instead of \"`dp`\" for text sizes (`@dimen/{}` is defined as `{}` in `{}`",
                    p.str(u.a),
                    p.str(d.b),
                    display_path(p.path(d.file))
                ),
            );
        }
    }
}

fn in_or_mm_message(unit: &[u8]) -> String {
    format!("Avoid using \"`{}`\" as units (it does not work accurately on all devices); use \"`dp`\" instead", String::from_utf8_lossy(unit))
}

fn small_message(size: &[u8]) -> String {
    format!("Avoid using sizes smaller than `11sp`: `{}`", String::from_utf8_lossy(size))
}

/// An attribute's local name as lint's DOM has it: none for an attribute without a namespace
/// (and for an `xmlns:` declaration, which has none either).
fn local_name<'a>(f: &XmlFile<'a>, a: &Attr) -> Option<&'a [u8]> {
    let prefix = f.prefix(a);
    if prefix.is_empty() || prefix == b"xmlns" {
        None
    } else {
        Some(f.local(a))
    }
}

/// `\d+(\.\d+)?`, all of it.
fn is_number(v: &[u8]) -> bool {
    let digits = v.iter().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return false;
    }
    let rest = &v[digits..];
    rest.is_empty() || (rest[0] == b'.' && rest.len() > 1 && rest[1..].iter().all(|b| b.is_ascii_digit()))
}

/// `\d+(\.\d+)?di?p`.
fn is_dp(v: &[u8]) -> bool {
    match v.strip_suffix(b"dip").or_else(|| v.strip_suffix(b"dp")) {
        Some(number) => is_number(number),
        None => false,
    }
}

/// lint's `isZero`: 0, 0.0, 00 and so on, with a unit; not 0.5 or 05.
fn is_zero(v: &[u8]) -> bool {
    if v.first() != Some(&b'0') {
        return false;
    }
    for &c in &v[1..] {
        if c != b'0' && c != b'.' {
            return !c.is_ascii_digit();
        }
    }
    true
}

/// A size in `sp` (already known to be a number and `sp`) whose whole part is 1 to 10.
fn is_small(v: &[u8]) -> bool {
    let whole = v.iter().take_while(|b| b.is_ascii_digit()).count();
    // More digits than Java's `int` holds make lint's `parseInt` throw; nothing is reported.
    match std::str::from_utf8(&v[..whole]).ok().and_then(|d| d.parse::<i32>().ok()) {
        Some(size) => size > 0 && size < 11,
        None => false,
    }
}

/// Java's `Character.isWhitespace`, for the characters XML text can hold below U+0080.
fn is_java_space(b: u8) -> bool {
    matches!(b, 9..=13 | 28..=32)
}

/// Java's `String.trim`: everything up to U+0020 goes, at both ends.
pub(super) fn trim(mut v: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = v {
        if *first <= b' ' {
            v = rest;
        } else {
            break;
        }
    }
    while let [rest @ .., last] = v {
        if *last <= b' ' {
            v = rest;
        } else {
            break;
        }
    }
    v
}

/// The first DOM node inside an element, as lint's parser builds it.
pub(super) enum FirstNode<'a> {
    /// The element is empty.
    None,
    /// Text: its bytes as written, where it starts, and whether it is the element's only node.
    Text { raw: &'a [u8], start: u32, alone: bool },
    /// A comment, a CDATA section or an element.
    Other,
}

pub(super) fn first_node<'a>(f: &XmlFile<'a>, e: u32) -> FirstNode<'a> {
    let content = f.content(e);
    match content.iter().position(|&b| b == b'<') {
        _ if content.is_empty() => FirstNode::None,
        Some(0) => FirstNode::Other,
        Some(end) => FirstNode::Text { raw: &content[..end], start: f.elem(e).open_end, alone: false },
        None => FirstNode::Text { raw: content, start: f.elem(e).open_end, alone: true },
    }
}

/// Where lint says a text node is: at its first character that is not whitespace.
pub(super) fn text_location(raw: &[u8], start: u32) -> u32 {
    start + raw.iter().take_while(|&&b| b <= b' ').count() as u32
}

/// Text as the parser hands it over: character references and the five named entities resolved.
pub(super) fn decoded(raw: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    if !raw.contains(&b'&') {
        return std::borrow::Cow::Borrowed(raw);
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'&' {
            if let Some(len) = raw[i..].iter().take(12).position(|&b| b == b';') {
                let name = &raw[i + 1..i + len];
                let c = match name {
                    b"amp" => Some('&'),
                    b"lt" => Some('<'),
                    b"gt" => Some('>'),
                    b"quot" => Some('"'),
                    b"apos" => Some('\''),
                    _ => {
                        let text = std::str::from_utf8(name).unwrap_or("");
                        let code = match text.strip_prefix("#x") {
                            Some(hex) => u32::from_str_radix(hex, 16).ok(),
                            None => text.strip_prefix('#').and_then(|d| d.parse().ok()),
                        };
                        code.and_then(char::from_u32)
                    }
                };
                if let Some(c) = c {
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                    i += len + 1;
                    continue;
                }
            }
        }
        out.push(raw[i]);
        i += 1;
    }
    std::borrow::Cow::Owned(out)
}

/// lint's `checkItem`: the text of a dimension or of a style's item, judged by its last two
/// characters and, for text sizes, by the `name` of the element it is in.
fn check_text(f: &XmlFile, item: u32, raw: &[u8], start: u32, out: &mut Sink) {
    let text = decoded(raw);
    // The last character that is not whitespace, unless it is the very first one.
    let Some(j) = text.iter().rposition(|&b| !is_java_space(b)) else { return };
    if j == 0 {
        return;
    }
    let at = text_location(raw, start);
    let value = trim(&text);
    let number = &value[..value.len().saturating_sub(2)];
    match (text[j - 1], text[j]) {
        (b'p', b'x') => {
            if is_number(number) && !is_zero(value) && value != b"1px" {
                // Quoted differently from the message for an attribute.
                out.report(&PX_USAGE, item, at, "Avoid using `\"px\"` as units; use `\"dp\"` instead");
            }
        }
        (b'm', b'm') | (b'i', b'n') => {
            if is_number(number) && !is_zero(value) {
                out.report(&IN_OR_MM_USAGE, item, at, in_or_mm_message(&value[value.len() - 2..]));
            }
        }
        (b'd', b'p') | (b'i', b'p') => {
            if matches!(f.attr_str(item, b"name"), Some(b"textSize") | Some(b"android:textSize")) && is_dp(value) {
                out.report(&SP_USAGE, item, at, "Should use \"`sp`\" instead of \"`dp`\" for text sizes");
            }
        }
        (b's', b'p') => {
            // lint compares with `textSize` alone here: an `android:textSize` item is not checked.
            if matches!(f.attr_str(item, b"name"), Some(b"textSize") | Some(b"layout_height")) && is_number(number) && is_small(value) {
                out.report(&SMALL_SP, item, at, small_message(value));
            }
        }
        _ => {}
    }
}

/// The `name` attribute of an element that defines a dimension resource: a `<dimen>` or an
/// `<item type="dimen">` directly inside `<resources>`.
pub(super) fn defines_dimen<'a>(f: &XmlFile<'a>, e: u32) -> Option<&'a Attr> {
    let parent = f.parent(e)?;
    if f.parent(parent).is_some() || f.name(parent) != b"resources" {
        return None;
    }
    if f.name(e) != b"dimen" && !(f.name(e) == b"item" && f.attr_str(e, b"type") == Some(b"dimen")) {
        return None;
    }
    f.attr(e, b"name")
}

/// The value lint's resource repository holds for a values element: its text (comments dropped,
/// CDATA and the text of child elements kept, entities resolved), then read the way a string
/// resource is: whitespace trimmed and collapsed, quotes removed, backslash escapes resolved.
pub(super) fn resource_value<'a>(f: &XmlFile<'a>, e: u32) -> std::borrow::Cow<'a, [u8]> {
    let raw = f.content(e);
    let plain = trim(raw);
    if !plain.iter().any(|&b| matches!(b, b'<' | b'&' | b'"' | b'\\') || b <= b' ') {
        return std::borrow::Cow::Borrowed(plain);
    }
    // The text content.
    let mut text = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let rest = &raw[i..];
        if rest[0] != b'<' {
            let end = rest.iter().position(|&b| b == b'<').unwrap_or(rest.len());
            text.extend_from_slice(&decoded(&rest[..end]));
            i += end;
        } else if rest.starts_with(b"<![CDATA[") {
            let end = find(rest, b"]]>").unwrap_or(rest.len());
            text.extend_from_slice(&rest[9.min(end)..end]);
            i += end + 3;
        } else {
            let close: &[u8] = if rest.starts_with(b"<!--") { b"-->" } else { b">" };
            i += find(rest, close).map(|at| at + close.len()).unwrap_or(rest.len());
        }
    }
    // Read as a resource string.
    let text = String::from_utf8_lossy(&text);
    let mut out = String::with_capacity(text.len());
    let (mut escaped, mut quoted, mut space) = (false, false, false);
    let mut chars = text.trim().chars();
    while let Some(c) = chars.next() {
        if escaped {
            escaped = false;
            match c {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = chars.clone().take(4).collect();
                    match u32::from_str_radix(&hex, 16).ok().filter(|_| hex.len() == 4).and_then(char::from_u32) {
                        Some(u) => {
                            out.push(u);
                            chars.nth(3);
                        }
                        None => out.push(c),
                    }
                }
                _ => out.push(c),
            }
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
        } else if c.is_whitespace() && !quoted {
            if !space {
                out.push(' ');
            }
            space = true;
            continue;
        } else {
            out.push(c);
        }
        space = false;
    }
    std::borrow::Cow::Owned(out.into_bytes())
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// The order in which lint's resource repository lists the definitions of one resource: by
/// resource folder name (`values` before `values-land`), then by file name.
pub(super) fn repository_order(path: &str) -> (&str, &str, &str) {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    let (res, folder) = dir.rsplit_once('/').unwrap_or(("", dir));
    (res, folder, file)
}

/// `values-land/dimens.xml`: how lint names a resource file in a message.
pub(super) fn display_path(path: &str) -> String {
    let (_, folder, file) = repository_order(path);
    format!("{folder}/{file}")
}

/// Where lint finds the definition a `@dimen/NAME` names: in the resource repository of the
/// module the use is in (`context.getProject()`, which under `checkDependencies` is still the
/// dependency's own), the module's items first, then those of the project modules on its compile
/// classpath (`allLibraries` that are not external), then, for some checks, the libraries'.
///
/// What is measured with `gradle :app:lint` (AGP 9.3.2 and 9.6.0-alpha02): a module reached only
/// through a dependency's `implementation` is not seen, one reached through an `api` is; the
/// first qualifying definition of the module's own wins over the dependencies' (`12sp` of its own
/// does not qualify, `14dp` of a library's then does); between dependencies, the one declared
/// first wins. greenlight takes the module's own first definition only where no definition of
/// the name in the module is outside `main` (a build type's or a flavor's source set, by the
/// model, or by the directory without one: `src/release/res` is not in the variant lint
/// analyses, `src/debug/res` may shadow `main`). It decides a dependency's definition only where
/// lint's order cannot matter:
///
/// - the model says which project modules are on the compile classpath of every debug variant
///   of the module (the variant `lintDebug` analyses), and they agree;
/// - every definition of the name in those modules is in a `main` resource directory the model
///   lists (one in `debug`, a flavor or a build type's may be what the variant sees), and no
///   module generates it (`resValue`), the module's own included (generated values come after the
///   module's sources, before the dependencies');
/// - each dependency that defines it gives the same value in the same folder and file name, the
///   two things lint's message names.
///
/// Libraries (AARs) come after every project module, so they never change what is found; when
/// nothing is, greenlight does not look in them (a miss, not a false report).
pub(super) struct DimenLookup<'p, 'a, D> {
    p: &'p Project<'a>,
    /// A dependency's definition after which the check stays silent.
    declines: D,
    /// The names that have a qualifying definition (no other is ever found), each with those
    /// definitions and what leaves the one lint takes open.
    names: FxMap<&'p [u8], Name<'p>>,
    /// Whether `Name::doubts` are filled in, and `modeled` made: the first time a lookup is of a
    /// name in `names`.
    doubted: bool,
    /// Per module of `p.modules`: whether the model tells of it.
    modeled: Vec<bool>,
    /// Per module of `p.modules`, the modules on its compile classpath, once asked for (`Some(None)`:
    /// not known).
    deps: Vec<Option<Option<Deps>>>,
    /// Per module and name it does not define itself, of names many modules define: what its
    /// dependencies give, once asked for.
    found: FxMap<(u32, &'p [u8]), Option<&'p Fact>>,
    /// Per file: whether it is in a `main` resource directory the model lists (0: not asked yet,
    /// 1: it is, 2: it is not).
    in_main: Vec<u8>,
}

/// A name's lookups in a module's dependencies are remembered when more modules than this define
/// it (for fewer, looking again costs no more).
const REMEMBERED: usize = 4;

/// One name's qualifying definitions: the first lint meets in each module that has one.
struct Name<'p> {
    /// The first module's to be met.
    one: (u32, &'p Fact),
    /// When more than one module has one: every module's, `one`'s too, by module.
    more: Vec<(u32, &'p Fact)>,
    /// The modules whose definitions of it greenlight cannot place (`unsure`), and those whose
    /// build generates it (`resValue`, in any scope).
    doubts: Option<Box<(Vec<u32>, Vec<u32>)>>,
}

impl<'p> Name<'p> {
    /// Every module's, by module.
    fn defs(&self) -> &[(u32, &'p Fact)] {
        if self.more.is_empty() {
            std::slice::from_ref(&self.one)
        } else {
            &self.more
        }
    }

    fn of(&self, module: u32) -> Option<&'p Fact> {
        let defs = self.defs();
        defs.binary_search_by_key(&module, |&(m, _)| m).ok().map(|i| defs[i].1)
    }

    fn doubts(&mut self) -> &mut (Vec<u32>, Vec<u32>) {
        self.doubts.get_or_insert_with(Default::default)
    }
}

/// A module's compile projects.
struct Deps {
    /// By module.
    sorted: Box<[u32]>,
    /// One is a module the model does not tell of.
    unmodeled: bool,
}

impl Deps {
    fn has(&self, module: u32) -> bool {
        self.sorted.binary_search(&module).is_ok()
    }

    /// `f` of each definition of a dependency's, until it says `false`; `false` then.
    fn each_defined<'p>(&self, defs: &[(u32, &'p Fact)], mut f: impl FnMut(&'p Fact) -> bool) -> bool {
        let deps = &self.sorted[..];
        // Each of the fewer looked up in the other, when they are many fewer; else both gone
        // through together.
        if defs.len() * 8 < deps.len() {
            defs.iter().all(|&(m, d)| !self.has(m) || f(d))
        } else if deps.len() * 8 < defs.len() {
            deps.iter().all(|&m| defs.binary_search_by_key(&m, |&(o, _)| o).map_or(true, |i| f(defs[i].1)))
        } else {
            let (mut i, mut j) = (0, 0);
            while i < defs.len() && j < deps.len() {
                match defs[i].0.cmp(&deps[j]) {
                    std::cmp::Ordering::Less => i += 1,
                    std::cmp::Ordering::Greater => j += 1,
                    std::cmp::Ordering::Equal => {
                        if !f(defs[i].1) {
                            return false;
                        }
                        i += 1;
                        j += 1;
                    }
                }
            }
            true
        }
    }
}

impl<'p, 'a, D: Fn(&Fact) -> bool> DimenLookup<'p, 'a, D> {
    /// `definitions`: the check's facts of the dimensions that qualify (`a` the name, `b` the
    /// value), every module's. `declines`: a dependency's definition after which the check stays
    /// silent.
    pub(super) fn new(p: &'p Project<'a>, definitions: &'p [Fact], declines: D) -> Self {
        let mut names: FxMap<&[u8], Name> = FxMap::default();
        for d in definitions {
            let (m, name) = (p.module(d.file), p.s(d.a));
            let Some(n) = names.get_mut(name) else {
                names.insert(name, Name { one: (m, d), more: Vec::new(), doubts: None });
                continue;
            };
            // The first lint meets of a module's: by folder, then file (`repository_order`); facts
            // of one file come in the order they are written, and an earlier file's stay.
            let best = if n.one.0 == m { Some(&mut n.one.1) } else { n.more.iter_mut().rev().find(|(o, _)| *o == m).map(|(_, b)| b) };
            match best {
                Some(best) => {
                    if repository_order(p.path(d.file)) < repository_order(p.path(best.file)) {
                        *best = d;
                    }
                }
                None => n.more.push((m, d)),
            }
        }
        for n in names.values_mut() {
            if !n.more.is_empty() {
                n.more.push(n.one);
                n.more.sort_unstable_by_key(|&(m, _)| m);
            }
        }
        DimenLookup { p, declines, names, doubted: false, modeled: Vec::new(), deps: Vec::new(), found: FxMap::default(), in_main: Vec::new() }
    }

    /// The definition lint names for `@dimen/NAME` used in a file of `module`: the module's own
    /// first one, else the dependencies' (`None` where greenlight cannot tell).
    pub(super) fn find(&mut self, module: u32, name: &'p [u8]) -> Option<&'p Fact> {
        let p = self.p;
        if !self.doubted {
            // No module defines it so that it qualifies: lint finds nothing that does, wherever
            // it looks.
            if !self.names.contains_key(name) {
                return None;
            }
            self.doubt();
        }
        let n = self.names.get(name)?;
        let (unsure, generated) = n.doubts.as_deref().map_or((&[][..], &[][..]), |(u, g)| (&u[..], &g[..]));
        // The module's own definitions in a build type's or a flavor's source set (`src/release`)
        // may not be in the variant lint analyses, or may shadow the `main` one.
        if unsure.contains(&module) {
            return None;
        }
        if let Some(d) = n.of(module) {
            return Some(d);
        }
        let remembered = n.more.len() + unsure.len() + generated.len() > REMEMBERED;
        if remembered {
            if let Some(&found) = self.found.get(&(module, name)) {
                return found;
            }
        }
        let modeled = &self.modeled;
        let found = (|| {
            let model = p.model.as_deref()?;
            if !modeled.get(module as usize).copied().unwrap_or(false) || generated.contains(&module) {
                return None;
            }
            if self.deps.is_empty() {
                self.deps.resize_with(p.modules.len(), || None);
                self.in_main = vec![0; p.files.len()];
            }
            let deps = self.deps[module as usize]
                .get_or_insert_with(|| {
                    let order = super::resource_scope::module_compile_projects(p, module)?;
                    let mut sorted = order.to_vec();
                    sorted.sort_unstable();
                    sorted.dedup();
                    let unmodeled = order.iter().any(|&m| !modeled[m as usize]);
                    Some(Deps { sorted: sorted.into_boxed_slice(), unmodeled })
                })
                .as_ref()?;
            // The dependencies that define it: each must be in `main`, and give the same value in
            // the same folder and file name, all that lint's message says of the one it takes.
            let mut found: Option<&Fact> = None;
            let in_main = &mut self.in_main;
            let declines = &self.declines;
            let agree = deps.each_defined(n.defs(), |d| {
                let main = &mut in_main[d.file as usize];
                if *main == 0 {
                    *main = if in_main_res(model, p.path(d.file)) { 1 } else { 2 };
                }
                if declines(d) || *main != 1 {
                    return false;
                }
                match found {
                    None => found = Some(d),
                    Some(f) if p.s(f.b) == p.s(d.b) && same_display_path(p.path(f.file), p.path(d.file)) => {}
                    Some(_) => return false,
                }
                true
            });
            if !agree {
                return None;
            }
            let d = found?;
            // A dependency the model does not tell of, or that may define it elsewhere or generate it.
            if deps.unmodeled || unsure.iter().chain(generated).any(|&m| deps.has(m)) {
                return None;
            }
            Some(d)
        })();
        if remembered {
            self.found.insert((module, name), found);
        }
        found
    }

    /// Fills in `Name::doubts` and `modeled`.
    fn doubt(&mut self) {
        let p = self.p;
        self.doubted = true;
        let names = &mut self.names;
        for (m, name) in unsure(p, |name| names.contains_key(name)) {
            if let Some(n) = names.get_mut(name) {
                let unsure = &mut n.doubts().0;
                if !unsure.contains(&m) {
                    unsure.push(m);
                }
            }
        }
        self.modeled = vec![false; p.modules.len()];
        let Some(model) = p.model.as_deref() else { return };
        for (i, dir) in p.modules.iter().enumerate() {
            let Some(m) = model.find_module(dir) else { continue };
            self.modeled[i] = true;
            for v in &m.res_values {
                if v.kind != "dimen" {
                    continue;
                }
                if let Some(n) = names.get_mut(v.name.as_bytes()) {
                    let generated = &mut n.doubts().1;
                    if generated.last().copied() != Some(i as u32) {
                        generated.push(i as u32);
                    }
                }
            }
        }
    }
}

/// `display_path(a) == display_path(b)`, without making either.
fn same_display_path(a: &str, b: &str) -> bool {
    let (_, folder_a, file_a) = repository_order(a);
    let (_, folder_b, file_b) = repository_order(b);
    folder_a == folder_b && file_a == file_b
}

/// The dimensions greenlight cannot place, by module of a Gradle build and name (of those
/// `wanted`): a definition outside a `main` resource directory of the model (or in none it
/// lists); for a module the model lists no resource directory of (not one it tells of, a Kotlin
/// Multiplatform library), one in a source set's directory other than `main` (`src/release/res`).
fn unsure<'p>(p: &'p Project, wanted: impl Fn(&[u8]) -> bool) -> Vec<(u32, &'p [u8])> {
    let mut out = Vec::new();
    let model = p.model.as_deref();
    // Whether the definitions of the file last seen are outside (the facts come file by file).
    let mut last: Option<(u32, bool)> = None;
    for d in p.core(crate::project::core::RES_DEF) {
        let m = p.module(d.file);
        if p.s(d.a) != b"dimen" || m == u32::MAX {
            continue;
        }
        let outside = match last {
            Some((file, outside)) if file == d.file => outside,
            _ => {
                let path = p.path(d.file);
                let dir = p.modules[m as usize].as_str();
                let listed = |model: &&crate::model::Model| model.find_module(dir).is_some_and(|m| m.source_dirs.iter().any(|sd| sd.kind == "res"));
                let outside = match model.filter(listed) {
                    Some(model) => !in_main_res(model, path),
                    None => {
                        let inner = path.strip_prefix(dir).unwrap_or(path).trim_start_matches('/');
                        inner.strip_prefix("src/").and_then(|rest| rest.split_once('/')).is_some_and(|(set, rest)| rest.starts_with("res/") && set != "main" && set != "androidMain")
                    }
                };
                last = Some((d.file, outside));
                outside
            }
        };
        if outside && wanted(p.s(d.b)) {
            out.push((m, p.s(d.b)));
        }
    }
    out
}
