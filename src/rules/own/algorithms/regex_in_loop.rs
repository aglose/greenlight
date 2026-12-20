//! `Regex("…")` or `"…".toRegex()` of a constant pattern inside a loop: the pattern is compiled
//! again on every iteration. Heuristic (the loop may be short, the code cold), so it runs only
//! when named.
//!
//! Reports only where every declaration the call can mean is `kotlin.text.Regex`'s constructor or
//! the standard library's `toRegex`, every argument is a string literal with no template, and the
//! call runs once per iteration (`ask::in_loop`: the body of a `for`, `while` or `do`/`while`,
//! a `while`'s condition, or a lambda the standard library calls per element). A pattern built
//! from a variable or a template, an option argument, and a call outside a loop are silent.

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
        if ask::in_loop(cx, n) != Some(true) {
            return;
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
