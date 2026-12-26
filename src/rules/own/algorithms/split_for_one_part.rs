//! Taking one end of a split only needs the first or last occurrence of the delimiter.
//! A multi-character delimiter can overlap itself. `"aaa".split("aa").last()` gives `"a"`,
//! while `"aaa".substringAfterLast("aa")` gives `""`. Keep both cases to one literal character.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "SplitForOnePart",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Splitting a string to take only its first or last part builds an unnecessary list.",
    rationale: "A direct substring lookup avoids collecting every part. With one literal character and the default split options, both forms keep empty end parts and return the original string when the delimiter is absent.",
    how_to_fix: "Use `substringBefore(delimiter)` for `split(delimiter).first()` or `substringAfterLast(delimiter)` for `split(delimiter).last()`.",
    before: "fun filename(path: String) = path.split('/').last()\n",
    after: "fun filename(path: String) = path.substringAfterLast('/')\n",
    autofix: Autofix::None,
    heuristic: false,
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
        if callee_name(f, n) != Some(b"split") {
            return;
        }
        let Some((base, end)) = pure::chained_call(f, n) else { return };
        let (name, replacement) = match callee_name(f, end) {
            Some(b"first") => ("first", "substringBefore"),
            Some(b"last") => ("last", "substringAfterLast"),
            _ => return,
        };
        if pure::arg_count(f, end) != 0 || !single_character(f, n) {
            return;
        }
        let Some(receiver) = ask::type_of(cx, base) else { return };
        if ty::is_class(&receiver, "kotlin.String")
            && ask::calls_library_extension(cx, n, "kotlin.text", "split", "kotlin.CharSequence") == Some(true)
            && ask::calls_fun_in(cx, end, name, &["kotlin.collections"]) == Some(true)
            && ask::binds_only_to(cx, n, &receiver, replacement, &["kotlin.text"]) == Some(true)
        {
            out.report_node(&META, f, n, format!("Use `{replacement}` instead of `split(…).{name}()` to avoid building a list"));
        }
    }
}

fn single_character(f: &KtFile, split: u32) -> bool {
    let Some(literal) = pure::single_arg(f, split) else { return false };
    let Some(arg) = value_args(f, split).next() else { return false };
    let raw = f.text(literal);
    // Require a positional literal. For strings accept one plain ASCII byte between the quotes.
    !is_named_arg(f, arg)
        && f.text(arg) == raw
        && (f.tree.k(literal) == K::CharConst || (pure::is_plain_string(f, literal) && raw.len() == 3 && raw[1].is_ascii()))
}
