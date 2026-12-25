//! The visitor walk. **Frozen interface (E0); owner: P-psi.** Tables: `gen::VISITORS_V1` /
//! `gen::VISITORS_V2`, generated from `tools/rulesrc/generated/*/visitor-chain.json`.
//!
//! detekt's `Rule` is a `KtTreeVisitorVoid` (1.x: `DetektVisitor`). The walk is Java's virtual
//! dispatch over three things, and only those:
//!
//! 1. `element.accept(visitor)` calls the visitor method of the element's class
//!    (`classes::accept_of`: `KtCallExpression` -> `visitCallExpression`, `KtFile` ->
//!    `visitKtFile`, a leaf -> `visitElement`, a comment -> `visitComment`);
//! 2. a visitor method the rule overrides runs the override (`VisitorHost::call_override`), whose
//!    `super.visitX(e)` runs the default body (`default_visit`); one it does not override runs the
//!    default body directly;
//! 3. a default body calls `VisitorInfo::default` on the same element: another method, again
//!    virtually (so an override of `visitDeclaration` fires under `visitNamedFunction`'s
//!    default), or nothing (2.x `visitContextReceiverList`), down to `visitElement`, whose
//!    `KtTreeVisitorVoid` body is `acceptChildren`: `accept` on every child in document order,
//!    leaves included.
//!
//! An override that never calls `super` therefore prunes the subtree for that rule. A rule's
//! `preVisit`, `visit` (default `root.accept(this)`) and `postVisit` belong to the detekt shim
//! (`detekt::run_rule`, P-detekt).
//!
//! E0 implements the walk over the view as it stands; P-psi proves it (the probe rules of
//! `tools/rulesrc/probe` log every visit; `tests/fixtures/rulesrc/walk/*` replays them) once
//! classes are typed. Hand classes (`PsiCommentImpl`, `LeafPsiElement`, `KDoc*`) get their
//! `accept` from `gen-rust.py`'s hand table.

use super::gen::{OVERRIDABLE_V1, OVERRIDABLE_V2, REACHABLE_V1, REACHABLE_V2, VISITORS_V1, VISITORS_V2};
use super::{PsiId, PsiView};
use crate::rulesrc::allow::Gens;
use crate::rulesrc::spec::ApiGen;
use crate::rulesrc::value::Res;

/// A visitor method: index into the generation's table. Lowering resolves a rule's
/// `override fun visitX` per generation (`by_name`), so the index is the module's generation's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VisitMethod(pub u16);

impl VisitMethod {
    /// `visitElement`: the generator puts it first in both tables.
    pub const ELEMENT: VisitMethod = VisitMethod(0);
}

/// What a default visitor body does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Default {
    /// `visitElement` in `KtTreeVisitorVoid`: `element.acceptChildren(this)`.
    AcceptChildren,
    /// An empty body.
    Nothing,
    /// Calls another visitor method (index) on the same element, virtually.
    Delegate(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisitorInfo {
    /// `visitCallExpression`.
    pub name: &'static str,
    /// The simple name of its parameter's PSI class.
    pub param: &'static str,
    /// The same, as an index into `gen::CLASSES`.
    pub param_class: u16,
    pub default: Default,
    /// Added by the generator by hand (`visitElement`, `visitFile`, `visitComment`...).
    pub hand: bool,
}

/// The table of a generation.
pub fn table(gen: ApiGen) -> &'static [VisitorInfo] {
    match gen {
        ApiGen::V1 => VISITORS_V1,
        ApiGen::V2 => VISITORS_V2,
    }
}

pub fn info(gen: ApiGen, m: VisitMethod) -> &'static VisitorInfo {
    &table(gen)[m.0 as usize]
}

/// Whether a rule can override `m`: `KtVisitorVoid` declares it with one parameter (or it is a
/// `PsiElementVisitor` method). The others (`visitTypeElement`, 2.x
/// `visitStringInterpolationPrefix`, ...) are `KtVisitor` methods that only the two-parameter
/// defaults pass through, so no override runs there and `dispatch` goes to the default body.
pub fn overridable(gen: ApiGen, m: VisitMethod) -> bool {
    let t = match gen {
        ApiGen::V1 => OVERRIDABLE_V1,
        ApiGen::V2 => OVERRIDABLE_V2,
    };
    t.get(m.0 as usize).copied().unwrap_or(false)
}

/// Whether a virtual call of `m` (from `accept` or a default body, both two-argument calls)
/// reaches a rule's override: `KtVisitorVoid` declares the `(T, Void)` bridge. Not so for the
/// methods no rule can override, nor for 1.x `visitContextReceiverList` and `visitImportAlias`
/// (declared, but their overrides never run from a walk: `walk/function_types/*.walk-1.23.8`).
pub fn reachable(gen: ApiGen, m: VisitMethod) -> bool {
    let t = match gen {
        ApiGen::V1 => REACHABLE_V1,
        ApiGen::V2 => REACHABLE_V2,
    };
    t.get(m.0 as usize).copied().unwrap_or(false)
}

/// A visitor method by name: what lowering resolves a rule's `override fun visitX` to. `None`
/// refuses the rule (`RefusalKind::UnknownHook`).
pub fn by_name(gen: ApiGen, name: &str) -> Option<VisitMethod> {
    table(gen).iter().position(|v| v.name == name).map(|i| VisitMethod(i as u16))
}

/// The generations a hook exists in.
pub fn gens(name: &str) -> Option<Gens> {
    match (by_name(ApiGen::V1, name).is_some(), by_name(ApiGen::V2, name).is_some()) {
        (true, true) => Some(Gens::Both),
        (true, false) => Some(Gens::Only(ApiGen::V1)),
        (false, true) => Some(Gens::Only(ApiGen::V2)),
        (false, false) => None,
    }
}

/// What the walker asks of the evaluator (`eval::RuleVisitor` implements it).
pub trait VisitorHost {
    /// Run the rule's override of `m` on `node`, if its class (or a project base class) has one,
    /// and return `true`; return `false` when it does not override `m`.
    fn call_override(&mut self, m: VisitMethod, node: PsiId) -> Res<bool>;
    /// One step of the budget per element visited.
    fn tick(&mut self) -> Res<()>;
    /// Fast pre-check: whether `m` or any visitor method reached from `m` through
    /// `Default::Delegate` has a reachable override. Returning `false` lets `accept` skip the
    /// virtual dispatch chain and walk children directly.
    fn chain_may_override(&self, _m: VisitMethod) -> bool {
        true
    }
}

/// Whether the default delegation chain starting at `m` ends in `Default::AcceptChildren`,
/// cached once per generation so `accept` avoids walking the delegation chain per PSI node.
fn default_accepts_children(gen: ApiGen, m: VisitMethod) -> bool {
    fn build(tbl: &[VisitorInfo]) -> Box<[bool]> {
        (0..tbl.len())
            .map(|i| {
                let mut cur = i;
                loop {
                    match tbl[cur].default {
                        Default::AcceptChildren => return true,
                        Default::Nothing => return false,
                        Default::Delegate(d) => cur = d as usize,
                    }
                }
            })
            .collect()
    }
    static V1: std::sync::OnceLock<Box<[bool]>> = std::sync::OnceLock::new();
    static V2: std::sync::OnceLock<Box<[bool]>> = std::sync::OnceLock::new();
    let cache = match gen {
        ApiGen::V1 => V1.get_or_init(|| build(VISITORS_V1)),
        ApiGen::V2 => V2.get_or_init(|| build(VISITORS_V2)),
    };
    cache[m.0 as usize]
}

fn v2_special_ids() -> (Option<u16>, Option<u16>, Option<VisitMethod>) {
    static SPECIAL: std::sync::OnceLock<(Option<u16>, Option<u16>, Option<VisitMethod>)> = std::sync::OnceLock::new();
    *SPECIAL.get_or_init(|| {
        let ctx_cls = super::classes::by_name("KtContextReceiverList").map(|c| c.0);
        let bin_m = by_name(ApiGen::V2, "visitBinaryExpression").map(|m| m.0);
        let ctx_m = by_name(ApiGen::V2, "visitContextReceiverList");
        (ctx_cls, bin_m, ctx_m)
    })
}

/// The visitor method `node.accept(visitor)` calls.
pub fn accept_method(view: &PsiView, gen: ApiGen, node: PsiId) -> VisitMethod {
    super::classes::accept_of(gen, view.class(node))
}

/// `node.accept(visitor)`.
pub fn accept(view: &PsiView, gen: ApiGen, node: PsiId, host: &mut dyn VisitorHost) -> Res<()> {
    host.tick()?;
    let m = accept_method(view, gen, node);
    let (ctx_cls, bin_m, ctx_m) = if gen == ApiGen::V2 { v2_special_ids() } else { (None, None, None) };
    let is_v2_ctx = gen == ApiGen::V2 && ctx_cls == Some(view.class(node).0);
    let is_v2_bin = gen == ApiGen::V2 && bin_m == Some(m.0);
    if !host.chain_may_override(m) && !is_v2_ctx && !is_v2_bin {
        if let Some(first) = view.first_child(node) {
            if default_accepts_children(gen, m) {
                let mut c = Some(first);
                while let Some(k) = c {
                    accept(view, gen, k, host)?;
                    c = view.next_sibling(k);
                }
            }
        }
        return Ok(());
    }
    dispatch(view, gen, m, node, host)?;
    // 2.x `KtContextReceiverList.accept` is `visitContextParameterList(this, d) ?:
    // visitContextReceiverList(this, d)` (bytecode); a `KtVisitorVoid` returns null, so both run.
    if is_v2_ctx {
        if let Some(cm) = ctx_m {
            dispatch(view, gen, cm, node, host)?;
        }
    }
    Ok(())
}

/// A virtual call of visitor method `m`: the override, or the default body.
pub fn dispatch(view: &PsiView, gen: ApiGen, m: VisitMethod, node: PsiId, host: &mut dyn VisitorHost) -> Res<()> {
    if reachable(gen, m) && host.call_override(m, node)? {
        return Ok(());
    }
    default_visit(view, gen, m, node, host)
}

/// The default body of `m` on `node` (what `super.visitX(node)` runs).
pub fn default_visit(view: &PsiView, gen: ApiGen, m: VisitMethod, node: PsiId, host: &mut dyn VisitorHost) -> Res<()> {
    let info = info(gen, m);
    // 2.x `KtVisitor.visitBinaryExpression`: a string concatenation (`"a" + "b" + x` of string
    // templates only) accepts its templates, white space and `+` directly, without visiting
    // the nested binary expressions or going on to `visitExpression` (bytecode;
    // `walk/real_none_match`).
    if gen == ApiGen::V2 && info.name == "visitBinaryExpression" {
        if let Some(parts) = flatten_string_concatenation(view, node) {
            for p in parts {
                accept(view, gen, p, host)?;
            }
            return Ok(());
        }
    }
    match info.default {
        Default::AcceptChildren => {
            let mut c = view.first_child(node);
            while let Some(k) = c {
                accept(view, gen, k, host)?;
                c = view.next_sibling(k);
            }
            Ok(())
        }
        Default::Nothing => Ok(()),
        Default::Delegate(d) => dispatch(view, gen, VisitMethod(d), node, host),
    }
}

/// `tryFlattenStringConcatenationDescendants` (2.x psiUtil): the parts of a `+` chain whose
/// operands are all string templates, white space and comments included, in document order;
/// `None` when any operand or operator is something else.
pub fn flatten_string_concatenation(view: &PsiView, node: PsiId) -> Option<Vec<PsiId>> {
    let plus = super::tokens::kt("PLUS");
    let op_is_plus = |b: PsiId| {
        view.all_children(b).into_iter().find(|&c| view.class(c).name() == "KtOperationReferenceExpression").and_then(|o| view.first_child(o)).map(|l| view.element_type(l)) == Some(plus)
    };
    if !op_is_plus(node) {
        return None;
    }
    let mut out = Vec::new();
    let mut stack = vec![node];
    while let Some(e) = stack.pop() {
        match view.class(e).name() {
            "KtBinaryExpression" => stack.extend(view.all_children(e)),
            "KtStringTemplateExpression" | "PsiWhiteSpaceImpl" | "PsiCommentImpl" | "KDocImpl" => out.push(e),
            "KtOperationReferenceExpression" => {
                if view.first_child(e).map(|l| view.element_type(l)) != Some(plus) {
                    return None;
                }
                out.push(e);
            }
            _ => return None,
        }
    }
    out.reverse();
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kotlin::{KtFile, KtWorkspace};

    #[test]
    fn hooks_are_found_by_name_in_each_generation() {
        let m = by_name(ApiGen::V2, "visitCallExpression").unwrap();
        assert_eq!(info(ApiGen::V2, m).param, "KtCallExpression");
        assert!(by_name(ApiGen::V2, "visitNoSuchThing").is_none());
        assert_eq!(gens("visitElement"), Some(Gens::Both));
        assert_eq!(gens("visitContextParameterList"), Some(Gens::Only(ApiGen::V2)));
        assert_eq!(by_name(ApiGen::V1, "visitElement"), Some(VisitMethod::ELEMENT));
        assert_eq!(by_name(ApiGen::V2, "visitElement"), Some(VisitMethod::ELEMENT));
        // Every chain ends at visitElement or at an empty body.
        for gen in ApiGen::ALL {
            for (i, _) in table(gen).iter().enumerate() {
                let mut m = i as u16;
                let mut steps = 0;
                while let Default::Delegate(s) = table(gen)[m as usize].default {
                    m = s;
                    steps += 1;
                    assert!(steps < 64);
                }
                let end = &table(gen)[m as usize];
                assert!(end.name == "visitElement" || end.default == Default::Nothing, "{}", end.name);
            }
        }
    }

    struct Count {
        visits: u32,
        prune_root: bool,
    }

    impl VisitorHost for Count {
        fn call_override(&mut self, m: VisitMethod, node: PsiId) -> Res<bool> {
            assert_eq!(m, VisitMethod::ELEMENT, "E0's view types nothing");
            self.visits += 1;
            Ok(self.prune_root && node == 0)
        }

        fn tick(&mut self) -> Res<()> {
            Ok(())
        }
    }

    #[test]
    fn the_walk_visits_every_element_unless_an_override_prunes() {
        let mut ws = KtWorkspace::default();
        let src = b"fun f() = g(1)\n";
        ws.parse(src);
        let f = KtFile::new("F.kt", src, &ws.lexed, &ws.tree);
        let v = PsiView::untyped(&f, ApiGen::V2);
        let mut c = Count { visits: 0, prune_root: false };
        assert!(accept(&v, ApiGen::V2, v.root(), &mut c).is_ok());
        assert_eq!(c.visits, v.len());
        let mut c = Count { visits: 0, prune_root: true };
        assert!(accept(&v, ApiGen::V2, v.root(), &mut c).is_ok());
        assert_eq!(c.visits, 1);
    }
}
