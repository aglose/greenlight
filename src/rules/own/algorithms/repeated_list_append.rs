//! `acc = acc + x` or `acc += x` in a loop, on a local `var acc: List<T>` or `var s: String`:
//! each iteration copies everything gathered so far (`Collection.plus` builds a new `ArrayList`,
//! `String.plus` a new string), O(n²) over the loop. Heuristic (a loop over a few pages or
//! retries is fine), so it runs only when named.
//!
//! Reports only where the variable is a local `var` without a delegate whose type is exactly
//! `List<T>` (not a Java collection of unknown mutability) with every `+` the standard library's
//! `kotlin.collections.plus`, or exactly non-null `String` with no `CharArray` appended (`String +
//! CharArray` prints `[C@…`, `append(CharArray)` the characters); the assignment runs once per
//! iteration of a loop (`ask::innermost_loop`) that does not declare the variable; in that loop
//! the variable is only assigned and read as the left end of its own `+` chain (another read
//! would see a snapshot); nowhere in its scope is it read by a lambda, an object or a local
//! function, except a lambda passed to an inline function of the standard library (it could be
//! read later); and the loop has no small constant bound (a `for` over a range of literals or
//! constants of at most 8 steps, `repeat(n)` with such an `n`, `listOf(…)`/`arrayOf(…)`/
//! `setOf(…)` of at most 8 arguments). A constant whose value is not in the project counts as
//! small (silent).
//!
//! Deviation from the specification: a lambda capturing the variable is allowed only when passed
//! to an inline function of the standard library (the specification allows its `REPEATING` and
//! `IN_PLACE` tables, which include `Sequence` operations whose lambdas are kept): stricter.

use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::{stub::flag, Local};

pub static META: RuleMeta = RuleMeta {
    id: "RepeatedListAppend",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Rebuilding a `List` or `String` from itself plus one more piece on every iteration copies everything gathered so far each time.",
    rationale: "`list + x` creates a new `ArrayList` and copies the whole list into it (`Collection.plus` in the standard library), and `s + x` copies the whole string, so a loop that does this n times copies O(n²) elements or characters. A `MutableList` or `StringBuilder` grows in amortised O(1) per append. This matters when the loop can run many times; for a few iterations the copies are harmless.",
    how_to_fix: "Declare a `MutableList` (or `StringBuilder`) before the loop, replace `acc += x`/`acc = acc + x` in the loop with `acc.add(x)` (`acc.addAll(xs)` when `x` is a collection) or `sb.append(x)`, and after the loop use it as the `List` (or call `toString()`). `buildList { … }`/`buildString { … }` around the loop does both. Keep the copying version when each intermediate value is published (to a `StateFlow`, Compose state or a callback) and must not change afterwards.",
    before: "fun trimmed(items: List<String>): List<String> {\n    var out: List<String> = emptyList()\n    for (s in items) out = out + s.trim()\n    return out\n}\n\nfun joined(words: List<String>): String {\n    var s = \"\"\n    for (w in words) s += w\n    return s\n}\n",
    after: "fun trimmed(items: List<String>): List<String> = buildList {\n    for (s in items) add(s.trim())\n}\n\nfun joined(words: List<String>): String = buildString {\n    for (w in words) append(w)\n}\n",
    autofix: Autofix::None,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// The standard library's packages whose inline functions run a lambda in place or per element
/// and do not keep it.
const STDLIB: &[&str] = &["kotlin", "kotlin.collections", "kotlin.sequences", "kotlin.text", "kotlin.io"];

/// At most this many iterations is a small loop.
const SMALL: i64 = 8;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Binary]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        // `V += E` or `V = V + E₁ + …`.
        let Some((target, op, appended)) = append(f, n) else { return };
        let name = ident(f, target);
        let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(target, f.text(target)) else { return };
        if tree.k(decl) != K::Property || f.own_token(decl, T::Var).is_none() || tree.child(decl, K::PropertyDelegate).is_some() || !tree.parent_of(decl).is_some_and(|b| tree.k(b) == K::Block) {
            return;
        }
        // The leftmost operand of an `=` chain is the variable too.
        if ident(f, op) == b"=" {
            let Some(left) = leftmost(f, tree.last_child(n).unwrap_or(n)) else { return };
            if !same_var(cx, left, decl) {
                return;
            }
        }
        // The shape: a List with the standard library's `plus`, or a String.
        let t = cx.sem.local_type(Local::Var(decl));
        let list = match &t {
            Ty::Class { fq, null: ty::Null::NotNull, flex_mut: false, .. } if &**fq == "kotlin.collections.List" => true,
            Ty::Class { fq, null: ty::Null::NotNull, .. } if &**fq == "kotlin.String" => false,
            _ => return,
        };
        if list {
            if ask::binds_only_to(cx, n, &t, "plus", &["kotlin.collections"]) != Some(true) {
                return;
            }
        } else {
            let (members, _) = cx.sem.members(&t, "plus");
            if members.is_empty() || !members.iter().all(|m| &*m.sig.owner == "kotlin.String") {
                return;
            }
            for e in appended.iter().copied() {
                if !ask::type_of(cx, e).is_some_and(|t| !ty::is_class(&t, "kotlin.CharArray")) {
                    return;
                }
            }
        }
        // `+=` is `V = V + E`: no `plusAssign` can mean it.
        if ident(f, op) == b"+=" {
            let (members, complete) = cx.sem.members(&t, "plusAssign");
            if !members.is_empty() || !complete || !cx.sem.receiver_exts(n, b"plusAssign", &t).is_ok_and(|e| e.is_empty()) {
                return;
            }
        }
        // In a loop that does not declare the variable.
        let Some(Some(lp)) = ask::innermost_loop(cx, n) else { return };
        if within(f, lp, decl) {
            return;
        }
        // In the loop, the variable is only assigned and extended; in its scope, no lambda (but
        // an inline one of the standard library's), object or local function reads it.
        if !only_appended_in(cx, lp, decl, name) || !uncaptured(cx, decl, name) {
            return;
        }
        if small_loop(cx, lp) {
            return;
        }
        let v = String::from_utf8_lossy(name);
        let msg = if list {
            format!("`{v}` is copied on every iteration (`List.plus`): add to a `MutableList` (or `buildList`) instead")
        } else {
            format!("`{v}` is copied on every iteration (`String.plus`): append to a `StringBuilder` (or `buildString`) instead")
        };
        out.report(&META, n, f.span(op).0, msg);
    }
}

/// An assignment `V += E` or `V = V + E₁ + …`: its target, its operator and the appended
/// operands.
fn append(f: &KtFile, n: u32) -> Option<(u32, u32, Vec<u32>)> {
    let tree = f.tree;
    let target = tree.first_child(n).filter(|&t| tree.k(t) == K::NameRef)?;
    let op = tree.child(n, K::OperationRef)?;
    let rhs = tree.last_child(n).filter(|&r| r != op)?;
    match f.text(op) {
        b"+=" => Some((target, op, vec![rhs])),
        b"=" => {
            let mut appended = Vec::new();
            let mut cur = rhs;
            while tree.k(cur) == K::Binary && tree.child(cur, K::OperationRef).is_some_and(|o| ident(f, o) == b"+") {
                appended.push(tree.last_child(cur)?);
                cur = tree.first_child(cur)?;
            }
            (!appended.is_empty() && tree.k(cur) == K::NameRef && ident(f, cur) == f.text(target)).then_some((target, op, appended))
        }
        _ => None,
    }
}

/// The leftmost operand of a `+` chain.
fn leftmost(f: &KtFile, mut e: u32) -> Option<u32> {
    let tree = f.tree;
    while tree.k(e) == K::Binary && tree.child(e, K::OperationRef).is_some_and(|o| ident(f, o) == b"+") {
        e = tree.first_child(e)?;
    }
    Some(e)
}

fn same_var(cx: &mut Typed, name: u32, decl: u32) -> bool {
    let f = cx.f;
    f.tree.k(name) == K::NameRef && matches!(cx.sem.resolve_value(name, f.text(name)), Val::Local(Local::Var(d)) if d == decl)
}

/// Whether node `x` is inside node `outer` (or is it).
fn within(f: &KtFile, outer: u32, x: u32) -> bool {
    (outer..f.tree.end[outer as usize]).contains(&x)
}

/// Whether, inside loop `lp`, every use of the variable is the target of an `=`/`+=` assignment
/// or the leftmost operand of the `+` chain of an `=` assignment to it.
fn only_appended_in(cx: &mut Typed, lp: u32, decl: u32, name: &[u8]) -> bool {
    let f = cx.f;
    let tree = f.tree;
    for x in lp..tree.end[lp as usize] {
        if tree.k(x) != K::NameRef || ident(f, x) != name || !same_var(cx, x, decl) {
            continue;
        }
        let Some(p) = tree.parent_of(x) else { return false };
        // The target of `V += …`, or of `V = V + …` (an `=` of anything else, `V = emptyList()`,
        // starts over: the variable does not grow across the iterations).
        if tree.k(p) == K::Binary && tree.first_child(p) == Some(x) {
            match tree.child(p, K::OperationRef).map(|o| f.text(o)) {
                Some(b"+=") => continue,
                Some(b"=") => {
                    let mut left = tree.last_child(p);
                    while let Some(l) = left.filter(|&l| tree.k(l) == K::Binary && tree.child(l, K::OperationRef).is_some_and(|o| ident(f, o) == b"+")) {
                        left = tree.first_child(l);
                    }
                    let grows = left.is_some_and(|l| l != tree.last_child(p).unwrap_or(l) && tree.k(l) == K::NameRef && ident(f, l) == name && same_var(cx, l, decl));
                    if !grows {
                        return false;
                    }
                    continue;
                }
                _ => {}
            }
        }
        // The leftmost operand of `V = V + …`.
        let mut top = x;
        while let Some(q) = tree.parent_of(top).filter(|&q| tree.k(q) == K::Binary && tree.first_child(q) == Some(top) && tree.child(q, K::OperationRef).is_some_and(|o| ident(f, o) == b"+")) {
            top = q;
        }
        let assigned = top != x
            && tree.parent_of(top).is_some_and(|a| {
                tree.k(a) == K::Binary && tree.last_child(a) == Some(top) && tree.child(a, K::OperationRef).is_some_and(|o| ident(f, o) == b"=") && tree.first_child(a).is_some_and(|t| same_var(cx, t, decl))
            });
        if !assigned {
            return false;
        }
    }
    true
}

/// Whether no lambda, anonymous function, object or local function in the variable's scope
/// reads it, but a lambda passed to an inline function of the standard library.
fn uncaptured(cx: &mut Typed, decl: u32, name: &[u8]) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(scope) = tree.parent_of(decl) else { return false };
    for x in decl..tree.end[scope as usize] {
        if tree.k(x) != K::NameRef || ident(f, x) != name || !same_var(cx, x, decl) {
            continue;
        }
        let mut cur = x;
        while let Some(p) = tree.parent_of(cur) {
            if p == scope {
                break;
            }
            match tree.k(p) {
                K::Lambda => {
                    let Some(call) = call_of_lambda(f, p) else { return false };
                    let inline = ask::callees(cx, call, |_, c| Some(c.sig.kind == SigKind::Fun && !c.sig.member && STDLIB.contains(&&*c.sig.owner) && c.sig.flags & flag::INLINE != 0 && c.sig.flags & flag::INLINE_MIXED == 0));
                    if inline != Some(true) {
                        return false;
                    }
                }
                K::Fun | K::ObjectLiteral | K::Class | K::PropertyAccessor => return false,
                _ => {}
            }
            cur = p;
        }
    }
    true
}

/// The call a lambda is an argument of (`xs.forEach { … }`, `run({ … })`).
fn call_of_lambda(f: &KtFile, lambda: u32) -> Option<u32> {
    let tree = f.tree;
    let mut cur = lambda;
    let mut p = tree.parent_of(cur)?;
    while matches!(tree.k(p), K::Labeled | K::Annotated | K::Parenthesized) {
        cur = p;
        p = tree.parent_of(cur)?;
    }
    match tree.k(p) {
        K::LambdaArgument => tree.parent_of(p).filter(|&c| tree.k(c) == K::Call),
        K::ValueArgument => {
            let list = tree.parent_of(p).filter(|&l| tree.k(l) == K::ValueArgumentList)?;
            tree.parent_of(list).filter(|&c| tree.k(c) == K::Call)
        }
        _ => None,
    }
}

/// An integer a bound evaluates to: known, a constant whose value is not known here, or not a
/// constant.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Bound {
    Known(i64),
    Constant,
    Varies,
}

/// Whether a loop has a small constant bound (at most `SMALL` iterations, or a constant this
/// file cannot evaluate).
fn small_loop(cx: &mut Typed, lp: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    match tree.k(lp) {
        K::For => {
            let Some(range) = tree.child(lp, K::LoopRange).and_then(|r| tree.last_child(r)) else { return false };
            small_iterable(cx, range)
        }
        K::Call => {
            if callee_name(f, lp) == Some(b"repeat") {
                let Some(count) = value_args(f, lp).next().and_then(|a| tree.last_child(a)) else { return false };
                return match bound(cx, count) {
                    Bound::Known(c) => c <= SMALL,
                    Bound::Constant => true,
                    Bound::Varies => false,
                };
            }
            // `listOf(…).forEach { … }`
            let Some(q) = tree.parent_of(lp).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(lp)) else { return false };
            tree.first_child(q).is_some_and(|r| small_iterable(cx, r))
        }
        _ => false,
    }
}

/// Whether an iterable is a range of at most `SMALL` steps between constants, or a
/// `listOf`/`arrayOf`/`setOf` of at most `SMALL` arguments.
fn small_iterable(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, e);
    match tree.k(e) {
        K::Call => {
            matches!(callee_name(f, e), Some(b"listOf" | b"arrayOf" | b"setOf"))
                && tree.child(e, K::LambdaArgument).is_none()
                && value_args(f, e).count() as i64 <= SMALL
                && value_args(f, e).all(|a| !f.text(a).starts_with(b"*"))
        }
        K::Binary => match range_steps(cx, e) {
            Bound::Known(c) => c <= SMALL,
            Bound::Constant => true,
            Bound::Varies => false,
        },
        _ => false,
    }
}

/// How many steps a range of integer constants takes (`a..b`, `a..<b`, `a until b`, `a downTo
/// b`, `r step s`).
fn range_steps(cx: &mut Typed, e: u32) -> Bound {
    let f = cx.f;
    let tree = f.tree;
    let Some(op) = tree.child(e, K::OperationRef) else { return Bound::Varies };
    let (Some(l), Some(r)) = (tree.first_child(e), tree.last_child(e)) else { return Bound::Varies };
    let op = f.text(op);
    if op == b"step" {
        let inner = if tree.k(deparenthesize(f, l)) == K::Binary { range_steps(cx, deparenthesize(f, l)) } else { Bound::Varies };
        return match (inner, bound(cx, r)) {
            (Bound::Known(c), Bound::Known(s)) if s > 0 => Bound::Known((c + s - 1) / s),
            (Bound::Varies, _) | (_, Bound::Varies) => Bound::Varies,
            _ => Bound::Constant,
        };
    }
    let (a, b) = (bound(cx, l), bound(cx, r));
    let (Bound::Known(a), Bound::Known(b)) = (a, b) else {
        return if a == Bound::Varies || b == Bound::Varies { Bound::Varies } else { Bound::Constant };
    };
    let steps = match op {
        b".." => b - a + 1,
        b"..<" | b"until" => b - a,
        b"downTo" => a - b + 1,
        _ => return Bound::Varies,
    };
    Bound::Known(steps.max(0))
}

/// The value of an integer literal, its negation, or a `const val` of this project.
fn bound(cx: &mut Typed, e: u32) -> Bound {
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, e);
    match tree.k(e) {
        K::IntConst => int_value(f.text(e)).map_or(Bound::Varies, Bound::Known),
        K::Prefix if tree.child(e, K::OperationRef).is_some_and(|o| ident(f, o) == b"-") => match tree.last_child(e).map(|x| bound(cx, x)) {
            Some(Bound::Known(v)) => Bound::Known(-v),
            Some(b) => b,
            None => Bound::Varies,
        },
        K::NameRef => {
            let sigs = match cx.sem.resolve_value(e, f.text(e)) {
                Val::Top(sigs) => sigs,
                Val::Member(m) => vec![m.sig],
                _ => return Bound::Varies,
            };
            if sigs.len() != 1 || sigs[0].flags & flag::CONST == 0 {
                return Bound::Varies;
            }
            let value = cx.sem.node_of_sig(&sigs[0]).and_then(|p| initializer(f, p)).filter(|&i| tree.k(i) == K::IntConst).and_then(|i| int_value(f.text(i)));
            value.map_or(Bound::Constant, Bound::Known)
        }
        _ => Bound::Varies,
    }
}

/// A decimal integer literal's value (`1_000`, `8L`).
fn int_value(text: &[u8]) -> Option<i64> {
    let digits: String = text.iter().filter(|&&b| b != b'_').map(|&b| b as char).collect();
    digits.trim_end_matches(['L', 'l']).parse().ok()
}
