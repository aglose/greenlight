//! `Files.list/lines/walk/find(…).count()/forEach()/toList()/…`: Java NIO's directory and line
//! streams hold an open OS file descriptor until `close()` is called, and `Stream` terminal
//! operations do not close the stream. Without `.use { … }` (or an explicit `close()`), the
//! handle leaks until garbage collection.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "UnclosedFilesStream",
    origin: Origin::Greenlight,
    set: "leaks",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`Files.list`/`lines`/`walk`/`find` returns a `Stream` backed by an OS file handle that terminal operations do not close.",
    rationale: "Java NIO streams returned by `Files.list`, `Files.lines`, `Files.walk`, and `Files.find` keep an open directory or file descriptor until `close()` is called. Chaining a terminal operation like `.count()`, `.forEach()`, `.toList()`, or `.findFirst()` directly leaves the handle open until finalization, risking `Too many open files` failures.",
    how_to_fix: "Wrap the stream in `.use { stream -> … }` so it is closed automatically when the terminal operation finishes or throws.",
    before: "import java.nio.file.Files\nimport java.nio.file.Path\n\nfun fileCount(dir: Path): Long = Files.list(dir).count()\n",
    after: "import java.nio.file.Files\nimport java.nio.file.Path\n\nfun fileCount(dir: Path): Long = Files.list(dir).use { it.count() }\n",
    autofix: Autofix::None,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const STREAM_FACTORIES: &[&[u8]] = &[b"list", b"lines", b"walk", b"find"];
const INTERMEDIATE_OPS: &[&[u8]] = &[
    b"filter",
    b"map",
    b"mapToInt",
    b"mapToLong",
    b"mapToDouble",
    b"flatMap",
    b"flatMapToInt",
    b"flatMapToLong",
    b"flatMapToDouble",
    b"distinct",
    b"sorted",
    b"peek",
    b"limit",
    b"skip",
    b"takeWhile",
    b"dropWhile",
    b"sequential",
    b"parallel",
    b"unordered",
    b"onClose",
];
const TERMINAL_OPS: &[&[u8]] = &[
    b"allMatch",
    b"anyMatch",
    b"collect",
    b"count",
    b"findAny",
    b"findFirst",
    b"forEach",
    b"forEachOrdered",
    b"iterator",
    b"max",
    b"min",
    b"noneMatch",
    b"reduce",
    b"spliterator",
    b"toArray",
    b"toList",
];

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
        let Some(cn) = callee_name(f, n) else { return };
        if !STREAM_FACTORIES.contains(&cn) {
            return;
        }
        let cn_str = std::str::from_utf8(cn).unwrap_or("");
        // Must resolve to `java.nio.file.Files.<factory>`.
        let is_files = ask::callees(cx, n, |_, c| {
            Some(c.sig.kind == SigKind::Fun && c.sig.member && &*c.sig.owner == "java.nio.file.Files" && &*c.sig.name == cn_str)
        });
        if is_files != Some(true) {
            return;
        }
        // Walk up the enclosing dot chain (`Files.list(p).filter(...).count()`).
        // Start from `Files.list(p)` (the DotQualified if qualified, else `n`).
        let mut cur = match tree.parent_of(n) {
            Some(q) if matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n) => q,
            _ => n,
        };
        let mut saw_terminal: Option<&[u8]> = None;
        while let Some(p) = tree.parent_of(cur) {
            if !matches!(tree.k(p), K::DotQualified | K::SafeQualified) || tree.first_child(p) != Some(cur) {
                break;
            }
            let Some(sel) = tree.last_child(p) else { break };
            if tree.k(sel) != K::Call {
                break;
            }
            let Some(op) = callee_name(f, sel) else { break };
            if op == b"use" || op == b"close" {
                return;
            }
            // Verify EVERY intermediate/terminal call resolves to a `java.util.stream.Stream` /
            // `BaseStream` member (not a user-defined extension like `fun Stream<Path>.count(s) = use { ... }`).
            let is_stream_member = ask::callees_where(
                cx,
                sel,
                |cx, c| ask::argument_types_fit(cx, sel, c),
                |_, c| {
                    Some(
                        c.sig.kind == SigKind::Fun
                            && c.sig.member
                            && matches!(&*c.sig.owner, "java.util.stream.Stream" | "java.util.stream.BaseStream"),
                    )
                },
            );
            if is_stream_member != Some(true) {
                return;
            }
            if TERMINAL_OPS.contains(&op) {
                saw_terminal = Some(op);
                break;
            }
            if !INTERMEDIATE_OPS.contains(&op) {
                return;
            }
            cur = p;
        }
        let Some(term) = saw_terminal else { return };
        let term_str = std::str::from_utf8(term).unwrap_or("");
        let at = tree.first_child(n).unwrap_or(n);
        out.report(
            &META,
            n,
            f.span(at).0,
            format!("`Files.{cn_str}(…)` stream is consumed by `.{term_str}(…)` without `.use {{ … }}` and leaks its OS file handle"),
        );
    }
}
