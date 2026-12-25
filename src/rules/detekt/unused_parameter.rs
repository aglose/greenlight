//! detekt `UnusedParameter` (style).
//!
//! detekt source: detekt-rules-style/src/main/kotlin/dev/detekt/rules/style/UnusedParameter.kt
//! Default options: {"allowedNames": "ignored|expected"}
//!
//! A rule of the second pass. detekt resolves every name reference of the file and marks the
//! value parameter it resolves to as used. A parameter is only visible in its own function (a
//! constructor's, in its class's initializers), so here every reference of the file with the
//! parameter's name is asked what it means:
//!
//! - certainly something else (a nearer local of that name, a member, a property after a dot,
//!   the name of an argument): not a use;
//! - the parameter, or "cannot tell": a use, and the parameter is not reported.
//!
//! So a reference this code cannot resolve never produces a finding.

use crate::rules::prelude::*;
use crate::sem::infer::Val;
use crate::sem::{Local, Sem};
use crate::sem::fx::FxMap;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "UnusedParameter",
    origin: Origin::Detekt,
    set: "style",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &["UNUSED_PARAMETER", "unused"],
};

pub struct Rule {
    allowed_names: Option<Regex>,
    alpha5: bool,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { allowed_names: None, alpha5: false };
        r.configure(&RuleConfig::empty());
        r
    }
}

fn unquote(n: &[u8]) -> &[u8] {
    if n.len() >= 2 && n[0] == b'`' && n[n.len() - 1] == b'`' {
        &n[1..n.len() - 1]
    } else {
        n
    }
}

/// `KtNamedFunction.isAllowedToHaveUnusedParameters()`.
fn function_may_have_unused(f: &KtFile, fun: u32) -> bool {
    [Soft::Abstract, Soft::Open, Soft::Override, Soft::Operator, Soft::External, Soft::Expect, Soft::Actual, Soft::Protected].iter().any(|&m| f.has_modifier(fun, m))
        || (f.name(fun) == Some(b"main") && super::throwing_exception_in_main::is_main(f, fun))
}

/// `KtConstructor.isAllowedToHaveUnusedParameters()`: an `actual` constructor, or one of a data,
/// value or inline class (not of an object, which is no `KtClass`).
fn constructor_may_have_unused(f: &KtFile, ctor: u32) -> bool {
    if f.has_modifier(ctor, Soft::Actual) {
        return true;
    }
    let class = match f.tree.parent_of(ctor) {
        Some(p) if f.tree.k(p) == K::ClassBody => f.tree.parent_of(p),
        p => p,
    };
    class.is_some_and(|c| matches!(f.tree.k(c), K::Class | K::EnumEntry) && (f.has_modifier(c, Soft::Data) || f.has_modifier(c, Soft::Value) || f.has_modifier(c, Soft::Inline)))
}

/// The parameters detekt's `ParameterDeclarationVisitor` collects, in the order it meets them.
fn candidates(f: &KtFile, alpha5: bool) -> Vec<u32> {
    let mut out = Vec::new();
    let mut n = 0u32;
    let len = f.tree.len();
    while n < len {
        let skip = match f.tree.k(n) {
            // An interface, an external class, an `expect` class or object: nothing in it.
            K::Class | K::EnumEntry => crate::rules::psi::is_interface(f, n) || f.has_modifier(n, Soft::External) || f.has_modifier(n, Soft::Expect),
            K::ObjectDeclaration => f.has_modifier(n, Soft::Expect),
            // A function that may have unused parameters: nor anything declared in it.
            K::Fun => {
                let allowed = function_may_have_unused(f, n);
                if !allowed {
                    out.extend(value_params(f, n));
                }
                allowed
            }
            // detekt alpha.5 checked constructor parameters in UnusedPrivateProperty, not UnusedParameter.
            K::PrimaryConstructor if !alpha5 => {
                if !constructor_may_have_unused(f, n) {
                    // A `val` or `var` parameter is a property: UnusedPrivateProperty's.
                    out.extend(value_params(f, n).filter(|&p| f.own_token(p, T::Val).is_none() && f.own_token(p, T::Var).is_none()));
                }
                false
            }
            K::SecondaryConstructor if !alpha5 => {
                if !constructor_may_have_unused(f, n) {
                    out.extend(value_params(f, n));
                }
                false
            }
            _ => false,
        };
        n = if skip { f.tree.end[n as usize] } else { n + 1 };
    }
    out
}

/// Under alpha.5, `UnusedParameter` was syntactic per-function: any `NameRef` not under
/// `ValueArgumentName` (including `x.param` or types) or local `val`/`var` with the same name
/// inside the enclosing function marked the parameter used.
fn is_use_alpha5(f: &KtFile, param: u32, name: &[u8]) -> bool {
    let Some(fun) = f.tree.ancestor(param, &[K::Fun]) else { return true };
    let end = f.tree.end[fun as usize];
    for d in (fun + 1)..end {
        match f.tree.k(d) {
            K::Property => {
                // Local property inside `fun`: alpha.5 treats any local property named `name` as using it.
                let parent_kind = f.tree.parent_of(d).map(|p| f.tree.k(p));
                if parent_kind != Some(K::ClassBody) && f.name(d).map(unquote) == Some(name) {
                    return true;
                }
            }
            K::NameRef => {
                if f.tree.parent_of(d).is_none_or(|p| f.tree.k(p) != K::ValueArgumentName) && unquote(f.text(d)) == name {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Whether the reference `r`, which has the parameter's name, is the parameter or may be.
fn is_use(cx: &mut Sem, param: u32, r: u32) -> bool {
    let f = cx.f;
    // A parameter is seen in its function, a constructor's in its class: a name anywhere else
    // is something else, whatever it is.
    let owner = f.tree.ancestor(param, &[K::Fun, K::Class, K::EnumEntry, K::ObjectDeclaration, K::SecondaryConstructor]);
    if owner.is_some_and(|o| r < o || r >= f.tree.end[o as usize]) {
        return false;
    }
    let Some(p) = f.tree.parent_of(r) else { return true };
    let mut callee = false;
    match f.tree.k(p) {
        // A type's name; `f(name = …)`, which names the callee's parameter and reads nothing.
        K::UserType | K::ValueArgumentName => return false,
        // `x.name`, `x?.name`: a member.
        K::DotQualified | K::SafeQualified if f.tree.first_child(p) != Some(r) => return false,
        // `name(…)`, and `x.name(…)` too: a parameter whose type is a function type with a
        // receiver is called that way.
        K::Call if f.tree.first_child(p) == Some(r) => callee = true,
        _ => {}
    }
    match cx.resolve_value(r, f.text(r)) {
        Val::Local(Local::Var(n)) | Val::Local(Local::CtorParam(n)) if n == param => true,
        // `name(…)` with a nearer local of that name: if that one cannot be called, the call
        // goes on outward and may reach the parameter.
        Val::Local(_) if callee => true,
        Val::Unknown(_) => true,
        _ => false,
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.allowed_names = cfg.regex("allowedNames", "ignored|expected");
        self.alpha5 = cfg.detekt_version.is_pre_alpha7();
    }

    fn wants_sem_file(&self) -> bool {
        !self.alpha5
    }

    fn file(&self, f: &KtFile, out: &mut Sink) {
        if !self.alpha5 {
            return;
        }
        let cands: Vec<(u32, &[u8])> = candidates(f, true)
            .into_iter()
            .filter_map(|p| Some((p, unquote(f.name(p)?))))
            .filter(|(_, name)| !self.allowed_names.as_ref().is_some_and(|r| r.matches(&String::from_utf8_lossy(name))))
            .collect();
        for &(param, name) in &cands {
            if !is_use_alpha5(f, param, name) {
                out.name(f, param, format!("Function parameter `{}` is unused.", String::from_utf8_lossy(name)));
            }
        }
    }

    fn sem_file(&self, cx: &mut Sem, out: &mut Sink) {
        if self.alpha5 {
            return;
        }
        let f = cx.f;
        let cands: Vec<(u32, &[u8])> = candidates(f, false)
            .into_iter()
            .filter_map(|p| Some((p, unquote(f.name(p)?))))
            .filter(|(_, name)| !self.allowed_names.as_ref().is_some_and(|r| r.matches(&String::from_utf8_lossy(name))))
            .collect();
        if cands.is_empty() {
            return;
        }
        // Every name reference of the file with a candidate's name.
        let mut refs: FxMap<&[u8], Vec<u32>> = cands.iter().map(|&(_, name)| (name, Vec::new())).collect();
        for n in 0..f.tree.len() {
            if f.tree.k(n) == K::NameRef {
                if let Some(v) = refs.get_mut(unquote(f.text(n))) {
                    v.push(n);
                }
            }
        }
        for &(param, name) in &cands {
            if !refs[name].iter().any(|&r| is_use(cx, param, r)) {
                out.name(f, param, format!("Function parameter `{}` is unused.", String::from_utf8_lossy(name)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::config::Config;
    use crate::engine::Engine;
    use crate::rules::detekt_versions::DetektVersion;

    #[test]
    fn alpha5_skips_ctor_params_and_uses_syntactic_references() {
        let dir = std::env::temp_dir().join(format!("greenlight-unused-param-alpha5-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = r#"
enum class Mode(unusedEnumCtor: Int) { A(1) }

class Holder @Inject constructor(unusedCtor: Int) {
    constructor(a: Int, unusedSecondary: Int) : this(a)

    fun withMemberRef(tag: String, obj: Any, reallyUnused: Int) {
        val local = obj.toString()
        println(obj)
        println(local)
    }

    fun shadowedLocal(tag: String) {
        val tag = 1
        println(tag)
    }
}
"#;
        // Include `obj.tag` where `tag` only appears after dot: alpha.5 treats it as used, alpha.7 does not.
        let src = src.replace("val local = obj.toString()", "val local = obj.tag\n        println(obj)");
        std::fs::write(dir.join("Test.kt"), src).unwrap();

        let run_ver = |ver: DetektVersion, types_enabled: bool| {
            let mut cfg = Config::new(dir.clone());
            cfg.lint_enabled = false;
            cfg.ktlint_enabled = false;
            cfg.only = vec!["UnusedParameter".into()];
            cfg.detekt_version = ver;
            cfg.types_enabled = types_enabled;
            let r = Engine::new(cfg).run();
            r.findings.iter().map(|f| (f.line, f.msg.clone())).collect::<Vec<_>>()
        };

        // Alpha.5 UnusedParameter is syntactic and runs even with `types_enabled = false`.
        let a5 = run_ver(DetektVersion::Alpha5, false);
        assert_eq!(a5, vec![(7, "Function parameter `reallyUnused` is unused.".into())]);

        let a7 = run_ver(DetektVersion::Alpha7, true);
        assert_eq!(
            a7,
            vec![
                (2, "Function parameter `unusedEnumCtor` is unused.".into()),
                (4, "Function parameter `unusedCtor` is unused.".into()),
                (5, "Function parameter `unusedSecondary` is unused.".into()),
                (7, "Function parameter `tag` is unused.".into()),
                (7, "Function parameter `reallyUnused` is unused.".into()),
                (14, "Function parameter `tag` is unused.".into()),
            ]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
