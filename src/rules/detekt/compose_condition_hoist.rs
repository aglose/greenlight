//! compose-rules' `ConditionHoist` (io.nlopez.compose.rules 0.6.10, the detekt flavour).
//!
//! Source: https://github.com/mrmans0n/compose-rules/tree/v0.6.10,
//! rules/detekt/src/main/kotlin/io/nlopez/compose/rules/detekt/ConditionHoistCheck.kt and the
//! `*.analysis.kt` helpers beside it. Configured under `Compose:` in a detekt configuration, as
//! the plugin is. Options: `ignoreCallsWithArgumentNames` (default `modifier`,
//! `contentAlignment`, `horizontalArrangement`, `verticalAlignment`) and `contentEmitters`
//! (added to the built-in list of layouts).
//!
//! The rule implements `RequiresAnalysisApi`: detekt runs it only with `--analysis-mode full`,
//! so here it is a rule of the second pass. For every `@Composable` function and getter it looks
//! at the calls of its body that resolve to a `@Composable` function named as a content emitter
//! (`Column`, `Box`, …), whose arguments are all lambdas, one of them `@Composable`, none passed
//! for an ignored parameter. If that lambda takes no parameters and its body is a lone `if`
//! whose `then` emits a composable call and whose `else` does not, the `if` is reported, unless
//! its condition reads a member of (or an extension on) the lambda's receiver class.
//!
//! Every resolution here has three answers and only a certain one reports: a call whose
//! candidates disagree on being `@Composable`, a lambda whose parameter type cannot be read, a
//! condition name the resolver cannot place, all keep the `if` unreported.
//!
//! Quirks reproduced: the `then` and `else` branches are searched for composable calls without
//! entering lambdas (`if (x) { items.forEach { Text(it) } }` emits nothing); a member the
//! condition reads is the receiver's only when it is declared in the receiver class itself, not
//! in one of its supertypes (`ColumnScope : LayoutScope`, `if (isWide)` reports). Where the
//! supertype is generic the compiler may resolve to a substitution override named after the
//! receiver class: such conditions are not reported (a miss at worst).
//!
//! The fixture's allowed misses (`missed.txt`, 3) need what the resolver cannot say: a
//! condition reading a member of a generic supertype of the receiver (above); a content
//! parameter typed with a typealias of `@Composable () -> Unit` (the resolver expands the alias
//! and loses the annotation, so the lambda's composability is unknown); an `else` calling a name
//! nothing declares (detekt takes the unresolved call as not composable; here it is unknown).
//!
//! Measured: compose-rules 0.6.8 reports the same as 0.6.10 on the fixture.

use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::fx::FxMap;
use crate::sem::infer::{ArgPos, Cand, Exp, Val};
use crate::sem::stub::{flag, DeclId};
use crate::sem::ty::{self, Ty};
use crate::sem::{Level, Local, Sem, Sig, SigKind};
use std::rc::Rc;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "ConditionHoist",
    origin: Origin::Detekt,
    set: "Compose",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const MSG: &str = "Conditional expression could be hoisted out of the layout.\n\n\
See https://mrmans0n.github.io/compose-rules/rules/#hoist-single-conditional-layout-content for more information.";

const DEFAULT_IGNORED: &[&str] = &["modifier", "contentAlignment", "horizontalArrangement", "verticalAlignment"];

const DEFAULT_EMITTERS: &[&str] = &[
    "BasicTextField", "Box", "Canvas", "ClickableText", "Column", "Icon", "Image", "Layout", "LazyColumn", "LazyRow",
    "LazyVerticalGrid", "Row", "Spacer", "Text", "BottomDrawer", "Button", "Card", "Checkbox", "CircularProgressIndicator",
    "Divider", "DropdownMenu", "DropdownMenuItem", "ExposedDropdownMenuBox", "ExtendedFloatingActionButton",
    "FloatingActionButton", "IconButton", "IconToggleButton", "LeadingIconTab", "LinearProgressIndicator", "ListItem",
    "ModalBottomSheetLayout", "ModalDrawer", "NavigationRail", "NavigationRailItem", "OutlinedButton", "OutlinedTextField",
    "RadioButton", "Scaffold", "ScrollableTabRow", "Slider", "SnackbarHost", "Surface", "SwipeToDismiss", "Switch", "Tab",
    "TabRow", "TextButton", "TopAppBar", "AssistChip", "DatePickerDialog", "DockedSearchBar", "ElevatedAssistChip",
    "ElevatedFilterChip", "ElevatedSuggestionChip", "FilterChip", "HorizontalDivider", "InputChip", "InputField",
    "ModalBottomSheet", "NavigationBar", "NavigationBarItem", "PlainTooltip", "RichTooltip", "SearchBar", "SuggestionChip",
    "VerticalDivider", "BottomNavigation", "BottomNavigationContent", "BottomNavigationSurface", "FlowColumn", "FlowRow",
    "HorizontalPager", "HorizontalPagerIndicator", "SwipeRefresh", "SwipeRefreshIndicator", "TopAppBarContent",
    "TopAppBarSurface", "VerticalPager", "VerticalPagerIndicator", "WebView",
];

pub struct Rule {
    ignored: Vec<String>,
    emitters: Vec<String>,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { ignored: Vec::new(), emitters: Vec::new() };
        r.configure(&RuleConfig::empty());
        r
    }
}

// ---------------------------------------------------------------------------------------------
// What compose-rules' detekt flavour asks of the Analysis API (`Composables.analysis.kt`,
// `KtCallExpressions.analysis.kt`), answered yes, no or unknown (`None`). Shared with
// `compose_stale_remember_updated_state_in_remember`.

pub(super) const COMPOSABLE: &str = "androidx.compose.runtime.Composable";

/// Which annotations project declarations of other files carry, as written: read once per file
/// asked about, for the file being checked.
#[derive(Default)]
pub(super) struct DeclAnns {
    files: FxMap<u32, Rc<FxMap<u32, Vec<Box<str>>>>>,
}

impl DeclAnns {
    /// The annotations written on a project declaration (their type's text, use-site targets
    /// left out).
    fn of(&mut self, cx: &Sem, id: DeclId) -> Rc<FxMap<u32, Vec<Box<str>>>> {
        if let Some(m) = self.files.get(&id.0) {
            return m.clone();
        }
        let fs = &cx.w.files[id.0 as usize];
        let mut out: FxMap<u32, Vec<Box<str>>> = FxMap::default();
        if fs.src.contains(&b'@') {
            cx.w.with_file(id.0, cx.fs.file, cx.f, |f| {
                for (i, d) in fs.decls.iter().enumerate() {
                    if d.node >= f.tree.len() {
                        continue;
                    }
                    let names: Vec<Box<str>> = f.annotations(d.node).filter_map(|a| f.tree.child(a, K::TypeReference)).map(|t| f.text_str(t).into()).collect();
                    if !names.is_empty() {
                        out.insert(i as u32, names);
                    }
                }
            });
        }
        let rc = Rc::new(out);
        self.files.insert(id.0, rc.clone());
        rc
    }
}

/// `KtAnnotated.isComposable` (the text) or the symbol's `@Composable` (resolved): a function's
/// or an accessor's own annotation entries. An entry written otherwise than `Composable` counts
/// only when it resolves to `androidx.compose.runtime.Composable`.
pub(super) fn decl_is_composable(cx: &mut Sem, n: u32) -> bool {
    let f = cx.f;
    let entries: Vec<u32> = f.annotations(n).collect();
    for a in entries {
        let Some(t) = f.tree.child(a, K::TypeReference) else { continue };
        if f.text(t) == b"Composable" {
            return true;
        }
        if ty::is_class(&cx.type_of_ref(t), COMPOSABLE) {
            return true;
        }
    }
    false
}

/// Whether a type reference of this file is `@Composable` (on itself, or inside `(…)?`): yes if
/// an annotation resolves to it, no for a function type without one, unknown otherwise (a
/// typealias may stand for a composable function type).
fn type_ref_composable(cx: &mut Sem, t: u32) -> Option<bool> {
    let f = cx.f;
    let holder = f.tree.child(t, K::NullableType).unwrap_or(t);
    let mut entries: Vec<u32> = Vec::new();
    for h in [t, holder] {
        if let Some(m) = f.tree.child(h, K::ModifierList) {
            entries.extend(f.tree.children(m).filter(|&a| f.tree.k(a) == K::AnnotationEntry));
        }
    }
    let mut unknown = false;
    for a in entries {
        let Some(r) = f.tree.child(a, K::TypeReference) else { continue };
        match cx.type_of_ref(r) {
            Ty::Class { fq, .. } if &*fq == COMPOSABLE => return Some(true),
            Ty::Class { .. } => {}
            _ => unknown = true,
        }
    }
    if unknown {
        return None;
    }
    if f.tree.child(holder, K::FunctionType).is_some() {
        Some(false)
    } else {
        None
    }
}

/// The same question of a type as written in a project declaration (`ParamStub::ty`), in that
/// declaration's context.
fn type_text_composable(cx: &mut Sem, id: DeclId, text: &str) -> Option<bool> {
    let mut s = text.trim();
    // `(@Composable () -> Unit)?`
    if s.starts_with('(') && s.ends_with(")?") {
        let inner = &s[1..s.len() - 2];
        let mut depth = 0i32;
        let balanced = inner.chars().all(|c| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth >= 0
        }) && depth == 0;
        if balanced {
            s = inner.trim();
        }
    }
    let mut names: Vec<&str> = Vec::new();
    while let Some(rest) = s.strip_prefix('@') {
        let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.' || c == '`' || c == ':')).unwrap_or(rest.len());
        if rest[end..].starts_with('(') {
            return None;
        }
        names.push(&rest[..end]);
        s = rest[end..].trim_start();
    }
    let ctx = cx.decl_ctx(id, false);
    let mut unknown = false;
    for n in names {
        if n.contains(':') {
            unknown = true;
            continue;
        }
        match cx.resolve_text(n, &ctx) {
            Ty::Class { fq, .. } if &*fq == COMPOSABLE => return Some(true),
            Ty::Class { .. } => {}
            _ => unknown = true,
        }
    }
    if unknown {
        return None;
    }
    if s.contains("->") {
        Some(false)
    } else {
        None
    }
}

/// The local declaration an unqualified name means, if the nearest scope that has the name is
/// a local one with exactly that declaration.
fn local_named(cx: &mut Sem, at: u32, name: &[u8]) -> Option<Local> {
    let mut cur = cx.cursor(at);
    match cx.next_level(&mut cur, name)? {
        Level::Locals(ls) if ls.len() == 1 => Some(ls[0]),
        _ => None,
    }
}

/// Whether a value parameter or a local variable of this file is declared with a `@Composable`
/// type.
fn local_value_composable(cx: &mut Sem, l: Local) -> Option<bool> {
    let Local::Var(n) = l else { return None };
    let f = cx.f;
    let t = match f.tree.k(n) {
        K::ValueParameter => f.tree.child(n, K::TypeReference)?,
        K::Property => psi::declared_type(f, n)?,
        _ => return None,
    };
    type_ref_composable(cx, t)
}

/// The library method a signature is, with its annotations (`lint::types`' `lib_member`).
fn lib_anns(cx: &Sem, sig: &Sig) -> Option<Vec<crate::classpath::Ann>> {
    let cp = &cx.w.cp;
    if sig.member {
        if cx.w.classifier(&sig.owner).is_some() || cx.w.is_ambiguous(&sig.owner) {
            return None;
        }
        let class = cp.class(&sig.owner)?;
        let i = lib_index(&class.members, sig)?;
        Some(cp.class_anns(&sig.owner)?.members.get(i)?.clone()?.anns)
    } else {
        if sig.owner.is_empty() {
            return None;
        }
        let i = lib_index(&cp.callables(&sig.owner, &sig.name), sig)?;
        Some(cp.callable_anns(&sig.owner, &sig.name).get(i)?.as_ref()?.member.anns.clone())
    }
}

fn lib_index(members: &[crate::classpath::Callable], sig: &Sig) -> Option<usize> {
    use crate::classpath::CallableKind;
    let mut found = None;
    for (i, m) in members.iter().enumerate() {
        let kind = match m.kind {
            CallableKind::Fun => SigKind::Fun,
            CallableKind::Ctor => SigKind::Ctor,
            CallableKind::Prop | CallableKind::JavaField => SigKind::Prop,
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

/// Whether the function a candidate is carries `@Composable` itself.
fn sig_composable(cx: &mut Sem, anns: &mut DeclAnns, call: u32, sig: &Sig) -> Option<bool> {
    let f = cx.f;
    if sig.flags & flag::FN_INVOKE != 0 {
        // `content()`: the callee's own type (`calleeExpression.expressionType`).
        let callee = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?;
        if cx.call_receiver(call).is_some() {
            return None;
        }
        let l = local_named(cx, callee, f.text(callee))?;
        return local_value_composable(cx, l);
    }
    if sig.kind == SigKind::Ctor {
        return Some(false);
    }
    if sig.kind != SigKind::Fun {
        return None;
    }
    if let Some(id) = sig.decl {
        let written = anns.of(cx, id);
        let ctx = cx.decl_ctx(id, false);
        for a in written.get(&id.1).into_iter().flatten() {
            if &**a == "Composable" {
                return Some(true);
            }
            match cx.resolve_text(a, &ctx) {
                Ty::Class { fq, .. } if &*fq == COMPOSABLE => return Some(true),
                Ty::Class { .. } => {}
                _ => return None,
            }
        }
        return Some(false);
    }
    if sig.owner.is_empty() && !sig.member {
        // A local function: its node.
        let callee = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?;
        if cx.call_receiver(call).is_some() {
            return None;
        }
        let Local::Fun(node) = local_named(cx, callee, f.text(callee))? else { return None };
        return Some(decl_is_composable(cx, node));
    }
    let a = lib_anns(cx, sig)?;
    Some(a.iter().any(|a| &*a.fq == COMPOSABLE))
}

/// `KtCallExpression.isComposableCall()`.
pub(super) fn call_composable(cx: &mut Sem, anns: &mut DeclAnns, call: u32) -> Option<bool> {
    let cands = cx.call_cands(call).ok()?;
    let mut agreed: Option<bool> = None;
    for c in &cands {
        let v = sig_composable(cx, anns, call, &c.sig)?;
        if agreed.is_some_and(|a| a != v) {
            return None;
        }
        agreed = Some(v);
    }
    agreed
}

/// Whether the parameter of `sig` at `pos` has a `@Composable` type.
fn param_composable(cx: &mut Sem, sig: &Sig, pos: &ArgPos) -> Option<bool> {
    if sig.flags & flag::FN_INVOKE != 0 {
        return None;
    }
    let p = Sem::param_at(sig, pos)?;
    let i = sig.params.iter().position(|q| std::ptr::eq(q, p))?;
    match sig.decl {
        Some(id) => {
            let text = cx.w.decl(id).params.get(i)?.ty.clone();
            type_text_composable(cx, id, &text)
        }
        None if sig.owner.is_empty() && !sig.member => None,
        None => Some(p.flags & crate::classpath::param_flags::COMPOSABLE != 0),
    }
}

/// `KtLambdaExpression.isComposable()`: `@Composable` written before it, or its function type
/// (as passed, as declared) annotated so.
pub(super) fn lambda_composable(cx: &mut Sem, lambda: u32) -> Option<bool> {
    let f = cx.f;
    if let Some(p) = f.tree.parent_of(lambda).filter(|&p| f.tree.k(p) == K::Annotated) {
        if f.tree.children(p).filter(|&a| f.tree.k(a) == K::AnnotationEntry).filter_map(|a| f.tree.child(a, K::TypeReference)).any(|t| f.text(t) == b"Composable") {
            return Some(true);
        }
        // Other annotations before it: not read.
        return None;
    }
    match cx.expected(lambda) {
        Exp::Arg(call, pos) => {
            let cands = cx.call_cands(call).ok()?;
            let mut agreed: Option<bool> = None;
            for c in &cands {
                let v = param_composable(cx, &c.sig, &pos)?;
                if agreed.is_some_and(|a| a != v) {
                    return None;
                }
                agreed = Some(v);
            }
            agreed
        }
        Exp::Ty(_) => {
            let p = f.tree.parent_of(lambda)?;
            let t = match f.tree.k(p) {
                K::Property => psi::declared_type(f, p)?,
                K::ValueParameter => f.tree.child(p, K::TypeReference)?,
                K::Fun => psi::return_type(f, p)?,
                _ => return None,
            };
            type_ref_composable(cx, t)
        }
        Exp::None => Some(false),
        Exp::Unknown => None,
    }
}

// ---------------------------------------------------------------------------------------------

/// A call's arguments as PSI's `valueArguments` lists them: those in parentheses, then the
/// trailing lambdas, each with its place for `Sem::param_at` and its expression.
fn arguments(f: &KtFile, call: u32) -> Vec<(Option<ArgPos>, Option<u32>)> {
    let mut out = Vec::new();
    let mut index = 0usize;
    let mut positional = true;
    for a in psi::value_args(f, call) {
        let pos = if let Some(n) = f.tree.child(a, K::ValueArgumentName) {
            positional = false;
            Some(ArgPos::Named(crate::sem::name_str(f.text(n)).into()))
        } else if positional && f.own_token(a, T::Mul).is_none() {
            index += 1;
            Some(ArgPos::Index(index - 1))
        } else {
            positional = false;
            None
        };
        out.push((pos, psi::arg_expression(f, a)));
    }
    for l in f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument) {
        out.push((Some(ArgPos::Trailing), f.tree.first_child(l)));
    }
    out
}

/// Whether a declaration-like node ends the search for calls of the current declaration.
fn is_decl_boundary(k: K) -> bool {
    matches!(k, K::Fun | K::PropertyAccessor | K::Class | K::ObjectDeclaration | K::EnumEntry)
}

/// `hasEmittedComposableCall`: yes, no, or unknown, for the calls of `e` outside lambdas and
/// nested declarations.
fn emits_composable(cx: &mut Sem, anns: &mut DeclAnns, e: u32) -> Option<bool> {
    let f = cx.f;
    let end = f.tree.end[e as usize];
    let mut n = e;
    let mut unknown = false;
    while n < end {
        let k = f.tree.k(n);
        if n != e && (k == K::Lambda || is_decl_boundary(k)) {
            n = f.tree.end[n as usize];
            continue;
        }
        if k == K::Call {
            match call_composable(cx, anns, n) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => unknown = true,
            }
        }
        n += 1;
    }
    if unknown {
        None
    } else {
        Some(false)
    }
}

const PLAIN: &[&str] = &["kotlin.Int", "kotlin.Long", "kotlin.Short", "kotlin.Byte", "kotlin.Float", "kotlin.Double", "kotlin.Char", "kotlin.Boolean", "kotlin.String"];

fn plain_type(cx: &mut Sem, e: u32) -> bool {
    matches!(cx.type_of(e), Ty::Class { fq, .. } if PLAIN.contains(&&*fq))
}

/// Whether a callable is certainly not what `usesImplicitReceiverOf` matches: declared in the
/// receiver class itself, or an extension on it.
fn sig_away_from(cx: &mut Sem, sig: &Sig, recv: &str) -> bool {
    if sig.member && sig.flags & flag::FN_INVOKE == 0 {
        if &*sig.owner == recv {
            return false;
        }
        // A member of a generic supertype may be resolved as an override in the receiver class.
        let Some(c) = cx.class(&sig.owner) else { return false };
        if !cx.class_tparams(&c).is_empty() {
            let lin = cx.lin(recv);
            if !lin.complete || lin.items.iter().any(|t| ty::is_class(t, &sig.owner)) {
                return false;
            }
        }
    }
    match &sig.recv {
        None => true,
        Some(Ty::Class { fq, .. }) => &**fq != recv,
        Some(Ty::Param { .. }) => true,
        Some(Ty::Unknown) => false,
    }
}

fn val_away_from(cx: &mut Sem, v: &Val, recv: &str) -> bool {
    match v {
        Val::Local(_) | Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) => true,
        Val::Member(m) => {
            let s = m.sig.clone();
            sig_away_from(cx, &s, recv)
        }
        Val::Top(sigs) => sigs.clone().iter().all(|s| sig_away_from(cx, s, recv)),
        Val::NodeMember(_) | Val::Unknown(_) => false,
    }
}

/// `!usesImplicitReceiverOf(lambda)` for a lambda whose receiver is of class `recv`: every name
/// in the condition (operators included) certainly means something not declared in that class
/// nor an extension on it.
fn condition_away_from(cx: &mut Sem, cond: u32, recv: &str) -> bool {
    let f = cx.f;
    let end = f.tree.end[cond as usize];
    for n in cond..end {
        match f.tree.k(n) {
            K::NameRef => {
                if !name_away_from(cx, n, recv) {
                    return false;
                }
            }
            K::OperationRef => {
                let Some(p) = f.tree.parent_of(n) else { return false };
                let op = f.text_str(n);
                let ok = match f.tree.k(p) {
                    K::Binary => {
                        let (Some(l), Some(r)) = (f.tree.first_child(p), f.tree.last_child(p)) else { return false };
                        match op {
                            "&&" | "||" | "===" | "!==" | "?:" => true,
                            "==" | "!=" => f.tree.k(psi::deparenthesize(f, l)) == K::Null || matches!(cx.type_of(l), Ty::Class { fq, .. } if &*fq != recv),
                            "in" | "!in" => plain_type(cx, r),
                            "<" | ">" | "<=" | ">=" | "+" | "-" | "*" | "/" | "%" => plain_type(cx, l),
                            _ => false,
                        }
                    }
                    K::Prefix => {
                        let Some(e) = f.tree.last_child(p) else { return false };
                        matches!(op, "!" | "-") && plain_type(cx, e)
                    }
                    K::Postfix => op == "!!",
                    K::IsExpr | K::BinaryWithType => true,
                    _ => false,
                };
                if !ok {
                    return false;
                }
            }
            K::CallableRef | K::Super | K::ObjectLiteral => return false,
            _ => {}
        }
    }
    true
}

fn name_away_from(cx: &mut Sem, n: u32, recv: &str) -> bool {
    let f = cx.f;
    let Some(p) = f.tree.parent_of(n) else { return false };
    match f.tree.k(p) {
        K::UserType | K::ValueArgumentName => return true,
        K::Call if f.tree.first_child(p) == Some(n) => {
            let Ok(cands) = cx.call_cands(p) else { return false };
            let name = crate::sem::name_str(f.text(n));
            for c in &cands {
                if c.sig.flags & flag::FN_INVOKE != 0 || &*c.sig.name != name {
                    // `value()`: what the name means as a value.
                    if cx.call_receiver(p).is_some() {
                        return false;
                    }
                    let v = cx.resolve_value(n, f.text(n));
                    if !val_away_from(cx, &v, recv) {
                        return false;
                    }
                    continue;
                }
                let s = c.sig.clone();
                if !sig_away_from(cx, &s, recv) {
                    return false;
                }
            }
            return !cands.is_empty();
        }
        K::DotQualified | K::SafeQualified if f.tree.first_child(p) != Some(n) => {
            let Some(r) = f.tree.first_child(p) else { return false };
            return match cx.selector_props(r, n) {
                Ok(sigs) if !sigs.is_empty() => sigs.iter().all(|s| sig_away_from(cx, s, recv)),
                Ok(_) => matches!(cx.qualifier(r), crate::sem::infer::Qual::Class(_) | crate::sem::infer::Qual::Package(_)),
                Err(_) => false,
            };
        }
        _ => {}
    }
    let v = cx.resolve_value(n, f.text(n));
    val_away_from(cx, &v, recv)
}

impl Rule {
    fn check_body(&self, cx: &mut Sem, anns: &mut DeclAnns, body: u32, reported: &mut Vec<u32>, out: &mut Sink) {
        let f = cx.f;
        // `composableCallsInCurrentDeclaration`, in the order the visitor meets them.
        let mut calls = Vec::new();
        let end = f.tree.end[body as usize];
        let mut n = body;
        while n < end {
            let k = f.tree.k(n);
            if is_decl_boundary(k) {
                n = f.tree.end[n as usize];
                continue;
            }
            if k == K::Call {
                calls.push(n);
            }
            n += 1;
        }
        for call in calls {
            let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { continue };
            if !self.emitters.iter().any(|e| e.as_bytes() == f.text(callee)) {
                continue;
            }
            if let Some(i) = self.candidate(cx, anns, call) {
                if !reported.contains(&i) {
                    reported.push(i);
                    out.node(f, i, MSG);
                }
            }
        }
    }

    /// The `if` a content emitter's call holds as its only content, when it is to be reported.
    fn candidate(&self, cx: &mut Sem, anns: &mut DeclAnns, call: u32) -> Option<u32> {
        let f = cx.f;
        let args = arguments(f, call);
        // `hasExplicitNonLambdaArguments`
        if args.iter().any(|(_, e)| e.is_none_or(|e| f.tree.k(e) != K::Lambda)) {
            return None;
        }
        if call_composable(cx, anns, call) != Some(true) {
            return None;
        }
        // `hasExplicitArgumentMappedToAny(ignoreCallsWithArgumentNames)`
        let cands: Vec<Cand> = cx.call_cands(call).ok()?;
        for c in &cands {
            for (pos, _) in &args {
                let p = Sem::param_at(&c.sig, pos.as_ref()?)?;
                if c.sig.flags & flag::FN_INVOKE != 0 || self.ignored.iter().any(|i| *i == *p.name) {
                    return None;
                }
            }
        }
        // `singleComposableLambdaArgument`
        let mut single = None;
        for (_, e) in &args {
            let lambda = (*e)?;
            if lambda_composable(cx, lambda)? {
                if single.is_some() {
                    return None;
                }
                single = Some(lambda);
            }
        }
        let lambda = single?;
        // `hasValueParameters`
        let lit = f.tree.child(lambda, K::FunctionLiteral)?;
        if psi::value_params(f, lit).next().is_some() {
            return None;
        }
        let sig = cx.lambda_sig(lambda);
        if !sig.known || sig.arity != 0 {
            return None;
        }
        let recv = sig.recv.clone();
        // `singleConditionalComposableChild`
        let block = f.tree.child(lit, K::Block)?;
        let mut stmts = f.tree.children(block);
        let i = stmts.next()?;
        if stmts.next().is_some() || f.tree.k(i) != K::If {
            return None;
        }
        // A doc comment in the block is an element beside the `if`.
        let (bs, be) = f.span(block);
        if f.lexed.comments.iter().any(|c| c.kind == crate::kotlin::CommentKind::KDoc && c.start as u32 >= bs && (c.end as u32) <= be) {
            return None;
        }
        let then = f.tree.child(i, K::Then).and_then(|t| f.tree.first_child(t))?;
        if emits_composable(cx, anns, then) != Some(true) {
            return None;
        }
        if let Some(e) = f.tree.child(i, K::Else).and_then(|t| f.tree.first_child(t)) {
            if emits_composable(cx, anns, e) != Some(false) {
                return None;
            }
        }
        if let Some(r) = recv {
            let Ty::Class { fq, .. } = &r else { return None };
            let cond = f.tree.child(i, K::Condition).and_then(|c| f.tree.first_child(c))?;
            if !condition_away_from(cx, cond, fq) {
                return None;
            }
        }
        Some(i)
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.ignored = cfg.list("ignoreCallsWithArgumentNames", DEFAULT_IGNORED);
        let mut emitters: Vec<String> = DEFAULT_EMITTERS.iter().map(|s| s.to_string()).collect();
        emitters.extend(cfg.list("contentEmitters", &[]));
        self.emitters = emitters;
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Sem, out: &mut Sink) {
        let f = cx.f;
        if !f.utf8.map_or_else(|| crate::classpath::contains(f.src, b"Composable"), |s| s.contains("Composable")) {
            return;
        }
        let mut anns = DeclAnns::default();
        let mut reported = Vec::new();
        for n in 0..f.tree.len() {
            match f.tree.k(n) {
                K::Fun => {
                    if !decl_is_composable(cx, n) {
                        continue;
                    }
                    if let Some(b) = psi::body_expression(f, n) {
                        self.check_body(cx, &mut anns, b, &mut reported, out);
                    }
                }
                K::PropertyAccessor => {
                    if !crate::sem::stub::is_getter(f, n) || !decl_is_composable(cx, n) {
                        continue;
                    }
                    if let Some(b) = f.tree.children(n).find(|&c| psi::is_expression(f.tree.k(c))) {
                        self.check_body(cx, &mut anns, b, &mut reported, out);
                    }
                }
                _ => {}
            }
        }
    }
}
