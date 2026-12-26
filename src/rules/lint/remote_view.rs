//! lint's `RemoteViewDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/RemoteViewDetector.kt`.
//! Issues:
//! - RemoteViewLayout: Unsupported View in RemoteView (xml-cross)
//!
//! A `RemoteViews(packageName, R.layout.x)` constructor call (Kotlin: the callee `RemoteViews`
//! that the file's imports make `android.widget.RemoteViews`, or the fully qualified name; exactly
//! two arguments, the second a qualified `R.layout.x` that is not `android.R`'s) is reported when
//! a layout of that name, in any folder, has a start tag of a view `RemoteViews` cannot hold. The
//! calls and each layout's unsupported tags are facts; `finish` puts them together:
//!
//! - lint's command line analyses globally: the layouts of the whole project.
//! - a Gradle build: the call's module and the modules it depends on (where lint's partial
//!   analysis looks, first in the module, then in its local dependencies when it reports).
//!
//! `CheckBox`, `Switch`, `RadioButton` and `RadioGroup` are allowed from API 31: against the
//! larger of the module's minSdkVersion and the layout folder's `-vNN`.
//!
//! Not ported: a layout named by a simple name imported from `R.layout` (lint resolves it), and
//! Java sources (not parsed). Libraries' (AARs') layouts are not seen.

use crate::rules::prelude::*;

use super::foreground_service_permission::depends_on;

pub const IMPLEMENTED: bool = true;

pub static REMOTE_VIEW_LAYOUT: RuleMeta = RuleMeta {
    id: "RemoteViewLayout",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&REMOTE_VIEW_LAYOUT];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A `RemoteViews` constructor call: `a` the layout's name.
const CALL: u16 = 1;

/// A layout file: `a` its resource name; `b` its tags (local names) that are not allowed at every
/// API level, first appearance first, a line each; `n` its folder's version qualifier (0: none).
const LAYOUT: u16 = 2;

/// Android 12.
const S: u32 = 31;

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
        Some(b"RemoteViews")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() || !is_class_call(f, n, b"RemoteViews", "android.widget.RemoteViews", b"android.widget") {
            return;
        }
        let Some(second) = nth_argument(f, n, 1, 2) else { return };
        let Some(r) = r_reference(f, second) else { return };
        if r.android != Some(false) || r.ty != b"layout" {
            return;
        }
        out.fact(CALL, n, call_location(f, n), &r.name, b"", b"", 0);
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Layout]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        // The pull parser's start tags, by local name (it processes namespaces).
        let mut tags: Vec<u8> = Vec::new();
        for e in f.elems() {
            let name = f.name(e);
            let local = name.iter().rposition(|&b| b == b':').map_or(name, |i| &name[i + 1..]);
            if is_supported_tag(local, 0) || tags.split(|&b| b == b'\n').any(|t| t == local) {
                continue;
            }
            tags.extend_from_slice(local);
            tags.push(b'\n');
        }
        let Some(root) = f.root() else { return };
        if tags.is_empty() {
            return;
        }
        let name = resource_name(f.path.rsplit('/').next().unwrap_or(f.path));
        out.fact(LAYOUT, root, 0, name.as_bytes(), &tags, b"", folder_version(f.folder()) as u64);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let calls = p.own(CALL);
        if calls.is_empty() {
            return;
        }
        let layouts = p.own(LAYOUT);
        for call in calls {
            let global = p.module_info(call.file).is_none();
            let module = p.module(call.file);
            let min_sdk = match p.module_info(call.file) {
                Some(info) => info.min_sdk.unwrap_or(p.min_sdk),
                None => p.min_sdk,
            };
            let name = p.s(call.a);
            let mut bad: Vec<&[u8]> = Vec::new();
            for layout in layouts.iter().filter(|l| p.s(l.a) == name) {
                let m = p.module(layout.file);
                if !(global || m == module || depends_on(p, module, m)) {
                    continue;
                }
                let min = min_sdk.max(layout.n as u32);
                for tag in p.s(layout.b).split(|&b| b == b'\n').filter(|t| !t.is_empty()) {
                    if !is_supported_tag(tag, min) && !bad.contains(&tag) {
                        bad.push(tag);
                    }
                }
            }
            if bad.is_empty() {
                continue;
            }
            // A `SortedSet<String>`: by UTF-16 code units.
            bad.sort_by(|a, b| String::from_utf8_lossy(a).encode_utf16().cmp(String::from_utf8_lossy(b).encode_utf16()));
            let list: Vec<String> = bad.iter().map(|t| String::from_utf8_lossy(t).into_owned()).collect();
            let message = format!("`@layout/{}` includes views not allowed in a `RemoteView`: {}", String::from_utf8_lossy(name), list.join(", "));
            out.report(&REMOTE_VIEW_LAYOUT, call, message);
        }
    }
}

fn is_supported_tag(tag: &[u8], min: u32) -> bool {
    if tag.starts_with(b"android.view.") || tag.starts_with(b"android.widget.") {
        let last = tag.iter().rposition(|&b| b == b'.').map_or(tag, |i| &tag[i + 1..]);
        return is_supported_tag(last, min);
    }
    match tag {
        b"AdapterViewFlipper" | b"FrameLayout" | b"GridLayout" | b"GridView" | b"LinearLayout" | b"ListView" | b"RelativeLayout" | b"StackView" | b"ViewFlipper"
        | b"AnalogClock" | b"Button" | b"Chronometer" | b"ImageButton" | b"ImageView" | b"ProgressBar" | b"TextClock" | b"TextView" => true,
        b"CheckBox" | b"Switch" | b"RadioButton" | b"RadioGroup" => min >= S,
        b"AbsoluteLayout" | b"ViewStub" => true,
        b"merge" | b"requestFocus" | b"include" => true,
        _ => false,
    }
}

/// `getFolderVersion`: the `-vNN` qualifier of a resource folder's name, or 0 (lint's -1) without
/// one.
fn folder_version(folder: &str) -> u32 {
    folder
        .split('-')
        .skip(1)
        .find_map(|q| q.strip_prefix('v').filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).and_then(|d| d.parse().ok()))
        .unwrap_or(0)
}

// --- Kotlin helpers, shared with `layout_inflation` ---------------------------------------------

/// Whether the call `n` (callee `simple`) constructs class `fq`: the name refers to it by the
/// file's imports, or the call is qualified by its package (`android.widget.RemoteViews(…)`).
pub(super) fn is_class_call(f: &KtFile, n: u32, simple: &[u8], fq: &str, package: &[u8]) -> bool {
    if let Some(parent) = f.tree.parent_of(n).filter(|&p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified)) {
        if let Some((receiver, selector)) = qualified_parts(f, parent) {
            if selector == n {
                return is_plain_path(f, receiver) && f.text(receiver).iter().filter(|b| !b.is_ascii_whitespace()).copied().eq(package.iter().copied());
            }
        }
    }
    refers_to(f, simple, fq)
}

/// `context.getLocation(call)`: a qualified call's location starts at its receiver.
pub(super) fn call_location(f: &KtFile, n: u32) -> u32 {
    match f.tree.parent_of(n) {
        Some(p) if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && qualified_parts(f, p).is_some_and(|(_, s)| s == n) => f.span(p).0,
        _ => f.span(n).0,
    }
}

/// UAST's `valueArguments[index]` of a call with exactly `count` arguments (trailing lambdas
/// count), as an expression.
pub(super) fn nth_argument(f: &KtFile, call: u32, index: usize, count: usize) -> Option<u32> {
    let mut args: Vec<u32> = value_args(f, call).collect();
    let lambdas = f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument).count();
    if args.len() + lambdas != count || index >= args.len() {
        return None;
    }
    arg_expression(f, args.swap_remove(index))
}

/// A resource reference read off a qualified name, as `ResourceReference.get` does without
/// resolving: `…R.type.name`, every part a plain name.
pub(super) struct RRef {
    /// The package is `android` (`android.R.…`); `None` where that is not known (`R` imported
    /// from `android`).
    pub android: Option<bool>,
    pub ty: Vec<u8>,
    pub name: Vec<u8>,
}

/// `ResourceReference.get(expr)` for a qualified name `[pkg.]R.type.name` whose type is a class of
/// `R` (`ResourceType.fromClassName`). The package is the one of the class the field resolves to,
/// else the path before `R`: `android.R.…` is the framework's either way, the project's own `R`
/// never is. For a bare `R` imported from `android` it is not known.
pub(super) fn r_reference(f: &KtFile, expr: u32) -> Option<RRef> {
    if !matches!(f.tree.k(expr), K::DotQualified | K::SafeQualified) || !is_plain_path(f, expr) {
        return None;
    }
    let mut parts: Vec<&[u8]> = Vec::new();
    for i in f.tok_range(expr) {
        if f.tok(i).kind == T::Ident {
            let t = f.tok_text(i);
            parts.push(if t.len() > 2 && t[0] == b'`' { &t[1..t.len() - 1] } else { t });
        }
    }
    let k = parts.len();
    if k < 3 || parts[k - 3] != b"R" {
        return None;
    }
    let ty = parts[k - 2];
    if !R_CLASSES.contains(&ty) {
        return None;
    }
    // `R` imported from `android`: lint takes the package from what the field resolves to, which
    // is `android` only for a resource the platform has; greenlight does not know which it has.
    let android = if k == 3 && refers_to(f, b"R", "android.R") { None } else { Some(parts[..k - 3] == [b"android".as_slice()]) };
    Some(RRef { android, ty: ty.to_vec(), name: parts[k - 1].to_vec() })
}

/// The classes of `R` (`ResourceType.fromClassName`).
const R_CLASSES: [&[u8]; 24] = [
    b"anim", b"animator", b"array", b"attr", b"bool", b"color", b"dimen", b"drawable", b"font", b"fraction", b"id", b"integer", b"interpolator", b"layout",
    b"menu", b"mipmap", b"navigation", b"plurals", b"raw", b"string", b"style", b"styleable", b"transition", b"xml",
];

/// A qualified name of plain names (`asQualifiedPath`): names joined by `.` or `?.`, nothing else.
fn is_plain_path(f: &KtFile, n: u32) -> bool {
    let r = f.tok_range(n);
    if (r.end - r.start) % 2 == 0 {
        return false;
    }
    r.clone().enumerate().all(|(k, i)| {
        let kind = f.tok(i).kind;
        if k % 2 == 0 {
            kind == T::Ident
        } else {
            kind == T::Dot || kind == T::SafeAccess
        }
    })
}
