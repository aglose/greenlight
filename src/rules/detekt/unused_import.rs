//! detekt `UnusedImport` (style).
//!
//! detekt source: detekt-rules-style/src/main/kotlin/dev/detekt/rules/style/UnusedImport.kt
//! Default options: {"additionalOperatorSet": []}
//!
//! A rule of the second pass. detekt collects every reference expression of the file (outside
//! the package and import directives) that has no PSI children: a name, or an operator. One that
//! is the receiver of a `.` is "static" and counts by its text alone; any other is "named" and is
//! resolved: its symbol's qualified names (a class's, or a companion object's class's; a
//! callable's, and that name with `.Companion` before the last segment) go into one set, and the
//! text of one that resolves to nothing with a qualified name (unresolved, ambiguous, a local, a
//! parameter, a package, a constructor) into another. Names in the doc comments of declarations
//! are collected by two regular expressions. An import, other than a star import and one of an
//! operator's or `componentN`'s name, is then reported when:
//!
//! - it imports from the file's own package without an alias, used or not; or
//! - its alias is no named reference's text and no name in a doc comment, its name (the alias,
//!   else the last segment) is no static reference's text and no name in a doc comment, its
//!   qualified name is no named reference's, and its name is the text of no named reference
//!   that resolves to nothing with a qualified name.
//!
//! Here a named reference is asked what it may mean instead. It keeps the import when it may
//! mean the import's declaration, or something without a qualified name, or when that cannot be
//! told; only one that certainly means another declaration with a qualified name does not. So a
//! reference this code cannot resolve never produces a finding.

use super::super::ktlint::imports::import_path;
use crate::kotlin::kdoc;
use crate::rules::prelude::*;
use crate::classpath::ClassKind;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::{flag, DeclKind};
use crate::sem::ty::{cls, Ty};
use crate::sem::fx::{FxMap, FxSet};
use crate::sem::{name_str, Cls, Sem, Sig, SigKind};

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "UnusedImport",
    origin: Origin::Detekt,
    set: "style",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

/// `operatorSet`: the operators of the language, whose functions are called without their name.
const OPERATORS: &[&str] = &[
    "unaryPlus", "unaryMinus", "not", "inc", "dec", "plus", "minus", "times", "div", "mod", "rangeTo", "rangeUntil", "contains", "get", "set", "invoke",
    "plusAssign", "minusAssign", "timesAssign", "divAssign", "modAssign", "equals", "compareTo", "iterator", "getValue", "setValue", "provideDelegate",
];

pub struct Rule {
    additional_operators: Vec<String>,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { additional_operators: Vec::new() };
        r.configure(&RuleConfig::empty());
        r
    }
}

/// `componentNRegex`: `component\d+`, the whole name.
fn is_component_n(s: &str) -> bool {
    s.strip_prefix("component").is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

/// The file's package (`KtPackageDirective.fqName`), `""` without one.
fn package_of(f: &KtFile) -> String {
    let Some(p) = f.tree.child(0, K::PackageDirective) else { return String::new() };
    let mut segs: Vec<&str> = Vec::new();
    let mut after_kw = false;
    for t in f.tok_range(p) {
        match f.tok(t).kind {
            T::Package => after_kw = true,
            T::Ident if after_kw => segs.push(name_str(f.tok_text(t))),
            _ => {}
        }
    }
    segs.join(".")
}

/// `handleKDoc`: the names `kotlinDocReferencesRegExp` (`\[([^]]+)](?!\[)`, every match: the
/// first and the last part of the text between the brackets, split at dots) and
/// `kotlinDocBlockTagReferenceRegExp` (`^@(see|throws|exception) (.+)` at the very start: the first
/// part of the first word) find in `content`, recording only those present in `wanted`.
fn handle_kdoc(content: &[u8], wanted: &crate::sem::fx::FxMap<&[u8], usize>, out: &mut [bool]) {
    let s = content;
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'[' {
            let mut j = i + 1;
            while j < s.len() && s[j] != b']' {
                j += 1;
            }
            if j > i + 1 && j < s.len() && s.get(j + 1) != Some(&b'[') {
                let inner = &s[i + 1..j];
                let first = inner.split(|&b| b == b'.').next().unwrap_or(b"");
                if let Some(&id) = wanted.get(first) {
                    out[id] = true;
                }
                let last = inner.rsplit(|&b| b == b'.').next().unwrap_or(b"");
                if let Some(&id) = wanted.get(last) {
                    out[id] = true;
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    for tag in [&b"@see "[..], b"@throws ", b"@exception "] {
        if let Some(rest) = s.strip_prefix(tag) {
            // `.+`: up to a line terminator (Java's `.`), at least one character.
            let end = rest.iter().position(|&b| b == b'\n' || b == b'\r').unwrap_or(rest.len());
            let line = &rest[..end];
            if line.is_empty() {
                continue;
            }
            // `split(whiteSpaceRegex)[0]`: Java's `\s` is space, \t, \n, \x0B, \f, \r.
            let word_end = line.iter().position(|&b| matches!(b, b' ' | b'\t' | 0x0b | 0x0c)).unwrap_or(line.len());
            let word = &line[..word_end];
            let first = word.split(|&b| b == b'.').next().unwrap_or(b"");
            if let Some(&id) = wanted.get(first) {
                out[id] = true;
            }
        }
    }
}

/// The names detekt finds in the doc comments of the file's declarations
/// (`visitDeclaration`: `docComment`, each section's tags' text and its content),
/// marking only those present in `wanted`.
fn collect_kdoc_names(f: &KtFile, wanted: &crate::sem::fx::FxMap<&[u8], usize>, out: &mut [bool]) {
    let mut remaining = 0usize;
    for c in &f.lexed.comments {
        if c.kind == CommentKind::KDoc {
            let raw = &f.src[c.start as usize..c.end as usize];
            if raw.contains(&b'[') || raw.contains(&b'@') {
                remaining += 1;
            }
        }
    }
    if remaining == 0 {
        return;
    }
    let mut seen = vec![false; f.lexed.comments.len()];
    for n in 0..f.tree.len() {
        if !matches!(
            f.tree.k(n),
            K::Class
                | K::ObjectDeclaration
                | K::Fun
                | K::Property
                | K::TypeAlias
                | K::ValueParameter
                | K::TypeParameter
                | K::EnumEntry
                | K::PrimaryConstructor
                | K::SecondaryConstructor
                | K::PropertyAccessor
                | K::ClassInitializer
                | K::DestructuringDeclaration
                | K::DestructuringEntry
                | K::FunctionLiteral
                | K::Script
        ) {
            continue;
        }
        let Some(c) = doc_comment(f, n) else { continue };
        if seen[c] {
            continue;
        }
        seen[c] = true;
        let com = f.lexed.comments[c];
        let raw = &f.src[com.start as usize..com.end as usize];
        let has_at = raw.contains(&b'@');
        let has_bracket = raw.contains(&b'[');
        if !has_at && !has_bracket {
            continue;
        }
        if has_at {
            kdoc::for_each_tag(f.src, com.start, com.end, |tag| handle_kdoc(tag.text, wanted, out));
        }
        kdoc::with_default_section(f.src, com.start, com.end, |_, content| handle_kdoc(content.as_bytes(), wanted, out));
        remaining -= 1;
        if remaining == 0 {
            break;
        }
    }
}

/// One import the rule looks at.
struct Imp {
    node: u32,
    /// The qualified name, segments without backticks.
    path: String,
    /// `importPath.importedName`: the alias, else the last segment.
    name: String,
    has_alias: bool,
}

/// Whether a package or class of this name may be a class: a member of it may be imported
/// under that name (`import pkg.Obj.member`), and an inherited one may resolve to it.
fn may_be_class(cx: &mut Sem, fq: &str) -> bool {
    if fq.is_empty() {
        return false;
    }
    cx.class(fq).is_some() || cx.w.classifier(fq).is_some() || cx.w.is_ambiguous(fq) || !cx.w.has_package(fq)
}

/// Whether a reference resolved to `sig` may count for the import `path`: its symbol has no
/// qualified name (a local, a constructor), or one of its qualified names may be `path`.
fn sig_may_be(cx: &mut Sem, sig: &Sig, name: &str, path: &str) -> bool {
    if sig.owner.is_empty() || sig.kind == SigKind::Ctor || &*sig.name != name {
        return true;
    }
    if let Some(rest) = path.strip_prefix(&*sig.owner) {
        if rest.strip_prefix('.') == Some(name) || rest.strip_prefix(".Companion.") == Some(name) {
            return true;
        }
    }
    // A member inherited by an object or class that the import names (`import pkg.Obj.member`):
    // the compiler may give it that class's name. (detekt 2.0.0-alpha.7 gives it the declaring
    // class's, as far as its own test cases show, but that is not relied on.)
    if sig.member || sig.flags & flag::STATIC != 0 {
        if let Some((parent, last)) = path.rsplit_once('.') {
            if last == name && may_be_class(cx, parent) {
                return match cx.class(parent) {
                    // Not a subclass of the member's class: it inherits nothing from it.
                    Some(_) => cx.as_super(&cls(parent), &sig.owner).is_ok(),
                    None => true,
                };
            }
        }
    }
    false
}

/// Whether the named reference `n` may count for the import `path` named `name`: it may resolve
/// to `path`, or to something with no qualified name, or nothing can be said.
fn may_count(cx: &mut Sem, n: u32, name: &str, path: &str, unqual_ok: &mut Option<bool>) -> bool {
    let f = cx.f;
    let Some(p) = f.tree.parent_of(n) else { return true };
    match f.tree.k(p) {
        // `f(name = …)`: the parameter, which has no qualified name.
        K::ValueArgumentName => return true,
        // `::name`: not looked into.
        K::CallableRef => return true,
        K::UserType => return type_may_count(cx, n, p, name, path),
        K::Call if f.tree.first_child(p) == Some(n) => return call_may_count(cx, p, name, path, unqual_ok),
        K::DotQualified | K::SafeQualified => {
            if let Some(recv) = f.tree.first_child(p).filter(|&c| c != n) {
                return selector_may_count(cx, recv, name, path);
            }
        }
        _ => {}
    }
    match cx.resolve_value(n, f.text(n)) {
        Val::Local(_) | Val::NodeMember(_) | Val::Package(_) | Val::Unknown(_) => true,
        Val::Member(m) => sig_may_be(cx, &m.sig, name, path),
        Val::Top(sigs) => sigs.len() != 1 || sig_may_be(cx, &sigs[0], name, path),
        // A class's or object's name: its companion object counts as the class. A typealias is
        // its own symbol, which the resolver may have seen through.
        Val::Classifier(c) => *c == *path || c.rsplit_once('.').is_some_and(|(outer, _)| outer == path) || is_typealias(cx, path),
        Val::EnumEntry(e) => path.strip_prefix(&*e).and_then(|r| r.strip_prefix('.')) == Some(name),
    }
}

/// Whether `fq` may name a typealias.
fn is_typealias(cx: &mut Sem, fq: &str) -> bool {
    !cx.w.has_cp || cx.w.is_ambiguous(fq) || cx.w.classifier(fq).is_some_and(|id| cx.w.decl(id).kind == DeclKind::TypeAlias) || cx.w.cp.typealias(fq).is_some()
}

/// Whether `fq` may name a class, an object or a typealias (one a type's name can resolve to).
fn may_be_classifier(cx: &mut Sem, fq: &str) -> bool {
    !cx.w.has_cp || cx.class(fq).is_some() || cx.w.classifier(fq).is_some() || cx.w.is_ambiguous(fq) || cx.w.cp.typealias(fq).is_some()
}

/// A type's name `name` (the `NameRef` `n` of the user type `u`): it resolves to a classifier
/// (its qualified name, a typealias's own) or a type parameter (none). Only an unqualified name
/// that resolves, for an import of something that is no classifier, is certainly something else.
fn type_may_count(cx: &mut Sem, n: u32, u: u32, name: &str, path: &str) -> bool {
    let f = cx.f;
    if f.tree.child(u, K::UserType).is_some() || f.tree.parent_of(u).is_some_and(|p| f.tree.k(p) == K::UserType) {
        return true;
    }
    // An annotation's or a supertype call's class: the name resolves to the constructor called,
    // which has no qualified name.
    let tr = f.tree.parent_of(u);
    if tr.and_then(|t| f.tree.parent_of(t)).is_some_and(|e| matches!(f.tree.k(e), K::AnnotationEntry | K::SuperTypeCallEntry)) {
        return true;
    }
    if may_be_classifier(cx, path) {
        return true;
    }
    let ctx = cx.node_ctx(n);
    !matches!(cx.resolve_text(name, &ctx), Ty::Class { .. })
}

/// The object a class's name stands for before a `.`: the object itself, or the class's
/// companion object.
fn object_type(cx: &mut Sem, fq: &str) -> Option<Ty> {
    match cx.class(fq)? {
        Cls::Proj(id) => {
            let fsd = &cx.w.files[id.0 as usize];
            let d = &fsd.decls[id.1 as usize];
            if matches!(d.kind, DeclKind::Object | DeclKind::Companion) {
                return Some(cls(fq));
            }
            d.children.iter().map(|&k| &fsd.decls[k as usize]).find(|c| c.kind == DeclKind::Companion).map(|c| cls(&c.fq))
        }
        Cls::Lib(l) => {
            if matches!(l.kind, ClassKind::Object | ClassKind::CompanionObject) {
                return Some(cls(fq));
            }
            l.companion.as_ref().map(|c| cls(&format!("{fq}.{c}")))
        }
    }
}

/// `recv.name` (or `recv?.name`), not called: a member property of the receiver's type is what
/// it means whenever there is one (a member wins over any extension); otherwise it is not
/// looked into.
fn selector_may_count(cx: &mut Sem, recv: u32, name: &str, path: &str) -> bool {
    let t = match cx.qualifier(recv) {
        Qual::Value => cx.type_of(recv),
        Qual::Class(c) => match object_type(cx, &c) {
            Some(t) => t,
            None => return true,
        },
        Qual::Package(_) | Qual::Unknown(_) => return true,
    };
    if !matches!(t, Ty::Class { .. }) {
        return true;
    }
    let (mems, _) = cx.members(&t, name);
    let mut any_prop = false;
    for m in &mems {
        if m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0 {
            any_prop = true;
            if sig_may_be(cx, &m.sig, name, path) {
                return true;
            }
        }
    }
    !any_prop
}

/// `name(…)`: whether the callee may count for the import `path`.
fn call_may_count(cx: &mut Sem, call: u32, name: &str, path: &str, unqual_ok: &mut Option<bool>) -> bool {
    if cx.call_receiver(call).is_none() {
        let guaranteed = *unqual_ok.get_or_insert_with(|| {
            let Some((funs, cls)) = cx.unqualified_file_level(name) else { return true };
            if !funs.is_empty() {
                funs.iter().all(|s| sig_may_be(cx, s, name, path))
            } else if let Some(fq) = cls {
                // Concrete class/object/enum constructor always produces `SigKind::Ctor` (or Err),
                // which `sig_may_be` unconditionally accepts; fall back for interfaces/typealiases.
                match cx.class(&fq) {
                    Some(Cls::Proj(id)) => !matches!(cx.w.decl(id).kind, DeclKind::Interface | DeclKind::TypeAlias),
                    Some(Cls::Lib(l)) => l.kind != ClassKind::Interface,
                    None => false,
                }
            } else {
                true
            }
        });
        if guaranteed {
            return true;
        }
    }
    let Ok(cands) = cx.call_cands_rc(call) else { return true };
    if cands.is_empty() {
        return true;
    }
    if cands.iter().any(|c| sig_may_be(cx, &c.sig, name, path)) {
        return true;
    }
    // Candidates that disagree: the compiler may find the call ambiguous, and resolve it to
    // nothing.
    let first = (&*cands[0].sig.owner, &*cands[0].sig.name);
    if cands[1..].iter().any(|c| (&*c.sig.owner, &*c.sig.name) != first) {
        return true;
    }
    // An unqualified call that a member (or an extension of an implicit receiver) takes: the
    // compiler goes on to the imports when that one does not fit the arguments' types, which is
    // not checked here.
    if cx.call_receiver(call).is_none() && cands.iter().any(|c| c.sig.member || c.sig.recv.is_some()) {
        return true;
    }
    false
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.additional_operators = cfg.list("additionalOperatorSet", &[]);
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Sem, out: &mut Sink) {
        let f = cx.f;
        let Some(list) = f.tree.child(0, K::ImportList) else { return };
        let mut imps: Vec<Imp> = Vec::new();
        for n in f.tree.descendants(list) {
            if f.tree.k(n) != K::ImportDirective {
                continue;
            }
            // `isValidImport`: no error inside.
            let Some(ip) = import_path(f, n) else { continue };
            if ip.all_under {
                continue;
            }
            let has_alias = ip.alias.is_some();
            let name = ip.alias.unwrap_or_else(|| ip.segments.last().cloned().unwrap_or_default());
            if OPERATORS.contains(&name.as_str()) || self.additional_operators.iter().any(|o| *o == name) || is_component_n(&name) {
                continue;
            }
            imps.push(Imp { node: n, path: ip.segments.join("."), name, has_alias });
        }
        if imps.is_empty() {
            return;
        }
        let package = package_of(f);

        // Assign each distinct imported name/alias a dense index for O(1) lookup without
        // per-import scans over all references.
        let mut wanted: FxMap<&[u8], usize> = FxMap::default();
        let mut names: Vec<&str> = Vec::with_capacity(imps.len());
        let mut lengths: u64 = 0;
        let mut has_dup_path = false;
        let mut seen_paths: FxSet<&str> = FxSet::default();
        for imp in &imps {
            if !seen_paths.insert(imp.path.as_str()) {
                has_dup_path = true;
            }
            let key = imp.name.as_bytes();
            if !wanted.contains_key(key) {
                let id = names.len();
                wanted.insert(key, id);
                names.push(imp.name.as_str());
                lengths |= 1 << key.len().min(63);
            }
        }
        let name_ids: Vec<usize> = imps.iter().map(|imp| wanted[imp.name.as_bytes()]).collect();
        let num_names = names.len();

        // Ranges to skip: package and import directives (contiguous subtrees under node 0).
        let pkg_range = f.tree.child(0, K::PackageDirective).map(|c| (c, f.tree.end[c as usize]));
        let imp_range = (list, f.tree.end[list as usize]);
        let sieve = |t: &[u8]| {
            let len = if t.first() == Some(&b'`') || t.last() == Some(&b'`') {
                let ticks = |b: &&u8| **b == b'`';
                let l = t.len() - t.iter().take_while(ticks).count();
                if l == 0 { 0 } else { l - t.iter().rev().take_while(ticks).count() }
            } else {
                t.len()
            };
            lengths & (1 << len.min(63)) != 0 || lengths & 1 != 0
        };

        let mut statics = vec![false; num_names];
        // A reference that unconditionally counts for any import with that name (`OperationRef`,
        // `ValueArgumentName`, `CallableRef`, qualified/annotation/supertype `UserType`).
        let mut always_used = vec![false; num_names];
        let mut type_refs: Vec<Vec<u32>> = vec![Vec::new(); num_names];
        let mut named: Vec<Vec<u32>> = vec![Vec::new(); num_names];
        let mut rem = false;
        let mut n = 0u32;
        let tree_len = f.tree.len();
        while n < tree_len {
            if Some(n) == pkg_range.map(|(s, _)| s) {
                n = pkg_range.unwrap().1;
                continue;
            }
            if n == imp_range.0 {
                n = imp_range.1;
                continue;
            }
            let k = f.tree.k(n);
            if k == K::NameRef {
                let raw = f.text(n);
                if sieve(raw) {
                    let text = name_str(raw).as_bytes();
                    if let Some(&id) = wanted.get(text) {
                        let p = f.tree.parent_of(n);
                        if p.is_some_and(|p| f.tree.k(p) == K::DotQualified && f.tree.first_child(p) == Some(n)) {
                            statics[id] = true;
                            if !has_dup_path {
                                type_refs[id].clear();
                                named[id].clear();
                            }
                        } else if !always_used[id] && (has_dup_path || !statics[id]) {
                            match p.map(|p| (p, f.tree.k(p))) {
                                None | Some((_, K::ValueArgumentName | K::CallableRef)) => {
                                    always_used[id] = true;
                                    type_refs[id].clear();
                                    named[id].clear();
                                }
                                Some((u, K::UserType)) => {
                                    if f.tree.child(u, K::UserType).is_some()
                                        || f.tree.parent_of(u).is_some_and(|gp| f.tree.k(gp) == K::UserType)
                                        || f.tree.parent_of(u).and_then(|t| f.tree.parent_of(t)).is_some_and(|e| matches!(f.tree.k(e), K::AnnotationEntry | K::SuperTypeCallEntry))
                                    {
                                        always_used[id] = true;
                                        type_refs[id].clear();
                                        named[id].clear();
                                    } else {
                                        type_refs[id].push(n);
                                    }
                                }
                                _ => named[id].push(n),
                            }
                        }
                    }
                }
            } else if k == K::OperationRef {
                let t = f.text(n);
                // `%` and `%=` call `rem` (or `remAssign`), which is not among the operators.
                rem |= t == b"%" || t == b"%=";
                let text = name_str(t).as_bytes();
                if let Some(&id) = wanted.get(text) {
                    always_used[id] = true;
                    type_refs[id].clear();
                    named[id].clear();
                }
            }
            n += 1;
        }

        let mut kdoc_ready = false;
        let mut kdoc_found: Vec<bool> = Vec::new();
        let has_kdoc = f.lexed.comments.iter().any(|c| c.kind == CommentKind::KDoc);

        for (idx, imp) in imps.iter().enumerate() {
            let id = name_ids[idx];
            let parent = imp.path.rsplit_once('.').map_or("", |(p, _)| p);
            if parent == package && !imp.has_alias {
                out.node(f, imp.node, format!("The import '{}' is unused.", imp.path));
                continue;
            }
            if always_used[id] || statics[id] {
                continue;
            }
            if imp.has_alias && (!type_refs[id].is_empty() || !named[id].is_empty()) {
                continue;
            }
            if rem && (imp.name == "rem" || imp.name == "remAssign") {
                continue;
            }
            if has_kdoc {
                if !kdoc_ready {
                    kdoc_found = vec![false; num_names];
                    collect_kdoc_names(f, &wanted, &mut kdoc_found);
                    kdoc_ready = true;
                }
                if kdoc_found[id] {
                    continue;
                }
            }
            // The names a reference to the import's declaration can have: its name, and the
            // alias of any import of the same declaration.
            let mut used = false;
            if !has_dup_path {
                let mut unqual_ok = None;
                for &r in type_refs[id].iter().chain(named[id].iter()) {
                    if may_count(cx, r, names[id], &imp.path, &mut unqual_ok) {
                        used = true;
                        break;
                    }
                }
            } else {
                for (oidx, o) in imps.iter().enumerate() {
                    if o.path != imp.path {
                        continue;
                    }
                    let oid = name_ids[oidx];
                    if always_used[oid] {
                        used = true;
                        break;
                    }
                    let mut unqual_ok = None;
                    for &r in type_refs[oid].iter().chain(named[oid].iter()) {
                        if may_count(cx, r, names[oid], &imp.path, &mut unqual_ok) {
                            used = true;
                            break;
                        }
                    }
                    if used {
                        break;
                    }
                }
            }
            if !used {
                out.node(f, imp.node, format!("The import '{}' is unused.", imp.path));
            }
        }
    }
}
