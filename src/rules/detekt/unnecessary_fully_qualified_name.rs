//! detekt `UnnecessaryFullyQualifiedName` (style).
//!
//! detekt source: detekt-rules-style/src/main/kotlin/dev/detekt/rules/style/UnnecessaryFullyQualifiedName.kt
//! Default options: {"ignoredFullyQualifiedNames": []}

use crate::classpath as cp;
use crate::rules::prelude::*;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::DeclKind;
use crate::sem::ty::{self, Ty};
use crate::sem::{Cls, Level, Sem, Sig, SigKind};

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "UnnecessaryFullyQualifiedName",
    origin: Origin::Detekt,
    set: "style",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

#[derive(Default)]
pub struct Rule {
    ignored: Vec<Regex>,
    invalid: bool,
}

fn compile_fqn_glob(s: &str) -> Result<Regex, String> {
    let pat = s
        .replace('.', "\\.")
        .replace("**", "//")
        .replace('*', "[^.]*")
        .replace('?', "[^.]")
        .replace("//", ".*(?=\\.)");
    Regex::new(&pat)
}

/// The package portion of a class `fq`.
fn class_package(cx: &mut Sem, fq: &str) -> Option<String> {
    if let Some(Cls::Proj(id)) = cx.class(fq) {
        return Some(cx.w.files[id.0 as usize].package.to_string());
    }
    let mut cur = fq;
    while let Some(dot) = cur.rfind('.') {
        let prefix = &cur[..dot];
        if cx.class(prefix).is_none() {
            return Some(prefix.to_string());
        }
        cur = prefix;
    }
    None
}

fn is_type_alias(cx: &mut Sem, fq: &str) -> bool {
    if let Some(id) = cx.w.classifier(fq) {
        return cx.w.decl(id).kind == DeclKind::TypeAlias;
    }
    cx.w.has_cp && cx.w.cp.typealias_decl(fq).is_some()
}

/// Collect the segments of a `K::UserType` chain, outermost first.
fn user_type_segments<'a>(f: &KtFile<'a>, user_type: u32) -> Option<Vec<&'a str>> {
    let mut segs = Vec::new();
    let mut cur = Some(user_type);
    while let Some(u) = cur {
        let nr = f.tree.child(u, K::NameRef)?;
        segs.push(f.text_str(nr).trim_matches('`'));
        cur = f.tree.child(u, K::UserType);
    }
    segs.reverse();
    Some(segs)
}

fn is_shadowed_by_type_param(f: &KtFile, elem: u32, name: &str) -> bool {
    let mut p = f.tree.parent_of(elem);
    while let Some(a) = p {
        if let Some(list) = f.tree.child(a, K::TypeParameterList) {
            for tp in f.tree.children(list) {
                if f.tree.k(tp) == K::TypeParameter && f.name(tp).map(crate::sem::name_str) == Some(name) {
                    return true;
                }
            }
        }
        p = f.tree.parent_of(a);
    }
    false
}

fn has_explicit_import(cx: &Sem, name: &str) -> bool {
    cx.fs.imports.iter().any(|i| !i.star && &*i.name == name)
}

fn is_used_unqualified(f: &KtFile, name: &str) -> bool {
    for n in 0..f.tree.len() as u32 {
        if f.tree.k(n) != K::NameRef {
            continue;
        }
        if f.text_str(n).trim_matches('`') != name {
            continue;
        }
        if strict_parent(f, n, K::ImportDirective).is_some() || strict_parent(f, n, K::PackageDirective).is_some() {
            continue;
        }
        if let Some(p) = f.tree.parent_of(n) {
            match f.tree.k(p) {
                K::DotQualified | K::SafeQualified if f.tree.first_child(p) != Some(n) => continue,
                K::Call => {
                    if let Some(gp) = f.tree.parent_of(p) {
                        if matches!(f.tree.k(gp), K::DotQualified | K::SafeQualified) && f.tree.first_child(gp) != Some(p) {
                            continue;
                        }
                    }
                }
                K::UserType if f.tree.child(p, K::UserType).is_some() => continue,
                K::CallableRef if f.tree.last_child(p) == Some(n) && f.tree.first_child(p) != Some(n) => continue,
                _ => {}
            }
        }
        return true;
    }
    false
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Target {
    Class(String),
    Callable { owner_pkg: String, name: String },
}

impl Target {
    fn short_name(&self) -> &str {
        match self {
            Target::Class(fq) => fq.rsplit('.').next().unwrap_or(fq),
            Target::Callable { name, .. } => name,
        }
    }

    fn is_class(&self) -> bool {
        matches!(self, Target::Class(_))
    }
}

/// Conservatively check whether importing `target` at `elem` could collide with anything in scope
/// (`true` = collision or uncertain; `false` = definitely no collision).
fn has_name_collision(cx: &mut Sem, elem: u32, target: &Target) -> bool {
    let f = cx.f;
    let name = target.short_name();
    if !target.is_class() {
        // Callable: no type-parameter shadowing check in detekt.
    } else if is_shadowed_by_type_param(f, elem, name) {
        return true;
    }

    // Walk local scopes & implicit receivers (excluding file level, which we inspect separately so
    // we can exclude DefaultImports and conditionally filter PackageMemberScope).
    let mut cur = cx.cursor(elem);
    while let Some(lvl) = cx.next_level(&mut cur, name.as_bytes()) {
        match lvl {
            Level::Locals(_) | Level::Unknown(_) => return true,
            Level::Recv(mut r) => {
                // (An outer class's members count from its nested classes too.)
                r.outer = false;
                let (mems, nodes, complete) = cx.recv_members(&r, name.as_bytes());
                if !nodes.is_empty() || !complete {
                    return true;
                }
                if !mems.is_empty() {
                    return true;
                }
                if let Ty::Class { fq, .. } = &r.ty {
                    if let Ok(Some(nested)) = cx.scope_nested_exists(fq, name) {
                        if nested {
                            return true;
                        }
                    } else {
                        return true;
                    }
                }
            }
            Level::File => break,
        }
    }

    // Check explicit imports, star imports, and (when `collidesWithPackageScope`) package scope.
    let sc = cx.scan_scopes(cx.fs, name);
    if sc.unknown_explicit || sc.unknown_star {
        return true;
    }
    // Level 0: explicit imports.
    if let Some(c) = &sc.classes[0] {
        match target {
            Target::Class(fq) if &**c == fq.as_str() => {}
            _ => return true,
        }
    }
    for s in sc.levels[0].iter() {
        if !sig_matches_target(s, target) {
            return true;
        }
    }
    // Level 2: star imports.
    if let Some(c) = &sc.classes[2] {
        match target {
            Target::Class(fq) if &**c == fq.as_str() => {}
            _ => return true,
        }
    }
    for s in sc.levels[2].iter() {
        if !sig_matches_target(s, target) {
            return true;
        }
    }
    // Level 1: package scope (only if `!hasExplicitImport && isUsedUnqualified`).
    if !has_explicit_import(cx, name) && is_used_unqualified(f, name) {
        if let Some(c) = &sc.classes[1] {
            match target {
                Target::Class(fq) if &**c == fq.as_str() => {}
                _ => return true,
            }
        }
        for s in sc.levels[1].iter() {
            if !sig_matches_target(s, target) {
                return true;
            }
        }
    }

    // Outer class collision check.
    if let Target::Class(fq) = target {
        let mut cur_fq = fq.as_str();
        while let Some((outer, _)) = cur_fq.rsplit_once('.') {
            if cx.class(outer).is_none() {
                break;
            }
            if has_name_collision(cx, elem, &Target::Class(outer.to_string())) {
                return true;
            }
            cur_fq = outer;
        }
    }

    false
}

fn sig_matches_target(s: &Sig, target: &Target) -> bool {
    match target {
        Target::Class(fq) => s.kind == SigKind::Ctor && &*s.owner == fq.as_str(),
        Target::Callable { owner_pkg, name } => !s.member && &*s.owner == owner_pkg.as_str() && &*s.name == name.as_str(),
    }
}

trait ScopeNestedExt {
    fn scope_nested_exists(&mut self, class_fq: &str, name: &str) -> Result<Option<bool>, ()>;
}

impl ScopeNestedExt for Sem<'_> {
    fn scope_nested_exists(&mut self, class_fq: &str, name: &str) -> Result<Option<bool>, ()> {
        let lin = self.lin(class_fq);
        if !lin.complete {
            return Err(());
        }
        for item in &lin.items {
            let Some(fq) = ty::fq_of(item) else { return Err(()) };
            match self.class(fq) {
                Some(Cls::Proj(id)) => {
                    let fsd = &self.w.files[id.0 as usize];
                    if fsd.decls[id.1 as usize].children.iter().any(|&c| fsd.decls[c as usize].kind.is_classifier() && &*fsd.decls[c as usize].name == name) {
                        return Ok(Some(true));
                    }
                }
                Some(Cls::Lib(l)) => {
                    if l.nested.iter().any(|n| &**n == name) {
                        return Ok(Some(true));
                    }
                }
                None => return Err(()),
            }
        }
        Ok(Some(false))
    }
}

impl Rule {
    fn is_ignored(&self, candidate: &str) -> bool {
        !candidate.trim().is_empty() && self.ignored.iter().any(|r| r.matches(candidate))
    }

    fn check_user_type(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        let f = cx.f;
        if f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::UserType) {
            return;
        }
        let text = f.text_str(n);
        if !text.contains('.') {
            return;
        }
        let Some(segs) = user_type_segments(f, n) else { return };
        if segs.len() < 2 {
            return;
        }
        let joined = segs.join(".");
        if is_type_alias(cx, &joined) || cx.class(&joined).is_none() {
            return;
        }
        // Confirm `joined` actually resolves to `joined` in this node's context (not shadowed).
        let ctx = cx.node_ctx(n);
        let Ty::Class { fq, .. } = cx.resolve_text(&joined, &ctx) else { return };
        if &*fq != joined.as_str() {
            return;
        }
        if self.is_ignored(&fq) {
            return;
        }
        let Some(pkg) = class_package(cx, &fq) else { return };
        if pkg.trim().is_empty() || !text.starts_with(&pkg) {
            return;
        }
        if has_name_collision(cx, n, &Target::Class(fq.to_string())) {
            return;
        }
        let short = text.split('<').next().unwrap_or(text);
        out.node(f, n, format!("Fully qualified class name '{short}' can be replaced with an import."));
    }

    fn check_class_literal(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(recv) = f.tree.first_child(n) else { return };
        let text = f.text_str(recv);
        if !text.contains('.') {
            return;
        }
        let Qual::Class(fq) = cx.qualifier(recv) else { return };
        if is_type_alias(cx, &fq) || cx.class(&fq).is_none() {
            return;
        }
        if self.is_ignored(&fq) {
            return;
        }
        let Some(pkg) = class_package(cx, &fq) else { return };
        if pkg.trim().is_empty() || !text.starts_with(&format!("{pkg}.")) {
            return;
        }
        if has_name_collision(cx, n, &Target::Class(fq.to_string())) {
            return;
        }
        out.node(f, recv, format!("Fully qualified class reference '{text}' can be replaced with an import."));
    }

    fn check_dot_qualified(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        let f = cx.f;
        if f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::DotQualified && f.tree.first_child(p) == Some(n)) {
            return;
        }
        let text = f.text_str(n);
        if !text.contains('.') {
            return;
        }
        let Some((recv, sel)) = qualified_parts(f, n) else { return };
        let callee_or_selector = if f.tree.k(sel) == K::Call {
            let Some(c) = callee_name(f, sel) else { return };
            std::str::from_utf8(c).unwrap_or("")
        } else if f.tree.k(sel) == K::NameRef {
            f.text_str(sel)
        } else {
            return;
        };
        if callee_or_selector.is_empty() {
            return;
        }
        // `isReceiverLocalVariableOrProperty`: leftmost NameRef resolves to a variable/property.
        let mut left = recv;
        while f.tree.k(left) == K::DotQualified {
            let Some(l) = f.tree.first_child(left) else { return };
            left = l;
        }
        if f.tree.k(left) == K::NameRef {
            match cx.resolve_value(left, f.text(left)) {
                Val::Local(_) | Val::Member(_) | Val::NodeMember(_) | Val::Unknown(_) => return,
                Val::Top(sigs) if sigs.iter().any(|s| s.kind == SigKind::Prop) => return,
                _ => {}
            }
        }

        // Resolve the call or member access.
        if f.tree.k(sel) == K::Call {
            let Ok(cands) = cx.call_cands(sel) else { return };
            if cands.is_empty() {
                return;
            }
            // All candidates must agree on package, ignored candidate, class_id vs top-level/ctor.
            let mut agreed: Option<(String, String, Option<String>, bool)> = None;
            for c in &cands {
                let sig = &c.sig;
                if sig.kind == SigKind::Prop {
                    return;
                }
                let info = if sig.kind == SigKind::Ctor {
                    let Some(pkg) = class_package(cx, &sig.owner) else { return };
                    (pkg, sig.owner.to_string(), None, true)
                } else if sig.member {
                    let Some(pkg) = class_package(cx, &sig.owner) else { return };
                    (pkg, sig.owner.to_string(), Some(sig.owner.to_string()), false)
                } else {
                    let fq = format!("{}.{}", sig.owner, sig.name);
                    (sig.owner.to_string(), fq, None, false)
                };
                match &agreed {
                    None => agreed = Some(info),
                    Some(prev) if *prev == info => {}
                    Some(_) => return,
                }
            }
            let Some((pkg, ignored_cand, class_id, is_ctor)) = agreed else { return };
            if pkg.trim().is_empty() || !text.starts_with(&pkg) || self.is_ignored(&ignored_cand) {
                return;
            }
            let target = match &class_id {
                Some(cid) => Target::Class(cid.clone()),
                None if is_ctor => Target::Class(ignored_cand.clone()),
                None => Target::Callable {
                    owner_pkg: pkg.clone(),
                    name: cands[0].sig.name.to_string(),
                },
            };
            if has_name_collision(cx, n, &target) {
                return;
            }
            if class_id.is_some() {
                out.node(f, recv, format!("Fully qualified class reference '{}' can be replaced with an import.", f.text_str(recv)));
            } else {
                let kind = if is_ctor { "class reference" } else { "function call" };
                out.node(f, n, format!("Fully qualified {kind} '{}.{callee_or_selector}' can be replaced with an import.", f.text_str(recv)));
            }
        } else {
            // `K::NameRef` selector: Java static field, companion/object property, or top-level property.
            let sel_name = crate::sem::name_str(f.text(sel));
            match cx.qualifier(recv) {
                Qual::Class(c) => {
                    let Some(cls) = cx.class(&c) else { return };
                    let (pkg, class_id, ignored_cand) = match cls {
                        Cls::Lib(l) if l.origin == cp::Origin::Java => {
                            if !l.members.iter().any(|m| m.kind == cp::CallableKind::JavaField && m.flags & cp::callable_flags::STATIC != 0 && &*m.name == sel_name) {
                                return;
                            }
                            let Some(pkg) = class_package(cx, &c) else { return };
                            (pkg, c.to_string(), c.to_string())
                        }
                        _ => {
                            let obj_ty = cx.object_type(&c);
                            let Some(obj_fq) = ty::fq_of(&obj_ty) else { return };
                            let (mems, complete) = cx.members(&obj_ty, sel_name);
                            if !complete || !mems.iter().any(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none()) {
                                return;
                            }
                            let Some(pkg) = class_package(cx, obj_fq) else { return };
                            (pkg, obj_fq.to_string(), obj_fq.to_string())
                        }
                    };
                    if pkg.trim().is_empty() || !text.starts_with(&pkg) || self.is_ignored(&ignored_cand) {
                        return;
                    }
                    if has_name_collision(cx, n, &Target::Class(class_id)) {
                        return;
                    }
                    out.node(f, recv, format!("Fully qualified class reference '{}' can be replaced with an import.", f.text_str(recv)));
                }
                Qual::Package(p) => {
                    if p.trim().is_empty() || !text.starts_with(&p) {
                        return;
                    }
                    let fq = format!("{p}.{sel_name}");
                    if self.is_ignored(&fq) {
                        return;
                    }
                    // Verify it is a top-level property (not a class/object).
                    let has_prop = !cx.w.top_level(&p, sel_name).is_empty()
                        || (cx.w.has_cp && cx.w.cp.callables(&p, sel_name).iter().any(|c| c.kind == cp::CallableKind::Prop && c.receiver.is_none()));
                    if !has_prop {
                        return;
                    }
                    if has_name_collision(cx, n, &Target::Callable { owner_pkg: p, name: sel_name.to_string() }) {
                        return;
                    }
                    out.node(f, n, format!("Fully qualified function call '{}.{callee_or_selector}' can be replaced with an import.", f.text_str(recv)));
                }
                _ => {}
            }
        }
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        let mut seen = Vec::new();
        for s in cfg.list("ignoredFullyQualifiedNames", &[]) {
            if !seen.contains(&s) {
                seen.push(s);
            }
        }
        self.ignored.clear();
        self.invalid = false;
        for s in seen {
            match compile_fqn_glob(&s) {
                Ok(r) => self.ignored.push(r),
                Err(e) => {
                    cfg.invalid("ignoredFullyQualifiedNames", e);
                    self.invalid = true;
                }
            }
        }
    }

    fn sem_kinds(&self) -> &'static [K] {
        if self.invalid {
            &[]
        } else {
            &[K::UserType, K::ClassLiteral, K::DotQualified]
        }
    }

    fn sem_node(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        let f = cx.f;
        if strict_parent(f, n, K::ImportDirective).is_some()
            || strict_parent(f, n, K::PackageDirective).is_some()
            || strict_parent(f, n, K::StringTemplate).is_some()
        {
            return;
        }
        match f.tree.k(n) {
            K::UserType => self.check_user_type(cx, n, out),
            K::ClassLiteral => self.check_class_literal(cx, n, out),
            K::DotQualified => self.check_dot_qualified(cx, n, out),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::config::Config;
    use crate::engine::Engine;
    use std::path::Path;

    #[test]
    fn options_never_over_report() {
        let Some(classpath) = crate::test_support::classpath_file("unnecessary_fully_qualified_name::options_never_over_report") else { return };
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/types/UnnecessaryFullyQualifiedName");
        let mut cfg = Config::new(dir.clone());
        cfg.only = vec!["UnnecessaryFullyQualifiedName".to_string()];
        cfg.lint_enabled = false;
        cfg.detekt = crate::yaml::parse(&std::fs::read_to_string(dir.join("config-ignored.yml")).unwrap());
        cfg.detekt_defaults = false;
        cfg.read_classpath_file(Path::new(&classpath));
        let expected = crate::oracle::read_detekt(&dir.join("expected-ignored.xml"), &dir).unwrap();
        let engine = Engine::new(cfg);
        let run = engine.run();
        let table = crate::oracle::compare(&run, &expected, &|_| true, false);
        let p = &table["UnnecessaryFullyQualifiedName"];
        assert!(p.both > 0 && p.extra == 0 && p.same_col == p.both && p.same_msg == p.both && p.missed == 0, "ignored: both {} missed {} extra {} {:?}", p.both, p.missed, p.extra, p.extra_examples);
    }
}
