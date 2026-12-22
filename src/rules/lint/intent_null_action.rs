//! lint's `IntentWillNullActionDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/IntentWillNullActionDetector.kt`.
//! Issues:
//! - IntentWithNullActionLaunch: Unsafe intent launched with no action set (kotlin-semantic)
//!
//! Reports 0-arg `android.content.Intent()` constructor calls in a method when the created
//! `Intent` is passed to `startActivity`, `sendBroadcast`, or `sendBroadcastAsUser` without
//! having its action or explicit component set (`setAction`/`action =`, `setClass`,
//! `setClassName`, `setComponent`/`component =`) and without escaping to another call.

use super::types::Typed;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::SigKind;

pub const IMPLEMENTED: bool = true;

pub static INTENT_WITH_NULL_ACTION_LAUNCH: RuleMeta = RuleMeta {
    id: "IntentWithNullActionLaunch",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&INTENT_WITH_NULL_ACTION_LAUNCH];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const INTENT: &str = "android.content.Intent";

const MSG: &str = "This intent has no action set and is not explicit by component. You should either make this intent explicit by component or set an action matching the targeted intent filter.";

/// Methods of `android.content.Intent` that return `this` (`Intent`), so lint's
/// `DataFlowAnalyzer` continues tracking the call result.
pub(super) const RETURNS_INTENT: &[&[u8]] = &[
    b"addCategory",
    b"addFlags",
    b"cloneFilter",
    b"putCharSequenceArrayListExtra",
    b"putExtra",
    b"putExtras",
    b"putIntegerArrayListExtra",
    b"putParcelableArrayListExtra",
    b"putStringArrayListExtra",
    b"replaceExtras",
    b"setAction",
    b"setClass",
    b"setClassName",
    b"setComponent",
    b"setData",
    b"setDataAndNormalize",
    b"setDataAndType",
    b"setDataAndTypeAndNormalize",
    b"setFlags",
    b"setIdentifier",
    b"setPackage",
    b"setType",
    b"setTypeAndNormalize",
];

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
        let tree = f.tree;
        if callee_name(f, call) != Some(b"Intent") {
            return;
        }
        // Only the 0-arg `Intent()` constructor has neither action (String) nor Class<?> nor copy Intent.
        if psi::value_args(f, call).next().is_some()
            || tree.children(call).any(|c| tree.k(c) == K::LambdaArgument)
        {
            return;
        }
        if method_of(f, call).is_none() {
            return;
        }
        let is_zero_arg_intent_ctor = cx.for_all_callees(call, |_, callee| {
            Some(
                callee.sig.kind == SigKind::Ctor
                    && &*callee.sig.owner == INTENT
                    && callee.sig.params.is_empty(),
            )
        });
        if is_zero_arg_intent_ctor != Some(true) {
            return;
        }
        let root_expr = qualified_ctor_root(f, call);
        let mut state = FlowState::default();
        if follow(f, root_expr, &mut state, 0).is_err() {
            return;
        }
        if state.launched && !state.explicit_or_action && !state.escaped {
            out.report(&INTENT_WITH_NULL_ACTION_LAUNCH, call, f.span(root_expr).0, MSG);
        }
    }
}

#[derive(Default)]
struct FlowState {
    explicit_or_action: bool,
    launched: bool,
    escaped: bool,
}

struct Bail;

/// If `call` is `android.content.Intent()`, return the enclosing `DotQualified` expression;
/// otherwise return `call`.
pub(super) fn qualified_ctor_root(f: &KtFile, call: u32) -> u32 {
    let tree = f.tree;
    if let Some(p) = tree.parent_of(call) {
        if tree.k(p) == K::DotQualified && tree.last_child(p) == Some(call) {
            return p;
        }
    }
    call
}

/// The enclosing method (`UMethod`) lint analyzes: nearest enclosing member/top-level `fun`,
/// property accessor, secondary constructor, or `init` block.
pub(super) fn method_of(f: &KtFile, n: u32) -> Option<u32> {
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Fun => {
                if f.tree
                    .parent_of(a)
                    .is_some_and(|x| matches!(f.tree.k(x), K::ClassBody | K::File))
                {
                    return Some(a);
                }
            }
            K::PropertyAccessor | K::SecondaryConstructor | K::ClassInitializer => return Some(a),
            K::Class | K::ObjectDeclaration | K::File => return None,
            K::Property
                if f.tree
                    .parent_of(a)
                    .is_some_and(|x| matches!(f.tree.k(x), K::ClassBody | K::File)) =>
            {
                return None;
            }
            _ => {}
        }
        p = f.tree.parent_of(a);
    }
    None
}

/// Whether lint visits the code at `n`. Its UAST has nothing for the guard of a `when` branch; for
/// the `init` blocks and the classes in an enum entry's body; for a class or object that is the last
/// statement of a `when` branch (its value); for a value class's `init` blocks,
/// secondary constructors and accessors; for what sets a top-level property of a
/// `@JvmMultifileClass` file; nor for what `@JvmSynthetic` hides (a constructor, an accessor, what
/// sets a property) or a hidden primary constructor does.
pub(super) fn is_visited(f: &KtFile, n: u32) -> bool {
    let mut from = n;
    while let Some(p) = f.tree.parent_of(from) {
        // The class whose body `p` is in.
        let class = f.tree.parent_of(p).filter(|&b| f.tree.k(b) == K::ClassBody).and_then(|b| f.tree.parent_of(b));
        let in_entry = class.is_some_and(|c| f.tree.k(c) == K::EnumEntry);
        let in_value_class = class.is_some_and(|c| is_value_class(f, c));
        let visited = match f.tree.k(p) {
            K::WhenGuard => false,
            K::Class | K::ObjectDeclaration if in_entry => false,
            K::Class | K::ObjectDeclaration if is_value_of_branch(f, p) => false,
            K::ClassInitializer => !in_entry && !in_value_class && !class.is_some_and(|c| has_hidden_constructor(f, c)),
            K::SuperTypeList | K::PrimaryConstructor => !f.tree.parent_of(p).is_some_and(|c| has_hidden_constructor(f, c)),
            K::SecondaryConstructor => !in_value_class && !is_annotated(f, p, b"JvmSynthetic"),
            K::PropertyAccessor => !is_annotated(f, p, b"JvmSynthetic"),
            K::Property if is_annotated(f, p, b"JvmSynthetic") => false,
            K::Property if f.tree.k(from) == K::PropertyAccessor => !in_value_class,
            K::Property => !is_in_multifile_facade(f, p),
            _ => true,
        };
        if !visited {
            return false;
        }
        from = p;
    }
    true
}

/// Whether a declaration is the last statement of a `when` branch.
fn is_value_of_branch(f: &KtFile, decl: u32) -> bool {
    f.tree.parent_of(decl).filter(|&b| f.tree.k(b) == K::Block).is_some_and(|b| f.tree.parent_of(b).is_some_and(|e| f.tree.k(e) == K::WhenEntry) && f.tree.children(b).last() == Some(decl))
}

pub(super) fn is_value_class(f: &KtFile, class: u32) -> bool {
    f.tree.k(class) == K::Class && (f.has_modifier(class, Soft::Value) || f.has_modifier(class, Soft::Inline))
}

/// Whether a class's primary constructor is left out of its light class.
pub(super) fn has_hidden_constructor(f: &KtFile, class: u32) -> bool {
    f.tree.child(class, K::PrimaryConstructor).is_some_and(|c| is_annotated(f, c, b"JvmSynthetic") || is_hidden(f, c))
}

/// `@Deprecated(…, level = DeprecationLevel.HIDDEN)`.
pub(super) fn is_hidden(f: &KtFile, decl: u32) -> bool {
    f.annotations(decl).any(|a| names(f, a, b"Deprecated") && f.text(a).windows(6).any(|w| w == b"HIDDEN"))
}

/// Whether `decl` has the annotation `name`, for any use-site target.
pub(super) fn is_annotated(f: &KtFile, decl: u32, name: &[u8]) -> bool {
    f.annotations(decl).any(|a| names(f, a, name))
}

/// Whether an annotation entry names `name`, or an import's alias of it.
fn names(f: &KtFile, entry: u32, name: &[u8]) -> bool {
    let written = f.annotation_name(entry);
    written == name || imported(f, written).is_some_and(|fq| fq.rsplit(|&b| b == b'.').next() == Some(name))
}

/// Whether a property is a top-level one of a `@file:JvmMultifileClass`, whose field no light
/// class has.
pub(super) fn is_in_multifile_facade(f: &KtFile, prop: u32) -> bool {
    f.tree.parent_of(prop).is_some_and(|p| f.tree.k(p) == K::File)
        && f.tree.child(0, K::FileAnnotationList).is_some_and(|l| f.tree.descendants(l).any(|a| f.tree.k(a) == K::AnnotationEntry && names(f, a, b"JvmMultifileClass")))
}

fn is_assignment(f: &KtFile, b: u32) -> bool {
    matches!(
        f.op_kind(b),
        T::Eq | T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq
    )
}

fn scope_lambda(f: &KtFile, call: u32) -> Option<u32> {
    if value_args(f, call).next().is_some() {
        return None;
    }
    let mut lambdas = f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument);
    let (Some(arg), None) = (lambdas.next(), lambdas.next()) else {
        return None;
    };
    let lambda = f.tree.child(arg, K::Lambda)?;
    f.tree.child(lambda, K::FunctionLiteral)
}

fn lambda_param<'a>(f: &KtFile<'a>, literal: u32) -> Result<&'a [u8], Bail> {
    match f.tree.child(literal, K::ValueParameterList) {
        None => Ok(b"it"),
        Some(l) => {
            let mut ps = f.tree.children(l);
            match (ps.next(), ps.next()) {
                (Some(p), None)
                    if f.tree.k(p) == K::ValueParameter
                        && f.tree.child(p, K::DestructuringDeclaration).is_none() =>
                {
                    f.name(p).ok_or(Bail)
                }
                _ => Err(Bail),
            }
        }
    }
}

fn follow(f: &KtFile, e: u32, st: &mut FlowState, depth: u32) -> Result<(), Bail> {
    if depth > 32 {
        return Err(Bail);
    }
    let tree = f.tree;
    let Some(p) = tree.parent_of(e) else {
        return Err(Bail);
    };
    match tree.k(p) {
        K::Parenthesized => follow(f, p, st, depth + 1),
        K::Postfix if f.op_kind(p) == T::ExclExcl => follow(f, p, st, depth + 1),
        K::DotQualified | K::SafeQualified if tree.first_child(p) == Some(e) => {
            let sel = tree.last_child(p).ok_or(Bail)?;
            match tree.k(sel) {
                K::Call => on_receiver_call(f, sel, p, st, depth),
                K::NameRef => on_property_access(f, sel, p, st),
                _ => Err(Bail),
            }
        }
        K::ValueArgument => {
            let call = tree.parent_of(p).and_then(|l| tree.parent_of(l)).ok_or(Bail)?;
            if tree.k(call) != K::Call {
                return Err(Bail);
            }
            let Some(name) = callee_name(f, call) else {
                st.escaped = true;
                return Ok(());
            };
            if name == b"with" {
                let mut args = value_args(f, call);
                if args.next() == Some(p) && args.next().is_none() && !is_named_arg(f, p) {
                    let mut lambdas = tree.children(call).filter(|&c| tree.k(c) == K::LambdaArgument);
                    if let (Some(arg), None) = (lambdas.next(), lambdas.next()) {
                        if let Some(literal) = tree
                            .child(arg, K::Lambda)
                            .and_then(|l| tree.child(l, K::FunctionLiteral))
                        {
                            scan_this(f, literal, st, depth + 1)?;
                            return Ok(());
                        }
                    }
                }
                return Err(Bail);
            }
            if matches!(name, b"startActivity" | b"sendBroadcast" | b"sendBroadcastAsUser") {
                st.launched = true;
            } else {
                st.escaped = true;
            }
            Ok(())
        }
        K::Property if initializer(f, p) == Some(e) => track_local(f, p, st, depth),
        K::Block => {
            if tree.last_child(p) != Some(e) {
                return Ok(());
            }
            let Some(owner) = tree.parent_of(p) else {
                return Ok(());
            };
            match tree.k(owner) {
                K::Fun | K::PropertyAccessor | K::ClassInitializer | K::SecondaryConstructor | K::Body | K::Finally => Ok(()),
                K::FunctionLiteral => Ok(()),
                _ => Err(Bail),
            }
        }
        K::Return => {
            st.escaped = true;
            Ok(())
        }
        _ => Err(Bail),
    }
}

fn on_receiver_call(f: &KtFile, call: u32, q: u32, st: &mut FlowState, depth: u32) -> Result<(), Bail> {
    let name = callee_name(f, call).ok_or(Bail)?;
    match name {
        b"apply" | b"also" | b"let" | b"run" => {
            let lambda = scope_lambda(f, call).ok_or(Bail)?;
            if name == b"apply" || name == b"run" {
                scan_this(f, lambda, st, depth + 1)?;
            } else {
                let param = lambda_param(f, lambda)?;
                track_name(f, lambda, param, st, depth + 1)?;
            }
            if name == b"apply" || name == b"also" {
                follow(f, q, st, depth + 1)
            } else {
                Ok(())
            }
        }
        b"setAction" | b"setClass" | b"setComponent" | b"setClassName" => {
            st.explicit_or_action = true;
            follow(f, q, st, depth + 1)
        }
        _ if RETURNS_INTENT.contains(&name) => follow(f, q, st, depth + 1),
        _ => Ok(()),
    }
}

fn on_property_access(f: &KtFile, sel: u32, q: u32, st: &mut FlowState) -> Result<(), Bail> {
    let name = f.text(sel);
    if let Some(p) = f.tree.parent_of(q) {
        if f.tree.k(p) == K::Binary && f.tree.first_child(p) == Some(q) && f.op_kind(p) == T::Eq {
            if matches!(name, b"action" | b"component") {
                st.explicit_or_action = true;
            }
        }
    }
    Ok(())
}

fn track_local(f: &KtFile, prop: u32, st: &mut FlowState, depth: u32) -> Result<(), Bail> {
    let block = f.tree.parent_of(prop).ok_or(Bail)?;
    if f.tree.k(block) != K::Block || f.tree.child(prop, K::PropertyDelegate).is_some() {
        return Err(Bail);
    }
    let name = f.name(prop).ok_or(Bail)?;
    let from = f.tree.end[prop as usize];
    let to = f.tree.end[block as usize];
    track_range(f, name, from, to, st, depth)
}

fn track_name(f: &KtFile, lambda: u32, name: &[u8], st: &mut FlowState, depth: u32) -> Result<(), Bail> {
    let body = f.tree.child(lambda, K::Block).ok_or(Bail)?;
    track_range(f, name, body, f.tree.end[body as usize], st, depth)
}

fn track_range(f: &KtFile, name: &[u8], from: u32, to: u32, st: &mut FlowState, depth: u32) -> Result<(), Bail> {
    let mut uses = Vec::new();
    for x in from..to {
        match f.tree.k(x) {
            K::Property | K::ValueParameter | K::DestructuringEntry | K::Fun | K::Class | K::ObjectDeclaration
                if f.name(x) == Some(name) =>
            {
                return Err(Bail);
            }
            K::FunctionLiteral if name == b"it" && f.tree.child(x, K::ValueParameterList).is_none() => {
                return Err(Bail);
            }
            K::NameRef if f.text(x) == name => {
                let p = f.tree.parent_of(x).ok_or(Bail)?;
                match f.tree.k(p) {
                    K::DotQualified | K::SafeQualified if f.tree.first_child(p) != Some(x) => {}
                    K::ValueArgumentName | K::CallableRef | K::TypeReference | K::UserType | K::LabelQualifier => {}
                    K::Call if f.tree.first_child(p) == Some(x) => return Err(Bail),
                    K::Binary if f.tree.first_child(p) == Some(x) && is_assignment(f, p) => return Err(Bail),
                    _ => uses.push(x),
                }
            }
            _ => {}
        }
    }
    for u in uses {
        follow(f, u, st, depth + 1)?;
    }
    Ok(())
}

fn scan_this(f: &KtFile, lambda: u32, st: &mut FlowState, depth: u32) -> Result<(), Bail> {
    if depth > 32 {
        return Err(Bail);
    }
    let body = f.tree.child(lambda, K::Block).ok_or(Bail)?;
    let end = f.tree.end[body as usize];
    for x in body + 1..end {
        match f.tree.k(x) {
            K::Lambda | K::ObjectLiteral | K::Class | K::ObjectDeclaration | K::Fun => return Err(Bail),
            K::This => {
                if f.tree.child(x, K::LabelQualifier).is_some() {
                    return Err(Bail);
                }
                follow(f, x, st, depth + 1)?;
            }
            K::Call => {
                let Some(name) = callee_name(f, x) else { continue };
                let p = f.tree.parent_of(x);
                let qualified = p.is_some_and(|p| {
                    matches!(f.tree.k(p), K::DotQualified | K::SafeQualified)
                        && f.tree.first_child(p) != Some(x)
                });
                if qualified {
                    continue;
                }
                if matches!(name, b"setAction" | b"setClass" | b"setComponent" | b"setClassName") {
                    st.explicit_or_action = true;
                }
            }
            K::NameRef => {
                let name = f.text(x);
                let p = f.tree.parent_of(x);
                let qualified = p.is_some_and(|p| {
                    matches!(f.tree.k(p), K::DotQualified | K::SafeQualified)
                        && f.tree.first_child(p) != Some(x)
                });
                if qualified || p.is_some_and(|p| f.tree.k(p) == K::Call) {
                    continue;
                }
                if matches!(name, b"action" | b"component") {
                    if let Some(p) = p {
                        if f.tree.k(p) == K::Binary
                            && f.tree.first_child(p) == Some(x)
                            && f.op_kind(p) == T::Eq
                        {
                            st.explicit_or_action = true;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}
