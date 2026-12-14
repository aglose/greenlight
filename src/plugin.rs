//! Plugins: rule crates built as shared libraries and loaded at run time, as detekt loads plugin
//! jars and lint loads a library's `lint.jar`. A plugin can be rebuilt and shipped without
//! rebuilding greenlight, and works with any greenlight that speaks the same interface version.
//!
//! The interface is deliberately small and owns no memory layout but its own: greenlight gives the
//! plugin a file (its path and bytes), the plugin parses it with its own copy of greenlight's parser,
//! runs its rules, and calls back with each finding (rule, byte offset, message). Nothing about
//! greenlight's tree crosses the boundary, so a plugin built against one greenlight keeps working with the
//! next. The cost is one more parse of each Kotlin file, a few milliseconds on a large project.
//!
//! Version 1 has one optional extension (`greenlight_plugin_v1_ext`, `PluginExtV1`), which a host
//! that does not know it never asks for: XML files, and the rules of `crate::api`, whose type
//! queries the plugin asks the host (`QueryFn`), naming a node by its byte range.
//!
//! Writing one: a crate with `crate-type = ["cdylib"]`, depending on `greenlight`, whose rules are
//! ordinary `KtRule`s, and one line: `greenlight::export_plugin!("my-rules", "1.0.0", |registry| { registry.kt.push(…) });`.
//! Loading one: `plugins = ["path/to/libmy_rules.dylib"]` (`.so` on Linux, `my_rules.dll` on
//! Windows) in `greenlight.toml`, or `--plugin PATH`.
//!
//! # Compatibility rules
//!
//! (`docs/CUSTOM-RULES.md`, section 3, says the same; `tests/plugin.rs` checks each against
//! plugins built for it, `examples/abi/`.)
//!
//! - **The version comes first.** `greenlight_plugin_v1` returns a struct whose first field is a
//!   `u32` interface version ([`PluginV1::abi`]). The host reads that field and nothing else, and
//!   calls nothing else, before it checks it: a plugin of any other version is refused with an
//!   error that names both versions, never run. A later interface version keeps exporting
//!   `greenlight_plugin_v1` with its own number first, so that older hosts refuse it cleanly.
//! - **`PluginV1` and `RuleInfoV1` never change** within version 1. Anything new goes into the
//!   extension, or into a new version.
//! - **The extension grows only at the end.** [`PluginExtV1::size`] is where the struct the plugin
//!   was built with ends: the end of its last field ([`PluginExtV1::SIZE`]), never counting trailing
//!   padding, so that a field added later never lies inside what an older plugin's `size` covers.
//!   The host reads a field only if `size` covers it: from an older plugin
//!   (a smaller struct) the fields it does not have take the defaults that mean "as a plugin
//!   without the extension" (custom rules, `check` called, no typed or XML hooks); of a newer
//!   plugin (a larger one) it reads the fields it knows and ignores the rest. Bits of
//!   [`PluginExtV1::xml_kinds`] for kinds of file the host does not know are ignored too.
//! - **Per-rule data is an array whose element never changes.** [`PluginExtV1::issue_caps`] has
//!   one [`IssueCapsV1`] per rule: the phases that serve it (`CAP_*`) and the kinds of XML file.
//!   Bits the host does not know are ignored; without the field (or with a null pointer) every rule
//!   is served by every phase the plugin has. A later phase is a new bit (its hook a new field at
//!   the end); other per-rule data, an array of its own.
//! - **An extension that cannot be read is no extension.** A null pointer, a `size` too small for
//!   `size` and `rule_count` (0 included), or a `rule_count` other than [`PluginV1::rule_count`]:
//!   the plugin runs as one without the extension. A `None` (null) function pointer turns its hook
//!   off.
//!
//! What the engine does with `issue_caps`: `LintCheck::issue_phases`, intersected with the issues
//! on, once in `Engine::new` (which phases the run enters at all) and per file (`Engine::gate_open`);
//! and `LintCheck::typed_issues`, the rules the typed phase serves, which are all `Registry::typed`
//! counts as needing types (`--no-types`, a module whose model is out of date, the lint hand-off).

use crate::api::{ClassProperty, Method, MethodKind, ResolvedType, Resolver, SemResolver};
use crate::editorconfig::Props;
use crate::engine::{FileKind, SourceFile};
use crate::kotlin::token::{Comment, Tok};
use crate::kotlin::{KtFile, KtWorkspace, K};
use crate::project::{Project, ProjectSink};
use crate::rules::lint::types::Typed;
use crate::rules::{Fact, IssuePhases, LintCheck, Origin, Registry, RuleMeta, Severity, Sink, XmlKind, ALL_XML};
use crate::xml::{XmlDoc, XmlFile};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::Path;
use std::sync::Arc;

/// The interface version. A plugin exporting another version is refused, not guessed at.
pub const ABI: u32 = 1;
/// The pre-parsed tree layout version for zero-double-parse v2 plugin entry points.
pub const TREE_ABI: u32 = 1;

// The interface version is the first field of whatever `greenlight_plugin_v1` returns, in every
// version: it is all a host reads of a plugin of a version it does not speak.
const _: () = assert!(std::mem::offset_of!(PluginV1, abi) == 0);
// And `size` is the first field of the extension, read before any other.
const _: () = assert!(std::mem::offset_of!(PluginExtV1, size) == 0);

/// What a plugin exports, under the symbol `greenlight_plugin_v1`.
#[repr(C)]
pub struct PluginV1 {
    pub abi: u32,
    pub name: *const c_char,
    pub version: *const c_char,
    pub rule_count: u32,
    pub rules: *const RuleInfoV1,
    /// Read the rules' options from detekt-style YAML (the whole configuration file's text).
    pub configure: extern "C" fn(yaml: *const u8, len: usize),
    /// Check one Kotlin file. `enabled` has `rule_count` bytes, 1 for each rule to run. Findings
    /// come back through `report`, with `ctx` passed through unchanged.
    pub check: extern "C" fn(path: *const u8, path_len: usize, src: *const u8, src_len: usize, script: u8, enabled: *const u8, report: ReportFn, ctx: *mut c_void),
}

/// One finding: the rule (an index into the plugin's rules), where (a byte offset, or an explicit
/// 1-based line and column when `line` is not 0), and the message (UTF-8, not NUL-terminated).
pub type ReportFn = extern "C" fn(ctx: *mut c_void, rule: u32, offset: u32, line: u32, col: u32, msg: *const u8, msg_len: usize);

/// One fact recorded during pass 1 / pass 2 / XML for project-level checks.
pub type FactFn = extern "C" fn(
    ctx: *mut c_void,
    owner: u16,
    tag: u16,
    off: u32,
    a: *const u8,
    a_len: usize,
    b: *const u8,
    b_len: usize,
    c: *const u8,
    c_len: usize,
    n: u64,
);

/// One project-level finding reported by [`PluginExtV1::finish_project`].
pub type ReportProjectFn = extern "C" fn(ctx: *mut c_void, rule: u32, file: u32, line: u32, col: u32, msg: *const u8, msg_len: usize);

#[repr(C)]
pub struct RuleInfoV1 {
    pub id: *const c_char,
    pub set: *const c_char,
    /// 0 info, 1 warning, 2 error.
    pub severity: u8,
    pub default_active: u8,
}

/// Pre-lexed and pre-parsed Kotlin syntax tree passed across `greenlight_plugin_v1_ext` (`TREE_ABI == 1`).
#[repr(C)]
pub struct ParsedKtV1 {
    pub toks: *const Tok,
    pub toks_len: usize,
    pub comments: *const Comment,
    pub comments_len: usize,
    pub line_starts: *const u32,
    pub line_starts_len: usize,
    pub kind: *const K,
    pub tok_start: *const u32,
    pub tok_end: *const u32,
    pub end: *const u32,
    pub parent: *const u32,
    pub nodes_len: usize,
}

impl ParsedKtV1 {
    fn from_kt(f: &KtFile) -> Self {
        Self {
            toks: f.lexed.toks.as_ptr(),
            toks_len: f.lexed.toks.len(),
            comments: f.lexed.comments.as_ptr(),
            comments_len: f.lexed.comments.len(),
            line_starts: f.lexed.line_starts.as_ptr(),
            line_starts_len: f.lexed.line_starts.len(),
            kind: f.tree.kind.as_ptr(),
            tok_start: f.tree.tok_start.as_ptr(),
            tok_end: f.tree.tok_end.as_ptr(),
            end: f.tree.end.as_ptr(),
            parent: f.tree.parent.as_ptr(),
            nodes_len: f.tree.kind.len(),
        }
    }
}

/// One `.editorconfig` key/value pair passed into `check_kt_parsed`.
#[repr(C)]
pub struct PluginKvV1 {
    pub k: *const u8,
    pub k_len: usize,
    pub v: *const u8,
    pub v_len: usize,
}

/// A borrowed UTF-8 / byte slice passed across the plugin ABI.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PluginStrV1 {
    pub p: *const u8,
    pub len: usize,
}

impl PluginStrV1 {
    fn from_bytes(b: &[u8]) -> Self {
        Self { p: b.as_ptr(), len: b.len() }
    }
    unsafe fn as_bytes<'a>(self) -> &'a [u8] {
        if self.len == 0 || self.p.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(self.p, self.len) } }
    }
}

#[repr(C)]
pub struct PluginFileV1 {
    pub rel: PluginStrV1,
    pub kind: u8,
}

#[repr(C)]
pub struct PluginFactV1 {
    pub owner: u16,
    pub tag: u16,
    pub file: u32,
    pub off: u32,
    pub line: u32,
    pub col: u32,
    pub a: PluginStrV1,
    pub b: PluginStrV1,
    pub c: PluginStrV1,
    pub ignore: PluginStrV1,
    pub n: u64,
}

pub type CheckKtParsedFn = extern "C" fn(
    path: *const u8,
    path_len: usize,
    src: *const u8,
    src_len: usize,
    script: u8,
    parsed: *const ParsedKtV1,
    kv: *const PluginKvV1,
    kv_len: usize,
    enabled: *const u8,
    report: ReportFn,
    ctx: *mut c_void,
    fact: FactFn,
    fact_ctx: *mut c_void,
);

pub type CheckTypedParsedFn = extern "C" fn(
    path: *const u8,
    path_len: usize,
    src: *const u8,
    src_len: usize,
    parsed: *const ParsedKtV1,
    enabled: *const u8,
    report: ReportFn,
    ctx: *mut c_void,
    query: QueryFn,
    qctx: *mut c_void,
    fact: FactFn,
    fact_ctx: *mut c_void,
);

pub type CheckXmlV2Fn = extern "C" fn(
    path: *const u8,
    path_len: usize,
    src: *const u8,
    src_len: usize,
    kind: u32,
    enabled: *const u8,
    report: ReportFn,
    ctx: *mut c_void,
    fact: FactFn,
    fact_ctx: *mut c_void,
);

pub type FinishProjectFn = extern "C" fn(
    files: *const PluginFileV1,
    files_len: usize,
    min_sdk: u32,
    facts: *const PluginFactV1,
    facts_len: usize,
    enabled: *const u8,
    report: ReportProjectFn,
    ctx: *mut c_void,
);

/// The extension of version 1, under the symbol `greenlight_plugin_v1_ext`: optional. A plugin
/// without it is run as before; a host without it never looks for it.
#[repr(C)]
pub struct PluginExtV1 {
    /// Where the struct ends as the plugin was built: the end of its last field,
    /// [`PluginExtV1::SIZE`] of the plugin's `greenlight`. Fields are only ever added at the end, and
    /// the host reads a field only from a plugin whose `size` covers it: the module's compatibility
    /// rules. Not `size_of`, which counts trailing padding, where a later field may lie.
    pub size: u32,
    /// The same as `PluginV1::rule_count`.
    pub rule_count: u32,
    /// One byte per rule: 0 a custom rule (configured as a detekt plugin's), 1 a lint issue
    /// (configured, suppressed and baselined as lint's), 2 a ktlint rule (configured and
    /// suppressed as ktlint's).
    pub origins: *const u8,
    /// Whether `PluginV1::check` runs any rule. 0: the host need not call it.
    pub syntactic: u8,
    /// Whether `check_typed` runs any rule.
    pub typed: u8,
    /// Bit `1 << (XmlKind as u32)` for each kind of XML file `check_xml` reads.
    pub xml_kinds: u32,
    /// Check one Kotlin file in the second pass, with type queries answered through `query`
    /// (`qctx` passed through unchanged). The rest as `PluginV1::check`. `None` (a null pointer
    /// in C): the hook is off, whatever `typed` says.
    pub check_typed: Option<extern "C" fn(path: *const u8, path_len: usize, src: *const u8, src_len: usize, enabled: *const u8, report: ReportFn, ctx: *mut c_void, query: QueryFn, qctx: *mut c_void)>,
    /// Check one XML file of the kind `kind` (`XmlKind as u32`); `src` is UTF-8. The rest as
    /// `PluginV1::check`. `None` (a null pointer in C): the hook is off, whatever `xml_kinds` says.
    pub check_xml: Option<extern "C" fn(path: *const u8, path_len: usize, src: *const u8, src_len: usize, kind: u32, enabled: *const u8, report: ReportFn, ctx: *mut c_void)>,
    /// Pre-parsed tree ABI version (`TREE_ABI`).
    pub tree_abi: u32,
    /// Whether `finish_project` should run once after all files are checked (`1` yes, `0` no).
    pub wants_project: u8,
    /// Check one Kotlin file using pre-parsed tokens/tree + `.editorconfig` properties + fact callback.
    /// `None` (a null pointer in C): fall back to `PluginV1::check`.
    pub check_kt_parsed: Option<CheckKtParsedFn>,
    /// Check one Kotlin file in pass 2 using pre-parsed tokens/tree + fact callback.
    /// `None` (a null pointer in C): fall back to `check_typed`.
    pub check_typed_parsed: Option<CheckTypedParsedFn>,
    /// Check one XML file with fact callback.
    /// `None` (a null pointer in C): fall back to `check_xml`.
    pub check_xml_v2: Option<CheckXmlV2Fn>,
    /// Run project-level `after_check_project` hooks with all recorded facts.
    /// `None` (a null pointer in C): project-level finish hook is off.
    pub finish_project: Option<FinishProjectFn>,
    /// Per rule (`rule_count` of them, in the order of `PluginV1::rules`), the phases that serve
    /// it: whose hooks may report it, or record a fact that a project hook reporting it reads.
    /// The host enters a phase only where a rule that phase serves is on, so a plugin bundling
    /// rules of several phases costs, with some of them on, what a plugin of just those does.
    /// Null, not aligned for `IssueCapsV1` or not covered by `size`: every rule is served by every
    /// phase the plugin has, as before the field was added.
    ///
    /// A rule whose typed hook may report it, or record a fact for it, must carry [`CAP_TYPED`]:
    /// the host judges "needs types" (`--no-types`, a module whose model is out of date, the lint
    /// hand-off) from that bit. The host also drops what the typed hook reports for a rule
    /// without it, and the facts it records when no rule has both `CAP_TYPED` and `CAP_PROJECT`.
    pub issue_caps: *const IssueCapsV1,
    /// The dependency declarations of the modules' Kotlin build scripts (`build.gradle.kts`), one
    /// call per declaration greenlight's build-script analysis recognises, in the walk it already
    /// makes of each: the rules served by it (`CAP_GRADLE`) port lint's `GradleScanner`
    /// (`checkDslPropertyAssignment` in `dependencies { }`). Findings come back through `report`
    /// as `PluginV1::check`'s do, at byte offsets in the script. `None` (a null pointer in C), or
    /// not covered by `size`: off, and no declaration is handed over. Nothing is handed over for
    /// a Groovy `build.gradle`.
    pub check_gradle_dependency: Option<CheckGradleDependencyFn>,
    /// The calls of the dependency blocks of the same scripts (lint's `checkMethodCall`: a call in
    /// `dependencies { }`, `declarativeDependencies { }` or a block directly inside
    /// `dependencies { }`, named arguments, several arguments and trailing lambdas included), one
    /// call per call greenlight names as lint does, in the same walk, before the declaration of
    /// the same call: the rules served by it (`CAP_GRADLE_CALLS`). Findings come back through
    /// `report`, at byte offsets in the script. `None`, or not covered by `size`: off, and no call
    /// is handed over.
    pub check_gradle_method_call: Option<CheckGradleMethodCallFn>,
}

/// One dependency declaration of a Kotlin build script ([`PluginExtV1::check_gradle_dependency`]).
/// Its layout never changes: a later need is a new struct with a hook of its own. Every string is
/// UTF-8, borrowed for the call; offsets are bytes into the script as greenlight read it (line
/// ends `\n`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GradleDependencyV1 {
    /// The script, relative to the project's root, `/`-separated.
    pub path: PluginStrV1,
    /// The configuration as written (lint's `property`): `implementation`, `ksp`, …
    pub property: PluginStrV1,
    /// The argument as written (lint's `value`): `libs.example.images`, `"g:a:1.0"` with its quotes.
    pub value: PluginStrV1,
    /// A catalog accessor as written (outside parentheses), or `group:artifact` of a string.
    pub notation: PluginStrV1,
    /// The block the statement is in (lint's `parent`): `dependencies`, …
    pub parent: PluginStrV1,
    /// The receiver of that block's call or the block around it (lint's `parentParent`); empty
    /// when there is none.
    pub parent_parent: PluginStrV1,
    /// The whole call (lint's `statementCookie`): bytes `statement_start..statement_end`.
    pub statement_start: u32,
    pub statement_end: u32,
    /// Its name (`propertyCookie`).
    pub property_start: u32,
    pub property_end: u32,
    /// Its argument (`valueCookie`).
    pub value_start: u32,
    pub value_end: u32,
    /// [`DEP_CATALOG`] or [`DEP_COORDINATE`]; a plugin skips a kind it does not know.
    pub kind: u32,
}

// `GradleDependencyV1` is frozen: an edit that moves a field or changes the size fails to build.
// Six strings of two words each, then seven `u32`s; padded to a word.
const _: () = {
    use std::mem::{align_of, offset_of, size_of};
    const S: usize = size_of::<PluginStrV1>();
    assert!(S == 2 * size_of::<usize>() && align_of::<PluginStrV1>() == align_of::<usize>());
    assert!(offset_of!(PluginStrV1, p) == 0 && offset_of!(PluginStrV1, len) == size_of::<usize>());
    assert!(offset_of!(GradleDependencyV1, path) == 0);
    assert!(offset_of!(GradleDependencyV1, property) == S);
    assert!(offset_of!(GradleDependencyV1, value) == 2 * S);
    assert!(offset_of!(GradleDependencyV1, notation) == 3 * S);
    assert!(offset_of!(GradleDependencyV1, parent) == 4 * S);
    assert!(offset_of!(GradleDependencyV1, parent_parent) == 5 * S);
    assert!(offset_of!(GradleDependencyV1, statement_start) == 6 * S);
    assert!(offset_of!(GradleDependencyV1, statement_end) == 6 * S + 4);
    assert!(offset_of!(GradleDependencyV1, property_start) == 6 * S + 8);
    assert!(offset_of!(GradleDependencyV1, property_end) == 6 * S + 12);
    assert!(offset_of!(GradleDependencyV1, value_start) == 6 * S + 16);
    assert!(offset_of!(GradleDependencyV1, value_end) == 6 * S + 20);
    assert!(offset_of!(GradleDependencyV1, kind) == 6 * S + 24);
    assert!(size_of::<GradleDependencyV1>() == (6 * S + 28).next_multiple_of(align_of::<usize>()));
    assert!(align_of::<GradleDependencyV1>() == align_of::<usize>());
};

/// [`GradleDependencyV1::kind`]: a version-catalog accessor.
pub const DEP_CATALOG: u32 = 1;
/// [`GradleDependencyV1::kind`]: a string coordinate.
pub const DEP_COORDINATE: u32 = 2;

/// [`PluginExtV1::check_gradle_dependency`]: one declaration, the rest as `PluginV1::check`.
pub type CheckGradleDependencyFn = extern "C" fn(dep: *const GradleDependencyV1, enabled: *const u8, report: ReportFn, ctx: *mut c_void);

/// One call of a dependency block of a Kotlin build script ([`PluginExtV1::check_gradle_method_call`]):
/// what lint's `checkMethodCall` is handed. Its layout never changes: a later need is a new struct
/// with a hook of its own. Every string is UTF-8 and every array borrowed for the call; offsets are
/// bytes into the script as greenlight read it (line ends `\n`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GradleMethodCallV1 {
    /// The script, relative to the project's root, `/`-separated.
    pub path: PluginStrV1,
    /// The call's name (lint's `statement`): `implementation`, `exclude`, `platform`, …
    pub statement: PluginStrV1,
    /// The block the call is in (lint's `parent`): `dependencies`, `constraints`, …
    pub parent: PluginStrV1,
    /// The receiver of that block's call or the block around it (lint's `parentParent`); empty
    /// when there is none.
    pub parent_parent: PluginStrV1,
    /// lint's `namedArguments`, `named_len` of them in the order written: name (without
    /// backticks) and expression as written. Null when there are none.
    pub named: *const GradleNamedArgumentV1,
    /// lint's `unnamedArguments`, `unnamed_len` of them, each as written; the trailing lambda
    /// last. Null when there are none.
    pub unnamed: *const PluginStrV1,
    pub named_len: u32,
    pub unnamed_len: u32,
    /// The call (lint's `cookie`): bytes `call_start..call_end`.
    pub call_start: u32,
    pub call_end: u32,
}

/// One named argument of a [`GradleMethodCallV1`]. Its layout never changes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GradleNamedArgumentV1 {
    pub name: PluginStrV1,
    pub value: PluginStrV1,
}

// `GradleMethodCallV1` and `GradleNamedArgumentV1` are frozen: an edit that moves a field or
// changes the size fails to build. Four strings of two words each, two pointers, four `u32`s: no
// padding on 32- or 64-bit targets.
const _: () = {
    use std::mem::{align_of, offset_of, size_of};
    const S: usize = size_of::<PluginStrV1>();
    const W: usize = size_of::<usize>();
    assert!(offset_of!(GradleNamedArgumentV1, name) == 0 && offset_of!(GradleNamedArgumentV1, value) == S);
    assert!(size_of::<GradleNamedArgumentV1>() == 2 * S && align_of::<GradleNamedArgumentV1>() == align_of::<usize>());
    assert!(offset_of!(GradleMethodCallV1, path) == 0);
    assert!(offset_of!(GradleMethodCallV1, statement) == S);
    assert!(offset_of!(GradleMethodCallV1, parent) == 2 * S);
    assert!(offset_of!(GradleMethodCallV1, parent_parent) == 3 * S);
    assert!(offset_of!(GradleMethodCallV1, named) == 4 * S);
    assert!(offset_of!(GradleMethodCallV1, unnamed) == 4 * S + W);
    assert!(offset_of!(GradleMethodCallV1, named_len) == 4 * S + 2 * W);
    assert!(offset_of!(GradleMethodCallV1, unnamed_len) == 4 * S + 2 * W + 4);
    assert!(offset_of!(GradleMethodCallV1, call_start) == 4 * S + 2 * W + 8);
    assert!(offset_of!(GradleMethodCallV1, call_end) == 4 * S + 2 * W + 12);
    assert!(size_of::<GradleMethodCallV1>() == 4 * S + 2 * W + 16);
    assert!(align_of::<GradleMethodCallV1>() == align_of::<usize>());
};

/// [`PluginExtV1::check_gradle_method_call`]: one call, the rest as `PluginV1::check`.
pub type CheckGradleMethodCallFn = extern "C" fn(call: *const GradleMethodCallV1, enabled: *const u8, report: ReportFn, ctx: *mut c_void);

/// What phases serve one rule of a plugin ([`PluginExtV1::issue_caps`]). This layout never
/// changes: a new phase is a new bit of `phases` (with its hook, if it has one, at the end of
/// [`PluginExtV1`]), and other per-rule data a later version needs is an array of its own there.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IssueCapsV1 {
    /// `CAP_*` bits. Bits this greenlight does not know are ignored, as is a bit for a phase the
    /// plugin as a whole does not run (`syntactic`, `typed`, `wants_project` 0, or its hook null).
    pub phases: u32,
    /// Bit `1 << (XmlKind as u32)` for each kind of XML file whose hook (`check_xml_v2`,
    /// `check_xml`) may report the rule or record a fact for it; only bits also in
    /// [`PluginExtV1::xml_kinds`] count, and kinds this greenlight does not know are ignored.
    pub xml_kinds: u32,
}

/// [`IssueCapsV1::phases`]: the first pass over Kotlin files (`check_kt_parsed`, `check`).
pub const CAP_KOTLIN: u32 = 1 << 0;
/// [`IssueCapsV1::phases`]: the second pass, with type queries (`check_typed_parsed`, `check_typed`).
/// A rule whose typed hook may report it, or record a fact for it, must carry this bit: the host
/// judges "needs types" from it, and drops what that hook reports for a rule without it.
pub const CAP_TYPED: u32 = 1 << 1;
/// [`IssueCapsV1::phases`]: once after every file (`finish_project`). A rule with it gets every
/// other phase it has entered in every file its project hook may read facts of, whether the rule
/// itself is on in that file or not.
pub const CAP_PROJECT: u32 = 1 << 2;
/// [`IssueCapsV1::phases`]: the dependency declarations of Kotlin build scripts
/// (`check_gradle_dependency`).
pub const CAP_GRADLE: u32 = 1 << 3;
/// [`IssueCapsV1::phases`]: the calls of the dependency blocks of Kotlin build scripts
/// (`check_gradle_method_call`).
pub const CAP_GRADLE_CALLS: u32 = 1 << 4;
/// The `CAP_*` bits this greenlight knows.
pub const CAP_KNOWN: u32 = CAP_KOTLIN | CAP_TYPED | CAP_PROJECT | CAP_GRADLE | CAP_GRADLE_CALLS;

impl PluginExtV1 {
    /// What a plugin built against this `greenlight` puts in [`PluginExtV1::size`]: the end of the
    /// last field, not `size_of::<PluginExtV1>()`. The two differ once the struct has trailing
    /// padding, and a field added later may be laid out inside it; a plugin that counted the
    /// padding would then seem to have that field, and the host would read its padding as the
    /// field instead of taking the default. A field added to the struct is added here too.
    pub const SIZE: u32 = (std::mem::offset_of!(PluginExtV1, check_gradle_method_call) + std::mem::size_of::<Option<CheckGradleMethodCallFn>>()) as u32;
}

// The first layout of the extension has no trailing padding, so the plugins built before `SIZE`
// replaced `size_of` in the contract (they put `size_of::<PluginExtV1>()` in `size`) report what
// `SIZE` says. A later field may add padding, and this then no longer holds: delete it, and keep
// `SIZE` the end of the last field. (`issue_caps`, `check_gradle_dependency` and
// `check_gradle_method_call`, pointers after a pointer, added none.)
const _: () = assert!(PluginExtV1::SIZE as usize == std::mem::size_of::<PluginExtV1>());
// The per-rule array's stride is fixed.
const _: () = assert!(std::mem::size_of::<IssueCapsV1>() == 8 && std::mem::align_of::<IssueCapsV1>() == 4);
// A null function pointer is `None`: `Option<extern "C" fn>` is a plain pointer in C.
const _: () = assert!(std::mem::size_of::<Option<CheckXmlFn>>() == std::mem::size_of::<*const c_void>());
const _: () = assert!(std::mem::size_of::<Option<CheckKtParsedFn>>() == std::mem::size_of::<*const c_void>());
const _: () = assert!(std::mem::size_of::<Option<CheckTypedParsedFn>>() == std::mem::size_of::<*const c_void>());
const _: () = assert!(std::mem::size_of::<Option<CheckXmlV2Fn>>() == std::mem::size_of::<*const c_void>());
const _: () = assert!(std::mem::size_of::<Option<FinishProjectFn>>() == std::mem::size_of::<*const c_void>());
const _: () = assert!(std::mem::size_of::<Option<CheckGradleDependencyFn>>() == std::mem::size_of::<*const c_void>());
// The new field lies after the end of every earlier layout: a plugin built before it never covers it.
const _: () = assert!(std::mem::offset_of!(PluginExtV1, check_gradle_dependency) == std::mem::offset_of!(PluginExtV1, issue_caps) + std::mem::size_of::<*const IssueCapsV1>());
const _: () = assert!(std::mem::size_of::<Option<CheckGradleMethodCallFn>>() == std::mem::size_of::<*const c_void>());
const _: () =
    assert!(std::mem::offset_of!(PluginExtV1, check_gradle_method_call) == std::mem::offset_of!(PluginExtV1, check_gradle_dependency) + std::mem::size_of::<Option<CheckGradleDependencyFn>>());

/// A type query from a plugin: `op` (`Q_*`) about the node of the checked file at bytes
/// `start..end` (or about the name `arg`). Each answer comes back through `answer`, with `actx`;
/// the return is 0 when the host cannot tell, 1 when it answered, 2 when it answered and the
/// answers are all there are (supertypes).
pub type QueryFn = extern "C" fn(qctx: *mut c_void, op: u32, start: u32, end: u32, arg: *const u8, arg_len: usize, answer: AnswerFn, actx: *mut c_void) -> u32;
pub type AnswerFn = extern "C" fn(actx: *mut c_void, s: *const u8, len: usize);

/// The declarations a call can mean: one answer each, `kind\nowner\nname\nmember` (kind `f`
/// function, `c` constructor, `p` property; member `1` or `0`).
pub const Q_CALLEES: u32 = 1;
/// The qualified names of a class-like node's supertypes, itself first.
pub const Q_SUPERTYPES: u32 = 2;
/// The same for the class named `arg`.
pub const Q_SUPERTYPES_OF: u32 = 3;
/// The qualified name of an annotation entry's class.
pub const Q_ANNOTATION: u32 = 4;
/// The resolved type of an expression node (`ResolvedType::encode`).
pub const Q_TYPE_OF_EXPR: u32 = 5;
/// The resolved type of a `TypeReference` node (`ResolvedType::encode`).
pub const Q_TYPE_OF_REF: u32 = 6;
/// Properties declared directly on class `arg`: one answer each, `name\nty\nflags` (flags bits:
/// 1 = var, 2 = const, 4 = ctor_param; `ty` is empty when unknown).
pub const Q_CLASS_PROPERTIES: u32 = 7;
/// Qualified names of annotations on class `arg`.
pub const Q_CLASS_ANNOTATIONS: u32 = 8;
/// Whether the node is inside a `@Composable` scope (returns 0 = unknown, 1 = false, 2 = true).
pub const Q_IS_IN_COMPOSABLE: u32 = 9;
/// The resolved receiver type of a call expression (`ResolvedType::encode`).
pub const Q_RECEIVER_TYPE: u32 = 10;

// SAFETY: the pointers in these structs point at data the plugin leaks for the life of the
// process and never changes after building it.
unsafe impl Send for PluginV1 {}
unsafe impl Sync for PluginV1 {}
unsafe impl Send for RuleInfoV1 {}
unsafe impl Sync for RuleInfoV1 {}
unsafe impl Send for PluginExtV1 {}
unsafe impl Sync for PluginExtV1 {}

fn xml_kinds_of(mask: u32) -> Vec<XmlKind> {
    ALL_XML.iter().copied().filter(|&k| mask & (1u32 << k as u32) != 0).collect()
}

/// The bits of the kinds of XML file this greenlight knows.
fn known_xml() -> u32 {
    ALL_XML.iter().fold(0u32, |m, &k| m | 1u32 << k as u32)
}

// ---------------------------------------------------------------------------------------------
// The host side: loading a plugin and running it as one more check.

/// The platform's dynamic loader: `dlopen`/`dlsym` on macOS and Linux, `LoadLibraryW` /
/// `GetProcAddress` from kernel32 on Windows. A library, once opened, is never closed.
#[cfg(unix)]
mod dl {
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    use std::path::Path;

    extern "C" {
        fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlerror() -> *const c_char;
    }

    const RTLD_NOW: c_int = 2;

    /// Open the library at `path`, or say why not (the loader's own message).
    pub fn open(path: &Path) -> Result<*mut c_void, String> {
        let c = CString::new(path.as_os_str().to_string_lossy().as_bytes()).map_err(|_| "bad path".to_string())?;
        // SAFETY: `c` is a valid NUL-terminated string; dlerror's message is read right after the
        // failing call, on the same thread.
        unsafe {
            let handle = dlopen(c.as_ptr(), RTLD_NOW);
            if handle.is_null() {
                return Err(super::cstr(dlerror()));
            }
            Ok(handle)
        }
    }

    /// The address of the exported symbol `name`, or null.
    pub fn sym(handle: *mut c_void, name: &CStr) -> *mut c_void {
        // SAFETY: `handle` came from `open` and is never closed; `name` is NUL-terminated.
        unsafe { dlsym(handle, name.as_ptr()) }
    }
}

#[cfg(windows)]
mod dl {
    use std::ffi::{c_char, c_void, CStr};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
        fn GetLastError() -> u32;
    }

    /// Open the DLL at `path`, or say why not (the system's message for the error code).
    pub fn open(path: &Path) -> Result<*mut c_void, String> {
        // LoadLibraryW wants backslashes in a path, and a configuration file may well use `/`.
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().map(|c| if c == u16::from(b'/') { u16::from(b'\\') } else { c }).collect();
        if wide.contains(&0) {
            return Err("bad path".to_string());
        }
        wide.push(0);
        // SAFETY: `wide` is a valid NUL-terminated UTF-16 string; GetLastError is read right after
        // the failing call, on the same thread.
        unsafe {
            let handle = LoadLibraryW(wide.as_ptr());
            if handle.is_null() {
                // std formats the code with FormatMessageW, as dlerror's text is the loader's own:
                // "The specified module could not be found. (os error 126)".
                return Err(std::io::Error::from_raw_os_error(GetLastError() as i32).to_string());
            }
            Ok(handle)
        }
    }

    /// The address of the exported symbol `name`, or null.
    pub fn sym(handle: *mut c_void, name: &CStr) -> *mut c_void {
        // SAFETY: `handle` came from `open` and is never freed; `name` is NUL-terminated.
        unsafe { GetProcAddress(handle, name.as_ptr()) }
    }
}

/// A loaded plugin, as a check of greenlight's: its rules are its issues.
pub struct Plugin {
    api: &'static PluginV1,
    ext: Option<Ext>,
    metas: &'static [&'static RuleMeta],
    xml_kinds: &'static [XmlKind],
    /// Per rule, the phases that serve it, from `issue_caps`: `None` for a plugin without it.
    phases: Option<&'static [IssuePhases]>,
    /// The rules the second pass serves (`typed_issues`), from `phases`: `None` without them.
    typed_metas: Option<&'static [&'static RuleMeta]>,
    /// With `issue_caps`, per rule whether the second pass may report it (`phases[i].typed`);
    /// `sem_file` drops what it collects for any other rule (a plugin that under-declares).
    typed_rule: Option<&'static [bool]>,
    /// With `issue_caps`, whether some rule has both `CAP_TYPED` and `CAP_PROJECT`: only then can
    /// a fact recorded by the second pass be read by a rule that is typed, so `sem_file` drops
    /// those facts otherwise.
    typed_facts: bool,
    pub name: String,
    pub version: String,
}

fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the plugin's strings are NUL-terminated and live as long as the process.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// What this host read of a plugin's `PluginExtV1`: each field the plugin's `size` covers, and
/// for each it does not (a plugin built before the field was added) the default that means "as a
/// plugin without the extension". Fields past the ones this host knows (a plugin built after they
/// were added) are never read.
#[derive(Clone, Copy, Debug)]
struct Ext {
    /// Default 1: call `PluginV1::check`, as for a plugin without the extension.
    syntactic: bool,
    /// Default 0; also 0 without a `check_typed` or `check_typed_parsed` to call.
    typed: bool,
    /// Default 0; also 0 without a `check_xml` or `check_xml_v2` to call.
    xml_kinds: u32,
    check_typed: Option<CheckTypedFn>,
    check_xml: Option<CheckXmlFn>,
    /// Default false; also false without a `finish_project` to call.
    wants_project: bool,
    check_kt_parsed: Option<CheckKtParsedFn>,
    check_typed_parsed: Option<CheckTypedParsedFn>,
    check_xml_v2: Option<CheckXmlV2Fn>,
    finish_project: Option<FinishProjectFn>,
    /// Default `None`, as is a null pointer: every rule served by every phase the plugin has.
    issue_caps: Option<&'static [IssueCapsV1]>,
    /// Default `None`: no dependency declaration is handed over.
    check_gradle_dependency: Option<CheckGradleDependencyFn>,
    /// Default `None`: no call of a dependency block is handed over.
    check_gradle_method_call: Option<CheckGradleMethodCallFn>,
}

/// Field `$field` (of type `$ty`) of the plugin's extension at `$p`, if the plugin's `$size`
/// covers it; `None` without reading it if not.
macro_rules! ext_field {
    ($p:expr, $size:expr, $field:ident: $ty:ty) => {
        ext_field!(PluginExtV1, $p, $size, $field: $ty)
    };
    ($s:ty, $p:expr, $size:expr, $field:ident: $ty:ty) => {{
        let off = std::mem::offset_of!($s, $field);
        if off + std::mem::size_of::<$ty>() <= $size {
            Some(($p as *const u8).add(off).cast::<$ty>().read_unaligned())
        } else {
            None
        }
    }};
}

/// Read a plugin's extension, as `Ext` says, with the origins of its `rule_count` rules (empty:
/// all custom). `None`, as for a plugin without one: a null pointer, a `size` too small to hold
/// `size` and `rule_count` (0 included), or a `rule_count` other than the plugin's.
///
/// A null or misaligned `issue_caps` is no `issue_caps` (every rule served by every phase): a
/// slice of a misaligned pointer would be undefined behaviour.
///
/// # Safety
/// `p` is null or points at least at `size` readable bytes, its first field a `u32` `size`. If
/// `size` covers them: a non-null `origins` points at `rule_count` readable bytes, and a non-null
/// `issue_caps` aligned for [`IssueCapsV1`] at `rule_count` readable `IssueCapsV1`; both stay
/// valid, unchanged, for the life of the process.
unsafe fn read_ext(p: *const PluginExtV1, rule_count: u32) -> Option<(Ext, &'static [u8])> {
    if p.is_null() {
        return None;
    }
    let size = (p as *const u32).read_unaligned() as usize;
    if ext_field!(p, size, rule_count: u32)? != rule_count {
        return None;
    }
    let check_typed = ext_field!(p, size, check_typed: Option<CheckTypedFn>).flatten();
    let check_xml = ext_field!(p, size, check_xml: Option<CheckXmlFn>).flatten();
    let tree_ok = ext_field!(p, size, tree_abi: u32) == Some(TREE_ABI);
    let check_kt_parsed = if tree_ok { ext_field!(p, size, check_kt_parsed: Option<CheckKtParsedFn>).flatten() } else { None };
    let check_typed_parsed = if tree_ok { ext_field!(p, size, check_typed_parsed: Option<CheckTypedParsedFn>).flatten() } else { None };
    let check_xml_v2 = ext_field!(p, size, check_xml_v2: Option<CheckXmlV2Fn>).flatten();
    let finish_project = ext_field!(p, size, finish_project: Option<FinishProjectFn>).flatten();
    let wants_project = finish_project.is_some() && ext_field!(p, size, wants_project: u8).is_some_and(|b| b != 0);
    let issue_caps = ext_field!(p, size, issue_caps: *const IssueCapsV1).filter(|c| !c.is_null() && c.is_aligned());
    let issue_caps: Option<&'static [IssueCapsV1]> = issue_caps.map(|c| if rule_count == 0 { &[][..] } else { std::slice::from_raw_parts(c, rule_count as usize) });
    let check_gradle_dependency = ext_field!(p, size, check_gradle_dependency: Option<CheckGradleDependencyFn>).flatten();
    let check_gradle_method_call = ext_field!(p, size, check_gradle_method_call: Option<CheckGradleMethodCallFn>).flatten();
    let ext = Ext {
        syntactic: ext_field!(p, size, syntactic: u8).map_or(true, |s| s != 0),
        typed: (check_typed.is_some() || check_typed_parsed.is_some()) && ext_field!(p, size, typed: u8).is_some_and(|t| t != 0),
        xml_kinds: if check_xml.is_some() || check_xml_v2.is_some() { ext_field!(p, size, xml_kinds: u32).unwrap_or(0) } else { 0 },
        check_typed,
        check_xml,
        wants_project,
        check_kt_parsed,
        check_typed_parsed,
        check_xml_v2,
        finish_project,
        issue_caps,
        check_gradle_dependency,
        check_gradle_method_call,
    };
    let origins = ext_field!(p, size, origins: *const u8).unwrap_or(std::ptr::null());
    let origins: &'static [u8] = if origins.is_null() || rule_count == 0 { &[] } else { std::slice::from_raw_parts(origins, rule_count as usize) };
    Some((ext, origins))
}

type EntryFn = extern "C" fn() -> *const PluginV1;
type ExtEntryFn = extern "C" fn() -> *const PluginExtV1;

/// Load a plugin. The library stays loaded for the life of the process.
pub fn load(path: &Path) -> Result<Plugin, String> {
    #[cfg(not(any(unix, windows)))]
    {
        return Err(format!("{}: plugins are supported on macOS, Linux and Windows", path.display()));
    }
    #[cfg(any(unix, windows))]
    {
        let handle = dl::open(path).map_err(|e| format!("{}: {}", path.display(), e))?;
        let mut sym = dl::sym(handle, c"greenlight_plugin_v1");
        let mut ext_sym = dl::sym(handle, c"greenlight_plugin_v1_ext");
        if sym.is_null() {
            // A plugin built before the project was renamed from dittomark: the same interface
            // under the old symbol names.
            sym = dl::sym(handle, c"dittomark_plugin_v1");
            ext_sym = dl::sym(handle, c"dittomark_plugin_v1_ext");
        }
        if sym.is_null() {
            return Err(format!("{}: not a greenlight plugin (no `greenlight_plugin_v1`)", path.display()));
        }
        // SAFETY: the symbols' types are the ones the interface defines; `from_entries` checks
        // the version before it reads anything else, or calls anything else.
        unsafe {
            let entry: EntryFn = std::mem::transmute(sym);
            let ext_entry: Option<ExtEntryFn> = (!ext_sym.is_null()).then(|| std::mem::transmute::<*mut c_void, ExtEntryFn>(ext_sym));
            let ext_call = || ext_entry.map_or(std::ptr::null(), |e| e());
            from_entries(&path.display().to_string(), &|| entry(), ext_entry.is_some().then_some(&ext_call as &dyn Fn() -> *const PluginExtV1))
        }
    }
}

/// The plugin whose exported functions are `entry` (`greenlight_plugin_v1`) and `ext_entry`
/// (`greenlight_plugin_v1_ext`, if it has one). Of a plugin of another interface version, only
/// `entry` is called and only `abi` read: it is refused with both versions named.
///
/// # Safety
/// `entry` returns null or a pointer to a struct whose first field is a `u32` interface version,
/// and, when that version is `ABI`, a `PluginV1` that lives as long as the process; `ext_entry`,
/// if called, returns what `read_ext` takes.
unsafe fn from_entries(what: &str, entry: &dyn Fn() -> *const PluginV1, ext_entry: Option<&dyn Fn() -> *const PluginExtV1>) -> Result<Plugin, String> {
    let api = entry();
    if api.is_null() {
        return Err(format!("{what}: not a greenlight plugin (`greenlight_plugin_v1` returned null)"));
    }
    // Only the version, before anything of a layout that may not be this one is read.
    let abi = (api as *const u32).read_unaligned();
    if abi != ABI {
        return Err(format!(
            "{what}: a plugin for greenlight plugin interface version {abi}, and this greenlight speaks version {ABI}: rebuild the plugin against a greenlight crate that speaks version {ABI}"
        ));
    }
    let api = &*api;
    if api.rules.is_null() && api.rule_count != 0 {
        return Err(format!("{what}: a plugin with {} rules and no rule list", api.rule_count));
    }
    let (ext, origins) = match ext_entry.and_then(|e| read_ext(e(), api.rule_count)) {
        Some((e, o)) => (Some(e), o),
        None => (None, &[][..]),
    };
    let infos: &[RuleInfoV1] = if api.rule_count == 0 { &[] } else { std::slice::from_raw_parts(api.rules, api.rule_count as usize) };
    let name = cstr(api.name);
    let set_default: &'static str = Box::leak(name.clone().into_boxed_str());
    let metas: Vec<&'static RuleMeta> = infos
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let set = cstr(r.set);
            &*Box::leak(Box::new(RuleMeta {
                id: Box::leak(cstr(r.id).into_boxed_str()),
                origin: match origins.get(i).copied() {
                    Some(1) => Origin::Lint,
                    Some(2) => Origin::Ktlint,
                    _ => Origin::Custom,
                },
                set: if set.is_empty() { set_default } else { Box::leak(set.into_boxed_str()) },
                default_active: r.default_active != 0,
                severity: match r.severity {
                    0 => Severity::Info,
                    1 => Severity::Warning,
                    _ => Severity::Error,
                },
                default_excludes: &[],
                aliases: &[],
            }))
        })
        .collect();
    let xml_kinds: &'static [XmlKind] = Box::leak(xml_kinds_of(ext.map_or(0, |e| e.xml_kinds)).into_boxed_slice());
    let metas: &'static [&'static RuleMeta] = Box::leak(metas.into_boxed_slice());
    let phases = ext.and_then(issue_phases).map(|p| &*Box::leak(p.into_boxed_slice()));
    // A rule no typed hook serves is decided without types (`Registry::typed`): `--no-types`, a
    // module whose model is out of date and the lint hand-off treat it as the syntax, XML or
    // project rule it is, not as the rest of the plugin. `phases[i].typed` is already masked by
    // the plugin-wide `typed` flag (and its hook being there).
    let typed_metas = phases.map(|p| &*Box::leak(metas.iter().zip(p).filter(|(_, ph)| ph.typed).map(|(&m, _)| m).collect::<Vec<_>>().into_boxed_slice()));
    let typed_rule = phases.map(|p| &*Box::leak(p.iter().map(|ph| ph.typed).collect::<Vec<_>>().into_boxed_slice()));
    let typed_facts = phases.is_some_and(|p| p.iter().any(|ph| ph.typed && ph.project));
    Ok(Plugin { api, ext, metas, xml_kinds, phases, typed_metas, typed_rule, typed_facts, version: cstr(api.version), name })
}

/// What the host makes of a plugin's `issue_caps`: per rule, the phases it knows that serve it,
/// each only if the plugin as a whole runs it (its flag on and its hook there). `None` without
/// `issue_caps`.
fn issue_phases(e: Ext) -> Option<Vec<IssuePhases>> {
    let xml = e.xml_kinds & known_xml();
    Some(
        e.issue_caps?
            .iter()
            .map(|c| IssuePhases {
                kotlin: e.syntactic && c.phases & CAP_KOTLIN != 0,
                typed: e.typed && c.phases & CAP_TYPED != 0,
                project: e.wants_project && c.phases & CAP_PROJECT != 0,
                xml: xml & c.xml_kinds,
                gradle: e.check_gradle_dependency.is_some() && c.phases & CAP_GRADLE != 0,
                gradle_calls: e.check_gradle_method_call.is_some() && c.phases & CAP_GRADLE_CALLS != 0,
            })
            .collect(),
    )
}

struct Collected {
    found: Vec<(u32, u32, u32, u32, String)>,
    facts: Vec<(u16, u16, u32, Vec<u8>, Vec<u8>, Vec<u8>, u64)>,
}

impl Collected {
    fn new() -> Self {
        Self { found: Vec::new(), facts: Vec::new() }
    }
}

extern "C" fn collect(ctx: *mut c_void, rule: u32, offset: u32, line: u32, col: u32, msg: *const u8, len: usize) {
    // SAFETY: `ctx` is the `Collected` passed to `check` below, alive for the call; `msg` points
    // at `len` bytes for the duration of this callback.
    let c = unsafe { &mut *(ctx as *mut Collected) };
    let text = unsafe { std::slice::from_raw_parts(msg, len) };
    c.found.push((rule, offset, line, col, String::from_utf8_lossy(text).into_owned()));
}

extern "C" fn collect_fact(
    ctx: *mut c_void,
    owner: u16,
    tag: u16,
    off: u32,
    a: *const u8,
    a_len: usize,
    b: *const u8,
    b_len: usize,
    c_ptr: *const u8,
    c_len: usize,
    n: u64,
) {
    let col = unsafe { &mut *(ctx as *mut Collected) };
    let slice = |p: *const u8, l: usize| -> Vec<u8> {
        if l == 0 || p.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(p, l) }.to_vec() }
    };
    col.facts.push((owner, tag, off, slice(a, a_len), slice(b, b_len), slice(c_ptr, c_len), n));
}

extern "C" fn collect_project(ctx: *mut c_void, rule: u32, file: u32, line: u32, col: u32, msg: *const u8, len: usize) {
    let out = unsafe { &mut *(ctx as *mut Vec<(u32, u32, u32, u32, String)>) };
    let text = if len == 0 || msg.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(msg, len) } };
    out.push((rule, file, line, col, String::from_utf8_lossy(text).into_owned()));
}

impl Plugin {

    /// Hand the configuration to the plugin (detekt-style YAML text).
    pub fn configure(&self, yaml: &str) {
        (self.api.configure)(yaml.as_ptr(), yaml.len());
    }

    fn enabled(&self, out: &Sink) -> Option<Vec<u8>> {
        let enabled: Vec<u8> = self.metas.iter().map(|m| out.is_enabled(m) as u8).collect();
        enabled.iter().any(|&e| e != 0).then_some(enabled)
    }

    /// Report what the plugin found, each about the node (or element) `node_at` says. `typed`: from
    /// the second pass, whose findings and facts are kept only for a rule `issue_caps` says it serves
    /// (a hand-written plugin may declare less than its hook does; the host judges "needs types"
    /// from `CAP_TYPED`, so a rule without it must not report from a pass that runs with types).
    fn report(&self, c: Collected, len: usize, typed: bool, node_at: impl Fn(u32) -> u32, out: &mut Sink) {
        for (rule, off, line, col, msg) in c.found {
            let Some(&meta) = self.metas.get(rule as usize) else { continue };
            if typed && !self.typed_rule.is_none_or(|t| t.get(rule as usize).copied().unwrap_or(false)) {
                continue;
            }
            let off = off.min(len as u32);
            let node = if meta.origin == Origin::Ktlint { u32::MAX } else { node_at(off) };
            if line == 0 {
                out.report(meta, node, off, msg);
            } else {
                out.report_line_col(meta, node, line, col, msg);
            }
        }
        // A fact of the second pass is read by a rule that is typed (`typed_facts`).
        let facts = if typed && self.typed_rule.is_some() && !self.typed_facts { Vec::new() } else { c.facts };
        for (owner, tag, off, a, b, c_bytes, n) in facts {
            let off = off.min(len as u32);
            let node = node_at(off);
            let packed = ((owner & 0xFF) << 8) | (tag & 0xFF);
            out.fact(packed, node, off, &a, &b, &c_bytes, n);
        }
    }
}

/// The node a finding at `off` is about, for `@Suppress`: the innermost node that holds it.
fn node_at(f: &KtFile, off: u32) -> u32 {
    let mut best = 0u32;
    let mut n = 0u32;
    let len = f.tree.len();
    while n < len {
        let (s, e) = f.span(n);
        if s <= off && off < e.max(s + 1) {
            best = n;
            n += 1; // descend
        } else {
            n = f.tree.end[n as usize]; // skip the subtree
        }
    }
    best
}

/// The element a finding at `off` is about, for `tools:ignore`: the innermost that holds it.
fn element_at(f: &XmlFile, off: u32) -> u32 {
    let mut best = u32::MAX;
    for e in f.elems() {
        let el = &f.doc.elems[e as usize];
        if el.start <= off && off < el.close_end.max(el.start + 1) {
            best = e;
        }
    }
    best
}

/// What `host_query` answers from: the file of the second pass and its resolver.
struct HostQuery<'x> {
    f: &'x KtFile<'x>,
    r: &'x mut dyn Resolver,
}

fn node_with_span(f: &KtFile, start: u32, end: u32, kinds: &[K]) -> Option<u32> {
    (0..f.tree.len()).find(|&n| kinds.contains(&f.tree.k(n)) && f.span(n) == (start, end))
}

extern "C" fn host_query(qctx: *mut c_void, op: u32, start: u32, end: u32, arg: *const u8, arg_len: usize, answer: AnswerFn, actx: *mut c_void) -> u32 {
    // SAFETY: `qctx` is the `HostQuery` `sem_file` passes, alive for the plugin's call; `arg`
    // points at `arg_len` bytes for the duration of this one.
    let q = unsafe { &mut *(qctx as *mut HostQuery) };
    let arg = unsafe { std::slice::from_raw_parts(arg, arg_len) };
    let arg = std::str::from_utf8(arg).unwrap_or("");
    let say = |s: &str| answer(actx, s.as_ptr(), s.len());
    let lists = |r: Option<(Vec<String>, bool)>| match r {
        Some((names, complete)) => {
            for n in &names {
                say(n);
            }
            if complete {
                2
            } else {
                1
            }
        }
        None => 0,
    };
    let f = q.f;
    match op {
        Q_CALLEES => {
            let Some(n) = node_with_span(f, start, end, &[K::Call]) else { return 0 };
            let Some(ms) = q.r.callees(n) else { return 0 };
            for m in ms {
                let kind = match m.kind {
                    MethodKind::Function => 'f',
                    MethodKind::Constructor => 'c',
                    MethodKind::Property => 'p',
                };
                say(&format!("{kind}\n{}\n{}\n{}", m.owner, m.name, m.member as u8));
            }
            1
        }
        Q_SUPERTYPES => {
            let Some(n) = node_with_span(f, start, end, &[K::Class, K::ObjectDeclaration, K::ObjectLiteral, K::EnumEntry]) else { return 0 };
            lists(q.r.supertypes(n))
        }
        Q_SUPERTYPES_OF => lists(q.r.supertypes_of(arg)),
        Q_ANNOTATION => {
            let Some(n) = node_with_span(f, start, end, &[K::AnnotationEntry]) else { return 0 };
            match q.r.annotation(n) {
                Some(a) => {
                    say(&a);
                    1
                }
                None => 0,
            }
        }
        Q_TYPE_OF_EXPR => {
            let kind_u8 = arg.parse::<u8>().ok();
            let Some(n) = (0..f.tree.len()).find(|&n| f.span(n) == (start, end) && kind_u8.is_none_or(|k| f.tree.k(n) as u8 == k)) else {
                return 0;
            };
            match q.r.type_of_expr(n) {
                Some(t) => {
                    say(&t.encode());
                    1
                }
                None => 0,
            }
        }
        Q_TYPE_OF_REF => {
            let Some(n) = node_with_span(f, start, end, &[K::TypeReference]) else { return 0 };
            match q.r.type_of_ref(n) {
                Some(t) => {
                    say(&t.encode());
                    1
                }
                None => 0,
            }
        }
        Q_RECEIVER_TYPE => {
            let Some(n) = node_with_span(f, start, end, &[K::Call]) else { return 0 };
            match q.r.receiver_type(n) {
                Some(t) => {
                    say(&t.encode());
                    1
                }
                None => 0,
            }
        }
        Q_CLASS_PROPERTIES => {
            let Some(props) = q.r.class_properties(arg) else { return 0 };
            for p in props {
                let flags = (p.is_var as u8) | ((p.is_const as u8) << 1) | ((p.is_ctor_param as u8) << 2);
                let ty = p.ty.as_ref().map_or_else(String::new, ResolvedType::encode);
                say(&format!("{}\n{ty}\n{flags}", p.name));
            }
            1
        }
        Q_CLASS_ANNOTATIONS => {
            let Some(anns) = q.r.class_annotations(arg) else { return 0 };
            for a in anns {
                say(&a);
            }
            1
        }
        Q_IS_IN_COMPOSABLE => {
            let kind_u8 = arg.parse::<u8>().ok();
            let Some(n) = (0..f.tree.len()).find(|&n| f.span(n) == (start, end) && kind_u8.is_none_or(|k| f.tree.k(n) as u8 == k)) else {
                return 0;
            };
            match q.r.is_in_composable(n) {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            }
        }
        _ => 0,
    }
}

fn encode_file_kind(k: FileKind) -> u8 {
    match k {
        FileKind::Kotlin => 0,
        FileKind::Script => 1,
        FileKind::Gradle => 2,
        FileKind::Asset => 4,
        FileKind::Dir => 5,
        FileKind::Java => 6,
        FileKind::Text => 7,
        FileKind::Blob => 8,
        FileKind::Xml(x) => 16 + ALL_XML.iter().position(|&k| k == x).unwrap_or(0) as u8,
    }
}

fn decode_file_kind(v: u8) -> FileKind {
    match v {
        0 => FileKind::Kotlin,
        1 => FileKind::Script,
        2 => FileKind::Gradle,
        4 => FileKind::Asset,
        5 => FileKind::Dir,
        6 => FileKind::Java,
        7 => FileKind::Text,
        8 => FileKind::Blob,
        v if v >= 16 => FileKind::Xml(ALL_XML.get((v - 16) as usize).copied().unwrap_or(XmlKind::Other)),
        _ => FileKind::Text,
    }
}

impl Plugin {
    fn enabled_kt(&self, script: bool, out: &Sink) -> Option<Vec<u8>> {
        let enabled: Vec<u8> = self.metas.iter().map(|m| (!(script && m.origin == Origin::Lint) && out.is_enabled(m)) as u8).collect();
        // A build script enters the Kotlin pass of a plugin whose dependency rule alone is on there
        // (`Engine::gate_open` opens it for either): call `check` only for a rule it serves.
        let any = match self.phases.filter(|_| script) {
            Some(phases) => enabled.iter().zip(phases).any(|(&e, p)| e != 0 && p.kotlin),
            None => enabled.iter().any(|&e| e != 0),
        };
        any.then_some(enabled)
    }

    /// `check_gradle_method_call` for the call `n`, if it is one of a dependency block
    /// (`lint::gradle::method_call`) and a rule it serves is on.
    fn gradle_method_call_node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        let Some(hook) = self.ext.and_then(|e| e.check_gradle_method_call) else { return };
        let Some(m) = crate::rules::lint::gradle::method_call(f, n) else { return };
        let Some(enabled) = self.enabled_gradle(out, |p| p.gradle_calls) else { return };
        let call = crate::api::lint::GradleMethodCall::of(f, &m);
        let s = |x: &str| PluginStrV1::from_bytes(x.as_bytes());
        let named: Vec<GradleNamedArgumentV1> = call.named_arguments.iter().map(|&(name, value)| GradleNamedArgumentV1 { name: s(name), value: s(value) }).collect();
        let unnamed: Vec<PluginStrV1> = call.unnamed_arguments.iter().map(|&v| s(v)).collect();
        let raw = GradleMethodCallV1 {
            path: s(call.path),
            statement: s(call.statement),
            parent: s(call.parent),
            parent_parent: s(call.parent_parent.unwrap_or("")),
            named: if named.is_empty() { std::ptr::null() } else { named.as_ptr() },
            unnamed: if unnamed.is_empty() { std::ptr::null() } else { unnamed.as_ptr() },
            named_len: named.len() as u32,
            unnamed_len: unnamed.len() as u32,
            call_start: call.call.start,
            call_end: call.call.end,
        };
        let mut c = Collected::new();
        hook(&raw, enabled.as_ptr(), collect, &mut c as *mut Collected as *mut c_void);
        // A finding at the cookie is about the call, as in a rule crate (what suppresses it);
        // elsewhere, the innermost node there.
        let node = |off: u32| if off == raw.call_start { m.call } else { node_at(f, off) };
        self.report(c, f.src.len(), false, node, out);
    }

    /// The `enabled` bytes for `check_gradle_dependency` (`serves`: `p.gradle`) or
    /// `check_gradle_method_call` (`p.gradle_calls`), when a rule on is served by it. A lint issue
    /// is on here as anywhere: the declarations and calls are lint's `GradleScanner`'s.
    fn enabled_gradle(&self, out: &Sink, serves: impl Fn(&IssuePhases) -> bool) -> Option<Vec<u8>> {
        let enabled: Vec<u8> = self.metas.iter().map(|m| out.is_enabled(m) as u8).collect();
        let any = match self.phases {
            Some(phases) => enabled.iter().zip(phases).any(|(&e, p)| e != 0 && serves(p)),
            None => enabled.iter().any(|&e| e != 0),
        };
        any.then_some(enabled)
    }
}

impl LintCheck for Plugin {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        self.metas
    }

    fn issue_phases(&self) -> Option<&[IssuePhases]> {
        self.phases
    }

    fn wants_kt_file(&self) -> bool {
        self.ext.map_or(true, |e| e.syntactic)
    }

    fn kt_file(&self, f: &KtFile, out: &mut Sink) {
        let Some(enabled) = self.enabled_kt(f.script, out) else { return };
        let mut c = Collected::new();
        if let Some(check_kt_parsed) = self.ext.and_then(|e| e.check_kt_parsed) {
            let parsed = ParsedKtV1::from_kt(f);
            let props_owned = out.ktlint.clone();
            let kv: Vec<PluginKvV1> = props_owned
                .as_deref()
                .map(|p| {
                    p.iter()
                        .map(|(k, v)| PluginKvV1 {
                            k: k.as_ptr(),
                            k_len: k.len(),
                            v: v.as_ptr(),
                            v_len: v.len(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            check_kt_parsed(
                f.path.as_ptr(),
                f.path.len(),
                f.src.as_ptr(),
                f.src.len(),
                f.script as u8,
                &parsed,
                kv.as_ptr(),
                kv.len(),
                enabled.as_ptr(),
                collect,
                &mut c as *mut Collected as *mut c_void,
                collect_fact,
                &mut c as *mut Collected as *mut c_void,
            );
        } else {
            (self.api.check)(f.path.as_ptr(), f.path.len(), f.src.as_ptr(), f.src.len(), f.script as u8, enabled.as_ptr(), collect, &mut c as *mut Collected as *mut c_void);
        }
        self.report(c, f.src.len(), false, |off| node_at(f, off), out);
    }

    fn wants_sem_file(&self) -> bool {
        self.ext.is_some_and(|e| e.typed)
    }

    /// With `issue_caps`, the rules a typed hook serves; without, every rule (`None`), as before.
    fn typed_issues(&self) -> Option<&'static [&'static RuleMeta]> {
        self.typed_metas
    }

    fn sem_needs_classpath(&self) -> bool {
        false
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        let Some(ext) = self.ext else { return };
        if ext.check_typed_parsed.is_none() && ext.check_typed.is_none() {
            return;
        }
        let Some(enabled) = self.enabled(out) else { return };
        let f = cx.f;
        let mut r = SemResolver { sem: &mut *cx.sem };
        let mut q = HostQuery { f, r: &mut r };
        let mut c = Collected::new();
        if let Some(check_typed_parsed) = ext.check_typed_parsed {
            let parsed = ParsedKtV1::from_kt(f);
            check_typed_parsed(
                f.path.as_ptr(),
                f.path.len(),
                f.src.as_ptr(),
                f.src.len(),
                &parsed,
                enabled.as_ptr(),
                collect,
                &mut c as *mut Collected as *mut c_void,
                host_query,
                &mut q as *mut HostQuery as *mut c_void,
                collect_fact,
                &mut c as *mut Collected as *mut c_void,
            );
        } else if let Some(check_typed) = ext.check_typed {
            check_typed(
                f.path.as_ptr(),
                f.path.len(),
                f.src.as_ptr(),
                f.src.len(),
                enabled.as_ptr(),
                collect,
                &mut c as *mut Collected as *mut c_void,
                host_query,
                &mut q as *mut HostQuery as *mut c_void,
            );
        }
        self.report(c, f.src.len(), true, |off| node_at(f, off), out);
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        self.xml_kinds
    }

    fn wants_xml_file(&self) -> bool {
        !self.xml_kinds.is_empty()
    }

    // The plugin decides itself what runs on a file its parser rejects, as the engine does.
    fn reads_raw_text(&self) -> bool {
        !self.xml_kinds.is_empty()
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        let Some(ext) = self.ext else { return };
        if ext.check_xml_v2.is_none() && ext.check_xml.is_none() {
            return;
        }
        let Some(enabled) = self.enabled(out) else { return };
        let mut c = Collected::new();
        if let Some(check_xml_v2) = ext.check_xml_v2 {
            check_xml_v2(
                f.path.as_ptr(),
                f.path.len(),
                f.src.as_ptr(),
                f.src.len(),
                f.kind as u32,
                enabled.as_ptr(),
                collect,
                &mut c as *mut Collected as *mut c_void,
                collect_fact,
                &mut c as *mut Collected as *mut c_void,
            );
        } else if let Some(check_xml) = ext.check_xml {
            check_xml(f.path.as_ptr(), f.path.len(), f.src.as_ptr(), f.src.len(), f.kind as u32, enabled.as_ptr(), collect, &mut c as *mut Collected as *mut c_void);
        }
        self.report(c, f.src.len(), false, |off| element_at(f, off), out);
    }

    fn gradle_kinds(&self) -> &'static [K] {
        if self.wants_gradle_dependencies() || self.wants_gradle_method_calls() {
            &[K::Call]
        } else {
            &[]
        }
    }

    // Its Gradle hooks are the dependency declarations and the calls of the dependency blocks:
    // the engine runs them only in a script of a module lint analyses (`lint::gradle::lint_analyses`).
    fn wants_gradle_dependencies(&self) -> bool {
        self.ext.is_some_and(|e| e.check_gradle_dependency.is_some())
    }

    fn wants_gradle_method_calls(&self) -> bool {
        self.ext.is_some_and(|e| e.check_gradle_method_call.is_some())
    }

    // lint's order: `checkMethodCall`, then `checkDslPropertyAssignment` for the same call.
    fn gradle_node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        self.gradle_method_call_node(f, n, out);
        let Some(hook) = self.ext.and_then(|e| e.check_gradle_dependency) else { return };
        let Some(d) = crate::rules::lint::gradle::declared_dependency(f, n) else { return };
        let Some(enabled) = self.enabled_gradle(out, |p| p.gradle) else { return };
        let dep = crate::api::lint::GradleDependency::of(f, &d);
        let s = |x: &str| PluginStrV1::from_bytes(x.as_bytes());
        let raw = GradleDependencyV1 {
            path: s(dep.path),
            property: s(dep.property),
            value: s(dep.value),
            notation: s(dep.notation),
            parent: s(dep.parent),
            parent_parent: s(dep.parent_parent.unwrap_or("")),
            statement_start: dep.statement.start,
            statement_end: dep.statement.end,
            property_start: dep.property_range.start,
            property_end: dep.property_range.end,
            value_start: dep.value_range.start,
            value_end: dep.value_range.end,
            kind: match dep.kind {
                crate::api::lint::DependencyKind::Catalog => DEP_CATALOG,
                crate::api::lint::DependencyKind::Coordinate => DEP_COORDINATE,
            },
        };
        let mut c = Collected::new();
        hook(&raw, enabled.as_ptr(), collect, &mut c as *mut Collected as *mut c_void);
        // A finding at one of the three cookies is about that node, as in a rule crate (what
        // suppresses it); elsewhere, the innermost node there.
        let st = &d.statement;
        let node = |off: u32| {
            if off == raw.value_start {
                st.value
            } else if off == raw.statement_start {
                st.call
            } else {
                node_at(f, off)
            }
        };
        self.report(c, f.src.len(), false, node, out);
    }

    fn wants_project(&self) -> bool {
        self.ext.is_some_and(|e| e.wants_project)
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let Some(finish_project) = self.ext.filter(|e| e.wants_project).and_then(|e| e.finish_project) else { return };
        let enabled: Vec<u8> = self.metas.iter().map(|m| out.is_enabled(m) as u8).collect();
        if !enabled.iter().any(|&e| e != 0) {
            return;
        }
        let files: Vec<PluginFileV1> = p
            .files
            .iter()
            .map(|sf| PluginFileV1 {
                rel: PluginStrV1::from_bytes(sf.rel.as_bytes()),
                kind: encode_file_kind(sf.kind),
            })
            .collect();
        let facts: Vec<PluginFactV1> = p
            .all_own()
            .iter()
            .map(|f| PluginFactV1 {
                owner: f.tag >> 8,
                tag: f.tag & 0xFF,
                file: f.file,
                off: f.off,
                line: f.line,
                col: f.col,
                a: PluginStrV1::from_bytes(p.s(f.a)),
                b: PluginStrV1::from_bytes(p.s(f.b)),
                c: PluginStrV1::from_bytes(p.s(f.c)),
                ignore: PluginStrV1::from_bytes(p.s(f.ignore)),
                n: f.n,
            })
            .collect();
        let mut found: Vec<(u32, u32, u32, u32, String)> = Vec::new();
        finish_project(
            files.as_ptr(),
            files.len(),
            p.min_sdk,
            facts.as_ptr(),
            facts.len(),
            enabled.as_ptr(),
            collect_project,
            &mut found as *mut _ as *mut c_void,
        );
        for (rule, file, line, col, msg) in found {
            let Some(&meta) = self.metas.get(rule as usize) else { continue };
            if (file as usize) < p.files.len() {
                out.report_at(meta, file, line, col, msg);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The plugin side: what `export_plugin!` builds.

/// The plugin's half, built once from its registration function.
pub struct Exported {
    registry: std::sync::RwLock<Registry>,
    infos: Vec<RuleInfoV1>,
    /// The index of each check's first issue among the rules.
    check_base: Vec<usize>,
    origins: Vec<u8>,
    issue_caps: Vec<IssueCapsV1>,
    api: PluginV1,
    ext: PluginExtV1,
}

thread_local! {
    static WORKSPACE: std::cell::RefCell<KtWorkspace> = std::cell::RefCell::new(KtWorkspace::default());
    static XML: std::cell::RefCell<XmlDoc> = std::cell::RefCell::new(XmlDoc::default());
}

type CheckTypedFn = extern "C" fn(*const u8, usize, *const u8, usize, *const u8, ReportFn, *mut c_void, QueryFn, *mut c_void);
type CheckXmlFn = extern "C" fn(*const u8, usize, *const u8, usize, u32, *const u8, ReportFn, *mut c_void);

/// Build the exported interface. Called by `export_plugin!`; not for direct use.
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn __build(
    name: &str,
    version: &str,
    register: fn(&mut Registry),
    configure: extern "C" fn(*const u8, usize),
    check: extern "C" fn(*const u8, usize, *const u8, usize, u8, *const u8, ReportFn, *mut c_void),
    check_typed: CheckTypedFn,
    check_xml: CheckXmlFn,
    check_kt_parsed: CheckKtParsedFn,
    check_typed_parsed: CheckTypedParsedFn,
    check_xml_v2: CheckXmlV2Fn,
    finish_project: FinishProjectFn,
    check_gradle_dependency: CheckGradleDependencyFn,
    check_gradle_method_call: CheckGradleMethodCallFn,
) -> Exported {
    let mut registry = Registry { kt: Vec::new(), checks: Vec::new() };
    register(&mut registry);
    let leak = |s: &str| CString::new(s).unwrap_or_default().into_raw() as *const c_char;
    let info = |m: &RuleMeta| RuleInfoV1 {
        id: leak(m.id),
        set: leak(m.set),
        severity: match m.severity {
            Severity::Info => 0,
            Severity::Warning => 1,
            Severity::Error => 2,
        },
        default_active: m.default_active as u8,
    };
    let mut metas: Vec<&'static RuleMeta> = registry.kt.iter().map(|r| r.meta()).collect();
    let mut check_base = Vec::new();
    for c in &registry.checks {
        check_base.push(metas.len());
        metas.extend(c.issues().iter().copied());
    }
    let infos: Vec<RuleInfoV1> = metas.iter().map(|m| info(m)).collect();
    let origins: Vec<u8> = metas
        .iter()
        .map(|m| match m.origin {
            Origin::Lint => 1,
            Origin::Ktlint => 2,
            _ => 0,
        })
        .collect();
    // Per rule, the phases whose hooks run it (`run_kt_file`, `run_typed`, `run_xml`,
    // `__finish_project`). A check's hooks may report any of its issues, and its project hook reads
    // what all its hooks recorded, so each of its issues gets every phase of the check. This is
    // before `configure`: a rule's hooks must not depend on its configuration (docs/CUSTOM-RULES.md).
    let kt_caps = registry.kt.iter().map(|r| IssueCapsV1 { phases: if r.portable().is_some() { CAP_TYPED } else { CAP_KOTLIN }, xml_kinds: 0 });
    let check_caps = registry.checks.iter().flat_map(|c| {
        let mut phases = 0;
        if !c.kinds().is_empty() || c.wants_kt_file() {
            phases |= CAP_KOTLIN;
        }
        if c.portable().is_some() {
            phases |= CAP_TYPED;
        }
        if c.wants_project() {
            phases |= CAP_PROJECT;
        }
        if c.wants_gradle_dependencies() {
            phases |= CAP_GRADLE;
        }
        if c.wants_gradle_method_calls() {
            phases |= CAP_GRADLE_CALLS;
        }
        let xml_kinds = c.xml_kinds().iter().fold(0u32, |m, &k| m | 1u32 << k as u32);
        std::iter::repeat(IssueCapsV1 { phases, xml_kinds }).take(c.issues().len())
    });
    let issue_caps: Vec<IssueCapsV1> = kt_caps.chain(check_caps).collect();
    // The plugin as a whole (a host without `issue_caps` reads only these).
    let syntactic = registry.kt.iter().any(|r| r.portable().is_none()) || registry.checks.iter().any(|c| !c.kinds().is_empty() || c.wants_kt_file());
    let typed = registry.kt.iter().any(|r| r.portable().is_some()) || registry.checks.iter().any(|c| c.portable().is_some());
    let wants_project = registry.checks.iter().any(|c| c.wants_project());
    // Exported only when a check subscribes: a host then has nothing to hand over otherwise.
    let gradle = registry.checks.iter().any(|c| c.wants_gradle_dependencies());
    let gradle_calls = registry.checks.iter().any(|c| c.wants_gradle_method_calls());
    let xml_kinds = registry.checks.iter().flat_map(|c| c.xml_kinds().iter()).fold(0u32, |m, &k| m | 1u32 << k as u32);
    let api = PluginV1 { abi: ABI, name: leak(name), version: leak(version), rule_count: infos.len() as u32, rules: std::ptr::null(), configure, check };
    let ext = PluginExtV1 {
        size: PluginExtV1::SIZE,
        rule_count: infos.len() as u32,
        origins: std::ptr::null(),
        syntactic: syntactic as u8,
        typed: typed as u8,
        xml_kinds,
        check_typed: Some(check_typed),
        check_xml: Some(check_xml),
        tree_abi: TREE_ABI,
        wants_project: wants_project as u8,
        check_kt_parsed: Some(check_kt_parsed),
        check_typed_parsed: Some(check_typed_parsed),
        check_xml_v2: Some(check_xml_v2),
        finish_project: Some(finish_project),
        issue_caps: std::ptr::null(),
        check_gradle_dependency: gradle.then_some(check_gradle_dependency),
        check_gradle_method_call: gradle_calls.then_some(check_gradle_method_call),
    };
    let mut e = Exported { registry: std::sync::RwLock::new(registry), infos, check_base, origins, issue_caps, api, ext };
    e.api.rules = e.infos.as_ptr();
    e.ext.origins = e.origins.as_ptr();
    e.ext.issue_caps = e.issue_caps.as_ptr();
    e
}

/// Type queries asked of the host across the interface, by the byte range of the node.
struct PluginResolver<'x> {
    f: &'x KtFile<'x>,
    query: QueryFn,
    qctx: *mut c_void,
}

extern "C" fn gather(actx: *mut c_void, s: *const u8, len: usize) {
    // SAFETY: `actx` is the `Vec<String>` `ask` passes, alive for the call; `s` points at `len`
    // bytes for the duration of this callback.
    let v = unsafe { &mut *(actx as *mut Vec<String>) };
    let text = unsafe { std::slice::from_raw_parts(s, len) };
    v.push(String::from_utf8_lossy(text).into_owned());
}

impl PluginResolver<'_> {
    fn ask(&self, op: u32, node: Option<u32>, arg: &str) -> (u32, Vec<String>) {
        let (start, end) = node.map_or((0, 0), |n| self.f.span(n));
        let mut answers: Vec<String> = Vec::new();
        let status = (self.query)(self.qctx, op, start, end, arg.as_ptr(), arg.len(), gather, &mut answers as *mut Vec<String> as *mut c_void);
        (status, answers)
    }

    fn list(&self, op: u32, node: Option<u32>, arg: &str) -> Option<(Vec<String>, bool)> {
        match self.ask(op, node, arg) {
            (0, _) => None,
            (s, names) => Some((names, s == 2)),
        }
    }
}

impl Resolver for PluginResolver<'_> {
    fn callees(&mut self, call: u32) -> Option<Vec<Method>> {
        let (status, answers) = self.ask(Q_CALLEES, Some(call), "");
        if status == 0 {
            return None;
        }
        answers
            .iter()
            .map(|a| {
                let mut parts = a.split('\n');
                let kind = match parts.next()? {
                    "f" => MethodKind::Function,
                    "c" => MethodKind::Constructor,
                    "p" => MethodKind::Property,
                    _ => return None,
                };
                let owner = parts.next()?.to_string();
                let name = parts.next()?.to_string();
                let member = parts.next()? == "1";
                Some(Method { name, owner, member, kind })
            })
            .collect()
    }

    fn supertypes(&mut self, class: u32) -> Option<(Vec<String>, bool)> {
        self.list(Q_SUPERTYPES, Some(class), "")
    }

    fn supertypes_of(&mut self, fq: &str) -> Option<(Vec<String>, bool)> {
        self.list(Q_SUPERTYPES_OF, None, fq)
    }

    fn annotation(&mut self, entry: u32) -> Option<String> {
        match self.ask(Q_ANNOTATION, Some(entry), "") {
            (0, _) => None,
            (_, mut a) => a.pop(),
        }
    }

    fn type_of_expr(&mut self, expr: u32) -> Option<ResolvedType> {
        let kind = (self.f.tree.k(expr) as u8).to_string();
        let (status, mut a) = self.ask(Q_TYPE_OF_EXPR, Some(expr), &kind);
        if status == 0 {
            return None;
        }
        ResolvedType::decode(&a.pop()?)
    }

    fn type_of_ref(&mut self, type_ref: u32) -> Option<ResolvedType> {
        let (status, mut a) = self.ask(Q_TYPE_OF_REF, Some(type_ref), "");
        if status == 0 {
            return None;
        }
        ResolvedType::decode(&a.pop()?)
    }

    fn receiver_type(&mut self, call: u32) -> Option<ResolvedType> {
        let (status, mut a) = self.ask(Q_RECEIVER_TYPE, Some(call), "");
        if status == 0 {
            return None;
        }
        ResolvedType::decode(&a.pop()?)
    }

    fn class_properties(&mut self, fq: &str) -> Option<Vec<ClassProperty>> {
        let (status, answers) = self.ask(Q_CLASS_PROPERTIES, None, fq);
        if status == 0 {
            return None;
        }
        answers
            .iter()
            .map(|a| {
                let mut parts = a.split('\n');
                let name = parts.next()?.to_string();
                let ty_s = parts.next()?;
                let flags: u8 = parts.next()?.parse().ok()?;
                let ty = if ty_s.is_empty() { None } else { ResolvedType::decode(ty_s) };
                Some(ClassProperty {
                    name,
                    ty,
                    is_var: flags & 1 != 0,
                    is_const: flags & 2 != 0,
                    is_ctor_param: flags & 4 != 0,
                })
            })
            .collect()
    }

    fn class_annotations(&mut self, fq: &str) -> Option<Vec<String>> {
        let (status, answers) = self.ask(Q_CLASS_ANNOTATIONS, None, fq);
        if status == 0 {
            return None;
        }
        Some(answers)
    }

    fn is_in_composable(&mut self, node: u32) -> Option<bool> {
        let kind = (self.f.tree.k(node) as u8).to_string();
        match self.ask(Q_IS_IN_COMPOSABLE, Some(node), &kind).0 {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        }
    }
}

impl Exported {
    pub fn api(&'static self) -> *const PluginV1 {
        &self.api
    }

    pub fn ext(&'static self) -> *const PluginExtV1 {
        &self.ext
    }

    /// `PluginV1::configure`: give each rule its options from the YAML.
    #[doc(hidden)]
    pub fn __configure(&self, yaml: &str) {
        let doc = crate::yaml::parse(yaml);
        let mut registry = self.registry.write().unwrap_or_else(|e| e.into_inner());
        for r in registry.kt.iter_mut() {
            let m = r.meta();
            let node = doc.get(m.set).and_then(|s| s.get(m.id));
            let cfg = crate::config::RuleConfig::for_node(node);
            r.configure(&cfg);
        }
        for c in registry.checks.iter_mut() {
            c.configure(&crate::config::RuleConfig::empty());
        }
    }

    /// Set the sink up for check `ci`; whether any of its issues is on.
    fn enter(&self, reg: &Registry, ci: usize, enabled: &[u8], sink: &mut Sink) -> bool {
        let c = &reg.checks[ci];
        let base = self.check_base[ci];
        sink.issues = c.issues();
        sink.base = base as u16;
        sink.owner = ci as u16;
        (base..base + c.issues().len()).any(|i| enabled.get(i).copied().unwrap_or(0) != 0)
    }

    fn sink(enabled: &[u8]) -> Sink {
        let mut sink = Sink::new();
        sink.enabled = enabled.iter().map(|&e| e != 0).collect();
        sink
    }

    fn send(sink: &mut Sink, report: ReportFn, ctx: *mut c_void) {
        for raw in sink.raw.drain(..) {
            let (line, col) = if raw.line == crate::rules::FILE_LEVEL { (0, 0) } else { (raw.line, raw.col) };
            report(ctx, raw.rule as u32, raw.off, line, col, raw.msg.as_ptr(), raw.msg.len());
        }
    }

    fn send_facts(sink: &mut Sink, fact_fn: FactFn, fact_ctx: *mut c_void) {
        let bytes = &sink.facts.bytes;
        for f in sink.facts.facts.drain(..) {
            let a = &bytes[f.a.start as usize..(f.a.start + f.a.len) as usize];
            let b = &bytes[f.b.start as usize..(f.b.start + f.b.len) as usize];
            let c = &bytes[f.c.start as usize..(f.c.start + f.c.len) as usize];
            fact_fn(fact_ctx, f.owner, f.tag, f.off, a.as_ptr(), a.len(), b.as_ptr(), b.len(), c.as_ptr(), c.len(), f.n);
        }
        sink.facts.bytes.clear();
    }

    /// SAFETY: `parsed` pointers and lengths come from the host's live `KtFile` for the duration of this call.
    unsafe fn hydrate(ws: &mut KtWorkspace, parsed: &ParsedKtV1, script: bool) {
        ws.lexed.toks.clear();
        if parsed.toks_len > 0 && !parsed.toks.is_null() {
            ws.lexed.toks.extend_from_slice(unsafe { std::slice::from_raw_parts(parsed.toks, parsed.toks_len) });
        }
        ws.lexed.comments.clear();
        if parsed.comments_len > 0 && !parsed.comments.is_null() {
            ws.lexed.comments.extend_from_slice(unsafe { std::slice::from_raw_parts(parsed.comments, parsed.comments_len) });
        }
        ws.lexed.line_starts.clear();
        if parsed.line_starts_len > 0 && !parsed.line_starts.is_null() {
            ws.lexed.line_starts.extend_from_slice(unsafe { std::slice::from_raw_parts(parsed.line_starts, parsed.line_starts_len) });
        }
        ws.tree.kind.clear();
        ws.tree.tok_start.clear();
        ws.tree.tok_end.clear();
        ws.tree.end.clear();
        ws.tree.parent.clear();
        if parsed.nodes_len > 0 {
            if !parsed.kind.is_null() {
                ws.tree.kind.extend_from_slice(unsafe { std::slice::from_raw_parts(parsed.kind, parsed.nodes_len) });
            }
            if !parsed.tok_start.is_null() {
                ws.tree.tok_start.extend_from_slice(unsafe { std::slice::from_raw_parts(parsed.tok_start, parsed.nodes_len) });
            }
            if !parsed.tok_end.is_null() {
                ws.tree.tok_end.extend_from_slice(unsafe { std::slice::from_raw_parts(parsed.tok_end, parsed.nodes_len) });
            }
            if !parsed.end.is_null() {
                ws.tree.end.extend_from_slice(unsafe { std::slice::from_raw_parts(parsed.end, parsed.nodes_len) });
            }
            if !parsed.parent.is_null() {
                ws.tree.parent.extend_from_slice(unsafe { std::slice::from_raw_parts(parsed.parent, parsed.nodes_len) });
            }
        }
        ws.syntax_errors = 0;
        ws.script = script;
    }

    fn run_kt_file(&self, reg: &Registry, f: &KtFile, enabled: &[u8], sink: &mut Sink) {
        for (i, r) in reg.kt.iter().enumerate() {
            if enabled.get(i).copied().unwrap_or(0) == 0 || r.portable().is_some() {
                continue;
            }
            sink.rule = i as u16;
            r.file(f, sink);
            let kinds: &[K] = r.kinds();
            if !kinds.is_empty() {
                for n in 0..f.tree.len() {
                    if kinds.contains(&f.tree.k(n)) {
                        r.node(f, n, sink);
                    }
                }
            }
        }
        for (ci, c) in reg.checks.iter().enumerate() {
            if f.script && c.issues().iter().all(|m| m.origin == Origin::Lint) {
                continue;
            }
            if !self.enter(reg, ci, enabled, sink) {
                continue;
            }
            if c.wants_kt_file() {
                c.kt_file(f, sink);
            }
            let kinds = c.kinds();
            if !kinds.is_empty() {
                for n in 0..f.tree.len() {
                    if kinds.contains(&f.tree.k(n)) {
                        c.node(f, n, sink);
                    }
                }
            }
        }
    }

    fn run_typed(&self, reg: &Registry, f: &KtFile, enabled: &[u8], query: QueryFn, qctx: *mut c_void, sink: &mut Sink) {
        let mut r = PluginResolver { f, query, qctx };
        let run = |p: &dyn crate::api::Portable, r: &mut PluginResolver, sink: &mut Sink| {
            let kinds = p.portable_kinds();
            for n in 0..f.tree.len() {
                if kinds.contains(&f.tree.k(n)) {
                    p.run(f, n, r, sink);
                }
            }
        };
        for (i, rule) in reg.kt.iter().enumerate() {
            let Some(p) = rule.portable() else { continue };
            if enabled.get(i).copied().unwrap_or(0) != 0 {
                sink.rule = i as u16;
                run(p, &mut r, sink);
            }
        }
        for (ci, c) in reg.checks.iter().enumerate() {
            let Some(p) = c.portable() else { continue };
            if self.enter(reg, ci, enabled, sink) {
                run(p, &mut r, sink);
            }
        }
    }

    fn run_xml(&self, reg: &Registry, xf: &XmlFile, kind: XmlKind, enabled: &[u8], sink: &mut Sink) {
        let malformed = xf.doc.errors > 0;
        for (ci, c) in reg.checks.iter().enumerate() {
            if !c.xml_kinds().contains(&kind) || !self.enter(reg, ci, enabled, sink) {
                continue;
            }
            if c.wants_xml_file() && (!malformed || c.reads_raw_text()) {
                c.xml_file(xf, sink);
            }
            if malformed {
                continue;
            }
            let (elements, attributes) = (c.elements(), c.attributes());
            if elements.is_empty() && attributes.is_empty() {
                continue;
            }
            for el in xf.elems() {
                let tag = xf.name(el);
                let local = tag.iter().position(|&b| b == b':').map_or(tag, |i| &tag[i + 1..]);
                if elements.iter().any(|&n| n == "*" || n.as_bytes() == local) {
                    c.element(xf, el, sink);
                }
                if !attributes.is_empty() {
                    for a in xf.attrs(el) {
                        let name = xf.local(a);
                        if attributes.iter().any(|&n| n == "*" || n.as_bytes() == name) {
                            c.attribute(xf, el, a, sink);
                        }
                    }
                }
            }
        }
    }

    /// `PluginV1::check`: parse the file and run the plugin's rules over it (those that need no
    /// type queries).
    #[doc(hidden)]
    pub fn __check(&self, path: &str, src: &[u8], script: bool, enabled: &[u8], report: ReportFn, ctx: *mut c_void) {
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner());
        WORKSPACE.with(|ws| {
            let mut ws = ws.borrow_mut();
            if script {
                ws.parse_script(src);
            } else {
                ws.parse(src);
            }
            let mut f = KtFile::new(path, src, &ws.lexed, &ws.tree);
            f.script = script;
            let mut sink = Self::sink(enabled);
            self.run_kt_file(&reg, &f, enabled, &mut sink);
            Self::send(&mut sink, report, ctx);
        });
    }

    /// `PluginExtV1::check_kt_parsed`: hydrate the pre-parsed tree, run syntactic/ktlint checks,
    /// and emit both findings and recorded facts.
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn __check_kt_parsed(
        &self,
        path: &str,
        src: &[u8],
        script: bool,
        parsed: &ParsedKtV1,
        kv: &[PluginKvV1],
        enabled: &[u8],
        report: ReportFn,
        ctx: *mut c_void,
        fact_fn: FactFn,
        fact_ctx: *mut c_void,
    ) {
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner());
        let mut props = Props::default();
        for pair in kv {
            let k = if pair.k_len == 0 || pair.k.is_null() {
                ""
            } else {
                std::str::from_utf8(unsafe { std::slice::from_raw_parts(pair.k, pair.k_len) }).unwrap_or("")
            };
            let v = if pair.v_len == 0 || pair.v.is_null() {
                ""
            } else {
                std::str::from_utf8(unsafe { std::slice::from_raw_parts(pair.v, pair.v_len) }).unwrap_or("")
            };
            if !k.is_empty() {
                props.set(k, v);
            }
        }
        WORKSPACE.with(|ws| {
            let mut ws = ws.borrow_mut();
            // SAFETY: host keeps `parsed` buffers alive for the duration of this synchronous call.
            unsafe { Self::hydrate(&mut ws, parsed, script) };
            let mut f = KtFile::new(path, src, &ws.lexed, &ws.tree);
            f.script = script;
            let mut sink = Self::sink(enabled);
            sink.ktlint = Some(Arc::new(props));
            self.run_kt_file(&reg, &f, enabled, &mut sink);
            Self::send(&mut sink, report, ctx);
            Self::send_facts(&mut sink, fact_fn, fact_ctx);
        });
    }

    /// `PluginExtV1::check_typed`: the rules of `crate::api`, asking the host their type queries.
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn __check_typed(&self, path: &str, src: &[u8], enabled: &[u8], report: ReportFn, ctx: *mut c_void, query: QueryFn, qctx: *mut c_void) {
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner());
        WORKSPACE.with(|ws| {
            let mut ws = ws.borrow_mut();
            ws.parse(src);
            let f = KtFile::new(path, src, &ws.lexed, &ws.tree);
            let mut sink = Self::sink(enabled);
            self.run_typed(&reg, &f, enabled, query, qctx, &mut sink);
            Self::send(&mut sink, report, ctx);
        });
    }

    /// `PluginExtV1::check_typed_parsed`: hydrate the pre-parsed tree, run portable typed checks,
    /// and emit both findings and recorded facts.
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn __check_typed_parsed(
        &self,
        path: &str,
        src: &[u8],
        parsed: &ParsedKtV1,
        enabled: &[u8],
        report: ReportFn,
        ctx: *mut c_void,
        query: QueryFn,
        qctx: *mut c_void,
        fact_fn: FactFn,
        fact_ctx: *mut c_void,
    ) {
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner());
        WORKSPACE.with(|ws| {
            let mut ws = ws.borrow_mut();
            // SAFETY: host keeps `parsed` buffers alive for the duration of this synchronous call.
            unsafe { Self::hydrate(&mut ws, parsed, false) };
            let f = KtFile::new(path, src, &ws.lexed, &ws.tree);
            let mut sink = Self::sink(enabled);
            self.run_typed(&reg, &f, enabled, query, qctx, &mut sink);
            Self::send(&mut sink, report, ctx);
            Self::send_facts(&mut sink, fact_fn, fact_ctx);
        });
    }

    /// `PluginExtV1::check_xml`: parse the file and run the checks' XML hooks, as the engine
    /// does: elements by local name, attributes by local name, whole-file hooks first; on a file
    /// the parser rejects only the checks that read the raw text.
    #[doc(hidden)]
    pub fn __check_xml(&self, path: &str, src: &[u8], kind: u32, enabled: &[u8], report: ReportFn, ctx: *mut c_void) {
        let Some(kind) = ALL_XML.iter().copied().find(|&k| k as u32 == kind) else { return };
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner());
        XML.with(|doc| {
            let mut doc = doc.borrow_mut();
            doc.parse(src);
            let xf = XmlFile { path, src, doc: &*doc, kind };
            let mut sink = Self::sink(enabled);
            self.run_xml(&reg, &xf, kind, enabled, &mut sink);
            Self::send(&mut sink, report, ctx);
        });
    }

    /// `PluginExtV1::check_xml_v2`: run XML hooks and emit recorded facts.
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn __check_xml_v2(&self, path: &str, src: &[u8], kind: u32, enabled: &[u8], report: ReportFn, ctx: *mut c_void, fact_fn: FactFn, fact_ctx: *mut c_void) {
        let Some(kind) = ALL_XML.iter().copied().find(|&k| k as u32 == kind) else { return };
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner());
        XML.with(|doc| {
            let mut doc = doc.borrow_mut();
            doc.parse(src);
            let xf = XmlFile { path, src, doc: &*doc, kind };
            let mut sink = Self::sink(enabled);
            self.run_xml(&reg, &xf, kind, enabled, &mut sink);
            Self::send(&mut sink, report, ctx);
            Self::send_facts(&mut sink, fact_fn, fact_ctx);
        });
    }

    /// `PluginExtV1::finish_project`: run project-level `after_check_project` hooks over recorded facts.
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn __finish_project(&self, raw_files: &[PluginFileV1], min_sdk: u32, raw_facts: &[PluginFactV1], enabled: &[u8], report: ReportProjectFn, ctx: *mut c_void) {
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner());
        let files: Vec<SourceFile> = raw_files
            .iter()
            .map(|pf| SourceFile {
                rel: String::from_utf8_lossy(unsafe { pf.rel.as_bytes() }).into_owned(),
                kind: decode_file_kind(pf.kind),
            })
            .collect();
        let mut fact_buf = crate::rules::FactBuf::default();
        for pf in raw_facts {
            let a = fact_buf.put(unsafe { pf.a.as_bytes() });
            let b = fact_buf.put(unsafe { pf.b.as_bytes() });
            let c = fact_buf.put(unsafe { pf.c.as_bytes() });
            let ignore = fact_buf.put(unsafe { pf.ignore.as_bytes() });
            fact_buf.facts.push(Fact {
                owner: pf.owner,
                tag: pf.tag,
                file: pf.file,
                off: pf.off,
                node: u32::MAX,
                line: pf.line,
                col: pf.col,
                anchor: 0,
                a,
                b,
                c,
                ignore,
                n: pf.n,
            });
        }
        let mut project = Project::build(&files, &[], false, min_sdk, vec![fact_buf]);
        let enabled_bools: Vec<bool> = enabled.iter().map(|&e| e != 0).collect();
        let excluded = |_r: u16, _f: u32| false;
        for (ci, c) in reg.checks.iter().enumerate() {
            if !c.wants_project() {
                continue;
            }
            let base = self.check_base[ci];
            let any_on = (base..base + c.issues().len()).any(|i| enabled.get(i).copied().unwrap_or(0) != 0);
            if !any_on {
                continue;
            }
            project.owner = ci as u16;
            let mut sink = ProjectSink {
                issues: c.issues(),
                base: base as u16,
                bytes: project.bytes(),
                findings: Vec::new(),
                enabled: &enabled_bools,
                excluded: &excluded,
            };
            c.finish(&project, &mut sink);
            for f in sink.findings {
                report(ctx, f.rule as u32, f.file, f.line, f.col, f.msg.as_ptr(), f.msg.len());
            }
        }
    }

    /// `PluginExtV1::check_gradle_dependency`: hand one dependency declaration to the checks that
    /// subscribe (`wants_gradle_dependencies`) and have an issue on.
    #[doc(hidden)]
    pub fn __check_gradle_dependency(&self, dep: &GradleDependencyV1, enabled: &[u8], report: ReportFn, ctx: *mut c_void) {
        use crate::api::lint::{DependencyKind, GradleDependency};
        let kind = match dep.kind {
            DEP_CATALOG => DependencyKind::Catalog,
            DEP_COORDINATE => DependencyKind::Coordinate,
            _ => return,
        };
        // SAFETY: the host's strings live for the call.
        let s = |x: PluginStrV1| std::str::from_utf8(unsafe { x.as_bytes() }).unwrap_or("");
        let parent_parent = Some(s(dep.parent_parent)).filter(|p| !p.is_empty());
        let ranges = [dep.statement_start..dep.statement_end, dep.property_start..dep.property_end, dep.value_start..dep.value_end];
        let ev = GradleDependency::detached(s(dep.path), s(dep.property), s(dep.value), s(dep.notation), kind, s(dep.parent), parent_parent, ranges);
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner());
        let mut sink = Self::sink(enabled);
        for (ci, c) in reg.checks.iter().enumerate() {
            if c.wants_gradle_dependencies() && self.enter(&reg, ci, enabled, &mut sink) {
                c.gradle_dependency(&ev, &mut sink);
            }
        }
        Self::send(&mut sink, report, ctx);
    }

    /// `PluginExtV1::check_gradle_method_call`: hand one call of a dependency block to the checks
    /// that subscribe (`wants_gradle_method_calls`) and have an issue on.
    #[doc(hidden)]
    pub fn __check_gradle_method_call(&self, call: &GradleMethodCallV1, enabled: &[u8], report: ReportFn, ctx: *mut c_void) {
        // SAFETY: the host's strings and arrays live for the call, each array holding its length's
        // elements when it is not null.
        let s = |x: PluginStrV1| std::str::from_utf8(unsafe { x.as_bytes() }).unwrap_or("");
        let named: &[GradleNamedArgumentV1] = if call.named.is_null() || call.named_len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(call.named, call.named_len as usize) } };
        let unnamed: &[PluginStrV1] = if call.unnamed.is_null() || call.unnamed_len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(call.unnamed, call.unnamed_len as usize) } };
        let ev = crate::api::lint::GradleMethodCall::detached(
            s(call.path),
            s(call.statement),
            s(call.parent),
            Some(s(call.parent_parent)).filter(|p| !p.is_empty()),
            named.iter().map(|a| (s(a.name), s(a.value))).collect(),
            unnamed.iter().map(|&v| s(v)).collect(),
            call.call_start..call.call_end,
        );
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner());
        let mut sink = Self::sink(enabled);
        for (ci, c) in reg.checks.iter().enumerate() {
            if c.wants_gradle_method_calls() && self.enter(&reg, ci, enabled, &mut sink) {
                c.gradle_method_call(&ev, &mut sink);
            }
        }
        Self::send(&mut sink, report, ctx);
    }
}

/// Export this crate's rules as a greenlight plugin. In a `cdylib` crate:
///
/// ```
/// use greenlight::api::detekt::{rule, Rule, RuleInfo};
///
/// static INFO: RuleInfo = RuleInfo::new("my-rules", "MyRule", "What MyRule finds.");
///
/// #[derive(Default)]
/// struct MyRule;
///
/// impl Rule for MyRule {
///     fn info(&self) -> &'static RuleInfo { &INFO }
/// }
///
/// greenlight::export_plugin!("my-rules", "1.0.0", |registry| {
///     registry.kt.push(rule(MyRule));
/// });
///
/// # fn main() {
/// // What a greenlight that loads the library (`--plugin`, `plugins = […]`) is given.
/// let plugin = unsafe { &*greenlight_plugin_v1() };
/// assert_eq!(plugin.abi, greenlight::plugin::ABI);
/// assert_eq!(unsafe { std::ffi::CStr::from_ptr(plugin.name) }.to_str(), Ok("my-rules"));
/// assert_eq!(unsafe { std::ffi::CStr::from_ptr(plugin.version) }.to_str(), Ok("1.0.0"));
/// assert_eq!(plugin.rule_count, 1);
/// let first = unsafe { &*plugin.rules };
/// assert_eq!(unsafe { std::ffi::CStr::from_ptr(first.id) }.to_str(), Ok("MyRule"));
/// # }
/// ```
#[macro_export]
macro_rules! export_plugin {
    ($name:expr, $version:expr, $register:expr) => {
        static __GREENLIGHT_PLUGIN: std::sync::OnceLock<$crate::plugin::Exported> = std::sync::OnceLock::new();

        fn __greenlight_get() -> &'static $crate::plugin::Exported {
            __GREENLIGHT_PLUGIN.get_or_init(|| {
                let register: fn(&mut $crate::rules::Registry) = $register;
                $crate::plugin::__build(
                    $name,
                    $version,
                    register,
                    __greenlight_configure,
                    __greenlight_check,
                    __greenlight_check_typed,
                    __greenlight_check_xml,
                    __greenlight_check_kt_parsed,
                    __greenlight_check_typed_parsed,
                    __greenlight_check_xml_v2,
                    __greenlight_finish_project,
                    __greenlight_check_gradle_dependency,
                    __greenlight_check_gradle_method_call,
                )
            })
        }

        extern "C" fn __greenlight_configure(yaml: *const u8, len: usize) {
            // SAFETY: the host passes `len` readable bytes.
            let text = if len == 0 || yaml.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(yaml, len) } };
            let text = std::str::from_utf8(text).unwrap_or("");
            __greenlight_get().__configure(text);
        }

        extern "C" fn __greenlight_check(path: *const u8, path_len: usize, src: *const u8, src_len: usize, script: u8, enabled: *const u8, report: $crate::plugin::ReportFn, ctx: *mut std::ffi::c_void) {
            let e = __greenlight_get();
            // SAFETY: the host passes valid pointers and lengths for the duration of the call.
            let (path, src, enabled) = unsafe {
                (
                    std::str::from_utf8(if path_len == 0 || path.is_null() { &[] } else { std::slice::from_raw_parts(path, path_len) }).unwrap_or(""),
                    if src_len == 0 || src.is_null() { &[] } else { std::slice::from_raw_parts(src, src_len) },
                    if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) },
                )
            };
            e.__check(path, src, script != 0, enabled, report, ctx);
        }

        extern "C" fn __greenlight_check_kt_parsed(
            path: *const u8,
            path_len: usize,
            src: *const u8,
            src_len: usize,
            script: u8,
            parsed: *const $crate::plugin::ParsedKtV1,
            kv: *const $crate::plugin::PluginKvV1,
            kv_len: usize,
            enabled: *const u8,
            report: $crate::plugin::ReportFn,
            ctx: *mut std::ffi::c_void,
            fact_fn: $crate::plugin::FactFn,
            fact_ctx: *mut std::ffi::c_void,
        ) {
            let e = __greenlight_get();
            // SAFETY: the host passes valid pointers and lengths for the duration of the call.
            let (path, src, parsed, kv, enabled) = unsafe {
                (
                    std::str::from_utf8(if path_len == 0 || path.is_null() { &[] } else { std::slice::from_raw_parts(path, path_len) }).unwrap_or(""),
                    if src_len == 0 || src.is_null() { &[] } else { std::slice::from_raw_parts(src, src_len) },
                    &*parsed,
                    if kv_len == 0 || kv.is_null() { &[] } else { std::slice::from_raw_parts(kv, kv_len) },
                    if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) },
                )
            };
            e.__check_kt_parsed(path, src, script != 0, parsed, kv, enabled, report, ctx, fact_fn, fact_ctx);
        }

        extern "C" fn __greenlight_check_typed(
            path: *const u8,
            path_len: usize,
            src: *const u8,
            src_len: usize,
            enabled: *const u8,
            report: $crate::plugin::ReportFn,
            ctx: *mut std::ffi::c_void,
            query: $crate::plugin::QueryFn,
            qctx: *mut std::ffi::c_void,
        ) {
            let e = __greenlight_get();
            // SAFETY: the host passes valid pointers and lengths for the duration of the call.
            let (path, src, enabled) = unsafe {
                (
                    std::str::from_utf8(if path_len == 0 || path.is_null() { &[] } else { std::slice::from_raw_parts(path, path_len) }).unwrap_or(""),
                    if src_len == 0 || src.is_null() { &[] } else { std::slice::from_raw_parts(src, src_len) },
                    if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) },
                )
            };
            e.__check_typed(path, src, enabled, report, ctx, query, qctx);
        }

        extern "C" fn __greenlight_check_typed_parsed(
            path: *const u8,
            path_len: usize,
            src: *const u8,
            src_len: usize,
            parsed: *const $crate::plugin::ParsedKtV1,
            enabled: *const u8,
            report: $crate::plugin::ReportFn,
            ctx: *mut std::ffi::c_void,
            query: $crate::plugin::QueryFn,
            qctx: *mut std::ffi::c_void,
            fact_fn: $crate::plugin::FactFn,
            fact_ctx: *mut std::ffi::c_void,
        ) {
            let e = __greenlight_get();
            // SAFETY: the host passes valid pointers and lengths for the duration of the call.
            let (path, src, parsed, enabled) = unsafe {
                (
                    std::str::from_utf8(if path_len == 0 || path.is_null() { &[] } else { std::slice::from_raw_parts(path, path_len) }).unwrap_or(""),
                    if src_len == 0 || src.is_null() { &[] } else { std::slice::from_raw_parts(src, src_len) },
                    &*parsed,
                    if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) },
                )
            };
            e.__check_typed_parsed(path, src, parsed, enabled, report, ctx, query, qctx, fact_fn, fact_ctx);
        }

        extern "C" fn __greenlight_check_xml(path: *const u8, path_len: usize, src: *const u8, src_len: usize, kind: u32, enabled: *const u8, report: $crate::plugin::ReportFn, ctx: *mut std::ffi::c_void) {
            let e = __greenlight_get();
            // SAFETY: the host passes valid pointers and lengths for the duration of the call.
            let (path, src, enabled) = unsafe {
                (
                    std::str::from_utf8(if path_len == 0 || path.is_null() { &[] } else { std::slice::from_raw_parts(path, path_len) }).unwrap_or(""),
                    if src_len == 0 || src.is_null() { &[] } else { std::slice::from_raw_parts(src, src_len) },
                    if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) },
                )
            };
            e.__check_xml(path, src, kind, enabled, report, ctx);
        }

        extern "C" fn __greenlight_check_xml_v2(
            path: *const u8,
            path_len: usize,
            src: *const u8,
            src_len: usize,
            kind: u32,
            enabled: *const u8,
            report: $crate::plugin::ReportFn,
            ctx: *mut std::ffi::c_void,
            fact_fn: $crate::plugin::FactFn,
            fact_ctx: *mut std::ffi::c_void,
        ) {
            let e = __greenlight_get();
            // SAFETY: the host passes valid pointers and lengths for the duration of the call.
            let (path, src, enabled) = unsafe {
                (
                    std::str::from_utf8(if path_len == 0 || path.is_null() { &[] } else { std::slice::from_raw_parts(path, path_len) }).unwrap_or(""),
                    if src_len == 0 || src.is_null() { &[] } else { std::slice::from_raw_parts(src, src_len) },
                    if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) },
                )
            };
            e.__check_xml_v2(path, src, kind, enabled, report, ctx, fact_fn, fact_ctx);
        }

        extern "C" fn __greenlight_finish_project(
            files: *const $crate::plugin::PluginFileV1,
            files_len: usize,
            min_sdk: u32,
            facts: *const $crate::plugin::PluginFactV1,
            facts_len: usize,
            enabled: *const u8,
            report: $crate::plugin::ReportProjectFn,
            ctx: *mut std::ffi::c_void,
        ) {
            let e = __greenlight_get();
            // SAFETY: the host passes valid pointers and lengths for the duration of the call.
            let (files, facts, enabled) = unsafe {
                (
                    if files_len == 0 || files.is_null() { &[] } else { std::slice::from_raw_parts(files, files_len) },
                    if facts_len == 0 || facts.is_null() { &[] } else { std::slice::from_raw_parts(facts, facts_len) },
                    if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) },
                )
            };
            e.__finish_project(files, min_sdk, facts, enabled, report, ctx);
        }

        extern "C" fn __greenlight_check_gradle_dependency(dep: *const $crate::plugin::GradleDependencyV1, enabled: *const u8, report: $crate::plugin::ReportFn, ctx: *mut std::ffi::c_void) {
            let e = __greenlight_get();
            if dep.is_null() {
                return;
            }
            // SAFETY: the host passes valid pointers for the duration of the call.
            let (dep, enabled) = unsafe { (&*dep, if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) }) };
            e.__check_gradle_dependency(dep, enabled, report, ctx);
        }

        extern "C" fn __greenlight_check_gradle_method_call(call: *const $crate::plugin::GradleMethodCallV1, enabled: *const u8, report: $crate::plugin::ReportFn, ctx: *mut std::ffi::c_void) {
            let e = __greenlight_get();
            if call.is_null() {
                return;
            }
            // SAFETY: the host passes valid pointers for the duration of the call.
            let (call, enabled) = unsafe { (&*call, if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) }) };
            e.__check_gradle_method_call(call, enabled, report, ctx);
        }

        #[no_mangle]
        pub extern "C" fn greenlight_plugin_v1() -> *const $crate::plugin::PluginV1 {
            __greenlight_get().api()
        }

        #[no_mangle]
        pub extern "C" fn greenlight_plugin_v1_ext() -> *const $crate::plugin::PluginExtV1 {
            __greenlight_get().ext()
        }
    };
}

impl Exported {
    #[doc(hidden)]
    pub fn rule_count(&self) -> usize {
        self.infos.len()
    }
}

/// The compatibility rules (the module's docs), on plugins made in memory: every cut of the
/// extension a plugin of another build of it may hand over. `tests/plugin.rs` loads real ones.
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::mem::{offset_of, size_of};
    use std::sync::atomic::{AtomicBool, Ordering};

    static RULES: [RuleInfoV1; 2] = [
        RuleInfoV1 { id: c"First".as_ptr(), set: c"abi-test".as_ptr(), severity: 1, default_active: 1 },
        RuleInfoV1 { id: c"Second".as_ptr(), set: c"".as_ptr(), severity: 2, default_active: 0 },
    ];
    static LINT_THEN_CUSTOM: [u8; 2] = [1, 0];

    extern "C" fn configure(_: *const u8, _: usize) {}
    extern "C" fn check(_: *const u8, _: usize, _: *const u8, _: usize, _: u8, _: *const u8, _: ReportFn, _: *mut c_void) {}
    extern "C" fn check_typed(_: *const u8, _: usize, _: *const u8, _: usize, _: *const u8, _: ReportFn, _: *mut c_void, _: QueryFn, _: *mut c_void) {}
    extern "C" fn check_xml(_: *const u8, _: usize, _: *const u8, _: usize, _: u32, _: *const u8, _: ReportFn, _: *mut c_void) {}
    extern "C" fn check_kt_parsed(_: *const u8, _: usize, _: *const u8, _: usize, _: u8, _: *const ParsedKtV1, _: *const PluginKvV1, _: usize, _: *const u8, _: ReportFn, _: *mut c_void, _: FactFn, _: *mut c_void) {}
    extern "C" fn check_typed_parsed(_: *const u8, _: usize, _: *const u8, _: usize, _: *const ParsedKtV1, _: *const u8, _: ReportFn, _: *mut c_void, _: QueryFn, _: *mut c_void, _: FactFn, _: *mut c_void) {}
    extern "C" fn check_xml_v2(_: *const u8, _: usize, _: *const u8, _: usize, _: u32, _: *const u8, _: ReportFn, _: *mut c_void, _: FactFn, _: *mut c_void) {}
    extern "C" fn finish_project(_: *const PluginFileV1, _: usize, _: u32, _: *const PluginFactV1, _: usize, _: *const u8, _: ReportProjectFn, _: *mut c_void) {}
    extern "C" fn check_gradle_dependency(_: *const GradleDependencyV1, _: *const u8, _: ReportFn, _: *mut c_void) {}
    extern "C" fn check_gradle_method_call(_: *const GradleMethodCallV1, _: *const u8, _: ReportFn, _: *mut c_void) {}

    fn api(abi: u32) -> &'static PluginV1 {
        Box::leak(Box::new(PluginV1 { abi, name: c"abi-test".as_ptr(), version: c"1.0".as_ptr(), rule_count: 2, rules: RULES.as_ptr(), configure, check }))
    }

    /// `PluginExtV1` as any build of it lays it out: the same fields, function pointers that may
    /// be null, and one more field after them, as a newer plugin's would be. Cut to a `size`, it is
    /// an older plugin's.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Mirror {
        size: u32,
        rule_count: u32,
        origins: *const u8,
        syntactic: u8,
        typed: u8,
        xml_kinds: u32,
        check_typed: Option<CheckTypedFn>,
        check_xml: Option<CheckXmlFn>,
        tree_abi: u32,
        wants_project: u8,
        check_kt_parsed: Option<CheckKtParsedFn>,
        check_typed_parsed: Option<CheckTypedParsedFn>,
        check_xml_v2: Option<CheckXmlV2Fn>,
        finish_project: Option<FinishProjectFn>,
        issue_caps: *const IssueCapsV1,
        check_gradle_dependency: Option<CheckGradleDependencyFn>,
        check_gradle_method_call: Option<CheckGradleMethodCallFn>,
        later: [u32; 2],
    }

    const _: () = {
        assert!(offset_of!(Mirror, size) == offset_of!(PluginExtV1, size));
        assert!(offset_of!(Mirror, rule_count) == offset_of!(PluginExtV1, rule_count));
        assert!(offset_of!(Mirror, origins) == offset_of!(PluginExtV1, origins));
        assert!(offset_of!(Mirror, syntactic) == offset_of!(PluginExtV1, syntactic));
        assert!(offset_of!(Mirror, typed) == offset_of!(PluginExtV1, typed));
        assert!(offset_of!(Mirror, xml_kinds) == offset_of!(PluginExtV1, xml_kinds));
        assert!(offset_of!(Mirror, check_typed) == offset_of!(PluginExtV1, check_typed));
        assert!(offset_of!(Mirror, check_xml) == offset_of!(PluginExtV1, check_xml));
        assert!(offset_of!(Mirror, tree_abi) == offset_of!(PluginExtV1, tree_abi));
        assert!(offset_of!(Mirror, wants_project) == offset_of!(PluginExtV1, wants_project));
        assert!(offset_of!(Mirror, check_kt_parsed) == offset_of!(PluginExtV1, check_kt_parsed));
        assert!(offset_of!(Mirror, check_typed_parsed) == offset_of!(PluginExtV1, check_typed_parsed));
        assert!(offset_of!(Mirror, check_xml_v2) == offset_of!(PluginExtV1, check_xml_v2));
        assert!(offset_of!(Mirror, finish_project) == offset_of!(PluginExtV1, finish_project));
        assert!(offset_of!(Mirror, issue_caps) == offset_of!(PluginExtV1, issue_caps));
        assert!(offset_of!(Mirror, check_gradle_dependency) == offset_of!(PluginExtV1, check_gradle_dependency));
        assert!(offset_of!(Mirror, check_gradle_method_call) == offset_of!(PluginExtV1, check_gradle_method_call));
        assert!(offset_of!(Mirror, later) == size_of::<PluginExtV1>());
    };

    /// Per rule: the first typed, with a project hook, reading layouts and build scripts'
    /// dependency declarations and calls; the second Kotlin (which `full` as a whole does not run),
    /// manifests, values (which it does not read) and bits of a later greenlight.
    static CAPS: [IssueCapsV1; 2] = [
        IssueCapsV1 { phases: CAP_TYPED | CAP_PROJECT | CAP_GRADLE | CAP_GRADLE_CALLS, xml_kinds: 1 << XmlKind::Layout as u32 },
        IssueCapsV1 { phases: CAP_KOTLIN | 1 << 31 | 1 << 30, xml_kinds: 1 << XmlKind::Manifest as u32 | 1 << XmlKind::Values as u32 | 1 << 31 },
    ];

    /// What the host makes of `CAPS` in `full`: the phases the plugin runs, of those it knows.
    fn full_phases() -> Vec<IssuePhases> {
        vec![
            IssuePhases { kotlin: false, typed: true, project: true, xml: 1 << XmlKind::Layout as u32, gradle: true, gradle_calls: true },
            IssuePhases { kotlin: false, typed: false, project: false, xml: 1 << XmlKind::Manifest as u32, gradle: false, gradle_calls: false },
        ]
    }

    fn phases_of(p: &Plugin) -> Option<Vec<IssuePhases>> {
        p.issue_phases().map(|ph| ph.to_vec())
    }

    /// An extension that says the opposite of every default: lint origins, no syntactic rules,
    /// typed rules, layouts and manifests, per-rule phases; and garbage in the field after it.
    fn full() -> Mirror {
        Mirror {
            size: PluginExtV1::SIZE,
            rule_count: 2,
            origins: LINT_THEN_CUSTOM.as_ptr(),
            syntactic: 0,
            typed: 1,
            xml_kinds: 1 << XmlKind::Layout as u32 | 1 << XmlKind::Manifest as u32,
            check_typed: Some(check_typed),
            check_xml: Some(check_xml),
            tree_abi: TREE_ABI,
            wants_project: 1,
            check_kt_parsed: Some(check_kt_parsed),
            check_typed_parsed: Some(check_typed_parsed),
            check_xml_v2: Some(check_xml_v2),
            finish_project: Some(finish_project),
            issue_caps: CAPS.as_ptr(),
            check_gradle_dependency: Some(check_gradle_dependency),
            check_gradle_method_call: Some(check_gradle_method_call),
            later: [u32::MAX; 2],
        }
    }

    fn sized(size: usize) -> Mirror {
        Mirror { size: size as u32, ..full() }
    }

    fn load_with(abi: u32, ext: Option<Mirror>) -> Result<Plugin, String> {
        let api = api(abi);
        let ext: Option<&'static Mirror> = ext.map(|m| &*Box::leak(Box::new(m)));
        let entry = || api as *const PluginV1;
        let ext_entry = || ext.map_or(std::ptr::null(), |m| m as *const Mirror as *const PluginExtV1);
        // SAFETY: `api` and `ext` live as long as the process; `ext`'s allocation holds at least
        // `size` bytes for every `size` these tests give it.
        unsafe { from_entries("test-plugin", &entry, ext.is_some().then_some(&ext_entry as &dyn Fn() -> *const PluginExtV1)) }
    }

    type Seen = (Vec<Origin>, bool, bool, Vec<XmlKind>, bool);

    /// What the host made of the plugin: (origins, runs `check`, runs `check_typed`, XML kinds, project finish).
    fn seen(p: &Plugin) -> Seen {
        (p.issues().iter().map(|m| m.origin).collect(), p.wants_kt_file(), p.wants_sem_file(), p.xml_kinds().to_vec(), p.wants_project())
    }

    fn expect(origins: &[Origin], syntactic: bool, typed: bool, xml: &[XmlKind], project: bool) -> Seen {
        (origins.to_vec(), syntactic, typed, xml.to_vec(), project)
    }

    /// What a plugin without the extension is: custom rules, `check` called, nothing else.
    fn no_ext() -> Seen {
        expect(&[Origin::Custom, Origin::Custom], true, false, &[], false)
    }

    static MISMATCH_CALLED: AtomicBool = AtomicBool::new(false);
    extern "C" fn configure_never(_: *const u8, _: usize) {
        MISMATCH_CALLED.store(true, Ordering::SeqCst);
    }
    extern "C" fn check_never(_: *const u8, _: usize, _: *const u8, _: usize, _: u8, _: *const u8, _: ReportFn, _: *mut c_void) {
        MISMATCH_CALLED.store(true, Ordering::SeqCst);
    }

    #[test]
    fn a_plugin_of_another_version_is_refused_with_both_versions_and_never_called() {
        let ext_called = Cell::new(false);
        let ext_entry = || {
            ext_called.set(true);
            std::ptr::null()
        };
        for abi in [0, ABI + 1, u32::MAX] {
            let api: &'static PluginV1 = Box::leak(Box::new(PluginV1 { abi, configure: configure_never, check: check_never, ..*api(ABI) }));
            let entry = || api as *const PluginV1;
            // SAFETY: `api` lives as long as the process.
            let err = unsafe { from_entries("future.dylib", &entry, Some(&ext_entry)) }.err().expect("refused");
            assert_eq!(
                err,
                format!("future.dylib: a plugin for greenlight plugin interface version {abi}, and this greenlight speaks version {ABI}: rebuild the plugin against a greenlight crate that speaks version {ABI}")
            );
        }
        assert!(!ext_called.get(), "the extension of a plugin of another version was asked for");
        assert!(!MISMATCH_CALLED.load(Ordering::SeqCst), "a plugin of another version was called");
    }

    /// Of a plugin of another version only the version is read: its struct may be any size, here
    /// just the version.
    #[test]
    fn only_the_version_of_a_plugin_of_another_version_is_read() {
        #[repr(C)]
        struct V9 {
            abi: u32,
        }
        static V9_API: V9 = V9 { abi: 9 };
        let entry = || &V9_API as *const V9 as *const PluginV1;
        // SAFETY: the host reads only the first `u32` of a struct whose version is not `ABI`.
        let err = unsafe { from_entries("v9", &entry, None) }.err().expect("refused");
        assert!(err.contains("version 9") && err.contains(&format!("speaks version {ABI}")), "{err}");
    }

    #[test]
    fn a_null_interface_is_refused() {
        let entry = || std::ptr::null();
        // SAFETY: `entry` returns null, which the host checks first.
        let err = unsafe { from_entries("null", &entry, None) }.err().expect("refused");
        assert_eq!(err, "null: not a greenlight plugin (`greenlight_plugin_v1` returned null)");
    }

    #[test]
    fn a_plugin_of_this_version_loads() {
        let p = load_with(ABI, Some(full())).unwrap();
        assert_eq!((p.name.as_str(), p.version.as_str()), ("abi-test", "1.0"));
        let rules: Vec<(&str, &str, Severity, bool)> = p.issues().iter().map(|m| (m.id, m.set, m.severity, m.default_active)).collect();
        // A rule without a set is in the plugin's.
        assert_eq!(rules, [("First", "abi-test", Severity::Warning, true), ("Second", "abi-test", Severity::Error, false)]);
        assert_eq!(seen(&p), expect(&[Origin::Lint, Origin::Custom], false, true, &[XmlKind::Manifest, XmlKind::Layout], true));
    }

    #[test]
    fn a_plugin_without_an_extension_runs_as_one() {
        assert_eq!(seen(&load_with(ABI, None).unwrap()), no_ext());
        // The symbol is there and returns null.
        let api = api(ABI);
        let entry = || api as *const PluginV1;
        let ext_entry = || std::ptr::null();
        // SAFETY: `api` lives as long as the process; `ext_entry` returns null.
        assert_eq!(seen(&unsafe { from_entries("null-ext", &entry, Some(&ext_entry)) }.unwrap()), no_ext());
    }

    #[test]
    fn an_extension_of_size_zero_or_too_small_for_its_count_is_none() {
        for size in [0, 1, 4, offset_of!(PluginExtV1, rule_count) + 3] {
            assert_eq!(seen(&load_with(ABI, Some(sized(size))).unwrap()), no_ext(), "size {size}");
        }
    }

    #[test]
    fn an_extension_for_another_rule_count_is_none() {
        assert_eq!(seen(&load_with(ABI, Some(Mirror { rule_count: 3, ..full() })).unwrap()), no_ext());
    }

    /// An extension with no field past `rule_count`: every other field its default.
    #[test]
    fn an_extension_of_only_size_and_count_is_all_defaults() {
        let m = sized(offset_of!(PluginExtV1, rule_count) + 4);
        // SAFETY: `m` holds more than `size` bytes.
        let (ext, origins) = unsafe { read_ext(&m as *const Mirror as *const PluginExtV1, 2) }.expect("an extension");
        assert!(origins.is_empty());
        assert!(
            ext.syntactic
                && !ext.typed
                && ext.xml_kinds == 0
                && ext.check_typed.is_none()
                && ext.check_xml.is_none()
                && !ext.wants_project
                && ext.check_kt_parsed.is_none()
                && ext.check_typed_parsed.is_none()
                && ext.check_xml_v2.is_none()
                && ext.finish_project.is_none()
                && ext.issue_caps.is_none()
                && ext.check_gradle_dependency.is_none()
                && ext.check_gradle_method_call.is_none()
        );
        let p = load_with(ABI, Some(m)).unwrap();
        assert_eq!((seen(&p), phases_of(&p)), (no_ext(), None));
        assert!(p.gradle_kinds().is_empty());
    }

    /// An older plugin's extension, cut after each field in turn: the fields it has are read, the
    /// ones it does not are their defaults, and a hook whose function is not there is off.
    #[test]
    fn an_older_extension_reads_what_it_has_and_defaults_the_rest() {
        let lint = &[Origin::Lint, Origin::Custom][..];
        let xml = &[XmlKind::Manifest, XmlKind::Layout][..];
        let cases = [
            (offset_of!(PluginExtV1, origins) + size_of::<*const u8>(), expect(lint, true, false, &[], false)),
            (offset_of!(PluginExtV1, syntactic) + 1, expect(lint, false, false, &[], false)),
            (offset_of!(PluginExtV1, typed) + 1, expect(lint, false, false, &[], false)),
            (offset_of!(PluginExtV1, xml_kinds) + 4, expect(lint, false, false, &[], false)),
            (offset_of!(PluginExtV1, check_typed) + size_of::<CheckTypedFn>(), expect(lint, false, true, &[], false)),
            (offset_of!(PluginExtV1, check_xml) + size_of::<CheckXmlFn>(), expect(lint, false, true, xml, false)),
            (offset_of!(PluginExtV1, tree_abi) + size_of::<u32>(), expect(lint, false, true, xml, false)),
            (offset_of!(PluginExtV1, wants_project) + 1, expect(lint, false, true, xml, false)),
            (offset_of!(PluginExtV1, check_kt_parsed) + size_of::<Option<CheckKtParsedFn>>(), expect(lint, false, true, xml, false)),
            (offset_of!(PluginExtV1, check_typed_parsed) + size_of::<Option<CheckTypedParsedFn>>(), expect(lint, false, true, xml, false)),
            (offset_of!(PluginExtV1, check_xml_v2) + size_of::<Option<CheckXmlV2Fn>>(), expect(lint, false, true, xml, false)),
            (offset_of!(PluginExtV1, finish_project) + size_of::<Option<FinishProjectFn>>(), expect(lint, false, true, xml, true)),
            (offset_of!(PluginExtV1, issue_caps) + size_of::<*const IssueCapsV1>(), expect(lint, false, true, xml, true)),
            (offset_of!(PluginExtV1, check_gradle_dependency) + size_of::<Option<CheckGradleDependencyFn>>(), expect(lint, false, true, xml, true)),
            (offset_of!(PluginExtV1, check_gradle_method_call) + size_of::<Option<CheckGradleMethodCallFn>>(), expect(lint, false, true, xml, true)),
        ];
        let last = cases.len() - 1;
        for (i, (size, expected)) in cases.into_iter().enumerate() {
            let p = load_with(ABI, Some(sized(size))).unwrap();
            assert_eq!(seen(&p), expected, "size {size}");
            // A plugin built before `issue_caps`: every rule served by every phase it has. One
            // built before `check_gradle_dependency` or `check_gradle_method_call`: no rule served
            // by it, as it has no such hook.
            let phases = match last - i {
                0 => Some(full_phases()),
                1 => Some(full_phases().into_iter().map(|p| IssuePhases { gradle_calls: false, ..p }).collect()),
                2 => Some(full_phases().into_iter().map(|p| IssuePhases { gradle: false, gradle_calls: false, ..p }).collect()),
                _ => None,
            };
            assert_eq!(phases_of(&p), phases, "size {size}");
            // And no build script's declaration or call is handed over unless the plugin has the
            // hook.
            assert_eq!(p.gradle_kinds().is_empty(), i + 1 < last, "size {size}");
            assert_eq!((p.wants_gradle_dependencies(), p.wants_gradle_method_calls()), (i + 1 >= last, i == last), "size {size}");
        }
        // The last of them is this build's: every field.
        assert_eq!(PluginExtV1::SIZE as usize, offset_of!(PluginExtV1, check_gradle_method_call) + size_of::<Option<CheckGradleMethodCallFn>>());

        // Mismatched `tree_abi` disables parsed tree hooks without rejecting v1 or fact-only v2 hooks.
        let wrong_tree = Mirror { tree_abi: TREE_ABI + 1, ..full() };
        // SAFETY: `wrong_tree` holds at least `size` bytes.
        let (ext, _) = unsafe { read_ext(&wrong_tree as *const Mirror as *const PluginExtV1, 2) }.expect("an extension");
        assert!(
            ext.check_kt_parsed.is_none()
                && ext.check_typed_parsed.is_none()
                && ext.check_typed.is_some()
                && ext.check_xml_v2.is_some()
                && ext.finish_project.is_some()
        );
    }

    /// `size` is the end of the last field, not `size_of`: a field added later inside an older
    /// build's trailing padding is not covered by that build's `size`, so the host takes its
    /// default instead of reading the older plugin's padding.
    #[test]
    fn a_later_field_in_an_older_builds_trailing_padding_is_not_covered() {
        // Two hypothetical later builds: 1.1 adds `a`, 1.2 then adds `b`.
        #[repr(C)]
        struct V11 {
            v1: PluginExtV1,
            a: u8,
        }
        #[repr(C)]
        struct V12 {
            v1: PluginExtV1,
            a: u8,
            b: u16,
        }
        // The hazard: `b` lies inside 1.1's trailing padding (on 64- and 32-bit targets alike).
        assert!(offset_of!(V12, b) + size_of::<u16>() <= size_of::<V11>());
        // What a 1.1 plugin reports under the contract: the end of `a`.
        let v11_size = offset_of!(V11, a) + size_of::<u8>();
        assert!(v11_size <= offset_of!(V12, b));
        let v1 = PluginExtV1 {
            size: v11_size as u32,
            rule_count: 0,
            origins: std::ptr::null(),
            syntactic: 1,
            typed: 0,
            xml_kinds: 0,
            check_typed: None,
            check_xml: None,
            tree_abi: TREE_ABI,
            wants_project: 0,
            check_kt_parsed: None,
            check_typed_parsed: None,
            check_xml_v2: None,
            finish_project: None,
            issue_caps: std::ptr::null(),
            check_gradle_dependency: None,
            check_gradle_method_call: None,
        };
        let v11 = V11 { v1, a: 7 };
        let p = &v11 as *const V11;
        // SAFETY: `v11` holds `size_of::<V11>()` bytes, more than any read below.
        unsafe {
            assert_eq!(ext_field!(V12, p, v11_size, a: u8), Some(7));
            assert_eq!(ext_field!(V12, p, v11_size, b: u16), None);
            // Had it reported `size_of`, `b` would have been read out of its padding.
            assert!(ext_field!(V12, p, size_of::<V11>(), b: u16).is_some());
        }
    }

    /// The public struct says a hook is off as C does, with a null (`None`) function pointer.
    #[test]
    fn the_public_struct_can_turn_a_hook_off() {
        let ext: &'static PluginExtV1 = Box::leak(Box::new(PluginExtV1 {
            size: PluginExtV1::SIZE,
            rule_count: 2,
            origins: LINT_THEN_CUSTOM.as_ptr(),
            syntactic: 1,
            typed: 1,
            xml_kinds: u32::MAX,
            check_typed: None,
            check_xml: None,
            tree_abi: TREE_ABI,
            wants_project: 1,
            check_kt_parsed: None,
            check_typed_parsed: None,
            check_xml_v2: None,
            finish_project: None,
            issue_caps: std::ptr::null(),
            check_gradle_dependency: None,
            check_gradle_method_call: None,
        }));
        let api = api(ABI);
        let entry = || api as *const PluginV1;
        let ext_entry = || ext as *const PluginExtV1;
        // SAFETY: `api` and `ext` live as long as the process; `ext` holds `SIZE` bytes.
        let p = unsafe { from_entries("hooks-off", &entry, Some(&ext_entry)) }.unwrap();
        assert_eq!(seen(&p), expect(&[Origin::Lint, Origin::Custom], true, false, &[], false));
        assert!(p.gradle_kinds().is_empty());
    }

    /// A newer plugin's extension, with a field this host does not know: the ones it knows are
    /// read, the rest never.
    #[test]
    fn a_newer_extension_reads_what_the_host_knows() {
        let newer = sized(size_of::<Mirror>());
        let p = load_with(ABI, Some(newer)).unwrap();
        assert_eq!(seen(&p), expect(&[Origin::Lint, Origin::Custom], false, true, &[XmlKind::Manifest, XmlKind::Layout], true));
        assert_eq!(p.gradle_kinds(), &[K::Call]);
        // Bits of `issue_caps` it does not know (a later phase, a later kind of XML file) are
        // ignored like the fields.
        assert_eq!(phases_of(&p), Some(full_phases()));
        // And kinds of XML file it does not know are not asked for.
        let p = load_with(ABI, Some(Mirror { xml_kinds: 1 << 31 | 1 << XmlKind::Values as u32, ..newer })).unwrap();
        assert_eq!(p.xml_kinds(), &[XmlKind::Values]);
    }

    /// A hook whose flag is on but whose function is null is off; null origins are all custom.
    #[test]
    fn null_hooks_and_origins_are_off() {
        let m = Mirror {
            origins: std::ptr::null(),
            check_typed: None,
            check_xml: None,
            check_kt_parsed: None,
            check_typed_parsed: None,
            check_xml_v2: None,
            finish_project: None,
            check_gradle_dependency: None,
            check_gradle_method_call: None,
            ..full()
        };
        let p = load_with(ABI, Some(m)).unwrap();
        assert_eq!(seen(&p), expect(&[Origin::Custom, Origin::Custom], false, false, &[], false));
        assert!(p.gradle_kinds().is_empty());
        // A rule's phase whose hook is null is off with it.
        assert_eq!(phases_of(&p), Some(vec![IssuePhases::default(); 2]));
    }

    /// `issue_caps` read: each rule's phases, as far as the plugin as a whole runs them.
    #[test]
    fn issue_caps_are_read_as_far_as_the_plugin_runs_them() {
        assert_eq!(phases_of(&load_with(ABI, Some(full())).unwrap()), Some(full_phases()));
        // With Kotlin files checked, the second rule's Kotlin phase is on.
        let p = load_with(ABI, Some(Mirror { syntactic: 1, ..full() })).unwrap();
        let mut expected = full_phases();
        expected[1].kotlin = true;
        assert_eq!(phases_of(&p), Some(expected));
        // Without a project hook wanted, no rule has one.
        let p = load_with(ABI, Some(Mirror { wants_project: 0, ..full() })).unwrap();
        assert!(phases_of(&p).unwrap().iter().all(|ph| !ph.project));
    }

    /// A null `issue_caps` is a plugin without it: every rule served by every phase it has, and the
    /// engine gates nothing of it per rule.
    #[test]
    fn a_null_issue_caps_is_none() {
        let p = load_with(ABI, Some(Mirror { issue_caps: std::ptr::null(), ..full() })).unwrap();
        assert_eq!(seen(&p), expect(&[Origin::Lint, Origin::Custom], false, true, &[XmlKind::Manifest, XmlKind::Layout], true));
        assert_eq!(phases_of(&p), None);
        // Nor is it read from an extension that is not read (another rule count).
        assert_eq!(phases_of(&load_with(ABI, Some(Mirror { rule_count: 3, ..full() })).unwrap()), None);
        assert_eq!(phases_of(&load_with(ABI, None).unwrap()), None);
    }

    /// What `Registry::typed` (`--no-types`, a module whose model is out of date, baselines, the
    /// lint hand-off) says of a plugin's rules, issue #206: with `issue_caps`, a rule is typed when
    /// the typed phase serves it (`full`'s first, typed and project, and not its second); without,
    /// every rule of a plugin with a typed hook, as before; with the typed hook off, none, whatever
    /// `issue_caps` says.
    #[test]
    fn a_plugins_rules_are_typed_by_their_phases() {
        let typed = |ext: Option<Mirror>| {
            let mut r = Registry { kt: Vec::new(), checks: Vec::new() };
            r.checks.push(Box::new(load_with(ABI, ext).unwrap()));
            r.typed()
        };
        assert_eq!(typed(Some(full())), [true, false]);
        let p = load_with(ABI, Some(full())).unwrap();
        assert_eq!(p.typed_issues().map(|t| t.iter().map(|m| m.id).collect::<Vec<_>>()), Some(vec![p.issues()[0].id]));
        // A plugin built before `issue_caps` (or with a null one): the plugin as a whole.
        assert_eq!(typed(Some(Mirror { issue_caps: std::ptr::null(), ..full() })), [true, true]);
        assert_eq!(typed(Some(sized(offset_of!(PluginExtV1, issue_caps)))), [true, true]);
        // No typed hook: nothing is typed, the rule whose `issue_caps` says `CAP_TYPED` included.
        assert_eq!(typed(Some(Mirror { typed: 0, ..full() })), [false, false]);
        assert_eq!(typed(Some(Mirror { check_typed: None, check_typed_parsed: None, ..full() })), [false, false]);
        assert_eq!(typed(Some(Mirror { typed: 0, issue_caps: std::ptr::null(), ..full() })), [false, false]);
        assert_eq!(typed(None), [false, false]);
    }

    /// The phases of several issues together (the engine's fold over the issues on): each phase
    /// any of them has.
    #[test]
    fn issue_phases_or_to_the_phases_of_any() {
        let none = IssuePhases::default();
        let [a, b] = [full_phases()[0], IssuePhases { kotlin: true, xml: 1 << XmlKind::Manifest as u32, ..none }];
        assert_eq!(a | b, IssuePhases { kotlin: true, typed: true, project: true, xml: 1 << XmlKind::Layout as u32 | 1 << XmlKind::Manifest as u32, gradle: true, gradle_calls: true });
        assert_eq!((a | none, none | none), (a, none));
    }

    /// Room for `CAPS` one byte off its alignment.
    #[repr(C, align(8))]
    struct Unaligned([u8; 1 + size_of::<[IssueCapsV1; 2]>()]);
    static UNALIGNED: Unaligned = Unaligned([0; 1 + size_of::<[IssueCapsV1; 2]>()]);

    /// A misaligned `issue_caps` (a hand-written plugin's) is not read as a slice, which would be
    /// undefined behaviour: it is no `issue_caps`, as a null one.
    #[test]
    fn a_misaligned_issue_caps_is_none() {
        let at = UNALIGNED.0.as_ptr().wrapping_add(1).cast::<IssueCapsV1>();
        assert!(!at.is_aligned());
        let p = load_with(ABI, Some(Mirror { issue_caps: at, ..full() })).unwrap();
        assert_eq!(seen(&p), expect(&[Origin::Lint, Origin::Custom], false, true, &[XmlKind::Manifest, XmlKind::Layout], true));
        assert_eq!(phases_of(&p), None);
    }

    static XML_ISSUE: crate::api::lint::Issue = crate::api::lint::Issue::create("CapsXml", "x", "x", crate::api::lint::Category::CORRECTNESS, 5, Severity::Warning);
    static TYPED_ISSUE: crate::api::lint::Issue = crate::api::lint::Issue::create("CapsTyped", "t", "t", crate::api::lint::Category::CORRECTNESS, 5, Severity::Warning);
    static FACT_ISSUE: crate::api::lint::Issue = crate::api::lint::Issue::create("CapsFacts", "p", "p", crate::api::lint::Category::CORRECTNESS, 5, Severity::Warning);
    static REPORT_ISSUE: crate::api::lint::Issue = crate::api::lint::Issue::create("CapsProject", "p", "p", crate::api::lint::Category::CORRECTNESS, 5, Severity::Warning);
    static XML_ISSUES: [&crate::api::lint::Issue; 1] = [&XML_ISSUE];
    static TYPED_ISSUES: [&crate::api::lint::Issue; 1] = [&TYPED_ISSUE];
    static PROJECT_ISSUES: [&crate::api::lint::Issue; 2] = [&FACT_ISSUE, &REPORT_ISSUE];

    struct XmlOnly;
    impl crate::api::lint::Detector for XmlOnly {
        fn issues(&self) -> &'static [&'static crate::api::lint::Issue] {
            &XML_ISSUES
        }
        fn applies_to(&self) -> &'static [XmlKind] {
            &[XmlKind::Drawable, XmlKind::Values]
        }
        fn applicable_attributes(&self) -> &'static [&'static str] {
            &["fillColor"]
        }
    }

    struct TypedOnly;
    impl crate::api::lint::Detector for TypedOnly {
        fn issues(&self) -> &'static [&'static crate::api::lint::Issue] {
            &TYPED_ISSUES
        }
        fn applicable_method_names(&self) -> &'static [&'static str] {
            &["f"]
        }
    }

    /// Two issues; facts recorded in the second pass, read by its project hook.
    struct Project;
    impl crate::api::lint::Detector for Project {
        fn issues(&self) -> &'static [&'static crate::api::lint::Issue] {
            &PROJECT_ISSUES
        }
        fn applicable_uast_types(&self) -> &'static [crate::api::lint::Uast] {
            &[crate::api::lint::Uast::Class]
        }
        fn wants_project(&self) -> bool {
            true
        }
    }

    static SYNTAX_META: RuleMeta = RuleMeta { id: "CapsSyntax", origin: Origin::Custom, set: "caps", default_active: true, severity: Severity::Warning, default_excludes: &[], aliases: &[] };
    struct Syntax;
    impl crate::rules::KtRule for Syntax {
        fn meta(&self) -> &'static RuleMeta {
            &SYNTAX_META
        }
        fn kinds(&self) -> &'static [K] {
            &[K::Call]
        }
    }

    fn register_mixed(r: &mut Registry) {
        r.kt.push(Box::new(Syntax));
        r.checks.push(crate::api::lint::detector(XmlOnly));
        r.checks.push(crate::api::lint::detector(TypedOnly));
        r.checks.push(crate::api::lint::detector(Project));
    }

    /// What `export_plugin!` says of each rule, from the rules alone: the phases whose hooks run it;
    /// for a check of several issues every phase of the check, the one its facts are recorded in
    /// included; and the plugin as a whole what any of its rules has, as before `issue_caps`.
    #[test]
    fn export_plugin_derives_each_rules_phases_from_its_hooks() {
        let e: &'static Exported = Box::leak(Box::new(__build("caps", "1.0", register_mixed, configure, check, check_typed, check_xml, check_kt_parsed, check_typed_parsed, check_xml_v2, finish_project, check_gradle_dependency, check_gradle_method_call)));
        let ids: Vec<&str> = e.infos.iter().map(|i| cstr(i.id)).map(|s| &*Box::leak(s.into_boxed_str())).collect();
        assert_eq!(ids, ["CapsSyntax", "CapsXml", "CapsTyped", "CapsFacts", "CapsProject"]);
        let xml = 1 << XmlKind::Drawable as u32 | 1 << XmlKind::Values as u32;
        assert_eq!(
            e.issue_caps,
            [
                IssueCapsV1 { phases: CAP_KOTLIN, xml_kinds: 0 },
                IssueCapsV1 { phases: 0, xml_kinds: xml },
                IssueCapsV1 { phases: CAP_TYPED, xml_kinds: 0 },
                IssueCapsV1 { phases: CAP_TYPED | CAP_PROJECT, xml_kinds: 0 },
                IssueCapsV1 { phases: CAP_TYPED | CAP_PROJECT, xml_kinds: 0 },
            ]
        );
        let ext = &e.ext;
        assert_eq!((ext.size, ext.syntactic, ext.typed, ext.wants_project, ext.xml_kinds), (PluginExtV1::SIZE, 1, 1, 1, xml));
        assert_eq!(ext.issue_caps, e.issue_caps.as_ptr());
        // No check subscribes to build scripts' dependency declarations: the hook is not exported.
        assert!(ext.check_gradle_dependency.is_none() && ext.check_gradle_method_call.is_none());
        // And the host reads them back as they were meant.
        let api = e.api();
        let entry = || api;
        let ext_entry = || e.ext();
        // SAFETY: `e` lives as long as the process.
        let p = unsafe { from_entries("caps", &entry, Some(&ext_entry)) }.unwrap();
        let none = IssuePhases::default();
        assert_eq!(
            phases_of(&p),
            Some(vec![
                IssuePhases { kotlin: true, ..none },
                IssuePhases { xml, ..none },
                IssuePhases { typed: true, ..none },
                IssuePhases { typed: true, project: true, ..none },
                IssuePhases { typed: true, project: true, ..none },
            ])
        );
        // So the syntax and XML rules are decided without types; the typed rule and the project
        // check whose facts come from the typed pass are not (issue #206).
        let mut r = Registry { kt: Vec::new(), checks: Vec::new() };
        r.checks.push(Box::new(p));
        assert_eq!(r.typed(), [false, false, true, true, true]);
    }

    static GRADLE_ISSUE: crate::api::lint::Issue = crate::api::lint::Issue::create("CapsGradle", "g", "g", crate::api::lint::Category::CORRECTNESS, 5, Severity::Warning);
    static GRADLE_ISSUES: [&crate::api::lint::Issue; 1] = [&GRADLE_ISSUE];

    /// Subscribes to the dependency declarations; reports each at its value.
    struct GradleOnly;
    impl crate::api::lint::Detector for GradleOnly {
        fn issues(&self) -> &'static [&'static crate::api::lint::Issue] {
            &GRADLE_ISSUES
        }
        fn wants_gradle_dependencies(&self) -> bool {
            true
        }
        fn check_dsl_property_assignment(&self, cx: &mut crate::api::lint::GradleContext, dep: &crate::api::lint::GradleDependency) {
            let at = cx.value_location(dep);
            cx.report(&GRADLE_ISSUE, at, format!("{} {} {} {:?} {:?}", dep.path, dep.property, dep.notation, dep.kind, dep.parent_parent));
        }
    }

    fn register_with_gradle(r: &mut Registry) {
        register_mixed(r);
        r.checks.push(crate::api::lint::detector(GradleOnly));
    }

    extern "C" fn gather_reports(ctx: *mut c_void, rule: u32, off: u32, _: u32, _: u32, msg: *const u8, len: usize) {
        // SAFETY: `ctx` is the `Vec` the test passes; `msg` holds `len` bytes for the call.
        let out = unsafe { &mut *(ctx as *mut Vec<(u32, u32, String)>) };
        out.push((rule, off, String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(msg, len) }).into_owned()));
    }

    /// A check subscribing to the dependency declarations: `export_plugin!` exports the hook and
    /// serves only that check's issues by it (`CAP_GRADLE`); the host reads it back as such; and
    /// a declaration handed across reaches the check, which reports at the offset it was given.
    #[test]
    fn export_plugin_exports_the_gradle_hook_for_a_subscribing_check_alone() {
        let e: &'static Exported = Box::leak(Box::new(__build("gradle", "1.0", register_with_gradle, configure, check, check_typed, check_xml, check_kt_parsed, check_typed_parsed, check_xml_v2, finish_project, check_gradle_dependency, check_gradle_method_call)));
        assert_eq!(e.issue_caps.iter().map(|c| c.phases & CAP_GRADLE != 0).collect::<Vec<_>>(), [false, false, false, false, false, true]);
        assert!(e.ext.check_gradle_dependency.is_some());
        let api = e.api();
        let entry = || api;
        let ext_entry = || e.ext();
        // SAFETY: `e` lives as long as the process.
        let p = unsafe { from_entries("gradle", &entry, Some(&ext_entry)) }.unwrap();
        assert_eq!(p.gradle_kinds(), &[K::Call]);
        let phases = phases_of(&p).unwrap();
        assert_eq!(phases.iter().map(|ph| ph.gradle).collect::<Vec<_>>(), [false, false, false, false, false, true]);
        assert_eq!(phases[5], IssuePhases { gradle: true, ..IssuePhases::default() });

        let st = |x: &str| PluginStrV1::from_bytes(x.as_bytes());
        let dep = GradleDependencyV1 {
            path: st("samples/a/build.gradle.kts"),
            property: st("implementation"),
            value: st("libs.example.images"),
            notation: st("libs.example.images"),
            parent: st("dependencies"),
            parent_parent: st(""),
            statement_start: 20,
            statement_end: 55,
            property_start: 20,
            property_end: 34,
            value_start: 35,
            value_end: 54,
            kind: DEP_CATALOG,
        };
        let mut found: Vec<(u32, u32, String)> = Vec::new();
        let ctx = &mut found as *mut Vec<(u32, u32, String)> as *mut c_void;
        e.__check_gradle_dependency(&dep, &[0, 0, 0, 0, 0, 1], gather_reports, ctx);
        assert_eq!(found, [(5, 35, "samples/a/build.gradle.kts implementation libs.example.images Catalog None".to_string())]);
        // The rule off: nothing reported. A kind this build does not know: skipped.
        found.clear();
        e.__check_gradle_dependency(&dep, &[1, 1, 1, 1, 1, 0], gather_reports, ctx);
        e.__check_gradle_dependency(&GradleDependencyV1 { kind: 9, ..dep }, &[0, 0, 0, 0, 0, 1], gather_reports, ctx);
        assert!(found.is_empty(), "{found:?}");
        // No check subscribes to the calls: that hook is not exported.
        assert!(e.ext.check_gradle_method_call.is_none() && e.issue_caps.iter().all(|c| c.phases & CAP_GRADLE_CALLS == 0));
    }

    static CALL_ISSUE: crate::api::lint::Issue = crate::api::lint::Issue::create("CapsGradleCall", "g", "g", crate::api::lint::Category::CORRECTNESS, 5, Severity::Warning);
    static CALL_ISSUES: [&crate::api::lint::Issue; 1] = [&CALL_ISSUE];

    /// Subscribes to the calls of the dependency blocks; reports each at its cookie, with what it
    /// was handed.
    struct CallsOnly;
    impl crate::api::lint::Detector for CallsOnly {
        fn issues(&self) -> &'static [&'static crate::api::lint::Issue] {
            &CALL_ISSUES
        }
        fn wants_gradle_method_calls(&self) -> bool {
            true
        }
        fn check_method_call(&self, cx: &mut crate::api::lint::GradleContext, call: &crate::api::lint::GradleMethodCall) {
            let at = cx.location(call);
            let msg = format!(
                "{} {} {}/{:?} {:?} {:?} version={:?} {:?}",
                call.path,
                call.statement,
                call.parent,
                call.parent_parent,
                call.named_arguments,
                call.unnamed_arguments,
                call.named_argument("version"),
                call.call
            );
            cx.report(&CALL_ISSUE, at, msg);
        }
    }

    fn register_with_calls(r: &mut Registry) {
        register_mixed(r);
        r.checks.push(crate::api::lint::detector(GradleOnly));
        r.checks.push(crate::api::lint::detector(CallsOnly));
    }

    /// A check subscribing to the calls of the dependency blocks: `export_plugin!` exports their
    /// hook and serves only that check's issues by it (`CAP_GRADLE_CALLS`), apart from the
    /// declarations' (`CAP_GRADLE`); the host reads both back; and a call handed across reaches
    /// the check with its arguments, which reports at the offset it was given.
    #[test]
    fn export_plugin_exports_the_method_call_hook_for_a_subscribing_check_alone() {
        let e: &'static Exported = Box::leak(Box::new(__build("calls", "1.0", register_with_calls, configure, check, check_typed, check_xml, check_kt_parsed, check_typed_parsed, check_xml_v2, finish_project, check_gradle_dependency, check_gradle_method_call)));
        let caps: Vec<u32> = e.issue_caps.iter().map(|c| c.phases & (CAP_GRADLE | CAP_GRADLE_CALLS)).collect();
        assert_eq!(caps, [0, 0, 0, 0, 0, CAP_GRADLE, CAP_GRADLE_CALLS]);
        assert!(e.ext.check_gradle_dependency.is_some() && e.ext.check_gradle_method_call.is_some());
        let api = e.api();
        let entry = || api;
        let ext_entry = || e.ext();
        // SAFETY: `e` lives as long as the process.
        let p = unsafe { from_entries("calls", &entry, Some(&ext_entry)) }.unwrap();
        assert_eq!(p.gradle_kinds(), &[K::Call]);
        assert!(p.wants_gradle_dependencies() && p.wants_gradle_method_calls());
        let phases = phases_of(&p).unwrap();
        assert_eq!(phases[5], IssuePhases { gradle: true, ..IssuePhases::default() });
        assert_eq!(phases[6], IssuePhases { gradle_calls: true, ..IssuePhases::default() });

        let st = |x: &str| PluginStrV1::from_bytes(x.as_bytes());
        let named = [GradleNamedArgumentV1 { name: st("group"), value: st("\"g\"") }, GradleNamedArgumentV1 { name: st("version"), value: st("\"1\"") }];
        let unnamed = [st("{ isTransitive = false }")];
        let call = GradleMethodCallV1 {
            path: st("app/build.gradle.kts"),
            statement: st("implementation"),
            parent: st("dependencies"),
            parent_parent: st(""),
            named: named.as_ptr(),
            unnamed: unnamed.as_ptr(),
            named_len: 2,
            unnamed_len: 1,
            call_start: 20,
            call_end: 90,
        };
        let mut found: Vec<(u32, u32, String)> = Vec::new();
        let ctx = &mut found as *mut Vec<(u32, u32, String)> as *mut c_void;
        e.__check_gradle_method_call(&call, &[0, 0, 0, 0, 0, 0, 1], gather_reports, ctx);
        let want = "app/build.gradle.kts implementation dependencies/None [(\"group\", \"\\\"g\\\"\"), (\"version\", \"\\\"1\\\"\")] [\"{ isTransitive = false }\"] version=Some(\"\\\"1\\\"\") 20..90";
        assert_eq!(found, [(6, 20, want.to_string())]);
        // The rule off: nothing; the declarations' rule on alone: nothing either. Null arrays are
        // no arguments.
        found.clear();
        e.__check_gradle_method_call(&call, &[1, 1, 1, 1, 1, 1, 0], gather_reports, ctx);
        assert!(found.is_empty(), "{found:?}");
        let bare = GradleMethodCallV1 { named: std::ptr::null(), unnamed: std::ptr::null(), parent_parent: st("buildscript"), ..call };
        e.__check_gradle_method_call(&bare, &[0, 0, 0, 0, 0, 0, 1], gather_reports, ctx);
        assert_eq!(found, [(6, 20, "app/build.gradle.kts implementation dependencies/Some(\"buildscript\") [] [] version=None 20..90".to_string())]);
    }
}
