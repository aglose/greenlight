//! lint's `SyntheticAccessorDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/SyntheticAccessorDetector.kt`.
//! Issues:
//! - SyntheticAccessor: Synthetic Accessor (kotlin-semantic, opt-in: `default_active = false`)
//!
//! Reports same-compilation-unit accesses across class boundaries to `private` methods,
//! `private` constructors (excluding `sealed` classes and accesses from unnamed `Companion`
//! objects), and `private` Kotlin properties that have a custom `get()` or `set()` accessor
//! (plain backing-field properties resolve to `PsiField` in Kotlin UAST and are skipped by lint).

use super::types::Typed;
use crate::kotlin::{KtFile, Soft, K, T};
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::{flag, DeclId, DeclKind, NONE};
use crate::sem::{ty, Sig, SigKind};
use std::sync::Arc;

pub const IMPLEMENTED: bool = true;

pub static SYNTHETIC_ACCESSOR: RuleMeta = RuleMeta {
    id: "SyntheticAccessor",
    origin: Origin::Lint,
    set: "Performance",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &["SyntheticAccessorCall", "PrivateMemberAccessBetweenOuterAndInnerClass"],
};

pub static ISSUES: &[&RuleMeta] = &[&SYNTHETIC_ACCESSOR];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::SuperTypeCallEntry, K::NameRef]
    }

    fn sem_node(&self, cx: &mut Typed, node: u32, out: &mut Sink) {
        if cx.is_test_source() {
            return;
        }
        match cx.f.tree.k(node) {
            K::Call => check_call(cx, node, out),
            K::SuperTypeCallEntry => check_supertype_call(cx, node, out),
            K::NameRef => check_name_ref(cx, node, out),
            _ => {}
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
enum ClassRef {
    Named(String),
    LocalNode(u32),
    Facade,
}

struct EnclosingClass {
    class_ref: ClassRef,
    is_unnamed_companion: bool,
}

fn enclosing_class(cx: &mut Typed, node: u32) -> EnclosingClass {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = tree.parent_of(node);
    while let Some(p) = cur {
        match tree.k(p) {
            K::Class | K::ObjectDeclaration => {
                let is_unnamed_companion =
                    f.name(p) == Some(b"Companion") || (psi::is_companion(f, p) && f.name(p).is_none());
                let class_ref = match cx.sem.class_fq_of_node(p) {
                    Some(fq) => ClassRef::Named(fq),
                    None => ClassRef::LocalNode(p),
                };
                return EnclosingClass { class_ref, is_unnamed_companion };
            }
            K::EnumEntry if tree.child(p, K::ClassBody).is_some() => {
                return EnclosingClass {
                    class_ref: ClassRef::LocalNode(p),
                    is_unnamed_companion: false,
                };
            }
            _ => cur = tree.parent_of(p),
        }
    }
    EnclosingClass {
        class_ref: ClassRef::Facade,
        is_unnamed_companion: false,
    }
}

/// The simple name of the class a file's top-level declarations compile to: `FooKt`, or what
/// `@file:JvmName` says.
pub(super) fn facade_simple_name(f: &KtFile) -> String {
    if let Some(list) = f.tree.child(0, K::FileAnnotationList) {
        for a in f.tree.descendants(list).filter(|&n| f.tree.k(n) == K::AnnotationEntry) {
            let name = f.annotation_name(a);
            if name == b"JvmName" {
                if let Some(arg) = f.tree.child(a, K::ValueArgumentList).and_then(|l| psi::value_args(f, a).next().or_else(|| f.tree.children(l).find(|&c| f.tree.k(c) == K::ValueArgument))) {
                    if let Some(expr) = psi::arg_expression(f, arg) {
                        if let Some(bytes) = psi::plain_string(f, expr) {
                            if let Ok(s) = std::str::from_utf8(bytes) {
                                if !s.is_empty() {
                                    return s.to_string();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let file_name = f.path.rsplit('/').next().unwrap_or(f.path);
    let stem = file_name.strip_suffix(".kt").or_else(|| file_name.strip_suffix(".kts")).unwrap_or(file_name);
    let mut out = String::with_capacity(stem.len() + 2);
    let mut chars = stem.chars();
    if let Some(first) = chars.next() {
        // `9lives.kt` is `_9livesKt`.
        if first.is_ascii_digit() {
            out.push('_');
        }
        for uc in first.to_uppercase() {
            out.push(if uc.is_alphanumeric() || uc == '_' { uc } else { '_' });
        }
        for c in chars {
            out.push(if c.is_alphanumeric() || c == '_' { c } else { '_' });
        }
    }
    out.push_str("Kt");
    out
}

fn target_of_sig(cx: &Typed, sig: &Sig) -> Option<(ClassRef, String)> {
    let id = sig.decl?;
    if cx.sem.w.files[id.0 as usize].file != cx.sem.fs.file {
        return None;
    }
    if sig.member {
        let fsd = &cx.sem.w.files[id.0 as usize];
        let parent = fsd.decls[id.1 as usize].parent;
        if parent == NONE {
            return None;
        }
        let pd = &fsd.decls[parent as usize];
        let simple = if pd.fq.is_empty() {
            pd.name.to_string()
        } else {
            pd.fq.rsplit('.').next().unwrap_or(&pd.fq).to_string()
        };
        let cref = if pd.fq.is_empty() {
            ClassRef::LocalNode(pd.node)
        } else {
            ClassRef::Named(pd.fq.to_string())
        };
        Some((cref, simple))
    } else {
        Some((ClassRef::Facade, facade_simple_name(cx.f)))
    }
}

fn call_location_offset(f: &KtFile, call: u32) -> u32 {
    let tree = f.tree;
    let mut cur = call;
    while let Some(p) = tree.parent_of(cur) {
        if matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(cur) {
            cur = p;
        } else {
            break;
        }
    }
    f.span(cur).0
}

fn is_sealed_owner(cx: &Typed, id: DeclId) -> bool {
    let fsd = &cx.sem.w.files[id.0 as usize];
    let d = &fsd.decls[id.1 as usize];
    if d.flags & flag::SEALED != 0 {
        return true;
    }
    if d.parent != NONE && fsd.decls[d.parent as usize].flags & flag::SEALED != 0 {
        return true;
    }
    false
}

fn check_call(cx: &mut Typed, call: u32, out: &mut Sink) {
    let Ok(callees) = cx.callees(call) else {
        return;
    };
    if callees.is_empty() {
        return;
    }
    let first = &callees[0].sig;
    if !callees.iter().all(|c| {
        c.sig.kind == first.kind
            && c.sig.flags & flag::PRIVATE != 0
            && c.sig.owner == first.owner
            && c.sig.name == first.name
            && c.sig.decl == first.decl
    }) {
        return;
    }
    let Some((target_ref, target_simple)) = target_of_sig(cx, first) else {
        return;
    };
    let enc = enclosing_class(cx, call);
    if enc.class_ref == target_ref || enc.is_unnamed_companion {
        return;
    }
    let msg = match first.kind {
        SigKind::Ctor => {
            if first.flags & (flag::STATIC | flag::SEALED) != 0 {
                return;
            }
            if let Some(id) = first.decl {
                if is_sealed_owner(cx, id) {
                    return;
                }
            }
            format!("Access to `private` constructor of class `{target_simple}` requires synthetic accessor")
        }
        SigKind::Fun => {
            format!("Access to `private` method `{}` of class `{target_simple}` requires synthetic accessor", first.name)
        }
        SigKind::Prop => return,
    };
    let off = call_location_offset(cx.f, call);
    out.report(&SYNTHETIC_ACCESSOR, call, off, msg);
}

fn check_supertype_call(cx: &mut Typed, entry: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let Some(ty_ref) = tree.child(entry, K::TypeReference) else {
        return;
    };
    let t = cx.sem.type_of_ref(ty_ref);
    let Some(fq) = ty::fq_of(&t).map(str::to_string) else {
        return;
    };
    let Some(cid) = cx.sem.w.classifier(&fq) else {
        return;
    };
    if cx.sem.w.files[cid.0 as usize].file != cx.sem.fs.file {
        return;
    }
    let ctor_ids: Vec<u32> = cx.sem.w.files[cid.0 as usize].decls[cid.1 as usize]
        .children
        .iter()
        .copied()
        .filter(|&k| cx.sem.w.files[cid.0 as usize].decls[k as usize].kind == DeclKind::Ctor)
        .collect();
    let ctors: Vec<Arc<Sig>> = ctor_ids.into_iter().map(|k| cx.sem.proj_sig((cid.0, k))).collect();
    if ctors.is_empty() {
        return;
    }
    let arg_count = tree
        .child(entry, K::ValueArgumentList)
        .map_or(0, |l| tree.children(l).filter(|&x| tree.k(x) == K::ValueArgument).count());
    let matching: Vec<&Arc<Sig>> = ctors
        .iter()
        .filter(|s| {
            let has_vararg = s.params.iter().any(|p| p.vararg);
            let min_args = s.params.iter().filter(|p| !p.has_default && !p.vararg).count();
            let max_args = if has_vararg { usize::MAX } else { s.params.len() };
            arg_count >= min_args && arg_count <= max_args
        })
        .collect();
    if matching.is_empty() || !matching.iter().all(|s| s.flags & flag::PRIVATE != 0 && s.flags & (flag::STATIC | flag::SEALED) == 0) {
        return;
    }
    let first = matching[0];
    let Some(id) = first.decl else {
        return;
    };
    if is_sealed_owner(cx, id) {
        return;
    }
    let Some((target_ref, target_simple)) = target_of_sig(cx, first) else {
        return;
    };
    let enc = enclosing_class(cx, entry);
    if enc.class_ref == target_ref || enc.is_unnamed_companion {
        return;
    }
    let msg = format!("Access to `private` constructor of class `{target_simple}` requires synthetic accessor");
    out.report(&SYNTHETIC_ACCESSOR, entry, f.span(entry).0, msg);
}

fn check_name_ref(cx: &mut Typed, n: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let Some(p) = tree.parent_of(n) else {
        return;
    };
    // Skip non-value name references, call callees (handled by K::Call), and callable references (`::x`).
    match tree.k(p) {
        K::Call if tree.first_child(p) == Some(n) => return,
        K::UserType
        | K::TypeReference
        | K::ValueArgumentName
        | K::LabelQualifier
        | K::ImportDirective
        | K::PackageDirective
        | K::CallableRef
        | K::TypeConstraint => return,
        _ => {}
    }

    let is_selector = matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(n);
    let prop_sig: Arc<Sig> = if is_selector {
        let Some(recv) = tree.first_child(p).filter(|&r| r != n) else {
            return;
        };
        let t = match cx.sem.qualifier(recv) {
            Qual::Class(c) => cx.sem.object_type(&c),
            Qual::Value => cx.sem.type_of(recv),
            Qual::Package(_) | Qual::Unknown(_) => return,
        };
        if matches!(t, ty::Ty::Unknown) {
            return;
        }
        let prop_name = f.text_str(n).trim_matches('`');
        let (mems, _) = cx.sem.members(&t, prop_name);
        let Some(m) = mems.into_iter().find(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none()) else {
            return;
        };
        m.sig
    } else {
        match cx.sem.resolve_value(n, f.text(n)) {
            Val::Member(m) if m.sig.kind == SigKind::Prop && m.sig.recv.is_none() => m.sig,
            Val::Top(sigs) => {
                let props: Vec<Arc<Sig>> = sigs.into_iter().filter(|s| s.kind == SigKind::Prop && s.recv.is_none()).collect();
                if props.len() != 1 {
                    return;
                }
                props.into_iter().next().unwrap()
            }
            _ => return,
        }
    };

    if prop_sig.flags & flag::PRIVATE == 0 || prop_sig.flags & flag::CONST != 0 {
        return;
    }
    let Some(id) = prop_sig.decl else {
        return;
    };
    if cx.sem.w.files[id.0 as usize].file != cx.sem.fs.file {
        return;
    }
    let prop_node = cx.sem.w.decl(id).node;
    if prop_node >= tree.len() || tree.k(prop_node) != K::Property {
        return;
    }

    let (has_get, has_set) = property_custom_accessors(f, prop_node);
    if !has_get && !has_set {
        // Backing-field-only Kotlin property resolves to PsiField and is skipped by SyntheticAccessorDetector.
        return;
    }

    let expr = if is_selector { p } else { n };
    let is_assign_write = is_plain_assignment_lhs(f, expr);
    let jvm_method = if is_assign_write {
        if !has_set {
            return;
        }
        setter_jvm_name(&prop_sig.name)
    } else if has_get {
        getter_jvm_name(&prop_sig.name)
    } else {
        // Property has only a custom `set()`: UAST resolves even reads to `set<Prop>`.
        setter_jvm_name(&prop_sig.name)
    };

    let Some((target_ref, target_simple)) = target_of_sig(cx, &prop_sig) else {
        return;
    };
    let enc = enclosing_class(cx, n);
    if enc.class_ref == target_ref {
        return;
    }

    let msg = format!("Access to `private` method `{jvm_method}` of class `{target_simple}` requires synthetic accessor");
    out.report(&SYNTHETIC_ACCESSOR, n, f.span(n).0, msg);
}

fn property_custom_accessors(f: &KtFile, prop_node: u32) -> (bool, bool) {
    let mut has_get = false;
    let mut has_set = false;
    for acc in f.tree.children(prop_node).filter(|&c| f.tree.k(c) == K::PropertyAccessor) {
        let mut t = f.tree.tok_start[acc as usize];
        if let Some(m) = f.tree.child(acc, K::ModifierList) {
            t = f.tree.tok_end[m as usize];
        }
        if t < f.tree.tok_end[acc as usize] {
            match f.tok(t).soft() {
                Soft::Get => has_get = true,
                Soft::Set => has_set = true,
                _ => {}
            }
        }
    }
    (has_get, has_set)
}

fn is_plain_assignment_lhs(f: &KtFile, mut expr: u32) -> bool {
    while let Some(p) = f.tree.parent_of(expr) {
        if f.tree.k(p) == K::Parenthesized {
            expr = p;
            continue;
        }
        return f.tree.k(p) == K::Binary && f.tree.first_child(p) == Some(expr) && f.op_kind(p) == T::Eq;
    }
    false
}

fn getter_jvm_name(prop: &str) -> String {
    let bytes = prop.as_bytes();
    if bytes.len() >= 3 && &bytes[..2] == b"is" && bytes[2].is_ascii_uppercase() {
        return prop.to_string();
    }
    let mut chars = prop.chars();
    match chars.next() {
        None => "get".to_string(),
        Some(c) => {
            let mut s = String::with_capacity(3 + prop.len());
            s.push_str("get");
            for uc in c.to_uppercase() {
                s.push(uc);
            }
            s.push_str(chars.as_str());
            s
        }
    }
}

fn setter_jvm_name(prop: &str) -> String {
    let bytes = prop.as_bytes();
    let rest = if bytes.len() >= 3 && &bytes[..2] == b"is" && bytes[2].is_ascii_uppercase() {
        &prop[2..]
    } else {
        prop
    };
    let mut chars = rest.chars();
    match chars.next() {
        None => "set".to_string(),
        Some(c) => {
            let mut s = String::with_capacity(3 + rest.len());
            s.push_str("set");
            for uc in c.to_uppercase() {
                s.push(uc);
            }
            s.push_str(chars.as_str());
            s
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SYNTHETIC_ACCESSOR;
    use crate::config::Config;
    use crate::engine::Engine;
    use std::path::PathBuf;

    #[test]
    fn synthetic_accessor_is_opt_in_by_default() {
        assert!(!SYNTHETIC_ACCESSOR.default_active);
        let dir = std::env::temp_dir().join(format!("greenlight-syn-acc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/pkg")).unwrap();
        std::fs::write(dir.join("AndroidManifest.xml"), "<manifest package=\"pkg\"/>\n").unwrap();
        std::fs::write(
            dir.join("src/pkg/A.kt"),
            "package pkg\nclass A {\n    private fun f() {}\n    inner class B { fun g() { f() } }\n}\n",
        )
        .unwrap();

        let mut default_cfg = Config::new(dir.clone());
        default_cfg.detekt_enabled = false;
        let engine_off = Engine::new(default_cfg);
        assert!(!engine_off.metas.iter().zip(&engine_off.states).any(|(m, s)| m.id == "SyntheticAccessor" && s.active));
        let run_off = engine_off.run();
        assert!(run_off.findings.iter().all(|f| run_off.metas[f.rule as usize].id != "SyntheticAccessor"));

        std::fs::write(dir.join("greenlight.toml"), "[lint]\nenable = [\"SyntheticAccessor\"]\n").unwrap();
        let mut enabled_cfg = Config::load(dir.clone(), &dir.join("greenlight.toml")).unwrap();
        enabled_cfg.detekt_enabled = false;
        if let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") {
            enabled_cfg.read_classpath_file(&PathBuf::from(cp));
        }
        let engine_on = Engine::new(enabled_cfg);
        assert!(engine_on.metas.iter().zip(&engine_on.states).any(|(m, s)| m.id == "SyntheticAccessor" && s.active));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
