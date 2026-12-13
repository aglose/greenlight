//! Four rules, one per analysis phase, for measuring what a plugin that bundles them costs when
//! only some are on (issue #191, `bench/plugin-phases.sh`):
//!
//! | family  | rule                 | what it reads                                   |
//! |---------|----------------------|--------------------------------------------------|
//! | xml     | `PhasesXmlColor`     | `fillColor="#…"` attributes of drawables         |
//! | kotlin  | `PhasesKotlinPrintln`| `println(…)` calls (a syntax rule)               |
//! | typed   | `PhasesTypedLambdaError`| calls that resolve to the project's `lambdaError` |
//! | project | `PhasesProjectDupe`  | class names declared in two places (project-wide)|
//! | gradle  | `PhasesGradleCoordinate` | string coordinates in `build.gradle.kts` (dependency declarations, issue #192) |
//! | gradle  | `PhasesGradleNamedCall` | dependencies declared with a named `group` (the calls of the dependency blocks, issue #211) |
//!
//! `phases_mixed.rs` registers all six in one plugin; `phases_xml.rs`, `phases_kotlin.rs`,
//! `phases_typed.rs` and `phases_project.rs` register one each, from the same code here.
//!
//! `counted_plugin!` is `greenlight::export_plugin!` with a counter in each exported hook: set
//! `GREENLIGHT_PHASE_COUNTS=1` and the plugin prints, to stderr at exit, how often each hook was
//! entered and how much it was handed. The host is not touched.
//!
//! `GREENLIGHT_PHASES_LEGACY=1`: the plugin hands the host its extension as a plugin built before
//! `PluginExtV1::issue_caps` would (its `size` ending before the field), so that the host runs it
//! as it ran every plugin before per-rule phases: what the change is measured and checked against.

#![allow(dead_code)]

use greenlight::api::lint::{detector, Category, DependencyKind, Detector, GradleContext, GradleDependency, GradleMethodCall, Issue, JavaContext, Method, ProjectContext, Uast, XmlContext, XmlKind};
use greenlight::rules::prelude::*;
use greenlight::rules::Registry;
use std::sync::atomic::{AtomicU64, Ordering};

// ---------------------------------------------------------------------------------------------
// Counters

pub const CHECK: usize = 0;
pub const CHECK_KT_PARSED: usize = 1;
pub const CHECK_TYPED: usize = 2;
pub const CHECK_TYPED_PARSED: usize = 3;
pub const CHECK_XML: usize = 4;
pub const CHECK_XML_V2: usize = 5;
pub const FINISH_PROJECT: usize = 6;
/// Nodes of parsed trees the host handed over (`check_kt_parsed`, `check_typed_parsed`).
pub const TREE_NODES: usize = 7;
/// Bytes of source handed over to any per-file hook.
pub const SRC_BYTES: usize = 8;
/// Files and facts handed to `finish_project`.
pub const PROJECT_FILES: usize = 9;
pub const PROJECT_FACTS: usize = 10;
/// Calls into each family's own rule code.
pub const KOTLIN_NODES: usize = 11;
pub const TYPED_CALLS: usize = 12;
pub const XML_VISITS: usize = 13;
pub const FACTS_RECORDED: usize = 14;
pub const FINDINGS_PROJECT: usize = 15;
/// `check_gradle_dependency`: one per dependency declaration handed over.
pub const CHECK_GRADLE_DEPENDENCY: usize = 16;
/// `check_gradle_method_call`: one per call of a dependency block handed over.
pub const CHECK_GRADLE_METHOD_CALL: usize = 17;
const NAMES: [&str; 18] = [
    "check",
    "check_kt_parsed",
    "check_typed",
    "check_typed_parsed",
    "check_xml",
    "check_xml_v2",
    "finish_project",
    "tree_nodes",
    "src_bytes",
    "project_files",
    "project_facts",
    "kotlin_rule_nodes",
    "typed_rule_calls",
    "xml_rule_visits",
    "facts_recorded",
    "project_findings",
    "check_gradle_dependency",
    "check_gradle_method_call",
];

static COUNTS: [AtomicU64; 18] = [const { AtomicU64::new(0) }; 18];

pub fn bump(which: usize, by: u64) {
    COUNTS[which].fetch_add(by, Ordering::Relaxed);
}

/// Print the counters to stderr (`GREENLIGHT_PHASE_COUNTS` set), once, at process exit.
pub fn install_exit_report(plugin: &'static str) {
    if std::env::var_os("GREENLIGHT_PHASE_COUNTS").is_none() {
        return;
    }
    static PLUGIN: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    extern "C" {
        fn atexit(cb: extern "C" fn()) -> i32;
    }
    extern "C" fn report() {
        let mut line = format!("PHASES plugin={}", PLUGIN.get().copied().unwrap_or("?"));
        for (i, n) in NAMES.iter().enumerate() {
            line.push_str(&format!(" {n}={}", COUNTS[i].load(Ordering::Relaxed)));
        }
        eprintln!("{line}");
    }
    if PLUGIN.set(plugin).is_ok() {
        unsafe { atexit(report) };
    }
}

/// The extension the plugin hands the host: its own, or (`GREENLIGHT_PHASES_LEGACY`) a copy that
/// ends before `issue_caps`, as a plugin built before the field.
pub fn extension(ext: *const greenlight::plugin::PluginExtV1) -> *const greenlight::plugin::PluginExtV1 {
    use greenlight::plugin::PluginExtV1;
    if std::env::var_os("GREENLIGHT_PHASES_LEGACY").is_none() {
        return ext;
    }
    static LEGACY: std::sync::OnceLock<PluginExtV1> = std::sync::OnceLock::new();
    LEGACY.get_or_init(|| {
        // SAFETY: `ext` is the plugin's own, alive for the process; the copy is plain data.
        let mut legacy = unsafe { std::ptr::read(ext) };
        legacy.size = std::mem::offset_of!(PluginExtV1, issue_caps) as u32;
        legacy
    })
}

// ---------------------------------------------------------------------------------------------
// The four rules

static XML_COLOR: Issue = Issue::create("PhasesXmlColor", "Hard-coded fill colour", "A vector drawable's fillColor is a literal `#…`.", Category::CORRECTNESS, 5, Severity::Warning);
static XML_ISSUES: &[&Issue] = &[&XML_COLOR];

/// XML family: an attribute detector over drawables.
pub struct XmlColorDetector;

impl Detector for XmlColorDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        XML_ISSUES
    }
    fn applies_to(&self) -> &'static [XmlKind] {
        &[XmlKind::Drawable]
    }
    fn applicable_attributes(&self) -> &'static [&'static str] {
        &["fillColor"]
    }
    fn visit_attribute(&self, cx: &mut XmlContext, element: u32, attribute: &greenlight::api::lint::Attr) {
        bump(XML_VISITS, 1);
        let value = cx.file().value(attribute);
        if value.first() == Some(&b'#') {
            let at = cx.value_location(element, attribute);
            cx.report(&XML_COLOR, at, "Use a colour resource, not a literal fillColor");
        }
    }
}

static KOTLIN_META: RuleMeta = RuleMeta {
    id: "PhasesKotlinPrintln",
    origin: Origin::Custom,
    set: "phases",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

/// Kotlin family: a syntax rule (no types) on `println(…)` calls.
#[derive(Default)]
pub struct KotlinPrintln;

impl KtRule for KotlinPrintln {
    fn meta(&self) -> &'static RuleMeta {
        &KOTLIN_META
    }
    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }
    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        bump(KOTLIN_NODES, 1);
        if callee_name(f, n) == Some(b"println") {
            out.node(f, n, "Do not use println");
        }
    }
}

static TYPED_RULE: Issue = Issue::create("PhasesTypedLambdaError", "lambdaError() call", "A call that resolves to the project's own lambdaError (a type query that needs no libraries).", Category::CORRECTNESS, 5, Severity::Warning);
static TYPED_ISSUES: &[&Issue] = &[&TYPED_RULE];

/// Typed family: a detector that asks the resolver what a call is.
pub struct TypedCallDetector;

impl Detector for TypedCallDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        TYPED_ISSUES
    }
    fn applicable_method_names(&self) -> &'static [&'static str] {
        &["lambdaError"]
    }
    fn visit_method_call(&self, cx: &mut JavaContext, call: u32, method: &Method) {
        bump(TYPED_CALLS, 1);
        if method.package() == Some("io.element.android.tests.testutils.lambda") {
            let at = cx.location(call);
            cx.report(&TYPED_RULE, at, "lambdaError() call");
        }
    }
}

static PROJECT_DUPE: Issue = Issue::create("PhasesProjectDupe", "Duplicate class name", "Two class declarations share a simple name.", Category::CORRECTNESS, 5, Severity::Warning);
static PROJECT_ISSUES: &[&Issue] = &[&PROJECT_DUPE];

/// Project family: records each class name while files go by, reports repeats at the end.
pub struct ProjectDupeDetector;

impl Detector for ProjectDupeDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        PROJECT_ISSUES
    }
    fn applicable_uast_types(&self) -> &'static [Uast] {
        &[Uast::Class]
    }
    fn visit_class(&self, cx: &mut JavaContext, class: u32) {
        let Some(name_node) = cx.file().name_node(class) else { return };
        let name = cx.file().text(name_node);
        let off = cx.file().span(name_node).0;
        bump(FACTS_RECORDED, 1);
        cx.record_fact(0, class, off, name, b"", b"", 0);
    }
    fn wants_project(&self) -> bool {
        true
    }
    fn after_check_project(&self, cx: &mut ProjectContext) {
        let facts = cx.facts(0);
        let mut by_name: std::collections::HashMap<&str, Vec<_>> = std::collections::HashMap::new();
        for f in &facts {
            by_name.entry(f.a_str()).or_default().push(f);
        }
        for (name, group) in by_name {
            if group.len() > 1 {
                for f in group {
                    bump(FINDINGS_PROJECT, 1);
                    cx.report_fact(&PROJECT_DUPE, f, format!("Duplicate class `{name}`."));
                }
            }
        }
    }
}

static GRADLE_COORDINATE: Issue = Issue::create("PhasesGradleCoordinate", "Coordinate outside the catalog", "A dependency declared by a string coordinate, not a version-catalog accessor.", Category::CORRECTNESS, 5, Severity::Warning);
static GRADLE_ISSUES: &[&Issue] = &[&GRADLE_COORDINATE];

/// Gradle family: the dependency declarations of build scripts (`check_dsl_property_assignment`).
pub struct GradleCoordinateDetector;

impl Detector for GradleCoordinateDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        GRADLE_ISSUES
    }
    fn wants_gradle_dependencies(&self) -> bool {
        true
    }
    fn check_dsl_property_assignment(&self, cx: &mut GradleContext, dep: &GradleDependency) {
        if dep.kind == DependencyKind::Coordinate {
            let at = cx.value_location(dep);
            cx.report(&GRADLE_COORDINATE, at, format!("Declare `{}` in the version catalog", dep.notation));
        }
    }
}

static GRADLE_NAMED: Issue = Issue::create("PhasesGradleNamedCall", "Named-argument dependency", "A dependency declared with named arguments (`group = …`), not a version-catalog accessor.", Category::CORRECTNESS, 5, Severity::Warning);
static GRADLE_NAMED_ISSUES: &[&Issue] = &[&GRADLE_NAMED];

/// Gradle family: the calls of the dependency blocks of build scripts (`check_method_call`).
pub struct GradleNamedCallDetector;

impl Detector for GradleNamedCallDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        GRADLE_NAMED_ISSUES
    }
    fn wants_gradle_method_calls(&self) -> bool {
        true
    }
    fn check_method_call(&self, cx: &mut GradleContext, call: &GradleMethodCall) {
        if call.parent != "dependencies" {
            return;
        }
        if let (Some(group), Some(name)) = (call.named_argument("group"), call.named_argument("name")) {
            let at = cx.location(call);
            cx.report(&GRADLE_NAMED, at, format!("Declare {group}:{name} in the version catalog"));
        }
    }
}

static XML_TWICE: Issue = Issue::create("PhasesXmlColorTwice", "Literal fill colour repeated", "The same literal fillColor in drawables of two files (project-wide, from facts the XML pass records).", Category::CORRECTNESS, 5, Severity::Warning);
static XML_TWICE_ISSUES: &[&Issue] = &[&XML_TWICE];

/// A project rule whose facts come from the XML pass (`ProjectDupeDetector`'s come from the typed
/// pass): each literal fillColor of a drawable, reported where it is in more than one file. Not part
/// of the benchmark: `phases_xml_facts.rs` only, for `tests/plugin.rs`.
pub struct XmlColorTwiceDetector;

impl Detector for XmlColorTwiceDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        XML_TWICE_ISSUES
    }
    fn applies_to(&self) -> &'static [XmlKind] {
        &[XmlKind::Drawable]
    }
    fn applicable_attributes(&self) -> &'static [&'static str] {
        &["fillColor"]
    }
    fn visit_attribute(&self, cx: &mut XmlContext, element: u32, attribute: &greenlight::api::lint::Attr) {
        let value = cx.file().value(attribute).to_vec();
        if value.first() == Some(&b'#') {
            bump(FACTS_RECORDED, 1);
            cx.record_fact(0, element, attribute.value_start, &value, b"", b"", 0);
        }
    }
    fn wants_project(&self) -> bool {
        true
    }
    fn after_check_project(&self, cx: &mut ProjectContext) {
        let facts = cx.facts(0);
        let mut by_colour: std::collections::HashMap<&str, Vec<_>> = std::collections::HashMap::new();
        for f in &facts {
            by_colour.entry(f.a_str()).or_default().push(f);
        }
        for (colour, group) in by_colour {
            if group.iter().any(|f| f.rel != group[0].rel) {
                for f in group {
                    bump(FINDINGS_PROJECT, 1);
                    cx.report_fact(&XML_TWICE, f, format!("Fill colour `{colour}` is also used in another file."));
                }
            }
        }
    }
}

pub fn register_xml_facts(r: &mut Registry) {
    register_all(r);
    r.checks.push(detector(XmlColorTwiceDetector));
}

pub fn register_xml(r: &mut Registry) {
    r.checks.push(detector(XmlColorDetector));
}
pub fn register_kotlin(r: &mut Registry) {
    r.kt.push(Box::new(KotlinPrintln));
}
pub fn register_typed(r: &mut Registry) {
    r.checks.push(detector(TypedCallDetector));
}
pub fn register_project(r: &mut Registry) {
    r.checks.push(detector(ProjectDupeDetector));
}
pub fn register_gradle(r: &mut Registry) {
    r.checks.push(detector(GradleCoordinateDetector));
    r.checks.push(detector(GradleNamedCallDetector));
}
pub fn register_all(r: &mut Registry) {
    register_xml(r);
    register_kotlin(r);
    register_typed(r);
    register_project(r);
    register_gradle(r);
}

// ---------------------------------------------------------------------------------------------
// `greenlight::export_plugin!` with a counter in each exported hook.

/// Like `greenlight::export_plugin!($name, $version, $register)`, counting what each hook is given.
macro_rules! counted_plugin {
    ($name:expr, $version:expr, $register:expr) => {
        static __GREENLIGHT_PLUGIN: std::sync::OnceLock<greenlight::plugin::Exported> = std::sync::OnceLock::new();

        fn __greenlight_get() -> &'static greenlight::plugin::Exported {
            __GREENLIGHT_PLUGIN.get_or_init(|| {
                crate::phases::install_exit_report($name);
                let register: fn(&mut greenlight::rules::Registry) = $register;
                greenlight::plugin::__build(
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

        extern "C" fn __greenlight_check_gradle_dependency(dep: *const greenlight::plugin::GradleDependencyV1, enabled: *const u8, report: greenlight::plugin::ReportFn, ctx: *mut std::ffi::c_void) {
            let e = __greenlight_get();
            crate::phases::bump(crate::phases::CHECK_GRADLE_DEPENDENCY, 1);
            let (dep, enabled) = unsafe { (&*dep, if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) }) };
            e.__check_gradle_dependency(dep, enabled, report, ctx);
        }

        extern "C" fn __greenlight_check_gradle_method_call(call: *const greenlight::plugin::GradleMethodCallV1, enabled: *const u8, report: greenlight::plugin::ReportFn, ctx: *mut std::ffi::c_void) {
            let e = __greenlight_get();
            crate::phases::bump(crate::phases::CHECK_GRADLE_METHOD_CALL, 1);
            let (call, enabled) = unsafe { (&*call, if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) }) };
            e.__check_gradle_method_call(call, enabled, report, ctx);
        }

        extern "C" fn __greenlight_configure(yaml: *const u8, len: usize) {
            let text = if len == 0 || yaml.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(yaml, len) } };
            let text = std::str::from_utf8(text).unwrap_or("");
            __greenlight_get().__configure(text);
        }

        extern "C" fn __greenlight_check(path: *const u8, path_len: usize, src: *const u8, src_len: usize, script: u8, enabled: *const u8, report: greenlight::plugin::ReportFn, ctx: *mut std::ffi::c_void) {
            let e = __greenlight_get();
            crate::phases::bump(crate::phases::CHECK, 1);
            crate::phases::bump(crate::phases::SRC_BYTES, src_len as u64);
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
            parsed: *const greenlight::plugin::ParsedKtV1,
            kv: *const greenlight::plugin::PluginKvV1,
            kv_len: usize,
            enabled: *const u8,
            report: greenlight::plugin::ReportFn,
            ctx: *mut std::ffi::c_void,
            fact_fn: greenlight::plugin::FactFn,
            fact_ctx: *mut std::ffi::c_void,
        ) {
            let e = __greenlight_get();
            crate::phases::bump(crate::phases::CHECK_KT_PARSED, 1);
            crate::phases::bump(crate::phases::SRC_BYTES, src_len as u64);
            let (path, src, parsed, kv, enabled) = unsafe {
                (
                    std::str::from_utf8(if path_len == 0 || path.is_null() { &[] } else { std::slice::from_raw_parts(path, path_len) }).unwrap_or(""),
                    if src_len == 0 || src.is_null() { &[] } else { std::slice::from_raw_parts(src, src_len) },
                    &*parsed,
                    if kv_len == 0 || kv.is_null() { &[] } else { std::slice::from_raw_parts(kv, kv_len) },
                    if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) },
                )
            };
            crate::phases::bump(crate::phases::TREE_NODES, parsed.nodes_len as u64);
            e.__check_kt_parsed(path, src, script != 0, parsed, kv, enabled, report, ctx, fact_fn, fact_ctx);
        }

        extern "C" fn __greenlight_check_typed(
            path: *const u8,
            path_len: usize,
            src: *const u8,
            src_len: usize,
            enabled: *const u8,
            report: greenlight::plugin::ReportFn,
            ctx: *mut std::ffi::c_void,
            query: greenlight::plugin::QueryFn,
            qctx: *mut std::ffi::c_void,
        ) {
            let e = __greenlight_get();
            crate::phases::bump(crate::phases::CHECK_TYPED, 1);
            crate::phases::bump(crate::phases::SRC_BYTES, src_len as u64);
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
            parsed: *const greenlight::plugin::ParsedKtV1,
            enabled: *const u8,
            report: greenlight::plugin::ReportFn,
            ctx: *mut std::ffi::c_void,
            query: greenlight::plugin::QueryFn,
            qctx: *mut std::ffi::c_void,
            fact_fn: greenlight::plugin::FactFn,
            fact_ctx: *mut std::ffi::c_void,
        ) {
            let e = __greenlight_get();
            crate::phases::bump(crate::phases::CHECK_TYPED_PARSED, 1);
            crate::phases::bump(crate::phases::SRC_BYTES, src_len as u64);
            let (path, src, parsed, enabled) = unsafe {
                (
                    std::str::from_utf8(if path_len == 0 || path.is_null() { &[] } else { std::slice::from_raw_parts(path, path_len) }).unwrap_or(""),
                    if src_len == 0 || src.is_null() { &[] } else { std::slice::from_raw_parts(src, src_len) },
                    &*parsed,
                    if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) },
                )
            };
            crate::phases::bump(crate::phases::TREE_NODES, parsed.nodes_len as u64);
            e.__check_typed_parsed(path, src, parsed, enabled, report, ctx, query, qctx, fact_fn, fact_ctx);
        }

        extern "C" fn __greenlight_check_xml(path: *const u8, path_len: usize, src: *const u8, src_len: usize, kind: u32, enabled: *const u8, report: greenlight::plugin::ReportFn, ctx: *mut std::ffi::c_void) {
            let e = __greenlight_get();
            crate::phases::bump(crate::phases::CHECK_XML, 1);
            crate::phases::bump(crate::phases::SRC_BYTES, src_len as u64);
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
            report: greenlight::plugin::ReportFn,
            ctx: *mut std::ffi::c_void,
            fact_fn: greenlight::plugin::FactFn,
            fact_ctx: *mut std::ffi::c_void,
        ) {
            let e = __greenlight_get();
            crate::phases::bump(crate::phases::CHECK_XML_V2, 1);
            crate::phases::bump(crate::phases::SRC_BYTES, src_len as u64);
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
            files: *const greenlight::plugin::PluginFileV1,
            files_len: usize,
            min_sdk: u32,
            facts: *const greenlight::plugin::PluginFactV1,
            facts_len: usize,
            enabled: *const u8,
            report: greenlight::plugin::ReportProjectFn,
            ctx: *mut std::ffi::c_void,
        ) {
            let e = __greenlight_get();
            crate::phases::bump(crate::phases::FINISH_PROJECT, 1);
            crate::phases::bump(crate::phases::PROJECT_FILES, files_len as u64);
            crate::phases::bump(crate::phases::PROJECT_FACTS, facts_len as u64);
            let (files, facts, enabled) = unsafe {
                (
                    if files_len == 0 || files.is_null() { &[] } else { std::slice::from_raw_parts(files, files_len) },
                    if facts_len == 0 || facts.is_null() { &[] } else { std::slice::from_raw_parts(facts, facts_len) },
                    if e.rule_count() == 0 || enabled.is_null() { &[] } else { std::slice::from_raw_parts(enabled, e.rule_count()) },
                )
            };
            e.__finish_project(files, min_sdk, facts, enabled, report, ctx);
        }

        #[no_mangle]
        pub extern "C" fn greenlight_plugin_v1() -> *const greenlight::plugin::PluginV1 {
            __greenlight_get().api()
        }

        #[no_mangle]
        pub extern "C" fn greenlight_plugin_v1_ext() -> *const greenlight::plugin::PluginExtV1 {
            crate::phases::extension(__greenlight_get().ext())
        }
    };
}
