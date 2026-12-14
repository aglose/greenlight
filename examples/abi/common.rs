//! What the plugins of `examples/abi/` share: they are written against the C interface by hand,
//! not with `export_plugin!`, to be the builds of it that `export_plugin!` would never make (another
//! version, an older or newer extension). `tests/plugin.rs` loads each.
//!
//! One rule, `AbiProbe`, which reports the start of every Kotlin file its `check` is handed: a
//! finding says the host called it, its origin says what the host read of the extension. What the
//! host must never call aborts the process, so that calling it fails the test that loads it.

use greenlight::plugin::{GradleDependencyV1, GradleMethodCallV1, PluginFactV1, PluginFileV1, PluginV1, QueryFn, ReportFn, ReportProjectFn, RuleInfoV1, ABI};
use std::ffi::c_void;

pub static RULES: [RuleInfoV1; 1] = [RuleInfoV1 { id: c"AbiProbe".as_ptr(), set: c"abi-probe".as_ptr(), severity: 1, default_active: 1 }];

/// `AbiProbe` is a lint issue: what an extension's `origins` says, when the host reads it.
pub static LINT: [u8; 1] = [1];

/// The interface of version `abi`, with `check` reporting `AbiProbe`.
pub const fn plugin(abi: u32) -> PluginV1 {
    PluginV1 { abi, name: c"abi-probe".as_ptr(), version: c"1.0.0".as_ptr(), rule_count: 1, rules: &RULES as *const [RuleInfoV1; 1] as *const RuleInfoV1, configure, check }
}

/// The same, every function of it one the host must never call.
pub const fn never_called(abi: u32) -> PluginV1 {
    PluginV1 { configure: never_configure, check: never_check, ..plugin(abi) }
}

pub extern "C" fn configure(_yaml: *const u8, _len: usize) {}

pub extern "C" fn check(_path: *const u8, _path_len: usize, _src: *const u8, _src_len: usize, _script: u8, enabled: *const u8, report: ReportFn, ctx: *mut c_void) {
    // SAFETY: the host passes one byte per rule.
    if unsafe { *enabled } != 0 {
        let msg = "AbiProbe: check ran.";
        report(ctx, 0, 0, 0, 0, msg.as_ptr(), msg.len());
    }
}

pub fn never(what: &str) -> ! {
    eprintln!("abi-probe: the host called `{what}`, which it must not");
    std::process::abort()
}

pub extern "C" fn never_configure(_yaml: *const u8, _len: usize) {
    never("configure")
}

pub extern "C" fn never_check(_: *const u8, _: usize, _: *const u8, _: usize, _: u8, _: *const u8, _: ReportFn, _: *mut c_void) {
    never("check")
}

pub extern "C" fn never_check_typed(_: *const u8, _: usize, _: *const u8, _: usize, _: *const u8, _: ReportFn, _: *mut c_void, _: QueryFn, _: *mut c_void) {
    never("check_typed")
}

pub extern "C" fn never_check_xml(_: *const u8, _: usize, _: *const u8, _: usize, _: u32, _: *const u8, _: ReportFn, _: *mut c_void) {
    never("check_xml")
}

pub extern "C" fn never_finish_project(_: *const PluginFileV1, _: usize, _: u32, _: *const PluginFactV1, _: usize, _: *const u8, _: ReportProjectFn, _: *mut c_void) {
    never("finish_project")
}

pub extern "C" fn never_check_gradle_dependency(_: *const GradleDependencyV1, _: *const u8, _: ReportFn, _: *mut c_void) {
    never("check_gradle_dependency")
}

pub extern "C" fn never_check_gradle_method_call(_: *const GradleMethodCallV1, _: *const u8, _: ReportFn, _: *mut c_void) {
    never("check_gradle_method_call")
}

/// A version other than this greenlight's.
pub const OTHER_ABI: u32 = ABI + 1;
