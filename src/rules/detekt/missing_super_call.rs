//! detekt `MissingSuperCall` (potential-bugs).
//!
//! detekt source: detekt-rules-potential-bugs/src/main/kotlin/dev/detekt/rules/potentialbugs/MissingSuperCall.kt
//! Default options: {"mustInvokeSuperAnnotations": ["androidx.annotation.CallSuper", "javax.annotation.OverridingMethodsMustInvokeSuper"]}
//!
//! A rule of the second pass. detekt visits every function with `override`. If one of the
//! functions it overrides (directly or further up) carries one of the annotations, the first such
//! gives a function id: the class it is declared in and its name. The function is reported unless
//! some qualified expression anywhere inside it (`super.f()`, `other.f()`, in a lambda too) calls
//! a function that is that one, or overrides it (every overload of that name in that class counts).
//!
//! This code knows annotations only where it can read them: the declarations of the project (a
//! library's class files are read for neither). So a function is looked at when a project function
//! it overrides (same name, same parameter types and receiver, all of them known) carries one of
//! the annotations, as it is written (its name resolved from the declaring file). And a qualified
//! call counts as the call needed when it is by that name and may mean a function of that class or
//! of one of its subtypes, or cannot be resolved: the function is reported only when every such call
//! certainly means something else.

use crate::rules::prelude::*;
use crate::sem::stub::{flag, DeclId};
use crate::sem::ty::{self, Ty};
use crate::sem::{Sem, SigKind};

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "MissingSuperCall",
    origin: Origin::Detekt,
    set: "potential-bugs",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub struct Rule {
    annotations: Vec<String>,
}

impl Default for Rule {
    fn default() -> Rule {
        Rule { annotations: vec!["androidx.annotation.CallSuper".to_string(), "javax.annotation.OverridingMethodsMustInvokeSuper".to_string()] }
    }
}

const MESSAGE: &str = "Overriding method is missing a call to overridden super method.";

fn unquote(b: &[u8]) -> &[u8] {
    b.strip_prefix(b"`").and_then(|b| b.strip_suffix(b"`")).unwrap_or(b)
}

/// Whether the project function `id` carries one of the annotations: `None` where its file
/// cannot be read.
fn is_annotated(cx: &mut Sem, id: DeclId, wanted: &[String]) -> Option<bool> {
    let fsd = &cx.w.files[id.0 as usize];
    let node = fsd.decls[id.1 as usize].node;
    // The names of its annotations, as written.
    let mut written: Vec<String> = Vec::new();
    let collect = |f: &KtFile, written: &mut Vec<String>| {
        if let Some(list) = f.tree.child(node, K::ModifierList) {
            for a in f.tree.children(list).filter(|&a| f.tree.k(a) == K::AnnotationEntry) {
                if let Some(t) = f.tree.child(a, K::TypeReference) {
                    written.push(String::from_utf8_lossy(f.text(t)).to_string());
                }
            }
        }
    };
    if fsd.file == cx.fs.file {
        collect(cx.f, &mut written);
    } else {
        if fsd.src.is_empty() {
            return None;
        }
        let ok = cx.w.with_file(id.0, cx.fs.file, cx.f, |f| {
            if node >= f.tree.len() as u32 || f.tree.k(node) != K::Fun {
                return false;
            }
            collect(f, &mut written);
            true
        });
        if !ok {
            return None;
        }
    }
    if written.is_empty() {
        return Some(false);
    }
    let ctx = cx.decl_ctx(id, false);
    for w in written {
        let t = cx.resolve_text(&w, &ctx);
        match ty::fq_of(&t) {
            Some(fq) if wanted.iter().any(|a| a == fq) => return Some(true),
            Some(_) => {}
            // An annotation that does not resolve may be one of them.
            None => {
                let simple = w.rsplit('.').next().unwrap_or(&w);
                if wanted.iter().any(|a| a.rsplit('.').next() == Some(simple)) {
                    return None;
                }
            }
        }
    }
    Some(false)
}

/// The parameter types of the overriding function, if all are known and none is a type parameter.
fn own_params(cx: &mut Sem, fun: u32) -> Option<Vec<Ty>> {
    let f = cx.f;
    let mut out = Vec::new();
    for p in value_params(f, fun) {
        let t = cx.type_of_ref(f.tree.child(p, K::TypeReference)?);
        if !matches!(t, Ty::Class { .. }) {
            return None;
        }
        out.push(t);
    }
    Some(out)
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.annotations = cfg.list("mustInvokeSuperAnnotations", &["androidx.annotation.CallSuper", "javax.annotation.OverridingMethodsMustInvokeSuper"]);
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Fun]
    }

    fn sem_node(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        let f = cx.f;
        if !is_override(f, n) || receiver_type(f, n).is_some() {
            return;
        }
        let Some(name_node) = f.name_node(n) else { return };
        let name = String::from_utf8_lossy(unquote(f.text(name_node))).to_string();
        let Some(class) = f.tree.parent_of(n).filter(|&b| f.tree.k(b) == K::ClassBody).and_then(|b| f.tree.parent_of(b)) else { return };
        let Some(params) = own_params(cx, n) else { return };
        let (supers, _) = cx.node_supers(class);
        // The first overridden function that carries one of the annotations.
        let mut found: Option<Box<str>> = None;
        'supers: for sup in &supers {
            let (mems, _) = cx.members(sup, &name);
            for m in mems {
                if m.sig.kind != SigKind::Fun || m.sig.recv.is_some() || m.sig.flags & flag::STATIC != 0 || m.sig.params.len() != params.len() {
                    continue;
                }
                let same = m.sig.params.iter().zip(&params).all(|(p, q)| ty::subst(&p.ty, &m.env) == *q);
                if !same {
                    continue;
                }
                let Some(id) = m.sig.decl else { continue };
                match is_annotated(cx, id, &self.annotations) {
                    Some(true) => {
                        found = Some(m.sig.owner.clone());
                        break 'supers;
                    }
                    Some(false) => {}
                    // An annotation it cannot read: the function may be the one.
                    None => return,
                }
            }
        }
        let Some(owner) = found else { return };
        // Any call inside, qualified, that may be one of that function.
        for q in n + 1..f.tree.end[n as usize] {
            if !matches!(f.tree.k(q), K::DotQualified | K::SafeQualified) {
                continue;
            }
            let Some(sel) = f.tree.children(q).nth(1).filter(|&s| f.tree.k(s) == K::Call) else { continue };
            if callee_name(f, sel).map(unquote) != Some(name.as_bytes()) {
                continue;
            }
            let Ok(cands) = cx.call_cands(sel) else { return };
            for c in &cands {
                if c.sig.kind != SigKind::Fun {
                    continue;
                }
                if *c.sig.owner == *owner || !matches!(cx.as_super(&ty::cls(&c.sig.owner), &owner), Err(())) {
                    return;
                }
            }
        }
        out.node(f, n, MESSAGE);
    }
}
