//! lint's `SamDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/SamDetector.kt`.
//! Issues:
//! - ImplicitSamInstance: Implicit SAM Instances (kotlin-semantic)
//!
//! Reports when a Kotlin call to a `remove*`/`unregister*`/`stop*` instance-removal method
//! passes:
//! - a lambda or lambda-typed variable undergoing implicit SAM conversion to a functional
//!   interface (so the newly created wrapper instance will never match the added one);
//! - a freshly constructed object or SAM constructor instance (for single-argument calls);
//! - a callable reference (`::foo` / `this::foo`) passed as a `java.lang.Runnable` to a
//!   compiled `Handler`, `View`, `ViewTreeObserver`, or `Drawable.Callback` removal method.

use super::types::{Callee, Typed};
use crate::classpath as cp;
use crate::rules::prelude::*;
use crate::sem::infer::Val;
use crate::sem::stub::{flag, DeclKind};
use crate::sem::ty::{self, subst, Ty};
use crate::sem::{Cls, Local, SigKind};

pub const IMPLEMENTED: bool = true;

pub static IMPLICIT_SAM_INSTANCE: RuleMeta = RuleMeta {
    id: "ImplicitSamInstance",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&IMPLICIT_SAM_INSTANCE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

fn has_word_prefix(s: &str, prefix: &str) -> bool {
    if !s.starts_with(prefix) {
        return false;
    }
    match s[prefix.len()..].chars().next() {
        None => true,
        Some(c) => c.is_uppercase(),
    }
}

fn is_remove_method_name(name: &str) -> bool {
    has_word_prefix(name, "remove")
        || has_word_prefix(name, "unregister")
        || has_word_prefix(name, "stop")
}

fn paired_name(name: &str) -> String {
    match name {
        "remove" | "removeAll" => "add".to_string(),
        "removeCallbacks" => "postDelayed".to_string(),
        "unregister" => "register".to_string(),
        _ if name.starts_with("remove") => format!("add{}", &name["remove".len()..]),
        _ if name.starts_with("unregister") => name[2..].to_string(),
        _ if name.starts_with("stop") => format!("start{}", &name["stop".len()..]),
        _ => String::new(),
    }
}

fn is_function_ty(t: &Ty) -> bool {
    ty::fq_of(t).is_some_and(ty::is_fn_class)
}

/// Whether `t` is a functional interface eligible for Kotlin SAM conversion (a Java single
/// abstract method interface or a Kotlin `fun interface`).
fn is_functional_interface(cx: &mut Typed, t: &Ty) -> bool {
    let Some(fq) = ty::fq_of(t) else { return false };
    if ty::is_fn_class(fq) {
        return false;
    }
    // Kotlin `fun interface` in project source or library.
    match cx.sem.class(fq) {
        Some(Cls::Proj(id)) => {
            let d = cx.sem.w.decl(id);
            return d.kind == DeclKind::Interface && (d.flags & flag::FUN_INTERFACE) != 0;
        }
        Some(Cls::Lib(l)) => {
            if l.kind != cp::ClassKind::Interface {
                return false;
            }
            // Kotlin non-`fun` interfaces cannot be SAM-converted; Java interfaces with 1 abstract
            // method (and Kotlin `fun interface`s) can.
            if l.origin == cp::Origin::Kotlin && (l.flags & cp::class_flags::FUN_INTERFACE) == 0 {
                return false;
            }
        }
        None => return false,
    }
    let lin = cx.sem.lin(fq);
    if !lin.complete {
        return false;
    }
    let mut abstract_methods: Vec<(Box<str>, usize)> = Vec::new();
    for item in lin.items.iter() {
        let Some(ifq) = ty::fq_of(item) else { continue };
        let Some(Cls::Lib(l)) = cx.sem.class(ifq) else { continue };
        if l.kind != cp::ClassKind::Interface {
            continue;
        }
        for m in &l.members {
            if m.kind == cp::CallableKind::Fun
                && (m.flags & cp::callable_flags::ABSTRACT) != 0
                && (m.flags & cp::callable_flags::STATIC) == 0
                && !matches!(&*m.name, "equals" | "hashCode" | "toString")
            {
                let key = (m.name.clone(), m.params.len());
                if !abstract_methods.contains(&key) {
                    abstract_methods.push(key);
                }
            }
        }
    }
    abstract_methods.len() == 1
}

/// `SamDetector.isInstanceRemoval`: method name ends with `"Listener"`, OR its containing class
/// directly declares a method with `paired_name(method.name)` and `param_ty` is a class type.
fn is_instance_removal(cx: &mut Typed, callee: &Callee, param_ty: &Ty) -> bool {
    let name = &*callee.sig.name;
    if name.ends_with("Listener") {
        return true;
    }
    if !callee.sig.member || !matches!(param_ty, Ty::Class { .. }) {
        return false;
    }
    let paired = paired_name(name);
    if paired.is_empty() {
        return false;
    }
    match cx.sem.class(&callee.sig.owner) {
        Some(Cls::Proj(id)) => {
            let fs = &cx.sem.w.files[id.0 as usize];
            fs.decls
                .iter()
                .any(|d| d.parent == id.1 && d.kind == DeclKind::Fun && &*d.name == paired)
        }
        Some(Cls::Lib(l)) => l
            .members
            .iter()
            .any(|m| m.kind == cp::CallableKind::Fun && &*m.name == paired),
        None => false,
    }
}

/// Presentable type name (e.g. `Runnable`, `OnGlobalLayoutListener`, `MyListener<String>`).
fn presentable_type_name(t: &Ty) -> Option<String> {
    match t {
        Ty::Class { fq, args, .. } => {
            let simple = fq.rsplit('.').next().unwrap_or(fq);
            if args.is_empty() {
                Some(simple.to_string())
            } else {
                let mut rendered = Vec::with_capacity(args.len());
                for a in args {
                    rendered.push(presentable_type_name(&a.ty)?);
                }
                Some(format!("{simple}<{}>", rendered.join(", ")))
            }
        }
        _ => None,
    }
}

fn lower_first_ascii(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => format!("{}{}", c.to_lowercase(), chars.as_str()),
    }
}

/// Find the selector call of an expression (`pkg.Foo()` -> `Foo()`, `Foo()` -> `Foo()`).
fn find_selector_call(f: &KtFile, expr: u32) -> Option<u32> {
    let tree = f.tree;
    let e = deparenthesize(f, expr);
    match tree.k(e) {
        K::Call => Some(e),
        K::DotQualified | K::SafeQualified => {
            let sel = tree.last_child(e)?;
            (tree.k(sel) == K::Call).then_some(sel)
        }
        _ => None,
    }
}

/// Whether `call` is a constructor call (class constructor or SAM interface constructor).
fn is_constructor_call(cx: &mut Typed, call: u32) -> bool {
    let Ok(callees) = cx.callees(call) else { return false };
    !callees.is_empty() && callees.iter().all(|c| c.sig.kind == SigKind::Ctor)
}

fn is_compiled_runnable_remove_owner(cx: &mut Typed, owner: &str) -> bool {
    owner == "android.os.Handler"
        || cx.is_subclass_of(owner, "android.view.View")
        || cx.is_subclass_of(owner, "android.view.ViewTreeObserver")
        || cx.is_subclass_of(owner, "android.graphics.drawable.Drawable.Callback")
}

fn is_untyped_lambda_local(cx: &mut Typed, arg: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if tree.k(arg) != K::NameRef {
        return false;
    }
    let Val::Local(Local::Var(prop)) = cx.sem.resolve_value(arg, f.text(arg)) else {
        return false;
    };
    if tree.k(prop) != K::Property || declared_type(f, prop).is_some() {
        return false;
    }
    initializer(f, prop).is_some_and(|init| tree.k(deparenthesize(f, init)) == K::Lambda)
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
        let tree = f.tree;
        let Some(callee_name) = tree
            .first_child(call)
            .filter(|&c| tree.k(c) == K::NameRef)
            .map(|c| f.text_str(c).trim_matches('`'))
        else {
            return;
        };
        if !is_remove_method_name(callee_name) {
            return;
        }

        let Ok(callees) = cx.callees(call) else { return };
        if callees.len() != 1 {
            return;
        }
        let callee = &callees[0];
        if callee.sig.kind != SigKind::Fun {
            return;
        }
        let Some(mapped) = cx.arguments(call, callee) else { return };
        let arg_count = mapped.len();

        for (arg_expr, param_idx) in mapped {
            let arg = deparenthesize(f, arg_expr);
            let Some(param) = callee.sig.params.get(param_idx) else { continue };
            let param_ty = subst(&param.ty, &callee.env);

            // Callable references (`::foo` / `this::foo`): handled by `visitCallableReferenceExpression`
            // -> `checkLambda` (compiled Handler/View/ViewTreeObserver/Drawable.Callback with Runnable).
            if tree.k(arg) == K::CallableRef {
                if callee.sig.decl.is_none()
                    && callee.sig.member
                    && is_compiled_runnable_remove_owner(cx, &callee.sig.owner)
                    && ty::fq_of(&param_ty) == Some("java.lang.Runnable")
                {
                    out.report(
                        &IMPLICIT_SAM_INSTANCE,
                        arg,
                        f.span(arg).0,
                        "Implicit new `Runnable` instance being passed to method which ends up checking instance equality; this can lead to subtle bugs",
                    );
                }
                continue;
            }

            // Lambda literal or lambda-typed expression (`kotlin.Function*`): implicit SAM conversion.
            let is_lambda_lit = tree.k(arg) == K::Lambda;
            let has_lambda_type = is_lambda_lit
                || is_function_ty(&cx.sem.type_of(arg))
                || is_untyped_lambda_local(cx, arg);
            if has_lambda_type {
                if is_functional_interface(cx, &param_ty) && is_instance_removal(cx, callee, &param_ty) {
                    let Some(type_name) = presentable_type_name(&param_ty) else { continue };
                    let base_type = type_name.split('<').next().unwrap_or(&type_name);
                    let var_name = lower_first_ascii(base_type);
                    let text = f.text_str(arg);
                    let is_handler_or_view = callee.sig.member
                        && matches!(&*callee.sig.owner, "android.os.Handler" | "android.view.View");
                    let add_or_post = if is_handler_or_view { "post" } else { "add" };
                    let example = if is_lambda_lit {
                        format!("val {var_name} = {type_name} {text}")
                    } else {
                        format!("val {var_name} = {type_name} {{ {text}() }}")
                    };
                    out.report(
                        &IMPLICIT_SAM_INSTANCE,
                        arg,
                        f.span(arg).0,
                        format!(
                            "`{text}` is an implicit SAM conversion, so the instance you are removing here will not match anything. To fix this, use for example `{example}` and {add_or_post} and remove the `{var_name}` val instead."
                        ),
                    );
                    return;
                }
                continue;
            }

            // Single-argument call passing a newly constructed instance (`Runnable { }` or `MyListener()`).
            if arg_count == 1 {
                if let Some(ctor_call) = find_selector_call(f, arg) {
                    // lint 9.6 goes on only when the argument's type is a functional interface
                    // (`Runnable { }`), not a class (`Intent(…)`, `MyListener()`); lint reports
                    // an argument of no type too, which greenlight leaves alone.
                    if is_constructor_call(cx, ctor_call) && is_instance_removal(cx, callee, &param_ty) && {
                        let t = cx.sem.type_of(arg);
                        is_functional_interface(cx, &t)
                    } {
                        out.report(
                            &IMPLICIT_SAM_INSTANCE,
                            ctor_call,
                            f.span(ctor_call).0,
                            format!(
                                "This argument is a new instance so `{}` will not remove anything",
                                callee.sig.name
                            ),
                        );
                    }
                }
            }
        }
    }
}
