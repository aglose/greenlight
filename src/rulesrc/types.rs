//! What a typed source rule (`RequiresAnalysisApi`, `detekt/analysis.rs`) is told about a
//! declaration's type: `KtDeclarationWithReturnType.returnType` as greenlight's resolver
//! (`crate::sem`) can answer it **for certain**, and nothing else.
//!
//! The answer is a [`KaTy`]. `Unknown` is every case the resolver cannot settle exactly as the
//! compiler would: an inferred type it does not infer, a platform (flexible) type, an unresolved
//! name, an untyped lambda or setter parameter, a declaration kind not modelled here. The
//! predicates (`analysis.rs`) turn `Unknown` into a `TypeUnknown` stop, and the rule reports
//! nothing for that node (`run.rs`), so an unknown type is never a guess.
//!
//! Which answers each origin may give (`TyOrigin`, `PROBE-FINDINGS.md` section 11):
//!
//! - `Written`: a type in the source (`val x: Boolean`, `fun f(): Int`, a typed parameter), and
//!   the `Unit` of a function with a block body or no body and no type;
//! - `Literal`: the type of a literal initialiser (`= true`, `= 3`, `= 3_000_000_000` is a `Long`,
//!   `= "s"`, `= 'c'`, `= null` is `Nothing?`);
//! - `Inferred`: what the resolver infers for another initialiser, a getter's or a function's
//!   expression. Only the class is trusted (`isBooleanType` and `isClassType` of
//!   `kotlin/Boolean` / `java/lang/Boolean`, which BooleanPropertyNaming's port already relies
//!   on); the other questions about an inferred type stop.

use crate::kotlin::{Soft, K};
use crate::rules::psi;
use crate::sem::ty::{is_fn_class, Null, Ty};
use crate::sem::Sem;
use std::sync::Arc;

/// Where a type came from (which questions about it greenlight answers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TyOrigin {
    Written,
    Literal,
    Inferred,
}

/// A declaration's type, as far as greenlight can tell it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KaTy {
    /// A class type: `fq` the Kotlin name with dots (`kotlin.Boolean`, `java.lang.Boolean`,
    /// `kotlin.collections.Map.Entry`); `fun` a function type (`kotlin.Function1`, a suspend one).
    Class { fq: Arc<str>, nullable: bool, origin: TyOrigin, fun: bool },
    /// A type parameter (`T`, `T?`), as written.
    Param { nullable: bool },
    /// Not known for certain: why.
    Unknown(String),
}

impl KaTy {
    fn unknown(why: &str) -> KaTy {
        KaTy::Unknown(why.to_string())
    }
}

/// What a symbol (`KtParameter.symbol`, `mainReference.resolveToSymbol()`) stands for, as far as
/// greenlight can tell (`PROBE-FINDINGS.md` section 11.9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KaSym {
    /// The declaration node `node` of the file (a parameter, a local variable, a destructuring
    /// entry): two symbols are `==` exactly when they stand for the same node. `name`: the
    /// symbol's `name` where the probe shows what it is (`<unused var>` for a lambda's `_`).
    Decl { node: u32, name: Option<String> },
    /// detekt throws: the exception's class and what it is about.
    Throws(&'static str, String),
    /// Not known for certain (a `null` detekt may give included): why.
    Unknown(String),
}

impl KaSym {
    fn unknown(why: &str) -> KaSym {
        KaSym::Unknown(why.to_string())
    }
}

/// A parameter of the function a call resolves to (a `KaValueParameterSymbol`: an element of the
/// function symbol's `valueParameters`, or the `symbol` of a `KaVariableSignature` of
/// `argumentMapping`): its name, and how far greenlight knows which declaration it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KaParam {
    /// `name.asString()`: as declared, without backticks.
    pub name: String,
    pub ident: ParamIdent,
}

/// Which declaration a [`KaParam`] stands for (`PROBE-FINDINGS.md` section 11.11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamIdent {
    /// The parameter node of the file: its symbol is `==` exactly to that node's
    /// `KtParameter.symbol` (and to every other symbol of the node).
    Node(u32),
    /// The parameter at this index of a function declared outside the file (a library's, another
    /// file's of the project): `==` to no symbol of a declaration of the file, and to another
    /// such only within the same call (the same function), by index.
    Elsewhere(usize),
    /// Not known: the resolver keeps candidates that are different declarations (all of them
    /// agree on the names), or a declaration it cannot find the node of (a local function).
    Unknown,
}

/// `CallableId` of a called function (`KaCallableSymbol.callableId`), as far as greenlight can
/// tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KaCallableId {
    /// A top-level or member function's `CallableId`: `pkg` (dotted, `""` for the root package),
    /// `class_name` (relative to `pkg`, e.g. `"C"` or `"Outer.Inner"`, `None` for top-level), and
    /// `callable_name` (the function's simple name).
    Id { pkg: String, class_name: Option<String>, callable_name: String },
    /// A constructor has no callable ID. Keep its owner for KaConstructorSymbol.containingClassId.
    Constructor { pkg: String, rel: String },
    /// Definitely `null` in Kotlin (local functions, members of local/anonymous
    /// classes).
    None,
    /// Not known for certain (e.g. candidates disagree on package/owner, or the owner class's
    /// package is not known): reading `callableId` stops `TypeUnknown`.
    Unknown,
}

/// A function call `resolveToCall()` gives (a `KaFunctionCall` that `singleFunctionCallOrNull()`
/// returns), as far as greenlight answers it. `K` is how an argument expression is named: a node
/// of greenlight's tree here, a PSI element for the evaluator (`Host::function_call`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KaFnCall<K> {
    /// The call expression node (what [`ParamIdent::Elsewhere`] compares within).
    pub call: u32,
    /// `symbol.valueParameters`, in order; `None` where the candidates do not agree on them.
    pub params: Option<Vec<KaParam>>,
    /// `symbol.callableId`: the called function's `CallableId`.
    pub callable_id: KaCallableId,
    /// `argumentMapping` (`valueArgumentMapping`) in its order: the arguments as written, a
    /// trailing lambda last; each argument's expression (`getArgumentExpression()`: after `name =`
    /// and `*`, parentheses and a label kept) and its parameter. A default is not in it.
    pub mapping: Vec<(K, KaParam)>,
}

/// What `resolveToCall()` of a call gives, as far as greenlight can tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KaCall {
    Function(KaFnCall<u32>),
    /// Not known for certain (a `null`, an error or a variable access detekt may give
    /// included): why.
    Unknown(String),
}

/// The resolver typed source rules ask. `Sem` in a run; a table in tests.
pub trait Types {
    /// `returnType` of the declaration node `k` of the file (greenlight's tree).
    fn return_type(&mut self, k: u32) -> KaTy;
    /// The package of the class `fq` (dotted), where the resolver knows the class: `kotlin` for
    /// `kotlin.Boolean`, `kotlin.collections` for `kotlin.collections.Map.Entry`.
    fn package_of(&mut self, fq: &str) -> Option<String>;
    /// `KtParameter.symbol` of the parameter node `k` of the file.
    fn parameter_symbol(&mut self, k: u32) -> KaSym;
    /// `mainReference.resolveToSymbol()` of the name expression node `k` of the file. Never a
    /// `null`: a name greenlight cannot resolve for certain is `Unknown`.
    fn reference_symbol(&mut self, k: u32) -> KaSym;
    /// `resolveToCall()` of the node `k` of the file (a call expression, its callee name, or a
    /// qualified expression whose selector is a call), where it is a function call.
    fn function_call(&mut self, k: u32) -> KaCall;
}

/// The packages of the classes whose package is certain without the libraries.
const KNOWN_PACKAGES: &[(&str, &str)] = &[("kotlin.collections.Map.Entry", "kotlin.collections"), ("kotlin.collections.MutableMap.MutableEntry", "kotlin.collections")];

/// A package of a top-level class `fq` of one of the packages the Kotlin and Java runtimes define
/// (`kotlin.Boolean`, `java.lang.Boolean`, `kotlin.collections.List`): the name before the class.
fn runtime_package(fq: &str) -> Option<String> {
    const PKGS: &[&str] = &["kotlin", "kotlin.collections", "kotlin.text", "kotlin.ranges", "kotlin.sequences", "kotlin.coroutines", "kotlin.reflect", "java.lang", "java.util"];
    let (pkg, name) = fq.rsplit_once('.')?;
    (PKGS.contains(&pkg) && name.starts_with(|c: char| c.is_ascii_uppercase())).then(|| pkg.to_string())
}

impl Types for Sem<'_> {
    fn return_type(&mut self, k: u32) -> KaTy {
        let f = self.f;
        match f.tree.k(k) {
            K::ValueParameter => parameter_type(self, k),
            K::Property => property_type(self, k),
            K::Fun => function_type(self, k),
            _ => KaTy::unknown("the type of a declaration other than a property, a parameter or a named function"),
        }
    }

    fn package_of(&mut self, fq: &str) -> Option<String> {
        if let Some(&(_, p)) = KNOWN_PACKAGES.iter().find(|(c, _)| *c == fq) {
            return Some(p.to_string());
        }
        if let Some(p) = runtime_package(fq) {
            return Some(p);
        }
        // The longest prefix that is no class: a nested class's outer classes are classes.
        let mut cut = fq;
        let mut pkg = None;
        while let Some((p, _)) = cut.rsplit_once('.') {
            if self.class(p).is_some() {
                cut = p;
                continue;
            }
            pkg = Some(p.to_string());
            break;
        }
        pkg.filter(|_| self.class(fq).is_some())
    }

    fn parameter_symbol(&mut self, k: u32) -> KaSym {
        parameter_symbol(self.f, k)
    }

    fn reference_symbol(&mut self, k: u32) -> KaSym {
        reference_symbol(self, k)
    }

    fn function_call(&mut self, k: u32) -> KaCall {
        function_call(self, k)
    }
}

/// The kinds of parameter whose `symbol` the probe proves (`typed2-symbol-explore`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ParamOwner {
    /// A named or anonymous function's.
    Fun,
    /// A primary constructor's, without `val` / `var`.
    Constructor,
    /// A primary constructor's `val` / `var`: also a property, which a name in the class resolves to.
    ConstructorProperty,
    Secondary,
    Lambda,
    Setter,
    For,
    Catch,
    Context,
    /// A function type's `(x: Int) -> Unit`: detekt throws.
    FunctionType,
}

fn param_owner(f: &crate::kotlin::KtFile, p: u32) -> Option<ParamOwner> {
    if f.tree.k(p) != K::ValueParameter {
        return None;
    }
    let parent = f.tree.parent_of(p)?;
    Some(match f.tree.k(parent) {
        K::For => ParamOwner::For,
        K::ContextReceiverList => ParamOwner::Context,
        K::ValueParameterList => match f.tree.k(f.tree.parent_of(parent)?) {
            K::Fun => ParamOwner::Fun,
            K::PrimaryConstructor if f.own_token(p, crate::kotlin::T::Val).is_some() || f.own_token(p, crate::kotlin::T::Var).is_some() => ParamOwner::ConstructorProperty,
            K::PrimaryConstructor => ParamOwner::Constructor,
            K::SecondaryConstructor => ParamOwner::Secondary,
            K::FunctionLiteral => ParamOwner::Lambda,
            K::PropertyAccessor => ParamOwner::Setter,
            K::Catch => ParamOwner::Catch,
            K::FunctionType => ParamOwner::FunctionType,
            _ => return None,
        },
        _ => return None,
    })
}

/// `KtParameter.symbol`, as the probe shows it for each kind of parameter: a symbol of the
/// parameter itself (a value parameter's, a local variable's for `for` and `catch`, a context
/// parameter's), named as written without backticks; a lambda's `_` is `<unused var>`, a
/// destructuring lambda or loop parameter `<destruct>`. A function type's parameter throws.
fn parameter_symbol(f: &crate::kotlin::KtFile, p: u32) -> KaSym {
    if f.tree.ancestor(p, &[K::Script]).is_some() {
        return KaSym::unknown("a parameter in a script");
    }
    let Some(owner) = param_owner(f, p) else { return KaSym::unknown("a parameter of this kind of declaration") };
    if owner == ParamOwner::FunctionType {
        return KaSym::Throws("KotlinIllegalArgumentExceptionWithAttachments", "symbol of a function type's parameter".into());
    }
    let name = match f.name(p) {
        Some(b"_") if owner == ParamOwner::Lambda => Some("<unused var>".to_string()),
        Some(b"_") => None,
        Some(n) => Some(String::from_utf8_lossy(n).into_owned()),
        None if f.tree.child(p, K::DestructuringDeclaration).is_some() && matches!(owner, ParamOwner::Lambda | ParamOwner::For) => Some("<destruct>".to_string()),
        None => None,
    };
    KaSym::Decl { node: p, name }
}

/// Whether the name expression `e` stands where the probe shows `mainReference.resolveToSymbol()`
/// resolving it as a value (11.9), and `resolveToCall()` giving a variable access whose `symbol`
/// is `==` to that one (11.10): a call argument, an operand (of a binary operator, of `!!`, of a
/// prefix `-`, `+` or `!`, of `as` / `as?`), a qualified expression's receiver, an indexed value
/// and an index, an initializer, a condition (of `if`, `while`, a `when` entry), a `when`
/// subject, a `for` range, a string template's entry, a returned or thrown value, a default
/// value, a statement. Not a callee, a selector, a named argument's label, a type, a callable
/// reference, a label, `this`, or the operand of `++` / `--`.
fn value_position(f: &crate::kotlin::KtFile, e: u32) -> bool {
    let Some(parent) = f.tree.parent_of(e) else { return false };
    match f.tree.k(parent) {
        K::ValueArgument | K::Binary | K::Property | K::DestructuringDeclaration | K::IsExpr | K::Return | K::ValueParameter | K::Block | K::Condition | K::Then | K::Else | K::Fun | K::Parenthesized => true,
        K::ShortTemplateEntry | K::LongTemplateEntry | K::Indices | K::LoopRange | K::WhenConditionExpr | K::WhenConditionInRange | K::Throw => true,
        K::DotQualified | K::SafeQualified | K::BinaryWithType | K::ArrayAccess | K::When => f.tree.first_child(parent) == Some(e),
        K::Postfix => f.op_text(parent) == b"!!",
        K::Prefix => matches!(f.op_text(parent), b"-" | b"+" | b"!"),
        _ => false,
    }
}

/// Whether the name expression `e` is what an assignment (`=`, `+=`, ...) assigns to.
fn assigned(f: &crate::kotlin::KtFile, e: u32) -> bool {
    f.tree.parent_of(e).is_some_and(|p| f.tree.k(p) == K::Binary && f.tree.first_child(p) == Some(e) && matches!(f.op_text(p), b"=" | b"+=" | b"-=" | b"*=" | b"/=" | b"%="))
}

/// `mainReference.resolveToSymbol()` of the name expression `e`, from the declaration the
/// resolver finds for it (`Sem::resolve_value`, which follows Kotlin's scopes: the innermost
/// declaration of the name wins, whatever else is called the same). Answered only for a
/// declaration of the file the probe proves: a parameter (`symbol` as `parameter_symbol`), a
/// local `val` / `var`, a `when` subject, a destructuring entry, and a primary constructor's
/// plain parameter seen from an initializer. A property (a constructor's `val` / `var` included),
/// a function, a class, `it`, `this`, a name the resolver does not resolve, or one of another
/// file or a library, is unknown, and so is every name outside a value position.
fn reference_symbol(cx: &mut Sem, e: u32) -> KaSym {
    use crate::sem::infer::Val;
    use crate::sem::Local;
    let f = cx.f;
    if f.tree.k(e) != K::NameRef {
        return KaSym::unknown("a reference other than a name");
    }
    if f.tree.ancestor(e, &[K::Script]).is_some() {
        return KaSym::unknown("a name in a script");
    }
    if !value_position(f, e) {
        return KaSym::unknown("a name where the probe does not show what it resolves to");
    }
    let local_name = |n: u32| f.name(n).filter(|n| *n != b"_").map(|n| String::from_utf8_lossy(n).into_owned());
    let resolved = cx.resolve_value(e, f.text(e));
    // An assignment's target: measured only for a local `var` (a parameter or a `val` assigned
    // does not compile).
    if assigned(f, e) && !matches!(resolved, Val::Local(Local::Var(n)) if f.tree.k(n) == K::Property && f.own_token(n, crate::kotlin::T::Var).is_some()) {
        return KaSym::unknown("an assignment to a declaration other than a local var");
    }
    match resolved {
        Val::Local(Local::Var(n)) => match f.tree.k(n) {
            K::ValueParameter => match param_owner(f, n) {
                // A primary constructor's parameter seen from a default value after it.
                Some(ParamOwner::Constructor | ParamOwner::ConstructorProperty | ParamOwner::FunctionType) | None => KaSym::unknown("a parameter of this kind of declaration"),
                Some(_) => parameter_symbol(f, n),
            },
            K::Property if f.tree.parent_of(n).is_some_and(|p| matches!(f.tree.k(p), K::Block | K::When)) => KaSym::Decl { node: n, name: local_name(n) },
            K::DestructuringEntry => KaSym::Decl { node: n, name: local_name(n) },
            _ => KaSym::unknown("a local declaration of this kind"),
        },
        Val::Local(Local::CtorParam(n)) => {
            // From an initializer (a property's value, an `init` block) of the class body: the
            // plain parameter; a `val` / `var` one resolves to its property there.
            let class = f.tree.ancestor(n, &[K::Class, K::ObjectDeclaration, K::EnumEntry]);
            let in_body = class.and_then(|c| f.tree.child(c, K::ClassBody)).is_some_and(|b| f.tree.ancestor(e, &[K::ClassBody]) == Some(b));
            match param_owner(f, n) {
                Some(ParamOwner::Constructor) if in_body => parameter_symbol(f, n),
                Some(ParamOwner::ConstructorProperty) => KaSym::unknown("a constructor parameter that is also a property"),
                _ => KaSym::unknown("a constructor parameter seen from outside the class body"),
            }
        }
        Val::Local(_) => KaSym::unknown("an implicit parameter, a local function or class, or `field`"),
        Val::Unknown(_) => KaSym::unknown("a name greenlight's resolver does not resolve"),
        _ => KaSym::unknown("a member, a top-level or library declaration, or a class"),
    }
}

/// `resolveToCall()` of a call expression, of its callee name or of the qualified expression it
/// is the selector of (the probe shows the same call for all three, `PROBE-FINDINGS.md` section
/// 11.11): a function call, where greenlight's resolver resolves it as `NamedArguments` and
/// `UnnamedParameterUse` do (`call_args::resolve`: every candidate it keeps agrees on the
/// parameter of each argument, and the compiler can choose among them). Not answered: a call
/// the resolver does not resolve so, of a Java declaration (its parameter names), the `invoke`
/// of a function-typed value or an `operator fun invoke` (an implicit invoke: its callee name is
/// a variable access), a callee that is not a name, an annotated argument or a trailing lambda
/// with a label or annotation (not measured), a trailing lambda passed to a `vararg` (does not
/// compile), anything in a script.
fn function_call(cx: &mut Sem, k: u32) -> KaCall {
    use crate::rules::detekt::call_args;
    use crate::sem::stub::flag;
    use crate::sem::{Cls, SigKind};
    let f = cx.f;
    let unknown = |why: &str| KaCall::Unknown(why.to_string());
    if f.tree.ancestor(k, &[K::Script]).is_some() {
        return unknown("a call in a script");
    }
    let call = match f.tree.k(k) {
        K::Call => k,
        K::NameRef => match f.tree.parent_of(k) {
            Some(p) if f.tree.k(p) == K::Call && f.tree.first_child(p) == Some(k) => p,
            _ => return unknown("a name that is no call's callee"),
        },
        K::DotQualified | K::SafeQualified => match psi::qualified_parts(f, k) {
            Some((_, sel)) if f.tree.k(sel) == K::Call => sel,
            _ => return unknown("a qualified expression whose selector is no call"),
        },
        _ => return unknown("an element other than a call, its callee or a qualified call"),
    };
    let Some(callee) = psi::callee_name(f, call) else { return unknown("a call whose callee is not a name") };
    let callee = crate::sem::name_str(callee).to_string();
    let args: Vec<u32> = psi::value_args(f, call).collect();
    let mut keys = Vec::with_capacity(args.len() + 1);
    for &a in &args {
        match psi::arg_expression(f, a) {
            Some(e) if f.tree.k(e) != K::Annotated => keys.push(e),
            Some(_) => return unknown("an annotated argument (not measured)"),
            None => return unknown("an argument with no expression"),
        }
    }
    let lambdas: Vec<u32> = f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument).collect();
    let lambda = match lambdas.as_slice() {
        [] => None,
        [la] => match f.tree.first_child(*la) {
            Some(e) if f.tree.k(e) == K::Lambda => Some(e),
            _ => return unknown("a trailing lambda with a label or annotation (not measured)"),
        },
        _ => return unknown("several trailing lambdas"),
    };
    let Some(r) = call_args::resolve(cx, call) else { return unknown("a call greenlight's resolver does not resolve to one function for certain") };
    if r.java {
        return unknown("a call of a Java declaration");
    }
    if !r.stable {
        return unknown("the invoke of a function-typed value");
    }
    // Each candidate: the index of the parameter of each argument, in the mapping's order.
    let mut positions: Vec<Vec<usize>> = Vec::with_capacity(r.cands.len());
    let mut names: Option<Vec<&str>> = None;
    for c in &r.cands {
        let s = &c.sig;
        if s.flags & flag::FN_INVOKE != 0 {
            return unknown("the invoke of a function-typed value");
        }
        match s.kind {
            SigKind::Ctor => {}
            SigKind::Fun if *s.name == *callee => {}
            _ => return unknown("an implicit invoke, or a call of a property"),
        }
        let Some(mapped) = call_args::map_args(f, s, &args) else { return unknown("arguments the compiler does not map as written") };
        let mut idx = Vec::with_capacity(keys.len() + 1);
        for p in mapped {
            let Some(i) = p.and_then(|p| s.params.iter().position(|x| x.name == p.name)) else { return unknown("an argument mapped to no parameter") };
            idx.push(i);
        }
        if lambda.is_some() {
            let Some(last) = s.params.len().checked_sub(1) else { return unknown("a trailing lambda with no parameter to take it") };
            if s.params[last].vararg || idx.contains(&last) {
                return unknown("a trailing lambda the probe does not show mapped");
            }
            idx.push(last);
        }
        let these: Vec<&str> = idx.iter().map(|&i| &*s.params[i].name).collect();
        match &names {
            None => names = Some(these),
            Some(n) if *n == these => {}
            Some(_) => return unknown("candidates that map an argument to differently named parameters"),
        }
        positions.push(idx);
    }
    let Some(first) = r.cands.first() else { return unknown("a call with no candidate") };
    let (w, file) = (cx.w, cx.fs.file);
    let here = |id: crate::sem::stub::DeclId| w.files[id.0 as usize].file == file;
    // Where the function is declared: the parameter nodes of this file, or outside the file.
    let decl = first.sig.decl.filter(|&d| r.cands.iter().all(|c| c.sig.decl == Some(d)));
    let nodes: Option<Vec<u32>> = decl.filter(|&d| here(d)).and_then(|d| {
        let n = w.decl(d).node;
        let ns: Vec<u32> = psi::value_params(f, n).collect();
        let named = ns.iter().zip(&first.sig.params).all(|(&p, sp)| matches!(parameter_symbol(f, p), KaSym::Decl { name: Some(ref x), .. } if *x == *sp.name));
        (matches!(f.tree.k(n), K::Fun | K::PrimaryConstructor | K::SecondaryConstructor) && ns.len() == first.sig.params.len() && named).then_some(ns)
    });
    let mut library = |c: &crate::sem::infer::Cand| {
        let s = &c.sig;
        s.decl.is_none()
            && !s.owner.is_empty()
            && match cx.class(&s.owner) {
                Some(Cls::Lib(_)) => true,
                Some(Cls::Proj(_)) => false,
                None => !s.member,
            }
    };
    let mut outside = true;
    for c in &r.cands {
        let o = match c.sig.decl {
            Some(d) => !here(d),
            None => library(c),
        };
        outside &= o;
    }
    let same_positions = positions.windows(2).all(|w| w[0] == w[1]);
    let ident = |i: usize| match &nodes {
        Some(ns) => ParamIdent::Node(ns[i]),
        None if outside && same_positions => ParamIdent::Elsewhere(i),
        None => ParamIdent::Unknown,
    };
    let param = |i: usize| KaParam { name: first.sig.params[i].name.to_string(), ident: ident(i) };
    let mapping = keys.into_iter().chain(lambda).zip(&positions[0]).map(|(e, &i)| (e, param(i))).collect();
    let all_names = |c: &crate::sem::infer::Cand| c.sig.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    let agree = r.cands.iter().all(|c| all_names(c) == all_names(first));
    let params = agree.then(|| (0..first.sig.params.len()).map(param).collect());
    let mut callable_id = cand_callable_id(cx, call, first);
    if callable_id != KaCallableId::Unknown {
        for c in &r.cands[1..] {
            if cand_callable_id(cx, call, c) != callable_id {
                callable_id = KaCallableId::Unknown;
                break;
            }
        }
    }
    KaCall::Function(KaFnCall { call, params, callable_id, mapping })
}

/// `KaCallableSymbol.callableId` of one resolved candidate of `call`.
fn cand_callable_id(cx: &mut Sem, call: u32, c: &crate::sem::infer::Cand) -> KaCallableId {
    use crate::sem::SigKind;
    let s = &c.sig;
    if !matches!(s.kind, SigKind::Fun | SigKind::Ctor) {
        return KaCallableId::Unknown;
    }
    if !s.member {
        if let Some(d) = s.decl {
            let pkg = cx.w.files[d.0 as usize].package.to_string();
            return KaCallableId::Id { pkg, class_name: None, callable_name: s.name.to_string() };
        }
        if !s.owner.is_empty() {
            return KaCallableId::Id { pkg: s.owner.to_string(), class_name: None, callable_name: s.name.to_string() };
        }
        // `decl.is_none() && owner.is_empty()`: a local function declared in an enclosing block
        // has `callableId == null`.
        let f = cx.f;
        let qualified = f.tree.parent_of(call).is_some_and(|p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.last_child(p) == Some(call));
        if !qualified {
            let mut cur = f.tree.parent_of(call);
            while let Some(p) = cur {
                if f.tree.k(p) == K::Block && f.tree.children(p).any(|ch| f.tree.k(ch) == K::Fun && f.name(ch) == Some(s.name.as_bytes())) {
                    return KaCallableId::None;
                }
                cur = f.tree.parent_of(p);
            }
        }
        return KaCallableId::Unknown;
    }
    if s.owner.is_empty() {
        return KaCallableId::None;
    }
    let pkg = if let Some(d) = s.decl {
        cx.w.files[d.0 as usize].package.to_string()
    } else {
        let Some(p) = cx.package_of(&s.owner) else { return KaCallableId::Unknown };
        p
    };
    let rel = if pkg.is_empty() {
        Some(s.owner.as_ref())
    } else {
        s.owner.strip_prefix(&pkg).and_then(|r| r.strip_prefix('.'))
    };
    match rel {
        Some(r) if !r.is_empty() && s.kind == SigKind::Ctor => KaCallableId::Constructor { pkg, rel: r.to_string() },
        Some(r) if !r.is_empty() => KaCallableId::Id { pkg, class_name: Some(r.to_string()), callable_name: s.name.to_string() },
        _ => KaCallableId::Unknown,
    }
}

/// A resolved type as a `KaTy` of `origin`. A platform type (`Boolean!`) or a Java collection of
/// flexible mutability is flexible in Kotlin: not answered.
fn from_ty(t: Ty, origin: TyOrigin) -> KaTy {
    match t {
        Ty::Class { null: Null::Platform, .. } | Ty::Class { flex_mut: true, .. } => KaTy::unknown("a platform type"),
        Ty::Class { fq, null, suspend_fn, .. } => {
            let fun = suspend_fn || is_fn_class(&fq);
            // The resolver writes `suspend () -> Unit` as `kotlin.Function0` marked suspend; the
            // compiler's class is `kotlin.coroutines.SuspendFunction0`.
            let fq = match fq.strip_prefix("kotlin.Function") {
                Some(n) if suspend_fn => format!("kotlin.coroutines.SuspendFunction{n}").into(),
                _ => fq,
            };
            KaTy::Class { fq, nullable: null == Null::Nullable, origin, fun }
        }
        Ty::Param { null, .. } if origin == TyOrigin::Written && null != Null::Platform => KaTy::Param { nullable: null == Null::Nullable },
        Ty::Param { .. } => KaTy::unknown("an inferred type parameter type"),
        Ty::Unknown => KaTy::unknown("a type greenlight's resolver does not know"),
    }
}

/// A written type: the `TypeReference` node `tref`, resolved. A `java.` class written where the
/// resolver gives a Kotlin one (it maps Java's classes to Kotlin's, which the compiler does not
/// do for source) is not answered, nor a type through an alias of a Java class.
fn written(cx: &mut Sem, tref: u32) -> KaTy {
    let t = cx.type_of_ref_builtins(tref);
    if let Ty::Class { fq, .. } = &t {
        let text = cx.f.text_str(tref);
        if text.contains("java.") && !fq.starts_with("java.") {
            return KaTy::unknown("a Java class written as a type");
        }
        if !text.contains('.') && !text.contains("->") && text.contains(|c: char| c.is_ascii_uppercase()) {
            // A simple name: the class it names must be the class resolved (`typealias A = B`
            // gives `B`, which is the compiler's expansion too), unless the alias is of a Java
            // class the resolver maps to a Kotlin one.
            if fq.starts_with("kotlin.") && alias_of_java(cx, tref) {
                return KaTy::unknown("an alias of a Java class");
            }
        }
    }
    from_ty(t, TyOrigin::Written)
}

/// Whether the simple type name of `tref` is a type alias of the file whose expansion is written
/// with a `java.` name (`typealias JavaFlag = java.lang.Boolean`). Aliases of other files are
/// expanded by the resolver as it reads them; one of them that names a Java class is caught by
/// the class check (`known_class`).
fn alias_of_java(cx: &mut Sem, tref: u32) -> bool {
    let f = cx.f;
    let text = f.text_str(tref);
    let simple: String = text.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    (0..f.tree.len() as u32).any(|n| {
        f.tree.k(n) == K::TypeAlias && f.name(n) == Some(simple.as_bytes()) && f.tree.child(n, K::TypeReference).is_some_and(|t| f.text_str(t).contains("java."))
    })
}

/// Whether the class of a written type is one the resolver knows (an unresolved name is no
/// class).
fn known_class(cx: &mut Sem, t: &KaTy) -> bool {
    match t {
        KaTy::Class { fq, fun: false, .. } => runtime_package(fq).is_some() || KNOWN_PACKAGES.iter().any(|(c, _)| **c == **fq) || cx.class(fq).is_some(),
        _ => true,
    }
}

fn checked_written(cx: &mut Sem, tref: u32) -> KaTy {
    let t = written(cx, tref);
    if !known_class(cx, &t) {
        return KaTy::unknown("an unresolved type");
    }
    t
}

/// A `KtParameter`: its written type, where the parameter is a function's, a constructor's, a
/// lambda's, a function type's, a context parameter, a `catch` or a `for` parameter. `vararg`
/// makes it an array (`BooleanArray` for a primitive element). An untyped parameter (a lambda's,
/// a setter's, a loop's) has an inferred type: not answered.
fn parameter_type(cx: &mut Sem, p: u32) -> KaTy {
    let f = cx.f;
    let Some(owner) = f.tree.parent_of(p) else { return KaTy::unknown("a parameter with no owner") };
    let owned = match f.tree.k(owner) {
        K::ValueParameterList => f.tree.parent_of(owner).is_some_and(|o| matches!(f.tree.k(o), K::Fun | K::PrimaryConstructor | K::SecondaryConstructor | K::FunctionLiteral | K::Catch | K::FunctionType)),
        K::ContextReceiverList | K::For => true,
        _ => false,
    };
    if !owned {
        return KaTy::unknown("a parameter of this kind of declaration");
    }
    let Some(tref) = f.tree.child(p, K::TypeReference) else { return KaTy::unknown("a parameter whose type is not written") };
    let t = checked_written(cx, tref);
    if f.has_modifier(p, Soft::Vararg) {
        return match t {
            KaTy::Class { fq, nullable: false, fun: false, .. } if primitive_array(&fq).is_some() => KaTy::Class { fq: primitive_array(&fq).unwrap_or_default().into(), nullable: false, origin: TyOrigin::Written, fun: false },
            KaTy::Unknown(w) => KaTy::Unknown(w),
            _ => KaTy::Class { fq: "kotlin.Array".into(), nullable: false, origin: TyOrigin::Written, fun: false },
        };
    }
    t
}

/// The array class of a `vararg` of a non-null element of class `fq`: a primitive's own array.
fn primitive_array(fq: &str) -> Option<&'static str> {
    Some(match fq {
        "kotlin.Boolean" => "kotlin.BooleanArray",
        "kotlin.Byte" => "kotlin.ByteArray",
        "kotlin.Char" => "kotlin.CharArray",
        "kotlin.Short" => "kotlin.ShortArray",
        "kotlin.Int" => "kotlin.IntArray",
        "kotlin.Long" => "kotlin.LongArray",
        "kotlin.Float" => "kotlin.FloatArray",
        "kotlin.Double" => "kotlin.DoubleArray",
        "kotlin.UByte" => "kotlin.UByteArray",
        "kotlin.UShort" => "kotlin.UShortArray",
        "kotlin.UInt" => "kotlin.UIntArray",
        "kotlin.ULong" => "kotlin.ULongArray",
        _ => return None,
    })
}

/// A `KtProperty`: its written type, else a literal initialiser's, else what the resolver infers.
fn property_type(cx: &mut Sem, p: u32) -> KaTy {
    let f = cx.f;
    if let Some(tref) = psi::declared_type(f, p) {
        return checked_written(cx, tref);
    }
    if f.tree.child(p, K::PropertyDelegate).is_none() {
        if let Some(init) = psi::initializer(f, p) {
            if let Some(t) = literal_type(cx, init) {
                return t;
            }
        }
    }
    let t = crate::rules::detekt::boolean_property_naming::property_type(cx, p);
    let value = property_value(cx, p);
    inferred(cx, t, value)
}

/// The expression a property without a written type takes its type from: its initializer, or a
/// getter's `= expression`. `None` for a delegated property.
fn property_value(cx: &mut Sem, p: u32) -> Option<u32> {
    let f = cx.f;
    if f.tree.child(p, K::PropertyDelegate).is_some() {
        return None;
    }
    if let Some(init) = psi::initializer(f, p) {
        return Some(init);
    }
    let getter = f.tree.children(p).find(|&a| {
        if f.tree.k(a) != K::PropertyAccessor {
            return false;
        }
        let kw = match f.tree.child(a, K::ModifierList) {
            Some(list) => f.tree.tok_end[list as usize],
            None => f.tree.tok_start[a as usize],
        };
        f.tok(kw).soft() == Soft::Get && f.own_token(a, crate::kotlin::T::Eq).is_some()
    })?;
    psi::body_expression(f, getter).filter(|&b| f.tree.k(b) != K::Block)
}

/// An inferred type, the value expression `value` it is inferred from. The resolver reads a Java
/// member's platform type as the class it stands for (`AtomicReference(true).get()` is
/// `Boolean!` to the compiler, a `kotlin.Boolean` to the resolver once it binds `V`), and a
/// platform type is no class type to the Analysis API (`isBooleanType` is false): an inferred
/// `Boolean` is answered only where nothing in `value` can make it a platform type
/// (`not_flexible`).
fn inferred(cx: &mut Sem, t: Ty, value: Option<u32>) -> KaTy {
    match &t {
        Ty::Class { fq, .. } if matches!(&**fq, "kotlin.Boolean" | "java.lang.Boolean") => {
            if !value.is_some_and(|v| not_flexible(cx, v, 0)) {
                return KaTy::unknown("an inferred Boolean that may be a platform type");
            }
            from_ty(t, TyOrigin::Inferred)
        }
        Ty::Class { .. } => from_ty(t, TyOrigin::Inferred),
        _ => KaTy::unknown("an inferred type greenlight's resolver does not infer"),
    }
}

/// How far `not_flexible` follows a name to the declaration it takes its type from.
const FLEX_DEPTH: u32 = 6;

/// Whether the type of the expression `e` is certainly no platform (flexible) type, as far as it
/// is a `Boolean`: a literal, an operator whose result is `Boolean` (`==`, `<`, `&&`, `is`, `in`,
/// `!`), `!!`, `as`, an elvis whose right side is not flexible, branches none of which is, a call
/// or a name of a Kotlin declaration whose type is written and names no type parameter (or, in
/// this file, whose own value is not flexible), a Java member annotated for the compiler. Anything
/// else (a Java member without such an annotation, a type parameter bound by inference, an index,
/// `this`, a name or call the resolver does not resolve) may be flexible: `false`.
fn not_flexible(cx: &mut Sem, e: u32, depth: u32) -> bool {
    let f = cx.f;
    if depth > FLEX_DEPTH {
        return false;
    }
    let e = psi::deparenthesize(f, e);
    match f.tree.k(e) {
        K::BoolConst | K::IntConst | K::FloatConst | K::CharConst | K::StringTemplate | K::Null | K::IsExpr => true,
        // `Nothing`: no value, no part of the common type.
        K::Return | K::Throw | K::Break | K::Continue => true,
        K::Labeled | K::Annotated => f.tree.last_child(e).is_some_and(|c| not_flexible(cx, c, depth)),
        K::Block => match f.tree.last_child(e) {
            Some(c) => !psi::is_expression(f.tree.k(c)) || not_flexible(cx, c, depth),
            None => true,
        },
        K::BinaryWithType => f.tree.child(e, K::TypeReference).is_some_and(|t| matches!(written(cx, t), KaTy::Class { .. })),
        K::Postfix => f.op_kind(e) == crate::kotlin::T::ExclExcl,
        K::Prefix => {
            // `!x`: `Boolean.not()` gives a `Boolean`, whatever `x`'s flexibility (the resolver
            // calls `!x` a `Boolean` whatever `x` is; another class's own `not` is not answered).
            f.op_kind(e) == crate::kotlin::T::Excl
                && f.tree.last_child(e).is_some_and(|x| match cx.type_of(x) {
                    Ty::Class { fq, .. } => &*fq == "kotlin.Boolean",
                    _ => true,
                })
        }
        K::Binary => {
            use crate::kotlin::T;
            match f.op_kind(e) {
                T::EqEq | T::ExclEq | T::EqEqEq | T::ExclEqEq | T::Lt | T::Gt | T::LtEq | T::GtEq | T::AndAnd | T::OrOr | T::In | T::NotIn => true,
                // `a ?: b`: `a` made not null (no longer flexible) joined with `b`.
                T::Elvis => {
                    let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
                    let (Some(_), Some(r)) = (kids.next(), kids.next()) else { return false };
                    not_flexible(cx, r, depth)
                }
                _ => false,
            }
        }
        K::If => {
            let (Some(then), Some(els)) = (f.tree.child(e, K::Then), f.tree.child(e, K::Else)) else { return false };
            [then, els].into_iter().all(|b| f.tree.last_child(b).is_none_or(|x| not_flexible(cx, x, depth)))
        }
        K::When => {
            let entries: Vec<u32> = f.tree.children(e).filter(|&c| f.tree.k(c) == K::WhenEntry).collect();
            !entries.is_empty() && entries.into_iter().all(|en| crate::sem::solve::when_body(f, en).is_some_and(|b| not_flexible(cx, b, depth)))
        }
        K::Try => {
            let mut blocks = Vec::new();
            for c in f.tree.children(e) {
                match f.tree.k(c) {
                    K::Block => blocks.push(c),
                    K::Catch => match f.tree.child(c, K::Block) {
                        Some(b) => blocks.push(b),
                        None => return false,
                    },
                    _ => {}
                }
            }
            blocks.into_iter().all(|b| not_flexible(cx, b, depth))
        }
        K::Call => call_not_flexible(cx, e, depth),
        K::DotQualified | K::SafeQualified => {
            let mut kids = f.tree.children(e);
            let (Some(recv), Some(sel)) = (kids.next(), kids.next()) else { return false };
            match f.tree.k(sel) {
                K::Call => call_not_flexible(cx, sel, depth),
                K::NameRef => match cx.selector_props(recv, sel) {
                    Ok(sigs) => !sigs.is_empty() && sigs.iter().all(|s| sig_not_flexible(cx, s, depth)),
                    Err(_) => false,
                },
                _ => false,
            }
        }
        K::NameRef => {
            use crate::sem::infer::Val;
            match cx.resolve_value(e, f.text(e)) {
                Val::Local(crate::sem::Local::Var(n)) | Val::NodeMember(n) => decl_not_flexible(cx, n, depth),
                Val::Member(m) => sig_not_flexible(cx, &m.sig, depth),
                Val::Top(sigs) => !sigs.is_empty() && sigs.iter().all(|s| sig_not_flexible(cx, s, depth)),
                _ => false,
            }
        }
        _ => false,
    }
}

fn call_not_flexible(cx: &mut Sem, call: u32, depth: u32) -> bool {
    match cx.call_cands_rc(call) {
        Ok(cands) => !cands.is_empty() && cands.iter().all(|c| sig_not_flexible(cx, &c.sig, depth)),
        Err(_) => false,
    }
}

/// A function or property: whether its type is no platform type, whatever it is called with.
fn sig_not_flexible(cx: &mut Sem, s: &crate::sem::Sig, depth: u32) -> bool {
    use crate::sem::stub::{flag, Hint};
    let plain = |t: &Ty| matches!(t, Ty::Class { null: Null::NotNull | Null::Nullable, flex_mut: false, .. }) && !crate::sem::solve::mentions_param(t);
    match s.decl {
        None => {
            // A Java member: only a type the compiler takes from an annotation it enforces.
            if cx.is_java(&s.owner) {
                return plain(&s.ret) && s.flags & flag::NULL_EXACT != 0;
            }
            plain(&s.ret)
        }
        Some(id) => {
            if let Some(n) = cx.node_of_sig(s) {
                return decl_not_flexible(cx, n, depth);
            }
            match &cx.w.decl(id).ret {
                Hint::Text(t) => !t.contains("java.") && plain(&s.ret),
                Hint::None | Hint::CallOf(_) => false,
                _ => true,
            }
        }
    }
}

/// A declaration of this file (a property, a parameter, a function): its written type, or, with
/// none, what its value is.
fn decl_not_flexible(cx: &mut Sem, n: u32, depth: u32) -> bool {
    let f = cx.f;
    match f.tree.k(n) {
        K::Property | K::ValueParameter => {
            if let Some(t) = psi::declared_type(f, n) {
                return matches!(written(cx, t), KaTy::Class { .. });
            }
            if f.tree.k(n) == K::ValueParameter {
                return false;
            }
            property_value(cx, n).is_some_and(|v| not_flexible(cx, v, depth + 1))
        }
        K::Fun => {
            if let Some(t) = psi::declared_type(f, n) {
                return matches!(written(cx, t), KaTy::Class { .. });
            }
            match psi::body_expression(f, n) {
                Some(b) if f.tree.k(b) != K::Block => not_flexible(cx, b, depth + 1),
                // A block body, or none: `Unit`.
                _ => true,
            }
        }
        _ => false,
    }
}

/// A `KtNamedFunction`: its written return type; `Unit` for a block body or no body; a literal or
/// inferred expression body's type.
fn function_type(cx: &mut Sem, fun: u32) -> KaTy {
    let f = cx.f;
    if let Some(tref) = psi::declared_type(f, fun) {
        return checked_written(cx, tref);
    }
    if f.name_node(fun).is_none() {
        return KaTy::unknown("an anonymous function");
    }
    match psi::body_expression(f, fun) {
        Some(b) if f.tree.k(b) != K::Block => {
            if let Some(t) = literal_type(cx, b) {
                return t;
            }
            let t = cx.type_of(b);
            inferred(cx, t, Some(b))
        }
        _ => KaTy::Class { fq: "kotlin.Unit".into(), nullable: false, origin: TyOrigin::Written, fun: false },
    }
}

/// The type of a literal: `Boolean`, `Char`, `String` (any template), `Nothing?` (`null`), `Int`
/// or `Long` by the value and suffix of an integer (`-` before one too), `Double` / `Float`.
fn literal_type(cx: &mut Sem, e: u32) -> Option<KaTy> {
    let f = cx.f;
    let e = psi::deparenthesize(f, e);
    let lit = |fq: &str, nullable: bool| Some(KaTy::Class { fq: fq.into(), nullable, origin: TyOrigin::Literal, fun: false });
    match f.tree.k(e) {
        K::BoolConst => lit("kotlin.Boolean", false),
        K::CharConst => lit("kotlin.Char", false),
        K::StringTemplate => lit("kotlin.String", false),
        K::Null => lit("kotlin.Nothing", true),
        K::IntConst => int_literal(f.text_str(e)).and_then(|fq| lit(fq, false)),
        K::FloatConst => {
            let t = f.text_str(e);
            lit(if t.ends_with(['f', 'F']) { "kotlin.Float" } else { "kotlin.Double" }, false)
        }
        K::Prefix => {
            // `-1`: the operator (an `OperationRef`) and the literal.
            let kids: Vec<u32> = f.tree.children(e).collect();
            let [op, operand] = kids[..] else { return None };
            if f.tree.k(op) != K::OperationRef || f.text_str(op) != "-" || f.tree.k(operand) != K::IntConst {
                return None;
            }
            // `-2147483648` is where the sign decides: not answered.
            let text = f.text_str(operand);
            match int_literal(text) {
                Some("kotlin.Long") if !text.ends_with(['L', 'l']) => None,
                other => other.and_then(|fq| lit(fq, false)),
            }
        }
        _ => None,
    }
}

/// `Int` for an integer literal that fits one, else `Long`; `Long` with `L`. Unsigned literals
/// (`u`) and anything unreadable are not answered.
fn int_literal(text: &str) -> Option<&'static str> {
    let t: String = text.chars().filter(|&c| c != '_').collect();
    let (t, long) = match t.strip_suffix(['L', 'l']) {
        Some(r) => (r.to_string(), true),
        None => (t, false),
    };
    if t.ends_with(['u', 'U']) {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    let v = if let Some(h) = lower.strip_prefix("0x") {
        u64::from_str_radix(h, 16).ok()?
    } else if let Some(b) = lower.strip_prefix("0b") {
        u64::from_str_radix(b, 2).ok()?
    } else {
        lower.parse::<u64>().ok()?
    };
    if long {
        return (v <= i64::MAX as u64).then_some("kotlin.Long");
    }
    if v <= i32::MAX as u64 {
        Some("kotlin.Int")
    } else if v <= i64::MAX as u64 {
        Some("kotlin.Long")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classpath::Classpath;
    use crate::kotlin::{KtFile, KtWorkspace};
    use crate::sem::stub::extract;
    use crate::sem::stub::World;
    use crate::sem::Cache;

    /// Each named declaration's `returnType` in `src`, as `name: answer`.
    fn types(src: &str) -> Vec<(String, KaTy)> {
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("Test.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let stub = extract(&f, 0);
        // No classpath: Kotlin's built-in classes are still known (`Sem::type_of_ref_builtins`).
        let world = World::build(vec![stub], Classpath::open(&[]), false);
        let mut cache = Cache::default();
        let mut sem = Sem::new(&f, &world, &world.files[0], &mut cache);
        let mut out = Vec::new();
        for n in 0..f.tree.len() as u32 {
            if matches!(f.tree.k(n), K::Property | K::ValueParameter | K::Fun) {
                if let Some(name) = f.name(n) {
                    out.push((String::from_utf8_lossy(name).into_owned(), sem.return_type(n)));
                }
            }
        }
        out
    }

    fn get<'a>(t: &'a [(String, KaTy)], name: &str) -> &'a KaTy {
        &t.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no {name} in {t:?}")).1
    }

    fn class(fq: &str, nullable: bool, origin: TyOrigin) -> KaTy {
        KaTy::Class { fq: fq.into(), nullable, origin, fun: false }
    }

    #[test]
    fn written_and_literal_types_are_answered() {
        let t = types("package p\ntypealias Flag = Boolean\ntypealias NFlag = Boolean?\nval a: Boolean = true\nval b: Boolean? = null\nval c: Flag = true\nval d: NFlag = null\nval e = true\nval g = 3\nval h = 3_000_000_000\nval i = -1\nval j = 7L\nval k = \"s\"\nval l = 'c'\nval m = 1.5\nfun f(x: Int, vararg ys: Boolean, vararg zs: String): Int = x\nfun u() {}\n");
        let w = TyOrigin::Written;
        let l = TyOrigin::Literal;
        assert_eq!(get(&t, "a"), &class("kotlin.Boolean", false, w));
        assert_eq!(get(&t, "b"), &class("kotlin.Boolean", true, w));
        assert_eq!(get(&t, "c"), &class("kotlin.Boolean", false, w));
        assert_eq!(get(&t, "d"), &class("kotlin.Boolean", true, w));
        assert_eq!(get(&t, "e"), &class("kotlin.Boolean", false, l));
        assert_eq!(get(&t, "g"), &class("kotlin.Int", false, l));
        assert_eq!(get(&t, "h"), &class("kotlin.Long", false, l));
        assert_eq!(get(&t, "i"), &class("kotlin.Int", false, l));
        assert_eq!(get(&t, "j"), &class("kotlin.Long", false, l));
        assert_eq!(get(&t, "k"), &class("kotlin.String", false, l));
        assert_eq!(get(&t, "l"), &class("kotlin.Char", false, l));
        assert_eq!(get(&t, "m"), &class("kotlin.Double", false, l));
        assert_eq!(get(&t, "x"), &class("kotlin.Int", false, w));
        assert_eq!(get(&t, "ys"), &class("kotlin.BooleanArray", false, w));
        assert_eq!(get(&t, "zs"), &class("kotlin.Array", false, w));
        assert_eq!(get(&t, "f"), &class("kotlin.Int", false, w));
        assert_eq!(get(&t, "u"), &class("kotlin.Unit", false, w));
    }

    /// The built-in classes `returnType` assumes with no classpath stay out of what the worker's
    /// cache keeps for the built-in rules (`Sem::lin`): a supertype written `Throwable` is no
    /// more resolved after the question than before it.
    #[test]
    fn builtin_assumptions_stay_out_of_the_worker_cache() {
        let src = "package p\nclass AppError(val fatal: Boolean) : Throwable()\n";
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("Test.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let world = World::build(vec![extract(&f, 0)], Classpath::open(&[]), false);
        let mut cache = Cache::default();
        let mut sem = Sem::new(&f, &world, &world.files[0], &mut cache);
        let fatal = (0..f.tree.len() as u32).find(|&n| f.tree.k(n) == K::ValueParameter).unwrap();
        // Unknown: `Throwable` may declare a nested `Boolean` (no classpath says it does not).
        assert!(matches!(sem.return_type(fatal), KaTy::Unknown(_)));
        let lin = sem.lin("p.AppError");
        assert!(!lin.items.iter().any(|t| crate::sem::ty::is_class(t, "kotlin.Throwable")), "{:?}", lin.items);
        assert!(!lin.complete);
    }

    #[test]
    fn what_is_not_certain_is_unknown() {
        let t = types("package p\ntypealias JavaFlag = java.lang.Boolean\nval a: Missing = true\nval b: JavaFlag? = null\nval c = missing()\nfun g() { listOf(true).forEach { flag -> } }\nclass S { var s: Boolean = false\n set(value) { field = value } }\nval d = 1u\n");
        // An alias of a Java class is that class (detekt: `java/lang/Boolean`, not Kotlin's).
        assert_eq!(get(&t, "b"), &class("java.lang.Boolean", true, TyOrigin::Written));
        for name in ["a", "c", "flag", "value", "d"] {
            assert!(matches!(get(&t, name), KaTy::Unknown(_)), "{name}: {:?}", get(&t, name));
        }
    }

    #[test]
    fn type_parameters_and_function_types() {
        let t = types("package p\nfun <T> g(t: T, u: T?): T = t\nval f: (Boolean) -> Unit = {}\nval n: ((Boolean) -> Unit)? = null\n");
        assert_eq!(get(&t, "t"), &KaTy::Param { nullable: false });
        assert_eq!(get(&t, "u"), &KaTy::Param { nullable: true });
        assert!(matches!(get(&t, "f"), KaTy::Class { fun: true, nullable: false, .. }), "{:?}", get(&t, "f"));
        assert!(matches!(get(&t, "n"), KaTy::Class { fun: true, nullable: true, .. }), "{:?}", get(&t, "n"));
    }

    /// `KtParameter.symbol` and `resolveToSymbol()` over `src`: each parameter's answer as
    /// `line:col`, and each name argument's (`use(x)`) as `line:col name`, a declaration given as
    /// the `line:col` of its node.
    fn symbols(src: &str) -> (Vec<(String, KaSym)>, Vec<(String, String)>) {
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("Test.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let world = World::build(vec![extract(&f, 0)], Classpath::open(&[]), false);
        let mut cache = Cache::default();
        let mut sem = Sem::new(&f, &world, &world.files[0], &mut cache);
        let at = |n: u32| {
            let (l, c) = ws.lexed.line_col(src.as_bytes(), f.span(n).0);
            format!("{l}:{c}")
        };
        let mut params = Vec::new();
        let mut refs = Vec::new();
        for n in 0..f.tree.len() as u32 {
            match f.tree.k(n) {
                K::ValueParameter => params.push((at(n), sem.parameter_symbol(n))),
                K::NameRef if f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::ValueArgument) => {
                    let shown = match sem.reference_symbol(n) {
                        KaSym::Decl { node, name } => format!("{} {}", at(node), name.unwrap_or_default()),
                        KaSym::Throws(c, _) => format!("throws {c}"),
                        KaSym::Unknown(_) => "unknown".to_string(),
                    };
                    refs.push((format!("{} {}", at(n), f.text_str(n)), shown));
                }
                _ => {}
            }
        }
        (params, refs)
    }

    #[test]
    fn a_name_resolves_to_its_innermost_declaration_never_to_another_of_the_same_name() {
        let src = "package p\nfun use(v: Any?) = v\nfun shadow(name: String) {\n    use(name)\n    val name = 1\n    use(name)\n    listOf(1).forEach { name -> use(name) }\n    for (name in listOf(1)) use(name)\n    fun inner(name: Int) { use(name) }\n    use(missing)\n    listOf(1).forEach { use(it) }\n    val (a, _) = 1 to 2\n    use(a)\n}\nclass C(val prop: Int, plain: Int) {\n    val x = use(plain)\n    val y = use(prop)\n    fun f() = use(prop)\n}\n";
        let (_, refs) = symbols(src);
        let want = [
            ("4:9 name", "3:12 name"),
            ("6:9 name", "5:5 name"),
            ("7:37 name", "7:25 name"),
            ("8:33 name", "8:10 name"),
            ("9:32 name", "9:15 name"),
            ("10:9 missing", "unknown"),
            ("11:29 it", "unknown"),
            ("13:9 a", "12:10 a"),
            ("16:17 plain", "15:24 plain"),
            ("17:17 prop", "unknown"),
            ("18:19 prop", "unknown"),
        ];
        for (k, v) in want {
            let got = refs.iter().find(|(r, _)| r == k).map(|(_, s)| s.as_str());
            assert_eq!(got, Some(v), "{k}: {refs:?}");
        }
    }

    /// `resolveToSymbol()` (and so `resolveToCall()`'s variable access) of every name of `src`
    /// as `line:col name` -> the `line:col` of the declaration, or `unknown`.
    fn every_name(src: &str) -> Vec<(String, String)> {
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("Test.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let world = World::build(vec![extract(&f, 0)], Classpath::open(&[]), false);
        let mut cache = Cache::default();
        let mut sem = Sem::new(&f, &world, &world.files[0], &mut cache);
        let at = |n: u32| {
            let (l, c) = ws.lexed.line_col(src.as_bytes(), f.span(n).0);
            format!("{l}:{c}")
        };
        (0..f.tree.len() as u32)
            .filter(|&n| f.tree.k(n) == K::NameRef)
            .map(|n| {
                let shown = match sem.reference_symbol(n) {
                    KaSym::Decl { node, .. } => at(node),
                    _ => "unknown".to_string(),
                };
                (format!("{} {}", at(n), f.text_str(n)), shown)
            })
            .collect()
    }

    #[test]
    fn a_name_resolves_in_every_position_the_probe_measured_and_an_assignment_only_to_a_local_var() {
        let src = r#"package p
fun f(x: String, b: Boolean, l: List<Int>, e: Exception, n: Int) {
    "$x ${x}"
    x!!
    -n
    !b
    x as Any
    l[n]
    when (x) { "a" -> 1 }
    when { b -> 1 }
    when (n) { in l -> 1 }
    for (i in l) {}
    throw e
}
fun g(p: Int) {
    var v = p
    v = p
    v += p
    v++
    val w = p
    w = p
    p = 1
    p(1)
}
"#;
        let names = every_name(src);
        let want = [
            ("3:7 x", "2:7"),
            ("3:11 x", "2:7"),
            ("4:5 x", "2:7"),
            ("5:6 n", "2:58"),
            ("6:6 b", "2:18"),
            ("7:5 x", "2:7"),
            ("8:5 l", "2:30"),
            ("8:7 n", "2:58"),
            ("9:11 x", "2:7"),
            ("10:12 b", "2:18"),
            ("11:19 l", "2:30"),
            ("12:15 l", "2:30"),
            ("11:11 n", "2:58"),
            ("13:11 e", "2:44"),
            // A local `var` assigned (a write) and in a compound assignment (a read).
            ("17:5 v", "16:5"),
            ("18:5 v", "16:5"),
            // `++`, a `val` or a parameter assigned (not measured; the last two do not compile),
            // a callee.
            ("19:5 v", "unknown"),
            ("21:5 w", "unknown"),
            ("22:5 p", "unknown"),
            ("23:5 p", "unknown"),
        ];
        for (k, v) in want {
            let got = names.iter().find(|(r, _)| r == k).map(|(_, s)| s.as_str());
            assert_eq!(got, Some(v), "{k}: {names:?}");
        }
    }

    #[test]
    fn a_parameter_symbol_is_named_as_the_probe_shows() {
        let src = "package p\nfun f(`in put`: Int, plain: String) {\n    listOf(1 to 2).forEach { (k, v) -> }\n    listOf(1).forEach { _ -> }\n    for ((a, b) in listOf(1 to 2)) {}\n    try {} catch (e: Exception) {}\n}\nval fn: (x: Int) -> Unit = {}\nfun g(_: Int) {}\n";
        let (params, _) = symbols(src);
        let name = |at: &str| match params.iter().find(|(p, _)| p == at).map(|(_, s)| s.clone()) {
            Some(KaSym::Decl { name, .. }) => name.unwrap_or_else(|| "<no name>".into()),
            Some(KaSym::Throws(c, _)) => format!("throws {c}"),
            Some(KaSym::Unknown(_)) => "unknown".into(),
            None => panic!("no parameter at {at}: {params:?}"),
        };
        assert_eq!(name("2:7"), "in put");
        assert_eq!(name("2:22"), "plain");
        assert_eq!(name("3:30"), "<destruct>");
        assert_eq!(name("4:25"), "<unused var>");
        assert_eq!(name("6:19"), "e");
        assert_eq!(name("8:10"), "throws KotlinIllegalArgumentExceptionWithAttachments");
        // `_` of a function: not shown by the probe.
        assert_eq!(name("9:7"), "<no name>");
    }

    #[test]
    fn integer_literals_by_value() {
        assert_eq!(int_literal("2147483647"), Some("kotlin.Int"));
        assert_eq!(int_literal("2147483648"), Some("kotlin.Long"));
        assert_eq!(int_literal("0xFF"), Some("kotlin.Int"));
        assert_eq!(int_literal("1_000L"), Some("kotlin.Long"));
        assert_eq!(int_literal("1u"), None);
        assert_eq!(int_literal("99999999999999999999"), None);
    }

    #[test]
    fn function_call_callable_ids_cover_top_level_ctor_and_local() {
        let files = [
            ("Widgets.kt", "package widgets\n\nfun render(enabled: Boolean) {}\nclass Panel\n"),
            ("Sample.kt", "package sample\n\nimport widgets.Panel\nimport widgets.render\n\nfun show(enabled: Boolean) {\n    render(enabled)\n    Panel()\n    fun local(enabled: Boolean) {}\n    local(enabled)\n}\n"),
        ];
        let mut parsed = Vec::new();
        let mut stubs = Vec::new();
        for (i, (name, src)) in files.iter().enumerate() {
            let mut ws = KtWorkspace::default();
            ws.parse(src.as_bytes());
            let f = KtFile::new(name, src.as_bytes(), &ws.lexed, &ws.tree);
            stubs.push(extract(&f, i as u32));
            parsed.push((name, src, ws));
        }
        let world = World::build(stubs, Classpath::open(&[]), false);
        let (name, src, ws) = &parsed[1];
        let f = KtFile::new(name, src.as_bytes(), &ws.lexed, &ws.tree);
        let mut cache = Cache::default();
        let mut sem = Sem::new(&f, &world, &world.files[1], &mut cache);
        let mut got = Vec::new();
        for n in 0..f.tree.len() as u32 {
            if f.tree.k(n) == K::Call {
                let text = f.text_str(n).to_string();
                let id = match sem.function_call(n) {
                    KaCall::Function(c) => c.callable_id,
                    KaCall::Unknown(w) => panic!("expected resolved call for {text}: {w}"),
                };
                got.push((text, id));
            }
        }
        assert_eq!(
            got,
            vec![
                ("render(enabled)".to_string(), KaCallableId::Id { pkg: "widgets".into(), class_name: None, callable_name: "render".into() }),
                ("Panel()".to_string(), KaCallableId::Constructor { pkg: "widgets".into(), rel: "Panel".into() }),
                ("local(enabled)".to_string(), KaCallableId::None),
            ]
        );
    }
}
