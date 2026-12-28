//! Android lint's checks: one file per lint detector, named after it.
//!
//! A file whose `IMPLEMENTED` is false is a placeholder: its issues are known, with their ids,
//! categories and defaults, but nothing is reported yet.

use crate::rules::{LintCheck, Registry, RuleMeta};

pub mod composable;
#[allow(dead_code)]
pub(crate) mod dataflow;
pub(crate) mod gradle_library;
pub(crate) mod manifest_merger;
pub(crate) mod resource_scope;
pub(crate) mod smart_casts;
pub mod types;

// The checks: a `mod` line each here, and a line each in the list below, which registers them. The
// list's macro does not make the `mod` lines itself: to rustc, a macro call in any file declared that
// way (`format!`, `matches!`) is part of the list's, so one more check in it would have an
// incremental build recompile all of them.
pub mod accessibility;
pub mod accessibility_force_focus;
pub mod accessibility_scroll;
pub mod accessibility_window_state_changed;
pub mod accompanist_permissions;
pub mod actions_xml;
pub mod activity_icon_color;
pub mod add_javascript_interface;
pub mod alarm;
pub mod all_caps;
pub mod allow_all_hostname_verifier;
pub mod always_show_action;
pub mod android_auto;
pub mod android_tv;
pub mod androidx_activity_fragment;
pub mod androidx_annotation_experimental;
pub mod androidx_annotation_keep;
pub mod androidx_appcompat;
pub mod androidx_keep_plugin;
pub mod androidx_credentials;
pub mod androidx_lifecycle;
pub mod androidx_lifecycle_testing;
pub mod androidx_navigation;
pub mod androidx_navigation_compose;
pub mod androidx_protolayout;
pub mod androidx_recyclerview;
pub mod androidx_startup;
pub mod androidx_uiautomator;
pub mod androidx_webkit;
pub mod androidx_work;
pub mod annotation;
pub mod api;
pub mod app_bundle_locale_changes;
pub mod app_compat_custom_view;
pub mod app_compat_resource;
pub mod appcompat_method;
pub mod app_links_auto_verify;
pub mod app_links_valid;
pub mod array_init;
pub mod array_size;
pub mod assert;
pub mod autoboxing_state_value_property;
pub mod autofill;
pub mod bad_hostname_verifier;
pub mod battery;
pub mod bidirectional_text;
pub mod binary_checks;
pub mod binder_get_calling_in_main_thread;
pub mod bottom_app_bar;
pub mod build_list;
pub mod button;
pub mod byte_order_mark;
pub mod c2dm;
pub mod call_super;
pub mod canvas_size;
pub mod check_result;
pub mod child_count;
pub mod child_in_non_view_group;
pub mod chrome_os;
pub mod chrome_os_source;
pub mod cipher_get_instance;
pub mod cleanup;
pub mod clickable_view_accessibility;
pub mod coil;
pub mod comment;
pub mod communication_device;
pub mod compile_time_constant;
pub mod compose_animation;
pub mod compose_coroutine_creation;
pub mod compose_foundation;
pub mod compose_material;
pub mod compose_retain;
pub mod compose_runtime;
pub mod compose_saveable;
pub mod compose_stability;
pub mod compose_ui;
pub mod composable_flow_operator;
pub mod composable_state_flow_value;
pub mod constraint_layout;
pub mod constraintlayout_compose;
pub mod credential_manager_dependency;
pub mod credential_manager_digital_asset_link;
pub mod credential_manager_misuse;
pub mod credential_manager_sign_in_with_google;
pub mod custom_view;
pub mod cut_paste;
pub mod data_binding;
pub mod date_format;
pub mod default_encoding;
pub mod deleted_provider;
pub mod dependency_detector;
pub mod deprecated_since_api;
pub mod deprecation;
pub mod diff_util;
pub mod discouraged;
pub mod dos_line_ending;
pub mod duplicate_id;
pub mod duplicate_resource;
pub mod ellipsize_max_lines;
pub mod empty_super;
pub mod exif_interface;
pub mod exported_flag;
pub mod extra_text;
pub mod file_ends_with;
pub mod fine_location;
pub mod firebase_analytics;
pub mod firebase_messaging;
pub mod font;
pub mod foreground_service_permission;
pub mod foreground_service_types;
pub mod frequently_changing_value;
pub mod full_backup_content;
pub mod gesture_back_nav;
pub mod get_content_description_override;
pub mod glance_wear;
pub mod glance_wear_xml;
mod java_source;
pub mod gradle_context;
pub mod groovy_gradle;
pub mod invalid_package;
pub mod java_android;
pub mod java_interop;
pub mod java_lint_impl;
pub mod periodic_work;
pub mod truly_random;
pub mod gradle;
pub mod grid_layout;
pub mod guarded_by;
pub mod half_float;
pub mod handler;
pub mod hardcoded_debug_mode;
pub mod hardcoded_values;
pub mod hardware_id;
pub mod high_sensor_sampling_rate;
pub mod icon;
pub mod ignore_without_reason;
pub mod immutable;
pub mod implicit_uri_grant;
pub mod include;
pub mod indentation;
pub mod inefficient_weight;
pub mod instant_app;
pub mod intent;
pub mod intent_null_action;
pub mod internal_inset_resource;
pub mod interoperability;
pub mod invalid_ime_action_id;
pub mod invalid_notification_id;
pub mod iterator;
pub mod item_decorator;
pub mod java_performance;
pub mod javascript_interface;
pub mod job_scheduler;
pub mod keep_rule;
pub mod keyboard_navigation;
pub mod kotlin_nullness_annotation;
pub mod label_for;
pub mod layout_consistency;
pub mod layout_inflation;
pub mod leanback_wifi_usage;
pub mod leak;
pub mod lint_detector;
pub mod lint_impl;
pub mod locale;
pub mod locale_config;
pub mod locale_folder;
pub mod log;
pub mod manifest;
pub mod manifest_attribute;
pub mod manifest_permission_attribute;
pub mod manifest_resource;
pub mod manifest_typo;
pub mod media_browser_service_compat_version;
pub mod member_extension_conflict;
pub mod merge_marker;
pub mod merge_root_frame_layout;
pub mod missing_class;
pub mod missing_id;
pub mod missing_inflated_id;
pub mod missing_prefix;
pub mod missing_resources_properties;
pub mod monochrome_launcher_icon;
pub mod motion_layout;
pub mod motion_layout_id;
pub mod motion_scene;
pub mod mutable_collection_mutable_state;
pub mod namespace;
pub mod negative_margin;
pub mod nested_scrolling_widget;
pub mod network_security_config;
pub mod nfc_tech_list;
pub mod no_op;
pub mod non_constant_resource_id;
pub mod non_internationalized_sms;
pub mod notification_permission;
pub mod notification_trampoline;
pub mod object_animator;
pub mod obsolete_layout_params;
pub mod on_click;
pub mod opaque_unit_key;
pub mod open_for_testing;
pub mod overdraw;
pub mod override_concrete;
pub mod package_manager;
pub mod package_visibility;
pub mod page_alignment;
pub mod parcel;
pub mod pending_intent_mutable_flag;
pub mod pending_intent_mutable_implicit;
pub mod permission;
pub mod permission_error;
pub mod picture_in_picture;
pub mod plurals;
pub mod power_manager;
pub mod preference_activity;
pub mod private_api;
pub mod private_compute_core;
pub mod private_key;
pub mod private_resource;
pub mod produce_state;
pub mod proguard;
pub mod proguard_android_txt;
pub mod proguard_consumer_rules;
pub mod property_file;
pub mod provider_permission;
pub mod public_key_credential;
pub mod purpose_declaration;
pub mod px_usage;
pub mod r8_gradle_config;
pub mod range;
pub mod read_parcelable;
pub mod recycler_view;
pub mod register_receiver_flag;
pub mod registered;
pub mod relative_class_attribute;
pub mod relative_overlap;
pub mod remember_in_composition;
pub mod remote_compose;
pub mod remote_view;
pub mod required_attribute;
pub mod required_feature;
pub mod requires_feature;
pub mod resource_cycle;
pub mod resource_prefix;
pub mod resource_type;
pub mod restrict_to;
pub mod restrictions;
pub mod requires_window_sdk;
pub mod return_this;
pub mod rtl;
pub mod sam;
pub mod scoped_storage;
pub mod scroll_view_child;
pub mod sd_card;
pub mod sdk_int;
pub mod sdk_suppress;
pub mod secret;
pub mod secure_random;
pub mod security;
pub mod selected_photo_access;
pub mod service_cast;
pub mod set_java_script_enabled;
pub mod set_text_i18n;
pub mod shared_prefs;
pub mod shortcut_usage;
pub mod signature_or_system;
pub mod slices;
pub mod splash_screen;
pub mod sq_lite;
pub mod ssl_certificate_socket_factory;
pub mod start_destination;
pub mod state_list;
pub mod storage;
pub mod string_auth_leak;
pub mod string_casing;
pub mod string_escape;
pub mod string_format;
pub mod synthetic_accessor;
pub mod system_permissions;
pub mod text_concat;
pub mod text_field;
pub mod text_view;
pub mod thread;
pub mod thread_constraint;
pub mod thread_priority;
pub mod tile_provider;
pub mod tile_service_activity;
pub mod timber;
pub mod title;
pub mod toast;
pub mod too_many_views;
pub mod trace_section;
pub mod translation;
pub mod translucent_view;
pub mod trim;
pub mod typedef;
pub mod typo;
pub mod typography;
pub mod u_element_as_psi;
pub mod uncaught_exception_handler;
pub mod unremembered_state;
pub mod unsafe_broadcast_receiver;
pub mod unsafe_filename;
pub mod unsafe_implicit_intent;
pub mod unsafe_intent_launch;
pub mod unsafe_native_code;
pub mod unused_resource;
pub mod use_compound_drawable;
pub mod use_ktx;
pub mod useless_view;
pub mod utf8;
pub mod valid_fragment;
pub mod value_based_sync;
pub mod vector;
pub mod vector_drawable_compat;
pub mod vector_path;
pub mod view_binding_type;
pub mod view_constructor;
pub mod view_holder;
pub mod view_type;
pub mod wakelock;
pub mod watch_face_editor;
pub mod watch_face_for_android_x;
pub mod watch_face_format_declares_has_no_code;
pub mod watch_face_format_version;
pub mod wear_back_navigation;
pub mod wear_material_theme;
pub mod wear_password_input;
pub mod wear_recents;
pub mod wear_remote_material3;
pub mod wear_splash_screen;
pub mod wear_standalone_app;
pub mod wearable_configuration_action;
pub mod web_view;
pub mod web_view_client;
pub mod webview_api_availability;
pub mod work_manager;
pub mod wrong_call;
pub mod wrong_case;
pub mod wrong_comment_type;
pub mod wrong_constructor;
pub mod wrong_gradle_method;
pub mod wrong_id;
pub mod wrong_import;
pub mod wrong_location;
pub mod wrong_thread_interprocedural;
pub mod x509_trust_manager;

macro_rules! checks {
    ($($m:ident),* $(,)?) => {
        pub fn register(r: &mut Registry) {
            $(
                if $m::IMPLEMENTED {
                    r.checks.push(Box::new($m::Check::default()) as Box<dyn LintCheck>);
                }
            )*
        }

        /// Every lint issue greenlight knows of, and whether its check is implemented.
        pub fn known() -> Vec<(&'static RuleMeta, bool)> {
            let mut v = Vec::new();
            $(
                for m in $m::ISSUES {
                    v.push((*m, $m::IMPLEMENTED));
                }
            )*
            v
        }

        /// Each check: its module's name, its issues, and whether it is implemented.
        pub fn modules() -> Vec<(&'static str, &'static [&'static RuleMeta], bool)> {
            vec![$((stringify!($m), $m::ISSUES, $m::IMPLEMENTED)),*]
        }

        /// Issues greenlight knows it does not report, as (issue id, reason), from implemented checks.
        pub fn unported() -> Vec<(&'static str, &'static str)> {
            let mut v = Vec::new();
            $(
                if $m::IMPLEMENTED {
                    v.extend_from_slice($m::UNPORTED);
                }
            )*
            v
        }
    };
}

checks! {
    accessibility,
    accessibility_force_focus,
    accessibility_scroll,
    accessibility_window_state_changed,
    accompanist_permissions,
    actions_xml,
    activity_icon_color,
    add_javascript_interface,
    alarm,
    all_caps,
    allow_all_hostname_verifier,
    always_show_action,
    android_auto,
    android_tv,
    androidx_activity_fragment,
    androidx_annotation_experimental,
    androidx_annotation_keep,
    androidx_appcompat,
    androidx_keep_plugin,
    androidx_credentials,
    androidx_lifecycle,
    androidx_lifecycle_testing,
    androidx_navigation,
    androidx_navigation_compose,
    androidx_protolayout,
    androidx_recyclerview,
    androidx_startup,
    androidx_uiautomator,
    androidx_webkit,
    androidx_work,
    annotation,
    api,
    app_bundle_locale_changes,
    app_compat_custom_view,
    app_compat_resource,
    appcompat_method,
    app_links_auto_verify,
    app_links_valid,
    array_init,
    array_size,
    assert,
    autoboxing_state_value_property,
    autofill,
    bad_hostname_verifier,
    battery,
    bidirectional_text,
    binary_checks,
    binder_get_calling_in_main_thread,
    bottom_app_bar,
    build_list,
    button,
    byte_order_mark,
    c2dm,
    call_super,
    canvas_size,
    check_result,
    child_count,
    child_in_non_view_group,
    chrome_os,
    chrome_os_source,
    cipher_get_instance,
    cleanup,
    clickable_view_accessibility,
    coil,
    comment,
    communication_device,
    compile_time_constant,
    compose_animation,
    compose_coroutine_creation,
    compose_foundation,
    compose_material,
    compose_retain,
    compose_runtime,
    compose_saveable,
    compose_stability,
    compose_ui,
    composable_flow_operator,
    composable_state_flow_value,
    constraint_layout,
    constraintlayout_compose,
    credential_manager_dependency,
    credential_manager_digital_asset_link,
    credential_manager_misuse,
    credential_manager_sign_in_with_google,
    custom_view,
    cut_paste,
    data_binding,
    date_format,
    default_encoding,
    deleted_provider,
    deprecated_since_api,
    deprecation,
    diff_util,
    discouraged,
    dos_line_ending,
    duplicate_id,
    duplicate_resource,
    ellipsize_max_lines,
    empty_super,
    exif_interface,
    exported_flag,
    extra_text,
    file_ends_with,
    fine_location,
    firebase_analytics,
    firebase_messaging,
    font,
    foreground_service_permission,
    foreground_service_types,
    frequently_changing_value,
    full_backup_content,
    gesture_back_nav,
    get_content_description_override,
    glance_wear,
    glance_wear_xml,
    gradle_context,
    groovy_gradle,
    invalid_package,
    java_android,
    java_interop,
    java_lint_impl,
    periodic_work,
    truly_random,
    gradle,
    grid_layout,
    guarded_by,
    half_float,
    handler,
    hardcoded_debug_mode,
    hardcoded_values,
    hardware_id,
    high_sensor_sampling_rate,
    icon,
    ignore_without_reason,
    immutable,
    implicit_uri_grant,
    include,
    indentation,
    inefficient_weight,
    instant_app,
    intent,
    intent_null_action,
    internal_inset_resource,
    interoperability,
    invalid_ime_action_id,
    invalid_notification_id,
    iterator,
    item_decorator,
    java_performance,
    javascript_interface,
    job_scheduler,
    keep_rule,
    keyboard_navigation,
    kotlin_nullness_annotation,
    label_for,
    layout_consistency,
    layout_inflation,
    leanback_wifi_usage,
    leak,
    lint_detector,
    lint_impl,
    locale,
    locale_config,
    locale_folder,
    log,
    manifest,
    manifest_attribute,
    manifest_permission_attribute,
    manifest_resource,
    manifest_typo,
    media_browser_service_compat_version,
    member_extension_conflict,
    merge_marker,
    merge_root_frame_layout,
    missing_class,
    missing_id,
    missing_inflated_id,
    missing_prefix,
    missing_resources_properties,
    monochrome_launcher_icon,
    motion_layout,
    motion_layout_id,
    motion_scene,
    mutable_collection_mutable_state,
    namespace,
    negative_margin,
    nested_scrolling_widget,
    network_security_config,
    nfc_tech_list,
    no_op,
    non_constant_resource_id,
    non_internationalized_sms,
    notification_permission,
    notification_trampoline,
    object_animator,
    obsolete_layout_params,
    on_click,
    opaque_unit_key,
    open_for_testing,
    overdraw,
    override_concrete,
    package_manager,
    package_visibility,
    page_alignment,
    parcel,
    pending_intent_mutable_flag,
    pending_intent_mutable_implicit,
    permission,
    permission_error,
    picture_in_picture,
    plurals,
    power_manager,
    preference_activity,
    private_api,
    private_compute_core,
    private_key,
    private_resource,
    produce_state,
    proguard,
    proguard_android_txt,
    proguard_consumer_rules,
    property_file,
    provider_permission,
    public_key_credential,
    purpose_declaration,
    px_usage,
    r8_gradle_config,
    range,
    read_parcelable,
    recycler_view,
    register_receiver_flag,
    registered,
    relative_class_attribute,
    relative_overlap,
    remember_in_composition,
    remote_compose,
    remote_view,
    required_attribute,
    required_feature,
    requires_feature,
    resource_cycle,
    resource_prefix,
    resource_type,
    restrict_to,
    restrictions,
    requires_window_sdk,
    return_this,
    rtl,
    sam,
    scoped_storage,
    scroll_view_child,
    sd_card,
    sdk_int,
    sdk_suppress,
    secret,
    secure_random,
    security,
    selected_photo_access,
    service_cast,
    set_java_script_enabled,
    set_text_i18n,
    shared_prefs,
    shortcut_usage,
    signature_or_system,
    slices,
    splash_screen,
    sq_lite,
    ssl_certificate_socket_factory,
    start_destination,
    state_list,
    storage,
    string_auth_leak,
    string_casing,
    string_escape,
    string_format,
    synthetic_accessor,
    system_permissions,
    text_concat,
    text_field,
    text_view,
    thread,
    thread_constraint,
    thread_priority,
    tile_provider,
    tile_service_activity,
    timber,
    title,
    toast,
    too_many_views,
    trace_section,
    translation,
    translucent_view,
    trim,
    typedef,
    typo,
    typography,
    u_element_as_psi,
    uncaught_exception_handler,
    unremembered_state,
    unsafe_broadcast_receiver,
    unsafe_filename,
    unsafe_implicit_intent,
    unsafe_intent_launch,
    unsafe_native_code,
    unused_resource,
    use_compound_drawable,
    use_ktx,
    useless_view,
    utf8,
    valid_fragment,
    value_based_sync,
    vector,
    vector_drawable_compat,
    vector_path,
    view_binding_type,
    view_constructor,
    view_holder,
    view_type,
    wakelock,
    watch_face_editor,
    watch_face_for_android_x,
    watch_face_format_declares_has_no_code,
    watch_face_format_version,
    wear_back_navigation,
    wear_material_theme,
    wear_password_input,
    wear_recents,
    wear_remote_material3,
    wear_splash_screen,
    wear_standalone_app,
    wearable_configuration_action,
    web_view,
    web_view_client,
    webview_api_availability,
    work_manager,
    wrong_call,
    wrong_case,
    wrong_comment_type,
    wrong_constructor,
    wrong_gradle_method,
    wrong_id,
    wrong_import,
    wrong_location,
    wrong_thread_interprocedural,
    x509_trust_manager,
}
