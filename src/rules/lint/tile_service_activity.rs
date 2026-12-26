//! lint's `TileServiceActivityDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/TileServiceActivityDetector.kt`.
//! Issues:
//! - StartActivityAndCollapseDeprecated: TileService.startActivityAndCollapse(Intent) is deprecated (kotlin-semantic)
//!
//! lint resolves the call to `TileService#startActivityAndCollapse` (`isMemberInSubClassOf`) and
//! asks for the type of its first argument: `android.content.Intent` is reported, a
//! `PendingIntent` is not. greenlight has no types, so it reports only where the file itself proves
//! both (Kotlin only; greenlight does not read Java):
//!
//! - the call is `TileService`'s: it has no receiver (or `this` / `super`) and is written inside
//!   a class whose supertype is `android.service.quicksettings.TileService` (by the file's
//!   imports) or a class of the same file that is one; or its receiver is a name the file
//!   declares with such a type;
//! - the argument is an `Intent`: an `Intent(…)` constructor call, possibly followed by `Intent`'s
//!   own methods that return the intent (`addFlags`, `setComponent`, …) or by `apply`/`also`; or a
//!   name (or a call of a function) that the file declares with the type `Intent` or initialises
//!   with such an expression.
//!
//! Anything else (a tile service whose base class is in another file, an intent that comes from
//! a call the file does not declare) needs types and is not reported.
//!
//! lint reports the same incident twice, as a warning while the target SDK is below 34 and as an
//! error from 34 on (`targetSdkLessThan` / `targetSdkAtLeast`): exactly one survives. greenlight
//! notes the finding and decides its severity in `finish`, from the module's target SDK.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static START_ACTIVITY_AND_COLLAPSE_DEPRECATED: RuleMeta = RuleMeta {
    id: "StartActivityAndCollapseDeprecated",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&START_ACTIVITY_AND_COLLAPSE_DEPRECATED];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A deprecated call, at its argument.
const CALL: u16 = 1;
const MESSAGE: &str = "TileService#startActivityAndCollapse(Intent) is deprecated. Use TileService#startActivityAndCollapse(PendingIntent) instead.";
/// `UPSIDE_DOWN_CAKE`.
const API_34: u32 = 34;

const TILE_SERVICE: types::Ty =
    types::Ty { simple: b"TileService", fq: "android.service.quicksettings.TileService", fluent: &[], class_literal_calls: &[], returned_by: &[] };

/// `Intent`'s methods that return the intent itself (android.jar, API 35).
const INTENT: types::Ty = types::Ty {
    simple: b"Intent",
    fq: "android.content.Intent",
    fluent: &[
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
    ],
    class_literal_calls: &[],
    returned_by: &[],
};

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
        Some(b"startActivityAndCollapse")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let Some(arg) = value_args(f, n).next().and_then(|a| arg_expression(f, a)) else { return };
        if !is_tile_service_call(f, n) || !types::has_type(f, arg, &INTENT, 0) {
            return;
        }
        // `context.getLocation(argument)`.
        out.fact(CALL, n, f.span(arg).0, b"", b"", b"", 0);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        for fact in p.own(CALL) {
            // lint reads the main project's targetSdk (the app the module is built into), as the
            // Gradle run on HomeSafe shows; unknown is below every level.
            let target = super::security::main_target_sdk(p, fact.file);
            let severity = if target.is_some_and(|t| t >= i64::from(API_34)) { None } else { Some(Severity::Warning) };
            out.report_with(&START_ACTIVITY_AND_COLLAPSE_DEPRECATED, fact, severity, MESSAGE);
        }
    }
}

/// Whether a `startActivityAndCollapse(…)` call is a call of the method of a `TileService`.
fn is_tile_service_call(f: &KtFile, call: u32) -> bool {
    let tree = f.tree;
    if let Some(p) = tree.parent_of(call) {
        if matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(call) {
            let recv = deparenthesize(f, tree.first_child(p).unwrap());
            return match tree.k(recv) {
                K::This | K::Super => in_tile_service(f, call),
                _ => types::has_type(f, recv, &TILE_SERVICE, 0) || types::has_subclass_type(f, recv, &TILE_SERVICE),
            };
        }
    }
    in_tile_service(f, call)
}

/// Whether an unqualified `startActivityAndCollapse(…)` (or one on `this`) calls a method of a
/// `TileService` that encloses it. The first enclosing class decides: a `TileService` (by the
/// file), or one that declares or may inherit a method of that name, which would be called
/// instead; only a class without supertypes (an inner, local or anonymous class of the
/// service) lets the call reach the class around it. An extension function on `TileService`
/// calls its receiver's. A local function of that name, a lambda that may have a receiver of its
/// own, or any lambda where the file declares such a function, is not decided either.
fn in_tile_service(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    let declares_one = || (0..tree.len()).any(|d| tree.k(d) == K::Fun && f.name(d) == Some(&b"startActivityAndCollapse"[..]));
    let mut cur = tree.parent_of(n);
    while let Some(a) = cur {
        match tree.k(a) {
            K::Class | K::ObjectDeclaration => {
                if types::extends(f, a, &TILE_SERVICE, 0) {
                    return true;
                }
                if tree.child(a, K::SuperTypeList).is_some() || members(f, a).any(|m| tree.k(m) == K::Fun && f.name(m) == Some(&b"startActivityAndCollapse"[..])) {
                    return false;
                }
            }
            K::Block if tree.children(a).any(|c| tree.k(c) == K::Fun && f.name(c) == Some(&b"startActivityAndCollapse"[..])) => return false,
            // An extension function: its receiver comes first.
            K::Fun => {
                if let Some(t) = receiver_type(f, a) {
                    return types::type_ref_is(f, t, &TILE_SERVICE);
                }
            }
            K::FunctionLiteral if declares_one() || types::lambda_may_hide(f, a, b"startActivityAndCollapse") => return false,
            _ => {}
        }
        cur = tree.parent_of(a);
    }
    false
}

/// What one file says about the type of an expression: declared types, constructor calls, and the
/// names that lead to them. Used by the checks whose original asks lint for an expression's type
/// and that are still worth having where the file alone answers.
pub(super) mod types {
    use crate::rules::prelude::*;

    /// A class, and the ways an expression can visibly be of it.
    pub struct Ty {
        pub simple: &'static [u8],
        pub fq: &'static str,
        /// Methods of the class that return the receiver (or another instance of the class).
        pub fluent: &'static [&'static [u8]],
        /// Functions that return an instance of the class they are given as a class literal or a
        /// type argument: `getSystemService(X::class.java)`, `getSystemService<X>()`.
        pub class_literal_calls: &'static [&'static [u8]],
        /// Functions (by name and number of arguments) that return an instance of the class
        /// whatever their receiver (`getSharedPreferences(name, mode)`), unless the file declares
        /// a function of that name.
        pub returned_by: &'static [(&'static [u8], usize)],
    }

    /// The name a type reference names, without nullability or type arguments: `Intent` of
    /// `Intent?`, `a.b.C` of `a.b.C<T>`. `None` for function types and the like.
    pub fn type_name<'a>(f: &KtFile<'a>, type_ref: u32) -> Option<&'a [u8]> {
        let mut t = type_ref;
        loop {
            match f.tree.k(t) {
                K::TypeReference | K::NullableType => t = f.tree.first_child(t)?,
                K::UserType => break,
                _ => return None,
            }
        }
        let r = f.tok_range(t);
        let first = f.tok(r.start);
        let mut end = first.end;
        for i in r {
            let tk = f.tok(i);
            match tk.kind {
                T::Ident | T::Dot => end = tk.end,
                _ => break,
            }
        }
        Some(&f.src[first.start as usize..end as usize])
    }

    /// Whether a name written in this file (simple, aliased or fully qualified) is the class.
    pub fn names(f: &KtFile, written: &[u8], ty: &Ty) -> bool {
        if written.contains(&b'.') {
            return written == ty.fq.as_bytes();
        }
        refers_to(f, written, ty.fq)
    }

    pub fn type_ref_is(f: &KtFile, type_ref: u32, ty: &Ty) -> bool {
        type_name(f, type_ref).is_some_and(|n| names(f, n, ty))
    }

    /// What a name written at some place means, as far as the file can tell.
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum Found {
        /// This declaration of the file, for certain.
        Decl(u32),
        /// The file declares nothing by that name that the place can see.
        Nothing,
        /// The file declares one, but something the file does not show may come first: a member
        /// of an implicit receiver (a lambda's, an extension function's, or one a class inherits
        /// from a supertype), an explicitly imported declaration.
        Unsure,
    }

    /// Functions whose lambda has no receiver (or, called without one, `this` itself): a name in
    /// such a lambda resolves as it would outside it. The coroutine builders' receiver is a
    /// `CoroutineScope`, which brings only `coroutineContext` and `isActive`.
    const NO_RECEIVER: &[&[u8]] = &[
        b"let", b"also", b"takeIf", b"takeUnless", b"use", b"forEach", b"forEachIndexed", b"map", b"mapIndexed", b"mapNotNull",
        b"mapIndexedNotNull", b"flatMap", b"filter", b"filterNot", b"filterIndexed", b"any", b"all", b"none", b"count", b"first",
        b"firstOrNull", b"last", b"lastOrNull", b"find", b"findLast", b"single", b"singleOrNull", b"onEach", b"sortedBy",
        b"sortedByDescending", b"sortBy", b"sortByDescending", b"groupBy", b"associate", b"associateBy", b"associateWith", b"sumOf",
        b"maxByOrNull", b"minByOrNull", b"maxOf", b"minOf", b"fold", b"reduce", b"partition", b"distinctBy", b"indexOfFirst",
        b"indexOfLast", b"takeWhile", b"dropWhile", b"repeat", b"lazy", b"getOrElse", b"getOrPut", b"ifEmpty", b"ifBlank", b"removeAll",
        b"removeIf", b"retainAll", b"synchronized", b"thread", b"post", b"postDelayed", b"runOnUiThread", b"remember",
    ];
    const SCOPE_BUILDERS: &[&[u8]] = &[b"launch", b"async", b"withContext", b"coroutineScope", b"supervisorScope", b"runBlocking"];

    /// Whether a lambda may have a receiver whose members could hide `name`: anything but a lambda
    /// passed to one of the functions above (not redeclared by the file), or to `run`, `apply` or
    /// `runCatching` called without a receiver, or a listener's `setOn…Listener`/`addOn…Listener`.
    pub fn lambda_may_hide(f: &KtFile, literal: u32, name: &[u8]) -> bool {
        let tree = f.tree;
        let Some(lambda) = tree.parent_of(literal).filter(|&l| tree.k(l) == K::Lambda) else { return true };
        let mut a = lambda;
        let call = loop {
            let Some(p) = tree.parent_of(a) else { return true };
            match tree.k(p) {
                K::LambdaArgument | K::ValueArgument | K::ValueArgumentList | K::Labeled | K::Annotated => a = p,
                K::Call => break p,
                _ => return true,
            }
        };
        let Some(callee) = callee_name(f, call) else { return true };
        let qualified = tree.parent_of(call).is_some_and(|q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(call));
        let known = match callee {
            b"run" | b"apply" | b"runCatching" => !qualified,
            c if SCOPE_BUILDERS.contains(&c) => name != b"coroutineContext" && name != b"isActive",
            c if NO_RECEIVER.contains(&c) => true,
            c => c.len() > 13 && (c.starts_with(b"setOn") || c.starts_with(b"addOn")) && c.ends_with(b"Listener"),
        };
        !known || (0..tree.len()).any(|n| tree.k(n) == K::Fun && f.name(n) == Some(callee))
    }

    /// Whether a class or object brings members into scope that the file may not show: those it
    /// inherits from a supertype.
    fn inherits(f: &KtFile, class: u32) -> bool {
        f.tree.child(class, K::SuperTypeList).is_some()
    }

    /// A class's companion object, if it declares one.
    fn companion(f: &KtFile, class: u32) -> Option<u32> {
        members(f, class).find(|&m| f.tree.k(m) == K::ObjectDeclaration && is_companion(f, m))
    }

    /// Where the file declares the simple name used at `at`: the nearest local variable declared
    /// before it, parameter, property of an enclosing class, or top-level property. `None` when
    /// the file does not declare it (an inherited member, another file's declaration, `it`), or
    /// when greenlight cannot be sure the declaration it finds is the one the compiler picks (see
    /// `resolve_name_in`). The node is a `Property`, a `ValueParameter` or a `DestructuringEntry`.
    pub fn resolve_name(f: &KtFile, at: u32, name: &[u8]) -> Option<u32> {
        match resolve_name_in(f, at, name) {
            Found::Decl(d) => Some(d),
            _ => None,
        }
    }

    /// `resolve_name`, telling "not declared in this file" from "not sure". The compiler looks at
    /// every enclosing local scope first (blocks, parameters, `for` and `when` variables, lambda
    /// parameters: "locals win"), then the members of the implicit receivers from the innermost
    /// out (a lambda's receiver, an extension function's, each enclosing class with what it
    /// inherits and its companion), then the explicit imports and the top level. The file does
    /// not show what a lambda's receiver, an extension's receiver or a supertype declares, so a
    /// member or top-level declaration found past one of those is `Unsure`.
    pub fn resolve_name_in(f: &KtFile, at: u32, name: &[u8]) -> Found {
        resolve_name_scoped(f, at, name).0
    }

    /// `resolve_name_in`, and whether an implicit receiver whose members the file does not show
    /// (a lambda's, an extension's, a supertype's) lies between `at` and the file, so a name not
    /// found in the file may still be such a member rather than an import.
    pub fn resolve_name_scoped(f: &KtFile, at: u32, name: &[u8]) -> (Found, bool) {
        let tree = f.tree;
        let named = |d: u32| f.name(d) == Some(name);
        let entry = |c: u32| tree.children(c).find(|&e| tree.k(e) == K::DestructuringEntry && named(e));
        let mut child = at;
        // The node `child` was reached from: a class nested in the one being looked at.
        let mut grand = at;
        let mut cur = tree.parent_of(at);
        // A primary constructor's plain parameters are not visible in member functions.
        let mut in_member = false;
        // An implicit receiver whose members the file does not show lies between `at` and the
        // scope being looked at.
        let mut hidden = false;
        let mut scope_hidden = false;
        // The first member or top-level declaration found: locals further out still win.
        let mut member: Option<u32> = None;
        // A local found further out than a member found first: which one wins is not certain.
        let local = |d: u32, member: Option<u32>| if member.is_some() { Found::Unsure } else { Found::Decl(d) };
        while let Some(a) = cur {
            match tree.k(a) {
                K::Block | K::File => {
                    let top = tree.k(a) == K::File;
                    if top {
                        scope_hidden = hidden;
                    }
                    if top && member.is_none() {
                        if imports(f).any(|i| !i.star && i.local_name() == name) {
                            hidden = true;
                        }
                    }
                    let mut found = None;
                    for c in tree.children(a) {
                        if c >= child && !top {
                            break;
                        }
                        match tree.k(c) {
                            K::Property if named(c) => found = Some(c),
                            K::DestructuringDeclaration => {
                                if let Some(e) = entry(c) {
                                    found = Some(e);
                                }
                            }
                            _ => {}
                        }
                    }
                    if let Some(d) = found {
                        if top {
                            if member.is_none() {
                                member = Some(d);
                                if hidden {
                                    return (Found::Unsure, true);
                                }
                            }
                        } else {
                            return (local(d, member), hidden);
                        }
                    }
                }
                K::Fun | K::FunctionLiteral | K::SecondaryConstructor | K::PropertyAccessor | K::Catch => {
                    for p in value_params(f, a) {
                        if named(p) {
                            return (local(p, member), hidden);
                        }
                        // A lambda's destructured parameter `{ (a, b) -> … }`.
                        if let Some(e) = tree.child(p, K::DestructuringDeclaration).and_then(entry) {
                            return (local(e, member), hidden);
                        }
                    }
                    match tree.k(a) {
                        K::FunctionLiteral => hidden |= lambda_may_hide(f, a, name),
                        K::Catch => {}
                        _ => {
                            in_member = true;
                            if tree.k(a) == K::Fun && receiver_type(f, a).is_some() {
                                hidden = true;
                            }
                        }
                    }
                }
                K::For => {
                    for p in tree.children(a).filter(|&c| tree.k(c) == K::ValueParameter) {
                        if named(p) {
                            return (local(p, member), hidden);
                        }
                        if let Some(e) = tree.child(p, K::DestructuringDeclaration).and_then(entry) {
                            return (local(e, member), hidden);
                        }
                    }
                }
                // `when (val x = …)`: visible in the entries.
                K::When => {
                    if let Some(s) = tree.child(a, K::Property).filter(|&s| named(s) && s != child) {
                        return (local(s, member), hidden);
                    }
                }
                K::Class | K::ObjectDeclaration => {
                    if member.is_none() {
                        // A nested (not `inner`) class or an object declared in a class's body
                        // does not see that class's instance members, only its companion's.
                        let static_nested = tree.k(a) == K::Class
                            && tree.k(child) == K::ClassBody
                            && (tree.k(grand) == K::ObjectDeclaration || tree.k(grand) == K::Class && !f.has_modifier(grand, Soft::Inner));
                        let own = members(f, a).find(|&m| tree.k(m) == K::Property && named(m)).filter(|_| !static_nested);
                        let ctor = tree.child(a, K::PrimaryConstructor).filter(|_| !static_nested).and_then(|ctor| {
                            value_params(f, ctor).find(|&p| named(p) && (!in_member || f.own_token(p, T::Val).is_some() || f.own_token(p, T::Var).is_some()))
                        });
                        if let Some(d) = ctor.or(own) {
                            if hidden {
                                return (Found::Unsure, true);
                            }
                            member = Some(d);
                        } else {
                            if inherits(f, a) {
                                hidden = true;
                            }
                            if let Some(c) = companion(f, a).filter(|&c| c != child) {
                                if let Some(d) = members(f, c).find(|&m| tree.k(m) == K::Property && named(m)) {
                                    if hidden {
                                        return (Found::Unsure, true);
                                    }
                                    member = Some(d);
                                } else if inherits(f, c) {
                                    hidden = true;
                                }
                            }
                        }
                    }
                    in_member = false;
                }
                _ => {}
            }
            grand = child;
            child = a;
            cur = tree.parent_of(a);
        }
        let found = match member {
            Some(d) => Found::Decl(d),
            None => Found::Nothing,
        };
        (found, scope_hidden)
    }

    /// Where `this.name` leads at `at`: a property of the class `this` is, if the file shows
    /// that class and declares it there. `None` when `this` may be a lambda's or an extension's
    /// receiver, is labelled, or the property may be inherited.
    pub fn resolve_this_member(f: &KtFile, this: u32, name: &[u8]) -> Option<u32> {
        let tree = f.tree;
        if tree.child(this, K::LabelQualifier).is_some() {
            return None;
        }
        let mut cur = tree.parent_of(this);
        while let Some(a) = cur {
            match tree.k(a) {
                K::FunctionLiteral => return None,
                K::Fun if receiver_type(f, a).is_some() => return None,
                K::Class | K::ObjectDeclaration => {
                    if let Some(p) = members(f, a).find(|&m| tree.k(m) == K::Property && f.name(m) == Some(name)) {
                        return Some(p);
                    }
                    let ctor = tree.child(a, K::PrimaryConstructor)?;
                    return value_params(f, ctor).find(|&p| f.name(p) == Some(name) && (f.own_token(p, T::Val).is_some() || f.own_token(p, T::Var).is_some()));
                }
                _ => {}
            }
            cur = tree.parent_of(a);
        }
        None
    }

    /// The function of this file that an unqualified call at `at` names: a member of an enclosing
    /// class or a top-level function. `None` if the file has none, or more than one, by that name,
    /// or greenlight cannot be sure it is the one called (see `resolve_fun_in`).
    pub fn resolve_fun(f: &KtFile, at: u32, name: &[u8]) -> Option<u32> {
        match resolve_fun_in(f, at, name) {
            Found::Decl(d) => Some(d),
            _ => None,
        }
    }

    /// `resolve_fun`, telling "the file declares no such function" (`Nothing`: a library's or an
    /// inherited one) from "not sure" (`Unsure`): a local function by that name, an overload, or a
    /// member or top-level function past an implicit receiver the file does not show (see
    /// `resolve_name_in`).
    pub fn resolve_fun_in(f: &KtFile, at: u32, name: &[u8]) -> Found {
        let tree = f.tree;
        let mut cur = tree.parent_of(at);
        let mut hidden = false;
        while let Some(a) = cur {
            let scope = match tree.k(a) {
                K::Class | K::ObjectDeclaration => tree.child(a, K::ClassBody),
                K::File => Some(a),
                K::Block => {
                    // A local function.
                    if tree.children(a).any(|c| tree.k(c) == K::Fun && f.name(c) == Some(name)) {
                        return Found::Unsure;
                    }
                    None
                }
                K::FunctionLiteral => {
                    hidden |= lambda_may_hide(f, a, name);
                    None
                }
                K::Fun if receiver_type(f, a).is_some() => {
                    hidden = true;
                    None
                }
                _ => None,
            };
            if let Some(s) = scope {
                if tree.k(a) == K::File && imports(f).any(|i| !i.star && i.local_name() == name) {
                    hidden = true;
                }
                let mut found = tree.children(s).filter(|&c| tree.k(c) == K::Fun && f.name(c) == Some(name));
                if let Some(first) = found.next() {
                    return if hidden || found.next().is_some() { Found::Unsure } else { Found::Decl(first) };
                }
                if tree.k(a) != K::File {
                    if inherits(f, a) {
                        hidden = true;
                    }
                    if let Some(c) = companion(f, a) {
                        let mut found = members(f, c).filter(|&m| tree.k(m) == K::Fun && f.name(m) == Some(name));
                        if let Some(first) = found.next() {
                            return if hidden || found.next().is_some() { Found::Unsure } else { Found::Decl(first) };
                        }
                        if inherits(f, c) {
                            hidden = true;
                        }
                    }
                }
            }
            cur = tree.parent_of(a);
        }
        Found::Nothing
    }

    /// Whether the file itself shows that an expression is of the class.
    pub fn has_type(f: &KtFile, e: u32, ty: &Ty, depth: u32) -> bool {
        if depth > 8 {
            return false;
        }
        let tree = f.tree;
        let e = deparenthesize(f, e);
        match tree.k(e) {
            K::Postfix => f.op_kind(e) == T::ExclExcl && tree.first_child(e).is_some_and(|c| has_type(f, c, ty, depth + 1)),
            K::Binary => {
                // `x ?: return`, `x ?: y`.
                if f.op_kind(e) != T::Elvis {
                    return false;
                }
                let (Some(l), Some(r)) = (tree.first_child(e), tree.last_child(e)) else { return false };
                has_type(f, l, ty, depth + 1) && (matches!(tree.k(r), K::Return | K::Throw | K::Break | K::Continue) || has_type(f, r, ty, depth + 1))
            }
            K::BinaryWithType => tree.child(e, K::TypeReference).is_some_and(|t| type_ref_is(f, t, ty)),
            K::Call => {
                let Some(callee) = callee_name(f, e) else { return false };
                if call_gives(f, e, callee, ty) {
                    return true;
                }
                // A constructor call, or a function of this file declared to return the class.
                if callee == ty.simple || imported(f, callee).is_some() {
                    if names(f, callee, ty) {
                        return true;
                    }
                }
                match resolve_fun_in(f, e, callee) {
                    Found::Decl(fun) => fun_returns(f, fun, ty, depth),
                    Found::Nothing => returned_by(f, e, callee, ty),
                    Found::Unsure => false,
                }
            }
            K::DotQualified | K::SafeQualified => {
                let Some((recv, sel)) = qualified_parts(f, e) else { return false };
                match tree.k(sel) {
                    K::Call => {
                        let Some(callee) = callee_name(f, sel) else { return false };
                        if call_gives(f, sel, callee, ty) {
                            return true;
                        }
                        // `android.content.Intent(…)`.
                        if callee == ty.simple && ty.fq.len() > callee.len() && f.text(recv) == &ty.fq.as_bytes()[..ty.fq.len() - callee.len() - 1] {
                            return true;
                        }
                        if returned_by(f, sel, callee, ty) && !declares_fun(f, callee) {
                            return true;
                        }
                        // `Holder.prefs(context)`: a function of an object of this file.
                        if tree.k(recv) == K::NameRef {
                            if let Some(fun) = object_named(f, f.text(recv)).and_then(|o| member_fun(f, o, callee)) {
                                return fun_returns(f, fun, ty, depth);
                            }
                        }
                        let keeps_receiver = ty.fluent.contains(&callee)
                            // `apply { … }` and `also { … }` return their receiver.
                            || ((callee == b"apply" || callee == b"also") && tree.child(sel, K::LambdaArgument).is_some() && value_args(f, sel).next().is_none());
                        keeps_receiver && has_type(f, recv, ty, depth + 1)
                    }
                    // `this.x`: a member, never a local.
                    K::NameRef if tree.k(recv) == K::This => resolve_this_member(f, recv, f.text(sel)).is_some_and(|d| decl_has_type(f, d, ty, depth)),
                    _ => false,
                }
            }
            K::NameRef => name_has_type(f, e, ty, depth),
            _ => false,
        }
    }

    fn fun_returns(f: &KtFile, fun: u32, ty: &Ty, depth: u32) -> bool {
        match return_type(f, fun) {
            Some(t) => type_ref_is(f, t, ty),
            None => body_block(f, fun).is_none() && body_expression(f, fun).is_some_and(|b| has_type(f, b, ty, depth + 1)),
        }
    }

    fn returned_by(f: &KtFile, call: u32, callee: &[u8], ty: &Ty) -> bool {
        ty.returned_by.iter().any(|&(name, n)| name == callee && value_args(f, call).count() == n && f.tree.child(call, K::LambdaArgument).is_none())
    }

    /// Whether the file declares a function by this name anywhere.
    fn declares_fun(f: &KtFile, name: &[u8]) -> bool {
        (0..f.tree.len()).any(|n| f.tree.k(n) == K::Fun && f.name(n) == Some(name))
    }

    /// A top-level object of this file, by name.
    fn object_named(f: &KtFile, name: &[u8]) -> Option<u32> {
        f.tree.children(0).find(|&c| f.tree.k(c) == K::ObjectDeclaration && f.name(c) == Some(name))
    }

    /// The only member function of a class or object by this name.
    fn member_fun(f: &KtFile, class: u32, name: &[u8]) -> Option<u32> {
        let mut found = members(f, class).filter(|&m| f.tree.k(m) == K::Fun && f.name(m) == Some(name));
        let first = found.next()?;
        found.next().is_none().then_some(first)
    }

    /// `getSystemService(X::class.java)` and `getSystemService<X>()`.
    fn call_gives(f: &KtFile, call: u32, callee: &[u8], ty: &Ty) -> bool {
        if !ty.class_literal_calls.contains(&callee) {
            return false;
        }
        let tree = f.tree;
        if let Some(targs) = tree.child(call, K::TypeArgumentList) {
            return tree.descendants(targs).any(|t| tree.k(t) == K::TypeReference && tree.parent_of(t).is_some_and(|p| tree.k(p) == K::TypeProjection) && type_ref_is(f, t, ty));
        }
        value_args(f, call).any(|a| {
            let Some(x) = arg_expression(f, a) else { return false };
            // X::class.java
            tree.k(x) == K::DotQualified
                && tree.last_child(x).is_some_and(|j| f.text(j) == b"java")
                && tree.first_child(x).is_some_and(|c| tree.k(c) == K::ClassLiteral && tree.first_child(c).is_some_and(|n| names(f, f.text(n), ty)))
        })
    }

    fn name_has_type(f: &KtFile, name_ref: u32, ty: &Ty, depth: u32) -> bool {
        let Some(decl) = resolve_name(f, name_ref, f.text(name_ref)) else { return false };
        decl_has_type(f, decl, ty, depth)
    }

    /// Whether a declaration found by `resolve_name` is of the class: by its declared type, else
    /// by its initializer.
    pub fn decl_has_type(f: &KtFile, decl: u32, ty: &Ty, depth: u32) -> bool {
        if let Some(t) = declared_type(f, decl) {
            return type_ref_is(f, t, ty);
        }
        f.tree.k(decl) == K::Property && initializer(f, decl).is_some_and(|i| has_type(f, i, ty, depth + 1))
    }

    /// Whether a class or object of this file is the class `ty` names or extends it, directly or
    /// through other classes of the file.
    pub fn extends(f: &KtFile, class: u32, ty: &Ty, depth: u32) -> bool {
        let tree = f.tree;
        let Some(list) = tree.child(class, K::SuperTypeList) else { return false };
        for entry in tree.children(list) {
            let Some(t) = tree.child(entry, K::TypeReference) else { continue };
            let Some(name) = type_name(f, t) else { continue };
            if names(f, name, ty) {
                return true;
            }
            if depth < 8 && !name.contains(&b'.') && imported(f, name).is_none() {
                if let Some(base) = class_named(f, name) {
                    if base != class && extends(f, base, ty, depth + 1) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// A top-level class of this file, by name.
    pub fn class_named(f: &KtFile, name: &[u8]) -> Option<u32> {
        f.tree.children(0).find(|&c| f.tree.k(c) == K::Class && f.name(c) == Some(name))
    }

    /// Whether an expression is a name declared in this file with the type of a class of this
    /// file that extends `ty`.
    pub fn has_subclass_type(f: &KtFile, e: u32, ty: &Ty) -> bool {
        if f.tree.k(e) != K::NameRef {
            return false;
        }
        let Some(decl) = resolve_name(f, e, f.text(e)) else { return false };
        let Some(t) = declared_type(f, decl) else { return false };
        let Some(name) = type_name(f, t) else { return false };
        !name.contains(&b'.') && imported(f, name).is_none() && class_named(f, name).is_some_and(|c| extends(f, c, ty, 0))
    }
}
