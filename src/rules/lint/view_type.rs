//! lint's `ViewTypeDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ViewTypeDetector.kt`,
//! `SdkInfo.kt`, and `DefaultSdkInfo.kt`.
//! Issues:
//! - WrongViewCast: Mismatched view type (kotlin-semantic)
//!
//! The optional Java check lives in `java_android.rs`.

use super::types::Typed;
use crate::classpath::Classpath;
use crate::rules::android;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::stub::DeclKind;
use crate::sem::ty;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub const IMPLEMENTED: bool = true;

pub static WRONG_VIEW_CAST: RuleMeta = RuleMeta {
    id: "WrongViewCast",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&WRONG_VIEW_CAST];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// Layout id -> view tag from `<Tag android:id="@+id/x" />` (files defining `@+id/x`).
const ID_TAG: u16 = 1;
/// Layout `tag` attribute -> view/fragment class name (for `findFragmentByTag`).
const FRAG_TAG: u16 = 2;
/// `findViewById` / `requireViewById` cast/variable type: `a` id name, `b` cast FQ class, `n` is_explicit_cast.
const VIEW_USE: u16 = 3;
/// `findFragmentByTag` cast/variable type: `a` tag string, `b` cast FQ class, `n` is_explicit_cast.
const FRAG_USE: u16 = 4;
/// Project class hierarchy from `Sem::lin`: `a` class FQ, `b` comma-separated supertype FQs, `n` 1 if complete.
const PROJ_SUPER: u16 = 5;

#[derive(Default)]
pub struct Check {
    classpath: Vec<PathBuf>,
    lib_cache: Option<PathBuf>,
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.classpath = cfg.classpath.to_vec();
        self.lib_cache = cfg.lib_cache.map(PathBuf::from);
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Layout]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        if f.kind != XmlKind::Layout {
            return;
        }
        let Some(root) = f.root() else { return };
        let mut created_ids: HashSet<Vec<u8>> = HashSet::new();
        let mut id_entries: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for e in f.elems() {
            let tag_bytes = f.name(e);
            if let Some(a) = f.attr_uri(e, ANDROID_URI, b"id") {
                let val = f.value(a);
                if !val.is_empty() {
                    if let Some(res) = android::parse_ref(&val) {
                        if res.create && res.ty == b"id" && !res.is_framework() {
                            created_ids.insert(res.name.to_vec());
                        }
                        if let Some(view_tag) = layout_tag_for_add_tags(f, e, tag_bytes) {
                            id_entries.push((res.name.to_vec(), view_tag));
                        }
                    }
                }
            }
            for a in f.attrs(e) {
                if f.local(a) != b"tag" {
                    continue;
                }
                let val = f.value(a);
                if val.starts_with(b"@id/") || val.starts_with(b"@+id/") {
                    continue;
                }
                if let Some(frag_tag) = tag_for_visit_attribute(f, e, tag_bytes) {
                    out.fact(FRAG_TAG, e, a.name_start, &val, &frag_tag, b"", 0);
                }
            }
        }
        if !created_ids.is_empty() {
            let mut emitted: HashSet<(Vec<u8>, Vec<u8>)> = HashSet::new();
            for (id_name, view_tag) in id_entries {
                if created_ids.contains(&id_name) && emitted.insert((id_name.clone(), view_tag.clone())) {
                    out.fact(ID_TAG, root, f.elem(root).start, &id_name, &view_tag, b"", 0);
                }
            }
        }
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        if self.classpath.is_empty() || !out.is_enabled(&WRONG_VIEW_CAST) {
            return;
        }
        let fs = cx.sem.fs;
        for d in &fs.decls {
            if matches!(d.kind, DeclKind::Class | DeclKind::Object | DeclKind::Interface | DeclKind::EnumClass | DeclKind::Companion) && !d.fq.is_empty() {
                let lin = cx.sem.lin(&d.fq);
                let mut supers = Vec::new();
                for t in lin.items.iter() {
                    if let Some(fq) = ty::fq_of(t) {
                        if !supers.is_empty() {
                            supers.push(b',');
                        }
                        supers.extend_from_slice(fq.as_bytes());
                    }
                }
                out.fact(PROJ_SUPER, d.node, 0, d.fq.as_bytes(), &supers, b"", u64::from(lin.complete));
            }
        }
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        if self.classpath.is_empty() || !out.is_enabled(&WRONG_VIEW_CAST) {
            return;
        }
        let Some(name) = callee_name(cx.f, call) else { return };
        let is_view = match name {
            b"findViewById" | b"requireViewById" => true,
            b"findFragmentByTag" => false,
            _ => return,
        };
        let tree = cx.f.tree;
        if tree.children(call).any(|c| tree.k(c) == K::LambdaArgument) {
            return;
        }
        let mut args = value_args(cx.f, call);
        let Some(arg0) = args.next() else { return };
        if args.next().is_some() {
            return;
        }
        let Some(arg_expr) = arg_expression(cx.f, arg0) else { return };
        let arg_expr = psi::deparenthesize(cx.f, arg_expr);

        // Must resolve in UAST (`visitMethodCall` only runs when `node.resolve() != null`).
        if cx.callees(call).is_err() {
            return;
        }

        let Some(cast) = find_cast_target(cx, call) else { return };
        if is_ignored_cast_type(&cast.fq) {
            return;
        }

        if is_view {
            let Some(id_name) = extract_r_id(cx.f, arg_expr) else { return };
            out.fact(VIEW_USE, cast.suppress_node, cast.off, id_name.as_bytes(), cast.fq.as_bytes(), b"", u64::from(cast.explicit));
        } else {
            let Some(tag) = extract_string_const(cx, arg_expr) else { return };
            out.fact(FRAG_USE, cast.suppress_node, cast.off, tag.as_bytes(), cast.fq.as_bytes(), b"", u64::from(cast.explicit));
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        if self.classpath.is_empty() {
            return;
        }
        let view_uses = p.own(VIEW_USE);
        let frag_uses = p.own(FRAG_USE);
        if view_uses.is_empty() && frag_uses.is_empty() {
            return;
        }
        let gradle = !p.modules.is_empty();

        // Build per-module (or global in CLI) map of id -> Vec<String> tags.
        let mut id_tags: HashMap<(u32, String), Vec<String>> = HashMap::new();
        for f in p.own(ID_TAG) {
            if gradle && p.in_test_sources(f.file) {
                continue;
            }
            let m = if gradle { p.module(f.file) } else { u32::MAX };
            let key = (m, p.str(f.a).to_string());
            let tag = p.str(f.b).to_string();
            let list = id_tags.entry(key).or_default();
            if !list.contains(&tag) {
                list.push(tag);
            }
        }

        let mut frag_tags: HashMap<(u32, String), Vec<String>> = HashMap::new();
        for f in p.own(FRAG_TAG) {
            if gradle && p.in_test_sources(f.file) {
                continue;
            }
            let m = if gradle { p.module(f.file) } else { u32::MAX };
            let key = (m, p.str(f.a).to_string());
            let tag = p.str(f.b).to_string();
            let list = frag_tags.entry(key).or_default();
            if !list.contains(&tag) {
                list.push(tag);
            }
        }

        let mut proj_supers: HashMap<String, (Vec<String>, bool)> = HashMap::new();
        for f in p.own(PROJ_SUPER) {
            let fq = p.str(f.a).to_string();
            let supers: Vec<String> = p.str(f.b).split(',').filter(|s| !s.is_empty()).map(str::to_string).collect();
            proj_supers.insert(fq, (supers, f.n != 0));
        }

        let mut cp: Option<Classpath> = None;

        for u in view_uses {
            let m = if gradle { p.module(u.file) } else { u32::MAX };
            let id_name = p.str(u.a).to_string();
            let Some(raw_tags) = id_tags.get(&(m, id_name)) else { continue };
            if raw_tags.is_empty() {
                continue;
            }
            let cast_fq = p.str(u.b);
            if raw_tags.iter().any(|t| t == cast_fq) {
                continue;
            }
            let mut compatible = false;
            for t in raw_tags {
                if t == cast_fq || is_sub_view_of(cast_fq, t) {
                    compatible = true;
                    break;
                }
            }
            if !compatible {
                let cp_ref = cp.get_or_insert_with(|| Classpath::open_cached(&self.classpath, self.lib_cache.as_deref()));
                for t in raw_tags {
                    if is_compatible_class(cp_ref, &proj_supers, cast_fq, t) {
                        compatible = true;
                        break;
                    }
                }
            }
            if compatible {
                continue;
            }
            let ordered = if raw_tags.len() > 1 { java_hash_set_order(raw_tags) } else { raw_tags.clone() };
            let tags_str = ordered.join("|");
            let simple_cast = cast_fq.rsplit('.').next().unwrap_or(cast_fq);
            let kind = if u.n != 0 { "cast" } else { "implicit cast" };
            let msg = format!("Unexpected {kind} to `{simple_cast}`: layout tag was `{tags_str}`");
            out.report(&WRONG_VIEW_CAST, u, msg);
        }

        for u in frag_uses {
            let m = if gradle { p.module(u.file) } else { u32::MAX };
            let tag_key = p.str(u.a).to_string();
            let Some(tags) = frag_tags.get(&(m, tag_key)) else { continue };
            if tags.is_empty() {
                continue;
            }
            let cast_fq = p.str(u.b);
            if tags.iter().any(|t| t == cast_fq) {
                continue;
            }
            let cp_ref = cp.get_or_insert_with(|| Classpath::open_cached(&self.classpath, self.lib_cache.as_deref()));
            let compatible = tags.iter().any(|t| is_compatible_class(cp_ref, &proj_supers, cast_fq, t));
            if compatible {
                continue;
            }
            let tags_str = tags.join("|");
            let simple_cast = cast_fq.rsplit('.').next().unwrap_or(cast_fq);
            let kind = if u.n != 0 { "cast" } else { "implicit cast" };
            let msg = format!("Unexpected {kind} to `{simple_cast}`: fragment tag referenced `{tags_str}`");
            out.report(&WRONG_VIEW_CAST, u, msg);
        }

        if let Some(cp) = cp {
            let _ = cp.save();
        }
    }
}

fn layout_tag_for_add_tags(f: &XmlFile, e: u32, tag_bytes: &[u8]) -> Option<Vec<u8>> {
    let raw = match tag_bytes {
        b"include" | b"merge" => return None,
        b"view" | b"fragment" => {
            let v = f.attr_str(e, b"class")?;
            if v.is_empty() {
                return None;
            }
            v
        }
        _ => tag_bytes,
    };
    Some(raw.iter().map(|&b| if b == b'$' { b'.' } else { b }).collect())
}

fn tag_for_visit_attribute(f: &XmlFile, e: u32, tag_bytes: &[u8]) -> Option<Vec<u8>> {
    let raw: Vec<u8> = match tag_bytes {
        b"view" | b"fragment" => f.attr_str(e, b"class")?.to_vec(),
        _ => match f.attr_uri(e, ANDROID_URI, b"name") {
            Some(a) => f.value(a).into_owned(),
            None => tag_bytes.to_vec(),
        },
    };
    if raw.is_empty() {
        return None;
    }
    Some(raw.into_iter().map(|b| if b == b'$' { b'.' } else { b }).collect())
}

struct CastTarget {
    fq: String,
    explicit: bool,
    off: u32,
    suppress_node: u32,
}

fn skip_parens_self_up(f: &KtFile, mut n: u32) -> u32 {
    while let Some(p) = f.tree.parent_of(n) {
        if f.tree.k(p) == K::Parenthesized {
            n = p;
        } else {
            break;
        }
    }
    n
}

fn find_cast_target(cx: &mut Typed, call: u32) -> Option<CastTarget> {
    let f = cx.f;
    let tree = f.tree;
    let mut curr = skip_parens_self_up(f, call);
    let mut parent = tree.parent_of(curr)?;
    let mut was_qualified = false;
    if matches!(tree.k(parent), K::DotQualified | K::SafeQualified) {
        let (_, sel) = qualified_parts(f, parent)?;
        if sel != curr {
            return None;
        }
        was_qualified = true;
        curr = skip_parens_self_up(f, parent);
        parent = tree.parent_of(curr)?;
    }

    match tree.k(parent) {
        K::BinaryWithType => {
            if !matches!(f.op_kind(parent), T::As | T::AsSafe) || tree.first_child(parent) != Some(curr) {
                return None;
            }
            let ty_ref = tree.child(parent, K::TypeReference)?;
            let t = cx.sem.type_of_ref(ty_ref);
            let fq = ty::fq_of(&t)?.to_string();
            Some(CastTarget { fq, explicit: true, off: f.span(parent).0, suppress_node: parent })
        }
        K::Property if !was_qualified => {
            if psi::initializer(f, parent) != Some(curr) {
                return None;
            }
            if let Some(ty_ref) = psi::declared_type(f, parent) {
                let t = cx.sem.type_of_ref(ty_ref);
                let fq = ty::fq_of(&t)?.to_string();
                Some(CastTarget { fq, explicit: false, off: f.span(ty_ref).0, suppress_node: parent })
            } else {
                let t = if let Some(targs) = tree.child(call, K::TypeArgumentList) {
                    let targ = tree.children(targs).find(|&c| tree.k(c) == K::TypeProjection).and_then(|p| tree.child(p, K::TypeReference));
                    targ.map(|tr| cx.sem.type_of_ref(tr)).unwrap_or_else(|| cx.sem.type_of(call))
                } else {
                    cx.sem.type_of(call)
                };
                let fq = ty::fq_of(&t)?.to_string();
                Some(CastTarget { fq, explicit: false, off: f.span(parent).0, suppress_node: parent })
            }
        }
        K::ValueParameter if !was_qualified => {
            if psi::initializer(f, parent) != Some(curr) {
                return None;
            }
            let ty_ref = tree.child(parent, K::TypeReference)?;
            let t = cx.sem.type_of_ref(ty_ref);
            let fq = ty::fq_of(&t)?.to_string();
            Some(CastTarget { fq, explicit: false, off: f.span(ty_ref).0, suppress_node: parent })
        }
        _ => None,
    }
}

fn is_ignored_cast_type(fq: &str) -> bool {
    matches!(
        fq,
        "android.app.Fragment"
            | "kotlin.Unit"
            | "android.support.v4.app.Fragment"
            | "androidx.fragment.app.Fragment"
            | "android.view.View"
    )
}

fn extract_r_id(f: &KtFile, e: u32) -> Option<String> {
    let e = psi::deparenthesize(f, e);
    match f.tree.k(e) {
        K::DotQualified => {
            let text = f.text_str(e).trim();
            let (prefix, name) = text.rsplit_once('.')?;
            let (r_part, ty_name) = prefix.rsplit_once('.')?;
            if ty_name != "id" {
                return None;
            }
            let r_ident = r_part.rsplit('.').next().unwrap_or(r_part);
            if r_ident != "R" {
                return None;
            }
            if r_part == "android.R" || (r_part == "R" && android::refers_to(f, b"R", "android.R")) {
                return None;
            }
            let clean = name.trim().trim_matches('`');
            (!clean.is_empty()).then(|| clean.to_string())
        }
        K::NameRef => {
            let ident = f.text(e);
            for imp in android::imports(f) {
                if !imp.star && imp.local_name() == ident {
                    if let Ok(path) = std::str::from_utf8(imp.path) {
                        if path.starts_with("android.R.") {
                            return None;
                        }
                        if let Some((prefix, id_name)) = path.rsplit_once('.') {
                            if prefix == "R.id" || prefix.ends_with(".R.id") {
                                return Some(id_name.to_string());
                            }
                        }
                    }
                    return None;
                }
            }
            None
        }
        _ => None,
    }
}

fn extract_string_const(cx: &Typed, e: u32) -> Option<String> {
    let e = psi::deparenthesize(cx.f, e);
    if cx.f.tree.k(e) == K::StringTemplate {
        if let Some(bytes) = psi::plain_string(cx.f, e) {
            if !bytes.contains(&b'\\') {
                return Some(String::from_utf8_lossy(bytes).into_owned());
            }
        }
    }
    None
}

fn simple_name_no_generics(fq: &str) -> &str {
    let no_gen = fq.split('<').next().unwrap_or(fq);
    no_gen.rsplit('.').next().unwrap_or(no_gen)
}

/// Exact port of `DefaultSdkInfo.isSubViewOf(parentViewFqcn, childViewFqcn)`.
fn is_sub_view_of(parent_fq: &str, child_fq: &str) -> bool {
    let parent = simple_name_no_generics(parent_fq);
    let mut child = simple_name_no_generics(child_fq);
    if parent == "View" {
        return true;
    }
    while child != "View" {
        if parent == child {
            return true;
        }
        if parent == "Checkable" && matches!(child, "CheckedTextView" | "CompoundButton") {
            return true;
        }
        let Some(next) = default_sdk_parent(child) else {
            // Unknown view tag: `DefaultSdkInfo.isSubViewOf` returns true!
            return true;
        };
        child = next;
    }
    false
}

fn default_sdk_parent(name: &str) -> Option<&'static str> {
    Some(match name {
        "AbsListView" => "AdapterView",
        "AbsSeekBar" => "ProgressBar",
        "AbsSpinner" => "AdapterView",
        "AbsoluteLayout" => "ViewGroup",
        "AdapterView" => "ViewGroup",
        "AnalogClock" => "View",
        "AutoCompleteTextView" => "EditText",
        "Button" => "TextView",
        "CheckBox" => "CompoundButton",
        "CheckedTextView" => "TextView",
        "Chronometer" => "TextView",
        "CompoundButton" => "Button",
        "DatePicker" => "FrameLayout",
        "DialerFilter" => "RelativeLayout",
        "DigitalClock" => "TextView",
        "EditText" => "TextView",
        "ExpandableListView" => "ListView",
        "FrameLayout" => "ViewGroup",
        "Gallery" => "AbsSpinner",
        "GridView" => "AbsListView",
        "HorizontalScrollView" => "FrameLayout",
        "ImageButton" => "ImageView",
        "ImageSwitcher" => "ViewSwitcher",
        "ImageView" => "View",
        "LinearLayout" => "ViewGroup",
        "ListView" => "AbsListView",
        "MediaController" => "FrameLayout",
        "MultiAutoCompleteTextView" => "AutoCompleteTextView",
        "NumberPicker" => "LinearLayout",
        "ProgressBar" => "View",
        "RadioButton" => "CompoundButton",
        "RadioGroup" => "LinearLayout",
        "RatingBar" => "AbsSeekBar",
        "RelativeLayout" => "ViewGroup",
        "ScrollView" => "FrameLayout",
        "SearchView" => "LinearLayout",
        "SeekBar" => "AbsSeekBar",
        "SlidingDrawer" => "ViewGroup",
        "Spinner" => "AbsSpinner",
        "SurfaceView" => "View",
        "Switch" => "CompoundButton",
        "TabHost" => "FrameLayout",
        "TabWidget" => "LinearLayout",
        "TableLayout" => "LinearLayout",
        "TableRow" => "LinearLayout",
        "TextSwitcher" => "ViewSwitcher",
        "TextView" => "View",
        "TimePicker" => "FrameLayout",
        "ToggleButton" => "CompoundButton",
        "TwoLineListItem" => "RelativeLayout",
        "VideoView" => "SurfaceView",
        "ViewAnimator" => "FrameLayout",
        "ViewFlipper" => "ViewAnimator",
        "ViewGroup" => "View",
        "ViewStub" => "View",
        "ViewSwitcher" => "ViewAnimator",
        "WebView" => "AbsoluteLayout",
        "ZoomButton" => "ImageButton",
        "ZoomControls" => "LinearLayout",
        _ => return None,
    })
}

/// Port of `ViewTypeDetector.isCompatible(context, castClass, layoutTag)`.
/// Checks `tagClass.isInheritor(castClass, true)`. Returns `true` if `tag` cannot be resolved
/// or its hierarchy is incomplete so greenlight never over-reports.
fn is_compatible_class(cp: &Classpath, proj_supers: &HashMap<String, (Vec<String>, bool)>, cast_fq: &str, layout_tag: &str) -> bool {
    let Some(tag_fq) = find_view_for_tag(cp, proj_supers, layout_tag) else {
        return true;
    };
    if tag_fq == cast_fq {
        return true;
    }
    let mut visited: HashSet<String> = HashSet::new();
    let mut stack: Vec<String> = vec![tag_fq];
    while let Some(cur) = stack.pop() {
        if cur == cast_fq {
            return true;
        }
        if !visited.insert(cur.clone()) {
            continue;
        }
        if let Some((supers, complete)) = proj_supers.get(&cur) {
            if !*complete {
                return true;
            }
            for s in supers {
                if s != &cur {
                    stack.push(s.clone());
                }
            }
        } else if let Some(cls) = cp.class(&cur) {
            for sup in &cls.supertypes {
                if let Some(sfq) = ty::fq_of(sup) {
                    if sfq != cur {
                        stack.push(sfq.to_string());
                    }
                }
            }
        } else {
            return true;
        }
    }
    false
}

fn find_view_for_tag(cp: &Classpath, proj_supers: &HashMap<String, (Vec<String>, bool)>, tag: &str) -> Option<String> {
    if !tag.contains('.') {
        for prefix in ["android.widget.", "android.view.", "android.webkit."] {
            let cand = format!("{prefix}{tag}");
            if cp.class(&cand).is_some() {
                return Some(cand);
            }
        }
        None
    } else if proj_supers.contains_key(tag) || cp.class(tag).is_some() {
        Some(tag.to_string())
    } else {
        None
    }
}

/// Replicate Java `HashSet<String>` (16 initial buckets, 0.75 load factor) iteration order
/// so multi-tag messages (`EditText|Button`) match lint byte-for-byte.
fn java_hash_set_order(items: &[String]) -> Vec<String> {
    fn java_hash(s: &str) -> u32 {
        let mut h: u32 = 0;
        for u in s.encode_utf16() {
            h = h.wrapping_mul(31).wrapping_add(u as u32);
        }
        h ^ (h >> 16)
    }
    let mut cap = 16usize;
    let mut buckets: Vec<Vec<(u32, String)>> = vec![Vec::new(); cap];
    let mut size = 0usize;
    for s in items {
        let h = java_hash(s);
        let idx = (cap - 1) & (h as usize);
        if buckets[idx].iter().any(|(_, existing)| existing == s) {
            continue;
        }
        buckets[idx].push((h, s.clone()));
        size += 1;
        if size > (cap * 3) / 4 {
            let new_cap = cap * 2;
            let mut new_buckets: Vec<Vec<(u32, String)>> = vec![Vec::new(); new_cap];
            for b in buckets {
                for (eh, es) in b {
                    let ni = (new_cap - 1) & (eh as usize);
                    new_buckets[ni].push((eh, es));
                }
            }
            buckets = new_buckets;
            cap = new_cap;
        }
    }
    buckets.into_iter().flatten().map(|(_, s)| s).collect()
}
