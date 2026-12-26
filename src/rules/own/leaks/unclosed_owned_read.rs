//! `InputStream.readBytes()` and `Reader.readText()` leave closing to the caller.
//! Require an uninterrupted chain from a known factory, so the caller owns the resource and
//! has no reference left to close it. Direct File reads close themselves. ContentResolver
//! streams are covered by Recycle and FileInputStream constructors can overlap MissingUseCall.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "UnclosedOwnedRead",
    origin: Origin::Greenlight,
    set: "leaks",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "A newly opened stream or reader is discarded after a bulk read without closing it.",
    rationale: "Reading to the end of an input stream or reader leaves it open. The chain loses the reference needed to release its resources, even when the read throws.",
    how_to_fix: "Wrap the read in `use` on the newly opened stream or reader so it closes on both success and failure.",
    before: "import java.io.File\n\nfun bytes(file: File) = file.inputStream().readBytes()\n",
    after: "import java.io.File\n\nfun bytes(file: File) = file.inputStream().use { it.readBytes() }\n",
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
        let (read, receiver) = match callee_name(f, n) {
            Some(b"readBytes") => ("readBytes", "java.io.InputStream"),
            Some(b"readText") => ("readText", "java.io.Reader"),
            _ => return,
        };
        if pure::arg_count(f, n) != 0 {
            return;
        }
        let Some(chain) = f.tree.parent_of(n) else { return };
        let Some((from, call)) = pure::dot_call(f, chain) else { return };
        if call != n {
            return;
        }
        let Some(source) = owned_source(cx, from, read == "readText") else { return };
        if ask::calls_library_extension(cx, n, "kotlin.io", read, receiver) != Some(true) {
            return;
        }
        // The suggested `use` goes on the acquisition, before any reader wrapper.
        let Some(acquisition) = f.tree.parent_of(source) else { return };
        let Some(ty) = ask::type_of(cx, acquisition) else { return };
        if ask::binds_only_to(cx, source, &ty, "use", &["kotlin.io", "kotlin"]) == Some(true) {
            out.report_node(&META, f, source, format!("`{read}()` leaves this resource open. Wrap the read in `use` to close it"));
        }
    }
}

fn owned_source(cx: &mut Typed, from: u32, text: bool) -> Option<u32> {
    let f = cx.f;
    let (base, mut source) = pure::dot_call(f, from)?;
    if text {
        // A reader on a file opens it. A reader on a stream is owned only if the stream is.
        let name = match callee_name(f, source)? {
            b"reader" => "reader",
            b"bufferedReader" => "bufferedReader",
            _ => return None,
        };
        if pure::arg_count(f, source) != 0 {
            return None;
        }
        if ask::calls_library_extension(cx, source, "kotlin.io", name, "java.io.File")? {
            return Some(source);
        }
        if !ask::calls_library_extension(cx, source, "kotlin.io", name, "java.io.InputStream")? {
            return None;
        }
        source = pure::dot_call(f, base)?.1;
    }
    let owned = match callee_name(f, source)? {
        b"inputStream" => pure::arg_count(f, source) == 0
            && ask::calls_library_extension(cx, source, "kotlin.io", "inputStream", "java.io.File")?,
        b"openRawResource" => android_factory(cx, source, "android.content.res.Resources", "openRawResource")?,
        b"open" => android_factory(cx, source, "android.content.res.AssetManager", "open")?,
        _ => return None,
    };
    owned.then_some(source)
}

fn android_factory(cx: &mut Typed, call: u32, owner: &str, name: &str) -> Option<bool> {
    ask::callees(cx, call, |_, c| {
        Some(c.sig.decl.is_none() && c.sig.kind == SigKind::Fun && c.sig.member && &*c.sig.owner == owner && &*c.sig.name == name)
    })
}
