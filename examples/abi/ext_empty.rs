//! A plugin whose extension says it has no fields (`size` 0). greenlight must run it as a plugin
//! without the extension, reading nothing past `size`: `AbiProbe` a custom rule, `check` called,
//! no typed or XML hooks, whatever the rest of the struct says. `tests/plugin.rs` loads it.

#[allow(dead_code)] // each plugin of `examples/abi/` uses part of it
#[path = "common.rs"]
mod common;

use common::*;
use greenlight::plugin::{IssueCapsV1, PluginExtV1, PluginV1, ABI};

static API: PluginV1 = plugin(ABI);
/// `AbiProbe` served by no phase: were it read, `check` would never be called.
static NO_PHASES: [IssueCapsV1; 1] = [IssueCapsV1 { phases: 0, xml_kinds: 0 }];
// Everything after `size` the opposite of running as a plugin without the extension.
static EXT: PluginExtV1 = PluginExtV1 {
    size: 0,
    rule_count: 1,
    origins: LINT.as_ptr(),
    syntactic: 0,
    typed: 1,
    xml_kinds: u32::MAX,
    check_typed: Some(never_check_typed),
    check_xml: Some(never_check_xml),
    tree_abi: greenlight::plugin::TREE_ABI,
    wants_project: 1,
    check_kt_parsed: None,
    check_typed_parsed: None,
    check_xml_v2: None,
    finish_project: None,
    issue_caps: NO_PHASES.as_ptr(),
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
