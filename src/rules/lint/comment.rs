//! lint's `CommentDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/CommentDetector.java`.
//! Issues:
//! - EasterEgg: Code contains easter egg (kotlin-syntactic, off by default)
//! - StopShip: Code contains STOPSHIP marker (kotlin-syntactic, off by default)
//!
//! The detector scans the text of every comment, character by character (`checkComment`): a
//! `STOPSHIP` is a StopShip finding, and a `\u002a\u002f` (the unicode escape of `*/`, matched
//! ignoring case) is an EasterEgg finding, except in Kotlin, whose compiler does not read unicode
//! escapes in comments. A backslash followed by anything but `u`/`U` makes the scan skip the
//! character after that one (quirk: `\xSTOPSHIP` hides the `S`, `\xySTOPSHIP` does not). It also
//! reports every call of Kotlin's `TODO()` as StopShip.
//!
//! Where it looks, and what greenlight does:
//! - Kotlin comments (`UFile.allCommentsInFile`: line and block comments; KDoc comments are not
//!   among them). Java is not parsed by greenlight.
//! - Comments in resource XML files of every folder type but `raw` (lint does not parse those),
//!   and in the manifest. lint reports at the comment's `<!--`, whatever the offset in it.
//! - `kotlin.TODO` calls, resolved by lint (`kotlin.StandardKt`); greenlight goes by the name, see
//!   `todo_call`.
//! - Gradle build scripts and `.properties` files: see `known gaps` below.
//!
//! A STOPSHIP comment is a provisional incident: `filterIncident` drops it when the main project
//! has a build variant that is debuggable, and keeps it when there is no Gradle model. So lint's
//! command line on a plain project reports it, and `./gradlew lint` (the debug variant, which is
//! what greenlight's lint oracles are) does not. greenlight has no variant: it follows the debug variant,
//! keeping STOPSHIP comments only in files that are not in a Gradle module (a directory with a
//! `build.gradle(.kts)`), which needs the project's modules, so they are facts reported in
//! `finish`. `TODO()` calls and EasterEgg findings are reported directly by lint, unfiltered.
//!
//! Known gaps: in a Gradle module of a release variant (`lintRelease`, `lintVitalRelease`) lint
//! reports the STOPSHIP comments greenlight drops. Groovy build scripts and `.properties` files are not
//! read by greenlight (lint scans their comments as plain text, and reports an escape there as
//! StopShip with the EasterEgg message); `.gradle.kts` comments are reported by lint only in a
//! Gradle project, where the filter above drops them for a debug variant, so greenlight does not scan
//! them. A `TODO` function declared in the same package by another file, or imported with a `*`,
//! can shadow `kotlin.TODO`; greenlight does not see it.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static EASTER_EGG: RuleMeta = RuleMeta {
    id: "EasterEgg",
    origin: Origin::Lint,
    set: "Security",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static STOP_SHIP: RuleMeta = RuleMeta {
    id: "StopShip",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&EASTER_EGG, &STOP_SHIP];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A STOPSHIP comment, kept or dropped in `finish` by the module its file is in.
const STOPSHIP_COMMENT: u16 = 1;

const STOPSHIP_MESSAGE: &str = "`STOPSHIP` comment found; points to code which must be fixed prior to release";
const ESCAPE_MESSAGE: &str = "Code might be hidden here; found unicode escape sequence which is interpreted as comment end, compiled code follows";
const TODO_MESSAGE: &str = "`TODO` call found; points to code which must be fixed prior to release";

#[derive(Default)]
pub struct Check;

/// XML files lint parses for this detector: every resource folder type but `raw`, and the
/// manifest.
const XML_KINDS: &[XmlKind] = &[
    XmlKind::Manifest,
    XmlKind::Layout,
    XmlKind::Values,
    XmlKind::Drawable,
    XmlKind::Mipmap,
    XmlKind::Menu,
    XmlKind::Xml,
    XmlKind::Navigation,
    XmlKind::Color,
    XmlKind::Anim,
    XmlKind::Animator,
    XmlKind::Transition,
    XmlKind::Font,
    XmlKind::Interpolator,
];

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_kt_file(&self) -> bool {
        true
    }

    fn kt_file(&self, f: &KtFile, out: &mut Sink) {
        for c in &f.lexed.comments {
            if c.kind == CommentKind::KDoc {
                continue;
            }
            let text = &f.src[c.start as usize..c.end as usize];
            if !contains(text, b"STOPSHIP") {
                continue;
            }
            scan(text, |at, hit| {
                if hit == Hit::StopShip {
                    let off = c.start + at;
                    out.fact(STOPSHIP_COMMENT, comment_owner(f, c), off, b"", b"", b"", 0);
                }
                // An escape in Kotlin: "The Kotlin compiler does not interpret unicode escapes
                // in the same way as javac", so lint skips it.
            });
        }
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"TODO")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        if let Some(at) = todo_call(f, n) {
            out.report(&STOP_SHIP, n, f.span(at).0, TODO_MESSAGE);
        }
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        XML_KINDS
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        for &(start, end) in &f.doc.comments {
            let text = &f.src[start as usize..end as usize];
            if !contains(text, b"STOPSHIP") && !text.contains(&b'\\') {
                continue;
            }
            // `xmlContext.getLocation(node, i, i + length)` of a comment node is the comment
            // itself: its `<!--`, whatever the offset.
            let at = start - 4;
            let mut elem = None;
            scan(text, |_, hit| {
                let e = *elem.get_or_insert_with(|| enclosing_elem(f, at));
                match hit {
                    Hit::StopShip => out.fact(STOPSHIP_COMMENT, e, at, b"", b"", b"", 0),
                    Hit::Escape => out.report(&EASTER_EGG, e, at, ESCAPE_MESSAGE),
                }
            });
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        // `filterIncident`: no build variant (not a Gradle project) keeps the incident; a debug
        // variant drops it. See the header.
        for fact in p.own(STOPSHIP_COMMENT) {
            if p.module(fact.file) == u32::MAX {
                out.report(&STOP_SHIP, fact, STOPSHIP_MESSAGE);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    StopShip,
    Escape,
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// `checkComment`, over the comment's text as Java chars (UTF-16 units). Calls `hit` with the
/// byte offset (in `text`) where each finding starts.
fn scan(text: &[u8], mut hit: impl FnMut(u32, Hit)) {
    // The text as (byte offset, UTF-16 unit); only ASCII units decide anything, so a
    // supplementary character is two non-ASCII units at one offset.
    let mut units: Vec<(u32, u16)> = Vec::with_capacity(text.len());
    let s = String::from_utf8_lossy(text);
    let mut off = 0u32;
    // `from_utf8_lossy` keeps valid text byte for byte; for invalid bytes the offsets are
    // only approximate, and those bytes are never ASCII.
    for ch in s.chars() {
        let mut buf = [0u16; 2];
        for &u in ch.encode_utf16(&mut buf).iter() {
            units.push((off, u));
        }
        off += ch.len_utf8() as u32;
    }
    const ESCAPE: &[u8] = b"\\u002a\\u002f";
    const STOPSHIP: &[u8] = b"STOPSHIP";
    let region = |at: usize, pat: &[u8], ignore_case: bool| -> bool {
        at + pat.len() <= units.len()
            && pat.iter().enumerate().all(|(k, &p)| {
                let u = units[at + k].1;
                u < 0x80 && if ignore_case { (u as u8).eq_ignore_ascii_case(&p) } else { u as u8 == p }
            })
    };
    let end = units.len();
    let mut prev: u16 = 0;
    let mut i = 0usize;
    // for (int i = start; i < end - 2; i++, prev = c)
    while (i as isize) < end as isize - 2 {
        let c = units[i].1;
        if prev == b'\\' as u16 {
            if c == b'u' as u16 || c == b'U' as u16 {
                if region(i - 1, ESCAPE, true) {
                    hit(units[i - 1].0, Hit::Escape);
                }
            } else {
                i += 1;
            }
        } else if prev == b'S' as u16 && c == b'T' as u16 && region(i - 1, STOPSHIP, false) {
            hit(units[i - 1].0, Hit::StopShip);
        }
        i += 1;
        prev = c;
    }
}

/// The innermost element whose content holds the byte offset `off` (`u32::MAX` before or after
/// the root element).
fn enclosing_elem(f: &XmlFile, off: u32) -> u32 {
    let mut found = u32::MAX;
    for e in f.elems() {
        let el = f.elem(e);
        if el.start > off {
            break;
        }
        if el.open_end <= off && off < el.content_end {
            found = e;
        }
    }
    found
}

/// Whether the call `TODO(…)` at `call` is Kotlin's `kotlin.TODO`; if so, the node lint's
/// location covers (`getLocation(call)`, which for a package-qualified call is the whole
/// `kotlin.TODO(…)`).
///
/// lint resolves the call. Without a resolver: a call qualified by `kotlin.` is it; a call on any
/// other receiver is not (an extension or member); an unqualified call is it unless the file
/// imports another `TODO` by name, or declares a function `TODO` that can take that many
/// arguments (one that cannot is skipped by overload resolution, which then finds `kotlin.TODO`
/// through the default imports).
fn todo_call(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    if let Some(p) = tree.parent_of(call) {
        if matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(call) {
            let receiver = tree.first_child(p)?;
            return (tree.k(p) == K::DotQualified && tree.k(receiver) == K::NameRef && f.text(receiver) == b"kotlin").then_some(p);
        }
    }
    if let Some(path) = imported(f, b"TODO") {
        if path != b"kotlin.TODO" {
            return None;
        }
        return Some(call);
    }
    let args = value_args(f, call).count() + tree.children(call).filter(|&c| tree.k(c) == K::LambdaArgument).count();
    if args > 1 {
        // `kotlin.TODO()` and `kotlin.TODO(reason)` take no more.
        return None;
    }
    for n in 0..tree.kind.len() as u32 {
        if tree.k(n) == K::Fun && f.name(n) == Some(b"TODO") && accepts(f, n, args) {
            return None;
        }
    }
    Some(call)
}

/// Whether a function can be called with `args` arguments: at least its parameters without a
/// default value, at most all of them (any number with a `vararg`).
fn accepts(f: &KtFile, fun: u32, args: usize) -> bool {
    let (mut required, mut total, mut vararg) = (0, 0, false);
    for p in value_params(f, fun) {
        total += 1;
        if f.has_modifier(p, Soft::Vararg) {
            vararg = true;
        } else if !f.tree.children(p).any(|c| is_expression(f.tree.k(c))) {
            required += 1;
        }
    }
    args >= required && (vararg || args <= total)
}

// --- which declaration a comment belongs to (a copy of forbidden_comment.rs's: lint's
// suppression of a comment looks at the declaration the Kotlin parser binds it to) -------------------------------------------------

/// Which comments the Kotlin parser makes part of the declaration that follows them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Binds {
    Nothing,
    /// The nearest doc comment, and what lies between it and the declaration.
    Doc,
    /// That, or else the plain comments directly above.
    Plain,
}

/// The binder the parser gives a node (`closeDeclarationWithCommentBinders`): declarations at top
/// level, in a class body and in a block, enum entries and property accessors take plain comments;
/// local variables and parameters take doc comments only; a lambda's or a `for`'s parameters and
/// an object literal take nothing.
fn binder(f: &KtFile, n: u32) -> Binds {
    let tree = f.tree;
    let parent = tree.parent_of(n).map(|p| tree.k(p));
    match tree.k(n) {
        K::Fun | K::Class | K::TypeAlias | K::SecondaryConstructor | K::ClassInitializer | K::EnumEntry | K::PropertyAccessor => Binds::Plain,
        K::ObjectDeclaration if parent != Some(K::ObjectLiteral) => Binds::Plain,
        K::Property if is_local(f, n) => Binds::Doc,
        K::Property => Binds::Plain,
        K::DestructuringDeclaration if !matches!(parent, Some(K::ValueParameter) | Some(K::For)) => Binds::Doc,
        K::ValueParameter if parent == Some(K::ValueParameterList) => {
            let owner = tree.parent_of(n).and_then(|l| tree.parent_of(l)).map(|o| tree.k(o));
            if matches!(owner, Some(K::FunctionLiteral) | Some(K::PropertyAccessor)) {
                Binds::Nothing
            } else {
                Binds::Doc
            }
        }
        _ => Binds::Nothing,
    }
}

/// The innermost node that has token `t` among its tokens.
fn innermost_at(f: &KtFile, t: u32) -> u32 {
    let tree = f.tree;
    let mut n = (tree.tok_start.partition_point(|&s| s <= t) as u32).saturating_sub(1);
    while tree.tok_end[n as usize] <= t {
        match tree.parent_of(n) {
            Some(p) => n = p,
            None => return n,
        }
    }
    n
}

/// The declaration that the `,` or `;` at token `t` is the last token of in the compiler's tree.
///
/// The Kotlin parser makes the separator part of what it ends: an enum entry takes its `,` or `;`,
/// and a function without a block body, a type alias and a property that is not a local variable
/// take a `;` (even one on the next line). greenlight's nodes stop before it.
fn terminated_at(f: &KtFile, t: u32) -> Option<u32> {
    let tree = f.tree;
    let semicolon = match f.tok(t).kind {
        T::Semi => true,
        T::Comma => false,
        _ => return None,
    };
    if t == 0 {
        return None;
    }
    let mut n = innermost_at(f, t - 1);
    while tree.tok_end[n as usize] == t {
        let takes = match tree.k(n) {
            K::EnumEntry => true,
            K::TypeAlias => semicolon,
            K::Property => semicolon && !is_local(f, n),
            K::Fun => semicolon && tree.child(n, K::Block).is_none(),
            K::PropertyAccessor => semicolon && tree.child(n, K::Block).is_none() && tree.child(n, K::ValueParameterList).is_some(),
            _ => false,
        };
        if takes {
            return Some(n);
        }
        n = tree.parent_of(n)?;
    }
    None
}

/// The innermost declaration that ends with token `t` and takes the comments trailing it.
fn trailing_binder_at(f: &KtFile, t: u32) -> Option<u32> {
    let tree = f.tree;
    if let Some(decl) = terminated_at(f, t) {
        return Some(decl);
    }
    let mut n = innermost_at(f, t);
    while tree.tok_end[n as usize] == t + 1 {
        if binder(f, n) != Binds::Nothing {
            return Some(n);
        }
        n = tree.parent_of(n)?;
    }
    None
}

/// Where the comments end that `TrailingCommentsBinder` gives the declaration ending at offset
/// `from`: the plain comments after it on its line (a doc comment or a line break stops it).
fn trailing_end(f: &KtFile, from: u32, limit: u32) -> u32 {
    let comments = &f.lexed.comments;
    let mut end = from;
    for c in &comments[comments.partition_point(|c| c.start < from)..] {
        if c.start >= limit || c.kind == CommentKind::KDoc || f.src[end as usize..c.start as usize].contains(&b'\n') {
            break;
        }
        end = c.end;
    }
    end
}

/// Where a node starts in the Kotlin compiler's tree: at the comments its parser binds to it.
///
/// This is `PrecedingCommentsBinder` / `PrecedingDocCommentsBinder` as the PSI builder applies
/// them. The comments on offer are those between the node and whatever comes before it, less the
/// ones trailing a declaration that ends there. The nearest doc comment among them is bound, with
/// everything after it. Failing that, and for a declaration that takes plain comments, a comment
/// is bound if a line break comes before it or if it sits right against the code before it, and
/// then so is everything after it; a blank line ends the search. Nothing at all is on offer when
/// an enclosing element starts at the same token (a function that is a call's argument, say):
/// that element's edge is placed first and takes no comments. A lambda's body is the exception: it
/// takes every comment before its first statement, and the statement may then bind them.
fn bound_start(f: &KtFile, n: u32) -> u32 {
    let tree = f.tree;
    let first = f.span(n).0;
    let binds = binder(f, n);
    if binds == Binds::Nothing {
        return first;
    }
    let t = tree.tok_start[n as usize];
    let prev_end = if t == 0 { 0 } else { f.tok(t - 1).end };
    let comments = &f.lexed.comments;
    let hi = comments.partition_point(|c| c.start < first);
    if hi == 0 || comments[hi - 1].start < prev_end {
        return first;
    }
    let mut from = prev_end;
    match tree.parent_of(n) {
        Some(p) if tree.tok_start[p as usize] == t && tree.k(p) != K::File => {
            if tree.k(p) != K::Block || tree.parent_of(p).map(|g| tree.k(g)) != Some(K::FunctionLiteral) {
                return first;
            }
            // The lambda's body begins at the first comment; that comment is then the first thing
            // on offer, as if it sat right against the code before it.
            from = comments[comments[..hi].partition_point(|c| c.start < prev_end)].start;
        }
        _ => {
            if t > 0 && trailing_binder_at(f, t - 1).is_some() {
                from = trailing_end(f, prev_end, first);
            }
        }
    }
    let lo = comments[..hi].partition_point(|c| c.start < from);
    let between = &comments[lo..hi];
    if let Some(doc) = between.iter().rev().find(|c| c.kind == CommentKind::KDoc) {
        return doc.start;
    }
    if binds != Binds::Plain {
        return first;
    }
    let mut start = first;
    let mut next = first;
    for (i, c) in between.iter().enumerate().rev() {
        if f.src[c.end as usize..next as usize].iter().filter(|&&b| b == b'\n').count() > 1 {
            break;
        }
        let before = &f.src[if i == 0 { from } else { between[i - 1].end } as usize..c.start as usize];
        if (i == 0 && before.is_empty()) || before.contains(&b'\n') {
            start = c.start;
        }
        next = c.start;
    }
    start
}

/// The node a comment is inside in the compiler's tree, for `@Suppress`: a declaration it trails
/// on its line, a declaration it is bound to from above, or else the innermost node around it.
fn comment_owner(f: &KtFile, c: &crate::kotlin::Comment) -> u32 {
    let tree = f.tree;
    let toks = f.toks();
    let next = toks.partition_point(|t| t.start < c.end) as u32;
    if next == 0 && toks.is_empty() {
        return 0;
    }
    if next > 0 {
        // Trailing the declaration that ends right before it?
        let prev_end = toks[next as usize - 1].end;
        if c.kind != CommentKind::KDoc {
            if let Some(decl) = trailing_binder_at(f, next - 1) {
                if trailing_end(f, prev_end, c.end) >= c.end {
                    return decl;
                }
            }
        }
    }
    // Bound to a declaration that starts right after it? The nodes that start at the next token
    // are one inside the other; only the outermost can have comments bound to it.
    let mut n = tree.tok_start.partition_point(|&s| s < next) as u32;
    while n < tree.len() && tree.tok_start[n as usize] == next {
        if tree.tok_end[n as usize] > next && bound_start(f, n) <= c.start {
            return n;
        }
        n += 1;
    }
    // Otherwise the innermost node that holds the tokens on both sides of it.
    if next == 0 {
        return 0;
    }
    // (Before the `,` or `;` that ends a declaration it is inside that declaration.)
    if let Some(decl) = terminated_at(f, next) {
        return decl;
    }
    let mut n = innermost_at(f, next - 1);
    while tree.tok_end[n as usize] <= next {
        match tree.parent_of(n) {
            Some(p) => n = p,
            None => break,
        }
    }
    n
}
