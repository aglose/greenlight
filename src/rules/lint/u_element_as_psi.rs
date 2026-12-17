//! lint's `UElementAsPsiDetector`: a UAST element used where a PSI element is expected.
//!
//! Source: lint-checks `com/android/tools/lint/checks/UElementAsPsiDetector.kt`.
//! Issue: `UElementAsPsi` (Warning, on by default, category `Lint Implementation Issues`).
//!
//! Like `lint_detector`, a `platforms = JDK_SET` issue: under Gradle lint runs it only on a
//! non-Android module applying `com.android.lint`, and only on main sources (`JAVA_FILE_SCOPE`):
//! the model's `main` Java and Kotlin directories, else `src/main/java` and `src/main/kotlin`
//! (`finish`). The second pass does no type work in a file `finish` would not keep findings of
//! (`Check::admits`, from the plugins pass one found the build scripts apply, read as
//! `Project::read_gradle_model` reads them).
//!
//! lint compares two numbers for an expression and the type it is used as: the array dimensions
//! of the expression's type when its innermost component is a `UElement` (`-2` otherwise), and
//! those of the expected type when its component is a `PsiElement` that is not a `UElement`
//! (`-1` otherwise); `PsiModifierListOwner` counts as neither. Equal numbers are a finding, at
//! the expression, once per element of a file. greenlight asks the same of:
//!
//! - the operand of `as`, `as?`, `is` and `!is`, against the type named;
//! - the value of `=`, against the declared type of the variable or property assigned;
//! - the initializer of a variable, property or parameter with a declared type;
//! - the value of a `return` or of an expression body, against the declared result of the
//!   function or property getter (not of a local or anonymous function: UAST makes those
//!   lambdas, whose result lint never matches);
//! - none of these three when the value is a `!!`, which lint reports only as an argument or as
//!   the value of `=`;
//! - a value argument of a call, against its parameter's declared type;
//! - `checkReceiver`, on an explicit receiver whose type is a `UElement`: a method (or a Java
//!   getter read as a property) of a `PsiElement` class that is not a `UElement` is reported at
//!   the call, and an extension function of the project on a `PsiElement` that is not a
//!   `UElement` at the receiver.
//!
//! The expression's type is the flow's, smart casts applied: a value smart cast to `PsiElement`
//! too has an intersection type, which lint never reports and the flow does not know. Outside a
//! cast the code compiles only where the expression's class is a subclass of the expected one,
//! and greenlight asks that too, so that code that does not compile is not reported.
//!
//! Left out (a miss, never an extra finding): parameters typed by a type parameter
//! (`<T : PsiElement>`) and expressions typed by one; `if`, `when`, `try` and `?:` expressions;
//! labelled returns; array element assignments; arguments of a superclass constructor call and
//! of an object's `invoke`; parameter defaults of a primary constructor; calls on an implicit
//! receiver, extension properties and library extensions; and a method that a `UElement` class
//! of the receiver's also declares (`UParameter.name`, which lint reports and `UVariable.name`,
//! which it does not, are told apart by how the compiler resolves intersection overrides).

use super::types::Typed;
use crate::project::ModuleKind;
use crate::rules::prelude::*;
use crate::sem::flow::FlowTy;
use crate::sem::infer::Val;
use crate::sem::solve::mentions_param;
use crate::sem::stub;
use crate::sem::ty::{self, Ty, Variance};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

pub const IMPLEMENTED: bool = true;

pub static U_ELEMENT_AS_PSI: RuleMeta = RuleMeta {
    id: "UElementAsPsi",
    origin: Origin::Lint,
    set: "Lint Implementation Issues",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&U_ELEMENT_AS_PSI];

pub static UNPORTED: &[(&str, &str)] = &[];

const MESSAGE: &str = "Do not use `UElement` as `PsiElement`";

/// A main-source finding that waits to learn its module.
const FINDING: u16 = 1;

const U_ELEMENT: &str = "org.jetbrains.uast.UElement";
const PSI_ELEMENT: &str = "com.intellij.psi.PsiElement";
/// `ALLOWED_PSI_TYPE`: compared by its canonical text, so the class itself and not its subclasses.
const PSI_MODIFIER_LIST_OWNER: &str = "com.intellij.psi.PsiModifierListOwner";

#[derive(Default)]
pub struct Check {
    /// Whether some module may be one `finish` keeps findings in (`LintModules::lint`): where
    /// none is, the second pass is over at a load per file.
    any: AtomicBool,
    /// The modules `finish` may keep findings in, from pass one's build scripts
    /// (`sem_prepare_gradle`); none before that ran.
    modules: RwLock<Arc<LintModules>>,
}

/// What `finish` will know of the modules, as far as the second pass needs it.
#[derive(Default)]
struct LintModules {
    /// `Project::modules`: the module directories, sorted.
    dirs: Vec<String>,
    /// Per module: whether its build scripts apply `com.android.lint` and none of the Android
    /// plugins, as `Project::read_gradle_model` reads them (the model may still make it an
    /// Android module, which `finish` then leaves out).
    lint: Vec<bool>,
}

const LINT_PLUGIN: &str = "com.android.lint";

impl Check {
    /// Whether the file `cx` looks at is one `finish` may keep findings in: its module (as
    /// `Project::module` places it) may apply `com.android.lint`, and the file is in the module's
    /// main sources (`lint_source`, as `finish` asks).
    fn admits(&self, cx: &Typed) -> bool {
        if !self.any.load(Ordering::Relaxed) {
            return false;
        }
        let lm = self.modules.read().unwrap_or_else(|e| e.into_inner()).clone();
        let (model, rel) = (cx.model(), cx.f.path);
        // `Project::build`, then `read_gradle_model`'s move of a file into the module whose
        // source directory the model has it in.
        let mut m = crate::project::module_of(&lm.dirs, rel);
        if let Some((mm, _)) = model.and_then(|md| md.source_dir_for_file(rel)) {
            let dir = if mm.dir == "." { "" } else { mm.dir.as_str() };
            if let Ok(i) = lm.dirs.binary_search_by(|d| d.as_str().cmp(dir)) {
                m = i as u32;
            }
        }
        m != u32::MAX && lm.lint[m as usize] && lint_source(model, rel, &lm.dirs[m as usize])
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn wants_gradle_plugins(&self) -> bool {
        true
    }

    /// The modules whose build scripts apply `com.android.lint` and no Android plugin, read from
    /// pass one's facts as `Project::read_gradle_model` reads them: those of each module's
    /// `build.gradle.kts` scripts, a catalog alias (`libs.plugins.x`) looked up in
    /// `gradle/libs.versions.toml`, read once.
    fn sem_prepare_gradle(&self, root: &Path, modules: &[String], plugins: &mut dyn Iterator<Item = (&str, &[u8])>) {
        let (mut lint, mut android) = (vec![false; modules.len()], vec![false; modules.len()]);
        let mut catalog: Option<String> = None;
        let mut aliases: HashMap<String, Option<String>> = HashMap::new();
        for (path, id) in plugins {
            let m = crate::project::module_of(modules, path);
            if m == u32::MAX || !path.ends_with("build.gradle.kts") {
                continue;
            }
            let id = String::from_utf8_lossy(id);
            let resolved = match id.strip_prefix("libs.plugins.") {
                Some(alias) => aliases
                    .entry(alias.to_string())
                    .or_insert_with(|| {
                        let catalog = catalog.get_or_insert_with(|| std::fs::read_to_string(root.join("gradle/libs.versions.toml")).unwrap_or_default());
                        crate::project::catalog_plugin(catalog, alias)
                    })
                    .clone(),
                None => None,
            };
            let id = resolved.as_deref().unwrap_or(&id);
            lint[m as usize] |= id == LINT_PLUGIN;
            android[m as usize] |= matches!(id, "com.android.application" | "com.android.library" | "com.android.kotlin.multiplatform.library" | "com.android.dynamic-feature");
        }
        let lint: Vec<bool> = lint.iter().zip(&android).map(|(&l, &a)| l && !a).collect();
        let any = lint.contains(&true);
        let dirs = if any { modules.to_vec() } else { Vec::new() };
        *self.modules.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(LintModules { dirs, lint });
        self.any.store(any, Ordering::Relaxed);
    }

    /// Only a module applying `com.android.lint` keeps a finding, and only in its main sources
    /// (`finish`), and only with UAST on the classpath (`createUastHandler`: nothing to report
    /// without it): no type work anywhere else. The nodes are looked at here, in order, rather
    /// than per node by the engine, so that a file outside costs one look.
    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        if !out.is_enabled(&U_ELEMENT_AS_PSI) || !self.admits(cx) || !has_uast(cx) {
            return;
        }
        let tree = cx.f.tree;
        let mut roles = Roles::default();
        for n in 0..tree.len() {
            if matches!(tree.k(n), K::BinaryWithType | K::IsExpr | K::Binary | K::Property | K::ValueParameter | K::PropertyAccessor | K::Fun | K::Return | K::Call | K::DotQualified | K::SafeQualified) {
                visit(cx, &mut roles, n, out);
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let model = p.model.as_deref();
        // The facts come by file: the last file's answer is kept.
        let mut last: Option<(u32, bool)> = None;
        let mut lint_module = |file: u32| match last {
            Some((f, b)) if f == file => b,
            _ => {
                let m = p.module(file);
                let b = m != u32::MAX && {
                    let info = &p.module_info[m as usize];
                    info.kind == ModuleKind::Unknown && info.plugins.iter().any(|x| x == LINT_PLUGIN)
                } && lint_source(model, p.path(file), &p.modules[m as usize]);
                last = Some((file, b));
                b
            }
        };
        // `reportedElements`: once per element of a file.
        let mut seen: HashSet<(u32, u32, u64)> = HashSet::new();
        for fact in p.own(FINDING) {
            if lint_module(fact.file) && seen.insert((fact.file, fact.off, fact.n)) {
                out.report(&U_ELEMENT_AS_PSI, fact, MESSAGE.to_string());
            }
        }
    }
}

/// Whether the file at `rel`, of the module in `dir`, is one a Gradle lint run analyses
/// (`JAVA_FILE_SCOPE`): not in a test source set (`Project::in_test_sources`), and in the main
/// source set (`main_source`).
fn lint_source(model: Option<&crate::model::Model>, rel: &str, dir: &str) -> bool {
    !crate::project::in_test_sources_at(model, rel) && main_source(model, rel, dir)
}

/// Whether the file at `rel` is in the main source set of the module in `dir`: in one of the
/// model's Java or Kotlin `main` directories where the model has the module's, else under the
/// `java` and Kotlin plugins' `src/main/java` or `src/main/kotlin` (not, say,
/// `src/main/resources` or a directory of no source set).
fn main_source(model: Option<&crate::model::Model>, rel: &str, dir: &str) -> bool {
    if let Some(model) = model {
        if let Some((_, sd)) = model.jvm_source_dir_for_file(rel) {
            return sd.set == "main" && matches!(sd.kind.as_str(), "java" | "kotlin");
        }
        if model.find_module(dir).is_some_and(|mm| !mm.jvm_source_dirs.is_empty()) {
            return false;
        }
    }
    let in_module = if dir.is_empty() { Some(rel) } else { rel.strip_prefix(dir).and_then(|r| r.strip_prefix('/')) };
    in_module.is_some_and(|r| r.starts_with("src/main/java/") || r.starts_with("src/main/kotlin/"))
}

/// One node of an admitted file: what lint compares there, if anything.
fn visit(cx: &mut Typed, roles: &mut Roles, node: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    // An expression that is not of a plain shape has no `expression_dim`, and so no finding:
    // checked before any type is worked out.
    let (e, target) = match tree.k(node) {
        K::BinaryWithType | K::IsExpr => {
            let (Some(operand), Some(tr)) = (tree.first_child(node), tree.last_child(node)) else { return };
            if tree.k(tr) != K::TypeReference || !plain_shape(f, operand) {
                return;
            }
            (operand, Target::Cast(tr))
        }
        K::Binary if f.op_kind(node) == T::Eq => {
            let mut kids = tree.children(node).filter(|&c| tree.k(c) != K::OperationRef);
            let (Some(left), Some(right)) = (kids.next(), kids.next()) else { return };
            if !plain_shape(f, right) {
                return;
            }
            (right, Target::Assigned(left))
        }
        K::Property | K::ValueParameter => {
            // A delegate (`by`) is no initializer.
            let (Some(init), Some(tr)) = (initializer(f, node), declared_type(f, node)) else { return };
            (init, Target::Ref(tr))
        }
        K::PropertyAccessor => {
            if !stub::is_getter(f, node) || f.own_token(node, T::Eq).is_none() {
                return;
            }
            let Some(body) = tree.last_child(node).filter(|&c| is_expression(tree.k(c))) else { return };
            let Some(tr) = tree.parent_of(node).and_then(|p| declared_type(f, p)) else { return };
            (body, Target::Ref(tr))
        }
        K::Fun => {
            if body_block(f, node).is_some() || !is_method(f, node) {
                return;
            }
            let (Some(body), Some(tr)) = (body_expression(f, node), stub::receiver_and_type(f, node).1) else { return };
            (body, Target::Ref(tr))
        }
        K::Return => {
            if tree.child(node, K::LabelQualifier).is_some() {
                return;
            }
            let Some(value) = tree.children(node).find(|&c| is_expression(tree.k(c))) else { return };
            let Some(tr) = return_type(f, node) else { return };
            (value, Target::Ref(tr))
        }
        K::Call => (node, Target::Args),
        K::DotQualified | K::SafeQualified => {
            let Some((receiver, selector)) = qualified_parts(f, node) else { return };
            if !matches!(tree.k(selector), K::Call | K::NameRef) || !plain_shape(f, receiver) {
                return;
            }
            (node, Target::Receiver(receiver, selector))
        }
        _ => return,
    };
    match target {
        Target::Cast(tr) => {
            let t = cx.sem.type_of_ref(tr);
            if psi_dim(cx, roles, &t).is_some_and(|psi| psi >= 0 && expression_dim(cx, roles, e, None) == Some(psi)) {
                report(f, e, out);
            }
        }
        Target::Ref(tr) => {
            // A declaration's initializer, a return value or an expression body that is a
            // `!!` lint never reports (it does as an argument and as the value of `=`).
            if is_not_null_assertion(f, e) || !plain_shape(f, e) {
                return;
            }
            let t = cx.sem.type_of_ref(tr);
            check(cx, roles, e, &t, out);
        }
        Target::Assigned(left) => {
            if let Some(t) = assigned_type(cx, left) {
                check(cx, roles, e, &t, out);
            }
        }
        Target::Args => check_arguments(cx, roles, e, out),
        Target::Receiver(receiver, selector) => check_receiver(cx, roles, e, receiver, selector, out),
    }
}

/// Whether a class is a `UElement` and whether it is a `PsiElement` (`Sem::as_super` of the
/// class against each): `Some(true)` it is, `Some(false)` it is not, `None` not known.
#[derive(Clone, Copy)]
struct Role {
    u: Option<bool>,
    psi: Option<bool>,
}

/// `Role`s by class, for one file (`Sem::lin`, which they are read from, answers per file
/// where a name is declared more than once).
#[derive(Default)]
struct Roles(HashMap<Box<str>, Role>);

/// The `Role` of the class `fq`, from one look at its supertypes.
fn role(cx: &mut Typed, roles: &mut Roles, fq: &str) -> Role {
    if let Some(&r) = roles.0.get(fq) {
        return r;
    }
    let lin = cx.sem.lin(fq);
    let (mut u, mut psi) = (fq == U_ELEMENT, fq == PSI_ELEMENT);
    for item in &lin.items {
        u |= ty::is_class(item, U_ELEMENT);
        psi |= ty::is_class(item, PSI_ELEMENT);
    }
    let otherwise = if lin.complete { Some(false) } else { None };
    let r = Role { u: if u { Some(true) } else { otherwise }, psi: if psi { Some(true) } else { otherwise } };
    roles.0.insert(fq.into(), r);
    r
}

/// Whether the class `fq` is `target` or a subclass of it (`Sem::as_super` gives a type).
fn is_sub(cx: &mut Typed, fq: &str, target: &str) -> bool {
    fq == target || cx.sem.lin(fq).items.iter().any(|item| ty::is_class(item, target))
}

/// What an expression is used as.
enum Target {
    /// The type named by an `as` / `is`.
    Cast(u32),
    /// A declared type.
    Ref(u32),
    /// The declared type of what is assigned.
    Assigned(u32),
    /// The parameters of a call, for its arguments.
    Args,
    /// What a call (or a Java getter read as a property) on an explicit receiver resolves to.
    Receiver(u32, u32),
}

/// A finding at the element `e`. `call`: the element is a call, which lint places from the start
/// of its receiver; it is another element than the expression that starts there.
fn report_at(f: &KtFile, e: u32, call: bool, out: &mut Sink) {
    out.fact(FINDING, e, f.span(e).0, b"", b"", b"", u64::from(call));
}

fn report(f: &KtFile, e: u32, out: &mut Sink) {
    report_at(f, e, false, out);
}

/// `e!!`, in parentheses or not.
fn is_not_null_assertion(f: &KtFile, e: u32) -> bool {
    let e = deparenthesize(f, e);
    f.tree.k(e) == K::Postfix && f.op_kind(e) == T::ExclExcl
}

/// `hasUastOnClasspath`.
fn has_uast(cx: &mut Typed) -> bool {
    cx.sem.class(U_ELEMENT).is_some() && cx.sem.class(PSI_ELEMENT).is_some()
}

/// The initializer of a property or parameter: the expression after its `=`.
fn initializer(f: &KtFile, decl: u32) -> Option<u32> {
    if f.tree.child(decl, K::PropertyDelegate).is_some() {
        return None;
    }
    crate::rules::psi::initializer(f, decl)
}

/// A function UAST makes a method of: declared in a file or a class body, not a local or an
/// anonymous function (a lambda to UAST).
fn is_method(f: &KtFile, fun: u32) -> bool {
    f.name_node(fun).is_some() && f.tree.parent_of(fun).is_some_and(|p| matches!(f.tree.k(p), K::File | K::ClassBody))
}

/// The declared result of what a `return` returns from, when that is a method or a getter.
fn return_type(f: &KtFile, ret: u32) -> Option<u32> {
    let owner = f.tree.ancestor(ret, &[K::Fun, K::PropertyAccessor, K::ClassInitializer, K::SecondaryConstructor])?;
    match f.tree.k(owner) {
        K::Fun if is_method(f, owner) => stub::receiver_and_type(f, owner).1,
        K::PropertyAccessor if stub::is_getter(f, owner) => f.tree.parent_of(owner).and_then(|p| declared_type(f, p)),
        _ => None,
    }
}

/// The declared type of the variable or property `left` names, for `left = …`: a simple name, or
/// `this.name`.
fn assigned_type(cx: &mut Typed, left: u32) -> Option<Ty> {
    let f = cx.f;
    let tree = f.tree;
    let name = match tree.k(left) {
        K::NameRef => left,
        K::DotQualified => {
            let (receiver, selector) = qualified_parts(f, left)?;
            if tree.k(receiver) != K::This || tree.child(receiver, K::LabelQualifier).is_some() || tree.k(selector) != K::NameRef {
                return None;
            }
            selector
        }
        _ => return None,
    };
    let v = cx.sem.resolve_value(name, f.text(name));
    if name != left && !matches!(v, Val::Member(_) | Val::NodeMember(_)) {
        return None;
    }
    match v {
        Val::Local(_) | Val::Member(_) | Val::NodeMember(_) | Val::Top(_) => Some(cx.sem.val_type(&v)),
        _ => None,
    }
}

/// An expression used as type `t`, outside a cast.
fn check(cx: &mut Typed, roles: &mut Roles, e: u32, t: &Ty, out: &mut Sink) {
    let Some(psi) = psi_dim(cx, roles, t) else { return };
    if psi >= 0 && expression_dim(cx, roles, e, Some(t)) == Some(psi) {
        report(cx.f, e, out);
    }
}

/// `checkArguments`: each value argument against the parameter it is passed for, where every
/// declaration the call can mean agrees.
fn check_arguments(cx: &mut Typed, roles: &mut Roles, call: u32, out: &mut Sink) {
    let f = cx.f;
    // Per argument: whether it can be reported at all, an expression of a plain shape (what
    // `expression_dim` asks) that is not spread (`*a`).
    let open: Vec<bool> = value_args(f, call).map(|arg| f.own_token(arg, T::Mul).is_none() && arg_expression(f, arg).is_some_and(|e| plain_shape(f, e))).collect();
    if !open.contains(&true) {
        return;
    }
    let n = open.len();
    // Per argument: the parameter's type, where it is a `PsiElement` (by `psi_dim`).
    let wanted = cx.for_all_callees(call, |cx, callee| {
        // A value of a function type called: lint's parameter is `invoke`'s, of a type parameter.
        if callee.sig.flags & stub::flag::FN_INVOKE != 0 || ty::is_fn_class(&callee.sig.owner) {
            return None;
        }
        let args = cx.arguments(call, callee)?;
        let mut v: Vec<Option<Ty>> = Vec::with_capacity(n);
        for (_, i) in args.into_iter().take(n) {
            let p = callee.sig.params.get(i)?;
            // `getParameterForArgument` gives a vararg parameter its array type, which an
            // argument passed into it never matches; a type parameter is not followed.
            if p.vararg || mentions_param(&p.ty) || !matches!(p.ty, Ty::Class { .. }) || ty::fn_parts(&p.ty).is_some() {
                v.push(None);
                continue;
            }
            v.push(Some(p.ty.clone()));
        }
        // No argument this declaration has a `PsiElement` parameter for can be reported: none
        // is, whatever the others say (the answers must be equal), so there is no need to ask.
        if !v.iter().zip(&open).any(|(t, &open)| open && t.as_ref().is_some_and(|t| psi_dim(cx, roles, t).is_some_and(|d| d >= 0))) {
            return None;
        }
        Some(v)
    });
    let Some(wanted) = wanted else { return };
    for (arg, t) in value_args(f, call).zip(wanted) {
        let (Some(t), Some(e)) = (t, arg_expression(f, arg)) else { continue };
        if f.own_token(arg, T::Mul).is_some() {
            continue;
        }
        check(cx, roles, e, &t, out);
    }
}

/// `checkReceiver`, for an explicit receiver whose type is a `UElement`:
///
/// - a method (or a Java getter read as a property) declared in a `PsiElement` class that is not
///   a `UElement` is reported at the call, unless the receiver's class has a method of that name
///   and arity from a `UElement` class (lint's `ALLOWED_REDEFINITION` and the redefinitions it
///   finds, and the overloads and intersections whose resolution greenlight cannot be sure of);
/// - an extension function of this project whose receiver is a `PsiElement` and not a `UElement`
///   is reported at the receiver.
///
/// Calls on an implicit receiver, extension properties and library extensions are left out.
fn check_receiver(cx: &mut Typed, roles: &mut Roles, q: u32, receiver: u32, selector: u32, out: &mut Sink) {
    let f = cx.f;
    // The receiver's type, worked out once a declaration asks for it.
    let mut r: Option<Option<Ty>> = None;
    let decision = if f.tree.k(selector) == K::Call {
        cx.for_all_callees(selector, |cx, callee| receiver_decision(cx, roles, receiver, &mut r, &callee.sig, true))
    } else {
        match cx.getter(selector) {
            Some(callee) => receiver_decision(cx, roles, receiver, &mut r, &callee.sig, false),
            None => None,
        }
    };
    match decision {
        Some(Some(true)) => report_at(f, q, true, out),
        Some(Some(false)) => report_at(f, receiver, false, out),
        _ => {}
    }
}

/// The receiver's type when it is a `UElement`, not an array.
fn receiver_type(cx: &mut Typed, roles: &mut Roles, receiver: u32) -> Option<Ty> {
    if !plain_shape(cx.f, receiver) {
        return None;
    }
    let t = cx.sem.flow_type(receiver).ty;
    if type_dim(cx, roles, &t, None)? != 0 {
        return None;
    }
    Some(ty::with_null(t, ty::Null::NotNull))
}

/// For one declaration a call on `receiver` can mean: `Some(Some(call))` a finding (at the call
/// where `call`, else at the receiver), `Some(None)` none, `None` not known (and so none either).
/// `r` keeps the receiver's type once asked for (`None` inside where it is not a `UElement`).
fn receiver_decision(cx: &mut Typed, roles: &mut Roles, receiver: u32, r: &mut Option<Option<Ty>>, sig: &crate::sem::Sig, call: bool) -> Option<Option<bool>> {
    use crate::sem::SigKind;
    if sig.kind != SigKind::Fun || sig.flags & (stub::flag::STATIC | stub::flag::FN_INVOKE) != 0 {
        return Some(None);
    }
    if !sig.member {
        // An extension: lint asks UAST for the function, which it has for this project's.
        let Some(rt) = sig.recv.as_ref() else { return Some(None) };
        if !call || sig.decl.is_none() || mentions_param(rt) {
            return None;
        }
        let Ty::Class { fq, .. } = rt else { return None };
        let role = role(cx, roles, fq);
        let found = match (role.u, role.psi) {
            (Some(true), _) | (Some(false), Some(false)) => return Some(None),
            (Some(false), Some(true)) => Some(false),
            _ => return None,
        };
        if r.is_none() {
            *r = Some(receiver_type(cx, roles, receiver));
        }
        r.as_ref()?.as_ref()?;
        return Some(found);
    }
    // A member of a library class, not a member extension; not `Any`'s, which Kotlin calls
    // whatever class redeclares it.
    if sig.recv.is_some() || matches!(&*sig.name, "toString" | "hashCode" | "equals") {
        return None;
    }
    if psi_dim(cx, roles, &ty::cls(&sig.owner))? != 0 {
        return Some(None);
    }
    if r.is_none() {
        *r = Some(receiver_type(cx, roles, receiver));
    }
    let rt = r.as_ref()?.clone()?;
    let (members, complete) = cx.sem.members(&rt, &sig.name);
    if !complete {
        return None;
    }
    for m in members {
        if m.sig.kind != SigKind::Fun || m.sig.params.len() != sig.params.len() {
            continue;
        }
        match role(cx, roles, &m.sig.owner).u {
            Some(false) => {}
            Some(true) => return Some(None),
            None => return None,
        }
    }
    Some(Some(true))
}

/// The array dimensions and the innermost component of a type; `None` where a dimension is not
/// a plain one (`Array<in T>`, `Array<*>`).
fn dims(t: &Ty) -> Option<(i32, &Ty)> {
    let mut t = t;
    let mut d = 0;
    while let Ty::Class { fq, args, .. } = t {
        if &**fq != "kotlin.Array" {
            break;
        }
        let [a] = args.as_slice() else { return None };
        if !matches!(a.variance, Variance::Inv | Variance::Out) {
            return None;
        }
        t = &a.ty;
        d += 1;
    }
    Some((d, t))
}

/// `getDimIfPsiElementType`: the dimensions when the component is a `PsiElement` and not a
/// `UElement`, `-1` when it is not; `None` when not known.
fn psi_dim(cx: &mut Typed, roles: &mut Roles, t: &Ty) -> Option<i32> {
    let (d, c) = dims(t)?;
    let Ty::Class { fq, .. } = c else { return None };
    if &**fq == PSI_MODIFIER_LIST_OWNER || &**fq == "kotlin.Nothing" {
        return Some(-1);
    }
    let role = role(cx, roles, fq);
    match role.psi {
        Some(false) => return Some(-1),
        None => return None,
        Some(true) => {}
    }
    match role.u {
        Some(false) => Some(d),
        None => None,
        Some(true) => Some(-1),
    }
}

/// `getDimIfUElementType` of an expression's type where it stands: the dimensions when the
/// component is a `UElement`, `-2` when it is not; `None` when not known, or where the code
/// would not compile with the expression as `target`.
fn expression_dim(cx: &mut Typed, roles: &mut Roles, e: u32, target: Option<&Ty>) -> Option<i32> {
    if !plain_shape(cx.f, e) {
        return None;
    }
    let FlowTy { ty: t, .. } = cx.sem.flow_type(e);
    type_dim(cx, roles, &t, target)
}

/// `expression_dim` of an expression of type `t`.
fn type_dim(cx: &mut Typed, roles: &mut Roles, t: &Ty, target: Option<&Ty>) -> Option<i32> {
    if mentions_param(t) {
        return None;
    }
    let (d, c) = dims(t)?;
    let Ty::Class { fq, .. } = c else { return None };
    if &**fq == PSI_MODIFIER_LIST_OWNER || &**fq == "kotlin.Nothing" {
        return Some(-2);
    }
    match role(cx, roles, fq).u {
        Some(false) => return Some(-2),
        None => return None,
        Some(true) => {}
    }
    if let Some(target) = target {
        let (_, tc) = dims(target)?;
        let tfq = ty::fq_of(tc)?;
        if !is_sub(cx, fq, tfq) {
            return None;
        }
    }
    Some(d)
}

/// An expression whose type greenlight has as the compiler does: a name, `this`, a member
/// chain, a call, `!!`, a cast, in parentheses or not. Not `if`, `when`, `try` or `?:`, whose
/// type the compiler infers from both sides and from what is expected.
fn plain_shape(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    match tree.k(e) {
        K::NameRef | K::This | K::Call | K::ArrayAccess | K::BinaryWithType => true,
        K::DotQualified | K::SafeQualified => tree.children(e).nth(1).is_some_and(|s| matches!(tree.k(s), K::NameRef | K::Call)),
        K::Postfix => f.op_kind(e) == T::ExclExcl && tree.first_child(e).is_some_and(|c| plain_shape(f, c)),
        K::Parenthesized => tree.last_child(e).is_some_and(|c| plain_shape(f, c)),
        _ => false,
    }
}
