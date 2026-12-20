//! `Regex("…")` or `"…".toRegex()` of a constant pattern inside a loop: the pattern is compiled
//! again on every iteration. Heuristic (the loop may be short, the code cold), so it runs only
//! when named.
//!
//! Reports only where every declaration the call can mean is `kotlin.text.Regex`'s constructor or
//! the standard library's `toRegex`, every argument is a string literal with no template, and the
//! call runs once per iteration (`ask::in_loop`: the body of a `for`, `while` or `do`/`while`,
//! a `while`'s condition, or a lambda the standard library calls per element). A pattern built
//! from a variable or a template, an option argument, and a call outside a loop are silent.
//!
//! Also silent: a call in `onDraw(Canvas)`, `onMeasure(Int, Int)`, `onLayout(Boolean, Int, Int,
//! Int, Int)` or `layout(Int, Int, Int, Int)` of a class (lint's `DrawAllocation` domain), and a
//! call after which the function always ends: in a `for`, `while` or `do`/`while` body, reached
//! without a lambda, a function or a `try` in between, a block around the call goes on, after
//! the statement holding it, to a `return` or `throw` with no `break` or `continue` before it.
//! Such a call runs at most once per call of the function (`if (found) { val parts =
//! s.split("\\s+".toRegex()); return parts }`). The same with an unlabelled `break` of that loop
//! where the loop itself is not in a loop (it runs at most once per run of the loop).
//!
//! Only a regular expression used where it is built is reported: the receiver of a call
//! (`Regex("…").find(s)`) or an argument of a `kotlin.text` function (`s.split(Regex("…"))`). A
//! `Regex` stored, added to a collection or returned is silent: each iteration's object may be
//! wanted, and hoisting would make them one.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "RegexInLoop",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "A constant regular expression is compiled on every iteration of a loop.",
    rationale: "`Regex(\"…\")` and `\"…\".toRegex()` parse and compile the pattern each time they run. In a loop that is once per element for a result that never changes.",
    how_to_fix: "Hoist the regular expression out of the loop into a `private val` (top level or in a companion object) and use that.",
    before: "fun f(lines: List<String>) = lines.filter { Regex(\"^#\").containsMatchIn(it) }\n",
    after: "private val COMMENT = Regex(\"^#\")\n\nfun f(lines: List<String>) = lines.filter { COMMENT.containsMatchIn(it) }\n",
    autofix: Autofix::None,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let at = match callee_name(f, n) {
            // `Regex("…")`: string literals only (an option argument is silent).
            Some(b"Regex") => {
                let Some(args) = literal_args(f, n) else { return };
                if args == 0 || ask::constructs(cx, n, "kotlin.text.Regex") != Some(true) {
                    return;
                }
                n
            }
            // `"…".toRegex()`
            Some(b"toRegex") => {
                let Some(q) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
                    return;
                };
                if literal_args(f, n) != Some(0) || !tree.first_child(q).is_some_and(|r| plain_literal(f, r)) {
                    return;
                }
                if ask::calls_fun_in(cx, n, "toRegex", &["kotlin.text"]) != Some(true) {
                    return;
                }
                q
            }
            _ => return,
        };
        if ask::in_loop(cx, n) != Some(true) || in_draw_callback(f, n) || !used_at_once(cx, at) {
            return;
        }
        match ends_after(f, n) {
            Ends::Function => return,
            // `break` of the loop: once per run of the loop, so once in all when the loop itself
            // runs at most once.
            Ends::Loop(l) if ask::in_loop(cx, l) == Some(false) => return,
            _ => {}
        }
        out.report_node(&META, f, at, "This regular expression is compiled on every iteration: hoist it out of the loop into a `private val`");
    }
}

/// How many value arguments a call passes, when each is a string literal with no template
/// (`None` otherwise, and for a trailing lambda).
fn literal_args(f: &KtFile, call: u32) -> Option<usize> {
    let tree = f.tree;
    let mut count = 0;
    for c in tree.children(call) {
        match tree.k(c) {
            K::ValueArgumentList => {
                for a in tree.children(c).filter(|&a| tree.k(a) == K::ValueArgument) {
                    let e = tree.last_child(a)?;
                    if !plain_literal(f, e) {
                        return None;
                    }
                    count += 1;
                }
            }
            K::LambdaArgument => return None,
            _ => {}
        }
    }
    Some(count)
}

/// Whether an expression is a string literal with no template entry (`"a\\d+"`, `"""x"""`).
fn plain_literal(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    tree.k(e) == K::StringTemplate && tree.children(e).all(|c| !matches!(tree.k(c), K::ShortTemplateEntry | K::LongTemplateEntry))
}

/// Whether the regular expression is used where it is built and dropped: the receiver of a call
/// (`Regex("…").find(s)`), or an argument of a `kotlin.text` function (`s.split(Regex("…"))`).
/// Stored, added to a collection or returned, each iteration's object may be wanted (hoisting
/// would make them one).
fn used_at_once(cx: &mut Typed, at: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = at;
    let mut p = match tree.parent_of(cur) {
        Some(p) => p,
        None => return false,
    };
    // `(…)` around it, and a package written before the constructor (`kotlin.text.Regex(…)`).
    while tree.k(p) == K::Parenthesized || (matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(cur) && tree.k(cur) == K::Call) {
        cur = p;
        let Some(q) = tree.parent_of(cur) else { return false };
        p = q;
    }
    match tree.k(p) {
        K::DotQualified | K::SafeQualified => tree.first_child(p) == Some(cur) && tree.last_child(p).is_some_and(|c| tree.k(c) == K::Call),
        K::ValueArgument => {
            let Some(call) = tree.parent_of(p).filter(|&l| tree.k(l) == K::ValueArgumentList).and_then(|l| tree.parent_of(l)).filter(|&c| tree.k(c) == K::Call) else {
                return false;
            };
            ask::callees(cx, call, |_, c| Some(c.sig.kind == SigKind::Fun && &*c.sig.owner == "kotlin.text")) == Some(true)
        }
        _ => false,
    }
}

/// What always follows node `n` in the innermost loop around it.
enum Ends {
    /// The function ends: a `return` or a `throw`.
    Function,
    /// The loop (this node) ends: an unlabelled `break`.
    Loop(u32),
    No,
}

/// Whether the function (or the loop) always ends after node `n` has run: between `n` and the
/// body of the loop around it there is no lambda, function or `try` (an exception or a
/// `return@…` could go on with the loop), and a block on the way holds, after the statement with
/// `n`, a `return` or `throw` statement with no `break` or `continue` up to it (nor in that
/// statement), or an unlabelled `break` with none before it.
fn ends_after(f: &KtFile, n: u32) -> Ends {
    let tree = f.tree;
    // The path up to the loop's body: no lambda, function or `try` on it.
    let mut cur = n;
    let lp = loop {
        let Some(p) = tree.parent_of(cur) else { return Ends::No };
        match tree.k(p) {
            K::Body | K::Condition if tree.parent_of(p).is_some_and(|l| matches!(tree.k(l), K::For | K::While | K::DoWhile)) => {
                if tree.k(p) == K::Condition {
                    return Ends::No;
                }
                break tree.parent_of(p).unwrap_or(p);
            }
            K::Lambda | K::Fun | K::Try | K::Catch | K::Finally | K::Class | K::ObjectLiteral | K::PropertyAccessor | K::ClassInitializer => return Ends::No,
            _ => {}
        }
        cur = p;
    };
    let jumps = |s: u32| (s..tree.end[s as usize]).any(|x| matches!(tree.k(x), K::Break | K::Continue));
    let mut cur = n;
    while let Some(p) = tree.parent_of(cur) {
        if tree.k(p) == K::Body {
            return Ends::No;
        }
        if tree.k(p) == K::Block {
            let mut after = false;
            for s in tree.children(p) {
                if s == cur {
                    after = true;
                } else if after && matches!(tree.k(s), K::Return | K::Throw) {
                    return if jumps(s) { Ends::No } else { Ends::Function };
                } else if after && tree.k(s) == K::Break && tree.child(s, K::LabelQualifier).is_none() {
                    return Ends::Loop(lp);
                }
                if after && jumps(s) {
                    return Ends::No;
                }
            }
        }
        cur = p;
    }
    Ends::No
}

/// Whether node `n` is in `onDraw(Canvas)`, `onMeasure(Int, Int)`, `onLayout(Boolean, Int, Int,
/// Int, Int)` or `layout(Int, Int, Int, Int)` of a class, by the names of the function and its
/// parameters' types: lint's `DrawAllocation` reports allocations there.
fn in_draw_callback(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    let mut cur = n;
    let fun = loop {
        let Some(p) = tree.parent_of(cur) else { return false };
        if tree.k(p) == K::Fun && f.name(p).is_some() {
            break p;
        }
        cur = p;
    };
    if !tree.parent_of(fun).is_some_and(|b| tree.k(b) == K::ClassBody) {
        return false;
    }
    let types: Vec<&[u8]> = tree
        .child(fun, K::ValueParameterList)
        .map(|l| tree.children(l).filter(|&p| tree.k(p) == K::ValueParameter).map(|p| tree.child(p, K::TypeReference).map_or(&b""[..], |t| f.text(t))).collect())
        .unwrap_or_default();
    let simple = |t: &[u8]| crate::sem::name_b(t.rsplit(|&b| b == b'.').next().unwrap_or_default()).to_vec();
    let types: Vec<Vec<u8>> = types.into_iter().map(simple).collect();
    let all = |want: &[&[u8]]| types.len() == want.len() && types.iter().zip(want).all(|(t, w)| t.as_slice() == *w);
    match f.name(fun) {
        Some(b"onDraw") => all(&[b"Canvas"]),
        Some(b"onMeasure") => all(&[b"Int", b"Int"]),
        Some(b"onLayout") => all(&[b"Boolean", b"Int", b"Int", b"Int", b"Int"]),
        Some(b"layout") => all(&[b"Int", b"Int", b"Int", b"Int"]),
        _ => false,
    }
}
