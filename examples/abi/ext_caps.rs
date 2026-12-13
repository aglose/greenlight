//! A plugin written by hand (as a C author would) that says, per rule, which phases serve it
//! (`PluginExtV1::issue_caps`): `AbiProbe` the Kotlin pass, `AbiLayout` layouts and a project hook,
//! `AbiTyped` the typed pass, `AbiGradle` the dependency declarations of build scripts,
//! `AbiGradleCall` the calls of their dependency blocks. The plugin as a whole has all of them, so a host that read only the
//! plugin-wide flags would call every hook whenever any rule is on. With only `AbiProbe` on,
//! greenlight must call `check` and nothing else: every other hook aborts. `tests/plugin.rs` loads it.

#[allow(dead_code)] // each plugin of `examples/abi/` uses part of it
#[path = "common.rs"]
mod common;

use common::*;
use greenlight::plugin::{IssueCapsV1, PluginExtV1, PluginV1, RuleInfoV1, ABI, CAP_GRADLE, CAP_GRADLE_CALLS, CAP_KOTLIN, CAP_PROJECT, CAP_TYPED, TREE_ABI};

static RULES5: [RuleInfoV1; 5] = [
    RuleInfoV1 { id: c"AbiProbe".as_ptr(), set: c"abi-probe".as_ptr(), severity: 1, default_active: 1 },
    RuleInfoV1 { id: c"AbiLayout".as_ptr(), set: c"abi-probe".as_ptr(), severity: 1, default_active: 1 },
    RuleInfoV1 { id: c"AbiTyped".as_ptr(), set: c"abi-probe".as_ptr(), severity: 1, default_active: 1 },
    RuleInfoV1 { id: c"AbiGradle".as_ptr(), set: c"abi-probe".as_ptr(), severity: 1, default_active: 1 },
    RuleInfoV1 { id: c"AbiGradleCall".as_ptr(), set: c"abi-probe".as_ptr(), severity: 1, default_active: 1 },
];

/// Layouts: bit `1 << XmlKind::Layout`.
const LAYOUT: u32 = 1 << greenlight::rules::XmlKind::Layout as u32;

static CAPS: [IssueCapsV1; 5] = [
    IssueCapsV1 { phases: CAP_KOTLIN, xml_kinds: 0 },
    IssueCapsV1 { phases: CAP_PROJECT, xml_kinds: LAYOUT },
    IssueCapsV1 { phases: CAP_TYPED, xml_kinds: 0 },
    IssueCapsV1 { phases: CAP_GRADLE, xml_kinds: 0 },
    IssueCapsV1 { phases: CAP_GRADLE_CALLS, xml_kinds: 0 },
];

static API: PluginV1 = PluginV1 { rule_count: 5, rules: &RULES5 as *const [RuleInfoV1; 5] as *const RuleInfoV1, ..plugin(ABI) };
static EXT: PluginExtV1 = PluginExtV1 {
    size: PluginExtV1::SIZE,
    rule_count: 5,
    origins: std::ptr::null(),
    syntactic: 1,
    typed: 1,
    xml_kinds: LAYOUT,
    check_typed: Some(never_check_typed),
    check_xml: Some(never_check_xml),
    tree_abi: TREE_ABI,
    wants_project: 1,
    check_kt_parsed: None,
    check_typed_parsed: None,
    check_xml_v2: None,
    finish_project: Some(never_finish_project),
    issue_caps: CAPS.as_ptr(),
    check_gradle_dependency: Some(never_check_gradle_dependency),
    check_gradle_method_call: Some(never_check_gradle_method_call),
};

#[no_mangle]
pub extern "C" fn greenlight_plugin_v1() -> *const PluginV1 {
    &API
}

#[no_mangle]
pub extern "C" fn greenlight_plugin_v1_ext() -> *const PluginExtV1 {
    &EXT
}
