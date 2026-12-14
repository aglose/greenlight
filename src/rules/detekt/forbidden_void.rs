//! detekt `ForbiddenVoid` (style).
//!
//! detekt source: detekt-rules-style/src/main/kotlin/dev/detekt/rules/style/ForbiddenVoid.kt
//! Default options: {"ignoreOverridden": false, "ignoreUsageInGenerics": false}
//!
//! A rule of the second pass. detekt visits every type reference and reports the ones whose type
//! is `java.lang.Void`. Both options are syntactic: no supertype is looked at to decide what is
//! overridden, only the `override` modifier of the nearest function.
//!
//! Three things the real tool does, each seen in its reports, not in its source:
//!
//! - It goes into a type reference only when that reference's own type is a class: nothing inside
//!   an unresolved type, a type parameter or a type with the wrong number of arguments is seen.
//! - The type arguments of a call that means a Java declaration (a constructor, a static or
//!   instance method, a SAM constructor) have no type for it, nor has anything inside them. A
//!   typealias of a Java class is not such a call.
//! - A `vararg` parameter's type reference means the array, so `vararg x: Void` is not reported.
//!
//! The resolver does not look in every place the compiler does for a nearer `Void`: a local class,
//! the companion object of a class around, the supertypes of a local or anonymous class. Those are
//! looked at here, and where one may declare the name, the rule says nothing.

use crate::classpath as cp;
use crate::rules::prelude::*;
use crate::sem::ty::{self, Ty};
use crate::sem::{Cls, Ctx, Sem};
use std::collections::HashMap;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "ForbiddenVoid",
    origin: Origin::Detekt,
    set: "style",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

#[derive(Default)]
pub struct Rule {
    ignore_overridden: bool,
    ignore_usage_in_generics: bool,
}

const VOID: &str = "java.lang.Void";

fn unquote(n: &str) -> &str {
    n.trim_matches('`')
}

/// What a `TypeReference` is written as, behind its `?`s and parentheses.
enum Written {
    /// A name: its `UserType`.
    Name(u32),
    Function,
    /// `dynamic`, `T & Any`, or nothing that was parsed.
    Other,
}

fn written(f: &KtFile, type_ref: u32) -> Written {
    let mut n = type_ref;
    loop {
        let Some(c) = f.tree.children(n).find(|&c| !matches!(f.tree.k(c), K::ModifierList)) else { return Written::Other };
        match f.tree.k(c) {
            K::NullableType => n = c,
            K::UserType => return Written::Name(c),
            K::FunctionType => return Written::Function,
            _ => return Written::Other,
        }
    }
}

/// The names of a `UserType`, outermost first, and how many type arguments the last one has.
/// `None` when a qualifier has arguments of its own (`Outer<A>.Inner`), or the name is not read.
fn name_of<'a>(f: &KtFile<'a>, user: u32) -> Option<(Vec<&'a str>, usize)> {
    let mut names = Vec::new();
    let mut args = 0;
    let mut u = Some(user);
    while let Some(n) = u {
        if let Some(list) = f.tree.child(n, K::TypeArgumentList) {
            if n != user {
                return None;
            }
            args = f.tree.children(list).filter(|&c| f.tree.k(c) == K::TypeProjection).count();
        }
        names.push(f.text_str(f.tree.child(n, K::NameRef)?));
        u = f.tree.child(n, K::UserType);
    }
    names.reverse();
    Some((names, args))
}

/// The classes, objects and typealiases declared inside a block, by name: `(name, node)`.
fn local_classifiers<'a>(f: &KtFile<'a>) -> Vec<(&'a str, u32)> {
    (0..f.tree.len())
        .filter(|&n| matches!(f.tree.k(n), K::Class | K::ObjectDeclaration | K::TypeAlias))
        .filter(|&n| f.tree.parent_of(n).is_some_and(|p| !matches!(f.tree.k(p), K::File | K::ClassBody | K::ObjectLiteral)))
        .filter_map(|n| Some((unquote(std::str::from_utf8(f.name(n)?).ok()?), n)))
        .collect()
}

/// Whether the body of a class-like node declares a classifier or typealias called `name`.
fn declares(f: &KtFile, class: u32, name: &str) -> bool {
    f.tree.child(class, K::ClassBody).is_some_and(|body| f.tree.children(body).any(|m| matches!(f.tree.k(m), K::Class | K::ObjectDeclaration | K::TypeAlias) && f.name(m).is_some_and(|n| n.strip_prefix(b"`").and_then(|n| n.strip_suffix(b"`")).unwrap_or(n) == name.as_bytes())))
}

/// Adds the supertypes a class-like node names to the classes whose nested classifiers are in
/// scope. `false` when one of them cannot be told, and so neither can what it declares.
fn add_supers(cx: &mut Sem, class: u32, locals: &[(&str, u32)], ctx: &mut Ctx) -> bool {
    let f = cx.f;
    if let Some(list) = f.tree.child(class, K::SuperTypeList) {
        // A local supertype is not in the symbol table, and another class may have its name.
        let local = f.tree.descendants(list).any(|n| f.tree.k(n) == K::NameRef && locals.iter().any(|&(l, _)| l == unquote(f.text_str(n))));
        if local {
            return false;
        }
    }
    let (supers, complete) = cx.node_supers(class);
    for s in &supers {
        match ty::fq_of(s) {
            Some(fq) => ctx.classes.push(fq.into()),
            None => return false,
        }
    }
    complete
}

/// The class the name `names` means at the node `at`, when that can be told.
fn class_at(cx: &mut Sem, at: u32, names: &[&str], locals: &[(&str, u32)]) -> Option<std::sync::Arc<str>> {
    let f = cx.f;
    let first = unquote(names.first()?);
    // A local class is in scope from its declaration to the end of the block.
    if locals.iter().any(|&(n, d)| n == first && at > d && f.tree.parent_of(d).is_some_and(|p| at < f.tree.end[p as usize])) {
        return None;
    }
    let mut ctx = cx.node_ctx(at);
    let mut child = at;
    while let Some(p) = f.tree.parent_of(child) {
        if matches!(f.tree.k(p), K::Class | K::ObjectDeclaration | K::EnumEntry) {
            if let Some(body) = f.tree.child(p, K::ClassBody) {
                for m in f.tree.children(body) {
                    if f.tree.k(m) == K::CompanionBlock {
                        if f.tree.child(m, K::ClassBody).is_some() && declares(f, m, first) {
                            return None;
                        }
                    } else if f.tree.k(m) == K::ObjectDeclaration && is_companion(f, m) && (declares(f, m, first) || !add_supers(cx, m, locals, &mut ctx)) {
                        return None;
                    }
                }
            }
            // A local or anonymous class is not in the symbol table. (Its supertypes' nested
            // classifiers are not in scope where the supertypes are named.)
            if cx.class_fq_of_node(p).is_none() && (declares(f, p, first) || (f.tree.k(child) != K::SuperTypeList && !add_supers(cx, p, locals, &mut ctx))) {
                return None;
            }
        }
        child = p;
    }
    match cx.resolve_text(&names.join("."), &ctx) {
        Ty::Class { fq, .. } => Some(fq),
        _ => None,
    }
}

/// Whether detekt finds a class for this type reference, and so goes on into it.
fn is_gone_into(cx: &mut Sem, type_ref: u32, locals: &[(&str, u32)]) -> bool {
    let user = match written(cx.f, type_ref) {
        Written::Function => return true,
        Written::Other => return false,
        Written::Name(u) => u,
    };
    let Some((names, args)) = name_of(cx.f, user) else { return false };
    let Some(fq) = class_at(cx, type_ref, &names, locals) else { return false };
    if args == 0 {
        return true;
    }
    // With arguments, their number has to be the class's. A typealias's own parameters are not
    // looked up, so a name that stands for a class of another name is not taken.
    if fq.rsplit('.').next() != names.last().map(|n| unquote(n)) {
        return false;
    }
    cx.class(&fq).is_some_and(|c| cx.class_tparams(&c).len() == args)
}

/// Whether every function the call can mean is declared in Kotlin.
fn calls_kotlin(cx: &mut Sem, call: u32) -> bool {
    let Ok(cands) = cx.call_cands(call) else { return false };
    cands.iter().all(|c| match cx.class(&c.sig.owner) {
        Some(Cls::Proj(_)) => true,
        Some(Cls::Lib(l)) => l.origin != cp::Origin::Java,
        // A top-level function: its owner is a package. Java has none.
        None => !c.sig.member,
    })
}

/// Whether the type arguments around `type_ref` that belong to expressions are ones detekt has
/// types for.
fn expression_arguments_have_types(cx: &mut Sem, type_ref: u32) -> bool {
    let f = cx.f;
    let mut n = type_ref;
    while let Some(p) = f.tree.parent_of(n) {
        if f.tree.k(n) == K::TypeArgumentList && f.tree.k(p) != K::UserType {
            if f.tree.k(p) != K::Call {
                return false;
            }
            if f.tree.children(p).any(|c| matches!(f.tree.k(c), K::ValueArgumentList | K::LambdaArgument)) {
                if !calls_kotlin(cx, p) {
                    return false;
                }
            } else {
                // No call: `Box<Void>::class`, `Box<Void>::size`, `Box<Void>.member`.
                let mut q = p;
                while f.tree.parent_of(q).is_some_and(|u| f.tree.k(u) == K::DotQualified && f.tree.first_child(u) != Some(q)) {
                    q = f.tree.parent_of(q).unwrap_or(q);
                }
                let qualifier = f.tree.parent_of(q).is_some_and(|u| matches!(f.tree.k(u), K::ClassLiteral | K::CallableRef) || (f.tree.k(u) == K::DotQualified && f.tree.first_child(u) == Some(q)));
                if !qualifier {
                    return false;
                }
            }
        }
        n = p;
    }
    true
}

impl Rule {
    /// `isPartOfOverriddenSignature()`: the return type of the nearest function, or anything in a
    /// parameter (of whatever: a lambda, a function type, a `for`), where that function is an
    /// `override`.
    fn in_overridden_signature(&self, f: &KtFile, type_ref: u32) -> bool {
        let Some(fun) = strict_parent(f, type_ref, K::Fun) else { return false };
        is_override(f, fun) && (return_type(f, fun).is_some_and(|r| type_ref >= r && type_ref < f.tree.end[r as usize]) || strict_parent(f, type_ref, K::ValueParameter).is_some())
    }

    /// Whether detekt reports the type reference, whose name may mean `Void`.
    fn is_reported(&self, cx: &mut Sem, type_ref: u32, names: &[&str], locals: &[(&str, u32)]) -> bool {
        let f = cx.f;
        if self.ignore_usage_in_generics && strict_parent(f, type_ref, K::TypeArgumentList).is_some() {
            return false;
        }
        if self.ignore_overridden && self.in_overridden_signature(f, type_ref) {
            return false;
        }
        if strict_parent(f, type_ref, K::Error).is_some() {
            return false;
        }
        match f.tree.parent_of(type_ref) {
            // `super<Void>`: detekt fails on the file.
            Some(p) if f.tree.k(p) == K::Super => return false,
            Some(p) if f.tree.k(p) == K::ValueParameter && f.has_modifier(p, Soft::Vararg) => return false,
            _ => {}
        }
        if class_at(cx, type_ref, names, locals).as_deref() != Some(VOID) {
            return false;
        }
        let mut n = type_ref;
        while let Some(p) = f.tree.parent_of(n) {
            if f.tree.k(p) == K::TypeReference && !is_gone_into(cx, p, locals) {
                return false;
            }
            n = p;
        }
        expression_arguments_have_types(cx, type_ref)
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.ignore_overridden = cfg.bool("ignoreOverridden", false);
        self.ignore_usage_in_generics = cfg.bool("ignoreUsageInGenerics", false);
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Sem, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let mut locals = None;
        // Single-segment names cached without Vec allocation (99% of TypeReferences).
        let mut simple_void: crate::sem::fx::FxMap<&str, bool> = crate::sem::fx::FxMap::default();
        // Multi-segment names (rare).
        let mut qual_void: HashMap<Vec<&str>, bool> = HashMap::new();
        for n in 0..tree.len() {
            if tree.k(n) != K::TypeReference {
                continue;
            }
            let Written::Name(user) = written(f, n) else { continue };
            // A type with arguments is not `Void`.
            if tree.child(user, K::TypeArgumentList).is_some() {
                continue;
            }
            if tree.child(user, K::UserType).is_none() {
                let Some(nr) = tree.child(user, K::NameRef) else { continue };
                let raw = f.text_str(nr);
                let u = unquote(raw);
                let candidate = if u == "Void" {
                    true
                } else if matches!(
                    u,
                    "String" | "Int" | "Long" | "Boolean" | "Unit" | "Any" | "Float" | "Double" | "Byte" | "Short" | "Char" | "Nothing"
                ) && imported(f, u.as_bytes()).is_none()
                    && !cx.fs.decls.iter().any(|d| d.kind == crate::sem::stub::DeclKind::TypeAlias && &*d.name == u)
                {
                    false
                } else {
                    *simple_void.entry(raw).or_insert_with(|| {
                        let ctx = Ctx { fs: cx.fs, classes: Vec::new(), tparams: Vec::new() };
                        matches!(cx.resolve_text(raw, &ctx), Ty::Class { fq, .. } if &*fq == VOID)
                    })
                };
                if !candidate {
                    continue;
                }
                let locals = locals.get_or_insert_with(|| local_classifiers(f));
                if self.is_reported(cx, n, &[raw], locals) {
                    out.node(f, n, "'Void' should be replaced with 'Unit'.".to_string());
                }
                continue;
            }
            let Some((names, 0)) = name_of(f, user) else { continue };
            let candidate = names.last().is_some_and(|l| unquote(l) == "Void")
                || *qual_void.entry(names.clone()).or_insert_with(|| {
                    let ctx = Ctx { fs: cx.fs, classes: Vec::new(), tparams: Vec::new() };
                    matches!(cx.resolve_text(&names.join("."), &ctx), Ty::Class { fq, .. } if &*fq == VOID)
                });
            if !candidate {
                continue;
            }
            let locals = locals.get_or_insert_with(|| local_classifiers(f));
            if self.is_reported(cx, n, &names, locals) {
                out.node(f, n, "'Void' should be replaced with 'Unit'.".to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::config::Config;
    use crate::engine::Engine;
    use std::path::Path;

    /// The rule's two options, over its fixture: `config-<name>.yml` beside the real tool's
    /// `expected-<name>.xml`. (The fixture test of every type rule runs the default options.)
    /// Needs `GREENLIGHT_TEST_CLASSPATH`, as that test does.
    #[test]
    fn options_never_over_report() {
        let Some(classpath) = crate::test_support::classpath_file("forbidden_void::options_never_over_report") else { return };
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/types/ForbiddenVoid");
        for (name, allowed) in [("ignore-overridden", 55), ("ignore-usage-in-generics", 10)] {
            let mut cfg = Config::new(dir.clone());
            cfg.only = vec!["ForbiddenVoid".to_string()];
            cfg.lint_enabled = false;
            cfg.detekt = crate::yaml::parse(&std::fs::read_to_string(dir.join(format!("config-{name}.yml"))).unwrap());
            cfg.detekt_defaults = false;
            cfg.read_classpath_file(Path::new(&classpath));
            let expected = crate::oracle::read_detekt(&dir.join(format!("expected-{name}.xml")), &dir).unwrap();
            let engine = Engine::new(cfg);
            let run = engine.run();
            let table = crate::oracle::compare(&run, &expected, &|_| true, false);
            let p = &table["ForbiddenVoid"];
            assert!(p.both > 0 && p.extra == 0 && p.same_col == p.both && p.same_msg == p.both && p.missed <= allowed, "{name}: both {} missed {} (allowed {allowed}) extra {} {:?}", p.both, p.missed, p.extra, p.extra_examples);
        }
    }
}
