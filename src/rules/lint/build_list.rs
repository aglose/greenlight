//! lint's `BuildListDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/BuildListDetector.kt`.
//! Issues:
//! - BuildListAdds: Missing add call in buildList (kotlin-syntactic)
//!
//! lint takes a call of the standard library's `buildList` with exactly one argument, a lambda,
//! and reports it (at the name) unless some call or callable reference in the lambda has the
//! lambda's `MutableList` as its implicit receiver, or some `this` resolves to it. lint learns that
//! from the resolved calls; greenlight cannot, so it reports only when it can show that nothing in the
//! lambda binds the list:
//!
//! - every call without an explicit receiver names a function that never takes one: a standard
//!   library function that has no member or extension of that name applicable to a list
//!   (`listOf`, `println`, `require`, `repeat`, `with`, … below), or a top-level non-extension
//!   function or a class declared in this file (and the name is not imported from elsewhere);
//! - there is no `this` and no callable reference without a receiver (`::add`);
//! - inside a nested `buildList { … }` lambda everything binds the inner list first (the same
//!   type), so its content does not count.
//!
//! Any other call without a receiver (`add`, `forEach`, `let`, an unknown function, a call of a
//! local function value) makes greenlight report nothing, whether or not it binds the list (a known
//! gap when it does not). Properties read without a receiver (`size`) are not calls, for lint
//! too. `buildList` is the standard library's when it is not imported from elsewhere and no
//! function of that name is declared in the file (same-package declarations in other files are
//! not seen), or when it is spelled `kotlin.collections.buildList`.
//!
//! Java sources are not parsed by greenlight; this port is for Kotlin.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static BUILD_LIST_ADDS: RuleMeta = RuleMeta {
    id: "BuildListAdds",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&BUILD_LIST_ADDS];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// Standard-library functions (and classes) called without a receiver that never bind an
/// implicit receiver: top-level only, with no member or extension of the same name that a list
/// could take (so not `maxOf`, `run`, `let`, `forEach`, …).
const RECEIVERLESS: &[&[u8]] = &[
    b"listOf", b"listOfNotNull", b"mutableListOf", b"arrayListOf", b"emptyList", b"setOf", b"setOfNotNull",
    b"mutableSetOf", b"hashSetOf", b"linkedSetOf", b"emptySet", b"mapOf", b"mutableMapOf", b"hashMapOf",
    b"linkedMapOf", b"emptyMap", b"arrayOf", b"arrayOfNulls", b"emptyArray", b"intArrayOf", b"longArrayOf",
    b"println", b"print", b"require", b"requireNotNull", b"check", b"checkNotNull", b"error", b"TODO", b"repeat",
    b"with", b"lazy", b"buildList", b"buildSet", b"buildMap", b"buildString", b"sequenceOf", b"emptySequence",
    b"Pair", b"Triple",
];

const MESSAGE: &str = "No `add` calls within `buildList` lambda; this is usually a mistake";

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
        Some(b"buildList")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() || !is_stdlib_build_list(f, n) {
            return;
        }
        let Some(lambda) = only_lambda_argument(f, n) else { return };
        if !binds_nothing(f, lambda) {
            return;
        }
        let callee = f.tree.first_child(n).unwrap_or(n);
        out.report(&BUILD_LIST_ADDS, n, f.span(callee).0, MESSAGE);
    }
}

/// Whether a `buildList` call is the standard library's.
fn is_stdlib_build_list(f: &KtFile, call: u32) -> bool {
    if let Some(p) = f.tree.parent_of(call) {
        if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) {
            let Some((r, s)) = qualified_parts(f, p) else { return false };
            if s == call {
                return f.tree.k(p) == K::DotQualified && f.text(r) == b"kotlin.collections";
            }
        }
    }
    stdlib_name(f, b"buildList")
}

/// An unqualified name the file does not take from elsewhere: not imported under that name
/// (other than from the standard library), and no function or class of that name in the file.
fn stdlib_name(f: &KtFile, name: &[u8]) -> bool {
    if let Some(path) = imported(f, name) {
        if !path.starts_with(b"kotlin.") {
            return false;
        }
    }
    !(0..f.tree.kind.len() as u32).any(|d| matches!(f.tree.k(d), K::Fun | K::Class | K::ObjectDeclaration) && f.name(d) == Some(name))
}

/// The lambda when it is the call's only value argument (`buildList { }`, `buildList({ })`).
fn only_lambda_argument(f: &KtFile, call: u32) -> Option<u32> {
    let mut args = value_args(f, call).chain(f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument));
    let a = args.next()?;
    if args.next().is_some() {
        return None;
    }
    let e = if f.tree.k(a) == K::LambdaArgument { f.tree.children(a).find(|&c| f.tree.k(c) == K::Lambda) } else { arg_expression(f, a) }?;
    // A labeled or annotated lambda is still a lambda expression for UAST.
    let e = deparenthesize(f, e);
    (f.tree.k(e) == K::Lambda && !is_named_arg(f, a)).then_some(e)
}

/// Whether nothing in the lambda can bind its implicit receiver.
fn binds_nothing(f: &KtFile, lambda: u32) -> bool {
    let range = f.tree.descendants(lambda);
    let mut n = range.start;
    while n < range.end {
        match f.tree.k(n) {
            K::This => return false,
            // `::f` has no receiver expression before the `::`.
            K::CallableRef if starts_with_colons(f, n) => return false,
            K::Call => {
                let qualified = f.tree.parent_of(n).is_some_and(|p| {
                    matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && qualified_parts(f, p).map(|(_, s)| s) == Some(n)
                });
                if !qualified {
                    let Some(name) = callee_name(f, n) else { return false };
                    if name == b"buildList" && is_stdlib_build_list(f, n) {
                        // Its lambda binds the inner list: skip the lambda (not the arguments).
                        if let Some(inner) = only_lambda_or_last(f, n) {
                            if !binds_nothing_before(f, n, inner) {
                                return false;
                            }
                            // Except a `this@label` that reaches out past it.
                            if f.tree.descendants(inner).any(|t| {
                                f.tree.k(t) == K::This && f.tree.child(t, K::LabelQualifier).is_some_and(|l| f.text(l) != b"@buildList")
                            }) {
                                return false;
                            }
                            n = f.tree.end[inner as usize];
                            continue;
                        }
                    }
                    if !receiverless(f, name) {
                        return false;
                    }
                }
            }
            _ => {}
        }
        n += 1;
    }
    true
}

/// A nested `buildList`'s trailing or only lambda.
fn only_lambda_or_last(f: &KtFile, call: u32) -> Option<u32> {
    let la = f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument).last()?;
    f.tree.children(la).find(|&c| f.tree.k(c) == K::Lambda)
}

/// The nested call's own parts before its lambda (callee, type and value arguments).
fn binds_nothing_before(f: &KtFile, call: u32, lambda: u32) -> bool {
    let mut n = call + 1;
    while n < lambda {
        match f.tree.k(n) {
            K::This => return false,
            K::CallableRef if starts_with_colons(f, n) => return false,
            K::Call if n != call => {
                let qualified = f.tree.parent_of(n).is_some_and(|p| {
                    matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && qualified_parts(f, p).map(|(_, s)| s) == Some(n)
                });
                if !qualified && !callee_name(f, n).is_some_and(|name| receiverless(f, name)) {
                    return false;
                }
            }
            _ => {}
        }
        n += 1;
    }
    true
}

fn starts_with_colons(f: &KtFile, n: u32) -> bool {
    f.tok(f.tree.tok_start[n as usize]).kind == T::ColonColon
}

/// A function called without a receiver that cannot take the list as its implicit receiver.
fn receiverless(f: &KtFile, name: &[u8]) -> bool {
    if RECEIVERLESS.contains(&name) {
        return stdlib_name(f, name);
    }
    if imported(f, name).is_some() {
        return false;
    }
    // A class, or a top-level function that is not an extension, declared in this file.
    f.tree.children(0).any(|d| {
        f.name(d) == Some(name)
            && match f.tree.k(d) {
                K::Class => !f.has_modifier(d, Soft::Inner),
                K::Fun => receiver_type(f, d).is_none(),
                _ => false,
            }
    })
}
