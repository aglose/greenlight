//! greenlight's own rules: checks no upstream tool has (`Origin::Greenlight`).
//!
//! They come in four sets (`SETS`) and are all off unless `greenlight.toml` turns a set or a rule
//! on (`[greenlight.<set>] enabled = true`, `[greenlight.<set>.<Id>] enabled = true`). A
//! heuristic rule (`Remedy::heuristic`) reports a likely problem rather than a certain one: it is
//! `Severity::Info` and runs only when named (its own table, or `--only`), even with its set on.
//!
//! A rule is a `LintCheck` with one issue, in one file under `own/<set>/`, named in the list at
//! the end of this file. Besides `META` and `Check` the file has a `REMEDY`: what is wrong, why,
//! how to fix it, an example before and after, and whether `greenlight fix --greenlight` applies
//! the edit the rule offers (`Sink::fix`). `docs/OWN-RULES.md` is the guide;
//! `algorithms/mapped_null_filtering.rs` is the rule to copy.
//!
//! What a rule asks of the types is in `ask` (every answer is yes, no or unknown, and a rule
//! reports only on a certain yes); the edits it offers are built with `edit`.

use crate::rules::{LintCheck, Registry, RuleMeta, Severity};

pub mod ask;
pub mod edit;
pub mod pairs;
pub mod prelude;
pub mod pure;
pub mod stability;

/// The sets, in the order `rules` lists them. A set's Rust module is its name with `_` for `-`.
pub const SETS: &[&str] = &["leaks", "collections", "algorithms", "compose-performance"];

/// What a rule tells a person or an agent about its findings, beside the message: shown by
/// `explain`, `rules --json`, and (for `how_to_fix`) each finding of the JSON report.
pub struct Remedy {
    /// One line: what is wrong (SARIF's `shortDescription`).
    pub summary: &'static str,
    /// Why it matters: what it costs, leaks or recomposes (SARIF's `fullDescription`).
    pub rationale: &'static str,
    /// What to do, as an instruction one can follow without reading the rule.
    pub how_to_fix: &'static str,
    /// Minimal Kotlin that triggers the rule (at least once), and the same code fixed, which must
    /// not. For `Autofix::Safe`, fixing `before` gives `after` byte for byte. Tests run all three.
    pub before: &'static str,
    pub after: &'static str,
    pub autofix: Autofix,
    /// Reports a likely problem rather than a certain one: `Severity::Info`, and off unless named
    /// (`default_active: false`), even with its set on.
    pub heuristic: bool,
    /// The options the rule reads from its `[greenlight.<set>.<Id>]` table (kebab-case keys).
    pub options: &'static [OptionDoc],
}

/// Whether a rule's findings carry an edit, and whether `fix --greenlight` applies it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Autofix {
    /// No edit: the finding carries `how_to_fix` only.
    None,
    /// `greenlight fix --greenlight` applies the edit: the code means the same after it, wherever
    /// the rule reports.
    Safe,
    /// An edit is shown (JSON, SARIF) but never applied: right in most cases; a person decides.
    Suggested,
}

impl Autofix {
    pub fn name(self) -> &'static str {
        match self {
            Autofix::None => "none",
            Autofix::Safe => "safe",
            Autofix::Suggested => "suggested",
        }
    }
}

/// One option of a rule (`Remedy::options`).
pub struct OptionDoc {
    pub key: &'static str,
    pub default: &'static str,
    pub doc: &'static str,
}

/// The remediation of one of greenlight's own rules, by its meta (by address: a pack's rule of
/// the same id is not it).
pub fn remedy(meta: &RuleMeta) -> Option<&'static Remedy> {
    RULES.iter().find(|(m, _)| std::ptr::eq(*m, meta)).map(|(_, r)| *r)
}

/// The rule of this id, if it is one of greenlight's own.
pub fn by_id(id: &str) -> Option<(&'static RuleMeta, &'static Remedy)> {
    RULES.iter().find(|(m, _)| m.id == id).copied()
}

/// Every own rule, with its remediation, in the order of the list below.
pub fn rules() -> &'static [(&'static RuleMeta, &'static Remedy)] {
    RULES
}

/// The ids of a set's rules (`[greenlight.<set>]`).
pub fn set_rules(set: &str) -> impl Iterator<Item = &'static str> + '_ {
    RULES.iter().filter(move |(m, _)| m.set == set).map(|(m, _)| m.id)
}

/// Every own rule, and that it is implemented (`rules`).
pub fn known() -> Vec<(&'static RuleMeta, bool)> {
    RULES.iter().map(|(m, _)| (*m, true)).collect()
}

/// The severity a heuristic rule must have, and `default_active` it must not.
pub const HEURISTIC_SEVERITY: Severity = Severity::Info;

// The rules: a `mod` line each here, and a line each in the list below, which registers them. The
// list's macro does not make the `mod` lines itself: to rustc, a macro call in any file declared that
// way (`format!`, `matches!`) is part of the list's, so one more rule in it would have an
// incremental build recompile all of them.
pub mod algorithms {
    pub mod count_for_existence;
    pub mod distinct_before_sort;
    pub mod duplicate_map_probe;
    pub mod filter_then_any_none;
    pub mod filter_then_count;
    pub mod filter_then_first;
    pub mod first_successful_projection;
    pub mod flat_projection_fusion;
    pub mod map_key_iteration_lookup;
    pub mod mapped_null_filtering;
    pub mod mapped_numeric_reduction;
    pub mod projected_join;
    pub mod regex_in_loop;
    pub mod repeated_list_append;
    pub mod sorted_cardinality;
    pub mod sorted_endpoint_selection;
    pub mod split_for_one_part;
}
pub mod collections {
    pub mod builder_snapshot_for_length;
    pub mod discarded_eager_map;
    pub mod distinct_count_without_list;
    pub mod distinct_then_to_set;
    pub mod enum_values_allocation;
    pub mod map_not_null_identity;
    pub mod mapped_to_set;
    pub mod redundant_collection_copy;
    pub mod reversed_then_first;
    pub mod reversed_traversal_copy;
}
pub mod compose_performance {
    pub mod animated_value_read_in_composition;
    pub mod backwards_state_increment;
    pub mod collect_as_state_without_lifecycle;
    pub mod derived_state_input_as_remember_key;
    pub mod fresh_object_effect_key;
    pub mod fresh_unstable_composable_arg;
    pub mod lazy_items_without_key;
    pub mod misleading_compose_stability_annotation;
    pub mod random_lazy_item_key;
    pub mod redundant_remember_unit_key;
    pub mod snapshot_flow_constant_capture;
    pub mod unbounded_nested_lazy_layout;
    pub mod unstable_composable_parameter;
    pub mod unstable_compose_lambda_capture;
    pub mod updated_state_value_as_effect_key;
}
pub mod leaks {
    pub mod await_close_without_cleanup;
    pub mod callback_flow_without_await_close;
    pub mod disposable_effect_without_unregister;
    pub mod fragment_view_field_not_cleared;
    pub mod lifecycle_scope_never_cancelled;
    pub mod media_resource_not_released;
    pub mod registered_never_unregistered;
    pub mod try_finally_close_to_use;
    pub mod unclosed_files_stream;
    pub mod unclosed_owned_read;
}

// The list of rules: `set { rule_module, ... }`. Adding a rule is its file under `own/<set>/`, its
// `mod` line above and one line here. Each module has `META`, `REMEDY` and `Check` (a `LintCheck`, `Default`).
macro_rules! own_rules {
    ($($set:ident { $($rule:ident),* $(,)? })*) => {
        static RULES: &[(&RuleMeta, &Remedy)] = &[$($((&$set::$rule::META, &$set::$rule::REMEDY),)*)*];

        /// Each rule's set as a Rust module name, for the tests (`compose_performance`).
        #[cfg(test)]
        static MODULE_SETS: &[(&str, &str)] = &[$($(($set::$rule::META.id, stringify!($set)),)*)*];

        static CHECKS: &[fn() -> Box<dyn LintCheck>] = &[$($(|| Box::new($set::$rule::Check::default()),)*)*];

        /// Add every own rule to the registry (off until the configuration turns it on).
        pub fn register(r: &mut Registry) {
            r.checks.extend(CHECKS.iter().map(|make| make()));
        }
    };
}

own_rules! {
    algorithms {
        count_for_existence,
        distinct_before_sort,
        duplicate_map_probe,
        filter_then_any_none,
        filter_then_count,
        filter_then_first,
        first_successful_projection,
        flat_projection_fusion,
        map_key_iteration_lookup,
        mapped_null_filtering,
        mapped_numeric_reduction,
        projected_join,
        regex_in_loop,
        repeated_list_append,
        sorted_cardinality,
        sorted_endpoint_selection,
        split_for_one_part,
    }
    collections {
        builder_snapshot_for_length,
        discarded_eager_map,
        distinct_count_without_list,
        distinct_then_to_set,
        enum_values_allocation,
        map_not_null_identity,
        mapped_to_set,
        redundant_collection_copy,
        reversed_then_first,
        reversed_traversal_copy,
    }
    compose_performance {
        animated_value_read_in_composition,
        backwards_state_increment,
        collect_as_state_without_lifecycle,
        derived_state_input_as_remember_key,
        fresh_object_effect_key,
        fresh_unstable_composable_arg,
        lazy_items_without_key,
        misleading_compose_stability_annotation,
        random_lazy_item_key,
        redundant_remember_unit_key,
        snapshot_flow_constant_capture,
        unbounded_nested_lazy_layout,
        unstable_composable_parameter,
        unstable_compose_lambda_capture,
        updated_state_value_as_effect_key,
    }
    leaks {
        await_close_without_cleanup,
        callback_flow_without_await_close,
        disposable_effect_without_unregister,
        fragment_view_field_not_cleared,
        lifecycle_scope_never_cancelled,
        media_resource_not_released,
        registered_never_unregistered,
        try_finally_close_to_use,
        unclosed_files_stream,
        unclosed_owned_read,
    }
}

#[cfg(test)]
mod tests;
