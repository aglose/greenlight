//! detekt `UnusedPrivateProperty` (style).
//!
//! detekt source: detekt-rules-style/src/main/kotlin/dev/detekt/rules/style/UnusedPrivateProperty.kt
//! Default options: {"allowedNames": "ignored|expected|serialVersionUID"}
//!
//! A rule of the second pass. detekt resolves every name reference of the file and marks the
//! private property (or `val`/`var` constructor parameter) it resolves to as used. A private
//! declaration is only visible in its file, so here every reference of the file with the
//! property's name is classified instead:
//!
//! - it certainly means something else (a local of that name, a member of another type): nothing;
//! - it means the constructor parameter inside a property initializer of the same class
//!   (detekt's `isInPropertyInitializer`): the property is "only used as constructor parameter";
//! - anything else, including "cannot tell", counts as a use, and the property is not reported.
//!
//! So a reference this code cannot resolve never produces a finding.

use crate::rules::prelude::*;
use crate::sem::infer::{Qual, Val};
use crate::sem::ty::Ty;
use crate::sem::{Local, Sem};
use crate::sem::fx::FxMap;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "UnusedPrivateProperty",
    origin: Origin::Detekt,
    set: "style",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &["unused"],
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Use {
    /// Certainly not this property.
    No,
    /// The constructor parameter, in a property initializer of the same class.
    Init,
    /// A use of the property, or possibly one.
    Yes,
}

/// A candidate: a private property or constructor property. (VarCouldBeVal asks the same of
/// local variables and of the properties of object literals.)
pub(crate) struct Cand {
    pub node: u32,
    /// The class, object or enum entry it is a member of; `None` for a top-level property or a
    /// local variable.
    pub owner: Option<u32>,
    /// An extension property: any qualified reference may mean it.
    pub extension: bool,
    /// Private in `owner`: a name outside the owner is something else.
    pub scoped: bool,
    /// A local variable: only a plain name means it.
    pub local: bool,
}

fn unquote(n: &[u8]) -> &[u8] {
    if n.len() >= 2 && n[0] == b'`' && n[n.len() - 1] == b'`' {
        &n[1..n.len() - 1]
    } else {
        n
    }
}

fn is_class_like(k: K) -> bool {
    matches!(k, K::Class | K::ObjectDeclaration | K::EnumEntry)
}

/// The class whose body (or primary constructor) declares `decl` directly.
pub(crate) fn owner_of(f: &KtFile, decl: u32) -> Option<u32> {
    let p = f.tree.parent_of(decl)?;
    match f.tree.k(p) {
        K::ClassBody => f.tree.parent_of(p).filter(|&c| is_class_like(f.tree.k(c))),
        K::ValueParameterList => {
            let pc = f.tree.parent_of(p)?;
            if f.tree.k(pc) == K::PrimaryConstructor {
                f.tree.parent_of(pc)
            } else {
                None
            }
        }
        _ => None,
    }
}

impl Cand {
    /// detekt's `isInPropertyInitializer`: the reference is not an explicit `x.name` or `::name`,
    /// and sits in the initializer of a member property of the parameter's own class.
    fn in_property_initializer(f: &KtFile, r: u32, class: u32) -> bool {
        if let Some(p) = f.tree.parent_of(r) {
            match f.tree.k(p) {
                K::CallableRef => return false,
                K::DotQualified | K::SafeQualified if f.tree.first_child(p) != Some(r) => return false,
                _ => {}
            }
        }
        let mut cur = f.tree.ancestor(r, &[K::Property]);
        while let Some(prop) = cur {
            if owner_of(f, prop) == Some(class) {
                if let Some(init) = initializer(f, prop) {
                    if init <= r && r < f.tree.end[init as usize] {
                        return true;
                    }
                }
            }
            cur = f.tree.ancestor(prop, &[K::Property]);
        }
        false
    }

    /// The receiver written before a name: `recv` in `recv.name`, `recv::name`, `recv.name(…)`.
    fn explicit_receiver(cx: &Sem, r: u32, parent: u32) -> Option<u32> {
        let f = cx.f;
        match f.tree.k(parent) {
            K::Call if f.tree.first_child(parent) == Some(r) => cx.call_receiver(parent),
            K::DotQualified | K::SafeQualified | K::CallableRef => f.tree.first_child(parent).filter(|&c| c != r),
            _ => None,
        }
    }

    /// Whether a value of type `t` can be an instance of the class `class` of this file.
    fn may_be_instance(cx: &mut Sem, t: &Ty, class: u32) -> bool {
        let Some(fq) = cx.class_fq_of_node(class) else {
            // A local or anonymous class: a value of a named type is not one, statically.
            return !matches!(t, Ty::Class { .. });
        };
        match t {
            Ty::Class { .. } => cx.as_super(t, &fq).is_ok(),
            _ => true,
        }
    }

    /// What the name reference `r`, which has the candidate's name, has to do with it.
    pub(crate) fn classify(&self, cx: &mut Sem, r: u32) -> Use {
        let c = self;
        let f = cx.f;
        let name = f.text(r);
        let Some(p) = f.tree.parent_of(r) else { return Use::Yes };
        // A class's private member is seen inside the class only (a companion object's, inside
        // the class it is the companion of): a name outside is something else.
        if let (Some(owner), true) = (c.owner, c.scoped) {
            let mut scope = owner;
            while f.tree.k(scope) == K::ObjectDeclaration && crate::rules::psi::is_companion(f, scope) {
                match f.tree.ancestor(scope, &[K::Class, K::ObjectDeclaration, K::EnumEntry]) {
                    Some(outer) => scope = outer,
                    None => break,
                }
            }
            if !f.tree.descendants(scope).contains(&r) {
                return Use::No;
            }
        }
        match f.tree.k(p) {
            // A type's name.
            K::UserType => return Use::No,
            // `f(name = …)`: the parameter `name` of what is called. detekt does not count it as a
            // use, of the constructor's own property either (`Foo(size = 3)` leaves `size` unused).
            K::ValueArgumentName => return Use::No,
            K::DotQualified | K::SafeQualified | K::CallableRef | K::Call if Self::explicit_receiver(cx, r, p).is_some() => {
                // `recv.name`, `recv::name`, `recv.name(…)`.
                let Some(recv) = Self::explicit_receiver(cx, r, p) else { return Use::Yes };
                if c.extension {
                    return Use::Yes;
                }
                if c.local {
                    return Use::No;
                }
                let Some(class) = c.owner else {
                    // A top-level property: `pkg.name` only.
                    return match cx.qualifier(recv) {
                        Qual::Value | Qual::Class(_) => Use::No,
                        Qual::Package(pkg) if *pkg != *cx.fs.package => Use::No,
                        _ => Use::Yes,
                    };
                };
                if f.tree.k(recv) == K::This {
                    let t = cx.this_type(recv);
                    return if matches!(t, Ty::Unknown) || Self::may_be_instance(cx, &t, class) { Use::Yes } else { Use::No };
                }
                return match cx.qualifier(recv) {
                    Qual::Package(_) => Use::No,
                    Qual::Unknown(_) => Use::Yes,
                    Qual::Class(q) => {
                        // `Obj.name`, `Outer.name` for a companion's property.
                        match cx.class_fq_of_node(class) {
                            Some(fq) if fq == *q || fq.starts_with(&format!("{q}.")) => Use::Yes,
                            Some(_) => Use::No,
                            None => Use::No,
                        }
                    }
                    Qual::Value => {
                        let t = cx.type_of(recv);
                        if matches!(t, Ty::Unknown) || Self::may_be_instance(cx, &t, class) {
                            Use::Yes
                        } else {
                            Use::No
                        }
                    }
                };
            }
            _ => {}
        }
        // A plain name.
        let param = f.tree.k(c.node) == K::ValueParameter;
        let used = || if param && Self::in_property_initializer(f, r, c.owner.unwrap_or(0)) { Use::Init } else { Use::Yes };
        match cx.resolve_value(r, name) {
            Val::Local(Local::CtorParam(n)) if n == c.node => used(),
            Val::Local(Local::Var(n)) | Val::Local(Local::CtorParam(n)) => {
                if n == c.node {
                    Use::Yes
                } else {
                    Use::No
                }
            }
            Val::Local(_) => Use::No,
            Val::Member(m) => match cx.node_of_sig(&m.sig) {
                // (`run { text }` in an initializer: the parameter's class is its receiver.)
                Some(n) if n == c.node => used(),
                // A member the stubs do not place (another file's, a library's) is not this one.
                _ => Use::No,
            },
            Val::NodeMember(n) => {
                if n == c.node {
                    Use::Yes
                } else {
                    Use::No
                }
            }
            Val::Top(sigs) => {
                if sigs.iter().any(|s| cx.node_of_sig(s) == Some(c.node)) {
                    Use::Yes
                } else {
                    Use::No
                }
            }
            Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) => Use::No,
            Val::Unknown(_) => Use::Yes,
        }
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.allowed_names = cfg.regex("allowedNames", "ignored|expected|serialVersionUID");
        self.alpha5 = cfg.detekt_version == crate::rules::detekt_versions::DetektVersion::Alpha5;
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Sem, out: &mut Sink) {
        let f = cx.f;
        let is_expect_or_special = |class: u32| -> bool {
            let mut expect = false;
            let mut c = Some(class);
            while let Some(x) = c {
                if is_class_like(f.tree.k(x)) && f.has_modifier(x, Soft::Expect) {
                    expect = true;
                }
                c = f.tree.parent_of(x);
            }
            expect || f.has_modifier(class, Soft::Data) || f.has_modifier(class, Soft::Value) || f.has_modifier(class, Soft::Inline)
        };

        // (Cand, is_ctor_param)
        let mut cands: Vec<(Cand, bool)> = Vec::new();
        for n in 0..f.tree.len() {
            match f.tree.k(n) {
                K::Property if f.has_modifier(n, Soft::Private) => {
                    let top = f.tree.parent_of(n) == Some(0);
                    let owner = owner_of(f, n);
                    if !top && owner.is_none() {
                        // Neither a member nor top level (invalid code).
                        continue;
                    }
                    let extension = crate::sem::stub::receiver_and_type(f, n).0.is_some();
                    cands.push((Cand { node: n, owner, extension, scoped: true, local: false }, false));
                }
                K::ValueParameter => {
                    let is_prop = f.own_token(n, T::Val).is_some() || f.own_token(n, T::Var).is_some();
                    if let Some(class) = owner_of(f, n) {
                        if is_expect_or_special(class) {
                            continue;
                        }
                        if is_prop {
                            if f.has_modifier(n, Soft::Private) {
                                cands.push((Cand { node: n, owner: Some(class), extension: false, scoped: true, local: false }, false));
                            }
                        } else if self.alpha5 {
                            cands.push((Cand { node: n, owner: Some(class), extension: false, scoped: true, local: true }, true));
                        }
                    } else if self.alpha5 {
                        // Under alpha.5, secondary constructor parameters are checked here as well.
                        if let Some(sec_ctor) = f.tree.parent_of(n).filter(|&l| f.tree.k(l) == K::ValueParameterList).and_then(|l| f.tree.parent_of(l)).filter(|&s| f.tree.k(s) == K::SecondaryConstructor) {
                            if f.has_modifier(sec_ctor, Soft::Actual) {
                                continue;
                            }
                            let class = f.tree.parent_of(sec_ctor).and_then(|p| if f.tree.k(p) == K::ClassBody { f.tree.parent_of(p) } else { Some(p) });
                            if class.is_some_and(is_expect_or_special) {
                                continue;
                            }
                            cands.push((Cand { node: n, owner: Some(sec_ctor), extension: false, scoped: true, local: true }, true));
                        }
                    }
                }
                _ => {}
            }
        }
        if cands.is_empty() {
            return;
        }
        // Every name reference of the file with a candidate's name.
        let mut refs: FxMap<&[u8], Vec<u32>> = FxMap::default();
        for (c, _) in &cands {
            if let Some(n) = f.name(c.node) {
                refs.entry(unquote(n)).or_default();
            }
        }
        for n in 0..f.tree.len() {
            if f.tree.k(n) == K::NameRef {
                if let Some(v) = refs.get_mut(unquote(f.text(n))) {
                    v.push(n);
                }
            }
        }
        for (c, is_ctor_param) in &cands {
            let Some(name) = f.name(c.node).map(unquote) else { continue };
            let name_str = String::from_utf8_lossy(name);
            if self.allowed_names.as_ref().is_some_and(|r| r.matches(&name_str)) {
                continue;
            }
            // Inside an `actual` class detekt counts a name it cannot resolve as a use of the
            // class's private property of that name. Which names it fails on is not known here:
            // any mention of the name inside such a class is taken as a use.
            let mut actual_use = false;
            let mut x = c.owner;
            while let Some(o) = x {
                if is_class_like(f.tree.k(o)) && f.has_modifier(o, Soft::Actual) && refs[name].iter().any(|&r| f.tree.descendants(o).contains(&r)) {
                    actual_use = true;
                }
                x = f.tree.parent_of(o);
            }
            if actual_use {
                continue;
            }
            let mut used = false;
            let mut init = false;
            for &r in &refs[name] {
                match c.classify(cx, r) {
                    Use::Yes => {
                        used = true;
                        break;
                    }
                    Use::Init => {
                        if self.alpha5 {
                            used = true;
                            break;
                        }
                        init = true;
                    }
                    Use::No => {}
                }
            }
            if used {
                continue;
            }
            if *is_ctor_param {
                out.name(f, c.node, format!("Constructor parameter `{name_str}` is unused."));
            } else if init {
                let kw = f.own_token(c.node, T::Val).or_else(|| f.own_token(c.node, T::Var));
                if let Some(kw) = kw {
                    out.tok(f, c.node, kw, format!("Private property `{name_str}` is only used as constructor parameter."));
                }
            } else if c.owner.is_some() {
                out.name(f, c.node, format!("Private property `{name_str}` is unused."));
            } else {
                out.name(f, c.node, format!("Private top level property `{name_str}` is unused."));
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
    fn alpha5_suppresses_only_used_as_ctor_param_and_checks_ctor_params() {
        let dir = std::env::temp_dir().join(format!("greenlight-unused-prop-alpha5-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = r#"package a

class Observer(val onEvent: () -> Unit)

class Service(
    private val first: Runnable,
    private val second: Runnable,
    unusedParam: Int,
) {
    private val observer = Observer(onEvent = { first.run() })
    private val eager = second.hashCode()

    fun start() = observer.onEvent()
}
"#;
        std::fs::write(dir.join("Service.kt"), src).unwrap();

        let run_ver = |ver: DetektVersion| {
            let mut cfg = Config::new(dir.clone());
            cfg.lint_enabled = false;
            cfg.ktlint_enabled = false;
            cfg.only = vec!["UnusedPrivateProperty".into()];
            cfg.detekt_version = ver;
            let r = Engine::new(cfg).run();
            r.findings.iter().map(|f| (f.line, f.msg.clone())).collect::<Vec<_>>()
        };

        let a5 = run_ver(DetektVersion::Alpha5);
        assert_eq!(
            a5,
            vec![
                (8, "Constructor parameter `unusedParam` is unused.".into()),
                (11, "Private property `eager` is unused.".into()),
            ]
        );

        let a7 = run_ver(DetektVersion::Alpha7);
        assert_eq!(
            a7,
            vec![
                (6, "Private property `first` is only used as constructor parameter.".into()),
                (7, "Private property `second` is only used as constructor parameter.".into()),
                (11, "Private property `eager` is unused.".into()),
            ]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
