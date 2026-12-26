//! lint's `SecretDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/SecretDetector.kt`.
//! Issues:
//! - SecretInSource: Secret in source code (kotlin-syntactic)
//!
//! lint visits each constructor call of `com.google.ai.client.generativeai.GenerativeModel` and
//! looks at the argument for parameter 1 (`apiKey`, positional or named), parentheses stripped. It
//! reports at that argument when it is a string literal (a template with one literal part) longer
//! than 30 characters starting with `AIza`; or a reference to a local variable whose initializer
//! is one; or a reference to a field (a property, `const` or not) whose initializer is one, unless
//! the field's file name starts with `BuildConfig` or the field is suppressed for this issue, and
//! only when the field is in the same file (in another file only in a Gradle project, for fields
//! in its main source folders).
//!
//! What greenlight decides from source:
//! - the class by the file's imports (or written in full);
//! - the reference, resolved by Kotlin's scoping within the file: locals and parameters of the
//!   enclosing functions and lambdas; then properties of the enclosing classes (and their
//!   companions; a `val`/`var` parameter of the primary constructor is a field whose
//!   initializer is its default value); then top-level properties of the file. `this.NAME`, `Object.NAME` and
//!   `Class.NAME` (a companion's) of the file's own top-level declarations too.
//!   Not reported where the source does not settle it: a name that an enclosing class with
//!   supertypes may inherit, a name inside a lambda that may have a receiver (any lambda but those
//!   of `lazy`, `let`, `also` and `remember`), an imported name, a field in another file (lint's
//!   Gradle-only branch), a field with any `@Suppress`/`@SuppressLint` on it or around it (lint
//!   asks its driver whether that suppresses this issue).
//!
//! Java sources are not parsed by greenlight; this port is for Kotlin.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static SECRET_IN_SOURCE: RuleMeta = RuleMeta {
    id: "SecretInSource",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&SECRET_IN_SOURCE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const MODEL: &str = "com.google.ai.client.generativeai.GenerativeModel";
const MESSAGE: &str = "This argument looks like an API key that has come from source code; API keys should not be included in source code";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"GenerativeModel")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() || !is_model(f, n) {
            return;
        }
        let args: Vec<u32> = value_args(f, n).collect();
        let named = args.iter().copied().find(|&a| f.tree.child(a, K::ValueArgumentName).is_some_and(|x| f.text(x) == b"apiKey"));
        let arg = match named {
            Some(a) => a,
            // Positional: the second argument, after a first one in its place.
            None => match args.get(1) {
                Some(&a) if !is_named_arg(f, a) && f.tree.child(args[0], K::ValueArgumentName).is_none_or(|x| f.text(x) == b"modelName") => a,
                _ => return,
            },
        };
        let Some(e) = arg_expression(f, arg) else { return };
        let e = strip_parens(f, e);
        let secret = match f.tree.k(e) {
            K::StringTemplate => is_key(f, e),
            K::NameRef | K::DotQualified => match resolve(f, e) {
                Some(init) => is_key(f, strip_parens(f, init)),
                None => false,
            },
            _ => false,
        };
        if secret {
            out.report(&SECRET_IN_SOURCE, e, f.span(e).0, MESSAGE);
        }
    }
}

fn strip_parens(f: &KtFile, mut e: u32) -> u32 {
    while f.tree.k(e) == K::Parenthesized {
        match f.tree.first_child(e) {
            Some(c) => e = c,
            None => break,
        }
    }
    e
}

/// The call names the class, by the imports or in full.
fn is_model(f: &KtFile, call: u32) -> bool {
    match f.tree.parent_of(call) {
        Some(p) if f.tree.k(p) == K::DotQualified && f.tree.last_child(p) == Some(call) => {
            let recv = f.tree.first_child(p).unwrap();
            f.text(recv) == b"com.google.ai.client.generativeai"
        }
        Some(p) if matches!(f.tree.k(p), K::SafeQualified | K::CallableRef) => false,
        _ => refers_to(f, b"GenerativeModel", MODEL),
    }
}

/// A string literal (one literal part) of more than 30 characters starting with `AIza`.
fn is_key(f: &KtFile, e: u32) -> bool {
    if f.tree.k(e) != K::StringTemplate {
        return false;
    }
    let mut kids = f.tree.children(e);
    let (Some(only), None) = (kids.next(), kids.next()) else { return false };
    if f.tree.k(only) != K::LiteralStringEntry {
        return false;
    }
    let text = f.text(only);
    text.starts_with(b"AIza") && std::str::from_utf8(text).is_ok_and(|s| s.encode_utf16().count() > 30)
}

/// The initializer of the local variable or same-file field a reference resolves to, when that
/// is certain.
fn resolve(f: &KtFile, e: u32) -> Option<u32> {
    let file_name = f.path.rsplit('/').next().unwrap_or(f.path);
    let field_ok = !file_name.starts_with("BuildConfig");
    if f.tree.k(e) == K::DotQualified {
        let (recv, sel) = qualified_parts(f, e)?;
        if f.tree.k(sel) != K::NameRef {
            return None;
        }
        let name = f.text(sel);
        let class = match f.tree.k(recv) {
            K::This if f.tree.child(recv, K::LabelQualifier).is_none() => f.tree.ancestor(e, &[K::Class, K::ObjectDeclaration])?,
            K::NameRef => {
                let holder = f.text(recv);
                if imported(f, holder).is_some() {
                    return None;
                }
                f.tree.children(0).find(|&d| matches!(f.tree.k(d), K::Class | K::ObjectDeclaration) && f.name(d) == Some(holder))?
            }
            _ => return None,
        };
        let prop = if f.tree.k(recv) == K::This {
            member(f, class, name, false)?
        } else if f.tree.k(class) == K::ObjectDeclaration {
            member(f, class, name, false)?
        } else {
            companion_member(f, class, name)?
        };
        return if field_ok { field_initializer(f, prop) } else { None };
    }

    let name = f.text(e);
    let mut child = e;
    let mut receiver_lambda = false;
    let mut inherits = false;
    let mut p = f.tree.parent_of(e);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Block => {
                // Declarations before the statement holding the reference.
                let mut found = None;
                for s in f.tree.children(a) {
                    if s == child {
                        break;
                    }
                    match f.tree.k(s) {
                        K::Property if f.name(s) == Some(name) => found = Some(Some(s)),
                        K::DestructuringDeclaration => {
                            if f.tree.children(s).any(|d| f.tree.k(d) == K::DestructuringEntry && f.name(d) == Some(name)) {
                                found = Some(None);
                            }
                        }
                        K::Fun | K::Class | K::ObjectDeclaration if f.name(s) == Some(name) => found = Some(None),
                        _ => {}
                    }
                }
                if let Some(local) = found {
                    let local = local?;
                    if f.tree.child(local, K::PropertyDelegate).is_some() {
                        return None;
                    }
                    return initializer(f, local);
                }
            }
            K::Fun | K::SecondaryConstructor | K::PropertyAccessor | K::Catch | K::For | K::FunctionLiteral => {
                let params = f.tree.child(a, K::ValueParameterList).map(|l| f.tree.descendants(l)).unwrap_or(0..0);
                if params.clone().any(|x| matches!(f.tree.k(x), K::ValueParameter | K::DestructuringEntry) && f.name(x) == Some(name)) {
                    return None;
                }
                if f.tree.k(a) == K::For && f.tree.descendants(a).take_while(|&x| x < child).any(|x| f.tree.k(x) == K::ValueParameter && f.name(x) == Some(name)) {
                    return None;
                }
                if f.tree.k(a) == K::FunctionLiteral {
                    if name == b"it" || name == b"field" {
                        return None;
                    }
                    if !plain_lambda(f, a) {
                        receiver_lambda = true;
                    }
                }
                if f.tree.k(a) == K::PropertyAccessor && name == b"field" {
                    return None;
                }
            }
            K::Class | K::ObjectDeclaration => {
                if let Some(prop) = member(f, a, name, true) {
                    if receiver_lambda || inherits || !field_ok {
                        return None;
                    }
                    return field_initializer(f, prop);
                }
                if f.tree.k(a) == K::Class {
                    if let Some(prop) = companion_member(f, a, name) {
                        if receiver_lambda || inherits || !field_ok {
                            return None;
                        }
                        return field_initializer(f, prop);
                    }
                }
                if f.tree.child(a, K::SuperTypeList).is_some() || f.tree.parent_of(a).is_some_and(|x| f.tree.k(x) == K::ObjectLiteral) {
                    inherits = true;
                }
            }
            K::File => {
                if receiver_lambda || inherits || !field_ok || imported(f, name).is_some() {
                    return None;
                }
                let prop = f.tree.children(a).find(|&d| f.tree.k(d) == K::Property && f.name(d) == Some(name))?;
                return field_initializer(f, prop);
            }
            _ => {}
        }
        child = a;
        p = f.tree.parent_of(a);
    }
    None
}

/// A lambda passed to a function known to give it no receiver.
fn plain_lambda(f: &KtFile, literal: u32) -> bool {
    let Some(lambda) = f.tree.parent_of(literal) else { return false };
    let Some(arg) = f.tree.parent_of(lambda) else { return false };
    let call = match f.tree.k(arg) {
        K::LambdaArgument => f.tree.parent_of(arg),
        K::ValueArgument => f.tree.parent_of(arg).and_then(|l| f.tree.parent_of(l)),
        _ => None,
    };
    let Some(call) = call.filter(|&c| f.tree.k(c) == K::Call) else { return false };
    matches!(callee_name(f, call), Some(b"lazy" | b"let" | b"also" | b"remember"))
}

/// A property of a class or object, or a parameter of its primary constructor; `None` if there is
/// none of that name.
fn member(f: &KtFile, class: u32, name: &[u8], ctor: bool) -> Option<u32> {
    if let Some(m) = members(f, class).find(|&m| f.tree.k(m) == K::Property && f.name(m) == Some(name)) {
        return Some(m);
    }
    if ctor {
        let list = f.tree.child(class, K::PrimaryConstructor).and_then(|p| f.tree.child(p, K::ValueParameterList));
        if let Some(x) = list.and_then(|l| f.tree.children(l).find(|&x| f.name(x) == Some(name))) {
            // A `val`/`var` parameter is a field whose initializer is the default value; a plain
            // parameter is not a field.
            let property = f.own_token(x, T::Val).is_some() || f.own_token(x, T::Var).is_some();
            return Some(if property { x } else { u32::MAX });
        }
    }
    None
}

fn companion_member(f: &KtFile, class: u32, name: &[u8]) -> Option<u32> {
    let comp = members(f, class).find(|&m| f.tree.k(m) == K::ObjectDeclaration && is_companion(f, m))?;
    member(f, comp, name, false)
}

/// A field's initializer, unless the field may be suppressed.
fn field_initializer(f: &KtFile, prop: u32) -> Option<u32> {
    if prop == u32::MAX || f.tree.child(prop, K::PropertyDelegate).is_some() {
        return None;
    }
    let mut d = Some(prop);
    while let Some(x) = d {
        if f.tree.k(x) == K::File {
            if let Some(l) = f.tree.child(x, K::FileAnnotationList) {
                if f.tree.descendants(l).any(|a| f.tree.k(a) == K::AnnotationEntry && is_suppress(f, a)) {
                    return None;
                }
            }
        } else if f.annotations(x).any(|a| is_suppress(f, a)) {
            return None;
        }
        d = f.tree.parent_of(x);
    }
    if f.tree.k(prop) == K::ValueParameter {
        return f.tree.children(prop).find(|&c| is_expression(f.tree.k(c)));
    }
    initializer(f, prop)
}

fn is_suppress(f: &KtFile, a: u32) -> bool {
    matches!(f.annotation_name(a), b"Suppress" | b"SuppressLint" | b"SuppressWarnings")
}
