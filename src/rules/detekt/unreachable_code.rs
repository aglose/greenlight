//! detekt `UnreachableCode` (potential-bugs).
//!
//! detekt source: detekt-rules-potential-bugs/src/main/kotlin/dev/detekt/rules/potentialbugs/UnreachableCode.kt
//! Default options: {}
//!
//! A rule of the second pass. detekt reports every expression the compiler puts one of two
//! warnings on:
//!
//! - `UNREACHABLE_CODE`. The compiler reports the outermost elements of its own tree that are
//!   never reached, each once, and nothing inside one: every statement after a jump (`return`,
//!   `throw`, `break`, `continue`, a call of type `Nothing`, `null!!`, an `if` or an exhaustive
//!   `when` all of whose branches jump, a `while (true)` without `break`, `run { return }`), a
//!   declaration at its first modifier. A call, an operator, a `return` or a variable is such an
//!   element when what it is made of never completes (`println(return 1)`, `val x = TODO()`);
//!   a loop or a `try` is one when it is never entered; an `if`, a `when`, `&&`, `||` and a
//!   block are none (their conditions and the statements of their branches are reported one by
//!   one), and of a `for` its range is reported too. The compiler looks in the bodies of
//!   functions and property accessors, and in what is nested in them (lambdas, default values,
//!   local functions, local classes with their initializers); not in a class's initializer
//!   blocks, its constructors or the initializers of its properties. The functions of a local
//!   class or of an object expression are not reached when its initializers never complete.
//! - `USELESS_ELVIS`: `a ?: b` where the type of `a`, smart casts applied, cannot be `null`.
//!
//! Where either warning is suppressed for the compiler (`@Suppress("UNREACHABLE_CODE")`,
//! `@Suppress("USELESS_ELVIS")`, `@Suppress("warnings")`) there is nothing to report.
//!
//! Both come from the resolver's flow typing (`Sem::reach`, `Sem::flow_type`). Where it does not
//! know whether a place is reached (after a call it cannot resolve, which may be of type
//! `Nothing`), the rule goes no further in: what the compiler would report there depends on it.

use crate::rules::prelude::*;
use crate::sem::flow::{compiler_suppressed, Nn, Reach};
use crate::sem::fx::{FxMap, FxSet};
use crate::sem::stub::{nothing_text, NothingNames};
use crate::sem::ty::{Null, Ty};
use crate::sem::Sem;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "UnreachableCode",
    origin: Origin::Detekt,
    set: "potential-bugs",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

#[derive(Default)]
pub struct Rule;

const MESSAGE: &str = "This expression is unreachable code which should either be used or removed.";

/// The functions and accessors whose bodies the compiler looks in: those of the file, of its
/// classes and of their properties.
fn roots(f: &KtFile, n: u32, out: &mut Vec<u32>) {
    for c in f.tree.children(n) {
        match f.tree.k(c) {
            K::Fun | K::PropertyAccessor => out.push(c),
            K::Class | K::ObjectDeclaration | K::ClassBody | K::EnumEntry | K::Property => roots(f, c, out),
            _ => {}
        }
    }
}

fn is_statement(k: K) -> bool {
    is_expression(k) || matches!(k, K::Property | K::Class | K::ObjectDeclaration | K::DestructuringDeclaration | K::TypeAlias)
}

fn below(cx: &mut Sem, n: u32, dead: &mut Vec<u32>) {
    let f = cx.f;
    let end = f.tree.end[n as usize];
    let mut c = n + 1;
    while c < end {
        let next = f.tree.end[c as usize];
        visit(cx, c, dead);
        c = next;
    }
}

fn visit(cx: &mut Sem, n: u32, dead: &mut Vec<u32>) {
    let f = cx.f;
    match f.tree.k(n) {
        // None of these is an element the compiler reports: what they hold is.
        K::Block | K::If | K::When | K::Parenthesized | K::Labeled | K::Annotated => below(cx, n, dead),
        K::Binary if matches!(f.op_kind(n), T::AndAnd | T::OrOr) => below(cx, n, dead),
        K::For => match cx.reach(n) {
            Reach::Dead => {
                dead.push(n);
                if let Some(r) = f.tree.child(n, K::LoopRange) {
                    below(cx, r, dead);
                }
            }
            Reach::Alive => below(cx, n, dead),
            Reach::Maybe => {}
        },
        K::TypeReference | K::ModifierList | K::TypeParameterList | K::TypeArgumentList => {}
        // The members of a local class or of an object expression are no elements either:
        // their bodies and initializers are.
        K::Property | K::Fun if f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::ClassBody) => below(cx, n, dead),
        k if is_statement(k) => match cx.reach(n) {
            Reach::Dead => dead.push(n),
            Reach::Alive => below(cx, n, dead),
            Reach::Maybe => {}
        },
        _ => below(cx, n, dead),
    }
}

// --- which bodies can have dead code at all ------------------------------------------------------
//
// Walking a body's flow resolves every call in it, which costs much more than the rule's other
// work. Code is dead only after something that never completes: `return`, `throw`, `break`,
// `continue`, `null!!`, `while (true)`, or a call or read of type `Nothing`. A body none of
// whose such places has code after it (each is the last thing done on its path: the last
// statement of a block, a branch of an `if` or `when` another branch of which completes, the
// right of `?:`, `&&` or `||`, …) is all reached, and is not walked. A call can be of type
// `Nothing` only by a declaration of that type (or a type inferred from one, which then shows in
// the body), so a name is suspect only when some declaration of it may have one
// (`World::nothing_names`, `World::lib_may_be_nothing`, and the file's own below).

/// The names whose use in a file may be of type `Nothing`.
struct Suspects<'w> {
    project: &'w NothingNames,
    /// The file's own declarations (members, locals, parameters, and those without a declared
    /// type whose value may never complete).
    file: FxSet<Box<[u8]>>,
    /// Variables given `null` somewhere in the file (`val x: T? = null`, `x = null`): smart
    /// cast to `Nothing?` there, whatever their declared type.
    nulls: FxSet<Box<[u8]>>,
    lib: FxMap<Box<[u8]>, bool>,
}

fn suspect_name(cx: &mut Sem, s: &mut Suspects, t: &[u8]) -> bool {
    let Ok(name) = std::str::from_utf8(t) else { return true };
    if s.project.types.contains(name) || s.project.names.contains(name) || s.file.contains(t) {
        return true;
    }
    if let Some(&b) = s.lib.get(t) {
        return b;
    }
    let b = cx.w.lib_may_be_nothing(cx.fs, name);
    s.lib.insert(t.into(), b);
    b
}

/// A place after which nothing may be reached.
fn is_suspect(cx: &mut Sem, s: &mut Suspects, n: u32) -> bool {
    let f = cx.f;
    match f.tree.k(n) {
        K::Return | K::Throw | K::Break | K::Continue => true,
        K::Postfix => f.op_kind(n) == T::ExclExcl && f.tree.first_child(n).is_some_and(|c| f.tree.k(deparenthesize(f, c)) == K::Null),
        // (Not the name of a named argument.)
        K::NameRef => {
            let p = f.tree.parent_of(n);
            if p.is_some_and(|p| f.tree.k(p) == K::ValueArgumentName) {
                return false;
            }
            let t = crate::sem::name_b(f.text(n));
            // `x!!` where `x` is known to be `null` never completes.
            let asserted = p.is_some_and(|p| f.tree.k(p) == K::Postfix && f.op_kind(p) == T::ExclExcl);
            if std::str::from_utf8(t).is_ok_and(|t| s.project.types.contains(t)) || (asserted && s.nulls.contains(t)) {
                return true;
            }
            if !suspect_name(cx, s, t) {
                return false;
            }
            // A name some declaration of which is of type `Nothing`: whether this use is (where
            // the resolver cannot tell, neither can the flow, which then leaves the rest unknown,
            // not dead).
            let e = match p {
                Some(p) if f.tree.k(p) == K::Call && f.tree.first_child(p) == Some(n) => p,
                Some(p) if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.first_child(p) != Some(n) => p,
                _ => n,
            };
            let t = cx.type_of(e);
            matches!(&t, Ty::Class { fq, null, .. } if &**fq == "kotlin.Nothing" && (asserted || *null == Null::NotNull))
        }
        _ => false,
    }
}

/// Whether the value of `e` may be of type `Nothing` (or `Nothing?`, or a function returning
/// one): what a declaration without a type gets from it.
fn value_may_be_nothing(cx: &mut Sem, s: &mut Suspects, e: u32, depth: u32) -> bool {
    let f = cx.f;
    if depth > 16 {
        return true;
    }
    let e = deparenthesize(f, e);
    let last_of = |b: u32| f.tree.last_child(b);
    match f.tree.k(e) {
        K::Return | K::Throw | K::Break | K::Continue | K::Null => true,
        K::NameRef => is_suspect(cx, s, e),
        K::Postfix => is_suspect(cx, s, e) || (f.op_kind(e) == T::ExclExcl && f.tree.first_child(e).is_some_and(|c| value_may_be_nothing(cx, s, c, depth + 1))),
        K::Labeled | K::Annotated => f.tree.last_child(e).is_some_and(|c| value_may_be_nothing(cx, s, c, depth + 1)),
        K::Block => last_of(e).is_some_and(|c| value_may_be_nothing(cx, s, c, depth + 1)),
        K::Lambda => f.tree.child(e, K::FunctionLiteral).and_then(|l| f.tree.child(l, K::Block)).is_some_and(|b| value_may_be_nothing(cx, s, b, depth + 1)),
        K::If => {
            let (Some(th), Some(el)) = (f.tree.child(e, K::Then), f.tree.child(e, K::Else)) else { return false };
            last_of(th).is_some_and(|c| value_may_be_nothing(cx, s, c, depth + 1))
                && last_of(el).is_some_and(|c| value_may_be_nothing(cx, s, c, depth + 1))
        }
        K::When => {
            let end = f.tree.end[e as usize];
            let mut w = e + 1;
            while w < end {
                let next = f.tree.end[w as usize];
                if f.tree.k(w) == K::WhenEntry && !last_of(w).is_some_and(|x| value_may_be_nothing(cx, s, x, depth + 1)) {
                    return false;
                }
                w = next;
            }
            true
        }
        K::Try => {
            let end = f.tree.end[e as usize];
            let mut b = e + 1;
            while b < end {
                let next = f.tree.end[b as usize];
                if matches!(f.tree.k(b), K::Block | K::Catch) {
                    let blk = if f.tree.k(b) == K::Catch { f.tree.child(b, K::Block) } else { Some(b) };
                    if !blk.is_some_and(|blk| value_may_be_nothing(cx, s, blk, depth + 1)) {
                        return false;
                    }
                }
                b = next;
            }
            true
        }
        K::Binary if f.op_kind(e) == T::Elvis => f.tree.first_child(e).is_some_and(|l| value_may_be_nothing(cx, s, l, depth + 1)),
        // A call: of such a function, or inferred from what it is given.
        K::Call | K::DotQualified | K::SafeQualified => {
            let call = if f.tree.k(e) == K::Call { Some(e) } else { f.tree.children(e).nth(1) };
            let Some(call) = call else { return false };
            if f.tree.k(call) == K::NameRef {
                return is_suspect(cx, s, call);
            }
            if f.tree.k(call) != K::Call {
                return false;
            }
            if f.tree.first_child(call).is_some_and(|c| is_suspect(cx, s, c)) {
                return true;
            }
            if let Some(list) = f.tree.child(call, K::ValueArgumentList) {
                let end = f.tree.end[list as usize];
                let mut arg = list + 1;
                while arg < end {
                    let next = f.tree.end[arg as usize];
                    if f.tree.k(arg) == K::ValueArgument {
                        if let Some(ae) = arg_expression(f, arg) {
                            if f.tree.k(deparenthesize(f, ae)) != K::Null && value_may_be_nothing(cx, s, ae, depth + 1) {
                                return true;
                            }
                        }
                    }
                    arg = next;
                }
            }
            if let Some(la) = f.tree.child(call, K::LambdaArgument).and_then(|a| f.tree.first_child(a)) {
                if value_may_be_nothing(cx, s, la, depth + 1) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

fn suspects<'w>(cx: &mut Sem<'w>) -> Suspects<'w> {
    let f = cx.f;
    let project = cx.w.nothing_names();
    let mut s = Suspects { project, file: FxSet::default(), nulls: FxSet::default(), lib: FxMap::default() };
    let mut untyped: Vec<(Box<[u8]>, u32)> = Vec::new();
    for n in 0..f.tree.len() as u32 {
        let k = f.tree.k(n);
        if k == K::Binary && f.op_kind(n) == T::Eq {
            let mut kids = f.tree.children(n).filter(|&c| f.tree.k(c) != K::OperationRef);
            if let (Some(l), Some(r)) = (kids.next(), kids.next()) {
                let l = deparenthesize(f, l);
                if f.tree.k(deparenthesize(f, r)) == K::Null && f.tree.k(l) == K::NameRef {
                    s.nulls.insert(crate::sem::name_b(f.text(l)).into());
                }
            }
            continue;
        }
        if k == K::Property && initializer(f, n).is_some_and(|i| f.tree.k(deparenthesize(f, i)) == K::Null) {
            if let Some(name) = f.name(n) {
                s.nulls.insert(crate::sem::name_b(name).into());
            }
        }
        if !matches!(k, K::Fun | K::Property | K::ValueParameter) {
            continue;
        }
        let Some(name) = f.name(n) else { continue };
        let ty = if k == K::ValueParameter { f.tree.child(n, K::TypeReference) } else { crate::sem::stub::receiver_and_type(f, n).1 };
        match ty {
            Some(t) => {
                if nothing_text(f.text_str(t), &project.types) {
                    s.file.insert(crate::sem::name_b(name).into());
                }
            }
            // Its value's type: of its initializer, its delegate, its getter, its body.
            None if k == K::Property => {
                let delegate = f.tree.child(n, K::PropertyDelegate).and_then(|d| f.tree.children(d).find(|&c| is_expression(f.tree.k(c))));
                let getter = f.tree.children(n).find(|&a| f.tree.k(a) == K::PropertyAccessor && crate::sem::stub::is_getter(f, a)).and_then(|a| body_expression(f, a).or_else(|| f.tree.child(a, K::Block)));
                if let Some(v) = initializer(f, n).or(delegate).or(getter) {
                    untyped.push((crate::sem::name_b(name).into(), v));
                }
            }
            None if k == K::Fun => {
                if let Some(v) = body_expression(f, n) {
                    untyped.push((crate::sem::name_b(name).into(), v));
                }
            }
            None => {}
        }
    }
    loop {
        let mut more = false;
        for (name, v) in &untyped {
            if s.file.contains(name) {
                continue;
            }
            if value_may_be_nothing(cx, &mut s, *v, 0) {
                s.file.insert(name.clone());
                more = true;
            }
        }
        if !more {
            return s;
        }
    }
}

/// The label a `return@label` in this lambda's body leaves it by.
fn lambda_label<'f>(f: &'f KtFile, lambda: u32) -> Option<&'f [u8]> {
    let mut x = lambda;
    loop {
        let p = f.tree.parent_of(x)?;
        match f.tree.k(p) {
            K::Labeled => return f.tree.child(p, K::LabelQualifier).map(|q| crate::sem::name_b(f.text(q).strip_suffix(b"@").unwrap_or(f.text(q)))),
            K::Parenthesized | K::LambdaArgument | K::ValueArgument | K::ValueArgumentList => x = p,
            K::Call => return callee_name(f, p).map(crate::sem::name_b),
            _ => return None,
        }
    }
}

/// Whether nothing is done after the suspect place `c0` on its path out of `root`.
fn is_last(f: &KtFile, c0: u32, root: u32, has: &dyn Fn(u32) -> bool) -> bool {
    let label = (f.tree.k(c0) == K::Return).then(|| f.tree.child(c0, K::LabelQualifier)).flatten().map(|q| crate::sem::name_b(f.text(q).strip_prefix(b"@").unwrap_or(f.text(q))));
    let mut c = c0;
    loop {
        if c == root {
            return true;
        }
        let Some(p) = f.tree.parent_of(c) else { return true };
        let first = f.tree.first_child(p) == Some(c);
        match f.tree.k(p) {
            K::Block => {
                if f.tree.last_child(p) != Some(c) {
                    return false;
                }
                c = p;
            }
            K::Parenthesized | K::Labeled | K::Annotated => c = p,
            K::Then | K::Else => {
                let Some(i) = f.tree.parent_of(p) else { return false };
                let other = f.tree.child(i, if f.tree.k(p) == K::Then { K::Else } else { K::Then });
                match other {
                    None => return true,
                    Some(o) if !has(o) => return true,
                    Some(_) => c = i,
                }
            }
            K::WhenEntry => {
                if f.tree.last_child(p) != Some(c) || matches!(f.tree.k(c), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern | K::WhenGuard) {
                    return false;
                }
                let Some(w) = f.tree.parent_of(p) else { return false };
                if f.tree.children(w).any(|e| e != p && f.tree.k(e) == K::WhenEntry && !has(e)) {
                    return true;
                }
                c = w;
            }
            // A `for` or `while` may run its body no time at all.
            K::Body => return f.tree.parent_of(p).is_some_and(|l| matches!(f.tree.k(l), K::For | K::While)),
            K::Binary => {
                if first {
                    return false;
                }
                return match f.op_kind(p) {
                    T::AndAnd | T::OrOr => true,
                    T::Elvis => f.tree.first_child(p).is_some_and(|l| f.tree.k(deparenthesize(f, l)) != K::Null),
                    _ => false,
                };
            }
            K::SafeQualified => return !first,
            K::DotQualified | K::Call => {
                if !first == (f.tree.k(p) == K::Call) {
                    return false;
                }
                c = p;
            }
            K::FunctionLiteral => {
                let Some(lambda) = f.tree.parent_of(p) else { return false };
                if label.is_some() && label == lambda_label(f, lambda) {
                    return true;
                }
                // Run on the spot, it may leave the call it is given to.
                let mut x = lambda;
                loop {
                    let Some(q) = f.tree.parent_of(x) else { return false };
                    match f.tree.k(q) {
                        K::Labeled | K::Parenthesized | K::LambdaArgument | K::ValueArgument | K::ValueArgumentList => x = q,
                        K::Call => break,
                        _ => return false,
                    }
                }
                c = f.tree.parent_of(x).unwrap_or(root);
            }
            K::Fun | K::PropertyAccessor | K::SecondaryConstructor => return true,
            _ => return false,
        }
    }
}

/// Fast candidate check for `is_suspect`: returns `Some(true)` if definitely suspect without
/// type resolution, `Some(false)` if definitely not suspect, or `None` if `NameRef` needs
/// `cx.type_of` confirmation.
fn suspect_candidate(cx: &mut Sem, s: &mut Suspects, n: u32) -> Option<bool> {
    let f = cx.f;
    match f.tree.k(n) {
        K::Return | K::Throw | K::Break | K::Continue => Some(true),
        K::Postfix => Some(f.op_kind(n) == T::ExclExcl && f.tree.first_child(n).is_some_and(|c| f.tree.k(deparenthesize(f, c)) == K::Null)),
        K::NameRef => {
            let p = f.tree.parent_of(n);
            if p.is_some_and(|p| f.tree.k(p) == K::ValueArgumentName) {
                return Some(false);
            }
            let t = crate::sem::name_b(f.text(n));
            let asserted = p.is_some_and(|p| f.tree.k(p) == K::Postfix && f.op_kind(p) == T::ExclExcl);
            if std::str::from_utf8(t).is_ok_and(|t| s.project.types.contains(t)) || (asserted && s.nulls.contains(t)) {
                return Some(true);
            }
            if !suspect_name(cx, s, t) {
                return Some(false);
            }
            None
        }
        _ => Some(false),
    }
}

/// Whether the flow of `root` may find some of it dead.
fn may_have_dead(cx: &mut Sem, s: &mut Suspects, root: u32) -> bool {
    let f = cx.f;
    let end = f.tree.end[root as usize];
    // Phase 1: collect definite syntactic suspects and unverified `NameRef` candidates without
    // calling `cx.type_of`. If even treating every candidate as `Nothing` leaves nothing after
    // any of them (`is_last` is true for all), skip type resolution completely.
    let mut places: Vec<(u32, bool)> = Vec::new();
    let mut any_unverified = false;
    for n in root..end {
        if matches!(f.tree.k(n), K::While | K::DoWhile) {
            let cond = f.tree.child(n, K::Condition).and_then(|c| f.tree.first_child(c)).map(|c| deparenthesize(f, c));
            if cond.is_some_and(|c| f.tree.k(c) == K::BoolConst && f.text(c) == b"true") {
                return true;
            }
        }
        match suspect_candidate(cx, s, n) {
            Some(true) => places.push((n, true)),
            Some(false) => {}
            None => {
                places.push((n, false));
                any_unverified = true;
            }
        }
    }
    if places.is_empty() {
        return false;
    }
    let has_all = |a: u32| {
        let i = places.partition_point(|&(c, _)| c < a);
        i < places.len() && places[i].0 < f.tree.end[a as usize]
    };
    if !places.iter().any(|&(c, _)| !is_last(f, c, root, &has_all)) {
        return false;
    }
    if !any_unverified {
        return true;
    }
    // Phase 2: resolve only the unverified `NameRef` candidates in this body and re-check `is_last`.
    let mut verified: Vec<u32> = Vec::with_capacity(places.len());
    for (n, sure) in places {
        if sure || is_suspect(cx, s, n) {
            verified.push(n);
        }
    }
    let has = |a: u32| {
        let i = verified.partition_point(|&c| c < a);
        i < verified.len() && verified[i] < f.tree.end[a as usize]
    };
    verified.iter().any(|&c| !is_last(f, c, root, &has))
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Sem, out: &mut Sink) {
        let f = cx.f;
        let mut bodies = Vec::new();
        roots(f, 0, &mut bodies);
        let mut found: Vec<u32> = Vec::new();
        let mut s: Option<Suspects> = None;
        for b in bodies {
            let s = s.get_or_insert_with(|| suspects(cx));
            if may_have_dead(cx, s, b) {
                below(cx, b, &mut found);
            }
        }
        found.retain(|&n| !compiler_suppressed(f, n, "UNREACHABLE_CODE"));
        for n in 0..f.tree.len() as u32 {
            if f.tree.k(n) != K::Binary || f.op_kind(n) != T::Elvis {
                continue;
            }
            let Some(left) = f.tree.first_child(n) else { continue };
            if !found.contains(&n) && cx.may_be_not_null(left) && cx.flow_type(left).nn == Nn::NotNull && !compiler_suppressed(f, n, "USELESS_ELVIS") {
                found.push(n);
            }
        }
        found.sort_unstable();
        for n in found {
            out.node(f, n, MESSAGE);
        }
    }
}
