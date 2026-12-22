//! androidx Glance Wear lint (WearWidgetIssueRegistry), the detectors that read Kotlin: the checks
//! that ship inside `androidx.glance.wear:wear-core`'s AAR (its `lint.jar`).
//!
//! Source: androidx `glance/wear/wear-lint` (`WearWidgetServiceAssociationDetector`,
//! `WearWidgetFontFamilyDetector`, `WearWidgetBackgroundDetector`), checked against wear-core
//! 1.0.0-alpha25's `lint.jar`.
//! Issues:
//! - GlanceWearWidgetAnnotationMissing: a subclass of `GlanceWearWidgetService` without
//!   `@AssociateWithGlanceWearWidget` on itself (kotlin-semantic)
//! - WearWidgetCustomFontFamily: a `fontFamily` argument of `RemoteText`, or of `RemoteTextStyle`'s
//!   constructor, `copy` or `merge` (kotlin-semantic)
//!
//! A service is any class or object that is not abstract or sealed and has the library's class among
//! its supertypes; an anonymous one is left out, and so is one where UAST does not go, such as a member
//! class of an enum entry's body ([`visits`]). The annotation counts under an import's alias or a
//! typealias too, so a class with an annotation greenlight cannot resolve is left to lint. One on a
//! superclass does not count.
//!
//! `RemoteText` is any function of that name in the packages of Remote Compose's layouts and of
//! Wear's Remote Material 3, or below them. The argument is reported where it starts, its name
//! included, whatever its value, with two quirks of lint's kept: an annotated value is reported at
//! the expression after the annotation, and an elvis, which has no source element in UAST, not at
//! all. Every finding is made as many times as UAST meets the call ([`visits`]). `RemoteTextStyle` is
//! final, so its constructor is looked for in calls only, not in superclass lists.

use super::bidirectional_text::{ends_when_branch, has_no_arg_twin, uast_times};
use super::compose_retain::known_class;
use super::compose_stability::{accessor_is, jvm_static_in_companion, names, own_entries, target};
use super::types::{Callee, Typed};
use crate::rules::prelude::*;
use crate::sem::infer::Cand;
use crate::sem::ty::{self, Null, Ty};
use crate::sem::{name_str, Level, Sig, SigKind};

pub const IMPLEMENTED: bool = true;

pub static SERVICE_ASSOCIATION_ANNOTATION: RuleMeta = RuleMeta {
    id: "GlanceWearWidgetAnnotationMissing",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static CUSTOM_FONT_FAMILY: RuleMeta = RuleMeta {
    id: "WearWidgetCustomFontFamily",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&SERVICE_ASSOCIATION_ANNOTATION, &CUSTOM_FONT_FAMILY];

/// Issues of this lint.jar that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[(
    "WearWidgetEmptyBackground",
    "lint never reports it: in wear-core 1.0.0-alpha24's and alpha25's lint.jar the detector holds the issue and overrides no scanner method (alpha15 to alpha23 had another check of this id, for the WearWidgetBrush the constructor took then)",
)];

const SERVICE: &str = "androidx.glance.wear.GlanceWearWidgetService";
const ASSOCIATE: &str = "androidx.glance.wear.AssociateWithGlanceWearWidget";

const REMOTE_TEXT_STYLE: &str = "androidx.compose.remote.creation.compose.text.RemoteTextStyle";
/// The packages whose `RemoteText` counts, those below them included.
const REMOTE_TEXT_PACKAGES: &[&str] = &["androidx.wear.compose.remote.material3", "androidx.compose.remote.creation.compose.layout"];
const FONT_FAMILY: &str = "fontFamily";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Class, K::ObjectDeclaration, K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        match cx.f.tree.k(n) {
            K::Call => {
                if out.is_enabled(&CUSTOM_FONT_FAMILY) {
                    font_family(cx, n, out);
                }
            }
            _ => {
                if out.is_enabled(&SERVICE_ASSOCIATION_ANNOTATION) {
                    service(cx, n, out);
                }
            }
        }
    }
}

fn service(cx: &mut Typed, class: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    if tree.child(class, K::SuperTypeList).is_none()
        || tree.parent_of(class).is_some_and(|p| tree.k(p) == K::ObjectLiteral)
        || [Soft::Abstract, Soft::Sealed, Soft::Expect].iter().any(|&m| f.has_modifier(class, m))
        || !cx.class_node_is_subclass_of(class, SERVICE)
        || in_enum_entry_body(f, class)
        || ends_when_branch(f, class)
        || visits(cx, class) == 0
        || may_be_associated(cx, class)
    {
        return;
    }
    // A companion object without a name is reported at `object`.
    let at = match f.name_node(class) {
        Some(name) => f.span(name).0,
        None => match f.own_token(class, T::Object) {
            Some(t) => f.tok(t).start,
            None => return,
        },
    };
    out.report(&SERVICE_ASSOCIATION_ANNOTATION, class, at, "GlanceWearWidgetService subclasses must declare their associated widget using @AssociateWithGlanceWearWidget");
}

/// Whether one of the class's own annotations is the association, or is not known.
fn may_be_associated(cx: &mut Typed, class: u32) -> bool {
    let entries: Vec<u32> = cx.f.annotations(class).collect();
    entries.into_iter().any(|e| cx.annotation_fq(e).is_none_or(|fq| fq == ASSOCIATE))
}

fn font_family(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return };
    // What the arguments and the name say, before the call is resolved: `fontFamily = …` under any
    // name (a typealias of the class), else an argument by position of a function called as wanted.
    let name_of = |a: u32| f.tree.child(a, K::ValueArgumentName).map(|n| f.text_str(n).trim_matches('`'));
    let named = value_args(f, call).any(|a| name_of(a) == Some(FONT_FAMILY));
    if !named {
        if f.tree.child(call, K::LambdaArgument).is_none() && value_args(f, call).all(|a| name_of(a).is_some()) {
            return;
        }
        let written = f.text_str(callee).trim_matches('`').as_bytes();
        let name = match cx.imported(written) {
            Some(path) => path.rsplit(|&b| b == b'.').next().unwrap_or(path),
            None => written,
        };
        if !matches!(name, b"RemoteText" | b"RemoteTextStyle" | b"copy" | b"merge") {
            return;
        }
    }
    let Ok(callees) = cx.callees_rc(call) else { return };
    let named_callee = |c: &Callee| !named || c.sig.params.iter().any(|p| &*p.name == FONT_FAMILY);
    // An overload without a parameter of a name the call uses is not the one called.
    let mut values = callees.iter().filter(|c| named_callee(c)).map(|c| font_family_argument(cx, call, c));
    let Some(Some(value)) = values.next() else { return };
    if !values.all(|v| v == Some(value)) {
        return;
    }
    let Some(node) = reported_node(f, value) else { return };
    if !callees.iter().filter(|c| named_callee(c)).all(|c| surely_called(cx, call, callee, c)) || property_hidden(cx, call) {
        return;
    }
    // lint looks for a suppression from the element it reports, not from the call.
    for _ in 0..visits(cx, call) {
        out.report(&CUSTOM_FONT_FAMILY, node, f.span(node).0, "The fontFamily parameter is a no-op in Wear widgets and should be removed.");
    }
}

/// The value a call passes for the parameter `fontFamily` of `callee`, if that is one of the
/// functions the check is about.
fn font_family_argument(cx: &Typed, call: u32, callee: &Callee) -> Option<u32> {
    let sig = &callee.sig;
    let owner = &*sig.owner;
    let applies = match (sig.kind, &*sig.name) {
        (SigKind::Ctor, _) => owner == REMOTE_TEXT_STYLE,
        (SigKind::Fun, "copy" | "merge") => sig.member && owner == REMOTE_TEXT_STYLE,
        (SigKind::Fun, "RemoteText") => REMOTE_TEXT_PACKAGES.iter().any(|p| owner.strip_prefix(p).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))),
        _ => false,
    };
    if !applies {
        return None;
    }
    cx.arguments(call, callee)?.into_iter().find(|&(_, i)| &*sig.params[i].name == FONT_FAMILY && !sig.params[i].vararg).map(|(value, _)| value)
}

/// Whether the call written `name` certainly means `callee`. The resolver takes the nearest
/// declaration that has the arguments' number and names. The compiler goes on to one further out
/// where the arguments have other types: to an app's own `RemoteText(String, …)`, beside the
/// library's, which its file imports. It also calls the `invoke` of an extension property's value,
/// and an extension `invoke` of the class's companion.
fn surely_called(cx: &mut Typed, call: u32, name: u32, callee: &Callee) -> bool {
    let name = cx.f.text(name);
    let n = name_str(name);
    let property = |s: &Sig| s.kind == SigKind::Prop;
    let properties = cx.sem.scan_scopes(cx.sem.fs, n).exts.iter().any(|s| property(s)) || cx.sem.member_exts(call, name).map_or(true, |m| m.iter().any(|m| property(&m.sig)));
    let companion = ty::cls(&format!("{REMOTE_TEXT_STYLE}.Companion"));
    let mut others = properties || callee.sig.kind == SigKind::Ctor && cx.sem.receiver_exts(call, b"invoke", &companion).map_or(true, |exts| !exts.is_empty());
    if cx.sem.call_receiver(call).is_none() {
        // One on a nearer receiver is called whatever the arguments are.
        if properties || !nearest(cx, call, name, callee, &mut others) {
            return false;
        }
    }
    if !others {
        return true;
    }
    let shape = cx.sem.arg_shape(call);
    cx.sem.args_surely_pass(call, &Cand { sig: callee.sig.clone(), env: callee.env.clone(), recv: None }, &shape)
}

/// Whether nothing nearer than `callee` can be what an unqualified call names; `others` is set
/// where something of the name is around besides it.
fn nearest(cx: &mut Typed, call: u32, name: &[u8], callee: &Callee, others: &mut bool) -> bool {
    let n = name_str(name);
    if cx.sem.classifier_around(call, n) != Some(false) {
        return false;
    }
    let is_callee = |s: &Sig| s.kind == callee.sig.kind && s.owner == callee.sig.owner && s.name == callee.sig.name;
    let mut cur = cx.sem.cursor(call);
    // A member of a nullable receiver is called where it is smart cast, else one further out is.
    let mut nullable = false;
    while let Some(level) = cx.sem.next_level(&mut cur, name) {
        *others |= match level {
            Level::Locals(_) | Level::Unknown(_) => return false,
            Level::Recv(r) => {
                nullable |= matches!(r.ty, Ty::Class { null: Null::Nullable, .. });
                let (members, nodes, complete) = cx.sem.recv_members(&r, name);
                !complete || !nodes.is_empty() || members.iter().any(|m| !is_callee(&m.sig)) || n == "copy" && cx.sem.is_data(&r)
            }
            Level::File => {
                let sc = cx.sem.scan_scopes(cx.sem.fs, n);
                let classes = sc.classes.iter().flatten().count();
                sc.unknown_star || sc.levels.iter().any(|l| l.iter().any(|s| !is_callee(s))) || classes > usize::from(callee.sig.kind == SigKind::Ctor)
            }
        };
    }
    !(nullable && *others)
}

/// Whether, in the initializer of a class with a primary constructor `(val style: …)`, another
/// `style` comes before the class's, or may: the call may be on that one. The resolver takes the
/// constructor's parameter, as the compiler did before Kotlin 2.
fn property_hidden(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut member = call;
    while let Some(p) = tree.parent_of(member) {
        let class = tree.parent_of(p).filter(|&c| tree.k(p) == K::ClassBody && tree.k(c) == K::Class);
        let initializer = tree.k(member) == K::ClassInitializer || tree.k(member) == K::Property && cx.sem.in_initializer_of(call, member);
        if let Some(ctor) = class.filter(|_| initializer).and_then(|c| tree.child(c, K::PrimaryConstructor)) {
            let used = |name: &[u8]| tree.descendants(member).any(|r| tree.k(r) == K::NameRef && f.text(r) == name);
            let properties: Vec<u32> = value_params(f, ctor).filter(|&p| (f.own_token(p, T::Val).is_some() || f.own_token(p, T::Var).is_some()) && f.name(p).is_some_and(used)).collect();
            if properties.into_iter().any(|p| nearer_property(cx, call, class.unwrap_or(0), f.name(p).unwrap_or_default())) {
                return true;
            }
        }
        member = p;
    }
    false
}

/// Whether an implicit receiver between `at` and the class around it has a property `name`, or may,
/// or there is a local variable of the name around the class: any of them wins over the class's.
fn nearer_property(cx: &mut Typed, at: u32, class: u32, name: &[u8]) -> bool {
    let mut outer = cx.sem.cursor(class);
    if matches!(cx.sem.next_level(&mut outer, name), Some(Level::Locals(_))) {
        return true;
    }
    let own = cx.sem.class_recv(class).ty;
    let mut cur = cx.sem.recv_cursor(at);
    while let Some(level) = cx.sem.next_level(&mut cur, name) {
        let Level::Recv(r) = level else { return matches!(level, Level::Unknown(_)) };
        if r.node == Some(class) {
            return false;
        }
        if ty::fq_of(&r.ty).is_some_and(|fq| ty::fq_of(&own) == Some(fq)) {
            continue;
        }
        let (members, nodes, complete) = cx.sem.recv_members(&r, name);
        if !complete || !nodes.is_empty() || members.iter().any(|m| m.sig.kind == SigKind::Prop) || cx.sem.scan_scopes(cx.sem.fs, name_str(name)).exts.iter().any(|s| s.kind == SigKind::Prop) {
            return true;
        }
    }
    false
}

/// What lint reports a value at: its argument, except that an annotated expression is to UAST the
/// expression without its annotations, whose parent is no argument. `None` for an elvis.
fn reported_node(f: &KtFile, value: u32) -> Option<u32> {
    let tree = f.tree;
    // `fontFamily = ` with nothing after it.
    if tree.k(value) == K::Error {
        return None;
    }
    let mut e = value;
    while tree.k(e) == K::Annotated {
        e = tree.last_child(e)?;
    }
    if tree.k(e) == K::Binary && f.op_kind(e) == T::Elvis {
        return None;
    }
    if e != value {
        return Some(e);
    }
    tree.parent_of(value).filter(|&p| matches!(tree.k(p), K::ValueArgument | K::LambdaArgument))
}

/// How many times lint meets the code at `n`, or fewer where greenlight cannot tell: [`uast_times`],
/// with
/// - twice the value assigned to a Java property, and what is in a `@JvmStatic` function or accessor
///   of a companion that Java can call ([`java_calls`]);
/// - never the initializer of a property whose field is synthetic, or that is at the top of a
///   `@JvmMultifileClass` file; a synthetic accessor, or one of a value class's property that overrides
///   none; the call of another constructor in one hidden from Java or of a value class; an `init`
///   block and a member class of an enum entry's body;
/// - the superclass call and the `init` blocks of a class once for each of its primary constructor
///   and the parameterless one beside it that Java can call.
fn visits(cx: &mut Typed, n: u32) -> u32 {
    let f = cx.f;
    let tree = f.tree;
    let mut times = uast_times(f, n);
    let mut child = n;
    while let Some(p) = tree.parent_of(child).filter(|_| times != 0) {
        match tree.k(p) {
            K::Binary if f.op_kind(p) == T::Eq && tree.last_child(p) == Some(child) && sets_java_property(cx, p) => times *= 2,
            // A block outside a class (`init { … }`): the parser's function without a `fun`.
            K::Fun if tree.first_child(p).is_some_and(|c| tree.k(c) == K::Error) => return 0,
            K::Fun if in_enum_entry_body(f, p) && !java_calls(cx, p, p) => return 0,
            K::Fun if jvm_static_in_companion(f, p) && java_calls(cx, p, p) => times *= 2,
            K::PropertyAccessor => {
                let Some(property) = tree.parent_of(p) else { return 0 };
                if in_value_class(f, property) && !f.has_modifier(property, Soft::Override) || accessor_hidden(cx, property, p) || in_enum_entry_body(f, property) && !java_calls(cx, property, p) {
                    return 0;
                }
                if jvm_static_in_companion(f, property) && java_calls(cx, property, p) {
                    times *= 2;
                }
            }
            K::Property if matches!(tree.k(child), K::ModifierList | K::TypeReference | K::PropertyAccessor) => {}
            K::Property => {
                let multifile = tree.parent_of(p) == Some(0) && tree.child(0, K::FileAnnotationList).is_some_and(|l| tree.descendants(l).any(|e| tree.k(e) == K::AnnotationEntry && names(f, e, "kotlin.jvm.JvmMultifileClass")));
                let field = |t: Option<Soft>| !matches!(t, Some(Soft::Get | Soft::Set | Soft::Setparam | Soft::Property));
                if multifile || hidden_by(cx, p, field) == Some(JVM_SYNTHETIC) {
                    return 0;
                }
            }
            K::SecondaryConstructor if tree.k(child) == K::ConstructorDelegationCall && (in_value_class(f, p) || hidden(cx, p)) => return 0,
            K::ValueParameter => {
                if let Some(ctor) = tree.parent_of(p).and_then(|l| tree.parent_of(l)).filter(|&c| tree.k(c) == K::PrimaryConstructor && hidden(cx, c)) {
                    // Only as the initializer of the property, if there is one.
                    let class = tree.parent_of(ctor).unwrap_or(0);
                    let property = f.own_token(p, T::Val).is_some() || f.own_token(p, T::Var).is_some();
                    if !property || f.has_modifier(class, Soft::Value) || f.has_modifier(class, Soft::Annotation) {
                        return 0;
                    }
                    times /= 2;
                }
            }
            K::ClassInitializer | K::SuperTypeCallEntry => {
                let Some(class) = tree.parent_of(p).and_then(|b| tree.parent_of(b)) else { return 0 };
                if tree.k(class) == K::EnumEntry {
                    // The entry's own arguments are visited, the `init` blocks of its body are not.
                    if tree.k(p) == K::ClassInitializer {
                        return 0;
                    }
                } else if tree.k(class) == K::Class {
                    let twin = has_no_arg_twin(f, class);
                    times = times / (1 + u32::from(twin)) * (u32::from(!constructors_hidden(cx, class)) + u32::from(twin && twin_is_java(cx, class)));
                }
            }
            // The members of an enum entry's body are visited, but not the classes among them.
            K::Class | K::ObjectDeclaration if in_enum_entry_body(f, p) => return 0,
            _ => {}
        }
        child = p;
    }
    times
}

fn in_enum_entry_body(f: &KtFile, decl: u32) -> bool {
    f.tree.parent_of(decl).filter(|&b| f.tree.k(b) == K::ClassBody).and_then(|b| f.tree.parent_of(b)).is_some_and(|e| f.tree.k(e) == K::EnumEntry)
}

/// Whether a member is declared in a value class itself, not in its companion object.
fn in_value_class(f: &KtFile, member: u32) -> bool {
    f.tree.parent_of(member).and_then(|b| f.tree.parent_of(b)).is_some_and(|c| f.tree.k(c) == K::Class && f.has_modifier(c, Soft::Value))
}

const JVM_SYNTHETIC: &str = "kotlin.jvm.JvmSynthetic";

/// The annotation with a use-site target `at` accepts that hides a declaration from Java, or may:
/// `@JvmSynthetic`, which an annotation greenlight does not know counts as, or else
/// `@Deprecated(…, HIDDEN)`.
fn hidden_by(cx: &mut Typed, decl: u32, at: impl Fn(Option<Soft>) -> bool) -> Option<&'static str> {
    let f = cx.f;
    let entries: Vec<u32> = own_entries(f, decl).filter(|&e| at(target(f, e))).collect();
    let mut deprecated = None;
    for e in entries {
        match cx.annotation_fq(e).as_deref() {
            None | Some(JVM_SYNTHETIC) => return Some(JVM_SYNTHETIC),
            // Another level than the default one may be `HIDDEN` under any name.
            Some("kotlin.Deprecated") if f.tree.child(e, K::ValueArgumentList).is_some_and(|l| value_arguments(f, l) > 1) => deprecated = Some("kotlin.Deprecated"),
            _ => {}
        }
    }
    deprecated
}

fn value_arguments(f: &KtFile, list: u32) -> usize {
    f.tree.children(list).filter(|&a| f.tree.k(a) == K::ValueArgument).count()
}

fn hidden(cx: &mut Typed, decl: u32) -> bool {
    hidden_by(cx, decl, |_| true).is_some()
}

fn accessor_hidden(cx: &mut Typed, property: u32, accessor: u32) -> bool {
    let site = if accessor_is(cx.f, accessor, Soft::Set) { Soft::Set } else { Soft::Get };
    hidden(cx, accessor) || hidden_by(cx, property, |t| t == Some(site)).is_some()
}

/// Whether Java can call `callable` (a function, or a property's accessor) of a companion, as far as
/// greenlight can tell: only then does a `@JvmStatic` one have a method in the class around it (an
/// annotation class gets none). It is not hidden or `reified`, and no value class in its signature gives it another name, unless
/// `@JvmName` does. The type of a value class counts where it is written, not where it is inferred.
fn java_calls(cx: &mut Typed, decl: u32, callable: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let reified = tree.child(decl, K::TypeParameterList).is_some_and(|l| tree.children(l).any(|p| f.has_modifier(p, Soft::Reified)));
    let in_annotation = tree.ancestor(decl, &[K::Class]).is_some_and(|c| f.has_modifier(c, Soft::Annotation));
    if reified || in_annotation || tree.child(decl, K::ContextReceiverList).is_some() || hidden_by(cx, decl, |t| t.is_none()).is_some() {
        return false;
    }
    let setter = decl != callable && accessor_is(f, callable, Soft::Set);
    let site = if setter { Soft::Set } else { Soft::Get };
    if own_entries(f, callable).any(|e| names(f, e, "kotlin.jvm.JvmName")) || decl != callable && own_entries(f, decl).any(|e| target(f, e) == Some(site) && names(f, e, "kotlin.jvm.JvmName")) {
        return true;
    }
    // A setter's parameter has the property's type, which is then inferred.
    if setter && !tree.children(decl).skip_while(|&c| tree.k(c) != K::Name).any(|c| tree.k(c) == K::TypeReference) {
        return false;
    }
    let mut types: Vec<u32> = tree.children(decl).filter(|&t| tree.k(t) == K::TypeReference).collect();
    types.extend(tree.child(decl, K::ValueParameterList).into_iter().flat_map(|l| tree.children(l)).filter_map(|p| tree.child(p, K::TypeReference)));
    types.into_iter().all(|t| no_value_class(cx, t))
}

/// Whether the primary constructor of a class, or any of its secondary ones where it has none, is
/// hidden from Java: UAST has the superclass call and the `init` blocks in those it sees.
fn constructors_hidden(cx: &mut Typed, class: u32) -> bool {
    let tree = cx.f.tree;
    if let Some(primary) = tree.child(class, K::PrimaryConstructor) {
        return hidden(cx, primary);
    }
    let secondary: Vec<u32> = tree.child(class, K::ClassBody).into_iter().flat_map(|b| tree.children(b)).filter(|&c| tree.k(c) == K::SecondaryConstructor).collect();
    secondary.into_iter().any(|c| hidden(cx, c))
}

/// Whether the parameterless constructor a class has beside its primary one, whose parameters all
/// have defaults, is one Java can call, and neither one the class declares nor an overload
/// `@JvmOverloads` makes under another name.
fn twin_is_java(cx: &mut Typed, class: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(ctor) = tree.child(class, K::PrimaryConstructor) else { return false };
    let declared = tree.child(class, K::ClassBody).is_some_and(|b| {
        tree.children(b).any(|c| tree.k(c) == K::SecondaryConstructor && tree.child(c, K::ValueParameterList).is_none_or(|l| tree.child(l, K::ValueParameter).is_none()))
    });
    let annotations: Vec<u32> = own_entries(f, ctor).collect();
    if declared || annotations.into_iter().any(|e| cx.annotation_fq(e).is_none_or(|fq| fq == "kotlin.jvm.JvmOverloads")) {
        return false;
    }
    let types: Vec<u32> = tree.child(ctor, K::ValueParameterList).into_iter().flat_map(|l| tree.children(l)).filter_map(|p| tree.child(p, K::TypeReference)).collect();
    types.into_iter().all(|t| no_value_class(cx, t))
}

/// Whether a written type is certainly not a value class.
fn no_value_class(cx: &mut Typed, type_ref: u32) -> bool {
    let ty = cx.sem.type_of_ref(type_ref);
    match &ty {
        Ty::Param { .. } => true,
        Ty::Class { fq, .. } => ty::fn_parts(&ty).is_some() || known_class(cx, fq),
        Ty::Unknown => false,
    }
}

/// Whether an assignment calls a Java setter: UAST has the call beside the assignment, each with
/// the value.
fn sets_java_property(cx: &mut Typed, assignment: u32) -> bool {
    let f = cx.f;
    let Some(left) = f.tree.first_child(assignment) else { return false };
    match f.tree.k(left) {
        K::NameRef => cx.sem.implicit_java_accessor(left, true).is_some(),
        K::DotQualified | K::SafeQualified => match qualified_parts(f, left) {
            Some((recv, sel)) if f.tree.k(sel) == K::NameRef => matches!(cx.sem.java_setter(recv, sel), Ok(Some(_))),
            _ => false,
        },
        _ => false,
    }
}
