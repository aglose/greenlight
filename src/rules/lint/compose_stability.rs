//! Skydoves' compose-stability-analyzer lint (com.skydoves.compose.stability.lint.StabilityIssueRegistry): the checks that ship inside the library's AAR (its `lint.jar`).
//!
//! Source: https://github.com/skydoves/compose-stability-analyzer/tree/0.15.0/stability-lint
//! (`TraceRecompositionDetector.kt`), checked against the `lint.jar` of
//! `compose-stability-runtime` 0.15.0, the oracle of the fixtures (`lint-args` beside each).
//! Issues:
//! - TraceRecompositionOnNonComposable: a `UMethod` annotated `@TraceRecomposition` without
//!   `@Composable` (kotlin-syntactic)
//!
//! lint visits every `UMethod`, takes its first annotation whose qualified name is
//! `com.skydoves.compose.stability.runtime.TraceRecomposition`, and reports at that annotation
//! unless one of the method's annotations is `androidx.compose.runtime.Composable`; the message
//! names the method by its JVM name (`UMethod.name`). Annotations are named by what the file
//! writes and imports (`refers_to`, or the fully qualified name), as the compiler resolves them.
//!
//! The `UMethod`s of Kotlin source, as measured with lint 9.6's UAST:
//! - named functions that are not local (a local function is a lambda in UAST), members of local
//!   classes and object literals included; the name is `@JvmName`'s if it has one;
//! - constructors, primary and secondary, named after their class;
//! - property accessors: the getter of a property that has one on the JVM (not local, not
//!   `const`, not `@JvmField`, not private with a default getter), and the setter of such a `var`.
//!   Their annotations are the accessor's own and the property's with the `get:` / `set:` target
//!   (an annotation on the property without a target is not the getter's). The name is
//!   `@JvmName`'s (on the accessor or `@get:`/`@set:` on the property), else `getX` / `isX` /
//!   `setX` as Kotlin names accessors;
//! - quirk: a `@JvmStatic` member of a companion object is two `UMethod`s (the static one in
//!   the outer class and the companion's own), so lint reports it twice.
//!
//! Kotlin only (greenlight does not parse Java).

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static TRACE_RECOMPOSITION_ON_NON_COMPOSABLE: RuleMeta = RuleMeta {
    id: "TraceRecompositionOnNonComposable",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&TRACE_RECOMPOSITION_ON_NON_COMPOSABLE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const TRACE_RECOMPOSITION: &str = "com.skydoves.compose.stability.runtime.TraceRecomposition";
const COMPOSABLE: &str = "androidx.compose.runtime.Composable";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Fun, K::PrimaryConstructor, K::SecondaryConstructor, K::Property, K::ValueParameter]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        match f.tree.k(n) {
            K::Fun => {
                if is_local(f, n) || f.name_node(n).is_none() {
                    return;
                }
                let Some(trace) = own_entries(f, n).find(|&e| is_trace(f, e)) else { return };
                if own_entries(f, n).any(|e| is_composable(f, e)) {
                    return;
                }
                let times = if jvm_static_in_companion(f, n) { 2 } else { 1 };
                let name = jvm_name(f, own_entries(f, n)).unwrap_or_else(|| f.name(n).unwrap_or(b""));
                report(f, trace, name, times, out);
            }
            K::PrimaryConstructor | K::SecondaryConstructor => {
                let Some(trace) = own_entries(f, n).find(|&e| is_trace(f, e)) else { return };
                if own_entries(f, n).any(|e| is_composable(f, e)) {
                    return;
                }
                // The class: the primary constructor's parent, a secondary one's class body's.
                let class = if f.tree.k(n) == K::PrimaryConstructor { f.tree.parent_of(n) } else { f.tree.parent_of(n).and_then(|b| f.tree.parent_of(b)) };
                let name = class.and_then(|c| f.name(c)).unwrap_or(b"");
                report(f, trace, name, 1, out);
            }
            K::Property => {
                if is_local(f, n) {
                    return;
                }
                accessors(f, n, out);
            }
            K::ValueParameter => {
                // A primary constructor's `val`/`var` parameter is a property too.
                let is_prop = f.own_token(n, T::Val).is_some() || f.own_token(n, T::Var).is_some();
                let in_ctor = f.tree.parent_of(n).and_then(|l| f.tree.parent_of(l)).is_some_and(|c| f.tree.k(c) == K::PrimaryConstructor);
                if is_prop && in_ctor {
                    accessors(f, n, out);
                }
            }
            _ => {}
        }
    }
}

/// The getter and setter `UMethod`s of a property (or constructor property), when the JVM has
/// them, each checked as a method.
fn accessors(f: &KtFile, prop: u32, out: &mut Sink) {
    let accessor = |soft: Soft| f.tree.children(prop).find(|&c| f.tree.k(c) == K::PropertyAccessor && accessor_is(f, c, soft));
    let getter = accessor(Soft::Get);
    let setter = accessor(Soft::Set);
    if f.has_modifier(prop, Soft::Const) || own_entries(f, prop).any(|e| target(f, e).is_none() && names(f, e, "kotlin.jvm.JvmField")) {
        return;
    }
    let private = f.has_modifier(prop, Soft::Private);
    let is_var = f.own_token(prop, T::Var).is_some();
    let static_twice = if jvm_static_in_companion(f, prop) { 2 } else { 1 };
    for (soft, acc) in [(Soft::Get, getter), (Soft::Set, setter)] {
        if soft == Soft::Set && !is_var {
            continue;
        }
        // A private property's default accessors are not methods: its field is used directly.
        // Nor is a default accessor made private (`private set`).
        let default_acc = !acc.is_some_and(|a| has_body(f, a));
        if default_acc && (private || acc.is_some_and(|a| f.has_modifier(a, Soft::Private))) {
            continue;
        }
        let own = |e: u32| target(f, e) == Some(soft);
        let entries = || own_entries(f, prop).filter(move |&e| own(e)).chain(acc.into_iter().flat_map(|a| own_entries(f, a)));
        let Some(trace) = entries().find(|&e| is_trace(f, e)) else { continue };
        if entries().any(|e| is_composable(f, e)) {
            continue;
        }
        let name = match jvm_name(f, entries()) {
            Some(n) => n.to_vec(),
            None => accessor_name(f.name(prop).unwrap_or(b""), soft == Soft::Get),
        };
        report(f, trace, &name, static_twice, out);
    }
}

/// Whether a property accessor is the getter (`Soft::Get`) or setter (`Soft::Set`): its keyword.
pub(super) fn accessor_is(f: &KtFile, acc: u32, soft: Soft) -> bool {
    f.tok_range(acc).any(|i| {
        let t = f.tok(i);
        t.soft() == soft && !in_child(f, acc, t.start)
    })
}

fn in_child(f: &KtFile, n: u32, off: u32) -> bool {
    f.tree.children(n).any(|c| {
        let (s, e) = f.span(c);
        s <= off && off < e
    })
}

/// Whether an accessor has a body (`get() = …` or `get() { … }`), not just modifiers.
fn has_body(f: &KtFile, acc: u32) -> bool {
    f.tree.child(acc, K::ValueParameterList).is_some()
}

/// Kotlin's JVM accessor names (`JvmAbi.getterName` / `setterName`): `getX`, or the property's
/// own name when it starts with `is` and a character that is not a lowercase ASCII letter; `setX`
/// (dropping such an `is`).
fn accessor_name(prop: &[u8], getter: bool) -> Vec<u8> {
    let is_prefixed = prop.len() > 2 && prop.starts_with(b"is") && !prop[2].is_ascii_lowercase();
    let mut v = Vec::with_capacity(prop.len() + 3);
    if getter {
        if is_prefixed {
            return prop.to_vec();
        }
        v.extend_from_slice(b"get");
        push_capitalized(&mut v, prop);
    } else {
        v.extend_from_slice(b"set");
        push_capitalized(&mut v, if is_prefixed { &prop[2..] } else { prop });
    }
    v
}

fn push_capitalized(v: &mut Vec<u8>, s: &[u8]) {
    if let Some((&first, rest)) = s.split_first() {
        v.push(first.to_ascii_uppercase());
        v.extend_from_slice(rest);
    }
}

fn report(f: &KtFile, trace: u32, name: &[u8], times: u32, out: &mut Sink) {
    let msg = format!(
        "@TraceRecomposition can only be used on @Composable functions. Add @Composable to `{}` or remove @TraceRecomposition.",
        String::from_utf8_lossy(name)
    );
    for _ in 0..times {
        out.report(&TRACE_RECOMPOSITION_ON_NON_COMPOSABLE, trace, f.span(trace).0, msg.clone());
    }
}

/// A declaration's annotation entries, as PSI's `annotationEntries`: the modifier list's own and
/// those inside its `@[…]` groups (not ones nested in annotation arguments).
pub(super) fn own_entries<'a>(f: &'a KtFile, decl: u32) -> impl Iterator<Item = u32> + 'a {
    let list = f.tree.child(decl, K::ModifierList);
    list.into_iter().flat_map(move |l| f.tree.children(l)).flat_map(move |c| {
        let group = if f.tree.k(c) == K::Annotation { Some(c) } else { None };
        let single = if f.tree.k(c) == K::AnnotationEntry { Some(c) } else { None };
        single.into_iter().chain(group.into_iter().flat_map(move |g| f.tree.children(g).filter(move |&e| f.tree.k(e) == K::AnnotationEntry)))
    })
}

/// The use-site target of an annotation entry (`@get:X` → `Soft::Get`), `None` when it has none.
/// For an entry inside `@get:[…]` it is the group's.
pub(super) fn target(f: &KtFile, entry: u32) -> Option<Soft> {
    let holder = match f.tree.parent_of(entry) {
        Some(p) if f.tree.k(p) == K::Annotation => p,
        _ => entry,
    };
    let mut toks = f.tok_range(holder);
    let at = toks.next()?;
    if f.tok(at).kind != T::At {
        return None;
    }
    let name = toks.next()?;
    let colon = toks.next()?;
    if f.tok(colon).kind != T::Colon {
        return None;
    }
    Some(f.tok(name).soft())
}

fn is_trace(f: &KtFile, entry: u32) -> bool {
    names(f, entry, TRACE_RECOMPOSITION)
}

/// `qualifiedName == androidx.compose.runtime.Composable`, whatever the use-site target.
fn is_composable(f: &KtFile, entry: u32) -> bool {
    names(f, entry, COMPOSABLE)
}

/// Whether an annotation entry's class is `fq`: written out in full, or a simple name (an alias
/// included) the file's imports or package make that class.
pub(super) fn names(f: &KtFile, entry: u32, fq: &str) -> bool {
    let Some(t) = f.tree.child(entry, K::TypeReference) else { return false };
    let Some(user) = f.tree.first_child(t).filter(|&u| f.tree.k(u) == K::UserType) else { return false };
    let text = f.text(user);
    if f.tree.child(user, K::UserType).is_some() {
        return text == fq.as_bytes();
    }
    // Cheap test first: the simple name is the class's, or the file aliases something to it.
    let simple = fq.rsplit('.').next().unwrap_or(fq).as_bytes();
    (text == simple || imports(f).any(|i| i.alias.is_some() && i.local_name() == text)) && refers_to_type(f, text, fq)
}

/// `@JvmName("x")` among these entries: its name.
fn jvm_name<'a>(f: &KtFile<'a>, mut entries: impl Iterator<Item = u32>) -> Option<&'a [u8]> {
    let e = entries.find(|&e| names(f, e, "kotlin.jvm.JvmName"))?;
    let arg = f.tree.child(e, K::ValueArgumentList).and_then(|l| f.tree.children(l).find(|&a| f.tree.k(a) == K::ValueArgument))?;
    plain_string(f, arg_expression(f, arg)?)
}

/// Whether a function or property is a `@JvmStatic` member of a companion object.
pub(super) fn jvm_static_in_companion(f: &KtFile, decl: u32) -> bool {
    let in_companion = f.tree.parent_of(decl).filter(|&b| f.tree.k(b) == K::ClassBody).and_then(|b| f.tree.parent_of(b)).is_some_and(|o| f.tree.k(o) == K::ObjectDeclaration && is_companion(f, o));
    in_companion && own_entries(f, decl).any(|e| target(f, e).is_none() && names(f, e, "kotlin.jvm.JvmStatic"))
}
