//! Androidx lifecycle-runtime-testing lint: the check that ships inside its AAR (2.11.1,
//! `LifecycleRuntimeTestingIssueRegistry`).
//!
//! Source: androidx `lifecycle/lifecycle-runtime-testing-lint`
//! (`TestLifecycleOwnerInCoroutineDetector`).
//! Issue:
//! - TestLifecycleOwnerInCoroutine: a call named `runTest` that resolves to a function of package
//!   `kotlinx.coroutines.test`, where the argument for its parameter `testBody` sets a
//!   `currentState`; at the callee's name.
//!
//! What "sets" means is not what the issue says. The detector takes every binary expression of
//! the argument, whatever its operator (`=`, `==`, `to`, `in`, …), whose two sides resolve to a
//! `PsiField`, and the last of them decides: the left one must be named `currentState` and the
//! right one after a `Lifecycle.State` (`STARTED`), of whichever classes they are. The compiler's
//! `PsiField`s are few: an enum entry without a body, a constant, a `@JvmField` property, a private
//! property where no accessor of its own is called. One hidden from Java (`HIDING`) is none, and one
//! the compiler renames (`is_field_renamed`) has another name; and one whose getter lint does not find
//! (`is_getter_mangled`) counts though it has accessors. `TestLifecycleOwner.currentState` has
//! accessors, so the assignment the issue is about is not reported (`upstream`); a private property
//! of a test class of that name is.
//!
//! The detector of 2.12 (as of 2.12.0-rc01) takes a method on the left too: `setCurrentState`, by which
//! it reports `TestLifecycleOwner`'s, and any other as one that does not set. Which release a project
//! has is not known here, so only what both report is.
//!
//! What the last binary expression is goes by the order lint visits them in: the source's, each
//! before those inside it, and none inside one that sets `currentState`. The condition of a `do`
//! comes before its body, and the members of a class have an order of their own. So nothing is
//! reported where another one that may count is not certainly visited before.

use super::androidx_navigation_compose::{callee_name_node, function, is_visited};
use super::compose_coroutine_creation::may_name;
use super::intent_null_action::{self, is_in_multifile_facade};
use super::smart_casts;
use super::types::Typed;
use crate::classpath::{class_flags, CallableKind, Ty};
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::fx::FxSet;
use crate::sem::infer::{Qual, Val};
use crate::sem::solve::is_assignment;
use crate::sem::stub::{flag, Decl, DeclId, DeclKind, Hint};
use crate::sem::ty;
use crate::sem::{name_str, Cls, Scopes, Sig, SigKind};

pub const IMPLEMENTED: bool = true;

pub static TEST_LIFECYCLE_OWNER_IN_COROUTINE: RuleMeta = RuleMeta {
    id: "TestLifecycleOwnerInCoroutine",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&TEST_LIFECYCLE_OWNER_IN_COROUTINE];

pub static UNPORTED: &[(&str, &str)] = &[];

const TEST_PACKAGE: &str = "kotlinx.coroutines.test";
const MESSAGE: &str = "Incorrect use of currentState property inside of Coroutine, please use the suspending setCurrentState() function.";
const JVM_FIELD: &str = "kotlin.jvm.JvmField";
/// The annotations that may hide a property's field from Java, and from lint's `PsiField`s.
const HIDING: &[&str] = &["kotlin.jvm.JvmSynthetic", "kotlin.Deprecated"];
/// A finding, unless a class it goes by is a Java one (`joined` names).
const FOUND: u16 = 1;
const STATES: &[&str] = &["INITIALIZED", "DESTROYED", "CREATED", "STARTED", "RESUMED"];

#[derive(Default)]
pub struct Check;

/// How a reference uses a property.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    Read,
    Write,
}

/// Whether the compiler may give the field of a property another name (`currentState$1`): a class
/// has the fields of its companion object too, so one of the same name there, or for a companion's
/// property an enum entry, is in its way.
fn is_field_renamed(f: &KtFile, property: u32) -> bool {
    let tree = f.tree;
    let name = f.name(property).map(name_str);
    let has = |class: u32, kind: K| psi::members(f, class).any(|m| tree.k(m) == kind && f.name(m).map(name_str) == name);
    let class_of = |n: u32| tree.parent_of(n).filter(|&p| tree.k(p) == K::ClassBody).and_then(|b| tree.parent_of(b));
    let Some(class) = class_of(property) else { return false };
    if tree.k(class) == K::ObjectDeclaration && psi::is_companion(f, class) {
        return class_of(class).is_some_and(|c| has(c, K::EnumEntry));
    }
    psi::members(f, class).any(|m| tree.k(m) == K::ObjectDeclaration && psi::is_companion(f, m) && has(m, K::Property))
}

/// The same for a property of another file.
fn is_field_of_file_renamed(cx: &Typed, id: DeclId) -> bool {
    let decls = &cx.sem.w.files[id.0 as usize].decls;
    let property = &decls[id.1 as usize];
    let has = |class: &Decl, kind: DeclKind| class.children.iter().map(|&c| &decls[c as usize]).any(|d| d.kind == kind && d.name == property.name);
    let Some(class) = decls.get(property.parent as usize) else { return false };
    if class.kind == DeclKind::Companion {
        return decls.get(class.parent as usize).is_some_and(|c| has(c, DeclKind::EnumEntry));
    }
    class.children.iter().map(|&c| &decls[c as usize]).any(|d| d.kind == DeclKind::Companion && has(d, DeclKind::Prop))
}

/// Whether the getter of a property of type `t` may have a name lint does not know it by, as one that
/// returns a value class has (`getZERO-UwyO8pc`): lint then has the field for the property.
fn is_getter_mangled(cx: &mut Typed, t: &Ty) -> bool {
    match t {
        Ty::Param { .. } => false,
        _ if ty::fn_parts(t).is_some() => false,
        _ => match ty::fq_of(t).map(|fq| cx.sem.class(fq)) {
            Some(Some(Cls::Lib(l))) => l.flags & class_flags::VALUE != 0,
            Some(Some(Cls::Proj(id))) => cx.sem.w.decl(id).flags & flag::VALUE != 0,
            _ => true,
        },
    }
}

/// Whether a use of a property declared at `node` of this file resolves to a `PsiField` rather
/// than to an accessor or a parameter. `None`: not known.
fn is_field_node(cx: &mut Typed, node: u32, access: Access) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    let mut annotations = Vec::new();
    for a in f.annotations(node) {
        annotations.push(cx.annotation_fq(a)?);
    }
    if annotations.iter().any(|a| HIDING.contains(&&**a)) {
        return None;
    }
    if tree.k(node) == K::EnumEntry {
        // One with a body is a class.
        let body = tree.child(node, K::ClassBody).is_some_and(|b| tree.first_child(b).is_some());
        return Some(!body);
    }
    if tree.k(node) != K::Property || receiver_type(f, node).is_some() {
        return Some(false);
    }
    if [Soft::Expect, Soft::Actual, Soft::External].iter().any(|&m| f.has_modifier(node, m)) || is_field_renamed(f, node) {
        return None;
    }
    if f.has_modifier(node, Soft::Const) {
        return Some(true);
    }
    if annotations.iter().any(|a| a == JVM_FIELD) {
        return Some(true);
    }
    let accessors: Vec<u32> = tree.children(node).filter(|&c| tree.k(c) == K::PropertyAccessor).collect();
    let is_setter = |a: u32| f.own_token(a, T::Ident).is_some_and(|t| f.tok_text(t) == b"set");
    let has_body = |a: u32| body_block(f, a).is_some() || body_expression(f, a).is_some();
    let is_private = f.has_modifier(node, Soft::Private);
    if is_private && is_in_multifile_facade(f, node) {
        return None;
    }
    let is_delegated = tree.child(node, K::PropertyDelegate).is_some();
    let bodies = accessors.iter().filter(|&&a| has_body(a)).count();
    if !is_private || is_delegated || bodies > 0 {
        let uses_field = accessors.iter().any(|&a| tree.descendants(a).any(|n| tree.k(n) == K::NameRef && f.text(n) == b"field"));
        let needed = if f.own_token(node, T::Var).is_some() { 2 } else { 1 };
        if !is_delegated && initializer(f, node).is_none() && bodies == needed && !uses_field {
            // It has no field.
            return Some(false);
        }
        // A synthetic getter is none to lint, which has the field then.
        for &a in &accessors {
            for annotation in f.annotations(a) {
                if cx.annotation_fq(annotation)? == HIDING[0] {
                    return None;
                }
            }
        }
        // Lint finds the getter where the type is inferred.
        if let Some(r) = tree.child(node, K::TypeReference) {
            let t = cx.sem.type_of_ref(r);
            if is_getter_mangled(cx, &t) {
                return None;
            }
        }
    }
    if is_delegated {
        return Some(false);
    }
    Some(match access {
        // A setter with a body takes the reads along (`accessors`).
        Access::Read => is_private && !accessors.iter().any(|&a| has_body(a)),
        Access::Write => match accessors.iter().find(|&&a| is_setter(a)) {
            Some(&setter) => !has_body(setter) && (is_private || f.has_modifier(setter, Soft::Private)),
            None => is_private,
        },
    })
}

/// The same for a property as the resolver has it, of any file or library.
pub(super) fn is_field(cx: &mut Typed, sig: &Sig, access: Access) -> Option<bool> {
    if sig.kind != SigKind::Prop || sig.recv.is_some() {
        return Some(false);
    }
    if let Some(node) = cx.sem.node_of_sig(sig) {
        return is_field_node(cx, node, access);
    }
    let Some(id) = sig.decl else {
        let java = sig.member && cx.sem.w.cp.class(&sig.owner).is_some_and(|c| c.members.iter().any(|m| m.kind == CallableKind::JavaField && *m.name == *sig.name));
        if java {
            return Some(true);
        }
        return cx.lib_getter_anns(sig).filter(|_| !is_getter_mangled(cx, &sig.ret)).map(|_| false);
    };
    // A use in another file than the property's sees neither a private one nor a private setter.
    if sig.flags & (flag::PRIVATE | flag::EXPECT | flag::ACTUAL) != 0 || is_field_of_file_renamed(cx, id) {
        return None;
    }
    if sig.flags & flag::CTOR_PROP != 0 {
        return Some(false);
    }
    // A synthetic getter, or one with a mangled name, is none to lint, which has the field then.
    let decl = cx.sem.w.decl(id);
    let typed = matches!(decl.ret, Hint::Text(_));
    let file = &cx.sem.w.files[id.0 as usize];
    if file.src.windows(12).any(|w| w == b"JvmSynthetic") || (typed && is_getter_mangled(cx, &sig.ret)) {
        return None;
    }
    if sig.flags & flag::DELEGATED != 0 {
        return Some(false);
    }
    let annotations = cx.own_decl_anns(id)?;
    if annotations.iter().any(|a| HIDING.contains(&&*a.fq)) {
        return None;
    }
    Some(sig.flags & flag::CONST != 0 || annotations.iter().any(|a| &*a.fq == JVM_FIELD))
}

/// Whether the entry `name` of the enum `class` resolves to a `PsiField`. `None`: not known, or no
/// such entry.
fn is_entry_field(cx: &mut Typed, class: &str, name: &str) -> Option<bool> {
    match cx.sem.class(class)? {
        Cls::Lib(l) => l.enum_entries.iter().any(|e| &**e == name).then_some(true),
        Cls::Proj(id) => {
            let file = &cx.sem.w.files[id.0 as usize];
            let entry = file.decls[id.1 as usize].children.iter().map(|&c| &file.decls[c as usize]).find(|d| d.kind == DeclKind::EnumEntry && &*d.name == name)?;
            if file.file == cx.sem.fs.file {
                return is_field_node(cx, entry.node, Access::Read);
            }
            // Whether it has a body is not known here.
            None
        }
    }
}

/// The enum entry a name stands for by an import (`import …Lifecycle.State.STARTED`), which the
/// resolver leaves open. `None` where something nearer may have the name.
fn imported_entry(cx: &mut Typed, at: u32) -> Option<Target> {
    let f = cx.f;
    let name = name_str(f.text(at));
    let mut imports = cx.imports().iter().filter(|i| !i.star && name_str(i.alias.unwrap_or(i.last())) == name);
    let import = imports.next()?;
    let path = std::str::from_utf8(import.path).ok()?.replace('`', "");
    // A class's own are among its members, below.
    let nearer = |n: u32| {
        let declaration = f.tree.parent_of(n).filter(|_| f.tree.k(n) == K::Name && name_str(f.text(n)) == name);
        declaration.is_some_and(|d| f.tree.k(d) != K::ImportDirective && f.tree.parent_of(d).is_none_or(|p| f.tree.k(p) != K::ClassBody))
    };
    if imports.next().is_some() || f.tree.descendants(0).any(nearer) {
        return None;
    }
    for receiver in smart_casts::implicit_receivers(cx, at) {
        let lin = cx.sem.lin(ty::fq_of(&receiver)?);
        if !matches!(cx.sem.members(&receiver, name), (members, true) if members.is_empty()) {
            return None;
        }
        for class in lin.items.iter().filter_map(ty::fq_of) {
            let has = match cx.sem.class(class)? {
                Cls::Lib(l) => l.nested.iter().chain(l.enum_entries.iter()).any(|n| &**n == name),
                Cls::Proj(id) => {
                    let decls = &cx.sem.w.files[id.0 as usize].decls;
                    decls[id.1 as usize].children.iter().any(|&c| &*decls[c as usize].name == name)
                }
            };
            if has {
                return None;
            }
        }
    }
    let (class, entry) = path.rsplit_once('.')?;
    Some(Target::of(Some(is_entry_field(cx, class, entry)?), entry))
}

/// What an operand resolves to.
enum Target {
    /// A `PsiField` of this name.
    Field(String),
    /// An accessor or a function, or possibly one.
    Other,
    /// Certainly neither: a local variable, a literal.
    Nothing,
    Unknown,
}

impl Target {
    fn of(field: Option<bool>, name: &str) -> Target {
        match field {
            Some(true) => Target::Field(name.to_string()),
            Some(false) => Target::Other,
            None => Target::Unknown,
        }
    }

    fn of_sigs(cx: &mut Typed, sigs: &[std::sync::Arc<Sig>], access: Access) -> Target {
        match sigs {
            // The one read first: those after it are what it overrides.
            [sig, ..] if sig.member || sigs.len() == 1 => Target::of(is_field(cx, sig, access), &sig.name),
            _ => Target::Unknown,
        }
    }
}

fn target(cx: &mut Typed, operand: u32, access: Access) -> Target {
    let f = cx.f;
    let tree = f.tree;
    match tree.k(operand) {
        K::Annotated => tree.last_child(operand).map_or(Target::Unknown, |e| target(cx, e, access)),
        K::NameRef => {
            let name = f.text(operand);
            match cx.sem.resolve_value(operand, name) {
                Val::Local(_) | Val::Classifier(_) | Val::Package(_) => Target::Nothing,
                Val::Member(m) => Target::of(is_field(cx, &m.sig, access), &m.sig.name),
                Val::NodeMember(node) => Target::of(is_field_node(cx, node, access), name_str(name)),
                Val::Top(sigs) => Target::of_sigs(cx, &sigs, access),
                Val::EnumEntry(class) => {
                    let name = name_str(name);
                    Target::of(is_entry_field(cx, &class, name), name)
                }
                Val::Unknown(_) => imported_entry(cx, operand).unwrap_or(Target::Unknown),
            }
        }
        K::DotQualified | K::SafeQualified => {
            let Some((receiver, selector)) = qualified_parts(f, operand) else { return Target::Unknown };
            if tree.k(selector) != K::NameRef {
                return Target::Other;
            }
            let name = name_str(f.text(selector));
            if let Qual::Class(class) = cx.sem.qualifier(receiver) {
                if let Some(field) = is_entry_field(cx, &class, name) {
                    return Target::of(Some(field), name);
                }
            }
            match cx.sem.selector_props(receiver, selector) {
                Ok(sigs) if !sigs.is_empty() => Target::of_sigs(cx, &sigs, access),
                _ => Target::Unknown,
            }
        }
        K::CallableRef => Target::Unknown,
        K::Call | K::ArrayAccess | K::Prefix | K::Postfix => Target::Other,
        _ => Target::Nothing,
    }
}

/// What a binary expression says to the detector.
enum Says {
    Sets,
    /// It is of another field, or of a method, and a field.
    Not,
    Nothing,
    Unknown,
}

fn says(cx: &mut Typed, binary: u32) -> Says {
    let f = cx.f;
    let op = f.op_kind(binary);
    // `a ?: b` is no binary expression to UAST.
    if op == T::Elvis {
        return Says::Nothing;
    }
    let (Some(left), Some(right)) = (f.tree.first_child(binary), f.tree.last_child(binary)) else { return Says::Unknown };
    // The side that is syntax first.
    let right = target(cx, right, Access::Read);
    if matches!(right, Target::Other | Target::Nothing) {
        return Says::Nothing;
    }
    let access = if is_assignment(op) { Access::Write } else { Access::Read };
    match (target(cx, left, access), right) {
        (Target::Nothing, _) => Says::Nothing,
        // Nothing to 2.11's detector; to 2.12's it is one that does not set, where this is a method.
        (Target::Other, Target::Field(_)) => Says::Not,
        (Target::Field(l), Target::Field(r)) if l == "currentState" && STATES.contains(&&*r) => Says::Sets,
        (Target::Field(_), Target::Field(_)) => Says::Not,
        _ => Says::Unknown,
    }
}

/// Whether lint certainly visits `first` before `second`, which is not inside it.
fn is_visited_before(f: &KtFile, first: u32, second: u32) -> bool {
    let tree = f.tree;
    let within = |n: u32, around: u32| std::iter::successors(Some(n), |&n| tree.parent_of(n)).any(|p| p == around);
    let Some(common) = std::iter::successors(Some(first), |&n| tree.parent_of(n)).find(|&p| within(second, p)) else { return false };
    let in_order = matches!(
        tree.k(common),
        K::Block | K::Binary | K::If | K::While | K::For | K::Try | K::When | K::ValueArgumentList | K::StringTemplate | K::DotQualified
    );
    common == first || (in_order && first < second)
}

/// Whether lint certainly visits the code at `n`: `is_visited`, and it is in nothing that has no
/// light declaration to start from (a `@JvmSynthetic` property, an accessor of a value class, a
/// block among a class's members, as after `get() { … };`, where a setter is a syntax error).
pub(super) fn is_surely_visited(f: &KtFile, n: u32) -> bool {
    let is_stray = |p: u32| f.tree.k(p) == K::Fun && f.name(p).is_none() && f.tree.parent_of(p).is_some_and(|b| matches!(f.tree.k(b), K::ClassBody | K::File));
    is_visited(f, n) && intent_null_action::is_visited(f, n) && !std::iter::successors(Some(n), |&n| f.tree.parent_of(n)).any(is_stray)
}

/// `package` and a class's name, as one.
pub(super) fn qualified(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

/// What a Java class of this file's package would be called that hides one the file names, where only
/// a star import or a default one gives it. The resolver does not know the project's Java
/// (`may_be_java`).
pub(super) fn hiding_names(cx: &mut Typed) -> FxSet<String> {
    let f = cx.f;
    let fs = cx.sem.fs;
    let names: FxSet<&str> = (0..f.tree.len()).filter(|&n| f.tree.k(n) == K::NameRef).map(|n| name_str(f.text(n))).collect();
    let is_star = |sc: &Scopes| sc.classes[..2].iter().all(Option::is_none) && sc.classes[2..].iter().any(Option::is_some);
    names.into_iter().filter(|name| is_star(&cx.sem.scan_scopes(fs, name))).map(|name| qualified(&fs.package, name)).collect()
}

/// `names`, as a fact holds them.
pub(super) fn joined(names: FxSet<String>) -> Vec<u8> {
    let mut names: Vec<String> = names.into_iter().collect();
    names.sort_unstable();
    names.join("\n").into_bytes()
}

/// Whether the project has a Java file of one of the `joined` classes.
pub(super) fn may_be_java(p: &Project, names: &[u8]) -> bool {
    let is = |class: &[u8], package: &[u8], name: &[u8]| match class.strip_prefix(package) {
        Some(rest) if !package.is_empty() => rest.strip_prefix(b".") == Some(name),
        _ => package.is_empty() && class == name,
    };
    p.core(core::JAVA_FILE).iter().any(|j| names.split(|&b| b == b'\n').any(|class| is(class, p.s(j.a), p.s(j.b))))
}

/// Whether `body` sets a `currentState` to the detector.
fn sets_current_state(cx: &mut Typed, body: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if !std::iter::once(body).chain(tree.descendants(body)).any(|n| tree.k(n) == K::NameRef && may_name(cx.imports(), f.text(n), &[b"currentState"])) {
        return false;
    }
    let binaries: Vec<u32> = std::iter::once(body).chain(tree.descendants(body)).filter(|&n| tree.k(n) == K::Binary && is_visited(f, n)).collect();
    let mut last = None;
    let mut others = Vec::new();
    for binary in binaries {
        match says(cx, binary) {
            Says::Sets if is_surely_visited(f, binary) => last = Some(binary),
            Says::Sets => others.push(binary),
            Says::Not | Says::Unknown => others.push(binary),
            Says::Nothing => {}
        }
    }
    let Some(last) = last else { return false };
    let inside = |n: u32| tree.descendants(last).any(|d| d == n);
    if !others.iter().all(|&o| inside(o) || is_visited_before(f, o, last)) {
        return false;
    }
    let checked = smart_casts::checked(cx, last);
    !smart_casts::may_be_retyped(cx, last, Some(last), &checked) && !smart_casts::may_be_assigned(cx, last, last)
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(callee) = callee_name_node(f, call) else { return };
        if !may_name(cx.imports(), f.text(callee), &[b"runTest"]) || !is_surely_visited(f, call) {
            return;
        }
        if function(cx, call).is_none_or(|(name, package)| &*name != "runTest" || package != TEST_PACKAGE) {
            return;
        }
        let body = cx.for_all_callees(call, |cx, c| Some(cx.arguments(call, c)?.into_iter().find(|&(_, i)| &*c.sig.params[i].name == "testBody")?.0));
        if body.is_some_and(|body| sets_current_state(cx, body)) {
            out.fact(FOUND, call, f.span(callee).0, &joined(hiding_names(cx)), b"", b"", 0);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        for found in p.own(FOUND) {
            if !may_be_java(p, p.s(found.a)) {
                out.report(&TEST_LIFECYCLE_OWNER_IN_COROUTINE, found, MESSAGE);
            }
        }
    }
}
