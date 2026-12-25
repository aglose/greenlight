//! The Analysis API subset a 2.x rule that implements `RequiresAnalysisApi` may use: `analyze(element)
//! { … }`, in it `KtDeclarationWithReturnType.returnType` and the type predicates
//! `isBooleanType`, `isStringType`, `isIntType`, `isUnitType`, `isMarkedNullable` and
//! `isClassType(ClassId)`, `KtParameter.symbol` and its `name`, `KtReference.resolveToSymbol()`
//! on the `mainReference` of a name expression, `KtElement.resolveToCall()` of a name expression
//! with the imported `successfulVariableAccessCall()` and the call's `symbol`, `resolveToCall()` of
//! a call with the imported `singleFunctionCallOrNull()`, the function call's `argumentMapping` /
//! `valueArgumentMapping` (argument expression to `KaVariableSignature`: `name`, `symbol`), its
//! imported `symbol` and the symbol's `valueParameters`, and the `ClassId` constructors
//! (`ClassId(FqName, Name)`, `ClassId.topLevel`, `ClassId.fromString`). Proven by the typed probe
//! (`tools/rulesrc/probe/typed2`, `typed2-symbol`, `typed2-call`, `typed2-mapping`,
//! `PROBE-FINDINGS.md` section 11). Every other member of the session, of a call info, a function
//! call, a function symbol or a signature is refused by lowering (`ka_names.rs`,
//! `Lw::session_member`); `successfulFunctionCallOrNull()` among them, which differs from
//! `singleFunctionCallOrNull()` only on a call that does not compile.
//!
//! A function call is answered only where `call_args::resolve` picks one function or constructor
//! and every argument maps (`types::function_call`): an implicit `invoke`, Java, an overload the
//! resolver cannot pick and a call that does not compile stop `TypeUnknown` at `resolveToCall()`.
//! A mapped parameter of a callee declared in the file is its `KtParameter`'s symbol
//! (`KaSymbolVal`); of a callee elsewhere (another file, a library), a `KaParamSymbolVal` `==` only
//! to the same call's same parameter; anything else, one whose `==` stops `TypeUnknown`.
//!
//! The session's rows are member extensions of `KaSession` (`Row::implicit`): lowering binds them
//! statically where a session is an implicit receiver, and nothing else sees them. The type is
//! `types::KaTy`; a question greenlight cannot answer for certain stops `TypeUnknown`, which
//! `run.rs` turns into reporting nothing for the node (or the file).

use super::ka_names::KA_SESSION_NAMES;
use crate::rulesrc::allow::{Args, Arity, Evidence, Gens, Host, HostClass, MemberKind, Owner, Row, RowStatus, Source, Table};
use crate::rulesrc::ir::ClassRef;
use crate::rulesrc::psi::classes as psic;
use crate::rulesrc::psi::names::NameValue;
use crate::rulesrc::psi::PsiId;
use crate::rulesrc::spec::{ApiGen, Stop};
use crate::rulesrc::types::{KaCallableId, KaFnCall, KaParam, KaSym, KaTy, ParamIdent, TyOrigin};
use crate::rulesrc::value::{host_as, HostValue, MapVal, Unwind, Value};
use std::any::Any;
use std::rc::Rc;

/// The package of `analyze`.
pub const ANALYSIS_PKG: &str = "org.jetbrains.kotlin.analysis.api";

/// Whether `name` is a member or member extension of `KaSession` (or of a component it
/// extends), in alpha.5 or alpha.7.
pub fn is_session_name(name: &str) -> bool {
    KA_SESSION_NAMES.binary_search(&name).is_ok()
}

/// `KaSession`: the receiver of `analyze`'s block. Its id says which session (`Host::session_*`).
pub struct KaSessionVal {
    pub id: u32,
}

impl HostValue for KaSessionVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::KaSession)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `KaType`: a declaration's type, valid in the session that made it. Not printed, compared or
/// hashed (each stops: what the compiler's classes say there is not modelled).
pub struct KaTypeVal {
    pub session: u32,
    pub ty: KaTy,
}

impl HostValue for KaTypeVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::KaType)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `ClassId`: a package (dotted, `""` for the root) and a class name relative to it (dotted for a
/// nested class, not validated: `Name.identifier("Map.Entry")` is taken as it is, as the compiler
/// does). Equal by value, as the compiler's data class.
#[derive(Debug, PartialEq, Eq)]
pub struct ClassIdVal {
    pub pkg: String,
    pub rel: String,
}

impl ClassIdVal {
    /// The class's dotted name (`kotlin.Boolean`).
    pub fn dotted(&self) -> String {
        if self.pkg.is_empty() {
            self.rel.clone()
        } else {
            format!("{}.{}", self.pkg, self.rel)
        }
    }

    /// `ClassId.fromString("kotlin/collections/Map.Entry")`.
    pub fn from_string(s: &str) -> ClassIdVal {
        match s.rsplit_once('/') {
            Some((p, r)) => ClassIdVal { pkg: p.replace('/', "."), rel: r.to_string() },
            None => ClassIdVal { pkg: String::new(), rel: s.to_string() },
        }
    }

    /// `ClassId.topLevel(FqName("kotlin.Boolean"))`.
    pub fn top_level(fq: &str) -> ClassIdVal {
        match fq.rsplit_once('.') {
            Some((p, r)) => ClassIdVal { pkg: p.to_string(), rel: r.to_string() },
            None => ClassIdVal { pkg: String::new(), rel: fq.to_string() },
        }
    }

    fn is_boolean(&self) -> bool {
        self.rel == "Boolean" && (self.pkg == "kotlin" || self.pkg == "java.lang")
    }
}

impl HostValue for ClassIdVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::ClassId)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn host_eq(&self, other: &dyn HostValue) -> Option<bool> {
        Some(other.as_any().downcast_ref::<ClassIdVal>().is_some_and(|o| o == self))
    }

    fn host_hash(&self) -> Option<u64> {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in self.pkg.bytes().chain([b'/']).chain(self.rel.bytes()) {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        Some(h)
    }
}

/// `org.jetbrains.kotlin.name.CallableId`: a package (dotted, `""` for the root), an optional
/// enclosing class name relative to it (`None` for top-level callables), and the callable's simple
/// name. Equal by value, as the compiler's class.
#[derive(Debug, PartialEq, Eq)]
pub struct CallableIdVal {
    pub pkg: String,
    pub class_name: Option<String>,
    pub callable_name: String,
}

impl HostValue for CallableIdVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::CallableId)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn host_eq(&self, other: &dyn HostValue) -> Option<bool> {
        Some(other.as_any().downcast_ref::<CallableIdVal>().is_some_and(|o| o == self))
    }

    fn host_hash(&self) -> Option<u64> {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in self.pkg.bytes().chain([b'/']) {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        if let Some(c) = &self.class_name {
            for b in c.bytes().chain([b'.']) {
                h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
            }
        }
        for b in self.callable_name.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        Some(h)
    }
}

/// `KaVariableSymbol` (what `KtParameter.symbol` gives) or a `KaSymbol` (what `resolveToSymbol()`
/// gives; every symbol greenlight answers is a variable's): the declaration node of the file it
/// stands for, valid in the session that made it. Two are `==` exactly when they stand for the
/// same declaration, never by name (`eval`'s `equals_inner`); not printed or hashed (each stops).
pub struct KaSymbolVal {
    pub session: u32,
    pub node: u32,
    /// `name.asString()`, where the probe shows it.
    pub name: Option<String>,
}

impl HostValue for KaSymbolVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::KaVariableSymbol)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `KtSimpleNameReference`: the `mainReference` of a name expression (the element it is of).
/// Not compared, hashed or printed.
pub struct KtReferenceVal {
    pub node: PsiId,
}

impl HostValue for KtReferenceVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::KtReference)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The package of `mainReference`.
pub const REFERENCES_PKG: &str = "org.jetbrains.kotlin.idea.references";

/// The package of `successfulVariableAccessCall` and the call's `symbol` (top-level extensions,
/// `KaCallInfoKt` and `KaCallKt`: javap, both pinned releases).
pub const RESOLUTION_PKG: &str = "org.jetbrains.kotlin.analysis.api.resolution";

/// What a `KaCallInfo` stands for, as far as greenlight answers it; `resolveToCall()` withholds
/// every other.
pub enum CallOf {
    /// A `KaSuccessCallInfo` whose call is a `KaVariableAccessCall` (a read or a write) of the
    /// declaration `symbol` stands for.
    VariableAccess { node: u32, name: Option<String> },
    /// A call info (a `KaSuccessCallInfo`, or a `KaErrorCallInfo` with one candidate) whose one
    /// function call is this one: `singleFunctionCallOrNull()` gives it.
    Function(Rc<KaFnCall<PsiId>>),
}

/// `KaCallInfo`: what `resolveToCall()` gives for the element `element`, valid in the session
/// that made it. Not compared, hashed or printed (each stops).
pub struct KaCallInfoVal {
    pub session: u32,
    pub element: PsiId,
    pub call: CallOf,
}

impl HostValue for KaCallInfoVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::KaCallInfo)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `KaVariableAccessCall`: the access of the declaration `node` of the file, valid in the session
/// that made it. Not compared, hashed or printed (each stops).
pub struct KaVariableAccessCallVal {
    pub session: u32,
    pub node: u32,
    pub name: Option<String>,
}

impl HostValue for KaVariableAccessCallVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::KaVariableAccessCall)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `KaFunctionCall<*>`: the one function call of a call info, valid in the session that made it.
/// Not compared, hashed or printed (each stops).
pub struct KaFunctionCallVal {
    pub session: u32,
    pub call: Rc<KaFnCall<PsiId>>,
}

impl HostValue for KaFunctionCallVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::KaFunctionCall)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `KaFunctionSymbol`: the function (or constructor) a function call resolves to, valid in the
/// session that made it. Not compared, hashed or printed (each stops).
pub struct KaFunctionSymbolVal {
    pub session: u32,
    pub call: Rc<KaFnCall<PsiId>>,
}

impl HostValue for KaFunctionSymbolVal {
    fn class(&self) -> ClassRef {
        match self.call.callable_id {
            KaCallableId::Constructor { .. } => ClassRef::Host(HostClass::KaConstructorSymbol),
            _ => ClassRef::Host(HostClass::KaFunctionSymbol),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `KaVariableSignature<KaValueParameterSymbol>`: a value of `argumentMapping`, the parameter an
/// argument of the call `call` (its node) is mapped to. Not compared, hashed or printed.
pub struct KaVariableSignatureVal {
    pub session: u32,
    pub call: u32,
    pub param: KaParam,
}

impl HostValue for KaVariableSignatureVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::KaVariableSignature)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A `KaValueParameterSymbol` greenlight has no node of the file for: a parameter of a function
/// declared outside the file (`ident`: the call it is of, its node, and its index), or one whose
/// declaration is not known (`None`). `==` to a symbol of a node of the file is false for the
/// first, to one of the same call by index; any other comparison stops (`eval`'s `ka_equals`).
pub struct KaParamSymbolVal {
    pub session: u32,
    pub ident: Option<(u32, usize)>,
    pub name: String,
}

impl HostValue for KaParamSymbolVal {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::KaVariableSymbol)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The symbol of a parameter of the function of the call `call`.
fn param_symbol(session: u32, call: u32, p: &KaParam) -> Value {
    match p.ident {
        ParamIdent::Node(node) => Value::Host(Rc::new(KaSymbolVal { session, node, name: Some(p.name.clone()) })),
        ParamIdent::Elsewhere(i) => Value::Host(Rc::new(KaParamSymbolVal { session, ident: Some((call, i)), name: p.name.clone() })),
        ParamIdent::Unknown => Value::Host(Rc::new(KaParamSymbolVal { session, ident: None, name: p.name.clone() })),
    }
}

fn bad(h: &dyn Host, what: &str) -> Unwind {
    h.stop(Stop::unsupported(format!("{what} of an argument greenlight does not model")))
}

/// `analyze(element) { … }`: the block with a fresh session as its receiver; the session ends
/// however the block ends.
fn analyze(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    if !matches!(a.get(0), Some(Value::Psi(_))) {
        return Err(bad(h, "analyze"));
    }
    let id = h.session_enter();
    let r = h.invoke_with_receiver(&a.arg(1), Value::Host(Rc::new(KaSessionVal { id })), &[]);
    h.session_exit(id);
    r
}

/// `KtDeclarationWithReturnType.returnType`.
fn return_type(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(session) = h.session_current() else { return Err(h.stop(Stop::unsupported("returnType outside an analysis session"))) };
    let Value::Psi(p) = a.this() else { return Err(bad(h, "returnType")) };
    let Some(ty) = h.return_type(p) else { return Err(h.stop(Stop::unsupported("returnType with no type resolver (a rule run without types)"))) };
    Ok(Value::Host(Rc::new(KaTypeVal { session, ty })))
}

/// `KtDeclaration.returnType`: the deprecated overload, whose body (both pinned releases) casts
/// to `KtDeclarationWithReturnType` and calls the other. A declaration that is not one throws
/// `ClassCastException`, which fails detekt's run: a stop.
fn declaration_return_type(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let with = psic::by_name("KtDeclarationWithReturnType").map(ClassRef::Psi);
    let class = h.class_of(&this);
    if !matches!(this, Value::Psi(_)) || !with.is_some_and(|w| h.is_subclass(class, w)) {
        return Err(h.stop(Stop::exception("ClassCastException", format!("returnType of a KtDeclaration: {} cannot be cast to KtDeclarationWithReturnType", h.class_name(class)))));
    }
    return_type(h, a)
}

/// A symbol `KaSym` answers, made in `session`; `what` names the question for a stop.
fn symbol_value(h: &mut dyn Host, session: u32, s: KaSym, what: &str) -> Result<Value, Unwind> {
    match s {
        KaSym::Decl { node, name } => Ok(Value::Host(Rc::new(KaSymbolVal { session, node, name }))),
        KaSym::Throws(class, why) => Err(h.stop(Stop::exception(class, why))),
        KaSym::Unknown(why) => Err(h.stop(Stop::type_unknown(format!("{what} of {why}")))),
    }
}

/// `KtParameter.symbol`.
fn parameter_symbol(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(session) = h.session_current() else { return Err(h.stop(Stop::unsupported("symbol outside an analysis session"))) };
    let Value::Psi(p) = a.this() else { return Err(bad(h, "symbol")) };
    let Some(s) = h.parameter_symbol(p) else { return Err(h.stop(Stop::unsupported("symbol with no type resolver (a rule run without types)"))) };
    symbol_value(h, session, s, "symbol")
}

/// `KaNamedSymbol.name` of a symbol.
fn symbol_name(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let (session, name) = match (host_as::<KaSymbolVal>(&this), host_as::<KaParamSymbolVal>(&this)) {
        (Some(s), _) => (s.session, s.name.clone()),
        (_, Some(s)) => (s.session, Some(s.name.clone())),
        _ => return Err(bad(h, "name")),
    };
    if !h.session_live(session) {
        return Err(h.stop(Stop::unsupported("a symbol used after its analysis session ended")));
    }
    match name {
        Some(n) => Ok(Value::Host(Rc::new(NameValue { fq: false, s: n }))),
        None => Err(h.stop(Stop::type_unknown("name of a symbol whose name the probe does not show"))),
    }
}

/// `mainReference` (each overload, `KtSimpleNameExpression`, `KtReferenceExpression` and
/// `KtElement`, takes a simple name expression's `KtSimpleNameReference`: javap, both pinned
/// releases) of a name expression; any other element's is not modelled.
fn main_reference(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Value::Psi(p) = this else { return Err(bad(h, "mainReference")) };
    let class = h.class_of(&this);
    match psic::by_name("KtNameReferenceExpression") {
        Some(name_ref) if h.is_subclass(class, ClassRef::Psi(name_ref)) => Ok(Value::Host(Rc::new(KtReferenceVal { node: p }))),
        _ => Err(h.stop(Stop::type_unknown(format!("mainReference of a {} (only a name expression's is modelled)", h.class_name(class))))),
    }
}

/// `KtReference.resolveToSymbol()`: the symbol of the declaration the name resolves to. A name
/// greenlight cannot resolve for certain (where detekt may give `null`) stops here, so a rule's
/// `?: return` never runs on a guess.
fn resolve_to_symbol(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(session) = h.session_current() else { return Err(h.stop(Stop::unsupported("resolveToSymbol() outside an analysis session"))) };
    let this = a.this();
    let Some(r) = host_as::<KtReferenceVal>(&this) else { return Err(bad(h, "resolveToSymbol()")) };
    let node = r.node;
    let Some(s) = h.reference_symbol(node) else { return Err(h.stop(Stop::unsupported("resolveToSymbol() with no type resolver (a rule run without types)"))) };
    symbol_value(h, session, s, "resolveToSymbol()")
}

/// `KtElement.resolveToCall()` of a name expression: the call info of a variable access, where
/// greenlight resolves the name for certain. The probe (`PROBE-FINDINGS.md` section 11.10) shows
/// that wherever `resolveToSymbol()` of a name in a value position gives the symbol of a
/// parameter, a local `val` / `var` or a destructuring entry, `resolveToCall()` of it is a
/// `KaSuccessCallInfo` of a `KaVariableAccessCall` whose `symbol` is `==` to that one; so this
/// answers through the same resolver question (`Host::reference_symbol`). Anything else (a callee,
/// a type, a property, `it`, an unresolved name; where detekt gives `null`, a function call or an
/// error) stops at the call, so the rule reports nothing for the node.
///
/// Of a call expression, its callee name or the qualified expression it is the selector of: the
/// call info of a function call, where greenlight's resolver resolves the call for certain
/// (`Host::function_call`, `types::function_call`; `PROBE-FINDINGS.md` section 11.11). Anything
/// else stops the same way.
fn resolve_to_call(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(session) = h.session_current() else { return Err(h.stop(Stop::unsupported("resolveToCall() outside an analysis session"))) };
    let this = a.this();
    let Value::Psi(p) = this else { return Err(bad(h, "resolveToCall()")) };
    let class = h.class_of(&this);
    let is = |h: &dyn Host, c: &str| psic::by_name(c).is_some_and(|n| h.is_subclass(class, ClassRef::Psi(n)));
    let function = |h: &mut dyn Host, why: Option<String>| -> Result<Value, Unwind> {
        match h.function_call(p) {
            Some(Ok(c)) => Ok(Value::Host(Rc::new(KaCallInfoVal { session, element: p, call: CallOf::Function(Rc::new(c)) }))),
            Some(Err(w)) => Err(h.stop(Stop::type_unknown(format!("resolveToCall() of {}", why.unwrap_or(w))))),
            None => Err(h.stop(Stop::unsupported("resolveToCall() with no type resolver (a rule run without types)"))),
        }
    };
    if is(h, "KtCallExpression") || is(h, "KtQualifiedExpression") {
        return function(h, None);
    }
    if !is(h, "KtNameReferenceExpression") {
        return Err(h.stop(Stop::type_unknown(format!("resolveToCall() of a {} (only a name expression's variable access or a call's function call is answered)", h.class_name(class)))));
    }
    let Some(s) = h.reference_symbol(p) else { return Err(h.stop(Stop::unsupported("resolveToCall() with no type resolver (a rule run without types)"))) };
    match s {
        KaSym::Decl { node, name } => Ok(Value::Host(Rc::new(KaCallInfoVal { session, element: p, call: CallOf::VariableAccess { node, name } }))),
        KaSym::Throws(class, why) => Err(h.stop(Stop::exception(class, why))),
        // A name that is no variable access greenlight knows: a call's callee, maybe.
        KaSym::Unknown(why) => function(h, Some(why)),
    }
}

/// `KaCallInfo.successfulVariableAccessCall()`: `(this as? KaSuccessCallInfo)?.call as?
/// KaVariableAccessCall` (its body, javap, both pinned releases).
fn successful_variable_access_call(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Some(info) = host_as::<KaCallInfoVal>(&this) else { return Err(bad(h, "successfulVariableAccessCall()")) };
    if !h.session_live(info.session) {
        return Err(h.stop(Stop::unsupported("a KaCallInfo used after its analysis session ended")));
    }
    match &info.call {
        CallOf::VariableAccess { node, name } => Ok(Value::Host(Rc::new(KaVariableAccessCallVal { session: info.session, node: *node, name: name.clone() }))),
        // A function call's info, successful or not, holds no variable access.
        CallOf::Function(_) => Ok(Value::Null),
    }
}

/// `KaCallInfo.singleFunctionCallOrNull()`: `calls.singleOrNull { it is KaFunctionCall }` (its
/// body, javap, both pinned releases). A variable access's info holds no function call: `null`.
fn single_function_call(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Some(info) = host_as::<KaCallInfoVal>(&this) else { return Err(bad(h, "singleFunctionCallOrNull()")) };
    if !h.session_live(info.session) {
        return Err(h.stop(Stop::unsupported("a KaCallInfo used after its analysis session ended")));
    }
    match &info.call {
        CallOf::VariableAccess { .. } => Ok(Value::Null),
        CallOf::Function(c) => Ok(Value::Host(Rc::new(KaFunctionCallVal { session: info.session, call: c.clone() }))),
    }
}

/// A function call of `this`, in a session still open.
fn live_call(h: &dyn Host, this: &Value, what: &str) -> Result<(u32, Rc<KaFnCall<PsiId>>), Unwind> {
    let Some(c) = host_as::<KaFunctionCallVal>(this) else { return Err(bad(h, what)) };
    if !h.session_live(c.session) {
        return Err(h.stop(Stop::unsupported("a KaFunctionCall used after its analysis session ended")));
    }
    Ok((c.session, c.call.clone()))
}

/// `KaFunctionCall.argumentMapping` (deprecated: `valueArgumentMapping`, which its body returns)
/// and `valueArgumentMapping`: each argument expression to the signature of its parameter, in
/// the order of the arguments (`PROBE-FINDINGS.md` section 11.11). A read-only map.
fn argument_mapping(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (session, call) = live_call(h, &a.this(), "argumentMapping")?;
    let pairs = call.mapping.iter().map(|(e, p)| (Value::Psi(*e), Value::Host(Rc::new(KaVariableSignatureVal { session, call: call.call, param: p.clone() })) as Value)).collect();
    MapVal::of(h, pairs, true)
}

/// `KaCallableMemberCall.symbol` of a function call: its function or constructor's symbol.
fn function_call_symbol(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (session, call) = live_call(h, &a.this(), "symbol")?;
    Ok(Value::Host(Rc::new(KaFunctionSymbolVal { session, call })))
}

/// `KaFunctionSymbol.valueParameters`: the symbols of its parameters, in order. Where the
/// candidates the resolver keeps do not agree on them, unknown.
fn value_parameters(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Some(s) = host_as::<KaFunctionSymbolVal>(&this) else { return Err(bad(h, "valueParameters")) };
    if !h.session_live(s.session) {
        return Err(h.stop(Stop::unsupported("a KaFunctionSymbol used after its analysis session ended")));
    }
    let Some(params) = &s.call.params else { return Err(h.stop(Stop::type_unknown("valueParameters of a function the resolver's candidates do not agree on"))) };
    let items = params.iter().map(|p| param_symbol(s.session, s.call.call, p)).collect();
    Ok(Value::list(items))
}

/// `KaCallableSymbol.callableId` of a function symbol: `CallableId` for a top-level or member
/// function, `null` for a constructor or local function, and `TypeUnknown` where candidates
/// disagree or the package is not certain.
fn callable_id(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Some(s) = host_as::<KaFunctionSymbolVal>(&this) else { return Err(bad(h, "callableId")) };
    if !h.session_live(s.session) {
        return Err(h.stop(Stop::unsupported("a KaFunctionSymbol used after its analysis session ended")));
    }
    match &s.call.callable_id {
        KaCallableId::Id { pkg, class_name, callable_name } => Ok(Value::Host(Rc::new(CallableIdVal {
            pkg: pkg.clone(),
            class_name: class_name.clone(),
            callable_name: callable_name.clone(),
        }))),
        KaCallableId::Constructor { .. } | KaCallableId::None => Ok(Value::Null),
        KaCallableId::Unknown => Err(h.stop(Stop::type_unknown("callableId of a function whose package or owner greenlight does not know for certain"))),
    }
}

fn containing_class_id(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Some(s) = host_as::<KaFunctionSymbolVal>(&this) else { return Err(bad(h, "containingClassId")) };
    if !h.session_live(s.session) {
        return Err(h.stop(Stop::unsupported("a KaConstructorSymbol used after its analysis session ended")));
    }
    let KaCallableId::Constructor { pkg, rel } = &s.call.callable_id else { return Err(bad(h, "containingClassId")) };
    Ok(Value::Host(Rc::new(ClassIdVal { pkg: pkg.clone(), rel: rel.clone() })))
}

fn class_package(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Some(id) = host_as::<ClassIdVal>(&this) else { return Err(bad(h, "packageFqName")) };
    let fq = if a.data == 0 { id.pkg.clone() } else { id.dotted() };
    Ok(Value::Host(Rc::new(NameValue { fq: true, s: fq })))
}

/// `CallableId.packageName` (0), `className` (1), `callableName` (2), `classId` (3),
/// `asSingleFqName()` (4).
fn callable_id_member(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Some(c) = host_as::<CallableIdVal>(&this) else { return Err(bad(h, "a CallableId member")) };
    Ok(match a.data {
        0 => Value::Host(Rc::new(NameValue { fq: true, s: c.pkg.clone() })),
        1 => match &c.class_name {
            Some(n) => Value::Host(Rc::new(NameValue { fq: true, s: n.clone() })),
            None => Value::Null,
        },
        2 => Value::Host(Rc::new(NameValue { fq: false, s: c.callable_name.clone() })),
        3 => match &c.class_name {
            Some(rel) => Value::Host(Rc::new(ClassIdVal { pkg: c.pkg.clone(), rel: rel.clone() })),
            None => Value::Null,
        },
        _ => {
            let mut s = String::new();
            if !c.pkg.is_empty() {
                s.push_str(&c.pkg);
                s.push('.');
            }
            if let Some(cn) = &c.class_name {
                s.push_str(cn);
                s.push('.');
            }
            s.push_str(&c.callable_name);
            Value::Host(Rc::new(NameValue { fq: true, s }))
        }
    })
}

/// `KaVariableSignature.name` (0) and `symbol` (1) of a mapped argument's signature.
fn signature_member(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Some(s) = host_as::<KaVariableSignatureVal>(&this) else { return Err(bad(h, "a KaVariableSignature member")) };
    if !h.session_live(s.session) {
        return Err(h.stop(Stop::unsupported("a KaVariableSignature used after its analysis session ended")));
    }
    Ok(match a.data {
        0 => Value::Host(Rc::new(NameValue { fq: false, s: s.param.name.clone() })),
        _ => param_symbol(s.session, s.call, &s.param),
    })
}

/// `KaCallableMemberCall.symbol` (`partiallyAppliedSymbol.signature.symbol`) of a variable access:
/// the symbol of the declaration accessed, the same one `resolveToSymbol()` gives.
fn call_symbol(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Some(c) = host_as::<KaVariableAccessCallVal>(&this) else { return Err(bad(h, "symbol")) };
    if !h.session_live(c.session) {
        return Err(h.stop(Stop::unsupported("a KaVariableAccessCall used after its analysis session ended")));
    }
    Ok(Value::Host(Rc::new(KaSymbolVal { session: c.session, node: c.node, name: c.name.clone() })))
}

/// The class a row of the subset gives, for lowering's static types (`None`: not a host class).
pub fn row_class(name: &str) -> Option<ClassRef> {
    Some(ClassRef::Host(match name {
        "resolveToCall" => HostClass::KaCallInfo,
        "successfulVariableAccessCall" => HostClass::KaVariableAccessCall,
        "singleFunctionCallOrNull" => HostClass::KaFunctionCall,
        _ => return None,
    }))
}

const PREDICATES: [&str; 6] =["isBooleanType", "isStringType", "isIntType", "isUnitType", "isMarkedNullable", "isClassType"];

/// The predicates on `KaType` (`data`: the index in `PREDICATES`).
fn predicate(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let Some(t) = (match &this {
        Value::Host(v) => v.as_any().downcast_ref::<KaTypeVal>(),
        _ => None,
    }) else {
        return Err(bad(h, PREDICATES[a.data as usize]));
    };
    if !h.session_live(t.session) {
        return Err(h.stop(Stop::unsupported("a KaType used after its analysis session ended")));
    }
    let id = match a.data {
        5 => match a.get(0) {
            Some(Value::Host(v)) => match v.as_any().downcast_ref::<ClassIdVal>() {
                Some(c) => Some(c),
                None => return Err(bad(h, "isClassType")),
            },
            _ => return Err(bad(h, "isClassType")),
        },
        _ => None,
    };
    let unknown = |h: &dyn Host, why: &str| h.stop(Stop::type_unknown(format!("{} of {why}", PREDICATES[a.data as usize])));
    let answer = match &t.ty {
        KaTy::Unknown(why) => return Err(unknown(h, why)),
        // A type parameter type has no class: every class question is false.
        KaTy::Param { nullable } => a.data == 4 && *nullable,
        KaTy::Class { fq, nullable, origin, fun } => {
            let certain = *origin != TyOrigin::Inferred;
            let builtin = |name: &str| **fq == *name;
            match a.data {
                0 => builtin("kotlin.Boolean"),
                1..=3 if *fun => false,
                1 | 2 | 3 if !certain => return Err(unknown(h, "an inferred type")),
                1 => builtin("kotlin.String"),
                2 => builtin("kotlin.Int"),
                3 => builtin("kotlin.Unit"),
                4 if !certain => return Err(unknown(h, "an inferred type")),
                4 => *nullable,
                _ => {
                    let id = id.ok_or_else(|| bad(h, "isClassType"))?;
                    let dotted = id.dotted();
                    if id.is_boolean() {
                        **fq == *dotted
                    } else if !certain {
                        return Err(unknown(h, "an inferred type"));
                    } else if **fq != *dotted {
                        false
                    } else {
                        // The same dotted name: the same class only if the package is the same.
                        match h.package_of(fq) {
                            Some(p) => p == id.pkg,
                            None => return Err(unknown(h, "a class whose package greenlight does not know")),
                        }
                    }
                }
            }
        }
    };
    Ok(Value::Bool(answer))
}

fn name_arg(v: Option<&Value>, fq: bool) -> Option<String> {
    match v {
        Some(Value::Host(h)) => h.as_any().downcast_ref::<crate::rulesrc::psi::names::NameValue>().filter(|n| n.fq == fq).map(|n| n.s.clone()),
        _ => None,
    }
}

fn str_arg(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::Str(s)) => s.as_str().map(str::to_string),
        _ => None,
    }
}

/// `ClassId(FqName, Name)` (0), `ClassId.topLevel(FqName)` (1), `ClassId.fromString(String)` (2).
fn class_id(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let v = match a.data {
        0 => match (name_arg(a.get(0), true), name_arg(a.get(1), false)) {
            (Some(pkg), Some(rel)) => ClassIdVal { pkg, rel },
            _ => return Err(bad(h, "ClassId(…)")),
        },
        1 => match name_arg(a.get(0), true) {
            Some(fq) => ClassIdVal::top_level(&fq),
            None => return Err(bad(h, "ClassId.topLevel")),
        },
        _ => match str_arg(a.get(0)) {
            Some(s) => ClassIdVal::from_string(&s),
            None => return Err(bad(h, "ClassId.fromString")),
        },
    };
    Ok(Value::Host(Rc::new(v)))
}

fn row(owner: Owner, name: &'static str, kind: MemberKind, arity: u8, f: crate::rulesrc::allow::BuiltinFn, data: u32, doc: &'static str) -> Row {
    Row {
        source: Source::Detekt,
        owner,
        name,
        kind,
        arity: Arity::exactly(arity),
        params: &[],
        extension: false,
        import: None,
        gens: Gens::Only(ApiGen::V2),
        status: RowStatus::Verified,
        evidence: Evidence::Probe,
        inline: false,
        f,
        data,
        doc,
        implicit: None,
    }
}

pub fn register(t: &mut Table) {
    use MemberKind::*;
    let host = |c: HostClass| Owner::Class(ClassRef::Host(c));
    t.add(Row {
        params: &["useSiteElement", "action"],
        import: Some(ANALYSIS_PKG),
        inline: true,
        ..row(Owner::TopLevel(ANALYSIS_PKG), "analyze", Function, 2, analyze, 0, "analyze(element) { … }: the block with an analysis session as its receiver (typed probe); only in a rule that implements RequiresAnalysisApi")
    });
    if let Some(decl) = psic::by_name("KtDeclarationWithReturnType") {
        t.add(Row { implicit: Some(HostClass::KaSession), ..row(Owner::Class(ClassRef::Psi(decl)), "returnType", Property, 0, return_type, 0, "the declared type: written, a literal's, or inferred where greenlight's resolver infers it; any other is unknown (the rule reports nothing for the node)") });
    }
    // After the row above: `implicit_member` takes the first that fits, so a receiver that is
    // statically a `KtDeclarationWithReturnType` binds to it, and only a wider one to this.
    if let Some(decl) = psic::by_name("KtDeclaration") {
        t.add(Row { implicit: Some(HostClass::KaSession), ..row(Owner::Class(ClassRef::Psi(decl)), "returnType", Property, 0, declaration_return_type, 0, "the deprecated KtDeclaration overload: casts to KtDeclarationWithReturnType (javap, both pinned releases), then as that row; any other declaration throws ClassCastException (a stop)") });
    }
    // `KaSymbolProvider` (javap, alpha.5 and alpha.7) declares a `symbol` per declaration class:
    // only `KtParameter`'s has a row, so a receiver statically wider (a `KtDeclaration`) or of
    // another class is refused, as Kotlin would bind it to another overload.
    if let Some(param) = psic::by_name("KtParameter") {
        t.add(Row { implicit: Some(HostClass::KaSession), ..row(Owner::Class(ClassRef::Psi(param)), "symbol", Property, 0, parameter_symbol, 0, "the parameter's own symbol (a value parameter's, a for or catch variable's, a context parameter's): == only to a symbol of the same parameter; a function type's parameter throws (a stop); in a script, unknown (the rule reports nothing for the node)") });
    }
    t.add(row(host(HostClass::KaVariableSymbol), "name", Property, 0, symbol_name, 0, "as written without backticks; a lambda's `_` is `<unused var>`, a destructuring lambda or for parameter `<destruct>`; any other unnamed one is unknown"));
    t.add(Row { implicit: Some(HostClass::KaSession), ..row(host(HostClass::KtReference), "resolveToSymbol", Method, 0, resolve_to_symbol, 0, "a parameter, local val / var or destructuring entry of the file a name in a value position resolves to (Kotlin's scopes: the innermost wins); anything else, a null included, is unknown (the rule reports nothing for the node)") });
    if let Some(element) = psic::by_name("KtElement") {
        t.add(Row { extension: true, import: Some(REFERENCES_PKG), ..row(Owner::Class(ClassRef::Psi(element)), "mainReference", Property, 0, main_reference, 0, "a name expression's KtSimpleNameReference (every overload, javap); another element's is unknown") });
        // `KaResolver.resolveToCall(KtElement): KaCallInfo?` (javap, alpha.5 and alpha.7).
        t.add(Row { implicit: Some(HostClass::KaSession), ..row(Owner::Class(ClassRef::Psi(element)), "resolveToCall", Method, 0, resolve_to_call, 0, "a name expression's variable access, where the name resolves to a parameter, local val / var or destructuring entry of the file (as resolveToSymbol()); anything else, a null included, is unknown (the rule reports nothing for the node)") });
    }
    // Top-level extensions of `org.jetbrains.kotlin.analysis.api.resolution` (`KaCallInfoKt`,
    // `KaCallKt`): seen only where the file imports them, as Kotlin does (`session_member`).
    t.add(Row { extension: true, import: Some(RESOLUTION_PKG), ..row(host(HostClass::KaCallInfo), "successfulVariableAccessCall", Method, 0, successful_variable_access_call, 0, "the variable access a call info of resolveToCall() holds") });
    t.add(Row { extension: true, import: Some(RESOLUTION_PKG), ..row(host(HostClass::KaVariableAccessCall), "symbol", Property, 0, call_symbol, 0, "the accessed declaration's symbol: == to its resolveToSymbol() and, for a parameter, to its KtParameter.symbol") });
    // A function call (issue 183, part B; `PROBE-FINDINGS.md` section 11.11).
    t.add(Row { extension: true, import: Some(RESOLUTION_PKG), ..row(host(HostClass::KaCallInfo), "singleFunctionCallOrNull", Method, 0, single_function_call, 0, "the function call of a call info of resolveToCall() of a call (null for a variable access's)") });
    t.add(Row { extension: true, import: Some(RESOLUTION_PKG), ..row(host(HostClass::KaFunctionCall), "symbol", Property, 0, function_call_symbol, 0, "the called function's or constructor's symbol (no name: not a KaNamedSymbol)") });
    let mapping_doc = "each argument expression (after `name =` and `*`; parentheses and a label kept; a trailing lambda last) to its parameter's signature, in the order written; a default is not in it";
    t.add(row(host(HostClass::KaFunctionCall), "argumentMapping", Property, 0, argument_mapping, 0, mapping_doc));
    t.add(row(host(HostClass::KaFunctionCall), "valueArgumentMapping", Property, 0, argument_mapping, 0, mapping_doc));
    t.add(row(host(HostClass::KaFunctionSymbol), "valueParameters", Property, 0, value_parameters, 0, "the parameters' symbols, in order: == to KtParameter.symbol of a parameter of the file; one of a library's or another file's function is == to none of the file's"));
    t.add(row(host(HostClass::KaFunctionSymbol), "callableId", Property, 0, callable_id, 0, "the called function's CallableId (null for a constructor or local function; unknown where candidates disagree or the package is not certain)"));
    t.add(row(host(HostClass::KaConstructorSymbol), "containingClassId", Property, 0, containing_class_id, 0, "the class declaring the resolved constructor"));
    t.add(row(host(HostClass::ClassId), "packageFqName", Property, 0, class_package, 0, "the class package as an FqName"));
    t.add(row(host(HostClass::ClassId), "asSingleFqName", Method, 0, class_package, 1, "the class dotted FqName"));
    t.add(row(host(HostClass::CallableId), "packageName", Property, 0, callable_id_member, 0, "the callable's package FqName (empty for the root package)"));
    t.add(row(host(HostClass::CallableId), "className", Property, 0, callable_id_member, 1, "the enclosing class's relative FqName, or null for a top-level callable"));
    t.add(row(host(HostClass::CallableId), "callableName", Property, 0, callable_id_member, 2, "the callable's Name"));
    t.add(row(host(HostClass::CallableId), "classId", Property, 0, callable_id_member, 3, "the enclosing class's ClassId, or null for a top-level callable"));
    t.add(row(host(HostClass::CallableId), "asSingleFqName", Method, 0, callable_id_member, 4, "the callable's dotted FqName"));
    t.add(row(host(HostClass::KaVariableSignature), "name", Property, 0, signature_member, 0, "the parameter's name, as declared"));
    t.add(row(host(HostClass::KaVariableSignature), "symbol", Property, 0, signature_member, 1, "the parameter's symbol, as valueParameters gives it"));
    let docs = [
        "kotlin.Boolean (aliases expanded, nullable or not); false for java.lang.Boolean, a platform Boolean!, a type parameter or a function type",
        "kotlin.String; an inferred type is not answered",
        "kotlin.Int; an inferred type is not answered",
        "kotlin.Unit; an inferred type is not answered",
        "`?` written (an alias's kept); an inferred type is not answered",
    ];
    for (i, doc) in docs.into_iter().enumerate() {
        t.add(Row { implicit: Some(HostClass::KaSession), ..row(host(HostClass::KaType), PREDICATES[i], Property, 0, predicate, i as u32, doc) });
    }
    t.add(Row { implicit: Some(HostClass::KaSession), params: &["classId"], ..row(host(HostClass::KaType), "isClassType", Method, 1, predicate, 5, "the type's class is the ClassId's (nullability ignored; a function type's class is kotlin/FunctionN or kotlin/coroutines/SuspendFunctionN); for an inferred type only kotlin/Boolean and java/lang/Boolean are answered") });
    t.add(row(host(HostClass::ClassId), "ClassId", Constructor, 2, class_id, 0, "ClassId(packageFqName, topLevelName): the name is not validated (`Map.Entry` names a nested class)"));
    t.add(row(host(HostClass::ClassId), "topLevel", Static, 1, class_id, 1, "ClassId.topLevel(FqName): split at the last dot"));
    t.add(row(host(HostClass::ClassId), "fromString", Static, 1, class_id, 2, "ClassId.fromString(\"kotlin/Boolean\"): the package before the last `/`"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_ids_from_their_three_forms_are_equal() {
        let a = ClassIdVal { pkg: "kotlin".into(), rel: "Boolean".into() };
        assert_eq!(ClassIdVal::top_level("kotlin.Boolean"), a);
        assert_eq!(ClassIdVal::from_string("kotlin/Boolean"), a);
        assert_eq!(ClassIdVal::from_string("kotlin/collections/Map.Entry"), ClassIdVal { pkg: "kotlin.collections".into(), rel: "Map.Entry".into() });
        assert_eq!(ClassIdVal::top_level("Top"), ClassIdVal { pkg: String::new(), rel: "Top".into() });
        assert_eq!(a.host_hash(), ClassIdVal::from_string("kotlin/Boolean").host_hash());
        assert!(a.is_boolean() && ClassIdVal::from_string("java/lang/Boolean").is_boolean());
    }

    #[test]
    fn the_session_names_are_sorted_and_hold_the_supported_rows() {
        assert!(KA_SESSION_NAMES.windows(2).all(|w| w[0] < w[1]));
        for n in ["returnType", "isBooleanType", "isClassType", "isMarkedNullable", "isStringType", "isIntType", "isUnitType", "expressionType", "symbol"] {
            assert!(is_session_name(n), "{n}");
        }
        assert!(!is_session_name("name"));
    }
}
