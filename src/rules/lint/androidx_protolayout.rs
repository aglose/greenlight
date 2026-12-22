//! androidx.wear.protolayout lint (ProtoLayoutIssueRegistry): the checks that ship inside
//! protolayout-expression's AAR (its `lint.jar`).
//!
//! Source: androidx `wear/protolayout/protolayout-lint` (`ProtoLayoutMinSchemaDetector`,
//! `ResponsiveLayoutDetector`), checked against protolayout 1.4.2's `lint.jar`.
//! Issues: ProtoLayoutMinSchema, ProtoLayoutPrimaryLayoutResponsive,
//! ProtoLayoutEdgeContentLayoutResponsive.
//!
//! `ProtoLayoutMinSchema` reports a call of a function annotated `@RequiresSchemaVersion` where
//! neither the function around it is annotated with that version nor the API level that brings it
//! is certain. In lint 9.6 it reaches only functions of the module's own source: lint finds the
//! annotation on a compiled method (protolayout's own API, another module's code), but UAST gives
//! its numbers as `UnknownJavaExpression`, which evaluate to nothing, and the detector takes the
//! annotation for absent. A module's `minSdk` does not count, whatever the issue's text says.
//!
//! The other two report a `PrimaryLayout.Builder` or `EdgeContentLayout.Builder` on which
//! `setResponsiveContentInsetEnabled(true)` is not called, following the value (`dataflow`)
//! inside the innermost call around it, else the function or property.

use super::api::{guarded_at, int_literal, min_sdk_from_method_name, staying_branches, unsure_names};
use super::bidirectional_text::use_site;
use super::chrome_os_source::{call_arg_count, call_start, first_arg};
use super::dataflow::{self, DataFlowHandler};
use super::rtl::{has_jvm_no_arg_constructor, is_value_class};
use super::tile_service_activity::types::resolve_name;
use super::types::Typed;
use crate::classpath::Ann;
use crate::rules::prelude::*;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::{flag, DeclId, DeclKind, Hint};
use crate::sem::ty::{self, Null, Ty};
use crate::sem::{Cls, Local, Sig, SigKind};
use std::sync::Arc;

pub const IMPLEMENTED: bool = true;

pub static MIN_SCHEMA: RuleMeta = RuleMeta {
    id: "ProtoLayoutMinSchema",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static PRIMARY_LAYOUT: RuleMeta = RuleMeta {
    id: "ProtoLayoutPrimaryLayoutResponsive",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static EDGE_CONTENT_LAYOUT: RuleMeta = RuleMeta {
    id: "ProtoLayoutEdgeContentLayoutResponsive",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&MIN_SCHEMA, &PRIMARY_LAYOUT, &EDGE_CONTENT_LAYOUT];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const SCHEMA: &[&str] = &["androidx.wear.protolayout.expression.RequiresSchemaVersion"];
const CHECKS_SDK: &str = "androidx.annotation.ChecksSdkIntAtLeast";

const SET_RESPONSIVE: &[u8] = b"setResponsiveContentInsetEnabled";

/// The builders, each with its issue and message.
static BUILDERS: [(&str, &RuleMeta, &str); 2] = [
    (
        "androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder",
        &PRIMARY_LAYOUT,
        "PrimaryLayout used, but responsiveness isn't set: Please call\n`setResponsiveContentInsetEnabled(true)` for the best results across\ndifferent screen sizes.",
    ),
    (
        "androidx.wear.protolayout.material.layouts.EdgeContentLayout.Builder",
        &EDGE_CONTENT_LAYOUT,
        "EdgeContentLayout used, but responsiveness isn't set: Please call\n`setResponsiveContentInsetEnabled(true)` for the best results across\ndifferent screen sizes and update to the looks of layout.",
    ),
];

/// A call that needs a newer schema: `a` is the message, `c` the names that would make it
/// uncertain, `n` how many times lint reports it.
const NEEDS_SCHEMA: u16 = 1;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::SuperTypeCallEntry, K::ConstructorDelegationCall]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        if out.is_enabled(&MIN_SCHEMA) {
            min_schema(cx, call, out);
        }
        if cx.f.tree.k(call) == K::Call && (out.is_enabled(&PRIMARY_LAYOUT) || out.is_enabled(&EDGE_CONTENT_LAYOUT)) {
            responsive(cx, call, out);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        for fact in p.own(NEEDS_SCHEMA) {
            if unsure_names(p, p.s(fact.c)) {
                continue;
            }
            for _ in 0..fact.n {
                out.report(&MIN_SCHEMA, fact, p.str(fact.a).to_string());
            }
        }
    }
}

// --- ProtoLayoutMinSchema ----------------------------------------------------------------------

/// `SchemaAnnotation`.
#[derive(Clone, Copy, PartialEq)]
struct Schema {
    major: i64,
    minor: i64,
}

impl Schema {
    /// `isCoveredBySchemaAnnotation`.
    fn within(self, other: Schema) -> bool {
        (self.major, self.minor) <= (other.major, other.minor)
    }

    /// `toMinSdk`: the API level that brings the schema, by its minor version alone; `None`
    /// when lint knows of none. Past the versions it knows (`newest`), `ApiConstraint.get(Int.MAX_VALUE)`
    /// overflows to a level any constraint is above: 0 here.
    fn min_sdk(self, newest: i64) -> Option<u32> {
        Some(match self.minor {
            ..=100 => return None,
            minor if minor > newest => 0,
            101..=200 => 33,
            201..=300 => 34,
            301..=400 => 35,
            401..=500 => 36,
            501..=600 => 37,
            _ => 0,
        })
    }
}

/// The newest minor version whose API level the detector knows, by the release of the library: what
/// a class of protolayout-expression's 1.4 or 1.3 says of its `lint.jar`. 1.2 knows 400 and 1.1
/// 300, and no class tells those two apart: the lower one, with which less is reported.
fn newest_schema(cx: &mut Typed) -> i64 {
    let mut has = |class: &str| cx.sem.class(&format!("androidx.wear.protolayout.expression.{class}")).is_some();
    if has("PlatformEventSources.DynamicLayoutUpdateStatus") {
        600
    } else if has("DynamicDataMap") {
        500
    } else {
        300
    }
}

fn min_schema(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let found = if f.tree.k(call) == K::Call {
        // By the function's own name, by an import's alias, or of an `invoke`.
        let Some(name) = callee_name(f, call) else { return };
        let aliased = cx.sem.fs.imports.iter().any(|i| i.aliased && i.name.as_bytes() == name);
        let Ok(name) = std::str::from_utf8(name) else { return };
        if !aliased && !cx.may_be_annotated(name, SCHEMA) && !cx.may_be_annotated("invoke", SCHEMA) {
            return;
        }
        cx.for_all_callees(call, |cx, c| on_method(cx, call, &c.sig, 0))
    } else {
        if !cx.any_may_be_annotated(SCHEMA) {
            return;
        }
        on_constructor_called(cx, call)
    };
    let Some(OnMethod::Is(schema)) = found else { return };
    if schema.major <= 1 && schema.minor <= 100 {
        return;
    }
    // Gradle analyses the tests apart from the module's code, which can then be compiled to lint
    // (not measured).
    if cx.is_test_source() {
        return;
    }
    if is_unvisited(f, call) || has_quoted_alias(f) || expects(cx) {
        return;
    }
    let Some(callers) = callers(cx, call) else { return };
    let mut times = 0;
    for entries in callers {
        match on_caller(cx, &entries) {
            Some(Some(own)) if schema.within(own) => {}
            Some(_) => times += 1,
            None => return,
        }
    }
    if times == 0 {
        return;
    }
    if is_under_alias(cx, call) || silenced_on_constructor(f, call, &MIN_SCHEMA) {
        return;
    }
    let newest = newest_schema(cx);
    let names = match schema.min_sdk(newest) {
        Some(api) => match guarded_at(f, call, api) {
            Some((false, names, codes)) if staying_branches(f, call).into_iter().all(|b| leaves(cx, b) == Some(false)) && codes.iter().all(|&n| is_version_code(cx, n)) => names,
            _ => return,
        },
        None => Vec::new(),
    };
    if !names.split(|&b| b == b',').filter(|n| !n.is_empty()).all(|n| says_no_level(cx, call, n)) {
        return;
    }
    let msg = format!("This API is not guaranteed to be available on the device (requires schema {}.{}).", schema.major, schema.minor);
    out.fact(NEEDS_SCHEMA, call, call_start(f, call), msg.as_bytes(), b"", &names, times);
}

/// Whether a name `guarded_at` took for one of `Build.VERSION_CODES` is: not a constant of the
/// project by that name, nor an alias of another code.
fn is_version_code(cx: &mut Typed, name: u32) -> bool {
    const CODES: &str = "android.os.Build.VERSION_CODES";
    let f = cx.f;
    if let Some((recv, _)) = f.tree.parent_of(name).and_then(|q| qualified_parts(f, q)).filter(|&(_, s)| s == name) {
        return matches!(cx.sem.qualifier(recv), Qual::Class(c) if &*c == CODES);
    }
    match cx.sem.resolve_value(name, f.text(name)) {
        Val::Top(sigs) => sigs.iter().all(|s| &*s.owner == CODES && s.name.as_bytes() == f.text(name)),
        _ => false,
    }
}

/// `UExpression.isUnconditionalReturn`, with the calls that never return (`exitProcess(1)`, a
/// project function of type `Nothing`). `None`: not certain.
fn leaves(cx: &mut Typed, e: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    let any = |cx: &mut Typed, mut of: Box<dyn Iterator<Item = u32> + '_>| of.try_fold(false, |seen, c| if seen { Some(true) } else { leaves(cx, c) });
    match tree.k(e) {
        K::Return | K::Throw => Some(true),
        K::Block | K::Then | K::Else | K::Parenthesized | K::Annotated => any(cx, Box::new(tree.children(e))),
        K::If => {
            let part = |cx: &mut Typed, k: K| tree.child(e, k).map_or(Some(false), |p| tree.first_child(p).map_or(Some(false), |x| leaves(cx, x)));
            Some(part(cx, K::Condition)? || part(cx, K::Then)? && part(cx, K::Else)?)
        }
        K::When => {
            for entry in tree.children(e).filter(|&x| tree.k(x) == K::WhenEntry) {
                if !tree.last_child(entry).map_or(Some(false), |b| leaves(cx, b))? {
                    return Some(false);
                }
            }
            // Whether it has every case.
            None
        }
        K::Call => {
            if callee_name(f, e) == Some(b"fail") {
                return None;
            }
            match cx.sem.type_of(e) {
                Ty::Class { fq, .. } if &*fq == "kotlin.Nothing" => return Some(true),
                Ty::Unknown => return None,
                _ => {}
            }
            any(cx, Box::new(value_args(f, e).filter_map(|a| arg_expression(f, a))))
        }
        K::DotQualified | K::SafeQualified => any(cx, Box::new(tree.children(e))),
        _ => Some(false),
    }
}

/// Whether `node` is in what a call calls, where that is no name: `f()` in `f()()`, the lambda in
/// `{ f() }()`. UAST visits only the arguments of such a call.
fn is_unvisited(f: &KtFile, node: u32) -> bool {
    let tree = f.tree;
    std::iter::successors(Some(node), |&n| tree.parent_of(n)).any(|n| tree.parent_of(n).is_some_and(|p| tree.k(p) == K::Call && tree.first_child(p) == Some(n)))
}

/// Whether the module declares anything `expect`. UAST lacks what is declared so, and where the
/// `actual` is beside it, a call can be ambiguous to lint (measured).
fn expects(cx: &Typed) -> bool {
    let w = cx.sem.w;
    w.files.iter().filter(|f| f.module == cx.sem.fs.module).any(|f| f.decls.iter().any(|d| d.flags & flag::EXPECT != 0))
}

/// Whether the primary constructor silences `issue` in an `init` block or a superclass's arguments
/// around `node`: they are in the constructor to UAST.
fn silenced_on_constructor(f: &KtFile, node: u32, issue: &RuleMeta) -> bool {
    let tree = f.tree;
    std::iter::successors(Some(node), |&n| tree.parent_of(n)).filter(|&n| matches!(tree.k(n), K::ClassInitializer | K::SuperTypeCallEntry)).any(|n| {
        let class = tree.parent_of(n).and_then(|l| tree.parent_of(l));
        let Some(constructor) = class.and_then(|c| tree.child(c, K::PrimaryConstructor)) else { return false };
        f.annotations(constructor).filter(|&a| matches!(f.annotation_name(a), b"Suppress" | b"SuppressLint" | b"SuppressWarnings")).any(|a| {
            let written = tree.child(a, K::ValueArgumentList).into_iter().flat_map(|l| tree.descendants(l));
            written.filter(|&s| tree.k(s) == K::LiteralStringEntry).any(|s| crate::engine::lint_suppresses(f.text(s), issue))
        })
    })
}

/// Whether an annotation around `node` that silences lint or raises the level goes by another name
/// here (an alias of an import, a typealias), or names what it silences in more than a plain string
/// (`"ProtoLayout${"MinSchema"}"`): `guarded_at` and the suppressions go by what is written.
fn is_under_alias(cx: &mut Typed, node: u32) -> bool {
    const ASKED: [&str; 6] = [
        "android.annotation.SuppressLint",
        "android.annotation.TargetApi",
        "android.support.annotation.RequiresApi",
        "androidx.annotation.RequiresApi",
        "java.lang.SuppressWarnings",
        "kotlin.Suppress",
    ];
    let f = cx.f;
    let tree = f.tree;
    let mut at = Some(node);
    while let Some(n) = at {
        let written = tree.children(n).chain(tree.child(n, K::FileAnnotationList).into_iter().flat_map(|l| tree.children(l)));
        // An `init` block and a superclass's arguments are in the primary constructor to UAST.
        let constructor = matches!(tree.k(n), K::ClassInitializer | K::SuperTypeCallEntry).then(|| tree.parent_of(n).and_then(|l| tree.parent_of(l))).flatten().and_then(|c| tree.child(c, K::PrimaryConstructor));
        for a in f.annotations(n).chain(constructor.into_iter().flat_map(|c| f.annotations(c))).chain(written.filter(|&a| tree.k(a) == K::AnnotationEntry)) {
            let name = f.annotation_name(a);
            // One in backticks, whether its class is there to resolve or not.
            if name.strip_prefix(b"`").and_then(|n| n.strip_suffix(b"`")).is_some_and(|n| ASKED.iter().any(|q| q.as_bytes().rsplit(|&b| b == b'.').next() == Some(n))) {
                return true;
            }
            let imported = cx.imported(name).unwrap_or(name).to_vec();
            let own = imported.rsplit(|&b| b == b'.').next().unwrap_or(name);
            let class = match tree.child(a, K::TypeReference).map(|t| cx.sem.type_of_ref(t)) {
                Some(Ty::Class { fq, .. }) => fq.as_bytes().to_vec(),
                // A typealias of a class greenlight does not have.
                _ if cx.sem.w.files.iter().any(|w| w.decls.iter().any(|d| d.kind == DeclKind::TypeAlias && d.name.as_bytes() == own)) => return true,
                _ => imported,
            };
            if ASKED.iter().any(|q| q.as_bytes() == class) && class.rsplit(|&b| b == b'.').next() != Some(name) {
                return true;
            }
            if matches!(name, b"Suppress" | b"SuppressLint" | b"SuppressWarnings") && tree.descendants(a).any(|s| matches!(tree.k(s), K::EscapeStringEntry | K::ShortTemplateEntry | K::LongTemplateEntry)) {
                return true;
            }
        }
        at = tree.parent_of(n);
    }
    false
}

/// Whether an import of the file gives its alias in backticks: lint resolves nothing by such a
/// name (measured), an annotation's neither.
fn has_quoted_alias(f: &KtFile) -> bool {
    imports(f).any(|i| i.alias.is_some_and(|a| a.starts_with(b"`")))
}

/// Whether what a name `guarded_at` notes stands for around `call` is certain not to say which level
/// it checks for: lint reads that from a `@ChecksSdkIntAtLeast`, from a method's own name
/// (`isAtLeastT`) and from the body of a project's function or constructor. Each use of the name is
/// resolved, whatever `may_be_annotated` says: that depends on whether the run keeps what it reads
/// of the libraries. The project's functions called by their own name are left to `unsure_names`.
fn says_no_level(cx: &mut Typed, call: u32, noted: &[u8]) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let (kind, name) = (noted[0], &noted[1..]);
    if name == b"SDK_INT" {
        return true;
    }
    // `guarded_at` does not find a declaration of the file by a name in backticks.
    if name.starts_with(b"`") {
        return false;
    }
    let mut top = call;
    while let Some(p) = tree.parent_of(top).filter(|&p| tree.k(p) != K::File) {
        top = p;
    }
    let silent = |cx: &mut Typed, sig: &Sig| match sig.decl {
        Some(_) => (kind != b'p' && sig.kind != SigKind::Ctor && sig.name.as_bytes() == name).then_some(()),
        None if min_sdk_from_method_name(&sig.name).is_some() => None,
        // The annotation is not for constructors (`Runnable { … }` is one to the resolver).
        None if sig.kind == SigKind::Ctor => Some(()),
        None => cx.own_method_anns(sig)?.iter().all(|a| *a.fq != *CHECKS_SDK).then_some(()),
    };
    tree.descendants(top).all(|n| match (kind, tree.k(n)) {
        (b'f' | b'c', K::Call) if callee_name(f, n) == Some(name) => cx.for_all_callees(n, |cx, c| silent(cx, &c.sig)).is_some(),
        // Of a library's properties only a Java getter's annotations are read.
        (b'p', K::NameRef) if f.text(n) == name => match cx.getter(n) {
            Some(c) => silent(cx, &c.sig).is_some(),
            None => {
                let selector = tree.parent_of(n).and_then(|q| qualified_parts(f, q)).is_some_and(|(_, s)| s == n);
                !selector && matches!(cx.sem.resolve_value(n, name), Val::Local(_))
            }
        },
        _ => true,
    })
}

/// What `getAnnotationInHierarchy` and `asSchemaAnnotation` find on a method.
#[derive(Clone, Copy, PartialEq)]
enum OnMethod {
    /// No annotation, or no method lint resolves the call to.
    Nothing,
    /// A compiled method's annotation, whose numbers lint cannot read.
    Unread,
    Is(Schema),
}

/// For the call `call`; `None`: not certain.
fn on_method(cx: &mut Typed, call: u32, sig: &Sig, depth: u32) -> Option<OnMethod> {
    let Some(id) = sig.decl else {
        // The library's, or a function type's `invoke`; a local function is no method to lint.
        if depth == 0 {
            return Some(OnMethod::Nothing);
        }
        let anns = cx.own_method_anns(sig)?;
        return Some(if anns.iter().any(|a| *a.fq == *SCHEMA[0]) { OnMethod::Unread } else { OnMethod::Nothing });
    };
    if !matches!(sig.kind, SigKind::Fun | SigKind::Ctor) || depth > 16 {
        return None;
    }
    let anns = cx.own_method_anns(sig)?;
    // Kotlin does not resolve a call to a hidden function, and lint finds no annotation on one that
    // is overridden.
    if is_hidden(sig, &anns)? {
        return if depth == 0 { Some(OnMethod::Nothing) } else { None };
    }
    let compiled = cx.sem.w.files[id.0 as usize].module != cx.sem.fs.module;
    if let Some(ann) = anns.iter().find(|a| *a.fq == *SCHEMA[0]) {
        if compiled {
            return Some(OnMethod::Unread);
        }
        // By an alias in backticks (`has_quoted_alias`) it is no annotation lint resolves.
        let written = &cx.sem.w.files[id.0 as usize];
        if written.imports.iter().any(|i| i.aliased && written.src.windows(i.name.len() + 2).any(|w| w == format!("`{}`", i.name).as_bytes())) {
            return None;
        }
        if depth == 0 && !resolvable(cx, call, sig)? {
            return Some(OnMethod::Nothing);
        }
        let number = |name| match ann.value(name) {
            Some(crate::classpath::AnnValue::Int(i)) => Some(*i),
            _ => None,
        };
        return Some(OnMethod::Is(Schema { major: number("major")?, minor: number("minor")? }));
    }
    // The first of the methods it overrides that has one; the order matters only where two say
    // different things.
    let mut found = OnMethod::Nothing;
    for s in cx.direct_overridden(sig)? {
        match on_method(cx, call, &s, depth + 1)? {
            OnMethod::Nothing => {}
            OnMethod::Is(_) if !overrides_in_java(sig, &s) => return None,
            x if found == OnMethod::Nothing || found == x => found = x,
            _ => return None,
        }
    }
    if depth == 0 && found != OnMethod::Nothing && !resolvable(cx, call, sig)? {
        return Some(OnMethod::Nothing);
    }
    Some(found)
}

/// Whether a declaration annotated `anns` is hidden from Kotlin's calls or from Java's;
/// `None`: not certain.
fn is_hidden(sig: &Sig, anns: &[Arc<Ann>]) -> Option<bool> {
    if sig.flags & flag::HIDDEN != 0 {
        return Some(true);
    }
    for a in anns {
        match &*a.fq {
            "kotlin.jvm.JvmSynthetic" => return Some(true),
            // By the version of Kotlin the project is compiled for.
            "kotlin.DeprecatedSinceKotlin" | "kotlin.SinceKotlin" => return None,
            // The flag is a function's.
            "kotlin.Deprecated" if sig.kind == SigKind::Ctor && a.values.len() > 1 => return None,
            _ => {}
        }
    }
    Some(false)
}

/// Whether one of the annotation entries `on` makes a declaration of this file synthetic, or (with
/// `hidden`) hides it from calls: UAST then has not every accessor and constructor (measured).
fn is_out_of_uast(cx: &mut Typed, on: &[u32], hidden: bool) -> bool {
    let f = cx.f;
    on.iter().any(|&a| match cx.annotation_fq(a).as_deref() {
        Some("kotlin.jvm.JvmSynthetic") => true,
        Some("kotlin.DeprecatedSinceKotlin") => hidden,
        Some("kotlin.Deprecated") => hidden && !(f.text(a).ends_with(b"ERROR)") || f.text(a).ends_with(b"WARNING)")) && f.tree.child(a, K::ValueArgumentList).is_some_and(|l| f.tree.children(l).count() > 1),
        Some(_) => false,
        None => matches!(f.annotation_name(a), b"JvmSynthetic" | b"Deprecated"),
    })
}

/// Whether the method `sig` is certain to override `of` to Java too, as lint asks it. It does not
/// (measured) where a class gives a type parameter a type Java writes in two ways: `Int`, a function
/// type, `List<Int>` (`List<? extends Integer>` as a parameter, `List<Integer>` as an argument). The
/// result of a `suspend` function is a parameter too, of its `Continuation`.
fn overrides_in_java(sig: &Sig, of: &Sig) -> bool {
    fn names_param(t: &Ty, own: &[Box<str>]) -> bool {
        match t {
            Ty::Param { name, .. } => !own.iter().any(|o| **o == **name),
            Ty::Class { args, .. } => args.iter().any(|a| names_param(&a.ty, own)),
            Ty::Unknown => true,
        }
    }
    let types = |s: &Sig| s.recv.iter().chain(s.params.iter().map(|p| &p.ty)).chain((s.flags & flag::SUSPEND != 0).then_some(&s.ret)).cloned().collect::<Vec<Ty>>();
    let (here, there) = (types(sig), types(of));
    here.len() == there.len()
        && here.iter().zip(&there).all(|(h, t)| {
            !names_param(t, &of.tparams)
                || match h {
                    Ty::Param { .. } => matches!(t, Ty::Param { .. }),
                    Ty::Class { fq, args, null, .. } => {
                        let primitive = matches!(&**fq, "kotlin.Boolean" | "kotlin.Byte" | "kotlin.Char" | "kotlin.Double" | "kotlin.Float" | "kotlin.Int" | "kotlin.Long" | "kotlin.Short");
                        matches!(t, Ty::Param { .. }) && args.is_empty() && &**fq != "kotlin.Nothing" && !(primitive && *null == Null::NotNull)
                    }
                    Ty::Unknown => false,
                }
        })
}

/// `on_method` for the constructor that a superclass's call (`class A : B(1)`) or `this(…)` and
/// `super(…)` in a constructor call: every one that takes as many arguments must give the same.
fn on_constructor_called(cx: &mut Typed, call: u32) -> Option<OnMethod> {
    let f = cx.f;
    let tree = f.tree;
    let class = if tree.k(call) == K::SuperTypeCallEntry {
        project_class(cx, tree.child(call, K::TypeReference)?)?
    } else {
        let inside = tree.ancestor(call, &[K::ClassBody]).and_then(|b| tree.parent_of(b))?;
        if f.tok(f.tok_range(call).start).kind == T::This {
            let fq = cx.sem.class_fq_of_node(inside)?;
            cx.sem.w.classifier(&fq)?
        } else {
            // The superclass is among the types the class names, without a call.
            let world = cx.sem.w;
            let list = tree.child(inside, K::SuperTypeList)?;
            let named = tree.children(list).filter_map(|e| tree.child(e, K::TypeReference));
            named.filter_map(|t| project_class(cx, t)).find(|&id| world.decl(id).kind == DeclKind::Class)?
        }
    };
    let given = value_args(f, call).count();
    let mut found = None;
    for &k in &cx.sem.w.decl(class).children {
        if cx.sem.w.decl((class.0, k)).kind != DeclKind::Ctor {
            continue;
        }
        let s = cx.sem.proj_sig((class.0, k));
        let needed = s.params.iter().filter(|p| !p.has_default && !p.vararg).count();
        if given < needed || (given > s.params.len() && !s.params.iter().any(|p| p.vararg)) {
            continue;
        }
        let x = on_method(cx, call, &s, 0)?;
        if *found.get_or_insert(x) != x {
            return None;
        }
    }
    found
}

/// The project's class a type names.
fn project_class(cx: &mut Typed, type_ref: u32) -> Option<DeclId> {
    let t = cx.sem.type_of_ref(type_ref);
    match cx.sem.class(ty::fq_of(&t)?)? {
        Cls::Proj(id) => Some(id),
        Cls::Lib(_) => None,
    }
}

/// Whether lint resolves a call of the project's function to a method. It does not (measured)
/// where Java could not call it: an inline function with a `reified` parameter, one whose name
/// is mangled for a value class among its types, and a value class's constructor and members.
/// `None`: not certain.
fn resolvable(cx: &mut Typed, call: u32, sig: &Sig) -> Option<bool> {
    if sig.flags & (flag::EXPECT | flag::CONTEXT) != 0 {
        return None;
    }
    if sig.member && is_value_type(cx, &sig.owner)? {
        return Some(false);
    }
    if sig.flags & flag::INLINE != 0 && !sig.tparams.is_empty() {
        let id = sig.decl?;
        let fs = &cx.sem.w.files[id.0 as usize];
        if fs.file != cx.sem.fs.file {
            return None;
        }
        let list = cx.f.tree.child(fs.decls[id.1 as usize].node, K::TypeParameterList)?;
        if cx.f.tree.children(list).any(|p| cx.f.has_modifier(p, Soft::Reified)) {
            return Some(false);
        }
    }
    // A constructor keeps its name, and so does a member whose result type is not written, unless
    // it overrides one.
    let result = match &sig.ret {
        _ if sig.kind != SigKind::Fun => return Some(true),
        _ if !sig.member => None,
        _ if sig.flags & flag::OVERRIDE == 0 && infers_result(cx, sig) => None,
        Ty::Unknown => Some(cx.sem.type_of(call)),
        t => Some(t.clone()),
    };
    for t in sig.params.iter().map(|p| &p.ty).chain(&sig.recv).chain(&result) {
        match t {
            Ty::Class { fq, .. } => {
                if is_value_type(cx, fq)? {
                    return Some(false);
                }
            }
            Ty::Unknown => return None,
            _ => {}
        }
    }
    Some(true)
}

/// Whether a function's result type is not written.
fn infers_result(cx: &Typed, sig: &Sig) -> bool {
    sig.decl.is_some_and(|id| !matches!(cx.sem.w.decl(id).ret, Hint::Text(_)))
}

/// Whether a class is a `value` class; `None` when it is not known.
fn is_value_type(cx: &mut Typed, fq: &str) -> Option<bool> {
    Some(match cx.sem.class(fq)? {
        Cls::Proj(id) => cx.sem.w.decl(id).flags & flag::VALUE != 0,
        Cls::Lib(_) => cx.sem.w.cp.class(fq)?.flags & crate::classpath::class_flags::VALUE != 0,
    })
}

/// The annotations lint reads for the caller of a call at `n`: those of `getContainingUMethod`
/// (the innermost function, accessor or constructor around it, out of any class or lambda), else
/// of `getContainingUVariable` (the innermost property or local variable). One list for each time
/// UAST has the call (measured):
/// - nowhere: in a value class's `init` blocks and accessors, and an enum entry's `init` blocks;
/// - twice: in the default value of a primary constructor's property (the parameter's and the
///   property's), in the arguments of an anonymous object's superclass (the expression's and the
///   constructor's), in the superclass arguments and `init` blocks of a class to which Kotlin adds a
///   constructor without parameters, in a `@JvmStatic` function or accessor of a companion object
///   (the class around it has it too), and on the right of an assignment that calls a Java setter.
///
/// What holds of an outer declaration holds of all that is in it.
///
/// `None`: not certain.
fn callers(cx: &mut Typed, n: u32) -> Option<Vec<Vec<u32>>> {
    let f = cx.f;
    let tree = f.tree;
    let all = |d: u32| f.annotations(d).collect::<Vec<u32>>();
    let own = |d: u32| f.annotations(d).filter(|&a| use_site(f, a).is_none()).collect::<Vec<u32>>();
    let on_constructor = |class: u32| tree.child(class, K::PrimaryConstructor).map_or(Vec::new(), own);
    let class_of = |member: u32| tree.parent_of(member).filter(|&b| tree.k(b) == K::ClassBody).and_then(|b| tree.parent_of(b));
    // The visits that have their caller, how many still look for theirs, and the innermost
    // variable so far.
    let mut done: Vec<Vec<u32>> = Vec::new();
    let mut open = 1;
    let mut variable: Option<Vec<u32>> = None;
    let twice = |done: &mut Vec<Vec<u32>>, open: &mut usize| {
        done.extend_from_within(..);
        *open *= 2;
    };
    let mut child = n;
    // A superclass's call is in the constructors itself.
    let mut at = if tree.k(n) == K::SuperTypeCallEntry { Some(n) } else { tree.parent_of(n) };
    let (method, around) = loop {
        let Some(p) = at else { break (None, None) };
        match tree.k(p) {
            // A local function is a variable to UAST, one that does not show its annotations.
            K::Fun if f.name(p).is_some() && is_local(f, p) => {
                variable.get_or_insert_with(Vec::new);
            }
            K::Fun if f.name(p).is_some() => {
                if is_static_too(cx, p, p)? {
                    twice(&mut done, &mut open);
                }
                // Its receiver's (`@receiver:`) among them (measured).
                break (Some(all(p)), tree.parent_of(p));
            }
            // Not all of it is there in a value class.
            K::SecondaryConstructor if class_of(p).is_none_or(|c| is_value_class(f, c)) => return None,
            K::SecondaryConstructor => break (Some(own(p)), tree.parent_of(p)),
            K::PropertyAccessor => {
                let prop = tree.parent_of(p)?;
                if class_of(prop).is_some_and(|c| is_value_class(f, c)) {
                    return Some(Vec::new());
                }
                if is_static_too(cx, p, prop)? {
                    twice(&mut done, &mut open);
                }
                if is_out_of_uast(cx, &all(p), true) || is_out_of_uast(cx, &all(prop), false) {
                    return None;
                }
                let target = if crate::sem::stub::is_getter(f, p) { Soft::Get } else { Soft::Set };
                let on_property = f.annotations(prop).filter(|&a| use_site(f, a) == Some(target));
                break (Some(own(p).into_iter().chain(on_property).collect()), tree.parent_of(p));
            }
            K::ClassInitializer => {
                let class = class_of(p)?;
                if tree.k(class) == K::EnumEntry || is_value_class(f, class) {
                    return Some(Vec::new());
                }
                if tree.child(class, K::PrimaryConstructor).is_none() && members(f, class).any(|m| tree.k(m) == K::SecondaryConstructor && !own(m).is_empty()) {
                    return None;
                }
                if is_out_of_uast(cx, &on_constructor(class), true) {
                    return None;
                }
                if has_twin(cx, class)? {
                    twice(&mut done, &mut open);
                }
                break (Some(on_constructor(class)), tree.parent_of(p));
            }
            K::SuperTypeCallEntry => {
                let class = tree.parent_of(p).and_then(|l| tree.parent_of(l))?;
                match tree.k(class) {
                    K::Class => {
                        if is_out_of_uast(cx, &on_constructor(class), true) {
                            return None;
                        }
                        if has_twin(cx, class)? {
                            twice(&mut done, &mut open);
                        }
                        break (Some(on_constructor(class)), tree.parent_of(p));
                    }
                    K::ObjectDeclaration if p != n && tree.parent_of(class).is_some_and(|l| tree.k(l) == K::ObjectLiteral) => {
                        done.extend(std::iter::repeat_n(Vec::new(), open));
                    }
                    K::ObjectDeclaration => break (Some(Vec::new()), tree.parent_of(p)),
                    // An enum entry's arguments.
                    _ => {}
                }
            }
            // Not measured inside a function, or with an annotated constructor.
            K::DelegatedSuperTypeEntry => {
                let class = tree.parent_of(p).and_then(|l| tree.parent_of(l))?;
                if !on_constructor(class).is_empty() {
                    return None;
                }
                variable.get_or_insert_with(Vec::new);
            }
            K::ValueParameter => {
                let owner = tree.parent_of(p).and_then(|l| tree.parent_of(l))?;
                if tree.k(owner) == K::PrimaryConstructor {
                    let class = tree.parent_of(owner)?;
                    if is_value_class(f, class) || is_out_of_uast(cx, &own(owner), true) || is_out_of_uast(cx, &all(p), false) {
                        return None;
                    }
                    if f.own_token(p, T::Val).is_none() && f.own_token(p, T::Var).is_none() {
                        break (Some(own(owner)), tree.parent_of(p));
                    }
                    done.extend(std::iter::repeat_n(own(owner), open));
                    variable.get_or_insert_with(|| all(p));
                }
            }
            K::EnumEntry => {
                variable.get_or_insert_with(|| all(p));
            }
            // Only a script has one outside a function.
            K::DestructuringDeclaration if !is_local(f, p) => return None,
            K::Property | K::DestructuringDeclaration => {
                if is_out_of_uast(cx, &all(p), false) {
                    return None;
                }
                variable.get_or_insert_with(|| all(p));
            }
            K::Binary if f.op_kind(p) == T::Eq && tree.last_child(p) == Some(child) => {
                if tree.first_child(p).is_some_and(|to| is_java_setter(cx, to)) {
                    twice(&mut done, &mut open);
                }
            }
            K::AnnotationEntry | K::Script => return None,
            _ => {}
        }
        child = p;
        at = tree.parent_of(p);
    };
    let last = method.or(variable).unwrap_or_default();
    done.extend(std::iter::repeat_n(last, open));
    // UAST has the function itself as often as what is around it.
    let times = match around {
        Some(a) => callers(cx, a)?.len(),
        None => 1,
    };
    Some(std::iter::repeat_n(done, times).flatten().collect())
}

/// Whether Kotlin adds a constructor without parameters to a class: not beside a parameter of a
/// value class, which the constructor hides behind a marker (measured).
fn has_twin(cx: &mut Typed, class: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    if !has_jvm_no_arg_constructor(f, class) {
        return Some(false);
    }
    let constructor = tree.child(class, K::PrimaryConstructor)?;
    let mut overloads = f.annotations(constructor).filter_map(|a| tree.child(a, K::TypeReference));
    if overloads.any(|t| matches!(cx.sem.type_of_ref(t), Ty::Class { fq, .. } if &*fq == "kotlin.jvm.JvmOverloads")) {
        return Some(false);
    }
    Some(!names_value_class(cx, constructor)?)
}

/// Whether a type written for the declaration `d` (a parameter's, the receiver's, its own) is a
/// value class; `None` when it is not known.
fn names_value_class(cx: &mut Typed, d: u32) -> Option<bool> {
    let tree = cx.f.tree;
    let params = tree.child(d, K::ValueParameterList).into_iter().flat_map(|l| tree.children(l));
    for t in tree.children(d).chain(params.filter_map(|p| tree.child(p, K::TypeReference))).filter(|&t| tree.k(t) == K::TypeReference) {
        match cx.sem.type_of_ref(t) {
            Ty::Class { fq, .. } => {
                if is_value_type(cx, &fq)? {
                    return Some(true);
                }
            }
            Ty::Unknown => return None,
            _ => {}
        }
    }
    Some(false)
}

/// Whether a function or accessor `d` of a companion object is `@JvmStatic`, there or on its
/// property `on`, and one Java can call (measured: else UAST has it once).
fn is_static_too(cx: &mut Typed, d: u32, on: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    let holder = tree.parent_of(on).filter(|&b| tree.k(b) == K::ClassBody).and_then(|b| tree.parent_of(b));
    if !holder.is_some_and(|o| tree.k(o) == K::ObjectDeclaration && f.has_modifier(o, Soft::Companion)) {
        return Some(false);
    }
    let accessor = if crate::sem::stub::is_getter(f, d) { Soft::Get } else { Soft::Set };
    let on_property = f.annotations(on).filter(|&a| d == on || use_site(f, a).is_none_or(|s| s == accessor));
    let mut is_static = false;
    for a in f.annotations(d).chain(on_property) {
        let name = f.annotation_name(a);
        match tree.child(a, K::TypeReference).map_or(Ty::Unknown, |t| cx.sem.type_of_ref(t)) {
            Ty::Class { fq, .. } if &*fq == "kotlin.jvm.JvmStatic" => is_static = true,
            Ty::Unknown if name == b"JvmStatic" => return None,
            _ => {}
        }
    }
    if !is_static {
        return Some(false);
    }
    let on_both = f.annotations(d).chain(f.annotations(on)).collect::<Vec<u32>>();
    if is_out_of_uast(cx, &on_both, true) {
        return None;
    }
    let reified = tree.child(on, K::TypeParameterList).is_some_and(|l| tree.children(l).any(|p| f.has_modifier(p, Soft::Reified)));
    Some(!reified && !names_value_class(cx, on)?)
}

/// Whether an assignment to `to` calls a Java setter.
fn is_java_setter(cx: &mut Typed, to: u32) -> bool {
    match (cx.f.tree.k(to), qualified_parts(cx.f, to)) {
        (K::NameRef, _) => cx.sem.implicit_java_accessor(to, true).is_some(),
        (_, Some((recv, sel))) if cx.f.tree.k(sel) == K::NameRef => matches!(cx.sem.java_setter(recv, sel), Ok(Some(_))),
        _ => false,
    }
}

/// The schema a caller's annotations state; `Some(None)` when none is `@RequiresSchemaVersion`,
/// `None` when that or its numbers are not certain.
fn on_caller(cx: &mut Typed, entries: &[u32]) -> Option<Option<Schema>> {
    let f = cx.f;
    for &e in entries {
        match cx.annotation_fq(e) {
            Some(fq) if fq == SCHEMA[0] => {}
            Some(_) => continue,
            // A class greenlight does not have is not one it knows by that name.
            None if f.annotation_name(e) != b"RequiresSchemaVersion" => continue,
            None => return None,
        }
        let list = f.tree.child(e, K::ValueArgumentList)?;
        let number = |name: &[u8]| {
            let arg = f.tree.children(list).find(|&a| f.tree.k(a) == K::ValueArgument && f.tree.child(a, K::ValueArgumentName).is_some_and(|n| f.text(n) == name))?;
            let x = deparenthesize(f, arg_expression(f, arg)?);
            (f.tree.k(x) == K::IntConst).then(|| int_literal(f.text(x)))?
        };
        return Some(Some(Schema { major: number(b"major")?, minor: number(b"minor")? }));
    }
    Some(None)
}

// --- the responsive layouts --------------------------------------------------------------------

fn responsive(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    // A class's name, or a typealias's.
    if !callee_name(f, call).is_some_and(|n| n.first().is_some_and(u8::is_ascii_uppercase)) {
        return;
    }
    if !BUILDERS.iter().any(|(fq, ..)| cx.sem.class(fq).is_some()) {
        return;
    }
    let builder = cx.for_all_callees(call, |_, c| Some(if c.sig.kind == SigKind::Ctor { BUILDERS.iter().position(|(fq, ..)| *fq == &*c.sig.owner) } else { None }));
    let Some(Some(b)) = builder else { return };
    let (_, issue, msg) = BUILDERS[b];
    if !out.is_enabled(issue) {
        return;
    }
    if is_unvisited(f, call) || has_quoted_alias(f) || expects(cx) {
        return;
    }
    let Some(scope) = flow_scope(f, call) else { return };
    let sets = f.tree.descendants(scope).any(|n| f.tree.k(n) == K::Call && is_setter(f, n));
    if sets {
        let mut handler = Responsive::default();
        let state = dataflow::analyze(cx, scope, &[call], &mut handler);
        let unsure = handler.unsure || state.uncertain || state.failed_resolve;
        if !handler.set_otherwise && (handler.set_true || unsure) {
            return;
        }
    }
    if is_under_alias(cx, call) || silenced_on_constructor(f, call, issue) {
        return;
    }
    let Some(visits) = callers(cx, call) else { return };
    for _ in visits {
        out.report(issue, call, call_start(f, call), msg);
    }
}

/// Whether a call is of `setResponsiveContentInsetEnabled`, by its name.
fn is_setter(f: &KtFile, call: u32) -> bool {
    callee_name(f, call).is_some_and(|n| n.strip_prefix(b"`").and_then(|n| n.strip_suffix(b"`")).unwrap_or(n) == SET_RESPONSIVE)
}

/// What `ResponsiveLayoutDetector` follows the builder through: `getParentOfType` of a call (an
/// object literal, an enum entry and a call of another constructor or the superclass's are
/// calls to UAST), else of a method, else of the class, where only the property's own
/// initializer can hold the value (a field is not followed).
fn flow_scope(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    let mut at = tree.parent_of(call);
    while let Some(p) = at {
        match tree.k(p) {
            K::Call | K::ObjectLiteral | K::EnumEntry | K::SuperTypeCallEntry | K::ConstructorDelegationCall => return Some(p),
            K::Fun if f.name(p).is_some() && !is_local(f, p) => return Some(p),
            K::PropertyAccessor | K::SecondaryConstructor | K::ClassInitializer => return Some(p),
            K::Property if !is_local(f, p) => return Some(p),
            K::PrimaryConstructor | K::DelegatedSuperTypeEntry => return Some(p),
            _ => {}
        }
        at = tree.parent_of(p);
    }
    None
}

/// `ResponsiveLayoutDetector`'s `DataFlowAnalyzer`: a call with `true` answers the check, and any
/// other one is reported whatever else is called.
#[derive(Default)]
struct Responsive {
    set_true: bool,
    set_otherwise: bool,
    unsure: bool,
}

impl DataFlowHandler for Responsive {
    fn receiver(&mut self, cx: &mut Typed, call: u32) {
        let f = cx.f;
        if !is_setter(f, call) || call_arg_count(f, call) != 1 || is_unvisited(f, call) {
            return;
        }
        match first_arg(f, call).map_or(ANY, |e| outcomes(cx, e, 0)) {
            TRUE => self.set_true = true,
            o if o & TRUE == 0 => self.set_otherwise = true,
            _ => self.unsure = true,
        }
    }
}

// What `ConstantEvaluator.evaluate` can answer for an expression, as a set.
const TRUE: u8 = 1;
const FALSE: u8 = 2;
/// Nothing: the value is not constant to lint.
const NULL: u8 = 4;
/// A constant that is no Boolean.
const OTHER: u8 = 8;
const ANY: u8 = TRUE | FALSE | NULL | OTHER;

/// The answers of `op` for every pair of answers of its operands.
fn combine(a: u8, b: u8, op: impl Fn(u8, u8) -> u8) -> u8 {
    let mut out = 0;
    for x in [TRUE, FALSE, NULL, OTHER].into_iter().filter(|x| a & x != 0) {
        for y in [TRUE, FALSE, NULL, OTHER].into_iter().filter(|y| b & y != 0) {
            out |= op(x, y);
        }
    }
    out
}

/// What lint can take the expression's value for. `ANY` where greenlight does not know.
fn outcomes(cx: &mut Typed, e: u32, depth: u32) -> u8 {
    if depth > 16 {
        return ANY;
    }
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, e);
    let boolean = |b: bool| if b { TRUE } else { FALSE };
    match tree.k(e) {
        K::BoolConst => boolean(f.text(e) == b"true"),
        K::IntConst | K::FloatConst | K::CharConst => OTHER,
        K::Null | K::When | K::Try | K::IsExpr => NULL,
        K::Postfix if f.op_kind(e) == T::ExclExcl => NULL,
        K::BinaryWithType => match tree.first_child(e) {
            Some(x) if f.op_kind(e) == T::As => outcomes(cx, x, depth + 1),
            _ => ANY,
        },
        // Only an array's element is read.
        K::ArrayAccess => match tree.first_child(e) {
            Some(x) if outcomes(cx, x, depth + 1) & OTHER == 0 => NULL,
            _ => ANY,
        },
        K::Prefix if f.op_kind(e) == T::Excl => {
            let Some(x) = tree.last_child(e) else { return ANY };
            let x = outcomes(cx, x, depth + 1);
            combine(x, NULL, |x, _| match x {
                TRUE => FALSE,
                FALSE => TRUE,
                _ => NULL,
            })
        }
        K::Binary => {
            let (Some(l), Some(r)) = (tree.first_child(e), tree.last_child(e)) else { return ANY };
            let op = f.op_kind(e);
            if matches!(op, T::Elvis | T::In | T::NotIn) {
                return NULL;
            }
            if !matches!(op, T::AndAnd | T::OrOr | T::EqEq | T::EqEqEq | T::ExclEq | T::ExclEqEq | T::Lt | T::LtEq | T::Gt | T::GtEq) {
                return ANY;
            }
            let (l, r) = (outcomes(cx, l, depth + 1), outcomes(cx, r, depth + 1));
            combine(l, r, |l, r| match op {
                T::OrOr => match (l, r) {
                    (TRUE, _) | (_, TRUE) => TRUE,
                    (FALSE, FALSE) => FALSE,
                    _ => NULL,
                },
                T::AndAnd => match (l, r) {
                    (FALSE, _) | (_, FALSE) => FALSE,
                    (TRUE, TRUE) => TRUE,
                    _ => NULL,
                },
                _ if l == NULL || r == NULL => NULL,
                T::EqEq | T::EqEqEq if l != OTHER && r != OTHER => boolean(l == r),
                T::ExclEq | T::ExclEqEq if l != OTHER && r != OTHER => boolean(l != r),
                _ => TRUE | FALSE | NULL,
            })
        }
        K::If => {
            let Some(c) = tree.child(e, K::Condition).and_then(|c| tree.first_child(c)) else { return ANY };
            let c = outcomes(cx, c, depth + 1);
            let mut out = if c & (NULL | OTHER) != 0 { NULL } else { 0 };
            for (when, branch) in [(TRUE, K::Then), (FALSE, K::Else)] {
                if c & when != 0 {
                    out |= tree.child(e, branch).and_then(|b| tree.first_child(b)).map_or(ANY, |b| outcomes(cx, b, depth + 1));
                }
            }
            out
        }
        // A call is nothing to lint, but for the arrays it builds.
        K::Call => NULL | if callee_name(f, e).is_some_and(|n| n.windows(5).any(|w| w.eq_ignore_ascii_case(b"array"))) { OTHER } else { 0 },
        K::NameRef => named(cx, e, depth),
        K::DotQualified | K::SafeQualified => {
            let Some((recv, sel)) = qualified_parts(f, e) else { return ANY };
            match tree.k(sel) {
                // What the compiler evaluates (`true.not()`) and lint does (`"a".trimMargin()`)
                // starts from a constant.
                K::Call if outcomes(cx, recv, depth + 1) == NULL => NULL,
                K::Call => match cx.for_all_callees(sel, |_, c| Some(c.sig.decl.is_some())) {
                    Some(true) => NULL,
                    _ => ANY,
                },
                K::NameRef => selected(cx, recv, sel, depth),
                _ => ANY,
            }
        }
        _ => ANY,
    }
}

/// What the property or getter a qualified name reads can give.
fn selected(cx: &mut Typed, recv: u32, sel: u32, depth: u32) -> u8 {
    // A Java getter lint has only compiled.
    if cx.getter(sel).is_some_and(|c| c.sig.decl.is_none()) {
        return NULL;
    }
    let Ok(props) = cx.sem.selector_props(recv, sel) else { return ANY };
    let Some(read) = props.first() else { return ANY };
    // Of an enum entry, the argument it gives the constructor.
    if read.flags & flag::CTOR_PROP != 0 {
        let of_enum = !matches!(cx.sem.class(&read.owner), Some(Cls::Proj(id)) if cx.sem.w.decl(id).kind != DeclKind::EnumClass);
        let f = cx.f;
        let local = f.tree.k(recv) == K::NameRef && matches!(cx.sem.resolve_value(recv, f.text(recv)), Val::Local(_));
        if of_enum && !local {
            return ANY;
        }
    }
    of_property(cx, read, depth)
}

/// What a simple name's value can be.
fn named(cx: &mut Typed, e: u32, depth: u32) -> u8 {
    let f = cx.f;
    match cx.sem.resolve_value(e, f.text(e)) {
        Val::Local(Local::Var(d) | Local::CtorParam(d)) => of_local(cx, e, d, depth),
        // A lambda's own parameter.
        Val::Local(Local::It(_)) => NULL,
        // A property the constructor declares can be its parameter to lint, default and all.
        Val::NodeMember(d) if f.tree.k(d) == K::ValueParameter => of_local(cx, e, d, depth),
        Val::Member(m) if m.sig.flags & flag::CTOR_PROP != 0 => match m.sig.decl {
            Some(id) if cx.sem.w.files[id.0 as usize].file == cx.sem.fs.file => of_local(cx, e, cx.sem.w.decl(id).node, depth),
            _ => ANY,
        },
        Val::NodeMember(d) if f.tree.k(d) == K::Property => value_of_property(cx, d, depth),
        Val::Member(m) => of_property(cx, &m.sig, depth),
        Val::Top(sigs) => match &sigs[..] {
            [one] => of_property(cx, one, depth),
            _ => ANY,
        },
        _ => ANY,
    }
}

/// What a property of the project can give: nothing where it is not a `val` with an initializer.
fn of_property(cx: &mut Typed, sig: &Sig, depth: u32) -> u8 {
    let Some(id) = sig.decl else { return ANY };
    if sig.flags & flag::CTOR_PROP != 0 {
        return NULL;
    }
    if cx.sem.w.files[id.0 as usize].file == cx.sem.fs.file {
        return value_of_property(cx, cx.sem.w.decl(id).node, depth);
    }
    let in_interface = matches!(cx.sem.class(&sig.owner), Some(Cls::Proj(id)) if cx.sem.w.decl(id).kind == DeclKind::Interface);
    if sig.flags & (flag::VAR | flag::ABSTRACT) != 0 || in_interface {
        NULL
    } else {
        ANY
    }
}

/// What the variable or parameter `d` of this file can hold where `e` names it.
fn of_local(cx: &mut Typed, e: u32, d: u32, depth: u32) -> u8 {
    let f = cx.f;
    let tree = f.tree;
    let name = f.text(e);
    match tree.k(d) {
        K::Property => {
            if checked_around(f, e, d) {
                return NULL;
            }
            if tree.child(d, K::PropertyDelegate).is_some() {
                return NULL;
            }
            let mut out = match initializer(f, d) {
                Some(i) => outcomes(cx, i, depth + 1),
                None => NULL,
            };
            if f.own_token(d, T::Var).is_some() || initializer(f, d).is_none() {
                // `findLastValue` gives one of the values assigned, or none (it loses track in
                // branches and after other assignments).
                let Some(top) = enclosing_body(f, d) else { return ANY };
                for b in tree.descendants(top).filter(|&b| tree.k(b) == K::Binary) {
                    let to = tree.first_child(b).filter(|&l| tree.k(l) == K::NameRef && f.text(l) == name);
                    if let (T::Eq, Some(l), Some(r)) = (f.op_kind(b), to, tree.last_child(b)) {
                        if resolve_name(f, l, name) == Some(d) {
                            out |= NULL | outcomes(cx, r, depth + 1);
                        }
                    }
                }
            }
            out
        }
        K::ValueParameter => {
            let owner = tree.parent_of(d).and_then(|l| tree.parent_of(l));
            let default = f.own_token(d, T::Eq).and_then(|_| tree.children(d).filter(|&c| is_expression(tree.k(c))).last());
            match (default, owner.map(|o| tree.k(o))) {
                (None, _) => NULL,
                _ if checked_around(f, e, d) => NULL,
                (Some(x), Some(K::Fun | K::SecondaryConstructor)) => outcomes(cx, x, depth + 1),
                // A constructor's parameter, or the property it declares: which one decides.
                (Some(x), _) => NULL | outcomes(cx, x, depth + 1),
            }
        }
        K::DestructuringEntry => NULL,
        _ => ANY,
    }
}

/// `valueFromProperty`: a `val` has its initializer's value. With a getter of its own, that of
/// the field it can be to lint, or none.
fn value_of_property(cx: &mut Typed, d: u32, depth: u32) -> u8 {
    let f = cx.f;
    if f.own_token(d, T::Val).is_none() {
        return NULL;
    }
    let value = initializer(f, d).map_or(NULL, |i| outcomes(cx, i, depth + 1));
    value | if f.tree.child(d, K::PropertyAccessor).is_some() { NULL } else { 0 }
}

/// `surroundedByVariableCheck`: an `if` around the use has the variable in its condition.
fn checked_around(f: &KtFile, use_: u32, d: u32) -> bool {
    let tree = f.tree;
    let name = f.text(use_);
    let mut child = use_;
    while let Some(p) = tree.parent_of(child) {
        if tree.k(p) == K::If && tree.k(child) != K::Condition {
            if let Some(c) = tree.child(p, K::Condition) {
                if tree.descendants(c).any(|x| tree.k(x) == K::NameRef && f.text(x) == name && resolve_name(f, x, name) == Some(d)) {
                    return true;
                }
            }
        }
        child = p;
    }
    false
}

/// The outermost function, accessor, initializer or property around a local declaration.
fn enclosing_body(f: &KtFile, d: u32) -> Option<u32> {
    let mut top = None;
    let mut at = f.tree.parent_of(d);
    while let Some(p) = at {
        if matches!(f.tree.k(p), K::Fun | K::PropertyAccessor | K::SecondaryConstructor | K::ClassInitializer | K::Property) {
            top = Some(p);
        }
        at = f.tree.parent_of(p);
    }
    top
}

#[cfg(test)]
mod tests {
    use super::Schema;

    /// The levels each release's detector knows (`toMinSdk` of the lint.jars of protolayout-expression
    /// 1.1, 1.3 and 1.4; measured with lint on 1.1.0, 1.2.0 and 1.3.0).
    #[test]
    fn levels_by_release() {
        let level = |minor, newest| Schema { major: 1, minor }.min_sdk(newest);
        for newest in [300, 500, 600] {
            assert_eq!((level(100, newest), level(200, newest), level(300, newest)), (None, Some(33), Some(34)));
        }
        assert_eq!((level(400, 300), level(500, 300)), (Some(0), Some(0)));
        assert_eq!((level(400, 500), level(500, 500), level(600, 500)), (Some(35), Some(36), Some(0)));
        assert_eq!((level(600, 600), level(700, 600)), (Some(37), Some(0)));
    }
}
