//! Coil3 lint (coil3.lint.CoilIssueRegistry): the checks that ship inside the library's AAR (its `lint.jar`).
//!
//! Source: `coil3.lint.ErrorFunctionDetector` in the `lint.jar` of `coil-core-android` 3.7.0 (3.4.0 is
//! the first release with one; 3.6.3's does the same).
//! Issues:
//! - CoilErrorFunction: Kotlin stdlib `error()` used inside ImageRequest.Builder
//!
//! The detector visits calls of a function called `error` (whatever the file calls it) that resolve to
//! `kotlin.error`, and reports the ones inside a lambda (any around it, not only the nearest) whose
//! UAST parent is a call
//! - whose receiver's type has `ImageRequest.Builder` in its text, type arguments included, or
//!   `ImageView` when the function is called `load`; or
//! - of a function that has `ImageRequest.Builder` in the text of its result's or a parameter's type.
//!
//! Both halves are answered only where they are certain, and only for code that lint visits (not the
//! guard of a `when` branch, a value class's accessors, `{ … }()`).
//!
//! Which `error` it is: in a builder's lambda its members `error(Image?)` and
//! `error((ImageRequest) -> Image?)`, the extensions `coil3.request.error` where they are imported, and
//! whatever an enclosing receiver calls so come before `kotlin.error`. The compiler goes past them when
//! none takes the argument, and so does `Sem::past_inapplicable`.
//!
//! Smart casts can bring other functions in: one the flow does not follow (`if (x.y is Image)
//! error(x.y)`) counts as one that may be, and the call is reported only where it changes nothing.
//!
//! Which call it is: the receiver's type is the one of the value, not the one the extension declares
//! (`fun View.load` on an `ImageView`), smart casts applied for an extension, but not for a member that
//! the declared type has too (`is_builder_call`). A labeled or parenthesized lambda has no call for a
//! parent, the argument of a functional interface's constructor has no function to resolve, nor has a
//! call of a local function in a file that has nothing at top level but classes, and a class that is
//! constructed is no result.

use super::chrome_os_source::call_start;
use super::compose_ui::has_facade;
use super::smart_casts::{self, Checked};
use super::types::Typed;
use super::{intent_null_action, keep_rule};
use crate::classpath::class_flags;
use crate::rules::prelude::*;
use crate::sem::infer::{Cand, Qual};
use crate::sem::stub::{flag, Decl, DeclKind, NONE};
use crate::sem::ty::{self, Null, Ty, Variance};
use crate::sem::{is_nested, Cls, Sig, SigKind};

pub const IMPLEMENTED: bool = true;

pub static COIL_ERROR_FUNCTION: RuleMeta = RuleMeta {
    id: "CoilErrorFunction",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&COIL_ERROR_FUNCTION];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const MESSAGE: &str = "Using `kotlin.error()` inside `ImageRequest.Builder`. Did you mean to use Coil's `error()` extension function to set an error image? If yes, import `coil3.request.error` instead.";

const BUILDER: &str = "ImageRequest.Builder";
const IMAGE_VIEW: &str = "ImageView";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(name) = callee_name(f, call) else { return };
        let name = name.strip_prefix(b"`").and_then(|n| n.strip_suffix(b"`")).unwrap_or(name);
        // `import kotlin.error as fail`: lint visits `fail(…)` too.
        if name != b"error" && !cx.imports().iter().any(|i| i.path == b"kotlin.error" && i.alias == Some(name)) {
            return;
        }
        // The check comes with Coil 3.
        if cx.sem.class("coil3.request.ImageRequest").is_none() {
            return;
        }
        if !is_in_refused_class(f, call) && intent_null_action::is_visited(f, call) && keep_rule::is_visited(cx, call) && in_builder_lambda(cx, call) && is_kotlin_error(cx, call) {
            out.report(&COIL_ERROR_FUNCTION, call, call_start(f, call), MESSAGE);
        }
    }
}

/// Whether the code is in a nested class of an `inner` one. The compiler refuses such a class, and what
/// it sees there is not certain.
fn is_in_refused_class(f: &KtFile, call: u32) -> bool {
    let mut n = call;
    while let Some(p) = f.tree.parent_of(n) {
        if f.tree.k(p) == K::ClassBody && is_nested(f, n) && f.tree.parent_of(p).is_some_and(|c| f.has_modifier(c, Soft::Inner)) {
            return true;
        }
        n = p;
    }
    false
}

/// Whether a call certainly calls `kotlin.error`.
fn is_kotlin_error(cx: &mut Typed, call: u32) -> bool {
    let stdlib = |s: &Sig| s.kind == SigKind::Fun && !s.member && &*s.owner == "kotlin" && &*s.name == "error";
    // `kotlin.error(…)`; a receiver of any other kind has a function of its own.
    if cx.sem.call_receiver(call).is_some() {
        return cx.sem.lambdas_are_certain(call) && cx.sem.callees(call).is_some_and(|cands| cands.iter().all(|c| stdlib(&c.sig)));
    }
    let given = generated_resource(cx, call);
    let e = value_args(cx.f, call).next().and_then(|a| arg_expression(cx.f, a));
    // What the code before the call says the receivers around it and the argument may be too.
    let checked = smart_casts::checked(cx, call);
    if smart_casts::may_be_retyped(cx, call, e, &checked) {
        return false;
    }
    let around = smart_casts::implicit_receivers(cx, call);
    let also: Vec<Ty> = checked.iter().filter(|c| around.iter().any(|r| may_be(cx, r, c))).map(|c| c.ty.clone()).collect();
    let casts: Vec<(Ty, Ty)> = checked.iter().map(|c| (c.value.clone(), c.ty.clone())).collect();
    let mut types = vec![given.clone()];
    if let Some(e) = e.filter(|&e| given.is_none() && cx.f.tree.descendants(e).chain([e]).any(|n| matches!(cx.f.tree.k(n), K::NameRef | K::This))) {
        let ty = cx.sem.flow_type(e).ty;
        types.extend((ty != Ty::Unknown).then(|| Some(ty::with_null(ty.clone(), Null::NotNull))));
        types.extend(checked.iter().filter(|c| may_be(cx, &ty, c)).map(|c| Some(ty::with_null(c.ty.clone(), Null::NotNull))));
    }
    types.into_iter().all(|t| cx.sem.past_inapplicable(call, t, &also, &casts).is_some_and(|s| stdlib(&s)))
}

/// The type of an argument `R.drawable.x` whose `R` nothing declares: an Android build generates
/// it, and lint has the class. (Its command line has not, and the argument no type.)
fn generated_resource(cx: &mut Typed, call: u32) -> Option<Ty> {
    if !cx.gradle() {
        return None;
    }
    let f = cx.f;
    let e = deparenthesize(f, value_args(f, call).next().and_then(|a| arg_expression(f, a))?);
    let parts = |n: u32| qualified_parts(f, n).filter(|_| f.tree.k(n) == K::DotQualified);
    let (group, _) = parts(e).filter(|&(_, s)| f.tree.k(s) == K::NameRef)?;
    let (r, ty) = parts(group)?;
    // `R.styleable.X` is an array.
    if !matches!(f.text(ty), b"drawable" | b"mipmap" | b"string" | b"color" | b"dimen" | b"layout" | b"id" | b"raw" | b"attr" | b"style") {
        return None;
    }
    let generated = match parts(r) {
        Some((package, last)) => f.text(last) == b"R" && matches!(cx.sem.qualifier(package), Qual::Package(_)) && !matches!(cx.sem.qualifier(r), Qual::Class(_)),
        None => (f.text(r) == b"R" || cx.imports().iter().any(|i| i.path.ends_with(b".R") && i.alias == Some(f.text(r)))) && matches!(cx.sem.qualifier(r), Qual::Unknown(_)),
    };
    generated.then(|| ty::cls("kotlin.Int"))
}

/// Whether a lambda around `node` is certainly an argument of a call the detector knows.
fn in_builder_lambda(cx: &mut Typed, node: u32) -> bool {
    let f = cx.f;
    let mut n = node;
    while let Some(p) = f.tree.parent_of(n) {
        // An anonymous function is a lambda to UAST.
        if (f.tree.k(p) == K::Lambda || (f.tree.k(p) == K::Fun && f.name(p).is_none())) && call_of(f, p).is_some_and(|call| is_builder_call(cx, call)) {
            return true;
        }
        n = p;
    }
    false
}

/// The call that is the UAST parent of a lambda: the one it is an argument of, written as it is or
/// annotated.
fn call_of(f: &KtFile, lambda: u32) -> Option<u32> {
    let mut p = f.tree.parent_of(lambda)?;
    if f.tree.k(p) == K::Annotated {
        p = f.tree.parent_of(p)?;
    }
    let call = match f.tree.k(p) {
        K::LambdaArgument => f.tree.parent_of(p)?,
        K::ValueArgument => f.tree.parent_of(p).and_then(|list| f.tree.parent_of(list))?,
        _ => return None,
    };
    (f.tree.k(call) == K::Call).then_some(call)
}

/// Whether the function a call means makes it one the detector knows.
fn is_builder_call(cx: &mut Typed, call: u32) -> bool {
    // (Of several, lint may find none: `list.sumOf { error("x") }` is ambiguous.)
    let Some([c]) = cx.sem.callees(call).and_then(|c| <[Cand; 1]>::try_from(c).ok()) else { return false };
    if smart_casts::may_rebind(cx, call) {
        return false;
    }
    if has_method(cx, &c) && by_signature(cx, &c.sig) {
        return true;
    }
    let checked = smart_casts::checked(cx, call);
    match cx.sem.call_receiver(call) {
        Some(r) => by_receiver(cx, r, &c, &checked),
        None => c.recv.as_ref().is_some_and(|t| of_receiver(cx, &c.sig, t) && !is_other(cx, &c.sig, t, &checked)),
    }
}

/// Whether lint has a method for a function. It puts a local one in the file's facade class, so it has
/// none where there is no such class; the same goes for an `expect` one, and it has none for what an
/// `expect` class declares.
fn has_method(cx: &mut Typed, c: &Cand) -> bool {
    let Some((file, mut decl)) = c.sig.decl else {
        let local = c.sig.flags & flag::FN_INVOKE == 0 && c.recv.is_none() && c.sig.owner.is_empty();
        return !local || has_facade(cx.f);
    };
    let decls = &cx.sem.w.files[file as usize].decls;
    let top = |d: &Decl| d.parent == NONE && d.flags & flag::EXPECT == 0 && matches!(d.kind, DeclKind::Fun | DeclKind::Prop | DeclKind::TypeAlias);
    if decls[decl as usize].parent == NONE && decls.iter().any(top) {
        return true;
    }
    while decl != NONE {
        if decls[decl as usize].flags & flag::EXPECT != 0 {
            return false;
        }
        decl = decls[decl as usize].parent;
    }
    true
}

/// By the types the function declares.
fn by_signature(cx: &mut Typed, s: &Sig) -> bool {
    if s.kind == SigKind::Ctor && cx.sem.is_interface(&s.owner) {
        return false;
    }
    let result = Some(&s.ret).filter(|_| s.kind != SigKind::Ctor);
    s.params.iter().map(|p| &p.ty).chain(result).chain(&s.recv).any(|t| mentions(cx, t, BUILDER) && !is_value_class(cx, t))
}

/// Whether a function has what is in `t` in place of it: `Result<ImageRequest.Builder>` is an `Object`.
fn is_value_class(cx: &mut Typed, t: &Ty) -> bool {
    match ty::fq_of(t).and_then(|fq| cx.sem.class(fq)) {
        Some(Cls::Proj(id)) => cx.sem.w.decl(id).flags & flag::VALUE != 0,
        Some(Cls::Lib(l)) => l.flags & class_flags::VALUE != 0,
        None => true,
    }
}

/// Whether a function on a receiver of type `t` is one the detector knows.
fn of_receiver(cx: &mut Typed, s: &Sig, t: &Ty) -> bool {
    mentions(cx, t, BUILDER) || (&*s.name == "load" && s.flags & flag::FN_INVOKE == 0 && mentions(cx, t, IMAGE_VIEW))
}

/// Whether a value of type `t` may be a `checked.ty` too. (The compiler takes the word of an `is`
/// for a final class that is none too.)
fn may_be(cx: &mut Typed, t: &Ty, checked: &Checked) -> bool {
    smart_casts::is_news(cx, t, checked) || (ty::fq_of(t).is_some() && ty::fq_of(t) == ty::fq_of(&checked.value) && ty::fq_of(t) != ty::fq_of(&checked.ty))
}

/// Whether a receiver of type `t` may be smart cast to a type the detector does not know.
fn is_other(cx: &mut Typed, s: &Sig, t: &Ty, checked: &[Checked]) -> bool {
    checked.iter().any(|c| !of_receiver(cx, s, &c.ty) && may_be(cx, t, c))
}

/// By the type of the receiver `r` as it is written before the call.
fn by_receiver(cx: &mut Typed, r: u32, c: &Cand, checked: &[Checked]) -> bool {
    let Some(t) = &c.recv else { return false };
    if cx.sem.rests_on_a_guess(r) {
        return false;
    }
    let f = cx.f;
    let e = deparenthesize(f, r);
    // Only a name, `this` or a chain of them is smart cast.
    let stable = match f.tree.k(e) {
        K::NameRef | K::This => true,
        K::DotQualified | K::SafeQualified => qualified_parts(f, e).is_none_or(|(_, s)| f.tree.k(s) == K::NameRef),
        _ => false,
    };
    if !stable || matches!(cx.sem.qualifier(r), Qual::Class(_)) {
        return of_receiver(cx, &c.sig, t);
    }
    // A member is called on the type the value is declared with where that has it.
    let narrowed = cx.sem.flow_type(e).ty;
    let declared = if c.sig.recv.is_some() { narrowed.clone() } else { cx.sem.plain_type(e) };
    of_receiver(cx, &c.sig, &narrowed) && !is_other(cx, &c.sig, &narrowed, checked) && of_receiver(cx, &c.sig, &declared)
}

/// Whether the canonical text of a type has `name` in it (in one of the classes it names).
fn mentions(cx: &mut Typed, t: &Ty, name: &str) -> bool {
    let Ty::Class { fq, args, suspend_fn, .. } = t else { return false };
    let function = ty::is_fn_class(fq);
    // A function of more than 22 parameters is a `FunctionN` of its result.
    if function && args.len() > 22 {
        return args.last().is_some_and(|a| mentions(cx, &a.ty, name));
    }
    if fq.contains(name) {
        return true;
    }
    // `KFunction1<Builder, Unit>` is no class of Java's.
    if fq.starts_with("kotlin.reflect.") && fq.ends_with(|c: char| c.is_ascii_digit()) && fq.contains("Function") {
        return false;
    }
    // The type arguments that Java has: none where one is `Nothing` (`Builder.() -> Nothing` is a
    // `Function1`), nor one projected against the parameter's variance (`List<in Builder>`), nor the
    // `in` one of an array, which is an `Object[]`.
    let mut found = false;
    for (i, a) in args.iter().enumerate() {
        let declared = cx.sem.decl_variance(fq, i, args.len());
        let result = *suspend_fn && i + 1 == args.len();
        match &a.ty {
            Ty::Class { fq, null, .. } if &**fq == "kotlin.Nothing" && !result && (declared != Variance::In || *null == Null::Nullable) => return false,
            // (It may be `Nothing?`: `Pair(null, builder)`.)
            Ty::Unknown if a.variance != Variance::Star => return false,
            _ => {}
        }
        let kept = match a.variance {
            Variance::In => declared != Variance::Out && &**fq != "kotlin.Array",
            Variance::Out => declared != Variance::In,
            _ => true,
        };
        found |= kept && mentions(cx, &a.ty, name);
    }
    found
}
