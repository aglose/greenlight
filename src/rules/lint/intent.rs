//! lint's `IntentDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/IntentDetector.kt`.
//! Issues:
//! - IntentReset: Suspicious mix of setType and setData (kotlin-syntactic)
//!
//! For each `android.content.Intent` constructor call in a method, lint notes whether an argument
//! is a non-null `android.net.Uri` ("seen in constructor"), then runs its `DataFlowAnalyzer` over
//! the method from the new instance and, for each call on the tracked instance (in visiting
//! order) with one argument that is not the `null` literal, remembers the last `setData` and
//! `setType`. Once both are seen it reports the later one (at its name and arguments), unless
//! nothing was seen in the constructor and the two are not in the same block, `if` (and the same
//! branch of it), `when` entry or method; then it forgets both.
//!
//! What greenlight follows, from source, of the data flow (anything else ends the analysis of that
//! constructor with no finding):
//! - the instance through parentheses, `!!`, chained calls of `Intent`'s own methods that return
//!   the instance (the methods of android-35's `Intent` returning `Intent`, as lint's
//!   `returnsSelf` decides from their return type), a local `val`/`var` it initializes (never
//!   reassigned nor shadowed), uses as an argument, a statement or a returned value;
//! - Kotlin property syntax: `intent.data = …` / `intent.type = …` are calls of the setters for
//!   lint (UAST's synthetic accessor calls), reported at the property name;
//! - the scope functions `apply`, `also`, `let`, `run` and `with`: in `apply`/`run`/`with` the
//!   lambda's `this` (explicit, or implicit for unqualified calls of `Intent`'s methods and
//!   assignments of `data` / `type`), in `also`/`let` its parameter. A lambda nested in such a
//!   body, a call on the instance that is not one of `Intent`'s methods (an extension, whose return
//!   lint judges by its type), and a property read of `selector` (a getter returning `Intent`)
//!   end the analysis.
//! - "seen in constructor": the constructors are `()`, `(Intent)`, `(String)`, `(String, Uri)`,
//!   `(Context, Class)` and `(String, Uri, Context, Class)`, so with 0 or 1 argument nothing is a
//!   `Uri`; with 4 the second one is; with 2, the second one is a `Uri` when the first is a string
//!   literal or a constant of `Intent` (`Intent.ACTION_VIEW`), and not when it is `X::class.java`.
//!   Other two-argument calls are not decided. A `null` literal is never counted.
//!
//! Java sources are not parsed by greenlight; this port is for Kotlin.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static INTENT_RESET: RuleMeta = RuleMeta {
    id: "IntentReset",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&INTENT_RESET];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const INTENT: &str = "android.content.Intent";

/// The public instance methods of `android.content.Intent` (android-35) and of `Object`.
const INTENT_METHODS: &[&[u8]] = &[
    b"addCategory", b"addFlags", b"clone", b"cloneFilter", b"describeContents", b"fillIn", b"filterEquals", b"filterHashCode",
    b"getAction", b"getBooleanArrayExtra", b"getBooleanExtra", b"getBundleExtra", b"getByteArrayExtra", b"getByteExtra",
    b"getCategories", b"getCharArrayExtra", b"getCharExtra", b"getCharSequenceArrayExtra", b"getCharSequenceArrayListExtra",
    b"getCharSequenceExtra", b"getClipData", b"getComponent", b"getData", b"getDataString", b"getDoubleArrayExtra",
    b"getDoubleExtra", b"getExtras", b"getFlags", b"getFloatArrayExtra", b"getFloatExtra", b"getIdentifier",
    b"getIntArrayExtra", b"getIntExtra", b"getIntegerArrayListExtra", b"getLongArrayExtra", b"getLongExtra", b"getPackage",
    b"getParcelableArrayExtra", b"getParcelableArrayListExtra", b"getParcelableExtra", b"getScheme", b"getSelector",
    b"getSerializableExtra", b"getShortArrayExtra", b"getShortExtra", b"getSourceBounds", b"getStringArrayExtra",
    b"getStringArrayListExtra", b"getStringExtra", b"getType", b"hasCategory", b"hasExtra", b"hasFileDescriptors",
    b"isMismatchingFilter", b"putCharSequenceArrayListExtra", b"putExtra", b"putExtras", b"putIntegerArrayListExtra",
    b"putParcelableArrayListExtra", b"putStringArrayListExtra", b"readFromParcel", b"removeCategory", b"removeExtra",
    b"removeFlags", b"replaceExtras", b"resolveActivity", b"resolveActivityInfo", b"resolveType", b"resolveTypeIfNeeded",
    b"setAction", b"setClass", b"setClassName", b"setClipData", b"setComponent", b"setData", b"setDataAndNormalize",
    b"setDataAndType", b"setDataAndTypeAndNormalize", b"setExtrasClassLoader", b"setFlags", b"setIdentifier", b"setPackage",
    b"setSelector", b"setSourceBounds", b"setType", b"setTypeAndNormalize", b"toString", b"toURI", b"toUri", b"writeToParcel",
    b"equals", b"hashCode", b"getClass", b"notify", b"notifyAll", b"wait",
];

/// Those that return an `Intent`: lint's `returnsSelf` follows the instance through them.
const RETURNS_INTENT: &[&[u8]] = &[
    b"addCategory", b"addFlags", b"cloneFilter", b"getSelector", b"putCharSequenceArrayListExtra", b"putExtra", b"putExtras",
    b"putIntegerArrayListExtra", b"putParcelableArrayListExtra", b"putStringArrayListExtra", b"replaceExtras", b"setAction",
    b"setClass", b"setClassName", b"setComponent", b"setData", b"setDataAndNormalize", b"setDataAndType",
    b"setDataAndTypeAndNormalize", b"setFlags", b"setIdentifier", b"setPackage", b"setType", b"setTypeAndNormalize",
];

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
        Some(b"Intent")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() || !is_intent_ctor(f, n) || !in_method(f, n) {
            return;
        }
        let Some(seen_in_ctor) = seen_in_constructor(f, n) else { return };
        let mut a = Analysis { f, events: Vec::new(), method_locals: Vec::new() };
        if let Some(m) = method_of(f, n) {
            for x in f.tree.descendants(m) {
                if matches!(f.tree.k(x), K::Property | K::ValueParameter | K::DestructuringEntry) {
                    if let Some(name) = f.name(x) {
                        a.method_locals.push(name);
                    }
                }
            }
        }
        if a.follow(n, 0).is_err() {
            return;
        }
        let mut events = a.events;
        events.sort_by_key(|e| e.order);
        events.dedup_by_key(|e| e.node);

        let mut seen_data: Option<usize> = None;
        let mut seen_type: Option<usize> = None;
        let mut ctor_data = seen_in_ctor;
        for i in 0..events.len() {
            let ev = &events[i];
            if ev.data {
                seen_data = Some(i);
                ctor_data = false;
            } else {
                seen_type = Some(i);
            }
            let data_seen = seen_data.is_some() || ctor_data;
            if !data_seen || seen_type.is_none() {
                continue;
            }
            if !seen_in_ctor {
                let (d, t) = (&events[seen_data.unwrap()], &events[seen_type.unwrap()]);
                let (pd, pt) = (parent_key(f, d.node), parent_key(f, t.node));
                if pd != pt {
                    continue;
                }
                if let Some(p) = pd {
                    if f.tree.k(p) == K::If {
                        if let Some(then) = f.tree.child(p, K::Then) {
                            if below(f, d.node, then) != below(f, t.node, then) {
                                continue;
                            }
                        }
                    }
                }
            }
            let (name, data) = if ev.data { ("setData", "type") } else { ("setType", "data") };
            let prev = if seen_in_ctor {
                "setting URI in `Intent` constructor".to_string()
            } else {
                format!("calling `{}`", if ev.data { "setType" } else { "setData" })
            };
            out.report(&INTENT_RESET, ev.node, ev.at, format!("Calling `{name}` after {prev} will clear the {data}: Call `setDataAndType` instead?"));
            seen_data = None;
            seen_type = None;
            ctor_data = false;
        }
    }
}

struct Event {
    /// Where lint's visitor meets it.
    order: u32,
    /// `setData` (else `setType`).
    data: bool,
    /// The call (or the property name of an assignment).
    node: u32,
    /// Where lint reports it: the method or property name.
    at: u32,
}

struct Bail;

struct Analysis<'f, 'a> {
    f: &'f KtFile<'a>,
    events: Vec<Event>,
    /// Every name the method declares (parameters, locals), for shadowing questions.
    method_locals: Vec<&'a [u8]>,
}

impl<'f, 'a> Analysis<'f, 'a> {
    /// Follow a tracked expression into what uses it.
    fn follow(&mut self, e: u32, depth: u32) -> Result<(), Bail> {
        let f = self.f;
        if depth > 32 {
            return Err(Bail);
        }
        let Some(p) = f.tree.parent_of(e) else { return Err(Bail) };
        match f.tree.k(p) {
            K::Parenthesized => self.follow(p, depth + 1),
            K::Postfix if f.op_kind(p) == T::ExclExcl => self.follow(p, depth + 1),
            K::DotQualified | K::SafeQualified if f.tree.first_child(p) == Some(e) => {
                let sel = f.tree.last_child(p).ok_or(Bail)?;
                match f.tree.k(sel) {
                    K::Call => self.on_call(sel, p, depth),
                    K::NameRef => self.on_property(sel, p),
                    _ => Err(Bail),
                }
            }
            K::ValueArgument => {
                // An argument: nothing for this detector, unless it is `with(x) { … }`.
                let call = f.tree.parent_of(p).and_then(|l| f.tree.parent_of(l)).ok_or(Bail)?;
                if f.tree.k(call) == K::Call && callee_name(f, call) == Some(b"with") {
                    // `with(x) { … }`: `this` is the instance; the call returns the lambda's result.
                    let mut args = value_args(f, call);
                    if args.next() != Some(p) || args.next().is_some() || is_named_arg(f, p) {
                        return Err(Bail);
                    }
                    let mut lambdas = f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument);
                    let (Some(arg), None) = (lambdas.next(), lambdas.next()) else { return Err(Bail) };
                    let literal = f.tree.child(arg, K::Lambda).and_then(|l| f.tree.child(l, K::FunctionLiteral)).ok_or(Bail)?;
                    self.scan_this(literal)?;
                    return if f.tree.parent_of(call).is_some_and(|x| f.tree.k(x) == K::Block) { Ok(()) } else { Err(Bail) };
                }
                Ok(())
            }
            K::Property if initializer(f, p) == Some(e) => self.track_local(p, depth),
            K::Return => Ok(()),
            K::Block => {
                // A statement; the last one of a block is the block's value.
                if f.tree.last_child(p) != Some(e) {
                    return Ok(());
                }
                let Some(owner) = f.tree.parent_of(p) else { return Err(Bail) };
                match f.tree.k(owner) {
                    K::FunctionLiteral => {
                        // A lambda's result: lint follows it out of `let`, `run` and `with`
                        // (which return it); other lambdas' results are `returns` callbacks.
                        let call = lambda_call(f, owner).ok_or(Bail)?;
                        match callee_name(f, call) {
                            Some(b"let" | b"run" | b"with") => {
                                let outer = match f.tree.parent_of(call) {
                                    Some(q) if matches!(f.tree.k(q), K::DotQualified | K::SafeQualified) && f.tree.last_child(q) == Some(call) => q,
                                    _ => call,
                                };
                                self.follow(outer, depth + 1)
                            }
                            Some(b"use" | b"takeIf" | b"takeUnless") | None => Err(Bail),
                            Some(_) => Ok(()),
                        }
                    }
                    K::Fun | K::PropertyAccessor | K::ClassInitializer | K::SecondaryConstructor | K::Body | K::Finally => Ok(()),
                    K::Then | K::Else => {
                        let i = f.tree.parent_of(owner).ok_or(Bail)?;
                        self.follow_value(i, depth)
                    }
                    K::WhenEntry => {
                        let w = f.tree.parent_of(owner).ok_or(Bail)?;
                        self.follow_value(w, depth)
                    }
                    _ => Err(Bail),
                }
            }
            // A branch's value is the `if`'s or `when`'s.
            K::Then | K::Else => {
                let i = f.tree.parent_of(p).ok_or(Bail)?;
                self.follow_value(i, depth)
            }
            K::WhenEntry if f.tree.last_child(p) == Some(e) => {
                let w = f.tree.parent_of(p).ok_or(Bail)?;
                self.follow_value(w, depth)
            }
            // Stored in a property (not a local): lint's `field` callback, nothing here.
            K::Binary if f.tree.last_child(p) == Some(e) && f.op_kind(p) == T::Eq => {
                let lhs = f.tree.first_child(p).ok_or(Bail)?;
                match f.tree.k(lhs) {
                    K::NameRef if !self.method_locals.contains(&f.text(lhs)) => Ok(()),
                    K::DotQualified | K::SafeQualified => Ok(()),
                    _ => Err(Bail),
                }
            }
            _ => Err(Bail),
        }
    }

    /// An `if` or `when` with a tracked branch value: a statement ends it, anything else is not
    /// followed.
    fn follow_value(&mut self, n: u32, _depth: u32) -> Result<(), Bail> {
        let f = self.f;
        let p = f.tree.parent_of(n).ok_or(Bail)?;
        if f.tree.k(p) == K::Block && f.tree.last_child(p) != Some(n) {
            return Ok(());
        }
        if f.tree.k(p) == K::Block && matches!(f.tree.parent_of(p).map(|x| f.tree.k(x)), Some(K::Fun | K::Body | K::Finally)) {
            return Ok(());
        }
        Err(Bail)
    }

    /// A call whose receiver is tracked; `q` is the qualified expression.
    fn on_call(&mut self, call: u32, q: u32, depth: u32) -> Result<(), Bail> {
        let f = self.f;
        let name = callee_name(f, call).ok_or(Bail)?;
        match name {
            b"apply" | b"also" | b"let" | b"run" => {
                let lambda = scope_lambda(f, call).ok_or(Bail)?;
                if name == b"apply" || name == b"run" {
                    self.scan_this(lambda)?;
                } else {
                    let param = lambda_param(f, lambda)?;
                    self.track_name(lambda, param, depth)?;
                }
                if name == b"apply" || name == b"also" {
                    self.follow(q, depth + 1)
                } else if f.tree.parent_of(q).is_some_and(|x| f.tree.k(x) == K::Block) {
                    Ok(())
                } else {
                    Err(Bail)
                }
            }
            _ if INTENT_METHODS.contains(&name) => {
                self.event(call, name, call);
                if RETURNS_INTENT.contains(&name) {
                    self.follow(q, depth + 1)
                } else {
                    Ok(())
                }
            }
            _ => Err(Bail),
        }
    }

    /// `x.prop` with `x` tracked.
    fn on_property(&mut self, sel: u32, q: u32) -> Result<(), Bail> {
        let f = self.f;
        let name = f.text(sel);
        if name == b"selector" {
            return Err(Bail);
        }
        if let Some(p) = f.tree.parent_of(q) {
            if f.tree.k(p) == K::Binary && f.tree.first_child(p) == Some(q) {
                if f.op_kind(p) != T::Eq {
                    return Err(Bail);
                }
                self.setter(name, sel, p);
            }
        }
        Ok(())
    }

    /// An assignment of `data` or `type` is a call of the setter, with the right side as its
    /// argument.
    fn setter(&mut self, name: &[u8], at: u32, assignment: u32) {
        let f = self.f;
        let method: &[u8] = match name {
            b"data" => b"setData",
            b"type" => b"setType",
            _ => return,
        };
        let Some(rhs) = f.tree.last_child(assignment) else { return };
        if f.tree.k(deparenthesize(f, rhs)) == K::Null {
            return;
        }
        self.events.push(Event { order: f.span(at).0, data: method == b"setData", node: at, at: f.span(at).0 });
    }

    /// A call on the tracked instance: an event if it is `setData`/`setType` with one argument
    /// that is not `null`.
    fn event(&mut self, call: u32, name: &[u8], node: u32) {
        let f = self.f;
        let data = match name {
            b"setData" => true,
            b"setType" => false,
            _ => return,
        };
        let mut args = value_args(f, call).chain(f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument));
        let (Some(only), None) = (args.next(), args.next()) else { return };
        if let Some(e) = arg_expression(f, only) {
            if f.tree.k(deparenthesize(f, e)) == K::Null {
                return;
            }
        }
        let at = f.tree.first_child(call).map(|c| f.span(c).0).unwrap_or(f.span(call).0);
        self.events.push(Event { order: at, data, node, at });
    }

    /// A local variable initialized with the instance.
    fn track_local(&mut self, prop: u32, depth: u32) -> Result<(), Bail> {
        let f = self.f;
        let block = f.tree.parent_of(prop).ok_or(Bail)?;
        if f.tree.k(block) != K::Block || f.tree.child(prop, K::PropertyDelegate).is_some() {
            return Err(Bail);
        }
        let name = f.name(prop).ok_or(Bail)?;
        let from = f.tree.end[prop as usize];
        let to = f.tree.end[block as usize];
        self.track_range(name, from, to, depth)
    }

    /// A lambda parameter (or `it`) bound to the instance.
    fn track_name(&mut self, lambda: u32, name: &'a [u8], depth: u32) -> Result<(), Bail> {
        let f = self.f;
        let body = f.tree.child(lambda, K::Block).ok_or(Bail)?;
        self.track_range(name, body, f.tree.end[body as usize], depth)
    }

    fn track_range(&mut self, name: &[u8], from: u32, to: u32, depth: u32) -> Result<(), Bail> {
        let f = self.f;
        let mut uses = Vec::new();
        for x in from..to {
            match f.tree.k(x) {
                K::Property | K::ValueParameter | K::DestructuringEntry | K::Fun | K::Class | K::ObjectDeclaration if f.name(x) == Some(name) => return Err(Bail),
                K::FunctionLiteral if name == b"it" && f.tree.child(x, K::ValueParameterList).is_none() => return Err(Bail),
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
            self.follow(u, depth + 1)?;
        }
        Ok(())
    }

    /// The body of an `apply`/`run`/`with` lambda, where `this` is the instance.
    fn scan_this(&mut self, lambda: u32) -> Result<(), Bail> {
        let f = self.f;
        let body = f.tree.child(lambda, K::Block).ok_or(Bail)?;
        let end = f.tree.end[body as usize];
        for x in body + 1..end {
            match f.tree.k(x) {
                K::Lambda | K::ObjectLiteral | K::Class | K::ObjectDeclaration | K::Fun => return Err(Bail),
                K::This => {
                    if f.tree.child(x, K::LabelQualifier).is_some() {
                        return Err(Bail);
                    }
                    self.follow(x, 0)?;
                }
                K::Call => {
                    let Some(name) = callee_name(f, x) else { continue };
                    let p = f.tree.parent_of(x);
                    let qualified = p.is_some_and(|p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.first_child(p) != Some(x));
                    if qualified {
                        continue;
                    }
                    if declares_fun(f, name) {
                        return Err(Bail);
                    }
                    if INTENT_METHODS.contains(&name) {
                        self.event(x, name, x);
                        if RETURNS_INTENT.contains(&name) {
                            self.follow(x, 0)?;
                        }
                    } else if p.is_some_and(|p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified)) {
                        // Maybe an extension of `Intent`, whose result lint may follow.
                        return Err(Bail);
                    }
                }
                K::NameRef => {
                    let name = f.text(x);
                    let p = f.tree.parent_of(x);
                    let qualified = p.is_some_and(|p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.first_child(p) != Some(x));
                    if qualified || p.is_some_and(|p| f.tree.k(p) == K::Call) {
                        continue;
                    }
                    if matches!(name, b"data" | b"type" | b"selector") {
                        if self.method_locals.contains(&name) || name == b"selector" {
                            return Err(Bail);
                        }
                        let p = p.ok_or(Bail)?;
                        if f.tree.k(p) == K::Binary && f.tree.first_child(p) == Some(x) && is_assignment(f, p) {
                            if f.op_kind(p) != T::Eq {
                                return Err(Bail);
                            }
                            self.setter(name, x, p);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn is_assignment(f: &KtFile, b: u32) -> bool {
    matches!(f.op_kind(b), T::Eq | T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq)
}

fn declares_fun(f: &KtFile, name: &[u8]) -> bool {
    (0..f.tree.len()).any(|n| f.tree.k(n) == K::Fun && f.name(n) == Some(name))
}

/// The call a lambda (its function literal) is an argument of.
fn lambda_call(f: &KtFile, literal: u32) -> Option<u32> {
    let lambda = f.tree.parent_of(literal)?;
    let arg = f.tree.parent_of(lambda)?;
    let call = match f.tree.k(arg) {
        K::LambdaArgument => f.tree.parent_of(arg)?,
        K::ValueArgument => f.tree.parent_of(f.tree.parent_of(arg)?)?,
        _ => return None,
    };
    (f.tree.k(call) == K::Call).then_some(call)
}

/// The lambda of a scope-function call: its only argument, a trailing lambda.
fn scope_lambda(f: &KtFile, call: u32) -> Option<u32> {
    if value_args(f, call).next().is_some() {
        return None;
    }
    let mut lambdas = f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument);
    let (Some(arg), None) = (lambdas.next(), lambdas.next()) else { return None };
    let lambda = f.tree.child(arg, K::Lambda)?;
    f.tree.child(lambda, K::FunctionLiteral)
}

/// The name of a lambda's one parameter, `it` if it declares none.
fn lambda_param<'a>(f: &KtFile<'a>, literal: u32) -> Result<&'a [u8], Bail> {
    match f.tree.child(literal, K::ValueParameterList) {
        None => Ok(b"it"),
        Some(l) => {
            let mut ps = f.tree.children(l);
            match (ps.next(), ps.next()) {
                (Some(p), None) if f.tree.k(p) == K::ValueParameter && f.tree.child(p, K::DestructuringDeclaration).is_none() => f.name(p).ok_or(Bail),
                _ => Err(Bail),
            }
        }
    }
}

/// `Intent(…)` naming `android.content.Intent`, by the imports or in full.
fn is_intent_ctor(f: &KtFile, call: u32) -> bool {
    match f.tree.parent_of(call) {
        Some(p) if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.last_child(p) == Some(call) => {
            f.text(f.tree.first_child(p).unwrap()) == b"android.content"
        }
        _ => refers_to(f, b"Intent", INTENT),
    }
}

/// The method lint analyses: the nearest enclosing member or top-level function or accessor (a
/// local function is a lambda in UAST).
fn method_of(f: &KtFile, n: u32) -> Option<u32> {
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Fun => {
                if f.tree.parent_of(a).is_some_and(|x| matches!(f.tree.k(x), K::ClassBody | K::File)) {
                    return Some(a);
                }
            }
            K::PropertyAccessor => return Some(a),
            K::Class | K::ObjectDeclaration | K::ClassInitializer | K::SecondaryConstructor | K::File => return None,
            K::Property if f.tree.parent_of(a).is_some_and(|x| matches!(f.tree.k(x), K::ClassBody | K::File)) => return None,
            _ => {}
        }
        p = f.tree.parent_of(a);
    }
    None
}

fn in_method(f: &KtFile, n: u32) -> bool {
    method_of(f, n).is_some()
}

/// Whether an argument of the constructor is a non-null `Uri`; `None` when the source does not
/// say.
fn seen_in_constructor(f: &KtFile, call: u32) -> Option<bool> {
    let args: Vec<u32> = value_args(f, call).collect();
    if f.tree.child(call, K::LambdaArgument).is_some() || args.iter().any(|&a| is_named_arg(f, a)) {
        return None;
    }
    let expr = |i: usize| arg_expression(f, args[i]).map(|e| deparenthesize(f, e));
    match args.len() {
        0 | 1 => Some(false),
        2 => {
            let a0 = expr(0)?;
            let a1 = expr(1)?;
            if f.tree.k(a1) == K::Null || is_class_java(f, a1) {
                return Some(false);
            }
            let string = match f.tree.k(a0) {
                K::StringTemplate => true,
                K::DotQualified => {
                    let (r, s) = qualified_parts(f, a0)?;
                    f.tree.k(r) == K::NameRef && refers_to(f, f.text(r), INTENT) && f.tree.k(s) == K::NameRef
                }
                _ => false,
            };
            if string {
                Some(true)
            } else {
                None
            }
        }
        4 => Some(f.tree.k(expr(1)?) != K::Null),
        _ => None,
    }
}

/// `X::class.java`.
fn is_class_java(f: &KtFile, e: u32) -> bool {
    if f.tree.k(e) != K::DotQualified {
        return false;
    }
    let Some((r, s)) = qualified_parts(f, e) else { return false };
    f.tree.k(r) == K::ClassLiteral && f.tree.k(s) == K::NameRef && f.text(s) == b"java"
}

/// lint's `findParent`: the nearest enclosing method, block, `if` or `when` entry.
fn parent_key(f: &KtFile, n: u32) -> Option<u32> {
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Block | K::If | K::WhenEntry | K::Fun | K::PropertyAccessor => return Some(a),
            _ => {}
        }
        p = f.tree.parent_of(a);
    }
    None
}

fn below(f: &KtFile, n: u32, ancestor: u32) -> bool {
    n >= ancestor && n < f.tree.end[ancestor as usize]
}
