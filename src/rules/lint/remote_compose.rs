//! Remote Compose's lint: the checks that ship inside `androidx.compose.remote:remote-creation-compose`'s
//! AAR (`RemoteIssueRegistry`), as shipped in 1.0.0-alpha26.
//!
//! Source: https://github.com/androidx/androidx/tree/androidx-main/compose/remote/remote-lint/src/main/java/androidx/compose/remote/lint
//! Issues ported: RemoteCompositionLocalUsage, RemoteModifierParameter.
//!
//! Both are about a method (to UAST: a function that is not a local one, or a property's accessor)
//! annotated `@Composable` and `@RemoteComposable`, and run on the resolver: the annotations, the
//! `CompositionLocal` a name means and the class a parameter's type is are those it resolves, and
//! what it cannot resolve is left to lint.

use super::compose_runtime::use_site_target;
use super::compose_ui::{contexts, is_absent_expect, modifier_parameter_faults, strip_backticks, uast_params};
use super::thread::is_getter;
use super::types::Typed;
use crate::classpath::{callable_flags, class_flags, contains, CallableKind, ClassKind};
use crate::rules::prelude::*;
use crate::sem::infer::{Exp, Qual, Val};
use crate::sem::stub::{flag, DeclKind, NONE};
use crate::sem::ty::{self, Null, Ty};
use crate::sem::{Cls, Sem, SigKind};

pub const IMPLEMENTED: bool = true;

pub static REMOTE_COMPOSITION_LOCAL_USAGE: RuleMeta = RuleMeta {
    id: "RemoteCompositionLocalUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMOTE_MODIFIER_PARAMETER: RuleMeta = RuleMeta {
    id: "RemoteModifierParameter",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&REMOTE_COMPOSITION_LOCAL_USAGE, &REMOTE_MODIFIER_PARAMETER];

pub static UNPORTED: &[(&str, &str)] = &[];

const COMPOSABLE: &str = "androidx.compose.runtime.Composable";
pub(super) const REMOTE_COMPOSABLE: &str = "androidx.compose.remote.creation.compose.layout.RemoteComposable";
const REMOTE_MODIFIER: &str = "androidx.compose.remote.creation.compose.modifier.RemoteModifier";

const PLATFORM: &str = "androidx.compose.ui.platform";
/// The locals of `androidx.compose.ui.platform` whose values are baked into the document.
const LOCALS: &[(&str, &str)] = &[
    (
        "LocalDensity",
        "Using `LocalDensity` in a `@RemoteComposable` will bake static values into the document. Use `LocalRemoteDensity.current` instead to support dynamic host density.",
    ),
    (
        "LocalConfiguration",
        "Using `LocalConfiguration` in a `@RemoteComposable` will bake a static value into the document at capture time. Configuration changes at runtime on the player will not be reflected. Instead of querying configuration dynamically, use responsive layout modifiers (e.g. RemoteModifier.fillMaxSize()) or constraints.",
    ),
    (
        "LocalContext",
        "Using `LocalContext` in a `@RemoteComposable` will bake static values into the document at capture time. The captured context will not represent the host player's context. For loading resources, use host-resolved alternatives like named RemoteString expressions fed with values from app resources by the host device to the player.",
    ),
];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        let f = cx.f;
        // An annotation says its class's name, or the import that gives it an alias does. (A
        // typealias of another file is a miss.) What greenlight cannot parse
        // (`context(a: A) fun() { … }`) may be what a name means.
        if !contains(f.src, b"RemoteComposable") || f.tree.kind.contains(&K::Error) || has_clashing_imports(cx) {
            return;
        }
        if out.is_enabled(&REMOTE_COMPOSITION_LOCAL_USAGE) && LOCALS.iter().any(|(name, _)| contains(f.src, name.as_bytes())) {
            composition_locals(cx, out);
        }
        if out.is_enabled(&REMOTE_MODIFIER_PARAMETER) {
            for fun in f.tree.descendants(0).filter(|&n| f.tree.k(n) == K::Fun) {
                modifier_parameter(cx, fun, out);
            }
        }
    }
}

/// Whether two imports give one name to two classes, which leaves it to neither (it does not
/// compile).
pub(super) fn has_clashing_imports(cx: &mut Typed) -> bool {
    let imports = &cx.sem.fs.imports;
    imports.iter().enumerate().any(|(i, a)| !a.star && imports[i + 1..].iter().any(|b| !b.star && a.name == b.name && a.path != b.path && is_class(cx, &a.path) && is_class(cx, &b.path)))
}

/// Whether a name is that of a class or a typealias.
pub(super) fn is_class(cx: &mut Typed, fq: &str) -> bool {
    cx.sem.classifier(fq).is_some() || cx.sem.class(fq).is_some()
}

// --- RemoteCompositionLocalDetector ------------------------------------------------------------

/// `RemoteCompositionLocalDetector`: `LocalDensity`, `LocalConfiguration` or `LocalContext`, read or
/// only named, anywhere in a remote composable.
///
/// lint walks each remote composable as a whole, so a name in the method of an object in one is
/// reported for both when that method is a remote composable too.
fn composition_locals(cx: &mut Typed, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let mut names: Vec<&[u8]> = LOCALS.iter().map(|(name, _)| name.as_bytes()).collect();
    for i in imports(f) {
        if let Some(alias) = i.alias.filter(|_| LOCALS.iter().any(|(name, _)| strip_backticks(i.last()) == name.as_bytes())) {
            names.push(strip_backticks(alias));
        }
    }
    for n in tree.descendants(0) {
        if tree.k(n) != K::NameRef || !names.contains(&strip_backticks(f.text(n))) || !is_reference(f, n) || is_assigned(f, n) {
            continue;
        }
        let met = met(cx, n);
        let methods = met.methods.iter().filter(|&&m| annotated(cx, m, COMPOSABLE) && annotated(cx, m, REMOTE_COMPOSABLE)).count() as u32;
        if methods == 0 {
            continue;
        }
        let Some((package, name)) = top_level_property(cx, n) else { continue };
        let Some(&(_, message)) = LOCALS.iter().find(|(local, _)| *local == &*name).filter(|_| &*package == PLATFORM) else { continue };
        for _ in 0..methods * met.times {
            out.report(&REMOTE_COMPOSITION_LOCAL_USAGE, n, f.span(n).0, message);
        }
    }
}

/// Whether a name is one UAST has a `USimpleNameReferenceExpression` for: not what a call calls, the
/// name after `::`, an argument's name, the property a name-based destructuring reads or (part of)
/// a type.
pub(super) fn is_reference(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    tree.parent_of(n).is_some_and(|p| match tree.k(p) {
        K::Call => tree.first_child(p) != Some(n),
        K::CallableRef => tree.last_child(p) != Some(n),
        K::ValueArgumentName | K::DestructuringEntry | K::UserType => false,
        _ => true,
    })
}

/// Whether a name is what an assignment sets (`a = 1`, `(a) = 1`, `b.a = 1`, `label@ a = 1`): it
/// means a property's setter, which a `CompositionLocal` does not have.
fn is_assigned(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    let mut cur = n;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Parenthesized | K::Labeled | K::Annotated => {}
            K::DotQualified | K::SafeQualified if tree.last_child(p) == Some(cur) => {}
            K::Binary => return f.op_kind(p) == T::Eq && tree.first_child(p) == Some(cur),
            _ => return false,
        }
        cur = p;
    }
    false
}

/// The package and the name of the top-level property a name means. `None`: it means something
/// else, or that is not known.
fn top_level_property(cx: &mut Typed, n: u32) -> Option<(Box<str>, Box<str>)> {
    let f = cx.f;
    let name = std::str::from_utf8(strip_backticks(f.text(n))).ok()?;
    if let Some(receiver) = receiver_of(f, n) {
        // `androidx.compose.ui.platform.LocalDensity`; on a value or a class it is a member.
        let Qual::Package(package) = cx.sem.qualifier(receiver) else { return None };
        return has_callable(cx, &package, name).then(|| (package.into(), name.into()));
    }
    let Val::Top(sigs) = cx.sem.resolve_value(n, name.as_bytes()) else { return None };
    let first = sigs.first()?;
    let same = sigs.iter().all(|s| s.kind == SigKind::Prop && s.recv.is_none() && s.owner == first.owner && s.name == first.name);
    (same && !may_be_nearer(cx, n, name)).then(|| (first.owner.clone(), first.name.clone()))
}

/// Whether a name that the resolver finds at the top level may mean what it does not look at: a
/// context parameter, an enum's entry, or what a class around the name has from a superclass (not
/// an interface): the classes and objects nested in it, and the members of its companion.
pub(super) fn may_be_nearer(cx: &mut Typed, n: u32, name: &str) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = n;
    while let Some(p) = tree.parent_of(cur) {
        // A default value sees the parameters after it, a `do` loop's condition what its body
        // declares.
        let nearer = match tree.k(p) {
            K::ValueParameterList => tree.children(p).any(|v| is_named(f, v, name)),
            K::DoWhile => declared_in_loop(f, p, name),
            _ => false,
        };
        if nearer {
            return true;
        }
        // What is no parameter is a context receiver, whose members are in scope.
        if contexts(f, p).any(|c| tree.k(c) != K::ValueParameter || f.name(c).is_none_or(|c| strip_backticks(c) == name.as_bytes())) {
            return true;
        }
        if matches!(tree.k(p), K::Class | K::ObjectDeclaration) && cx.sem.node_supers(p).0.iter().any(|s| superclass_has(cx, s, name)) {
            return true;
        }
        cur = p;
    }
    is_imported_entry(cx, name) || receiver_is_unsure(cx, n) && declared_inside(cx, name)
}

/// Whether a star import brings in an enum's entry of a name that no import names.
fn is_imported_entry(cx: &mut Typed, name: &str) -> bool {
    let imports = &cx.sem.fs.imports;
    !imports.iter().any(|i| !i.star && &*i.name == name)
        && imports.iter().filter(|i| i.star).any(|i| match cx.sem.class(&i.path) {
            Some(Cls::Lib(c)) => c.enum_entries.iter().any(|e| &**e == name),
            Some(Cls::Proj((file, class))) => {
                let decls = &cx.sem.w.files[file as usize].decls;
                decls[class as usize].children.iter().any(|&d| decls[d as usize].kind == DeclKind::EnumEntry && &*decls[d as usize].name == name)
            }
            None => false,
        })
}

fn is_named(f: &KtFile, decl: u32, name: &str) -> bool {
    f.name(decl).is_some_and(|n| strip_backticks(n) == name.as_bytes())
}

/// Whether the body of a `do … while` declares a variable of a name.
fn declared_in_loop(f: &KtFile, do_while: u32, name: &str) -> bool {
    let tree = f.tree;
    let Some(block) = tree.child(do_while, K::Body).and_then(|b| tree.child(b, K::Block)) else { return false };
    tree.children(block).any(|d| is_named(f, d, name) || tree.k(d) == K::DestructuringDeclaration && tree.children(d).any(|e| is_named(f, e, name)))
}

/// Whether an implicit receiver around a name may be more than the resolver says: a lambda's that
/// it takes for one without a receiver, as nothing it reads expects a function type of it; or one
/// that is cast, by a check (`is`, `as` or `==`, of it, of what a lambda is given it from, or of
/// another name for either) or a contract.
fn receiver_is_unsure(cx: &mut Typed, n: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let (mut in_this, mut in_lambda) = (false, false);
    let mut top = n;
    while let Some(p) = tree.parent_of(top).filter(|&p| tree.k(p) != K::File) {
        match tree.k(p) {
            K::Lambda if !is_function_expected(cx, p) => return true,
            K::Lambda => in_lambda |= cx.sem.lambda_sig(p).recv.is_some(),
            K::Fun | K::Property => in_this |= receiver_type(f, p).is_some(),
            K::ClassBody => in_this = true,
            _ => {}
        }
        top = p;
    }
    if !in_this && !in_lambda {
        return false;
    }
    tree.descendants(top).any(|d| match tree.k(d) {
        K::IsExpr | K::WhenConditionIsPattern | K::WhenConditionExpr => in_lambda,
        K::BinaryWithType => in_lambda && f.op_kind(d) == T::As,
        K::Binary => in_lambda && matches!(f.op_kind(d), T::EqEq | T::EqEqEq | T::ExclEq | T::ExclEqEq),
        // `this is A`, `when (this) { … }`, `val a = this`.
        K::This => {
            let mut of = tree.parent_of(d);
            while let Some(p) = of.filter(|&p| tree.k(p) == K::Parenthesized) {
                of = tree.parent_of(p);
            }
            of.is_some_and(|p| matches!(tree.k(p), K::IsExpr | K::BinaryWithType | K::Binary | K::When | K::Property))
        }
        K::Call => tree.first_child(d).is_some_and(|c| tree.k(c) == K::NameRef && has_project_contract(cx, f.text(c))),
        _ => false,
    })
}

/// Whether a lambda has the parameters and the receiver of a function type that is known, or
/// certainly none: it is called on the spot, or the value of a declaration without a type.
fn is_function_expected(cx: &mut Typed, lambda: u32) -> bool {
    let is_function = |t: &Ty| ty::fn_parts(t).is_some();
    match cx.sem.expected(lambda) {
        // The last of a block may be the value of what the block is in.
        Exp::None => cx.f.tree.parent_of(lambda).is_none_or(|p| cx.f.tree.k(p) != K::Block),
        Exp::Ty(t) => is_function(&t),
        Exp::Arg(call, pos) => cx.sem.call_cands_rc(call).is_ok_and(|cands| {
            let mut params = cands.iter().filter_map(|c| Sem::param_at(&c.sig, &pos)).peekable();
            params.peek().is_some() && params.all(|p| is_function(&p.ty))
        }),
        Exp::Unknown => false,
    }
}

/// Whether the project has a function of a name with a contract.
fn has_project_contract(cx: &Typed, name: &[u8]) -> bool {
    let name = strip_backticks(name);
    cx.sem.w.files.iter().flat_map(|s| &s.decls).any(|d| d.flags & flag::CONTRACT != 0 && d.name.as_bytes() == name)
}

/// Whether the project declares something of a name that needs a receiver: in a class or an object,
/// a local or anonymous one of this file included, or as an extension.
fn declared_inside(cx: &Typed, name: &str) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let in_project = cx.sem.w.files.iter().flat_map(|s| &s.decls).any(|d| &*d.name == name && (d.parent != NONE || d.receiver.is_some()));
    in_project || tree.descendants(0).any(|d| is_named(f, d, name) && tree.parent_of(d).is_some_and(|p| matches!(tree.k(p), K::ClassBody | K::ValueParameterList)))
}

fn superclass_has(cx: &mut Typed, supertype: &Ty, name: &str) -> bool {
    let Some(fq) = ty::fq_of(supertype) else { return false };
    let all = cx.sem.lin(fq);
    all.items.iter().filter_map(ty::fq_of).any(|fq| {
        let interface = match cx.sem.class(fq) {
            Some(Cls::Proj(id)) => cx.sem.w.decl(id).kind == DeclKind::Interface,
            Some(Cls::Lib(c)) => c.kind == ClassKind::Interface,
            None => false,
        };
        if interface {
            return false;
        }
        let companion = cx.sem.object_type(fq);
        cx.sem.class(&format!("{fq}.{name}")).is_some() || matches!(companion, Ty::Class { .. }) && {
            let (members, complete) = cx.sem.members(&companion, name);
            !members.is_empty() || !complete
        }
    })
}

/// Whether a package has a top-level property or function of a name.
pub(super) fn has_callable(cx: &Typed, package: &str, name: &str) -> bool {
    !cx.sem.w.top_level(package, name).is_empty() || !cx.sem.w.cp.callables(package, name).is_empty()
}

/// What a name is selected from (`a.b` of `a.b.name`).
pub(super) fn receiver_of(f: &KtFile, n: u32) -> Option<u32> {
    let tree = f.tree;
    let p = tree.parent_of(n).filter(|&p| matches!(tree.k(p), K::DotQualified | K::SafeQualified))?;
    tree.first_child(p).filter(|&r| r != n)
}

// --- RemoteModifierParameterDetector -------------------------------------------------------------

/// `RemoteModifierParameterDetector`: the first parameter of a remote composable returning `Unit`
/// whose type is a `RemoteModifier` or a subtype of it.
fn modifier_parameter(cx: &mut Typed, fun: u32, out: &mut Sink) {
    let f = cx.f;
    let params = uast_params(f, fun);
    // A `suspend` function's return type is `Object`.
    if !is_method(f, fun) || f.has_modifier(fun, Soft::Suspend) || params.is_empty() {
        return;
    }
    if !annotated(cx, fun, REMOTE_COMPOSABLE) || !annotated(cx, fun, COMPOSABLE) || !returns_unit(cx, fun) {
        return;
    }
    let mut found = None;
    for (index, &p) in params.iter().enumerate() {
        // A `vararg` parameter's type is an array.
        if f.has_modifier(p, Soft::Vararg) {
            continue;
        }
        let Some(typeref) = declared_type(f, p) else { return };
        let ty = cx.sem.type_of_ref(typeref);
        let ty = uast_type(cx, fun, ty);
        match is_remote_modifier(cx, fun, &ty) {
            Some(true) => {
                found = Some((index, p, ty));
                break;
            }
            Some(false) => {}
            None => return,
        }
    }
    let Some((index, param, ty)) = found else { return };
    let Some(name_node) = f.name_node(param) else { return };
    let [name, default, order] = modifier_parameter_faults(f, &params, index, b"RemoteModifier");
    let messages = [
        name.then_some("RemoteModifier parameter should be named modifier"),
        // `RemoteModifier?` and an alias of it are the same class.
        (!ty::is_class(&ty, REMOTE_MODIFIER)).then_some("RemoteModifier parameter should have a type of RemoteModifier"),
        default.then_some("Optional RemoteModifier parameter should have a default value of `RemoteModifier`"),
        order.then_some("RemoteModifier parameter should be the first optional parameter"),
    ];
    let times = met(cx, param).times;
    for message in messages.into_iter().flatten() {
        for _ in 0..times {
            out.report(&REMOTE_MODIFIER_PARAMETER, param, f.span(name_node).0, message);
        }
    }
}

/// The type that UAST gives a parameter of type `ty`: for a value class's, that of its property
/// (a nullable one can be the class's own).
fn uast_type(cx: &mut Typed, fun: u32, ty: Ty) -> Ty {
    match is_value_class(cx, &ty) {
        Some(false) => return ty,
        None => return Ty::Unknown,
        Some(true) => {}
    }
    let Some(property) = wrapped_type(cx, &ty) else { return Ty::Unknown };
    let property = uast_type(cx, fun, property);
    let nullable = matches!(ty, Ty::Class { null: Null::Nullable, .. });
    let sure = !nullable || is_remote_modifier(cx, fun, &ty) == Some(false) && is_remote_modifier(cx, fun, &property) == Some(false);
    if sure {
        property
    } else {
        Ty::Unknown
    }
}

/// The type of a value class's property, when it does not depend on the type's arguments.
fn wrapped_type(cx: &mut Typed, ty: &Ty) -> Option<Ty> {
    let property = match cx.sem.class(ty::fq_of(ty)?)? {
        Cls::Lib(c) => c.members.iter().find(|m| m.kind == CallableKind::Ctor && m.flags & callable_flags::SECONDARY == 0)?.params.first()?.ty.clone(),
        Cls::Proj((file, class)) => {
            let decls = &cx.sem.w.files[file as usize].decls;
            let constructor = decls[class as usize].children.iter().copied().find(|&d| decls[d as usize].kind == DeclKind::Ctor)?;
            cx.sem.proj_sig((file, constructor)).params.first()?.ty.clone()
        }
    };
    matches!(property, Ty::Class { .. }).then_some(property)
}

/// `PsiType.inheritsFrom(RemoteModifier)`, for a type parameter by its bounds. `None`: not known.
fn is_remote_modifier(cx: &mut Typed, fun: u32, ty: &Ty) -> Option<bool> {
    let bounds: Vec<Ty> = match ty {
        Ty::Class { .. } => {
            return match cx.sem.as_super(ty, REMOTE_MODIFIER) {
                Ok(Some(_)) => Some(true),
                Ok(None) => None,
                Err(()) => Some(false),
            }
        }
        Ty::Param { name, .. } => bounds(cx.f, fun, name.as_bytes())?.into_iter().map(|b| cx.sem.type_of_ref(b)).collect(),
        Ty::Unknown => return None,
    };
    let mut known = true;
    for b in &bounds {
        match b {
            // Bounded by another type parameter.
            Ty::Param { .. } => known = false,
            _ => match is_remote_modifier(cx, fun, b) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => known = false,
            },
        }
    }
    known.then_some(false)
}

/// The types that bound a type parameter of a function or of a class around it. `None`: neither
/// declares it.
fn bounds(f: &KtFile, fun: u32, name: &[u8]) -> Option<Vec<u32>> {
    let tree = f.tree;
    let mut decl = Some(fun);
    while let Some(d) = decl {
        let own = tree.child(d, K::TypeParameterList).and_then(|l| tree.children(l).find(|&p| f.name(p) == Some(name)));
        if let Some(p) = own {
            let mut out: Vec<u32> = tree.child(p, K::TypeReference).into_iter().collect();
            if let Some(list) = tree.child(d, K::TypeConstraintList) {
                let of_it = |&c: &u32| tree.k(c) == K::TypeConstraint && tree.child(c, K::NameRef).is_some_and(|r| f.text(r) == name);
                out.extend(tree.children(list).filter(of_it).filter_map(|c| tree.child(c, K::TypeReference)));
            }
            return Some(out);
        }
        decl = tree.ancestor(d, &[K::Class, K::Fun]);
    }
    None
}

/// `PsiMethod.returnsUnit`: `Unit` (or `Unit?`), declared or inferred.
fn returns_unit(cx: &mut Typed, fun: u32) -> bool {
    let f = cx.f;
    let ty = match return_type(f, fun) {
        Some(t) => cx.sem.type_of_ref(t),
        None if f.own_token(fun, T::Eq).is_none() => return true,
        None => match body_expression(f, fun) {
            Some(body) if open_ifs_give_unit(cx, body, false) => cx.sem.type_of(body),
            _ => return false,
        },
    };
    ty::is_class(&ty, "kotlin.Unit")
}

/// Whether each `if` without `else` that is the value of a branch of an expression gives `Unit`. An
/// expression with another has no type (it does not compile).
fn open_ifs_give_unit(cx: &mut Typed, e: u32, in_branch: bool) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, e);
    let branches: Vec<u32> = match tree.k(e) {
        K::Block => return tree.last_child(e).is_none_or(|l| open_ifs_give_unit(cx, l, in_branch)),
        K::If => {
            let then = tree.child(e, K::Then).and_then(|t| tree.last_child(t));
            if in_branch && tree.child(e, K::Else).is_none() {
                return then.is_some_and(|t| ty::is_class(&cx.sem.type_of(t), "kotlin.Unit"));
            }
            then.into_iter().chain(tree.child(e, K::Else).and_then(|t| tree.last_child(t))).collect()
        }
        K::When => tree.children(e).filter(|&c| tree.k(c) == K::WhenEntry).filter_map(|c| tree.last_child(c)).collect(),
        K::Try => tree.children(e).filter_map(|c| if tree.k(c) == K::Catch { tree.child(c, K::Block) } else { Some(c).filter(|&c| tree.k(c) == K::Block) }).collect(),
        _ => return true,
    };
    branches.into_iter().all(|b| open_ifs_give_unit(cx, b, true))
}

// --- methods, as UAST has them ---------------------------------------------------------------------

/// Whether a function or an accessor is a method to UAST: a local function and an anonymous one
/// are lambdas.
fn is_method(f: &KtFile, decl: u32) -> bool {
    match f.tree.k(decl) {
        K::Fun => matches!(f.tree.parent_of(decl).map(|p| f.tree.k(p)), Some(K::File | K::ClassBody)),
        k => k == K::PropertyAccessor,
    }
}

/// `hasAnnotation` of a method: written on it, or for an accessor on its property (`@get:`).
pub(super) fn annotated(cx: &mut Typed, method: u32, fq: &str) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if has_annotation(cx, method, b"", fq) {
        return true;
    }
    let target: &[u8] = if is_getter(f, method) { b"get" } else { b"set" };
    tree.k(method) == K::PropertyAccessor && tree.parent_of(method).is_some_and(|property| has_annotation(cx, property, target, fq))
}

/// Whether a declaration has the annotation with this use-site target (empty for none).
fn has_annotation(cx: &mut Typed, decl: u32, target: &[u8], fq: &str) -> bool {
    let f = cx.f;
    let mut ctx = None;
    for entry in f.annotations(decl) {
        // `@get:A`, `@get:[A B]`
        let at = f.tree.parent_of(entry).filter(|&p| f.tree.k(p) == K::Annotation).unwrap_or(entry);
        if use_site_target(f, at) == target && cx.annotation_fq_in(entry, &mut ctx).as_deref() == Some(fq) {
            return true;
        }
    }
    false
}

/// How lint's visitor meets an expression (or a parameter).
pub(super) struct Met {
    /// The methods around it, the nearest first.
    pub methods: Vec<u32>,
    /// How often it meets it in a walk of the file.
    pub times: u32,
    /// How often with the first of `methods` as the nearest method: not in a constructor, a
    /// method of its own, of a class in that method.
    pub nearest: u32,
}

/// Some of what is written once UAST has more than once, and some not at all: a method can be two
/// or none (`method_count`); the default value of a `val` in a primary constructor is also the
/// field's initial value; the arguments for the superclass of an object literal are the literal's
/// and its constructor's; a class can have a second constructor (`constructors`).
pub(super) fn met(cx: &mut Typed, n: u32) -> Met {
    let f = cx.f;
    let tree = f.tree;
    let mut met = Met { methods: Vec::new(), times: 1, nearest: 1 };
    let mut cur = n;
    while let Some(p) = tree.parent_of(cur) {
        let parent = |n: u32| tree.parent_of(n).unwrap_or(0);
        let (times, nearest) = match tree.k(p) {
            K::Fun | K::PropertyAccessor if is_method(f, p) => {
                met.methods.push(p);
                let times = method_count(cx, p);
                (times, times)
            }
            // The field of its value, or its delegate's.
            K::Property if !matches!(tree.k(cur), K::PropertyAccessor | K::ModifierList) && !has_field(f, p) => (0, 0),
            K::ValueParameter if tree.k(parent(parent(p))) == K::PrimaryConstructor => {
                let primary = parent(parent(p));
                let constructor = u32::from(!is_value(f, parent(primary)) && !is_gone(f, primary));
                let field = u32::from(f.own_token(p, T::Val).is_some() || f.own_token(p, T::Var).is_some());
                (constructor + field, field)
            }
            K::SuperTypeCallEntry => {
                let class = parent(parent(p));
                if tree.k(parent(class)) == K::ObjectLiteral {
                    (2, 1)
                } else {
                    (constructors(cx, class), 0)
                }
            }
            K::ClassInitializer => (constructors(cx, parent(parent(p))), 0),
            K::SecondaryConstructor => (1, 0),
            // UAST has neither the condition of a `when` branch's `if` nor what a call calls that
            // is no name (`content(a)(b)`).
            K::WhenGuard => (0, 0),
            // It has the arguments of an annotation that resolves, in some places. No constant is
            // reported, so what is does not compile.
            K::AnnotationEntry => (0, 0),
            K::Call if tree.first_child(p) == Some(cur) && cur != n => (0, 0),
            K::ConstructorDelegationCall if is_value(f, parent(parent(parent(p)))) => (0, 0),
            _ => (1, 1),
        };
        met.times *= times;
        met.nearest *= if met.methods.is_empty() { nearest } else { times };
        cur = p;
    }
    met
}

/// Whether UAST has the field of a property: not a synthetic one, nor one of a file whose facade
/// is a multi-file class.
fn has_field(f: &KtFile, property: u32) -> bool {
    let is_synthetic = |a: u32| f.annotation_name(a) == b"JvmSynthetic" && {
        // `@get:A`, `@get:[A B]`
        let at = f.tree.parent_of(a).filter(|&p| f.tree.k(p) == K::Annotation).unwrap_or(a);
        !matches!(use_site_target(f, at), b"get" | b"set")
    };
    !f.annotations(property).any(is_synthetic) && !(is_top_level(f, property) && is_multifile(f))
}

/// `@file:JvmMultifileClass`
fn is_multifile(f: &KtFile) -> bool {
    let tree = f.tree;
    tree.child(0, K::FileAnnotationList).is_some_and(|l| tree.descendants(l).any(|a| tree.k(a) == K::AnnotationEntry && f.annotation_name(a) == b"JvmMultifileClass"))
}

/// How many constructors run a class's initializers: a primary constructor whose parameters all
/// have a default has a twin without parameters, and there is none of an enum entry's class or a
/// value class, nor a hidden one.
fn constructors(cx: &mut Typed, class: u32) -> u32 {
    let f = cx.f;
    let tree = f.tree;
    if tree.k(class) == K::EnumEntry || is_value(f, class) {
        return 0;
    }
    let Some(primary) = tree.child(class, K::PrimaryConstructor) else {
        let secondary: Vec<u32> = members(f, class).filter(|&m| tree.k(m) == K::SecondaryConstructor).collect();
        return u32::from(secondary.is_empty() || !secondary.into_iter().all(|c| is_gone(f, c)));
    };
    let none = [Soft::Inner, Soft::Sealed, Soft::Enum].into_iter().any(|m| f.has_modifier(class, m)) || f.has_modifier(primary, Soft::Private);
    let written = members(f, class).any(|m| tree.k(m) == K::SecondaryConstructor && value_params(f, m).next().is_none());
    let own = u32::from(!is_gone(f, primary));
    if none || written || value_params(f, primary).next().is_none() || !value_params(f, primary).all(|p| initializer(f, p).is_some()) {
        return own;
    }
    if has_annotation(cx, primary, b"", "kotlin.jvm.JvmOverloads") || !no_value_class(cx, value_params(f, primary).map(|p| declared_type(f, p))) {
        return own;
    }
    own + 1
}

/// Whether a class is a value class.
fn is_value(f: &KtFile, class: u32) -> bool {
    f.has_modifier(class, Soft::Value) || f.has_modifier(class, Soft::Inline)
}

/// Whether a declaration may be one that source code cannot use: `@Deprecated(level = HIDDEN)`,
/// `@SinceKotlin` of a version to come, or `@JvmSynthetic`.
fn is_gone(f: &KtFile, decl: u32) -> bool {
    let named = [&b"SinceKotlin"[..], b"JvmSynthetic"].iter().any(|a| has_name(f, decl, a));
    named || f.annotations(decl).any(|a| f.annotation_name(a) == b"Deprecated" && contains(f.text(a), b"HIDDEN"))
}

fn has_name(f: &KtFile, decl: u32, annotation: &[u8]) -> bool {
    f.annotations(decl).any(|a| f.annotation_name(a) == annotation)
}

/// How many methods UAST has for a function or an accessor: two for a `@JvmStatic` one of a
/// companion, the companion's and the static one of the class around it (not of an annotation
/// class), unless Java cannot call it: it is `reified`, synthetic or hidden, or its name is
/// mangled for a value class in its signature. Such a function is one method still; an accessor is
/// none if it is `reified`, synthetic, hidden itself, a value class's own, private in a multi-file
/// class or has a context parameter of a value class.
fn method_count(cx: &mut Typed, method: u32) -> u32 {
    let f = cx.f;
    let tree = f.tree;
    let accessor = tree.k(method) == K::PropertyAccessor;
    let member = if accessor { tree.parent_of(method).unwrap_or(method) } else { method };
    if is_absent_expect(f, member) {
        return 0;
    }
    let owner = tree.parent_of(member).and_then(|body| tree.parent_of(body)).filter(|_| !is_top_level(f, member));
    let hidden = tree.child(member, K::TypeParameterList).is_some_and(|l| tree.children(l).any(|p| f.has_modifier(p, Soft::Reified)))
        || annotated(cx, method, "kotlin.jvm.JvmSynthetic");
    let of_value_class = owner.is_some_and(|o| is_value(f, o));
    if accessor && (hidden || is_gone(f, method) || has_name(f, member, b"SinceKotlin") || of_value_class && !f.has_modifier(member, Soft::Override)) {
        return 0;
    }
    if accessor && owner.is_none() && f.has_modifier(member, Soft::Private) && is_multifile(f) {
        return 0;
    }
    // (`TypeReference`s of context receivers are types themselves.)
    let context: Vec<Option<u32>> = contexts(f, member).map(|c| if tree.k(c) == K::ValueParameter { declared_type(f, c) } else { Some(c) }).collect();
    let mangled = !no_value_class(cx, context.into_iter());
    if accessor && mangled {
        return 0;
    }
    let is_static = annotated(cx, method, JVM_STATIC) || accessor && has_annotation(cx, member, b"", JVM_STATIC);
    let companion = owner.filter(|&o| tree.k(o) == K::ObjectDeclaration && is_companion(f, o)).and_then(|o| tree.ancestor(o, &[K::Class]));
    if hidden || mangled || is_gone(f, member) || !is_static || companion.is_none_or(|class| f.has_modifier(class, Soft::Annotation)) {
        return 1;
    }
    // A result type that is not declared does not count, nor one declared on the accessor.
    let result = if accessor { declared_type(f, member) } else { return_type(f, method) };
    let written = result.into_iter().chain(receiver_type(f, member)).chain(value_params(f, member).filter_map(|p| declared_type(f, p)));
    if annotated(cx, method, "kotlin.jvm.JvmName") || no_value_class(cx, written.map(Some)) {
        2
    } else {
        1
    }
}

const JVM_STATIC: &str = "kotlin.jvm.JvmStatic";

/// Whether each of these types is certainly no value class.
fn no_value_class(cx: &mut Typed, mut types: impl Iterator<Item = Option<u32>>) -> bool {
    types.all(|t| {
        t.is_some_and(|t| {
            let ty = cx.sem.type_of_ref(t);
            is_value_class(cx, &ty) == Some(false)
        })
    })
}

fn is_value_class(cx: &mut Typed, ty: &Ty) -> Option<bool> {
    match ty {
        Ty::Class { fq, .. } => match cx.sem.class(fq)? {
            Cls::Lib(c) => Some(c.flags & class_flags::VALUE != 0),
            Cls::Proj(id) => Some(cx.sem.w.decl(id).flags & flag::VALUE != 0),
        },
        Ty::Param { .. } => Some(false),
        Ty::Unknown => None,
    }
}
