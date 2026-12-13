//! A plugin built against a newer extension than this greenlight's: its `PluginExtV1` has fields
//! after the ones this greenlight knows, and asks for a kind of XML file it does not know, and its
//! rule's `issue_caps` has a phase and a kind of XML file it does not know. greenlight must read the
//! fields and bits it knows (`AbiProbe` is a lint issue, `check` runs, no typed hooks) and nothing
//! else: every hook it must not call aborts. `tests/plugin.rs` loads it.

#[allow(dead_code)] // each plugin of `examples/abi/` uses part of it
#[path = "common.rs"]
mod common;

use common::*;
use greenlight::plugin::{IssueCapsV1, PluginExtV1, PluginV1, ABI, CAP_KOTLIN};

/// `PluginExtV1` as a later build might have it: the same fields, then more.
#[repr(C)]
pub struct ExtNewer {
    v1: PluginExtV1,
    later_flags: u64,
    later_hook: extern "C" fn(),
}

extern "C" fn later_hook() {
    never("a field this greenlight does not know")
}

static API: PluginV1 = plugin(ABI);
/// `AbiProbe`: Kotlin, and a phase and a kind of XML file of a later greenlight.
static CAPS: [IssueCapsV1; 1] = [IssueCapsV1 { phases: CAP_KOTLIN | 1 << 30, xml_kinds: 1 << 31 }];
static EXT: ExtNewer = ExtNewer {
    v1: PluginExtV1 {
        // The end of its last field, as `PluginExtV1::SIZE` is of this greenlight's.
        size: (std::mem::offset_of!(ExtNewer, later_hook) + size_of::<extern "C" fn()>()) as u32,
        rule_count: 1,
        origins: LINT.as_ptr(),
        syntactic: 1,
        typed: 0,
        // Only a kind of XML file that this greenlight does not know.
        xml_kinds: 1 << 31,
        check_typed: Some(never_check_typed),
        check_xml: Some(never_check_xml),
        tree_abi: 0,
        wants_project: 0,
        check_kt_parsed: None,
        check_typed_parsed: None,
        check_xml_v2: None,
        finish_project: None,
        issue_caps: CAPS.as_ptr(),
        // Hooks this greenlight knows, which serve no rule of the plugin: never called.
        check_gradle_dependency: Some(never_check_gradle_dependency),
        check_gradle_method_call: Some(never_check_gradle_method_call),
    },
    later_flags: u64::MAX,
    later_hook,
};

#[no_mangle]
pub extern "C" fn greenlight_plugin_v1() -> *const PluginV1 {
    &API
}

#[no_mangle]
pub extern "C" fn greenlight_plugin_v1_ext() -> *const PluginExtV1 {
    &EXT as *const ExtNewer as *const PluginExtV1
}
