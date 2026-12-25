//! lint's safe quick fixes: what `lint --apply-suggestions` writes, for the findings of the checks
//! below.
//!
//! lint applies a finding's fix when the detector marked it `autoFix()` (robot and independent).
//! Its `LintFixPerformer` (lint-api `com/android/tools/lint/client/api/LintFixPerformer.kt`) turns
//! each fix into edits of the file's text, sorts them from the end of the file to its start, drops
//! duplicates, skips a file whose edits overlap, and writes the text back as UTF-8. This module is
//! a port of that for the fixes greenlight knows (`FIXES`): the edits are computed from the same
//! text and positions lint's DOM has (`PositionXmlParser`), in the same order, so the file written
//! is lint's byte for byte.
//!
//! Where greenlight cannot be sure of lint's answer it leaves the file alone, a subset of what lint
//! changes: a file in another encoding than UTF-8 (lint writes it back as UTF-8, whatever its
//! declaration says), text before the first `<` that lint drops, an attribute lint's position
//! search would not find, a root element with a prefix or a default namespace.
//!
//! `greenlight fix --lint` (`cli.rs`) runs the checks, keeps the findings a `check` would report
//! (suppression, `lint.xml`, the baseline), and hands each file's to `fix_file`.

use crate::kotlin::{KtFile, KtWorkspace, K};
use crate::xml::{XmlDoc, XmlEncoding, XmlFile, ANDROID_URI, AUTO_URI, TOOLS_URI};

/// A fix as a detector builds it (`LintFix`), for the kinds ported.
#[derive(Clone, Copy, Debug)]
pub enum Fix {
    /// `fix().set(namespace, attribute, value)` (`LintFix.SetAttribute`), at the finding's element;
    /// `value` `None` is `fix().unset(...)`. The value is a constant without characters XML
    /// escapes in an attribute.
    SetAttribute { uri: Option<&'static [u8]>, name: &'static str, value: Option<&'static str> },
    /// `SetAttribute` gated on the finding's message containing `needle` (`AppLinkWarning`).
    SetAttributeIfMsgContains { needle: &'static str, uri: Option<&'static [u8]>, name: &'static str, value: Option<&'static str> },
    /// Delete child `<item quantity="...">` elements of `<plurals>` whose quantities are listed in
    /// the `UnusedQuantity` finding message.
    DeleteUnusedPluralItems,
    /// Composite: set `(uri, name, value)` on the element owning the reported attribute, and unset
    /// the reported attribute (`EllipsizeMaxLines`).
    SetAndUnsetReported { uri: Option<&'static [u8]>, name: &'static str, value: &'static str },
    /// Delete the reported XML element (and its full line when alone on the line, as
    /// `LintFixPerformer` does for `WearBackNavigation`).
    DeleteElement,
    /// Unset the reported XML attribute when the finding's message contains `needle`
    /// (`RtlHardcoded` redundant left/right attributes).
    UnsetReportedIfMsgContains { needle: &'static str },
    /// Move the reported XML attribute to `uri` (preserving its value and declaring the namespace
    /// on the root if needed) and unset the original attribute (`GridLayout`).
    MoveAttrToUri { uri: &'static [u8] },
    /// In a Kotlin file, replace the opening `/*` of the block comment covering the finding with
    /// `/**` (`WrongCommentType`).
    KotlinBlockCommentToKdoc,
    /// In a Kotlin file, delete the reported unnecessary array-initialization lambda (and leading
    /// horizontal whitespace before it, matching `ArrayInitDetector`'s `autoFix()`).
    KotlinDeleteInitLambda,
    /// In an XML attribute reported by `RelativeClassResolution`, replace the relative class name
    /// with the fully qualified name named in the finding message.
    XmlReplaceAttrValueFromMsg,
    /// In an XML vector `android:pathData` attribute reported by `InvalidVectorPath`, replace the
    /// invalid number token at the finding offset with the replacement named in the message.
    XmlReplaceVectorPathNumber,
    /// In an XML attribute reported by `InnerclassSeparator`, replace the `.`-separated inner
    /// class name with the `$`-separated name named in the message.
    XmlReplaceInnerclassSeparator,
    /// In a Kotlin file, remove the redundant lambda from `trim { ... }` / `trim({ ... })`
    /// (`TrimDetector`'s `autoFix()`).
    KotlinRemoveTrimLambda,
    /// In a Kotlin file, replace an `@IntDef(..., flag = true)` constant literal with `1 shl N`
    /// (`AnnotationDetector`'s `ShiftFlags` `autoFix()`).
    KotlinReplaceShiftFlag,
    /// In a Kotlin file, replace `@TargetApi` with `@androidx.annotation.RequiresApi`
    /// (`AnnotationDetector`'s `UseRequiresApi` `autoFix()`).
    KotlinTargetApiToRequiresApi,
    /// In a Kotlin file, annotate `Parcelable` `CREATOR` with `@JvmField`
    /// (`ParcelDetector`'s `ParcelCreator` `autoFix()`).
    KotlinAnnotateJvmField,
    /// In a `.kts` Gradle build script, apply `GradleDetector`'s `GradleDeprecated` `autoFix()`
    /// (`packageName` -> `applicationId`, `packageNameSuffix` -> `applicationIdSuffix`,
    /// deprecated `android`/`android-library` plugin IDs).
    KotlinGradleDeprecated,
    /// In a `.kts` Gradle build script, apply `GradleDetector`'s single-target
    /// `GradleDeprecatedConfiguration` `autoFix()` (e.g. `provided` -> `compileOnly`,
    /// `testCompile` -> `testImplementation`).
    KotlinGradleDeprecatedConfig,
    /// In a Kotlin file, replace a platform widget superclass with its AppCompat delegate
    /// (`AppCompatCustomViewDetector`'s `autoFix()`).
    KotlinAppCompatCustomView,
    /// In a Kotlin file, delete a warning-only redundant `@Nullable`/`@NonNull` annotation
    /// (`KotlinNullnessAnnotationDetector`'s `autoFix()`).
    KotlinDeleteRedundantNullness,
}

/// The issues whose findings greenlight fixes, with the fix each one's detector reports with
/// `autoFix()`. Each is checked against `lint --apply-suggestions` (`tests/lint_fix.rs`).
pub static FIXES: &[(&str, Fix)] = &[
    // InefficientWeightDetector: `fix().set(ANDROID_URI, ATTR_BASELINE_ALIGNED, VALUE_FALSE).autoFix()`.
    ("DisableBaselineAlignment", Fix::SetAttribute { uri: Some(ANDROID_URI), name: "baselineAligned", value: Some("false") }),
    // ChromeOsDetector: `fix().set(ANDROID_URI, ATTR_REQUIRED, VALUE_FALSE).autoFix()`.
    ("UnsupportedChromeOsHardware", Fix::SetAttribute { uri: Some(ANDROID_URI), name: "required", value: Some("false") }),
    // AndroidTvDetector: `fix().set(ANDROID_URI, ATTR_REQUIRED, VALUE_FALSE).autoFix()`.
    ("UnsupportedTvHardware", Fix::SetAttribute { uri: Some(ANDROID_URI), name: "required", value: Some("false") }),
    // EllipsizeMaxLinesDetector: composite `set(ANDROID_URI, "singleLine", "true")` + `unset(ANDROID_URI, attr)`.
    ("EllipsizeMaxLines", Fix::SetAndUnsetReported { uri: Some(ANDROID_URI), name: "singleLine", value: "true" }),
    // WearBackNavigationDetector: `fix().replace().with("").autoFix()` on `<item name="android:windowSwipeToDismiss">false</item>`.
    ("WearBackNavigation", Fix::DeleteElement),
    // RtlDetector: `fix().unset(ANDROID_URI, oldAttribute).autoFix()` on redundant left/right attributes.
    ("RtlHardcoded", Fix::UnsetReportedIfMsgContains { needle: "Redundant attribute" }),
    // GridLayoutDetector: move `android:layout_*` attribute to `app:layout_*` (`AUTO_URI`).
    ("GridLayout", Fix::MoveAttrToUri { uri: AUTO_URI }),
    // WrongCommentTypeDetector: replace `/*` with `/**`.
    ("WrongCommentType", Fix::KotlinBlockCommentToKdoc),
    // ArrayInitDetector: delete the unnecessary zero-init lambda.
    ("UnnecessaryArrayInit", Fix::KotlinDeleteInitLambda),
    // AppLinksValidDetector: `fix().set(ANDROID_URI, "autoVerify", "true").autoFix()`.
    (
        "AppLinkWarning",
        Fix::SetAttributeIfMsgContains {
            needle: "missing the `autoVerify` attribute",
            uri: Some(ANDROID_URI),
            name: "autoVerify",
            value: Some("true"),
        },
    ),
    // PluralsDetector: `fix().name("Remove unused quantities").composite(deletions).autoFix()`.
    ("UnusedQuantity", Fix::DeleteUnusedPluralItems),
    // RelativeClassAttributeDetector: `fix().replace().text(old).with(fqcn).autoFix()`.
    ("RelativeClassResolution", Fix::XmlReplaceAttrValueFromMsg),
    // VectorPathDetector: `fix().replace().text(old).with(new).range(loc).autoFix()`.
    ("InvalidVectorPath", Fix::XmlReplaceVectorPathNumber),
    // MissingClassDetector: `fix().replace().text(raw).with(fixed).autoFix()`.
    ("InnerclassSeparator", Fix::XmlReplaceInnerclassSeparator),
    // TrimDetector: `fix().replace().pattern(\s*<lambda>).with("()" or "").autoFix()`.
    ("TrimLambda", Fix::KotlinRemoveTrimLambda),
    // AnnotationDetector: `fix().replace().with("1 shl N").autoFix()`.
    ("ShiftFlags", Fix::KotlinReplaceShiftFlag),
    // AnnotationDetector: `fix().replace().pattern(...).with("androidx.annotation.RequiresApi").autoFix()`.
    ("UseRequiresApi", Fix::KotlinTargetApiToRequiresApi),
    // ParcelDetector: `fix().annotate("kotlin.jvm.JvmField", ...).autoFix()`.
    ("ParcelCreator", Fix::KotlinAnnotateJvmField),
    // GradleDetector: `packageName` -> `applicationId`, `packageNameSuffix` -> `applicationIdSuffix`, deprecated plugin IDs.
    ("GradleDeprecated", Fix::KotlinGradleDeprecated),
    // GradleDetector: single-target deprecated dependency configurations (`provided` -> `compileOnly`, etc.).
    ("GradleDeprecatedConfiguration", Fix::KotlinGradleDeprecatedConfig),
    // AppCompatCustomViewDetector: `fix().replace().all().with(delegate).autoFix()`.
    ("AppCompatCustomView", Fix::KotlinAppCompatCustomView),
    // KotlinNullnessAnnotationDetector: delete redundant (warning-only) nullness annotations.
    ("KotlinNullnessAnnotation", Fix::KotlinDeleteRedundantNullness),
];

/// The fix lint applies to a finding of this issue, if greenlight has it.
pub fn fix_for(id: &str) -> Option<&'static Fix> {
    FIXES.iter().find(|(i, _)| *i == id).map(|(_, f)| f)
}

/// One edit of the text (`PendingEdit`): replace `start..end` with `text`. Offsets are bytes of the
/// file as read, where lint's are characters of the decoded text: the two agree on what they
/// point at, since everything the edits are computed from is compared character by character.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

impl Edit {
    fn is_replace(&self) -> bool {
        self.end > self.start
    }
}

/// `PendingEdit.compareTo`: later edits first; at one offset, replacements before insertions;
/// then the longer first. (`sortPriority` is the same for every edit of these fixes.)
fn edit_order(a: &Edit, b: &Edit) -> std::cmp::Ordering {
    b.start.cmp(&a.start).then_with(|| (!a.is_replace()).cmp(&!b.is_replace())).then_with(|| b.end.cmp(&a.end))
}

/// What fixing a file gives: its new bytes (never the bytes it had) and the number of edits made.
pub struct Fixed {
    pub output: Vec<u8>,
    pub edits: usize,
}

/// Fix the findings in one XML or Kotlin file, whose bytes are `buf`: `at` holds, per finding,
/// the 1-based line and column it was reported at, its message, and its fix. `None` when nothing
/// changes, or the file is one greenlight leaves alone.
pub fn fix_file(path: &str, buf: Vec<u8>, at: &[(u32, u32, &str, &Fix)]) -> Option<Fixed> {
    if path.ends_with(".kt") || path.ends_with(".kts") {
        return fix_kotlin_file(path, buf, at);
    }
    fix_xml_file(path, buf, at)
}

fn fix_xml_file(path: &str, mut buf: Vec<u8>, at: &[(u32, u32, &str, &Fix)]) -> Option<Fixed> {
    let mut doc = XmlDoc::default();
    // A UTF-8 file, the only kind fixed, is parsed as it is: `buf` stays the file's bytes.
    doc.parse_file(&mut buf);
    // lint reads the file as text and writes that text back as UTF-8 (without a byte order mark):
    // only a UTF-8 file comes back as it was, the edits aside.
    let skip = if doc.bom { 3 } else { 0 };
    if doc.errors != 0 || doc.encoding != XmlEncoding::Utf8 || doc.text_start as usize != skip || std::str::from_utf8(&buf).is_err() {
        return None;
    }
    let f = XmlFile { path, src: &buf, doc: &doc, kind: crate::rules::XmlKind::Other };
    let offsets = offsets_at(&f, &at.iter().map(|&(line, col, _, _)| (line, col)).collect::<Vec<_>>());
    let mut edits: Vec<Edit> = Vec::new();
    let mut root_ns = RootNs::default();
    for (&(_, _, msg, fix), off) in at.iter().zip(offsets) {
        let Some(off) = off else {
            continue;
        };
        match *fix {
            Fix::SetAttribute { uri, name, value } => {
                let Some(e) = elem_at(&doc, off).or_else(|| elem_containing_attr(&doc, off)) else {
                    continue;
                };
                // An edit lint would make that greenlight cannot tell: the whole file is left alone.
                if !set_attribute(&f, e, uri, name, value, &mut root_ns, &mut edits)? {
                    continue;
                }
            }
            Fix::SetAttributeIfMsgContains { needle, uri, name, value } => {
                if !msg.contains(needle) {
                    continue;
                }
                let Some(e) = elem_at(&doc, off).or_else(|| elem_containing_attr(&doc, off)) else {
                    continue;
                };
                if !set_attribute(&f, e, uri, name, value, &mut root_ns, &mut edits)? {
                    continue;
                }
            }
            Fix::DeleteUnusedPluralItems => {
                let Some(e) = elem_at(&doc, off) else {
                    continue;
                };
                // Message format: `... the following quantities are not relevant: \`one\`, \`two\``
                let Some((_, tail)) = msg.split_once("not relevant:") else {
                    continue;
                };
                let unused: Vec<&str> = tail.split('`').skip(1).step_by(2).collect();
                if unused.is_empty() {
                    continue;
                }
                for child in f.children(e) {
                    if f.name(child) != b"item" {
                        continue;
                    }
                    let Some(q) = f.attr(child, b"quantity") else {
                        continue;
                    };
                    let qv = f.value(q);
                    let Ok(q_str) = std::str::from_utf8(&qv) else {
                        continue;
                    };
                    if !unused.contains(&q_str) {
                        continue;
                    }
                    let el = doc.elems[child as usize];
                    let (start, end) = delete_element_range(&buf, skip, el.start as usize, el.close_end as usize);
                    edits.push(Edit { start, end, text: String::new() });
                }
            }
            Fix::SetAndUnsetReported { uri, name, value } => {
                let Some((e, attr_local)) = attr_at(&f, off) else {
                    continue;
                };
                set_attribute(&f, e, uri, name, Some(value), &mut root_ns, &mut edits)?;
                set_attribute(&f, e, Some(ANDROID_URI), &attr_local, None, &mut root_ns, &mut edits)?;
            }
            Fix::DeleteElement => {
                let Some(e) = elem_at(&doc, off) else {
                    continue;
                };
                let el = doc.elems[e as usize];
                let (start, end) = delete_element_range(&buf, skip, el.start as usize, el.close_end as usize);
                edits.push(Edit { start, end, text: String::new() });
            }
            Fix::UnsetReportedIfMsgContains { needle } => {
                if !msg.contains(needle) {
                    continue;
                }
                let Some((e, attr_local)) = attr_at(&f, off) else {
                    continue;
                };
                set_attribute(&f, e, Some(ANDROID_URI), &attr_local, None, &mut root_ns, &mut edits)?;
            }
            Fix::MoveAttrToUri { uri } => {
                let Some((e, attr_local, attr_val)) = attr_with_value_at(&f, off) else {
                    continue;
                };
                set_attribute(&f, e, Some(uri), &attr_local, Some(&attr_val), &mut root_ns, &mut edits)?;
                set_attribute(&f, e, Some(ANDROID_URI), &attr_local, None, &mut root_ns, &mut edits)?;
            }
            Fix::XmlReplaceAttrValueFromMsg => {
                // `Relative class name (`{old}`) ... Use the fully qualified name instead: `{new}``
                let Some(old) = msg.strip_prefix("Relative class name (`").and_then(|s| s.split('`').next()) else {
                    continue;
                };
                let Some(new) = msg.split_once("instead: `").and_then(|(_, s)| s.split('`').next()) else {
                    continue;
                };
                if let Some((vs, ve)) = attr_value_span_at(&f, off) {
                    if let Some(pos) = find_bytes(&buf[vs..ve], old.as_bytes()) {
                        edits.push(Edit { start: vs + pos, end: vs + pos + old.len(), text: new.to_string() });
                    }
                }
            }
            Fix::XmlReplaceVectorPathNumber => {
                let pair = if let Some(rest) = msg.strip_prefix("Use ").and_then(|s| s.strip_suffix(" to avoid crashes on some devices")) {
                    rest.split_once(" instead of ").map(|(new, old)| (old, new))
                } else if let Some(rest) = msg.strip_prefix("Avoid scientific notation (`") {
                    let old = rest.split('`').next();
                    let new = rest.split_once(". Use `").and_then(|(_, s)| s.split('`').next());
                    old.zip(new)
                } else {
                    None
                };
                if let Some((old, new)) = pair {
                    let s = off as usize;
                    if buf.get(s..s + old.len()) == Some(old.as_bytes()) {
                        edits.push(Edit { start: s, end: s + old.len(), text: new.to_string() });
                    }
                }
            }
            Fix::XmlReplaceInnerclassSeparator => {
                // `Use '$' instead of '.' for inner classes; replace "{old}" with "{new}"`
                let Some((_, tail)) = msg.split_once("replace \"") else {
                    continue;
                };
                let Some((old, rest)) = tail.split_once("\" with \"") else {
                    continue;
                };
                let Some(new) = rest.strip_suffix('"') else {
                    continue;
                };
                if let Some((vs, ve)) = attr_value_span_at(&f, off) {
                    if let Some(pos) = find_bytes(&buf[vs..ve], old.as_bytes()) {
                        edits.push(Edit { start: vs + pos, end: vs + pos + old.len(), text: new.to_string() });
                    }
                }
            }
            Fix::KotlinBlockCommentToKdoc
            | Fix::KotlinDeleteInitLambda
            | Fix::KotlinRemoveTrimLambda
            | Fix::KotlinReplaceShiftFlag
            | Fix::KotlinTargetApiToRequiresApi
            | Fix::KotlinAnnotateJvmField
            | Fix::KotlinGradleDeprecated
            | Fix::KotlinGradleDeprecatedConfig
            | Fix::KotlinAppCompatCustomView
            | Fix::KotlinDeleteRedundantNullness => {}
        }
    }
    if edits.is_empty() {
        return None;
    }
    // `applyEdits`: sorted (a stable sort, as Kotlin's), duplicates dropped, and a file whose
    // edits overlap is not edited at all.
    let edits = sorted_unique(edits);
    // Ascending, each must start at or after the end of the one before.
    if edits.windows(2).any(|w| w[0].start < w[1].end) {
        return None;
    }
    let out = apply_edits(&buf, skip, &edits);
    if out == buf {
        return None;
    }
    Some(Fixed { output: out, edits: edits.len() })
}

/// Compute the byte range to delete for an XML element, removing its whole line (leading indent +
/// trailing newline) when alone on its line, matching `LintFixPerformer`'s blank-line cleanup.
fn delete_element_range(buf: &[u8], skip: usize, mut start: usize, mut end: usize) -> (usize, usize) {
    let mut line_start = start;
    while line_start > skip && matches!(buf[line_start - 1], b' ' | b'\t') {
        line_start -= 1;
    }
    let at_bol = line_start == skip || buf[line_start - 1] == b'\n';
    let mut line_end = end;
    while line_end < buf.len() && matches!(buf[line_end], b' ' | b'\t') {
        line_end += 1;
    }
    if at_bol && line_end < buf.len() && buf[line_end] == b'\r' && buf.get(line_end + 1) == Some(&b'\n') {
        start = line_start;
        end = line_end + 2;
    } else if at_bol && line_end < buf.len() && buf[line_end] == b'\n' {
        start = line_start;
        end = line_end + 1;
    }
    (start, end)
}

fn fix_kotlin_file(path: &str, buf: Vec<u8>, at: &[(u32, u32, &str, &Fix)]) -> Option<Fixed> {
    if std::str::from_utf8(&buf).is_err() {
        return None;
    }
    let skip = if buf.starts_with(b"\xEF\xBB\xBF") { 3 } else { 0 };
    // Preserve original bytes/line-endings: only edit UTF-8 without CRLF rewriting.
    let mut norm = buf[skip..].to_vec();
    let has_crlf = norm.windows(2).any(|w| w == b"\r\n");
    if has_crlf {
        // Keep exact byte mapping on LF files; skip CRLF Kotlin files to stay byte-safe.
        return None;
    }
    let mut ws = KtWorkspace::default();
    if path.ends_with(".kts") {
        ws.parse_script(&norm);
    } else {
        ws.parse(&norm);
    }
    let kf = KtFile::new(path, &norm, &ws.lexed, &ws.tree);
    let mut edits: Vec<Edit> = Vec::new();
    for &(line, col, msg, fix) in at {
        let Some(off) = kt_offset_at(&norm, &ws.lexed.line_starts, line, col) else {
            continue;
        };
        match *fix {
            Fix::KotlinBlockCommentToKdoc => {
                // Find the block comment containing `off` whose opener is `/*` (not `/**`).
                if let Some(c) = ws.lexed.comments.iter().find(|c| c.start <= off && off < c.end) {
                    let cs = c.start as usize;
                    let ce = c.end as usize;
                    if ce >= cs + 2 && &norm[cs..cs + 2] == b"/*" && !norm[cs..ce].starts_with(b"/**") {
                        edits.push(Edit { start: skip + cs, end: skip + cs + 2, text: "/**".to_string() });
                    }
                }
            }
            Fix::KotlinDeleteInitLambda => {
                // Find the lambda (or anonymous fun) starting at `off`.
                let mut found: Option<(usize, usize)> = None;
                for i in 0..ws.tree.kind.len() {
                    let k = ws.tree.kind[i];
                    if matches!(k, K::Lambda | K::Fun) {
                        let (s, e) = kf.span(i as u32);
                        if s == off {
                            found = Some((s as usize, e as usize));
                            break;
                        }
                    }
                }
                if let Some((mut start, end)) = found {
                    // Delete preceding horizontal spaces/tabs before the lambda, as lint's
                    // `ArrayInitDetector` (`range(start - leadingSpaces, end)`) does.
                    while start > 0 && matches!(norm[start - 1], b' ' | b'\t') {
                        start -= 1;
                    }
                    edits.push(Edit { start: skip + start, end: skip + end, text: String::new() });
                }
            }
            Fix::KotlinRemoveTrimLambda => {
                // Find the `K::Lambda` starting at `off` and its enclosing `K::Call`.
                let lambda_node = (0..ws.tree.kind.len()).find(|&i| ws.tree.kind[i] == K::Lambda && kf.span(i as u32).0 == off);
                if let Some(li) = lambda_node {
                    let (ls, le) = kf.span(li as u32);
                    let mut cur = ws.tree.parent_of(li as u32);
                    let mut call_node = None;
                    while let Some(p) = cur {
                        if ws.tree.kind[p as usize] == K::Call {
                            call_node = Some(p);
                            break;
                        }
                        cur = ws.tree.parent_of(p);
                    }
                    if let Some(call) = call_node {
                        let call_start = kf.span(call).0 as usize;
                        let has_parens = ws.tree.child(call, K::ValueArgumentList).is_some();
                        let mut start = ls as usize;
                        while start > call_start && matches!(norm[start - 1], b' ' | b'\t' | b'\r' | b'\n') {
                            start -= 1;
                        }
                        let replacement = if has_parens { String::new() } else { "()".to_string() };
                        edits.push(Edit { start: skip + start, end: skip + le as usize, text: replacement });
                    }
                }
            }
            Fix::KotlinReplaceShiftFlag => {
                // `Consider declaring this constant using 1 shl N instead`
                if let Some(rep) = msg.split_once("using ").and_then(|(_, s)| s.strip_suffix(" instead")) {
                    if let Some(tok) = ws.lexed.toks.iter().find(|t| t.start == off) {
                        edits.push(Edit {
                            start: skip + tok.start as usize,
                            end: skip + tok.end as usize,
                            text: rep.to_string(),
                        });
                    }
                }
            }
            Fix::KotlinTargetApiToRequiresApi => {
                // Find the `K::AnnotationEntry` at `off`, replace `TargetApi` or
                // `android.annotation.TargetApi` with `androidx.annotation.RequiresApi`.
                let entry = (0..ws.tree.kind.len()).find(|&i| ws.tree.kind[i] == K::AnnotationEntry && kf.span(i as u32).0 == off);
                if let Some(ei) = entry {
                    if let Some(tr) = ws.tree.child(ei as u32, K::TypeReference) {
                        let (ts, te) = kf.span(tr);
                        let raw = &norm[ts as usize..te as usize];
                        if raw == b"TargetApi" || raw == b"android.annotation.TargetApi" {
                            edits.push(Edit {
                                start: skip + ts as usize,
                                end: skip + te as usize,
                                text: "androidx.annotation.RequiresApi".to_string(),
                            });
                        }
                    }
                }
            }
            Fix::KotlinAnnotateJvmField => {
                if !msg.contains("@JvmField") {
                    continue;
                }
                // Find the `K::Property` enclosing `off` (finding is reported at the property's name).
                let prop = (0..ws.tree.kind.len()).find(|&i| {
                    if ws.tree.kind[i] != K::Property {
                        return false;
                    }
                    let (ps, pe) = kf.span(i as u32);
                    ps <= off && off < pe
                });
                if let Some(pi) = prop {
                    let ps = kf.span(pi as u32).0 as usize;
                    let mut line_start = ps;
                    while line_start > 0 && norm[line_start - 1] != b'\n' {
                        line_start -= 1;
                    }
                    let prefix = &norm[line_start..ps];
                    let text = if prefix.iter().all(|&b| b == b' ' || b == b'\t') {
                        let indent = std::str::from_utf8(prefix).unwrap_or("");
                        format!("@JvmField\n{indent}")
                    } else {
                        "@JvmField ".to_string()
                    };
                    edits.push(Edit { start: skip + ps, end: skip + ps, text });
                }
            }
            Fix::KotlinGradleDeprecated => {
                let s = off as usize;
                if msg == "Deprecated: Replace 'packageName' with 'applicationId'" {
                    if norm.get(s..s + "packageName".len()) == Some(b"packageName") {
                        edits.push(Edit { start: skip + s, end: skip + s + "packageName".len(), text: "applicationId".to_string() });
                    }
                } else if msg == "Deprecated: Replace 'packageNameSuffix' with 'applicationIdSuffix'" {
                    if norm.get(s..s + "packageNameSuffix".len()) == Some(b"packageNameSuffix") {
                        edits.push(Edit { start: skip + s, end: skip + s + "packageNameSuffix".len(), text: "applicationIdSuffix".to_string() });
                    }
                } else if let Some(rest) = msg.strip_prefix('\'') {
                    if let Some((old, tail)) = rest.split_once("' is deprecated; use '") {
                        if let Some(new) = tail.strip_suffix("' instead") {
                            // `off` points at the string literal (e.g. `"android-library"`).
                            let end = norm[s..].iter().position(|&b| b == b'\n').map_or(norm.len(), |p| s + p);
                            if let Some(pos) = find_bytes(&norm[s..end], old.as_bytes()) {
                                edits.push(Edit {
                                    start: skip + s + pos,
                                    end: skip + s + pos + old.len(),
                                    text: new.to_string(),
                                });
                            }
                        }
                    }
                }
            }
            Fix::KotlinGradleDeprecatedConfig => {
                // `` `{old}` is deprecated; replace with `{new}` ``
                // (Multi-choice `compile` uses `replace with either ...` and is skipped.)
                if let Some(rest) = msg.strip_prefix('`') {
                    if let Some((old, tail)) = rest.split_once("` is deprecated; replace with `") {
                        if let Some(new) = tail.strip_suffix('`') {
                            let s = off as usize;
                            if norm.get(s..s + old.len()) == Some(old.as_bytes()) {
                                edits.push(Edit {
                                    start: skip + s,
                                    end: skip + s + old.len(),
                                    text: new.to_string(),
                                });
                            }
                        }
                    }
                }
            }
            Fix::KotlinAppCompatCustomView => {
                // `This custom view should extend `{delegate}` instead`
                if let Some(delegate) = msg.split_once('`').and_then(|(_, s)| s.split('`').next()) {
                    let tr = (0..ws.tree.kind.len()).find(|&i| ws.tree.kind[i] == K::TypeReference && kf.span(i as u32).0 == off);
                    if let Some(ti) = tr {
                        let (ts, te) = kf.span(ti as u32);
                        edits.push(Edit {
                            start: skip + ts as usize,
                            end: skip + te as usize,
                            text: delegate.to_string(),
                        });
                    }
                }
            }
            Fix::KotlinDeleteRedundantNullness => {
                if !msg.contains("is already implied by the Kotlin type") {
                    continue;
                }
                let ann = (0..ws.tree.kind.len()).find(|&i| ws.tree.kind[i] == K::AnnotationEntry && kf.span(i as u32).0 == off);
                if let Some(ai) = ann {
                    let (as_, ae) = kf.span(ai as u32);
                    let (as_, ae) = (as_ as usize, ae as usize);
                    let mut line_start = as_;
                    while line_start > 0 && norm[line_start - 1] != b'\n' {
                        line_start -= 1;
                    }
                    let mut line_end = ae;
                    while line_end < norm.len() && norm[line_end] != b'\n' && norm[line_end] != b'\r' {
                        line_end += 1;
                    }
                    let alone_before = norm[line_start..as_].iter().all(|&b| b == b' ' || b == b'\t');
                    let alone_after = norm[ae..line_end].iter().all(|&b| b == b' ' || b == b'\t');
                    if alone_before && alone_after && line_end < norm.len() {
                        let mut del_end = line_end;
                        if norm.get(del_end) == Some(&b'\r') {
                            del_end += 1;
                        }
                        if norm.get(del_end) == Some(&b'\n') {
                            del_end += 1;
                        }
                        edits.push(Edit { start: skip + line_start, end: skip + del_end, text: String::new() });
                    } else {
                        let mut del_end = ae;
                        while del_end < norm.len() && matches!(norm[del_end], b' ' | b'\t') {
                            del_end += 1;
                        }
                        edits.push(Edit { start: skip + as_, end: skip + del_end, text: String::new() });
                    }
                }
            }
            _ => {}
        }
    }
    let _ = &mut norm;
    if edits.is_empty() {
        return None;
    }
    let edits = sorted_unique(edits);
    if edits.windows(2).any(|w| w[0].start < w[1].end) {
        return None;
    }
    let out = apply_edits(&buf, skip, &edits);
    if out == buf {
        return None;
    }
    Some(Fixed { output: out, edits: edits.len() })
}

fn kt_offset_at(src: &[u8], line_starts: &[u32], line: u32, col: u32) -> Option<u32> {
    let &start = line.checked_sub(1).and_then(|l| line_starts.get(l as usize))?;
    let mut c = 1u32;
    let mut p = start as usize;
    while c < col {
        let &b = src.get(p)?;
        if b == b'\n' {
            return None;
        }
        let (len, units) = match b {
            0xF0.. => (4, 2),
            0xE0.. => (3, 1),
            0xC0.. => (2, 1),
            _ => (1, 1),
        };
        c += units;
        p += len;
    }
    (c == col).then(|| u32::try_from(p).ok()).flatten()
}

/// Element whose start tag contains an attribute at `off`.
fn elem_containing_attr(doc: &XmlDoc, off: u32) -> Option<u32> {
    let i = doc.elems.partition_point(|el| el.start <= off).checked_sub(1)?;
    let el = doc.elems[i];
    (off >= el.start && off < el.open_end).then_some(i as u32)
}

/// Find the element and local name of the attribute starting at `off`.
fn attr_at(f: &XmlFile, off: u32) -> Option<(u32, String)> {
    let e = elem_containing_attr(f.doc, off)?;
    for a in f.attrs(e) {
        if a.name_start == off || a.value_start == off {
            let local = std::str::from_utf8(f.local(a)).ok()?.to_string();
            return Some((e, local));
        }
    }
    None
}

/// Find the element, local name, and raw UTF-8 value of the attribute starting at `off`.
fn attr_with_value_at(f: &XmlFile, off: u32) -> Option<(u32, String, String)> {
    let e = elem_containing_attr(f.doc, off)?;
    for a in f.attrs(e) {
        if a.name_start == off || a.value_start == off {
            let local = std::str::from_utf8(f.local(a)).ok()?.to_string();
            let val = std::str::from_utf8(f.attr_value(a)).ok()?.to_string();
            return Some((e, local, val));
        }
    }
    None
}

/// Find the raw byte span `(value_start, value_end)` of the XML attribute covering `off`.
fn attr_value_span_at(f: &XmlFile, off: u32) -> Option<(usize, usize)> {
    let e = elem_containing_attr(f.doc, off)?;
    for a in f.attrs(e) {
        if off >= a.name_start && off <= a.value_end {
            return Some((a.value_start as usize, a.value_end as usize));
        }
    }
    None
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// The edits in lint's order (`edit_order`, a stable sort), each kept once. Equal edits sort next
/// to each other, among those with their start and end: only that run of the edits kept is
/// looked at.
fn sorted_unique(mut edits: Vec<Edit>) -> Vec<Edit> {
    edits.sort_by(edit_order);
    let mut unique: Vec<Edit> = Vec::with_capacity(edits.len());
    for e in edits {
        let dup = unique.iter().rev().take_while(|u| u.start == e.start && u.end == e.end).any(|u| u.text == e.text);
        if !dup {
            unique.push(e);
        }
    }
    unique
}

/// `buf` from `skip` on with `edits` (`sorted_unique`, none overlapping) made. lint makes them
/// from the last to the first; here they are made in one pass from the start, the text between
/// them copied once. Of edits at one offset, the one sorted last, made last, ends up first.
fn apply_edits(buf: &[u8], skip: usize, edits: &[Edit]) -> Vec<u8> {
    let len = (buf.len() - skip) + edits.iter().map(|e| e.text.len()).sum::<usize>() - edits.iter().map(|e| e.end - e.start).sum::<usize>();
    let mut out: Vec<u8> = Vec::with_capacity(len);
    let mut pos = skip;
    for e in edits.iter().rev() {
        out.extend_from_slice(&buf[pos..e.start]);
        out.extend_from_slice(e.text.as_bytes());
        pos = e.end;
    }
    out.extend_from_slice(&buf[pos..]);
    out
}

/// The element that starts, or whose name starts, at `off`. Elements are in document order, so
/// by their starts; an element's name is after its start and before the next element's.
fn elem_at(doc: &XmlDoc, off: u32) -> Option<u32> {
    let i = doc.elems.partition_point(|el| el.start < off);
    if doc.elems.get(i).is_some_and(|el| el.start == off) {
        return Some(i as u32);
    }
    let i = i.checked_sub(1)?;
    (doc.elems[i].name_start == off).then_some(i as u32)
}

/// The byte offsets of 1-based lines and columns as `XmlDoc::line_col` gives them (the column in
/// UTF-16 code units, the first line's from where lint's text starts), where there is one. One
/// pass over each line in order, however many are asked of it: a minified layout is one long line.
fn offsets_at(f: &XmlFile, at: &[(u32, u32)]) -> Vec<Option<u32>> {
    let (src, starts) = (f.src, &f.doc.line_starts);
    let mut order: Vec<usize> = (0..at.len()).collect();
    order.sort_by_key(|&i| at[i]);
    let mut out = vec![None; at.len()];
    // The line walked, and the column and offset reached on it.
    let mut cur: Option<(u32, u32, usize)> = None;
    for i in order {
        let (line, col) = at[i];
        let (mut c, mut p) = match cur {
            Some((l, c, p)) if l == line => (c, p),
            _ => {
                let Some(&start) = line.checked_sub(1).and_then(|l| starts.get(l as usize)) else { continue };
                (1, (start as usize).max(if line == 1 { f.doc.text_start as usize } else { 0 }))
            }
        };
        while c < col {
            let Some(&b) = src.get(p) else { break };
            if b == b'\n' {
                break;
            }
            let (len, units) = match b {
                0xF0.. => (4, 2),
                0xE0.. => (3, 1),
                0xC0.. => (2, 1),
                _ => (1, 1),
            };
            c += units;
            p += len;
        }
        if c == col {
            out[i] = u32::try_from(p).ok();
        }
        cur = Some((line, c, p));
    }
    out
}

/// What a file's root element says of a namespace, worked out once per file: the prefix to use for
/// it, and the edit that declares it on the root when the root does not (`set_attribute`).
#[derive(Default)]
struct RootNs {
    /// Per namespace asked about: `None` for a root greenlight does not answer for.
    known: Vec<(&'static [u8], Option<(String, Option<Edit>)>)>,
}

/// `LintFixPerformer.addSetAttribute`. Adds its edits; `Some(false)` when there is nothing to do,
/// `None` when lint's edit is one greenlight cannot reproduce.
fn set_attribute(f: &XmlFile, e: u32, uri: Option<&'static [u8]>, name: &str, value: Option<&str>, root_ns: &mut RootNs, edits: &mut Vec<Edit>) -> Option<bool> {
    let src = f.src;
    let attr = match uri {
        Some(uri) => f.attr_uri(e, uri, name.as_bytes()),
        None => f.attrs(e).iter().find(|a| f.attr_name(a) == name.as_bytes()),
    };
    let Some(value) = value else {
        // Delete the attribute, and the space after it.
        let Some(a) = attr else { return Some(false) };
        let (start, end) = lint_attr_span(f, e, f.attr_name(a))?;
        let pad = usize::from(src.get(end) == Some(&b' '));
        edits.push(Edit { start, end: end + pad, text: String::new() });
        return Some(true);
    };
    if let Some(a) = attr {
        // Already set: changed, unless it is set to that value already.
        if *f.value(a) == *value.as_bytes() {
            return Some(false);
        }
        let (start, end) = lint_attr_span(f, e, f.attr_name(a))?;
        let qname = std::str::from_utf8(f.attr_name(a)).ok()?;
        edits.push(Edit { start, end, text: format!("{qname}=\"{value}\"") });
        return Some(true);
    }
    let root = f.root()?;
    let mut prefix = "";
    if let Some(uri) = uri {
        let i = match root_ns.known.iter().position(|(u, _)| *u == uri) {
            Some(i) => i,
            None => {
                root_ns.known.push((uri, root_namespace(f, root, uri)));
                root_ns.known.len() - 1
            }
        };
        let (p, decl) = root_ns.known[i].1.as_ref()?;
        if let Some(decl) = decl {
            edits.push(decl.clone());
        }
        prefix = p;
    }
    let qname = if uri.is_some() { format!("{prefix}:{name}") } else { name.to_string() };
    let at = insertion_offset(f, e, prefix, name)?;
    let (left, right) = padding(src, at);
    edits.push(Edit { start: at, end: at, text: format!("{left}{qname}=\"{value}\"{right}") });
    Some(true)
}

/// The prefix of the namespace `uri` on the root element, and, where the root does not declare it,
/// the edit lint makes to declare it there. `None` for a root greenlight does not answer for, or a
/// declaration it cannot place.
fn root_namespace(f: &XmlFile, root: u32, uri: &[u8]) -> Option<(String, Option<Edit>)> {
    if let Some(p) = lookup_prefix(f, root, uri)? {
        return Some((p, None));
    }
    // The namespace is not declared on the root element: lint declares it there, with the usual
    // prefix for it (numbered if that one is taken).
    let base = suggest_namespace_prefix(uri).unwrap_or("ns");
    let mut index = 1;
    let prefix = loop {
        let prefix = if index == 1 { base.to_string() } else { format!("{base}{index}") };
        let decl = format!("xmlns:{prefix}");
        if f.attr(root, decl.as_bytes()).is_none() {
            break prefix;
        }
        index += 1;
    };
    let at = insertion_offset(f, root, "xmlns", &prefix)?;
    let uri = std::str::from_utf8(uri).ok()?;
    let (left, right) = padding(f.src, at);
    let decl = Edit { start: at, end: at, text: format!("{left}xmlns:{prefix}=\"{uri}\"{right}") };
    Some((prefix, Some(decl)))
}

/// The spaces lint puts around an inserted attribute: one before it unless whitespace is there
/// already, one after it unless the tag ends there.
fn padding(src: &[u8], at: usize) -> (&'static str, &'static str) {
    let left = if at > 0 && is_kotlin_whitespace(src[at - 1]) { "" } else { " " };
    let right = if src.get(at) == Some(&b'>') { "" } else { " " };
    (left, right)
}

/// Kotlin's `Char.isWhitespace` of the byte before an insertion point. That byte ends a quote, a
/// space or a name, never a character outside ASCII that is whitespace, in a well-formed file.
fn is_kotlin_whitespace(b: u8) -> bool {
    matches!(b, b'\t'..=b'\r' | 0x1c..=b' ')
}

/// Java's `Character.isWhitespace`, for the ASCII characters that can separate attributes.
fn is_java_whitespace(b: u8) -> bool {
    matches!(b, b'\t'..=b'\r' | 0x1c..=b' ')
}

/// `Document.lookupPrefix(uri)` (Xerces' `lookupNamespacePrefix` on the root element): the prefix
/// of the first declaration of the namespace on the root, in the DOM's order of its attributes
/// (by name). `Some(None)` when the root does not declare it, `None` for a root greenlight does not
/// answer for (one with a prefix of its own, or a default namespace).
fn lookup_prefix(f: &XmlFile, root: u32, uri: &[u8]) -> Option<Option<String>> {
    if f.name(root).contains(&b':') {
        return None;
    }
    let mut found: Option<&[u8]> = None;
    for a in f.attrs(root) {
        let name = f.attr_name(a);
        if name == b"xmlns" {
            return None;
        }
        if let Some(p) = name.strip_prefix(b"xmlns:") {
            if *f.value(a) == *uri && found.is_none_or(|q| p < q) {
                found = Some(p);
            }
        }
    }
    match found {
        Some(p) => Some(Some(String::from_utf8(p.to_vec()).ok()?)),
        None => Some(None),
    }
}

/// `LintFixPerformer.suggestNamespacePrefix`.
fn suggest_namespace_prefix(uri: &[u8]) -> Option<&'static str> {
    Some(match uri {
        ANDROID_URI => "android",
        TOOLS_URI => "tools",
        b"urn:oasis:names:tc:xliff:document:1.2" => "xliff",
        b"http://schemas.android.com/aapt" => "aapt",
        b"http://schemas.android.com/apk/distribution" => "dist",
        AUTO_URI => "app",
        _ if uri.starts_with(b"http://schemas.android.com/apk/res/") => "app",
        _ => return None,
    })
}

/// `LintFixPerformer.findAttributeInsertionOffset`: before the first attribute (in source order)
/// that sorts after the new one, else after the last attribute (and the space after it), else
/// after the tag name.
fn insertion_offset(f: &XmlFile, e: u32, prefix: &str, name: &str) -> Option<usize> {
    let src = f.src;
    // The start tag's tokens, read once: each attribute's span is the first that names it.
    let tokens: Vec<Option<(usize, usize)>> = TagTokens::of(f, e).collect();
    let mut spans = Vec::with_capacity(f.attrs(e).len());
    for a in f.attrs(e) {
        let (start, end) = first_naming(src, tokens.iter().copied(), f.attr_name(a))?;
        spans.push((start, end, a));
    }
    spans.sort_by_key(|s| s.0);
    for &(start, _, a) in &spans {
        let p = std::str::from_utf8(f.prefix(a)).ok()?;
        let n = std::str::from_utf8(f.local(a)).ok()?;
        if compare_attribute_names(prefix, name, p, n) < 0 {
            return Some(start);
        }
    }
    if let Some(&(_, end, _)) = spans.last() {
        return Some(if src.get(end) == Some(&b' ') { end + 1 } else { end });
    }
    // No attributes: lint counts the tag name's length from the `<`, so it starts looking one
    // character early, on the name's last character.
    let el = f.elem(e);
    let mut at = el.start as usize + f.name(e).len();
    while at < src.len() {
        let c = src[at];
        if is_java_whitespace(c) || c == b'>' || c == b'/' {
            return Some(if c == b' ' { at + 1 } else { at });
        }
        at += 1;
    }
    Some(src.len())
}

/// `LintFixPerformer.Companion.compareAttributeNames`.
fn compare_attribute_names(prefix1: &str, n1: &str, prefix2: &str, n2: &str) -> i32 {
    let delta = rank_attribute_name(prefix1, n1) - rank_attribute_name(prefix2, n2);
    if delta != 0 {
        return delta;
    }
    java_compare(n1, n2)
}

/// Java's `String.compareTo`: by UTF-16 code units.
fn java_compare(a: &str, b: &str) -> i32 {
    let (mut x, mut y) = (a.encode_utf16(), b.encode_utf16());
    loop {
        match (x.next(), y.next()) {
            (Some(p), Some(q)) if p != q => return p as i32 - q as i32,
            (Some(_), Some(_)) => {}
            (Some(_), None) => return 1,
            (None, Some(_)) => return -1,
            (None, None) => return 0,
        }
    }
}

/// `LintFixPerformer.Companion.rankAttributeNames`: namespace declarations first, then ids and
/// names, the layout attributes, the other `android:` ones, then the other namespaces, the
/// attributes without one, and `tools:` last. It goes by the prefix as written.
fn rank_attribute_name(prefix: &str, name: &str) -> i32 {
    match prefix {
        "xmlns" => 0,
        "tools" => 100,
        "" => match name {
            "package" | "layout" | "style" => 20,
            "color" => 95,
            _ => 90,
        },
        "aapt" => 7,
        "android" => {
            if name == "id" || name == "name" {
                10
            } else if name.starts_with("layout_") {
                match name {
                    "layout_width" => 30,
                    "layout_height" => 32,
                    _ => 34,
                }
            } else {
                40
            }
        }
        "dist" => 45,
        "app" => 50,
        _ => 60,
    }
}

/// Where lint's DOM puts an attribute (`PositionXmlParser.getPositionHelper`): it walks the
/// element's start tag token by token, a token running from where it starts to the end of the
/// first quoted value after it, and takes the first token that starts with the attribute's name
/// followed by whitespace or `=`. `None` where lint would not find it (and fall back to the
/// element's own position).
fn lint_attr_span(f: &XmlFile, e: u32, qname: &[u8]) -> Option<(usize, usize)> {
    first_naming(f.src, TagTokens::of(f, e), qname)
}

/// Of the tokens of a start tag (`TagTokens`), the first that starts with `qname` followed by
/// whitespace or `=`; `None` if a token without its closing quote comes first, or none does.
fn first_naming(src: &[u8], tokens: impl Iterator<Item = Option<(usize, usize)>>, qname: &[u8]) -> Option<(usize, usize)> {
    for t in tokens {
        let (attr_start, attr_end) = t?;
        let after = src.get(attr_start + qname.len()).copied();
        if src[attr_start..].starts_with(qname) && after.is_some_and(|b| is_java_whitespace(b) || b == b'=') {
            return Some((attr_start, attr_end));
        }
    }
    None
}

/// The tokens of an element's start tag as `PositionXmlParser.getPositionHelper` walks them: each
/// from where it starts to just past the first quoted value after it, until the tag ends. A token
/// whose quote is not closed is `None`, and the last.
struct TagTokens<'s> {
    src: &'s [u8],
    curr: usize,
    end: usize,
    done: bool,
}

impl<'s> TagTokens<'s> {
    fn of(f: &XmlFile<'s>, e: u32) -> TagTokens<'s> {
        let src = f.src;
        let el = f.elem(e);
        let end = (el.close_end as usize).min(src.len());
        let mut curr = el.start as usize;
        while curr < end {
            let c = src[curr];
            if is_java_whitespace(c) || c == b'/' || c == b'>' {
                break;
            }
            curr += 1;
        }
        TagTokens { src, curr, end, done: false }
    }
}

impl Iterator for TagTokens<'_> {
    type Item = Option<(usize, usize)>;

    fn next(&mut self) -> Option<Option<(usize, usize)>> {
        let (src, end) = (self.src, self.end);
        let mut curr = self.curr;
        if self.done || curr >= end {
            return None;
        }
        while curr < end && is_java_whitespace(src[curr]) {
            curr += 1;
        }
        if curr == end || src[curr] == b'>' || src[curr] == b'/' {
            self.done = true;
            return None;
        }
        let attr_start = curr;
        let mut attr_end = None;
        while curr < end {
            let c = src[curr];
            if c == b'"' || c == b'\'' {
                attr_end = src[curr + 1..].iter().position(|&b| b == c).map(|p| curr + 1 + p);
                break;
            }
            curr += 1;
        }
        let Some(attr_end) = attr_end else {
            self.done = true;
            return Some(None);
        };
        let attr_end = attr_end + 1;
        self.curr = attr_end + 1;
        Some(Some((attr_start, attr_end)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SET: Fix = Fix::SetAttribute { uri: Some(ANDROID_URI), name: "baselineAligned", value: Some("false") };

    fn fix(src: &str, line: u32, col: u32) -> Option<String> {
        fix_file("t.xml", src.as_bytes().to_vec(), &[(line, col, "", &SET)]).map(|r| String::from_utf8(r.output).unwrap())
    }

    #[test]
    fn inserts_in_lint_order() {
        let ns = "xmlns:android=\"http://schemas.android.com/apk/res/android\"";
        let src = format!("<LinearLayout {ns} android:layout_width=\"1dp\" android:orientation=\"horizontal\"/>");
        assert_eq!(fix(&src, 1, 2).unwrap(), format!("<LinearLayout {ns} android:layout_width=\"1dp\" android:baselineAligned=\"false\" android:orientation=\"horizontal\"/>"));
        let src = format!("<LinearLayout {ns} android:layout_width=\"1dp\">\n</LinearLayout>");
        assert_eq!(fix(&src, 1, 2).unwrap(), format!("<LinearLayout {ns} android:layout_width=\"1dp\" android:baselineAligned=\"false\">\n</LinearLayout>"));
    }

    #[test]
    fn declares_the_namespace_on_the_root() {
        let src = "<merge>\n<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\">\n</LinearLayout></merge>";
        assert_eq!(
            fix(src, 2, 2).unwrap(),
            "<merge xmlns:android=\"http://schemas.android.com/apk/res/android\">\n<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\" android:baselineAligned=\"false\">\n</LinearLayout></merge>"
        );
    }

    #[test]
    fn leaves_alone_what_it_cannot_tell() {
        // Not UTF-8: lint would write it back as UTF-8.
        let latin = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\"><!-- caf\xe9 --></LinearLayout>";
        assert!(fix_file("t.xml", latin.to_vec(), &[(2, 2, "", &SET)]).is_none());
        // A root with a default namespace.
        assert!(fix("<LinearLayout xmlns=\"urn:x\" xmlns:android=\"http://schemas.android.com/apk/res/android\"></LinearLayout>", 1, 2).is_none());
        // Set already.
        assert!(fix("<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\" android:baselineAligned=\"false\"></LinearLayout>", 1, 2).is_none());
    }

    #[test]
    fn declares_the_namespace_once_for_every_finding() {
        let decl = "xmlns:android=\"http://schemas.android.com/apk/res/android\"";
        let row = format!("<LinearLayout {decl}>\n</LinearLayout>");
        let src = format!("<merge>\n{row}\n{row}\n{row}</merge>");
        let at: Vec<(u32, u32, &str, &Fix)> = [2, 4, 6].iter().map(|&line| (line, 2, "", &SET)).collect();
        let fixed = fix_file("t.xml", src.clone().into_bytes(), &at).unwrap();
        let fixed_row = format!("<LinearLayout {decl} android:baselineAligned=\"false\">\n</LinearLayout>");
        assert_eq!(String::from_utf8(fixed.output).unwrap(), format!("<merge {decl}>\n{fixed_row}\n{fixed_row}\n{fixed_row}</merge>"));
        assert_eq!(fixed.edits, 4);
    }

    #[test]
    fn edits_are_made_as_lint_makes_them() {
        // Insertions and replacements at one offset, duplicates among and between them, a deletion
        // at the end, and a byte order mark skipped.
        let buf = b"\xEF\xBB\xBF0123456789".to_vec();
        let e = |start: usize, end: usize, text: &str| Edit { start: start + 3, end: end + 3, text: text.into() };
        let edits = vec![e(4, 4, "a"), e(2, 3, "R"), e(4, 4, "b"), e(4, 6, "X"), e(4, 4, "a"), e(9, 10, ""), e(4, 4, "b"), e(2, 3, "R"), e(4, 4, "c")];
        let unique = sorted_unique(edits.clone());
        // As lint's performer does it: sorted, each kept once, then made from the end of the file
        // to its start.
        let mut want_unique: Vec<Edit> = Vec::new();
        let mut sorted = edits;
        sorted.sort_by(edit_order);
        for e in sorted {
            if !want_unique.contains(&e) {
                want_unique.push(e);
            }
        }
        assert_eq!(unique, want_unique);
        let mut want = buf[3..].to_vec();
        for e in &unique {
            want.splice(e.start - 3..e.end - 3, e.text.bytes());
        }
        assert_eq!(String::from_utf8(apply_edits(&buf, 3, &unique)).unwrap(), String::from_utf8(want).unwrap());
    }

    #[test]
    fn elements_are_found_by_their_start_or_name() {
        let src = b"<a>\n <b x=\"1\"/><c><d/></c>\n</a>";
        let mut doc = XmlDoc::default();
        doc.parse(src);
        for off in 0..src.len() as u32 + 2 {
            let want = doc.elems.iter().position(|el| el.start == off || el.name_start == off).map(|i| i as u32);
            assert_eq!(elem_at(&doc, off), want, "{off}");
        }
    }

    #[test]
    fn attribute_names_sort_as_lint_sorts_them() {
        assert!(compare_attribute_names("android", "baselineAligned", "android", "orientation") < 0);
        assert!(compare_attribute_names("android", "baselineAligned", "android", "layout_height") > 0);
        assert!(compare_attribute_names("android", "baselineAligned", "tools", "ignore") < 0);
        assert!(compare_attribute_names("android", "baselineAligned", "app", "x") < 0);
        assert!(compare_attribute_names("a", "baselineAligned", "app", "x") > 0);
        assert!(compare_attribute_names("xmlns", "android", "xmlns", "tools") < 0);
    }

    #[test]
    fn innerclass_gradle_and_appcompat_fixes() {
        let xml = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><activity android:name=\"com.example.Outer.Inner\"/></manifest>";
        let col = (xml.find("android:name").unwrap() + 1) as u32;
        let fixed_xml = fix_file(
            "AndroidManifest.xml",
            xml.as_bytes().to_vec(),
            &[(1, col, "Use '$' instead of '.' for inner classes; replace \"com.example.Outer.Inner\" with \"com.example.Outer$Inner\"", fix_for("InnerclassSeparator").unwrap())],
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(fixed_xml.output).unwrap(),
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><activity android:name=\"com.example.Outer$Inner\"/></manifest>"
        );

        let kts = "plugins {\n    id(\"android-library\")\n}\nandroid {\n    defaultConfig {\n        packageName = \"com.example\"\n    }\n}\ndependencies {\n    provided(\"a:b:1\")\n    compile(\"c:d:1\")\n}\n";
        let fixed_kts = fix_file(
            "build.gradle.kts",
            kts.as_bytes().to_vec(),
            &[
                (2, 8, "'android-library' is deprecated; use 'com.android.library' instead", fix_for("GradleDeprecated").unwrap()),
                (6, 9, "Deprecated: Replace 'packageName' with 'applicationId'", fix_for("GradleDeprecated").unwrap()),
                (10, 5, "`provided` is deprecated; replace with `compileOnly`", fix_for("GradleDeprecatedConfiguration").unwrap()),
                (11, 5, "`compile` is deprecated; replace with either `api` to maintain current behavior, or `implementation` to improve build performance by not sharing this dependency transitively.", fix_for("GradleDeprecatedConfiguration").unwrap()),
            ],
        )
        .unwrap();
        let out_kts = String::from_utf8(fixed_kts.output).unwrap();
        assert!(out_kts.contains("id(\"com.android.library\")"), "{out_kts}");
        assert!(out_kts.contains("applicationId = \"com.example\""), "{out_kts}");
        assert!(out_kts.contains("compileOnly(\"a:b:1\")"), "{out_kts}");
        // Multi-choice `compile` is intentionally untouched.
        assert!(out_kts.contains("compile(\"c:d:1\")"), "{out_kts}");

        let kt = "class MyBtn : Button(ctx)\n";
        let fixed_kt = fix_file(
            "MyBtn.kt",
            kt.as_bytes().to_vec(),
            &[(1, 15, "This custom view should extend `androidx.appcompat.widget.AppCompatButton` instead", fix_for("AppCompatCustomView").unwrap())],
        )
        .unwrap();
        assert_eq!(String::from_utf8(fixed_kt.output).unwrap(), "class MyBtn : androidx.appcompat.widget.AppCompatButton(ctx)\n");
    }
}

#[cfg(test)]
mod offsets_tests {
    use super::*;

    #[test]
    fn offsets_agree_with_line_col() {
        // A byte order mark, characters of two, three and four bytes (two UTF-16 units), a CRLF.
        let text = "\u{feff}<a x=\"\u{e9}\u{20ac}\u{1f600}\"><b/>\r\n <c>\u{1f600}<d/></c></a>\n";
        let mut buf = text.as_bytes().to_vec();
        let mut doc = XmlDoc::default();
        doc.parse_file(&mut buf);
        let f = XmlFile { path: "a.xml", src: &buf, doc: &doc, kind: crate::rules::XmlKind::Other };
        let want: Vec<u32> = f.elems().flat_map(|e| [f.elem(e).start, f.elem(e).name_start]).collect();
        let mut at: Vec<(u32, u32)> = want.iter().map(|&o| f.line_col(o)).collect();
        at.reverse();
        let mut got: Vec<Option<u32>> = offsets_at(&f, &at);
        got.reverse();
        assert_eq!(got, want.iter().map(|&o| Some(o)).collect::<Vec<_>>());
        // Past the end of a line, a line that is not there, the middle of a surrogate pair.
        let (l, c) = f.line_col(f.elem(3).start);
        assert_eq!(offsets_at(&f, &[(1, 200), (9, 1), (0, 1), (l, c - 1)]), vec![None, None, None, None]);
    }
}
