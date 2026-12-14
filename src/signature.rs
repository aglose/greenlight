//! detekt's entity signature: what a baseline entry names a finding by.
//!
//! detekt writes a finding into its baseline as `<rule id>:<file name>:<signature>`, where the
//! signature is its entity's (`dev.detekt.api.internal.Signatures.kt`, `buildFullSignature`):
//!
//! - the element the finding is about (`Entity.from(element)`; for `Entity.atName(declaration)` the
//!   declaration) gives a signature of its own, `searchSignature`:
//!   - a function: its text from the first token to the end of its return type, or to the end of
//!     its parameter list when there is none, without the parameter list itself;
//!   - a class or object: its name, its type parameters as written, and ` : ` followed by the
//!     simple names of its supertypes, run together;
//!   - a file: `<package>.<file name>`; a secondary constructor: `constructor`; a primary
//!     constructor and a function literal: nothing;
//!   - anything else: its text;
//!   with line breaks turned into spaces and runs of white space into one space;
//! - the names of the classes and objects around it, outermost first, joined by `.`, and `$`
//!   between them and the element's own signature when that is not empty.
//!
//! A finding of greenlight's carries the node it is about (`Finding::node`, what a rule passes to
//! the sink), which is the element detekt's rule gives `Entity`. The signature is worked out from
//! it afterwards, for the findings a baseline could name, by parsing their files again.

use crate::engine::{normalize_line_ends, FileKind, Finding, Run};
use crate::kotlin::{KtFile, KtWorkspace, K, T};
use crate::rules::psi::{psi_start, return_type, trailing_binder_at, trailing_end};
use std::collections::HashMap;
use std::path::Path;

/// The signature of the element `n` of a file, as detekt's `Entity` builds it.
pub fn entity_signature(f: &KtFile, n: u32) -> String {
    entity_signature_at(f, n, crate::rules::NO_SIG)
}

/// `entity_signature`, where the entity is a leaf of the node `n` when `leaf` says which bytes.
pub fn entity_signature_at(f: &KtFile, n: u32, leaf: (u32, u32)) -> String {
    let own = if leaf.0 != u32::MAX && leaf.0 <= leaf.1 && (leaf.1 as usize) <= f.src.len() {
        normalise(&lossy(&f.src[leaf.0 as usize..leaf.1 as usize]))
    } else {
        normalise(&search_signature(f, n))
    };
    let mut names: Vec<String> = Vec::new();
    // A leaf is inside the node: the node itself is one of its parents.
    let mut p = if leaf.0 != u32::MAX { Some(n) } else { f.tree.parent_of(n) };
    while let Some(x) = p {
        if is_class_or_object(f.tree.k(x)) {
            names.push(class_name(f, x));
        }
        p = f.tree.parent_of(x);
    }
    names.reverse();
    let parents = names.join(".");
    if parents.is_empty() {
        own
    } else if own.is_empty() {
        parents
    } else {
        format!("{parents}${own}")
    }
}

fn is_class_or_object(k: K) -> bool {
    matches!(k, K::Class | K::ObjectDeclaration | K::EnumEntry)
}

/// `nameAsSafeName`: the name, or the compiler's placeholder for a declaration without one
/// (an anonymous object, or a malformed top-level `companion object`).
fn class_name(f: &KtFile, n: u32) -> String {
    match f.name(n) {
        Some(name) => String::from_utf8_lossy(name).into_owned(),
        None if f.tree.k(n) == K::ObjectDeclaration
            && f.has_modifier(n, crate::kotlin::Soft::Companion)
            && f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::ClassBody) =>
        {
            "Companion".to_string()
        }
        None => "<no name provided>".to_string(),
    }
}

/// `.replace('\n', ' ').replace(Regex("\\s{2,}"), " ")`: Java's `\s` is space, tab, line feed,
/// vertical tab, form feed and carriage return.
fn normalise(s: &str) -> String {
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
    let s = s.replace('\n', " ");
    let mut out = String::with_capacity(s.len());
    let mut run = String::new();
    for c in s.chars() {
        if is_space(c) {
            run.push(c);
            continue;
        }
        flush(&mut run, &mut out);
        out.push(c);
    }
    flush(&mut run, &mut out);
    out
}

fn flush(run: &mut String, out: &mut String) {
    match run.chars().count() {
        0 => {}
        1 => out.push_str(run),
        _ => out.push(' '),
    }
    run.clear();
}

/// A node's text in the compiler's tree: from the comments it binds to the comments that trail it.
fn psi_text<'a>(f: &KtFile<'a>, n: u32) -> &'a [u8] {
    let start = psi_start(f, n);
    let end = psi_end(f, n);
    &f.src[start as usize..end.max(start) as usize]
}

/// A lambda's body (`PRECEDING_ALL_BINDER`, `TRAILING_ALL_BINDER`): it holds every comment
/// between the `{` or `->` and the `}`, and none of the white space at its edges.
fn lambda_body_range(f: &KtFile, n: u32) -> Option<(u32, u32)> {
    let tree = f.tree;
    if tree.k(n) != K::Block || tree.parent_of(n).map(|p| tree.k(p)) != Some(K::FunctionLiteral) {
        return None;
    }
    let (t0, t1) = (tree.tok_start[n as usize], tree.tok_end[n as usize]);
    if t0 == t1 || t0 == 0 {
        return None;
    }
    let (mut start, mut end) = f.span(n);
    let (before, after) = (f.tok(t0 - 1).end, f.toks().get(t1 as usize).map_or(f.src.len() as u32, |t| t.start));
    let comments = &f.lexed.comments;
    if let Some(c) = comments.iter().find(|c| c.start >= before && c.end <= start) {
        start = c.start;
    }
    if let Some(c) = comments.iter().rev().find(|c| c.start >= end && c.end <= after) {
        end = c.end;
    }
    Some((start, end))
}

fn psi_end(f: &KtFile, n: u32) -> u32 {
    let tree = f.tree;
    let e = f.span(n).1;
    let t = tree.tok_end[n as usize];
    if t == tree.tok_start[n as usize] {
        return e;
    }
    match trailing_binder_at(f, t - 1) {
        Some(d) if d >= n && d < tree.end[n as usize] => {
            let limit = f.toks().get(t as usize).map_or(f.src.len() as u32, |t| t.start);
            trailing_end(f, e, limit)
        }
        _ => e,
    }
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn search_signature(f: &KtFile, n: u32) -> String {
    match f.tree.k(n) {
        K::Fun => function_signature(f, n),
        K::Class | K::ObjectDeclaration | K::EnumEntry => class_signature(f, n),
        K::File => file_signature(f, n),
        K::SecondaryConstructor => "constructor".to_string(),
        K::PrimaryConstructor | K::FunctionLiteral => String::new(),
        _ => lossy(psi_text(f, n)),
    }
}

fn file_signature(f: &KtFile, n: u32) -> String {
    let mut pkg = String::new();
    if let Some(d) = f.tree.child(n, K::PackageDirective) {
        let mut after_pkg = false;
        for t in f.tok_range(d) {
            let tok = f.tok(t);
            if !after_pkg {
                after_pkg = tok.kind == T::Package;
                continue;
            }
            if tok.kind == T::Ident {
                if !pkg.is_empty() {
                    pkg.push('.');
                }
                let text = tok.text(f.src);
                let text = if text.len() >= 2 && text[0] == b'`' { &text[1..text.len() - 1] } else { text };
                pkg.push_str(&lossy(text));
            }
        }
    }
    let name = f.path.rsplit('/').next().unwrap_or(f.path);
    format!("{pkg}.{name}")
}

fn function_signature_with_params(f: &KtFile, n: u32, keep_params: bool) -> String {
    let (start, fun_end) = f.span(n);
    let params = f.tree.child(n, K::ValueParameterList);
    let end = match return_type(f, n) {
        Some(t) => f.span(t).1,
        None => params.map_or(0, |p| f.span(p).1),
    };
    if end <= start || end > fun_end {
        return lossy(f.text(n));
    }
    if keep_params {
        return lossy(&f.src[start as usize..end as usize]);
    }
    match params {
        None => lossy(&f.src[start as usize..end as usize]),
        Some(p) => {
            let (ps, pe) = f.span(p);
            if ps < start || pe > end {
                return lossy(&f.src[start as usize..end as usize]);
            }
            let mut s = lossy(&f.src[start as usize..ps as usize]);
            s.push_str(&lossy(&f.src[pe as usize..end as usize]));
            s
        }
    }
}

fn function_signature(f: &KtFile, n: u32) -> String {
    function_signature_with_params(f, n, false)
}

/// The pre-#8886 / detekt 1.x entity signature of `n` when it differs from `entity_signature`:
/// a `K::Fun` whose parameter list was kept in the signature, and a constructor, which 1.x signs
/// by its text (2.x: `constructor`, and nothing for a primary one).
pub fn legacy_entity_signature(f: &KtFile, n: u32, leaf: (u32, u32)) -> Option<String> {
    if leaf.0 != u32::MAX {
        return None;
    }
    let own = match f.tree.k(n) {
        K::Fun => {
            let _params = f.tree.child(n, K::ValueParameterList)?;
            normalise(&function_signature_with_params(f, n, true))
        }
        K::SecondaryConstructor | K::PrimaryConstructor => normalise(&lossy(psi_text(f, n))),
        _ => return None,
    };
    let mut names: Vec<String> = Vec::new();
    let mut p = f.tree.parent_of(n);
    while let Some(x) = p {
        if is_class_or_object(f.tree.k(x)) {
            names.push(class_name(f, x));
        }
        p = f.tree.parent_of(x);
    }
    names.reverse();
    let parents = names.join(".");
    Some(if parents.is_empty() {
        own
    } else if own.is_empty() {
        parents
    } else {
        format!("{parents}${own}")
    })
}

fn class_signature(f: &KtFile, n: u32) -> String {
    let mut base = class_name(f, n);
    if let Some(list) = f.tree.child(n, K::TypeParameterList) {
        let params: Vec<String> = f.tree.children(list).filter(|&c| f.tree.k(c) == K::TypeParameter).map(|c| lossy(psi_text(f, c))).collect();
        if !params.is_empty() {
            base.push('<');
            base.push_str(&params.join(", "));
            base.push('>');
        }
    }
    if let Some(list) = f.tree.child(n, K::SuperTypeList) {
        let entries: Vec<u32> = f.tree.children(list).collect();
        if !entries.is_empty() {
            base.push_str(" : ");
            for e in entries {
                base.push_str(&user_type_name(f, e));
            }
        }
    } else if f.tree.k(n) == K::EnumEntry && f.tree.child(n, K::ValueArgumentList).is_some() {
        // `A(1)`: the entry's initializer is a call of the enum class's constructor.
        if let Some(e) = f.tree.parent_of(n).and_then(|b| f.tree.parent_of(b)).filter(|&c| f.tree.k(c) == K::Class) {
            base.push_str(" : ");
            base.push_str(&class_name(f, e));
        }
    }
    base
}

/// `typeReference?.typeElement as? KtUserType)?.referencedName`: the last name of a supertype
/// written as a plain type (not nullable, not a function type), with backticks stripped.
fn user_type_name(f: &KtFile, entry: u32) -> String {
    let tree = f.tree;
    let Some(user) = tree.child(entry, K::TypeReference).and_then(|t| tree.child(t, K::UserType)) else { return String::new() };
    tree.child(user, K::NameRef)
        .map(|r| {
            let b = f.text(r);
            let b = if b.len() >= 2 && b[0] == b'`' && b[b.len() - 1] == b'`' { &b[1..b.len() - 1] } else { b };
            lossy(b)
        })
        .unwrap_or_default()
}

/// The bytes of a doc comment's first section (`KDocSection`): from `KDocParser`, starting at the
/// first non-whitespace token after `/**` and running up to the first section-starting tag
/// (`@constructor`, `@property`) or `*/`, without trailing `WHITE_SPACE` tokens. Inline tags such as
/// `@param` and `@return` stay inside the default section in PSI.
pub fn kdoc_default_section(src: &[u8], start: u32, end: u32) -> Option<(u32, u32)> {
    use crate::kotlin::kdoc::{is_section_tag, tokens, KT};
    if end < start + 5 {
        return None;
    }
    tokens(src, start, end, |toks| {
        if toks.first().map(|t| t.kind) != Some(KT::Start) {
            return None;
        }
        let mut s0 = 1;
        while s0 < toks.len() && toks[s0].kind == KT::WhiteSpace {
            s0 += 1;
        }
        if s0 >= toks.len() || toks[s0].kind == KT::End {
            return None;
        }
        if toks[s0].kind == KT::TagName && is_section_tag(&src[toks[s0].start as usize + 1..toks[s0].end as usize]) {
            return None;
        }
        let mut e = s0 + 1;
        while e < toks.len() && toks[e].kind != KT::End {
            if toks[e].kind == KT::TagName && is_section_tag(&src[toks[e].start as usize + 1..toks[e].end as usize]) {
                break;
            }
            e += 1;
        }
        while e > s0 && toks[e - 1].kind == KT::WhiteSpace {
            e -= 1;
        }
        (e > s0).then(|| (toks[s0].start, toks[e - 1].end))
    })
}

/// The signatures of the findings `wanted` picks that have a node, by finding index. Each file
/// with such findings is parsed again.
pub fn of_findings(run: &Run, root: &Path, wanted: &dyn Fn(usize, &Finding) -> bool) -> HashMap<usize, String> {
    let mut out = HashMap::new();
    for (i, (sig, _)) in all_of_findings(run, root, wanted) {
        out.insert(i, sig);
    }
    out
}

/// Primary and optional legacy (pre-#8886 / detekt 1.x; for a ktlint wrapper finding, detekt
/// 2.0.0-alpha.5/alpha.6's) signatures for `wanted` findings.
pub fn all_of_findings(run: &Run, root: &Path, wanted: &dyn Fn(usize, &Finding) -> bool) -> HashMap<usize, (String, Option<String>)> {
    let mut by_file: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, f) in run.findings.iter().enumerate() {
        if (f.node != u32::MAX || f.line > 0) && wanted(i, f) {
            by_file.entry(f.file).or_default().push(i);
        }
    }
    let mut files: Vec<(u32, Vec<usize>)> = by_file.into_iter().collect();
    files.sort();
    let mut out = HashMap::new();
    let mut ws = KtWorkspace::default();
    let mut buf = Vec::new();
    for (file, idx) in files {
        let sf = &run.files[file as usize];
        let is_kt = sf.kind == FileKind::Kotlin || (sf.kind == FileKind::Asset && sf.rel.ends_with(".kt"));
        let is_script = matches!(sf.kind, FileKind::Script | FileKind::Gradle) || (sf.kind == FileKind::Asset && sf.rel.ends_with(".kts"));
        if !is_kt && !is_script {
            continue;
        }
        buf.clear();
        match std::fs::read(root.join(&sf.rel)) {
            Ok(b) => buf = b,
            Err(_) => continue,
        }
        normalize_line_ends(&mut buf);
        if is_kt {
            ws.parse(&buf);
        } else {
            ws.parse_script(&buf);
        }
        let kf = KtFile::with_root(&sf.rel, &buf, &ws.lexed, &ws.tree, "", !is_kt);
        for i in idx {
            let (mut n, mut leaf) = (run.findings[i].node, run.findings[i].sig);
            if n == u32::MAX {
                let off = line_col_offset(&kf, run.findings[i].line, run.findings[i].col);
                n = node_at_offset(&kf, off);
                if leaf.0 == u32::MAX {
                    if let Some(c) = kf.lexed.comments.iter().find(|c| c.start <= off && off < c.end) {
                        leaf = (c.start, c.end);
                    }
                }
            }
            // `Entity.from(reported, element)`: the entity is another element than the one the
            // finding is at. detekt 1.x had no such form for a rule that has it now
            // (LongParameterList: `Entity.from(parameterList)`), and named the reported element.
            let mut reported = None;
            if leaf.0 == crate::rules::SIG_NODE {
                if leaf.1 != n {
                    reported = Some(n);
                }
                (n, leaf) = (leaf.1, crate::rules::NO_SIG);
            }
            if (n as usize) < ws.tree.kind.len() {
                let sig = entity_signature_at(&kf, n, leaf);
                let alt = run.findings[i].alt;
                let legacy = match reported {
                    // A ktlint wrapper finding as detekt 2.0.0-alpha.5/alpha.6 name it.
                    _ if alt != crate::rules::NO_SIG => visited_signature(&kf, alt).filter(|l| *l != sig),
                    Some(r) if (r as usize) < ws.tree.kind.len() => Some(entity_signature(&kf, r)).filter(|l| *l != sig),
                    _ => legacy_entity_signature(&kf, n, leaf),
                };
                out.insert(i, (sig, legacy));
            }
        }
    }
    out
}

/// The signature detekt 2.0.0-alpha.5 and alpha.6 give a ktlint wrapper finding: that of the node
/// the ktlint rule was visiting when it emitted (`Entity.from(node.psi)`, `Raw::alt`), a node or a
/// leaf. A function literal is a `KtFunction`, named by its name, `<anonymous>`.
fn visited_signature(kf: &KtFile, alt: (u32, u32)) -> Option<String> {
    if alt.0 == crate::rules::SIG_NODE {
        let n = alt.1;
        if (n as usize) >= kf.tree.kind.len() {
            return None;
        }
        if kf.tree.k(n) == K::FunctionLiteral {
            let parents = entity_signature(kf, n);
            return Some(if parents.is_empty() { "<anonymous>".to_string() } else { format!("{parents}$<anonymous>") });
        }
        if let Some(range) = lambda_body_range(kf, n) {
            return Some(entity_signature_at(kf, n, range));
        }
        return Some(entity_signature(kf, n));
    }
    if alt.0 > alt.1 || (alt.1 as usize) > kf.src.len() {
        return None;
    }
    // A comment bound to a declaration is inside it.
    let comments = &kf.lexed.comments;
    let ci = comments.partition_point(|c| c.start < alt.0);
    let owner = comments.get(ci).filter(|c| (c.start, c.end) == alt).and_then(|_| crate::rules::psi::kdoc_owner(kf, ci));
    let n = owner.unwrap_or_else(|| node_at_offset(kf, alt.0));
    ((n as usize) < kf.tree.kind.len()).then(|| entity_signature_at(kf, n, alt))
}

fn line_col_offset(kf: &KtFile, line: u32, col: u32) -> u32 {
    if line <= 1 && col <= 1 {
        return 0;
    }
    let src = kf.src;
    let mut cur_line = 1u32;
    let mut start = 0usize;
    if line > 1 {
        for (i, &b) in src.iter().enumerate() {
            if b == b'\n' {
                cur_line += 1;
                if cur_line == line {
                    start = i + 1;
                    break;
                }
            }
        }
        if cur_line < line {
            return src.len() as u32;
        }
    }
    let line_end = src[start..].iter().position(|&b| b == b'\n').map_or(src.len(), |p| start + p);
    let line_str = std::str::from_utf8(&src[start..line_end]).unwrap_or("");
    let want_cols = col.saturating_sub(1);
    let mut seen_cols = 0u32;
    let mut byte_off = 0usize;
    for ch in line_str.chars() {
        if seen_cols >= want_cols {
            break;
        }
        seen_cols += ch.len_utf16() as u32;
        byte_off += ch.len_utf8();
    }
    (start + byte_off).min(src.len()) as u32
}

fn node_at_offset(kf: &KtFile, off: u32) -> u32 {
    let mut best = 0u32;
    let mut best_span = u32::MAX;
    for n in 0..kf.tree.len() {
        let (s, e) = kf.span(n);
        if s <= off && off < e.max(s + 1) {
            let len = e.saturating_sub(s);
            if len <= best_span {
                best = n;
                best_span = len;
            }
        }
    }
    if matches!(kf.tree.k(best), K::Name | K::ModifierList) {
        if let Some(p) = kf.tree.parent_of(best) {
            if matches!(kf.tree.k(p), K::Fun | K::Class | K::ObjectDeclaration | K::EnumEntry | K::Property | K::TypeParameter | K::TypeAlias | K::ValueParameter) {
                return p;
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sigs(src: &str, kinds: &[K]) -> Vec<String> {
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("pkg/Some.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        (0..ws.tree.len()).filter(|&n| kinds.contains(&f.tree.k(n))).map(|n| entity_signature(&f, n)).collect()
    }

    #[test]
    fn a_function_loses_its_parameters_and_keeps_its_return_type() {
        let got = sigs("class A {\n    @Foo fun <T>  T.ext(a: Int,\n  b: Int): List<T>? = null\n    fun plain(x: Int) {}\n}\n", &[K::Fun]);
        assert_eq!(got, ["A$@Foo fun <T> T.ext: List<T>?", "A$fun plain"]);
        let src = "class A { fun f(a: Int, b: Int): Int = a }\n";
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("pkg/Some.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let fun = (0..ws.tree.len()).find(|&n| f.tree.k(n) == K::Fun).unwrap();
        assert_eq!(legacy_entity_signature(&f, fun, crate::rules::NO_SIG).as_deref(), Some("A$fun f(a: Int, b: Int): Int"));
    }

    /// detekt 1.23.8 signs a constructor by its text (`is-public-local-v1`'s baseline); 2.x by
    /// `constructor`, a primary one by its class alone.
    #[test]
    fn a_constructor_is_its_text_in_1x() {
        let src = "class P(val a: Int,\n  b: Int) {\n    constructor(x: String) : this(1, 2) {\n        val y = x\n    }\n}\n";
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("pkg/Some.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let of = |k: K| (0..ws.tree.len()).find(|&n| f.tree.k(n) == k).unwrap();
        let (primary, secondary) = (of(K::PrimaryConstructor), of(K::SecondaryConstructor));
        assert_eq!(entity_signature(&f, primary), "P");
        assert_eq!(entity_signature(&f, secondary), "P$constructor");
        assert_eq!(legacy_entity_signature(&f, primary, crate::rules::NO_SIG).as_deref(), Some("P$(val a: Int, b: Int)"));
        assert_eq!(legacy_entity_signature(&f, secondary, crate::rules::NO_SIG).as_deref(), Some("P$constructor(x: String) : this(1, 2) { val y = x }"));
    }

    #[test]
    fn a_class_is_its_name_type_parameters_and_supertypes() {
        let got = sigs("abstract class Foo<T : Any, out R>(val x: Int) : Base(), a.b.Iface<T> by d, Other?, `Backticked` {\n    class In\n    companion object\n}\ncompanion object\n", &[K::Class, K::ObjectDeclaration]);
        assert_eq!(got, ["Foo<T : Any, out R> : BaseIfaceBackticked", "Foo$In", "Foo$Companion", "<no name provided>"]);
    }

    #[test]
    fn a_doc_comments_section_runs_to_section_tag_and_keeps_inline_tags() {
        let one = b"/**\n * Does it.\n */";
        let (s, e) = kdoc_default_section(one, 0, one.len() as u32).unwrap();
        assert_eq!(&one[s as usize..e as usize], b"* Does it.");
        let tagged = b"/**\n * Does it.\n * @param x it\n * @property p prop\n */";
        let (s, e) = kdoc_default_section(tagged, 0, tagged.len() as u32).unwrap();
        assert_eq!(&tagged[s as usize..e as usize], b"* Does it.\n * @param x it\n * ");
        let inline = b"/** Does it. */";
        let (s, e) = kdoc_default_section(inline, 0, inline.len() as u32).unwrap();
        assert_eq!(&inline[s as usize..e as usize], b" Does it. ");
    }

    #[test]
    fn a_file_is_its_package_and_name_and_anything_else_its_text() {
        let src = "package a.b\n\nval x =   1 +\n  2\n";
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("pkg/Some.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        assert_eq!(entity_signature(&f, 0), "a.b.Some.kt");
        let prop = (0..ws.tree.len()).find(|&n| f.tree.k(n) == K::Property).unwrap();
        assert_eq!(entity_signature(&f, prop), "val x = 1 + 2");
    }

    #[test]
    fn braceless_if_without_else_keeps_trailing_eol_comment() {
        let src = "class RustMediaLoader {\n    fun f() {\n        if (!exists()) mkdirs() // Must always ensure that this directory exists\n        if (!exists()) { mkdirs() } // block then drops comment\n        if (!exists()) mkdirs() else delete() // with else drops comment\n        if (!exists()) mkdirs()\n        // next line comment is not trailing\n    }\n}\n";
        let got = sigs(src, &[K::If]);
        assert_eq!(
            got,
            [
                "RustMediaLoader$if (!exists()) mkdirs() // Must always ensure that this directory exists",
                "RustMediaLoader$if (!exists()) { mkdirs() }",
                "RustMediaLoader$if (!exists()) mkdirs() else delete()",
                "RustMediaLoader$if (!exists()) mkdirs()",
            ]
        );
    }
}
