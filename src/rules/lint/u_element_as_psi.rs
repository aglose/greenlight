//! lint's `UElementAsPsiDetector`: a UAST element used where a PSI element is expected.
//!
//! Source: lint-checks `com/android/tools/lint/checks/UElementAsPsiDetector.kt`.
//! Issue: `UElementAsPsi` (Warning, on by default, category `Lint Implementation Issues`).
//!
//! Like `lint_detector`, a `platforms = JDK_SET` issue: under Gradle lint runs it only on a
//! non-Android module applying `com.android.lint`, and only on main sources (`JAVA_FILE_SCOPE`):
//! the model's `main` Java and Kotlin directories, else `src/main/java` and `src/main/kotlin`
//! (`finish`). The second pass does no type work in a file outside every such module
//! (`Check::admits`, which reads the build scripts as `Project::read_gradle_model` does).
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
    /// Per module directory (relative to the root): whether its build script makes a module
    /// `finish` keeps findings in (`may_apply_lint`).
    scripts: std::sync::RwLock<HashMap<Box<str>, bool>>,
}

const LINT_PLUGIN: &str = "com.android.lint";

thread_local! {
    /// The file `sem_file` decided for last (by its path's address and length), and whether it
    /// may be in a module applying `com.android.lint`.
    static ADMITTED: std::cell::Cell<(usize, usize, bool)> = const { std::cell::Cell::new((0, 0, false)) };
}

impl Check {
    /// Whether the build script in `dir` (relative to `root`) makes a module `finish` keeps
    /// findings in, as `Project::read_gradle_model` reads it: one applying `com.android.lint`
    /// and none of the Android plugins (the model may still make it an Android module).
    fn may_apply_lint(&self, root: &Path, dir: &str) -> bool {
        if let Some(&b) = self.scripts.read().unwrap_or_else(|e| e.into_inner()).get(dir) {
            return b;
        }
        let script = if dir.is_empty() { root.join("build.gradle.kts") } else { root.join(dir).join("build.gradle.kts") };
        let b = std::fs::read(&script).is_ok_and(|mut src| {
            // Without the id or a catalog's plugin, nothing to parse.
            if !contains(&src, LINT_PLUGIN.as_bytes()) && !contains(&src, b"libs.plugins.") {
                return false;
            }
            crate::engine::normalize_line_ends(&mut src);
            let mut kt = crate::kotlin::KtWorkspace::default();
            kt.parse_script(&src);
            let rel = script.to_string_lossy();
            let kf = KtFile::with_root(&rel, &src, &kt.lexed, &kt.tree, "", true);
            let mut sink = Sink::new();
            crate::rules::android::collect_gradle(&kf, &mut sink);
            let mut catalog: Option<String> = None;
            let (mut lint, mut android) = (false, false);
            let buf = &sink.facts;
            for fact in buf.facts.iter().filter(|x| x.owner == crate::rules::CORE && x.tag == core::GRADLE_PLUGIN) {
                let at = |s: Str| &buf.bytes[s.start as usize..(s.start + s.len) as usize];
                let id = String::from_utf8_lossy(at(fact.a)).into_owned();
                let id = match id.strip_prefix("libs.plugins.") {
                    Some(alias) => {
                        let catalog = catalog.get_or_insert_with(|| std::fs::read_to_string(root.join("gradle/libs.versions.toml")).unwrap_or_default());
                        crate::project::catalog_plugin(catalog, alias).unwrap_or(id.clone())
                    }
                    None => id,
                };
                lint |= id == LINT_PLUGIN;
                android |= matches!(id.as_str(), "com.android.application" | "com.android.library" | "com.android.kotlin.multiplatform.library" | "com.android.dynamic-feature");
            }
            lint && !android
        });
        self.scripts.write().unwrap_or_else(|e| e.into_inner()).insert(dir.into(), b);
        b
    }

    /// Whether the file `cx` looks at may be in a module applying `com.android.lint`, where
    /// `finish` keeps findings: one of its directories (its module's is the nearest holding a
    /// build script), or the module the model places it in, has a build script that may.
    fn admits(&self, cx: &Typed) -> bool {
        let (root, path) = (cx.root(), cx.f.path);
        if let Some((m, _)) = cx.model().and_then(|m| m.source_dir_for_file(path)) {
            if self.may_apply_lint(root, if m.dir == "." { "" } else { m.dir.as_str() }) {
                return true;
            }
        }
        let mut dir = path;
        loop {
            dir = match dir.rfind('/') {
                Some(i) => &dir[..i],
                None => "",
            };
            if self.may_apply_lint(root, dir) {
                return true;
            }
            if dir.is_empty() {
                return false;
            }
        }
    }

    /// Whether the file `cx` looks at is worth the type work: UAST is on the classpath
    /// (`createUastHandler`: nothing to report without it) and `admits` the file. Decided once
    /// per file, in `sem_file`; again here only if that did not run for the file.
    fn admitted(&self, cx: &mut Typed) -> bool {
        let key = (cx.f.path.as_ptr() as usize, cx.f.path.len());
        let (p, l, b) = ADMITTED.get();
        if (p, l) == key {
            return b;
        }
        let b = has_uast(cx) && self.admits(cx);
        ADMITTED.set((key.0, key.1, b));
        b
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::BinaryWithType, K::IsExpr, K::Binary, K::Property, K::ValueParameter, K::PropertyAccessor, K::Fun, K::Return, K::Call, K::DotQualified, K::SafeQualified]
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        if out.is_enabled(&U_ELEMENT_AS_PSI) {
            ADMITTED.set((0, 0, false));
            self.admitted(cx);
        }
    }

    fn sem_node(&self, cx: &mut Typed, node: u32, out: &mut Sink) {
        if !out.is_enabled(&U_ELEMENT_AS_PSI) {
            return;
        }
        // Only a module applying `com.android.lint` keeps a finding (`finish`), and only with
        // UAST on the classpath: no type work anywhere else.
        if !self.admitted(cx) {
            return;
        }
        let f = cx.f;
        let tree = f.tree;
        let (e, target) = match tree.k(node) {
            K::BinaryWithType | K::IsExpr => {
                let (Some(operand), Some(tr)) = (tree.first_child(node), tree.last_child(node)) else { return };
                if tree.k(tr) != K::TypeReference {
                    return;
                }
                (operand, Target::Cast(tr))
            }
            K::Binary if f.op_kind(node) == T::Eq => {
                let mut kids = tree.children(node).filter(|&c| tree.k(c) != K::OperationRef);
                let (Some(left), Some(right)) = (kids.next(), kids.next()) else { return };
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
            K::Call => {
                if value_args(f, node).next().is_none() {
                    return;
                }
                (node, Target::Args)
            }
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
                if psi_dim(cx, &t).is_some_and(|psi| psi >= 0 && expression_dim(cx, e, None) == Some(psi)) {
                    report(f, e, out);
                }
            }
            Target::Ref(tr) => {
                // A declaration's initializer, a return value or an expression body that is a
                // `!!` lint never reports (it does as an argument and as the value of `=`).
                if is_not_null_assertion(f, e) {
                    return;
                }
                let t = cx.sem.type_of_ref(tr);
                check(cx, e, &t, out);
            }
            Target::Assigned(left) => {
                if let Some(t) = assigned_type(cx, left) {
                    check(cx, e, &t, out);
                }
            }
            Target::Args => check_arguments(cx, e, out),
            Target::Receiver(receiver, selector) => check_receiver(cx, e, receiver, selector, out),
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let lint_module = |file: u32| {
            let m = p.module(file);
            m != u32::MAX && !p.in_test_sources(file) && main_source(p, file, m) && {
                let info = &p.module_info[m as usize];
                info.kind == ModuleKind::Unknown && info.plugins.iter().any(|x| x == LINT_PLUGIN)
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

/// Whether `file` is in the main source set of module `m`, which a Gradle lint run analyses:
/// in one of the model's Java or Kotlin `main` directories where the model has the module's,
/// else under the `java` and Kotlin plugins' `src/main/java` or `src/main/kotlin` (not, say,
/// `src/main/resources` or a directory of no source set).
fn main_source(p: &Project, file: u32, m: u32) -> bool {
    let rel = p.path(file);
    if let Some(model) = p.model.as_deref() {
        if let Some((_, sd)) = model.jvm_source_dir_for_file(rel) {
            return sd.set == "main" && matches!(sd.kind.as_str(), "java" | "kotlin");
        }
        let dir = p.modules[m as usize].as_str();
        if model.find_module(dir).is_some_and(|mm| !mm.jvm_source_dirs.is_empty()) {
            return false;
        }
    }
    let dir = p.modules[m as usize].as_str();
    let in_module = if dir.is_empty() { Some(rel) } else { rel.strip_prefix(dir).and_then(|r| r.strip_prefix('/')) };
    in_module.is_some_and(|r| r.starts_with("src/main/java/") || r.starts_with("src/main/kotlin/"))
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
fn check(cx: &mut Typed, e: u32, t: &Ty, out: &mut Sink) {
    let Some(psi) = psi_dim(cx, t) else { return };
    if psi >= 0 && expression_dim(cx, e, Some(t)) == Some(psi) {
        report(cx.f, e, out);
    }
}

/// `checkArguments`: each value argument against the parameter it is passed for, where every
/// declaration the call can mean agrees.
fn check_arguments(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let n = value_args(f, call).count();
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
        Some(v)
    });
    let Some(wanted) = wanted else { return };
    for (arg, t) in value_args(f, call).zip(wanted) {
        let (Some(t), Some(e)) = (t, arg_expression(f, arg)) else { continue };
        if f.own_token(arg, T::Mul).is_some() {
            continue;
        }
        check(cx, e, &t, out);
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
fn check_receiver(cx: &mut Typed, q: u32, receiver: u32, selector: u32, out: &mut Sink) {
    let f = cx.f;
    // The receiver's type, worked out once a declaration asks for it.
    let mut r: Option<Option<Ty>> = None;
    let decision = if f.tree.k(selector) == K::Call {
        cx.for_all_callees(selector, |cx, callee| receiver_decision(cx, receiver, &mut r, &callee.sig, true))
    } else {
        match cx.getter(selector) {
            Some(callee) => receiver_decision(cx, receiver, &mut r, &callee.sig, false),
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
fn receiver_type(cx: &mut Typed, receiver: u32) -> Option<Ty> {
    if expression_dim(cx, receiver, None)? != 0 {
        return None;
    }
    let t = cx.sem.flow_type(receiver).ty;
    Some(ty::with_null(t, ty::Null::NotNull))
}

/// For one declaration a call on `receiver` can mean: `Some(Some(call))` a finding (at the call
/// where `call`, else at the receiver), `Some(None)` none, `None` not known (and so none either).
/// `r` keeps the receiver's type once asked for (`None` inside where it is not a `UElement`).
fn receiver_decision(cx: &mut Typed, receiver: u32, r: &mut Option<Option<Ty>>, sig: &crate::sem::Sig, call: bool) -> Option<Option<bool>> {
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
        let rt = ty::with_null(rt.clone(), ty::Null::NotNull);
        let Ty::Class { .. } = rt else { return None };
        let found = match (cx.sem.as_super(&rt, U_ELEMENT), cx.sem.as_super(&rt, PSI_ELEMENT)) {
            (Ok(Some(_)), _) | (Err(()), Err(())) => return Some(None),
            (Err(()), Ok(Some(_))) => Some(false),
            _ => return None,
        };
        r.get_or_insert_with(|| receiver_type(cx, receiver)).as_ref()?;
        return Some(found);
    }
    // A member of a library class, not a member extension; not `Any`'s, which Kotlin calls
    // whatever class redeclares it.
    if sig.recv.is_some() || matches!(&*sig.name, "toString" | "hashCode" | "equals") {
        return None;
    }
    if psi_dim(cx, &ty::cls(&sig.owner))? != 0 {
        return Some(None);
    }
    let rt = r.get_or_insert_with(|| receiver_type(cx, receiver)).clone()?;
    let (members, complete) = cx.sem.members(&rt, &sig.name);
    if !complete {
        return None;
    }
    for m in members {
        if m.sig.kind != SigKind::Fun || m.sig.params.len() != sig.params.len() {
            continue;
        }
        match cx.sem.as_super(&ty::cls(&m.sig.owner), U_ELEMENT) {
            Err(()) => {}
            Ok(Some(_)) => return Some(None),
            Ok(None) => return None,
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
fn psi_dim(cx: &mut Typed, t: &Ty) -> Option<i32> {
    let (d, c) = dims(t)?;
    let Ty::Class { fq, .. } = c else { return None };
    if &**fq == PSI_MODIFIER_LIST_OWNER || &**fq == "kotlin.Nothing" {
        return Some(-1);
    }
    let c = ty::with_null(c.clone(), ty::Null::NotNull);
    match cx.sem.as_super(&c, PSI_ELEMENT) {
        Err(()) => return Some(-1),
        Ok(None) => return None,
        Ok(Some(_)) => {}
    }
    match cx.sem.as_super(&c, U_ELEMENT) {
        Err(()) => Some(d),
        Ok(None) => None,
        Ok(Some(_)) => Some(-1),
    }
}

/// `getDimIfUElementType` of an expression's type where it stands: the dimensions when the
/// component is a `UElement`, `-2` when it is not; `None` when not known, or where the code
/// would not compile with the expression as `target`.
fn expression_dim(cx: &mut Typed, e: u32, target: Option<&Ty>) -> Option<i32> {
    if !plain_shape(cx.f, e) {
        return None;
    }
    let FlowTy { ty: t, .. } = cx.sem.flow_type(e);
    if mentions_param(&t) {
        return None;
    }
    let (d, c) = dims(&t)?;
    let Ty::Class { fq, .. } = c else { return None };
    if &**fq == PSI_MODIFIER_LIST_OWNER || &**fq == "kotlin.Nothing" {
        return Some(-2);
    }
    let c = ty::with_null(c.clone(), ty::Null::NotNull);
    match cx.sem.as_super(&c, U_ELEMENT) {
        Err(()) => return Some(-2),
        Ok(None) => return None,
        Ok(Some(_)) => {}
    }
    if let Some(target) = target {
        let (_, tc) = dims(target)?;
        let tfq = ty::fq_of(tc)?;
        if !matches!(cx.sem.as_super(&c, tfq), Ok(Some(_))) {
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

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}
