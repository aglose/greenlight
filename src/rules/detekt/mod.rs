//! detekt's rules: one file each, named after the rule.
//!
//! This list is generated from detekt's own rule inventory (every rule that runs without type
//! resolution). A file whose `IMPLEMENTED` is false is a placeholder: the rule is known, with its
//! id, rule set and defaults, but reports nothing yet.

use crate::rules::{KtRule, Registry, RuleMeta};

pub mod call_args;
pub mod compose_common;
pub mod compose_read_only;
pub mod ktlint_wrapper;

// The rules: a `mod` line each here, and a line each in the list below, which registers them. The
// list's macro does not make the `mod` lines itself: to rustc, a macro call in any file declared that
// way (`format!`, `matches!`) is part of the list's, so one more rule in it would have an
// incremental build recompile all of them.
pub mod absent_or_wrong_file_license;
pub mod abstract_class_can_be_concrete_class;
pub mod abstract_class_can_be_interface;
pub mod also_could_be_apply;
pub mod avoid_dollar_literal_interpolation;
pub mod avoid_referential_equality;
pub mod boolean_property_naming;
pub mod braces_on_if_statements;
pub mod braces_on_when_statements;
pub mod can_be_non_nullable;
pub mod cascading_call_wrapping;
pub mod char_array_to_string_call;
pub mod cast_nullable_to_non_nullable_type;
pub mod cast_to_nullable_type;
pub mod class_naming;
pub mod class_ordering;
pub mod cognitive_complex_method;
pub mod collapse_annotation_use_site_targets;
pub mod collapsible_if_statements;
pub mod complex_condition;
pub mod complex_interface;
pub mod deprecation;
pub mod compose_composable_annotation_naming;
pub mod compose_composable_naming;
pub mod compose_composable_nesting_depth;
pub mod compose_composable_param_order;
pub mod compose_composition_local_allowlist;
pub mod compose_composition_local_naming;
pub mod compose_condition_hoist;
pub mod compose_content_emitter_returning_values;
pub mod compose_content_slot_reused;
pub mod compose_content_trailing_lambda;
pub mod compose_defaults_visibility;
pub mod compose_invalid_read_only_composable;
pub mod compose_lambda_parameter_event_trailing;
pub mod compose_lambda_parameter_in_restartable_effect;
pub mod compose_material2;
pub mod compose_missing_non_restartable_composable;
pub mod compose_missing_read_only_composable;
pub mod compose_modifier_clickable_order;
pub mod compose_modifier_composed;
pub mod compose_modifier_missing;
pub mod compose_modifier_naming;
pub mod compose_modifier_not_used_at_root;
pub mod compose_modifier_reused;
pub mod compose_modifier_should_be_forwarded_to_every_branch;
pub mod compose_modifier_without_default;
pub mod compose_multiple_emitters;
pub mod compose_mutable_params;
pub mod compose_mutable_state_autoboxing;
pub mod compose_mutable_state_param;
pub mod compose_parameter_naming;
pub mod compose_preview_annotation_naming;
pub mod compose_preview_naming;
pub mod compose_preview_public;
pub mod compose_remember_content_missing;
pub mod compose_remember_missing;
pub mod compose_stale_remember_updated_state_in_remember;
pub mod compose_state_param;
pub mod compose_unnecessary_composable;
pub mod compose_unnecessary_launched_effect;
pub mod compose_unstable_collections;
pub mod compose_vars_without_state_backing;
pub mod compose_view_model_forwarding;
pub mod compose_view_model_injection;
pub mod constructor_parameter_naming;
pub mod coroutine_launched_in_test_without_run_test;
pub mod could_be_sequence;
pub mod cyclomatic_complex_method;
pub mod data_class_contains_functions;
pub mod data_class_should_be_immutable;
pub mod deprecated_block_tag;
pub mod destructuring_declaration_with_too_many_entries;
pub mod documentation_over_private_function;
pub mod documentation_over_private_property;
pub mod dont_downcast_collection_types;
pub mod double_mutability_for_collection;
pub mod double_negative_expression;
pub mod double_negative_lambda;
pub mod else_case_instead_of_exhaustive_when;
pub mod empty_catch_block;
pub mod empty_class_block;
pub mod empty_default_constructor;
pub mod empty_do_while_block;
pub mod empty_else_block;
pub mod empty_finally_block;
pub mod empty_for_block;
pub mod empty_function_block;
pub mod empty_if_block;
pub mod empty_init_block;
pub mod empty_kotlin_file;
pub mod empty_secondary_constructor;
pub mod empty_try_block;
pub mod empty_when_block;
pub mod empty_while_block;
pub mod end_of_sentence_format;
pub mod enum_naming;
pub mod equals_always_returns_true_or_false;
pub mod equals_null_call;
pub mod equals_on_signature_line;
pub mod equals_with_hash_code_exist;
pub mod equals_with_hash_code_use_same_fields;
pub mod error_usage_with_throwable;
pub mod exception_raised_in_unexpected_location;
pub mod exit_outside_main;
pub mod explicit_collection_element_access_method;
pub mod explicit_garbage_collection_call;
pub mod explicit_it_lambda_multiple_parameters;
pub mod explicit_it_lambda_parameter;
pub mod expression_body_syntax;
pub mod for_each_on_range;
pub mod forbidden_annotation;
pub mod forbidden_class_name;
pub mod forbidden_comment;
pub mod forbidden_import;
pub mod forbidden_method_call;
pub mod forbidden_named_param;
pub mod forbidden_opt_in;
pub mod forbidden_superclass;
pub mod forbidden_suppress;
pub mod forbidden_void;
pub mod function_name_max_length;
pub mod function_name_min_length;
pub mod function_naming;
pub mod function_only_returning_constant;
pub mod function_parameter_naming;
pub mod global_coroutine_usage;
pub mod has_platform_type;
pub mod ignored_java_default_method;
pub mod ignored_return_value;
pub mod implicit_default_locale;
pub mod implicit_unit_return_type;
pub mod inject_dispatcher;
pub mod instance_of_check_for_exception;
pub mod invalid_package_declaration;
pub mod invalid_range;
pub mod iterator_has_next_calls_next_method;
pub mod iterator_not_throwing_no_such_element_exception;
pub mod k_doc_references_non_public_property;
pub mod labeled_expression;
pub mod lambda_parameter_naming;
pub mod large_class;
pub mod lateinit_usage;
pub mod long_method;
pub mod long_parameter_list;
pub mod loop_with_too_many_jump_statements;
pub mod magic_number;
pub mod mandatory_braces_loops;
pub mod map_get_with_not_null_assertion_operator;
pub mod matching_declaration_name;
pub mod max_chained_calls_on_same_line;
pub mod max_line_length;
pub mod may_be_constant;
pub mod member_name_equals_class_name;
pub mod method_overloading;
pub mod missing_package_declaration;
pub mod missing_stack_trace_recoverable;
pub mod missing_super_call;
pub mod missing_use_call;
pub mod modifier_order;
pub mod multiline_lambda_it_parameter;
pub mod multiline_raw_string_indentation;
pub mod named_arguments;
pub mod nested_block_depth;
pub mod nested_classes_visibility;
pub mod nested_scope_functions;
pub mod new_line_at_end_of_file;
pub mod no_name_shadowing;
pub mod no_tabs;
pub mod non_boolean_property_prefixed_with_is;
pub mod not_implemented_declaration;
pub mod null_check_on_mutable_property;
pub mod nullable_boolean_check;
pub mod nullable_to_string_call;
pub mod object_extends_throwable;
pub mod object_literal_to_lambda;
pub mod object_property_naming;
pub mod one_top_level_class_or_object_per_file;
pub mod optional_abstract_keyword;
pub mod optional_unit;
pub mod outdated_documentation;
pub mod package_naming;
pub mod print_stack_trace;
pub mod property_used_before_declaration;
pub mod protected_member_in_final_class;
pub mod range_until_instead_of_range_to;
pub mod redundant_constructor_keyword;
pub mod redundant_explicit_type;
pub mod redundant_higher_order_map_usage;
pub mod redundant_suspend_modifier;
pub mod redundant_visibility_modifier;
pub mod replace_safe_call_chain_with_run;
pub mod rethrow_caught_exception;
pub mod return_count;
pub mod return_from_finally;
pub mod safe_cast;
pub mod serial_version_u_i_d_in_serializable_class;
pub mod sleep_instead_of_delay;
pub mod spacing_after_package_and_imports;
pub mod spread_operator;
pub mod string_literal_duplication;
pub mod string_should_be_raw_string;
pub mod suspend_fun_in_finally_section;
pub mod suspend_fun_swallowed_cancellation;
pub mod suspend_fun_with_coroutine_scope_receiver;
pub mod suspend_fun_with_flow_return_type;
pub mod swallowed_exception;
pub mod throwing_exception_from_finally;
pub mod throwing_exception_in_main;
pub mod throwing_exceptions_without_message_or_cause;
pub mod throwing_new_instance_of_same_exception;
pub mod throws_count;
pub mod too_generic_exception_caught;
pub mod too_generic_exception_thrown;
pub mod too_many_functions;
pub mod top_level_property_naming;
pub mod trailing_whitespace;
pub mod trim_multiline_raw_string;
pub mod unnecessary_not_null_check;
pub mod unnecessary_not_null_operator;
pub mod unnecessary_safe_call;
pub mod unreachable_catch_block;
pub mod unreachable_code;
pub mod unsafe_call_on_nullable_type;
pub mod unsafe_cast;
pub mod useless_call_on_not_null;
pub mod unused_parameter;
pub mod array_primitive;
pub mod var_could_be_val;
pub mod unused_unary_operator;
pub mod unused_variable;
pub mod unused_private_property;
pub mod unused_private_function;
pub mod unconditional_jump_statement_in_loop;
pub mod underscores_in_numeric_literals;
pub mod undocumented_public_class;
pub mod undocumented_public_function;
pub mod undocumented_public_property;
pub mod unnamed_parameter_use;
pub mod unnecessary_any;
pub mod unnecessary_apply;
pub mod unnecessary_backticks;
pub mod unnecessary_braces_around_trailing_lambda;
pub mod unnecessary_chained_safe_call;
pub mod unnecessary_companion_object_access;
pub mod unnecessary_filter;
pub mod unnecessary_fully_qualified_name;
pub mod unnecessary_inheritance;
pub mod unnecessary_init_on_array;
pub mod unnecessary_inner_class;
pub mod unnecessary_let;
pub mod unnecessary_parentheses;
pub mod unnecessary_part_of_binary_expression;
pub mod unnecessary_reversed;
pub mod unnecessary_subjectless_when;
pub mod unnecessary_temporary_instantiation;
pub mod unnecessary_type_casting;
pub mod unused_private_class;
pub mod unused_import;
pub mod use_any_or_none_instead_of_find;
pub mod use_array_literals_in_annotations;
pub mod use_check_not_null;
pub mod use_check_or_error;
pub mod use_data_class;
pub mod use_empty_counterpart;
pub mod use_if_empty_or_if_blank;
pub mod use_if_instead_of_when;
pub mod use_is_null_or_empty;
pub mod use_let;
pub mod use_or_empty;
pub mod use_require;
pub mod use_require_not_null;
pub mod use_sum_of_instead_of_flat_map_size;
pub mod useless_postfix_expression;
pub mod utility_class_with_public_constructor;
pub mod variable_max_length;
pub mod variable_min_length;
pub mod variable_naming;
pub mod wildcard_import;
pub mod wrong_equals_type_parameter;

macro_rules! rules {
    ($($m:ident),* $(,)?) => {
        pub fn register(r: &mut Registry) {
            $(
                if $m::IMPLEMENTED {
                    r.kt.push(Box::new($m::Rule::default()) as Box<dyn KtRule>);
                }
            )*
            ktlint_wrapper::register(r);
        }

        /// Every detekt rule greenlight knows of, and whether it is implemented.
        pub fn known() -> Vec<(&'static RuleMeta, bool)> {
            let mut v = vec![$((&$m::META, $m::IMPLEMENTED)),*];
            v.extend(ktlint_wrapper::known());
            v
        }
    };
}

rules! {
    absent_or_wrong_file_license,
    abstract_class_can_be_concrete_class,
    abstract_class_can_be_interface,
    also_could_be_apply,
    avoid_dollar_literal_interpolation,
    avoid_referential_equality,
    boolean_property_naming,
    braces_on_if_statements,
    braces_on_when_statements,
    can_be_non_nullable,
    cascading_call_wrapping,
    char_array_to_string_call,
    cast_nullable_to_non_nullable_type,
    cast_to_nullable_type,
    class_naming,
    class_ordering,
    cognitive_complex_method,
    collapse_annotation_use_site_targets,
    collapsible_if_statements,
    complex_condition,
    complex_interface,
    deprecation,
    compose_composable_annotation_naming,
    compose_composable_naming,
    compose_composable_nesting_depth,
    compose_composable_param_order,
    compose_composition_local_allowlist,
    compose_composition_local_naming,
    compose_condition_hoist,
    compose_content_emitter_returning_values,
    compose_content_slot_reused,
    compose_content_trailing_lambda,
    compose_defaults_visibility,
    compose_invalid_read_only_composable,
    compose_lambda_parameter_event_trailing,
    compose_lambda_parameter_in_restartable_effect,
    compose_material2,
    compose_missing_non_restartable_composable,
    compose_missing_read_only_composable,
    compose_modifier_clickable_order,
    compose_modifier_composed,
    compose_modifier_missing,
    compose_modifier_naming,
    compose_modifier_not_used_at_root,
    compose_modifier_reused,
    compose_modifier_should_be_forwarded_to_every_branch,
    compose_modifier_without_default,
    compose_multiple_emitters,
    compose_mutable_params,
    compose_mutable_state_autoboxing,
    compose_mutable_state_param,
    compose_parameter_naming,
    compose_preview_annotation_naming,
    compose_preview_naming,
    compose_preview_public,
    compose_remember_content_missing,
    compose_remember_missing,
    compose_stale_remember_updated_state_in_remember,
    compose_state_param,
    compose_unnecessary_composable,
    compose_unnecessary_launched_effect,
    compose_unstable_collections,
    compose_vars_without_state_backing,
    compose_view_model_forwarding,
    compose_view_model_injection,
    constructor_parameter_naming,
    coroutine_launched_in_test_without_run_test,
    could_be_sequence,
    cyclomatic_complex_method,
    data_class_contains_functions,
    data_class_should_be_immutable,
    deprecated_block_tag,
    destructuring_declaration_with_too_many_entries,
    documentation_over_private_function,
    documentation_over_private_property,
    dont_downcast_collection_types,
    double_mutability_for_collection,
    double_negative_expression,
    double_negative_lambda,
    else_case_instead_of_exhaustive_when,
    empty_catch_block,
    empty_class_block,
    empty_default_constructor,
    empty_do_while_block,
    empty_else_block,
    empty_finally_block,
    empty_for_block,
    empty_function_block,
    empty_if_block,
    empty_init_block,
    empty_kotlin_file,
    empty_secondary_constructor,
    empty_try_block,
    empty_when_block,
    empty_while_block,
    end_of_sentence_format,
    enum_naming,
    equals_always_returns_true_or_false,
    equals_null_call,
    equals_on_signature_line,
    equals_with_hash_code_exist,
    equals_with_hash_code_use_same_fields,
    error_usage_with_throwable,
    exception_raised_in_unexpected_location,
    exit_outside_main,
    explicit_collection_element_access_method,
    explicit_garbage_collection_call,
    explicit_it_lambda_multiple_parameters,
    explicit_it_lambda_parameter,
    expression_body_syntax,
    for_each_on_range,
    forbidden_annotation,
    forbidden_class_name,
    forbidden_comment,
    forbidden_import,
    forbidden_method_call,
    forbidden_named_param,
    forbidden_opt_in,
    forbidden_superclass,
    forbidden_suppress,
    forbidden_void,
    function_name_max_length,
    function_name_min_length,
    function_naming,
    function_only_returning_constant,
    function_parameter_naming,
    global_coroutine_usage,
    has_platform_type,
    ignored_java_default_method,
    ignored_return_value,
    implicit_default_locale,
    implicit_unit_return_type,
    inject_dispatcher,
    instance_of_check_for_exception,
    invalid_package_declaration,
    invalid_range,
    iterator_has_next_calls_next_method,
    iterator_not_throwing_no_such_element_exception,
    k_doc_references_non_public_property,
    labeled_expression,
    lambda_parameter_naming,
    large_class,
    lateinit_usage,
    long_method,
    long_parameter_list,
    loop_with_too_many_jump_statements,
    magic_number,
    mandatory_braces_loops,
    map_get_with_not_null_assertion_operator,
    matching_declaration_name,
    max_chained_calls_on_same_line,
    max_line_length,
    may_be_constant,
    member_name_equals_class_name,
    method_overloading,
    missing_package_declaration,
    missing_stack_trace_recoverable,
    missing_super_call,
    missing_use_call,
    modifier_order,
    multiline_lambda_it_parameter,
    multiline_raw_string_indentation,
    named_arguments,
    nested_block_depth,
    nested_classes_visibility,
    nested_scope_functions,
    new_line_at_end_of_file,
    no_name_shadowing,
    no_tabs,
    non_boolean_property_prefixed_with_is,
    not_implemented_declaration,
    null_check_on_mutable_property,
    nullable_boolean_check,
    nullable_to_string_call,
    object_extends_throwable,
    object_literal_to_lambda,
    object_property_naming,
    one_top_level_class_or_object_per_file,
    optional_abstract_keyword,
    optional_unit,
    outdated_documentation,
    package_naming,
    print_stack_trace,
    property_used_before_declaration,
    protected_member_in_final_class,
    range_until_instead_of_range_to,
    redundant_constructor_keyword,
    redundant_explicit_type,
    redundant_higher_order_map_usage,
    redundant_suspend_modifier,
    redundant_visibility_modifier,
    replace_safe_call_chain_with_run,
    rethrow_caught_exception,
    return_count,
    return_from_finally,
    safe_cast,
    serial_version_u_i_d_in_serializable_class,
    sleep_instead_of_delay,
    spacing_after_package_and_imports,
    spread_operator,
    string_literal_duplication,
    string_should_be_raw_string,
    suspend_fun_in_finally_section,
    suspend_fun_swallowed_cancellation,
    suspend_fun_with_coroutine_scope_receiver,
    suspend_fun_with_flow_return_type,
    swallowed_exception,
    throwing_exception_from_finally,
    throwing_exception_in_main,
    throwing_exceptions_without_message_or_cause,
    throwing_new_instance_of_same_exception,
    throws_count,
    too_generic_exception_caught,
    too_generic_exception_thrown,
    too_many_functions,
    top_level_property_naming,
    trailing_whitespace,
    trim_multiline_raw_string,
    unnecessary_not_null_check,
    unnecessary_not_null_operator,
    unnecessary_safe_call,
    unreachable_catch_block,
    unreachable_code,
    unsafe_call_on_nullable_type,
    unsafe_cast,
    useless_call_on_not_null,
    unused_parameter,
    array_primitive,
    var_could_be_val,
    unused_unary_operator,
    unused_variable,
    unused_private_property,
    unused_private_function,
    unconditional_jump_statement_in_loop,
    underscores_in_numeric_literals,
    undocumented_public_class,
    undocumented_public_function,
    undocumented_public_property,
    unnamed_parameter_use,
    unnecessary_any,
    unnecessary_apply,
    unnecessary_backticks,
    unnecessary_braces_around_trailing_lambda,
    unnecessary_chained_safe_call,
    unnecessary_companion_object_access,
    unnecessary_filter,
    unnecessary_fully_qualified_name,
    unnecessary_inheritance,
    unnecessary_init_on_array,
    unnecessary_inner_class,
    unnecessary_let,
    unnecessary_parentheses,
    unnecessary_part_of_binary_expression,
    unnecessary_reversed,
    unnecessary_subjectless_when,
    unnecessary_temporary_instantiation,
    unnecessary_type_casting,
    unused_private_class,
    unused_import,
    use_any_or_none_instead_of_find,
    use_array_literals_in_annotations,
    use_check_not_null,
    use_check_or_error,
    use_data_class,
    use_empty_counterpart,
    use_if_empty_or_if_blank,
    use_if_instead_of_when,
    use_is_null_or_empty,
    use_let,
    use_or_empty,
    use_require,
    use_require_not_null,
    use_sum_of_instead_of_flat_map_size,
    useless_postfix_expression,
    utility_class_with_public_constructor,
    variable_max_length,
    variable_min_length,
    variable_naming,
    wildcard_import,
    wrong_equals_type_parameter,
}
