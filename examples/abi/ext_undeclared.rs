//! A plugin written by hand whose `issue_caps` declares less than its typed hook does: `AbiProbe`
//! is served by the Kotlin pass only, `AbiTyped` by the typed pass, and `check_typed` reports
//! both. The host judges "needs types" from `CAP_TYPED`, so it must keep what the typed pass
//! reports for `AbiTyped` and drop what it reports for `AbiProbe`. `tests/plugin.rs` loads it.

#[allow(dead_code)] // each plugin of `examples/abi/` uses part of it
#[path = "common.rs"]
mod common;

use common::*;
use greenlight::plugin::{IssueCapsV1, PluginExtV1, PluginV1, QueryFn, ReportFn, RuleInfoV1, ABI, CAP_KOTLIN, CAP_TYPED, TREE_ABI};
use std::ffi::c_void;

static RULES2: [RuleInfoV1; 2] = [
    RuleInfoV1 { id: c"AbiProbe".as_ptr(), set: c"abi-probe".as_ptr(), severity: 1, default_active: 1 },
    RuleInfoV1 { id: c"AbiTyped".as_ptr(), set: c"abi-probe".as_ptr(), severity: 1, default_active: 1 },
];

static CAPS: [IssueCapsV1; 2] = [IssueCapsV1 { phases: CAP_KOTLIN, xml_kinds: 0 }, IssueCapsV1 { phases: CAP_TYPED, xml_kinds: 0 }];

static API: PluginV1 = PluginV1 { rule_count: 2, rules: &RULES2 as *const [RuleInfoV1; 2] as *const RuleInfoV1, ..plugin(ABI) };
static EXT: PluginExtV1 = PluginExtV1 {
    size: PluginExtV1::SIZE,
    rule_count: 2,
    origins: std::ptr::null(),
    syntactic: 1,
    typed: 1,
    xml_kinds: 0,
    check_typed: Some(check_typed),
    check_xml: None,
    tree_abi: TREE_ABI,
    wants_project: 0,
    check_kt_parsed: None,
    check_typed_parsed: None,
    check_xml_v2: None,
    finish_project: None,
    issue_caps: CAPS.as_ptr(),
    check_gradle_dependency: None,
    check_gradle_method_call: None,
};

extern "C" fn check_typed(_: *const u8, _: usize, _: *const u8, _: usize, _: *const u8, report: ReportFn, ctx: *mut c_void, _: QueryFn, _: *mut c_void) {
    // `AbiProbe` has no `CAP_TYPED`: this finding is the plugin's mistake, not a finding.
    let probe = "AbiProbe: check_typed ran.";
    report(ctx, 0, 0, 0, 0, probe.as_ptr(), probe.len());
    let typed = "AbiTyped: check_typed ran.";
    report(ctx, 1, 0, 0, 0, typed.as_ptr(), typed.len());
}

#[no_mangle]
pub extern "C" fn greenlight_plugin_v1() -> *const PluginV1 {
    &API
}

#[no_mangle]
pub extern "C" fn greenlight_plugin_v1_ext() -> *const PluginExtV1 {
    &EXT
}
