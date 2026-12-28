//! compose-rules' `MissingNonRestartableComposable` (io.nlopez.compose.rules 0.6.10, the detekt
//! flavour).
//!
//! Source: https://github.com/mrmans0n/compose-rules/tree/v0.6.10,
//! rules/detekt/src/main/kotlin/io/nlopez/compose/rules/detekt/MissingNonRestartableComposableCheck.kt
//! (with `Composables.analysis.kt`, `KtCallExpressions.analysis.kt` and `ComposeFqNames.kt` beside
//! it). Configured under `Compose:` in a detekt configuration, as the plugin is. Options:
//!   ignoresPreviews: true
//!
//! The rule is `RequiresAnalysisApi`: detekt runs it only with `--analysis-mode full`, and so it is
//! a rule of greenlight's second pass, deciding from the resolver (`crate::sem`). It reports a
//! `@Composable` function, or a `@Composable` property getter, whose body is one call of another
//! composable (`Content(value)`, `= (Content(value))`, `{ Content(value) }`, `this.Content()`,
//! `param.Content()`, `Type.Content()`), when both return `Unit`, neither is a preview nor carries
//! `@NonRestartableComposable`, `@NonSkippableComposable`, `@ReadOnlyComposable` or
//! `@ExplicitGroupsComposable` (compose's, by qualified name: a look-alike of the same simple name
//! does not count), neither is inline, open, abstract, an override, expect, external or tailrec,
//! and every argument, and every default value of the wrapper's parameters, is "static": a
//! compile-time constant, `this`, an enum entry, an object (a class's name as a value is its
//! companion), or one of the wrapper's parameters. It is reported with `Entity.from(declaration)`:
//! where the compiler's tree starts the function or getter, at its first annotation or the
//! comments bound to it.
//!
//! A call the resolver leaves between overloads (`callees`) is reported only when every one of
//! them would be. Where the resolver cannot say (an annotation whose class it does not know, a type
//! it cannot read, a library member function), the rule says nothing. Known misses, all of them
//! silence: an argument that is a `const val` of a class
//! (`Defaults.Label`), a string template, a Java constant or other constant expressions beyond
//! literals, `+`/`-`/`*` of literals and `const val`s by simple name; a call to a member function
//! of a library class (its finality and `override` are not read); a call to a local function;
//! `@get:`-targeted annotations on a property.
//!
//! compose-rules 0.6.8 on detekt 2.0.0-alpha.7 differs: its rule reads `ignoresPreviews` with
//! `Config.valueOrDefault`, which alpha.7 no longer has, so enabling the rule makes detekt fail
//! with `NoSuchMethodError` while it loads the rules (measured on this rule's fixture). 0.6.10
//! reads it with `valueOrNull`; the rule's logic is otherwise the same.

use crate::classpath as cp;
use crate::rules::prelude::*;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::{flag, DeclId, DeclKind};
use crate::sem::ty::{self, Null, Ty};
use crate::sem::{Cls, Local, Sem, Sig, SigKind};

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "MissingNonRestartableComposable",
    origin: Origin::Detekt,
    set: "Compose",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const MSG: &str = "This @Composable declaration only delegates to another composable. Consider marking it @NonRestartableComposable when its own restart and skip boundary is not useful.\n\
\n\
See https://mrmans0n.github.io/compose-rules/rules/#mark-pass-through-composables-as-non-restartable for more information.";

// --- Compose's names (ComposeFqNames.kt) -------------------------------------------------------

pub(crate) const COMPOSABLE: &str = "androidx.compose.runtime.Composable";
pub(crate) const READ_ONLY_COMPOSABLE: &str = "androidx.compose.runtime.ReadOnlyComposable";
const PREVIEW: &str = "androidx.compose.ui.tooling.preview.Preview";
const INELIGIBLE_ANNOTATIONS: &[&str] = &[
    "androidx.compose.runtime.NonRestartableComposable",
    "androidx.compose.runtime.NonSkippableComposable",
    READ_ONLY_COMPOSABLE,
    "androidx.compose.runtime.ExplicitGroupsComposable",
];

/// `IneligibleModifiers`.
const INELIGIBLE_MODIFIERS: &[Soft] = &[Soft::Inline, Soft::Open, Soft::Override, Soft::Abstract, Soft::Expect, Soft::Actual, Soft::External, Soft::Tailrec];

// --- Shared with `ModifierShouldBeForwardedToEveryBranch` --------------------------------------

/// An annotation's type as written (`Composable`, `androidx.compose.runtime.Composable`), without
/// type arguments, and whether it has a use-site target (`@get:Composable`).
fn written_annotations(f: &KtFile, owner: u32) -> Vec<(String, bool)> {
    f.annotations(owner)
        .map(|e| {
            let name = f.tree.child(e, K::TypeReference).map(|t| f.text_str(t)).unwrap_or("");
            let name = name.split('<').next().unwrap_or("").trim().to_string();
            let holder = match f.tree.parent_of(e) {
                Some(p) if f.tree.k(p) == K::Annotation => p,
                _ => e,
            };
            let text = f.text_str(holder).strip_prefix('@').unwrap_or("");
            let target = text.find(|c: char| !c.is_ascii_alphabetic()).is_some_and(|end| end > 0 && text[end..].trim_start().starts_with(':'));
            (name, target)
        })
        .collect()
}

/// What a function declaration says of itself, read from its source.
struct Written {
    /// Its annotations (without a use-site target), as written.
    annotations: Vec<String>,
    /// Inline, open, abstract, override, expect, external or tailrec; a member of an interface
    /// (abstract or open) or of an `expect` class (expect): not a final, concrete function.
    not_final: bool,
}

fn written_fun(f: &KtFile, fun: u32) -> Option<Written> {
    if f.tree.k(fun) != K::Fun {
        return None;
    }
    let anns = written_annotations(f, fun);
    if anns.iter().any(|(_, target)| *target) {
        return None;
    }
    let mut not_final = [Soft::Inline, Soft::Open, Soft::Abstract, Soft::Override, Soft::Expect, Soft::External, Soft::Tailrec].iter().any(|&m| f.has_modifier(fun, m));
    let mut p = f.tree.parent_of(fun);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Class if is_interface(f, a) => not_final = true,
            K::Class | K::ObjectDeclaration if f.has_modifier(a, Soft::Expect) => not_final = true,
            K::Fun | K::Lambda | K::PropertyAccessor | K::Property => return None,
            _ => {}
        }
        p = f.tree.parent_of(a);
    }
    Some(Written { annotations: anns.into_iter().map(|(n, _)| n).collect(), not_final })
}

/// A project function's written facts, from its file's tree (the file being checked, or another
/// file of the project parsed again from the text the first pass kept).
fn written_decl(cx: &Sem, id: DeclId) -> Option<Written> {
    let fs = &cx.w.files[id.0 as usize];
    let node = fs.decls[id.1 as usize].node;
    cx.w.with_file(id.0, cx.fs.file, cx.f, |f| {
        if node >= f.tree.len() {
            return None;
        }
        written_fun(f, node)
    })
}

/// The member of a library class, or the top-level callable of a library package, a signature
/// was made from: its place in the list (`lint::types::lib_index`).
fn lib_index(members: &[cp::Callable], sig: &Sig) -> Option<usize> {
    let mut found = None;
    for (i, m) in members.iter().enumerate() {
        let kind = match m.kind {
            cp::CallableKind::Fun => SigKind::Fun,
            cp::CallableKind::Ctor => SigKind::Ctor,
            cp::CallableKind::Prop | cp::CallableKind::JavaField => SigKind::Prop,
        };
        if kind != sig.kind || (kind != SigKind::Ctor && (m.name != sig.name || m.ret != sig.ret)) || m.receiver != sig.recv || m.params.len() != sig.params.len() {
            continue;
        }
        if !m.params.iter().zip(&sig.params).all(|(p, s)| p.ty == s.ty && p.vararg == s.vararg) {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(i);
    }
    found
}

/// What is known of the function a call resolves to: the qualified names of its annotations, and
/// whether it is final and concrete (`hasIneligibleContract`'s modifiers). `None` when that cannot
/// be told: an annotation whose class is not known, a library member function, a local function,
/// a function type's `invoke`.
pub(crate) struct Callee {
    pub annotations: Vec<String>,
    pub not_final: bool,
}

pub(crate) fn callee_facts(cx: &mut Sem, sig: &Sig) -> Option<Callee> {
    if sig.kind != SigKind::Fun || sig.flags & flag::FN_INVOKE != 0 || (sig.member && ty::is_fn_class(&sig.owner)) {
        return None;
    }
    match sig.decl {
        Some(id) => {
            let w = written_decl(cx, id)?;
            let ctx = cx.decl_ctx(id, false);
            let mut annotations = Vec::with_capacity(w.annotations.len());
            for a in &w.annotations {
                let t = cx.resolve_text(a, &ctx);
                annotations.push(ty::fq_of(&t)?.to_string());
            }
            Some(Callee { annotations, not_final: w.not_final || sig.flags & (flag::OPEN | flag::ABSTRACT | flag::OVERRIDE | flag::EXPECT | flag::INLINE) != 0 })
        }
        None => {
            // A library's top-level function. A member's `override` and finality are not read.
            if sig.member || sig.owner.is_empty() || cx.w.classifier(&sig.owner).is_some() {
                return None;
            }
            let cp = &cx.w.cp;
            let all = cp.callables(&sig.owner, &sig.name);
            let i = lib_index(&all, sig)?;
            let c = &all[i];
            let anns = cp.callable_anns(&sig.owner, &sig.name);
            let m = &anns.get(i)?.as_ref()?.member;
            const ACC_NATIVE: u16 = 0x0100;
            let f = c.flags;
            let not_final = f & (cp::callable_flags::INLINE | cp::callable_flags::OPEN | cp::callable_flags::ABSTRACT) != 0 || f & cp::callable_flags::FINAL == 0 || m.access & ACC_NATIVE != 0;
            Some(Callee { annotations: m.anns.iter().map(|a| a.fq.to_string()).collect(), not_final })
        }
    }
}

/// The functions a call may resolve to: the candidates the resolver keeps for it (by name,
/// receiver, argument count and the arguments' types, when the compiler can tell them apart by
/// those: `call_args::decidable`), less those the compiler certainly does not choose: a library
/// function deprecated with `level = HIDDEN`, and a function that is no member (whose defaults are
/// its own; an override takes its defaults from what it overrides) leaving a parameter without a
/// default unfilled. A rule asks each and acts only when they all give the same answer, whichever
/// the compiler picks. `None`: the call is not resolved.
pub(crate) fn callees(cx: &mut Sem, call: u32) -> Option<Vec<std::sync::Arc<Sig>>> {
    let cands = cx.call_cands(call).ok()?;
    let f = cx.f;
    let args: Vec<u32> = value_args(f, call).collect();
    let fitting = cx.call_fitting(call)?;
    if fitting.len() > cands.len() && !super::call_args::decidable(cx, &fitting, &args, 0) {
        return None;
    }
    if cands.len() == 1 {
        return Some(vec![cands[0].sig.clone()]);
    }
    let all = cands;
    let trailing = f.tree.children(call).any(|c| f.tree.k(c) == K::LambdaArgument);
    let mut out = Vec::with_capacity(all.len());
    for c in all.iter() {
        let sig = &c.sig;
        if sig.kind == SigKind::Fun && !sig.member && lib_hidden(cx, sig) == Some(true) {
            continue;
        }
        if sig.kind == SigKind::Fun && !sig.member && sig.flags & flag::FN_INVOKE == 0 {
            let Some(mapped) = super::call_args::map_args(f, sig, &args) else { continue };
            let n = sig.params.len();
            let filled = sig.params.iter().enumerate().all(|(i, p)| p.has_default || p.vararg || (trailing && i + 1 == n) || mapped.iter().any(|m| m.as_ref().is_some_and(|m| m.name == p.name)));
            if !filled {
                continue;
            }
        }
        out.push(sig.clone());
    }
    if out.is_empty() {
        return None;
    }
    Some(out)
}

/// Whether a top-level function is `@Deprecated(level = DeprecationLevel.HIDDEN)`: for a library
/// one, from its class file; a project one is taken as not (`None`: not known).
fn lib_hidden(cx: &mut Sem, sig: &Sig) -> Option<bool> {
    if sig.decl.is_some() {
        return Some(false);
    }
    if sig.member || sig.owner.is_empty() || cx.w.classifier(&sig.owner).is_some() {
        return None;
    }
    let cp = &cx.w.cp;
    let all = cp.callables(&sig.owner, &sig.name);
    let i = lib_index(&all, sig)?;
    let anns = cp.callable_anns(&sig.owner, &sig.name);
    let m = &anns.get(i)?.as_ref()?.member;
    Some(m.anns.iter().any(|a| &*a.fq == "kotlin.Deprecated" && matches!(a.value("level"), Some(cp::AnnValue::Enum(_, level)) if &**level == "HIDDEN")))
}

/// Whether a type is `kotlin.Unit` (not `Unit?`). `None`: not known.
pub(crate) fn is_unit(t: &Ty) -> Option<bool> {
    match t {
        Ty::Unknown => None,
        Ty::Class { fq, null, .. } => Some(&**fq == "kotlin.Unit" && *null == Null::NotNull),
        Ty::Param { .. } => Some(false),
    }
}

/// The resolved qualified names of the annotations written on a declaration of the file being
/// checked (all of them, whatever their target), `None` for one whose class is not known.
pub(crate) fn resolved_annotations(cx: &mut Sem, owner: u32) -> Vec<(String, Option<String>)> {
    let f = cx.f;
    let entries: Vec<u32> = f.annotations(owner).collect();
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        let name = f.tree.child(e, K::TypeReference).map(|t| f.text_str(t)).unwrap_or("");
        let name = name.split('<').next().unwrap_or("").trim().to_string();
        let ctx = cx.node_ctx(e);
        let t = cx.resolve_text(&name, &ctx);
        out.push((name, ty::fq_of(&t).map(str::to_string)));
    }
    out
}

// --- Previews ----------------------------------------------------------------------------------

/// The qualified names of the annotations on an annotation class. `None`: not known.
fn class_annotations(cx: &mut Sem, fq: &str) -> Option<Vec<String>> {
    match cx.class(fq)? {
        Cls::Proj(id) => {
            let fs = &cx.w.files[id.0 as usize];
            let node = fs.decls[id.1 as usize].node;
            let names: Vec<String> = cx.w.with_file(id.0, cx.fs.file, cx.f, |f| {
                if node >= f.tree.len() {
                    return None;
                }
                Some(written_annotations(f, node).into_iter().map(|(n, _)| n).collect())
            })?;
            // An annotation class's own annotations are written outside its scope.
            let mut ctx = cx.decl_ctx(id, false);
            ctx.tparams.clear();
            let mut out = Vec::with_capacity(names.len());
            for n in &names {
                let t = cx.resolve_text(n, &ctx);
                out.push(ty::fq_of(&t)?.to_string());
            }
            Some(out)
        }
        Cls::Lib(_) => {
            let anns = cx.w.cp.class_anns(fq)?;
            let mut out = Vec::new();
            for a in &anns.anns {
                // A repeated annotation is kept in its container (`Preview.Container`): what the
                // compiler reads is what the container holds.
                if a.fq.ends_with(".Container") {
                    match a.value("value") {
                        Some(cp::AnnValue::Array(items)) => {
                            for v in items {
                                match v {
                                    cp::AnnValue::Ann(inner) => out.push(inner.fq.to_string()),
                                    _ => return None,
                                }
                            }
                        }
                        _ => return None,
                    }
                } else {
                    out.push(a.fq.to_string());
                }
            }
            Some(out)
        }
    }
}

/// `isPreview` of one annotation: compose's `@Preview`, or an annotation class annotated with one
/// (a multipreview), however deep. `None`: not known.
fn is_preview_annotation(cx: &mut Sem, fq: &str, visited: &mut Vec<String>) -> Option<bool> {
    if fq == PREVIEW {
        return Some(true);
    }
    // The standard library's and the JDK's annotations cannot be annotated with compose's.
    if visited.iter().any(|v| v == fq) || fq.starts_with("kotlin.") || fq.starts_with("java.") {
        return Some(false);
    }
    // `findClass(classId)?.annotations`: a class that is not read here is not known.
    let anns = class_annotations(cx, fq)?;
    visited.push(fq.to_string());
    let mut unknown = false;
    for a in &anns {
        match is_preview_annotation(cx, a, visited) {
            Some(true) => {
                visited.pop();
                return Some(true);
            }
            Some(false) => {}
            None => unknown = true,
        }
    }
    visited.pop();
    if unknown {
        None
    } else {
        Some(false)
    }
}

// --- Static values -------------------------------------------------------------------------------

/// Whether a class is an object or a companion object (`classKind.isObject`). `None`: not known.
fn is_object(cx: &mut Sem, fq: &str) -> Option<bool> {
    match cx.class(fq)? {
        Cls::Proj(id) => Some(matches!(cx.w.decl(id).kind, DeclKind::Object | DeclKind::Companion)),
        Cls::Lib(l) => Some(matches!(l.kind, cp::ClassKind::Object | cp::ClassKind::CompanionObject)),
    }
}

/// Whether a class has a companion object.
fn has_companion(cx: &mut Sem, fq: &str) -> bool {
    match cx.class(fq) {
        Some(Cls::Proj(id)) => {
            let fsd = &cx.w.files[id.0 as usize];
            fsd.decls[id.1 as usize].children.iter().any(|&k| fsd.decls[k as usize].kind == DeclKind::Companion)
        }
        Some(Cls::Lib(l)) => l.companion.is_some(),
        None => false,
    }
}

/// `name` as an enum entry of the class `fq`.
fn is_enum_entry(cx: &mut Sem, fq: &str, name: &str) -> bool {
    match cx.class(fq) {
        Some(Cls::Proj(id)) => {
            let fsd = &cx.w.files[id.0 as usize];
            fsd.decls[id.1 as usize].children.iter().any(|&k| {
                let d = &fsd.decls[k as usize];
                d.kind == DeclKind::EnumEntry && &*d.name == name
            })
        }
        Some(Cls::Lib(l)) => l.enum_entries.iter().any(|e| &**e == name),
        None => false,
    }
}

/// A numeric literal, possibly signed.
fn is_number(f: &KtFile, e: u32) -> bool {
    match f.tree.k(e) {
        K::IntConst | K::FloatConst => true,
        K::Prefix => matches!(f.op_text(e), b"-" | b"+") && f.tree.last_child(e).is_some_and(|c| matches!(f.tree.k(c), K::IntConst | K::FloatConst)),
        _ => false,
    }
}

/// A string literal without templates.
fn is_plain_string(f: &KtFile, e: u32) -> bool {
    f.tree.k(e) == K::StringTemplate && f.tree.children(e).all(|c| matches!(f.tree.k(c), K::LiteralStringEntry | K::EscapeStringEntry))
}

/// `KtExpression.evaluate() != null`, for the constant expressions this code is sure of (it says
/// `false` for the others, which is silence).
fn is_constant(cx: &mut Sem, e: u32, depth: u32) -> bool {
    let f = cx.f;
    let e = deparenthesize(f, e);
    match f.tree.k(e) {
        K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null => true,
        K::StringTemplate => is_plain_string(f, e),
        K::Prefix => is_number(f, e),
        K::Binary if depth < 8 => {
            let (Some(l), Some(r)) = (f.tree.first_child(e), f.tree.last_child(e)) else { return false };
            let (l, r) = (deparenthesize(f, l), deparenthesize(f, r));
            match f.op_text(e) {
                b"+" | b"-" | b"*" if is_number(f, l) && is_number(f, r) => true,
                b"+" if is_plain_string(f, l) && is_plain_string(f, r) => true,
                _ => false,
            }
        }
        K::NameRef => match cx.resolve_value(e, f.text(e)) {
            Val::Top(sigs) => !sigs.is_empty() && sigs.iter().all(|s| s.kind == SigKind::Prop && s.flags & flag::CONST != 0 && s.recv.is_none()),
            Val::Member(m) => m.sig.kind == SigKind::Prop && m.sig.flags & flag::CONST != 0,
            _ => false,
        },
        _ => false,
    }
}

/// A `Local::Var` that is one of `params`.
fn is_param(v: &Val, params: &[u32]) -> bool {
    matches!(v, Val::Local(Local::Var(p)) if params.contains(p))
}

/// `isSafeValue`: a constant, `this`, an enum entry, an object, or one of `params`.
fn is_safe_value(cx: &mut Sem, e: u32, params: &[u32]) -> bool {
    let f = cx.f;
    let e = deparenthesize(f, e);
    if is_constant(cx, e, 0) {
        return true;
    }
    match f.tree.k(e) {
        K::This => true,
        K::NameRef => match cx.resolve_value(e, f.text(e)) {
            Val::EnumEntry(_) => true,
            Val::Classifier(fq) => {
                // The name of the class itself (not an alias, not an import under another name):
                // an object, or a class whose name as a value is its companion object.
                let short = fq.rsplit('.').next().unwrap_or(&fq);
                short == crate::sem::name_str(f.text(e)) && (is_object(cx, &fq) == Some(true) || has_companion(cx, &fq))
            }
            v => is_param(&v, params),
        },
        K::DotQualified => {
            let Some((recv, sel)) = qualified_parts(f, e) else { return false };
            if f.tree.k(sel) != K::NameRef {
                return false;
            }
            let owner = match cx.qualifier(recv) {
                Qual::Class(c) => Some(c),
                Qual::Package(_) => None,
                _ => return false,
            };
            let name = crate::sem::name_str(f.text(sel));
            match cx.qualifier(e) {
                Qual::Class(n) => n.rsplit('.').next() == Some(name) && (is_object(cx, &n) == Some(true) || has_companion(cx, &n)),
                Qual::Value => owner.is_some_and(|c| is_enum_entry(cx, &c, name)),
                _ => false,
            }
        }
        _ => false,
    }
}

/// `resolvesToQualifier` of a name or of a chain of names: a class, an object, an enum entry or a
/// package.
fn is_qualifier(cx: &mut Sem, e: u32) -> bool {
    let f = cx.f;
    match cx.qualifier(e) {
        Qual::Class(_) | Qual::Package(_) => true,
        Qual::Value => match f.tree.k(e) {
            K::NameRef => matches!(cx.resolve_value(e, f.text(e)), Val::EnumEntry(_)),
            K::DotQualified => {
                let Some((recv, sel)) = qualified_parts(f, e) else { return false };
                if f.tree.k(sel) != K::NameRef {
                    return false;
                }
                match cx.qualifier(recv) {
                    Qual::Class(c) => is_enum_entry(cx, &c, crate::sem::name_str(f.text(sel))),
                    _ => false,
                }
            }
            _ => false,
        },
        Qual::Unknown(_) => false,
    }
}

/// `isSafeReceiver`.
fn is_safe_receiver(cx: &mut Sem, e: u32, params: &[u32]) -> bool {
    let f = cx.f;
    let e = deparenthesize(f, e);
    match f.tree.k(e) {
        K::This => true,
        K::NameRef => {
            let v = cx.resolve_value(e, f.text(e));
            is_param(&v, params) || is_qualifier(cx, e)
        }
        K::DotQualified => is_qualifier(cx, e),
        _ => false,
    }
}

// --- The rule -------------------------------------------------------------------------------------

pub struct Rule {
    ignores_previews: bool,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { ignores_previews: true };
        r.configure(&RuleConfig::empty());
        r
    }
}

/// Whether the declaration's resolved annotations include one of `names`; `None` if one of them
/// is not known.
fn has_any(anns: &[(String, Option<String>)], names: &[&str]) -> Option<bool> {
    if anns.iter().any(|(_, fq)| fq.as_deref().is_some_and(|fq| names.contains(&fq))) {
        return Some(true);
    }
    if anns.iter().any(|(_, fq)| fq.is_none()) {
        return None;
    }
    Some(false)
}

/// Whether a getter is a `get()` (not a `set(…)`).
fn is_getter(f: &KtFile, acc: u32) -> bool {
    let at = match f.tree.child(acc, K::ModifierList) {
        Some(l) => f.tree.tok_end[l as usize],
        None => f.tree.tok_start[acc as usize],
    };
    f.tok(at).soft() == Soft::Get
}

impl Rule {
    fn visit_function(&self, cx: &mut Sem, fun: u32, out: &mut Sink) {
        let f = cx.f;
        if f.name(fun).is_none() || is_local(f, fun) || super::compose_common::defined_in_interface(f, fun) {
            return;
        }
        if INELIGIBLE_MODIFIERS.iter().any(|&m| f.has_modifier(fun, m)) || f.annotations(fun).next().is_none() {
            return;
        }
        // The body's shape first: it decides most functions without resolving anything.
        let body = body_expression(f, fun);
        let Some(direct) = direct_call(f, body) else { return };
        let anns = resolved_annotations(cx, fun);
        // `isComposable()`: the text `Composable`, or the symbol's annotation.
        let text_composable = anns.iter().any(|(n, _)| n == "Composable");
        if !text_composable && has_any(&anns, &[COMPOSABLE]) != Some(true) {
            return;
        }
        // `returnsUnit()`: a declared `Unit`, a block body; an expression body is the call's type,
        // which is asked below.
        if let Some(t) = return_type(f, fun) {
            let t = cx.type_of_ref(t);
            if is_unit(&t) != Some(true) {
                return;
            }
        }
        if self.ignores_previews {
            let mut visited = Vec::new();
            for (_, fq) in &anns {
                let Some(fq) = fq else { return };
                if is_preview_annotation(cx, fq, &mut visited) != Some(false) {
                    return;
                }
            }
        }
        if has_any(&anns, INELIGIBLE_ANNOTATIONS) != Some(false) {
            return;
        }
        let params: Vec<u32> = value_params(f, fun).collect();
        for &p in &params {
            if let Some(d) = default_value(f, p) {
                if !is_safe_value(cx, d, &params) {
                    return;
                }
            }
        }
        if self.pass_through(cx, direct, &params) {
            out.at(fun, psi_start(f, fun), MSG);
        }
    }

    fn visit_getter(&self, cx: &mut Sem, acc: u32, out: &mut Sink) {
        let f = cx.f;
        if !is_getter(f, acc) {
            return;
        }
        let Some(prop) = f.tree.parent_of(acc).filter(|&p| f.tree.k(p) == K::Property) else { return };
        if is_local(f, prop) || f.annotations(acc).next().is_none() {
            return;
        }
        let Some(direct) = direct_call(f, body_expression(f, acc)) else { return };
        if f.tree.ancestor(prop, &[K::Class, K::EnumEntry]).is_some_and(|c| f.tree.k(c) == K::Class && is_interface(f, c)) {
            return;
        }
        if INELIGIBLE_MODIFIERS.iter().any(|&m| f.has_modifier(acc, m) || f.has_modifier(prop, m)) {
            return;
        }
        // Annotations aimed at the getter from the property (`@get:…`) are not read.
        if written_annotations(f, prop).iter().any(|(_, target)| *target) {
            return;
        }
        let anns = resolved_annotations(cx, acc);
        let text_composable = anns.iter().any(|(n, _)| n == "Composable");
        if !text_composable && has_any(&anns, &[COMPOSABLE]) != Some(true) {
            return;
        }
        if let Some(t) = declared_type(f, prop) {
            let t = cx.type_of_ref(t);
            if is_unit(&t) != Some(true) {
                return;
            }
        } else if body_expression(f, acc).map_or(true, |b| f.tree.k(b) == K::Block) {
            // A getter with a block body and no type does not compile.
            return;
        }
        if has_any(&anns, INELIGIBLE_ANNOTATIONS) != Some(false) {
            return;
        }
        if self.pass_through(cx, direct, &[]) {
            out.at(acc, psi_start(f, acc), MSG);
        }
    }

    /// `checkPassThrough`, after `directCall`: the call is of a composable that returns `Unit`,
    /// with static arguments and receiver.
    fn pass_through(&self, cx: &mut Sem, (call, receiver): (u32, Option<u32>), params: &[u32]) -> bool {
        let f = cx.f;
        if let Some(r) = receiver {
            if !is_safe_receiver(cx, r, params) {
                return false;
            }
        }
        // Whichever of the candidates the compiler picks: a final composable returning `Unit`,
        // without an ineligible annotation (`isComposableCall`, `returnsUnit`,
        // `hasIneligibleContract`).
        let Some(sigs) = callees(cx, call) else { return false };
        let single = sigs.len() == 1;
        for sig in &sigs {
            let Some(callee) = callee_facts(cx, sig) else { return false };
            if !callee.annotations.iter().any(|a| a == COMPOSABLE) {
                return false;
            }
            let ret = if single && sig.ret == Ty::Unknown { cx.call_type(call) } else { sig.ret.clone() };
            if is_unit(&ret) != Some(true) {
                return false;
            }
            if callee.not_final || callee.annotations.iter().any(|a| INELIGIBLE_ANNOTATIONS.contains(&a.as_str())) {
                return false;
            }
        }
        // Every argument: no spread, a static value. A trailing lambda is none.
        if f.tree.children(call).any(|c| f.tree.k(c) == K::LambdaArgument) {
            return false;
        }
        let args: Vec<u32> = value_args(f, call).collect();
        for a in args {
            let Some(e) = arg_expression(f, a) else { return false };
            if is_spread(f, a) || !is_safe_value(cx, e, params) {
                return false;
            }
        }
        true
    }
}

/// `bodyExpression.singleBodyExpression()?.directCall()`: the body's one statement (or its
/// expression), deparenthesized, as a call and its receiver, if it is `f(…)` or `r.f(…)`.
fn direct_call(f: &KtFile, body: Option<u32>) -> Option<(u32, Option<u32>)> {
    let body = body?;
    let single = if f.tree.k(body) == K::Block {
        let mut st = statements(f, body);
        match (st.next(), st.next()) {
            (Some(s), None) => s,
            _ => return None,
        }
    } else {
        body
    };
    let single = deparenthesize(f, single);
    match f.tree.k(single) {
        K::Call => Some((single, None)),
        K::DotQualified => {
            let (recv, sel) = qualified_parts(f, single)?;
            (f.tree.k(sel) == K::Call).then_some((sel, Some(recv)))
        }
        _ => None,
    }
}

/// `getSpreadElement() != null`: `*` before the argument's expression.
fn is_spread(f: &KtFile, arg: u32) -> bool {
    let Some(e) = arg_expression(f, arg) else { return false };
    let start = f.tree.tok_start[e as usize];
    (f.tree.tok_start[arg as usize]..start).any(|t| f.tok(t).kind == T::Mul)
}

/// A parameter's default value: the expression after its `=`.
fn default_value(f: &KtFile, p: u32) -> Option<u32> {
    let eq = f.own_token(p, T::Eq)?;
    f.tree.children(p).find(|&c| f.tree.tok_start[c as usize] > eq && is_expression(f.tree.k(c)))
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.ignores_previews = cfg.bool("ignoresPreviews", true);
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Fun, K::PropertyAccessor]
    }

    fn sem_node(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        match cx.f.tree.k(n) {
            K::Fun => self.visit_function(cx, n, out),
            K::PropertyAccessor => self.visit_getter(cx, n, out),
            _ => {}
        }
    }
}
