//! The detekt releases a configuration can be written for (`[detekt] config-version`), and how an
//! earlier one's default configuration differs from the one greenlight's rules follow
//! (2.0.0-alpha.7): a rule in another rule set, on or off by default, with another default option
//! value, or not there at all. From each tag's `default-detekt-config.yml`
//! (`detekt-core/src/main/resources`), for every rule greenlight knows (ported or in
//! `inventory::NOT_PORTED`). Only the default configuration differs here: a rule whose own
//! behaviour changed between the releases behaves as in alpha.7.

use crate::yaml::{self, Yaml};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DetektVersion {
    /// detekt 1.23.x compatibility mode (1.23.0–1.23.8): maps renamed rule IDs, renamed option
    /// keys, moved `standard-library` rules, and the `formatting` rule set.
    V1_23,
    Alpha5,
    /// The release greenlight's rules, rule sets and defaults follow.
    #[default]
    Alpha7,
}

impl DetektVersion {
    pub const ALL: &'static [DetektVersion] = &[DetektVersion::V1_23, DetektVersion::Alpha5, DetektVersion::Alpha7];

    pub fn name(self) -> &'static str {
        match self {
            DetektVersion::V1_23 => "1.23",
            DetektVersion::Alpha5 => "2.0.0-alpha.5",
            DetektVersion::Alpha7 => "2.0.0-alpha.7",
        }
    }

    pub fn parse(s: &str) -> Option<DetektVersion> {
        if s == "1.23" || s == "1.23.x" {
            return Some(DetektVersion::V1_23);
        }
        if let Some(patch) = s.strip_prefix("1.23.") {
            if !patch.is_empty() && patch.bytes().all(|b| b.is_ascii_digit()) {
                return Some(DetektVersion::V1_23);
            }
        }
        DetektVersion::ALL.iter().copied().find(|v| v.name() == s)
    }

    /// Whether this release predates detekt 2.0.0-alpha.7's behaviour changes (1.23.x and alpha.5).
    pub fn is_pre_alpha7(self) -> bool {
        matches!(self, DetektVersion::V1_23 | DetektVersion::Alpha5)
    }

    /// Whether this release runs the detekt rule `id` only with type resolution (its class is
    /// `RequiresAnalysisApi`), though greenlight can run it without: with its configuration, it
    /// asks the resolver nothing. A run without type resolution (`./gradlew detekt` rather than
    /// `detektMain`) never runs such a rule, so neither does `[detekt] type-resolution = "off"`,
    /// nor `"auto"` without libraries. The rest of detekt's analysis rules have a second pass
    /// here, which those runs skip already. From both releases' rule classes.
    pub fn runs_only_with_types(self, id: &str) -> bool {
        match self {
            DetektVersion::V1_23 => matches!(id, "ForbiddenNamedParam" | "ForbiddenOptIn"),
            DetektVersion::Alpha5 | DetektVersion::Alpha7 => matches!(id, "ForbiddenNamedParam" | "ForbiddenOptIn" | "LongParameterList"),
        }
    }

    fn earlier(self) -> &'static [Earlier] {
        match self {
            DetektVersion::V1_23 | DetektVersion::Alpha5 => ALPHA5,
            DetektVersion::Alpha7 => &[],
        }
    }

    /// A detekt rule's place in this release's default configuration, given its place in
    /// alpha.7's (`RuleMeta::set` and `default_active`): its rule set, `None` if the release has no
    /// such rule, and whether it is on by default.
    pub fn place(self, id: &str, set: &'static str, default_active: bool) -> (Option<&'static str>, bool) {
        let (s, on) = match self.earlier().iter().find(|e| e.id == id) {
            Some(e) => (e.set, e.default_active),
            None if self == DetektVersion::Alpha7 && matches!(id, "ConditionWrapping" | "ContextReceiverListWrapping") => (None, false),
            None => (Some(set), default_active),
        };
        if self == DetektVersion::V1_23 && s == Some("ktlint") {
            return (Some("formatting"), on);
        }
        (s, on)
    }

    /// In detekt 1.23.x, the YAML rule key for a rule whose ID was renamed in detekt 2.0.
    pub fn config_id(self, alpha7_id: &str) -> Option<&'static str> {
        if self != DetektVersion::V1_23 {
            return None;
        }
        V1_23_RULE_RENAMES.iter().find(|&&(a7, _)| a7 == alpha7_id).map(|&(_, v1)| v1)
    }

    /// Reverse of `config_id`: maps a detekt 1.23.x rule ID to greenlight's alpha.7 canonical ID.
    pub fn canonical_id(self, id: &str) -> Option<&'static str> {
        if self != DetektVersion::V1_23 {
            return None;
        }
        V1_23_RULE_RENAMES.iter().find(|&&(_, v1)| v1 == id).map(|&(a7, _)| a7)
    }

    /// In detekt 1.23.x, the YAML option key for an option that was renamed in detekt 2.0.
    pub fn option_alias(self, rule_id: &str, alpha7_key: &str) -> Option<&'static str> {
        if self != DetektVersion::V1_23 {
            return None;
        }
        V1_23_OPTION_RENAMES.iter().find(|&&(r, a7, _, _)| r == rule_id && a7 == alpha7_key).map(|&(_, _, v1, _)| v1)
    }

    /// In detekt 1.23.x, the YAML option key and integer offset (`alpha7_val = v1_23_val + delta`)
    /// for a renamed option. Most 1.23 `threshold` options reported at `>= threshold`, whereas
    /// detekt 2.0 `allowed…` reports at `> allowed…`, so `delta = -1`.
    pub fn option_alias_int_delta(self, rule_id: &str, alpha7_key: &str) -> Option<(&'static str, i64)> {
        if self != DetektVersion::V1_23 {
            return None;
        }
        V1_23_OPTION_RENAMES.iter().find(|&&(r, a7, _, _)| r == rule_id && a7 == alpha7_key).map(|&(_, _, v1, d)| (v1, d))
    }

    /// The default option values of one rule that differ in this release from the ones the rule
    /// itself falls back to (alpha.7's), as the YAML node a configuration would have for it.
    pub fn option_defaults(self, id: &str) -> Option<&'static Yaml> {
        static ALPHA5_OPTIONS: OnceLock<Vec<(&'static str, Yaml)>> = OnceLock::new();
        static V1_23_OPTIONS: OnceLock<Vec<(&'static str, Yaml)>> = OnceLock::new();
        let all = match self {
            DetektVersion::V1_23 => V1_23_OPTIONS.get_or_init(v1_23_options),
            DetektVersion::Alpha5 => ALPHA5_OPTIONS.get_or_init(|| options_of(ALPHA5)),
            DetektVersion::Alpha7 => return None,
        };
        all.iter().find(|(i, _)| *i == id).map(|(_, y)| y)
    }
}

/// Rules renamed 1:1 between detekt 1.23.x and detekt 2.0.0-alpha.7 (`(alpha7_id, v1_23_id)`).
pub static V1_23_RULE_RENAMES: &[(&str, &str)] = &[
    ("AbstractClassCanBeConcreteClass", "UnnecessaryAbstractClass"),
    ("DocumentationOverPrivateFunction", "CommentOverPrivateFunction"),
    ("DocumentationOverPrivateProperty", "CommentOverPrivateProperty"),
    ("EmptyKotlinFile", "EmptyKtFile"),
    ("FunctionNameMaxLength", "FunctionMaxLength"),
    ("FunctionNameMinLength", "FunctionMinLength"),
    ("MayBeConstant", "MayBeConst"),
    ("RangeUntilInsteadOfRangeTo", "UntilInsteadOfRangeTo"),
    ("RedundantVisibilityModifier", "RedundantVisibilityModifierRule"),
    ("SpacingAfterPackageAndImports", "SpacingBetweenPackageAndImports"),
    ("UnusedImport", "UnusedImports"),
];

/// Options renamed between detekt 1.23.x and detekt 2.0.0-alpha.7:
/// `(alpha7_rule_id, alpha7_key, v1_23_key, int_delta)`.
/// Verified against `detekt-cli-1.23.8-all.jar`: 1.23 `threshold*` rules checked `>= threshold`
/// (`if_icmplt`), except `NamedArguments` and `NestedScopeFunctions` which already checked
/// `> threshold` (`if_icmple`, `delta = 0`).
pub static V1_23_OPTION_RENAMES: &[(&str, &str, &str, i64)] = &[
    ("AbsentOrWrongFileLicense", "licenseTemplate", "licenseTemplateFile", 0),
    ("CognitiveComplexMethod", "allowedComplexity", "threshold", -1),
    ("ComplexCondition", "allowedConditions", "threshold", -1),
    ("ComplexInterface", "allowedDefinitions", "threshold", -1),
    ("CouldBeSequence", "allowedOperations", "threshold", -1),
    ("CyclomaticComplexMethod", "allowedComplexity", "threshold", -1),
    ("ForbiddenImport", "forbiddenImports", "imports", 0),
    ("LargeClass", "allowedLines", "threshold", -1),
    ("LongMethod", "allowedLines", "threshold", -1),
    ("LongParameterList", "allowedConstructorParameters", "constructorThreshold", -1),
    ("LongParameterList", "allowedFunctionParameters", "functionThreshold", -1),
    ("MethodOverloading", "allowedOverloads", "threshold", -1),
    ("NamedArguments", "allowedArguments", "threshold", 0),
    ("NestedBlockDepth", "allowedDepth", "threshold", -1),
    ("NestedScopeFunctions", "allowedDepth", "threshold", 0),
    ("StringLiteralDuplication", "allowedDuplications", "threshold", -1),
    ("TooManyFunctions", "allowedFunctionsPerClass", "thresholdInClasses", -1),
    ("TooManyFunctions", "allowedFunctionsPerEnum", "thresholdInEnums", -1),
    ("TooManyFunctions", "allowedFunctionsPerFile", "thresholdInFiles", -1),
    ("TooManyFunctions", "allowedFunctionsPerInterface", "thresholdInInterfaces", -1),
    ("TooManyFunctions", "allowedFunctionsPerObject", "thresholdInObjects", -1),
];

/// Rules whose detekt 1.23.8 default `>= threshold` maps to `alpha7_default - 1` under `>`
/// semantics (verified against `detekt-cli-1.23.8-all.jar`'s `default-detekt-config.yml`).
static V1_23_DEFAULT_OVERRIDES: &[(&str, &str)] = &[
    ("CognitiveComplexMethod", "allowedComplexity: 14"),
    ("ComplexInterface", "allowedDefinitions: 9"),
    ("LargeClass", "allowedLines: 599"),
    ("LongMethod", "allowedLines: 59"),
    ("MethodOverloading", "allowedOverloads: 5"),
    ("NestedBlockDepth", "allowedDepth: 3"),
    (
        "TooManyFunctions",
        "allowedFunctionsPerFile: 10\nallowedFunctionsPerClass: 10\nallowedFunctionsPerInterface: 10\nallowedFunctionsPerObject: 10\nallowedFunctionsPerEnum: 10",
    ),
];

fn v1_23_options() -> Vec<(&'static str, Yaml)> {
    let mut out = options_of(ALPHA5);
    for &(id, opts) in V1_23_DEFAULT_OVERRIDES {
        let y = yaml::parse(opts);
        if let Some((_, existing)) = out.iter_mut().find(|(i, _)| *i == id) {
            *existing = yaml::merge(existing.clone(), y);
        } else {
            out.push((id, y));
        }
    }
    out
}

fn options_of(table: &'static [Earlier]) -> Vec<(&'static str, Yaml)> {
    table.iter().filter(|e| !e.options.is_empty()).map(|e| (e.id, yaml::parse(e.options))).collect()
}

/// A rule as an earlier release's default configuration has it, where that differs from alpha.7.
pub struct Earlier {
    pub id: &'static str,
    /// Its rule set; `None`: the release has no such rule.
    pub set: Option<&'static str>,
    pub default_active: bool,
    /// The default option values that differ, as YAML (`key: value` lines).
    pub options: &'static str,
}

/// detekt 2.0.0-alpha.5. alpha.7 moved many rules to its new `standard-library` set, turned some
/// on by default, added rules, and raised `maxDestructuringEntries` from 3 to 5. alpha.7's new
/// options of rules greenlight does not port (`AbstractClassCanBeInterface`'s
/// `ignoreSealedClasses`, `NullableBooleanCheck`'s `onlyConditionals`,
/// `UnnecessaryFullyQualifiedName`'s `ignoredFullyQualifiedNames`) are rule behaviour, not here.
pub static ALPHA5: &[Earlier] = &[
    Earlier { id: "AlsoCouldBeApply", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "ArrayPrimitive", set: Some("performance"), default_active: true, options: "" },
    Earlier { id: "AvoidDollarLiteralInterpolation", set: None, default_active: false, options: "" },
    Earlier { id: "CharArrayToStringCall", set: Some("potential-bugs"), default_active: false, options: "" },
    Earlier { id: "CollapseAnnotationUseSiteTargets", set: None, default_active: false, options: "" },
    Earlier { id: "ConditionWrapping", set: Some("ktlint"), default_active: true, options: "" },
    Earlier { id: "ContextParameterListWrapping", set: None, default_active: false, options: "" },
    Earlier { id: "ContextReceiverListWrapping", set: Some("ktlint"), default_active: true, options: "" },
    Earlier { id: "CouldBeSequence", set: Some("performance"), default_active: false, options: "" },
    Earlier { id: "DestructuringDeclarationWithTooManyEntries", set: Some("style"), default_active: true, options: "maxDestructuringEntries: 3" },
    Earlier { id: "DontDowncastCollectionTypes", set: Some("potential-bugs"), default_active: false, options: "" },
    Earlier { id: "DoubleMutabilityForCollection", set: Some("potential-bugs"), default_active: true, options: "" },
    Earlier { id: "EqualsWithHashCodeUseSameFields", set: None, default_active: false, options: "" },
    Earlier { id: "ErrorUsageWithThrowable", set: Some("exceptions"), default_active: false, options: "" },
    Earlier { id: "ExplicitCollectionElementAccessMethod", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "ForEachOnRange", set: Some("performance"), default_active: true, options: "" },
    Earlier { id: "ForbiddenSuperclass", set: None, default_active: false, options: "" },
    Earlier { id: "IgnoredJavaDefaultMethod", set: None, default_active: false, options: "" },
    Earlier { id: "IteratorHasNextCallsNextMethod", set: Some("potential-bugs"), default_active: true, options: "" },
    Earlier { id: "IteratorNotThrowingNoSuchElementException", set: Some("potential-bugs"), default_active: true, options: "" },
    Earlier { id: "MapGetWithNotNullAssertionOperator", set: Some("potential-bugs"), default_active: true, options: "" },
    Earlier { id: "MissingStackTraceRecoverable", set: None, default_active: false, options: "" },
    Earlier { id: "MissingSuperCall", set: Some("potential-bugs"), default_active: false, options: "" },
    Earlier { id: "MissingUseCall", set: Some("potential-bugs"), default_active: false, options: "" },
    Earlier { id: "MultilineRawStringIndentation", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "NestedScopeFunctions", set: Some("complexity"), default_active: false, options: "" },
    Earlier { id: "NoUnusedImports", set: Some("ktlint"), default_active: true, options: "" },
    Earlier { id: "ObjectExtendsThrowable", set: Some("exceptions"), default_active: false, options: "" },
    Earlier { id: "OneTopLevelClassOrObjectPerFile", set: None, default_active: false, options: "" },
    Earlier { id: "RedundantConstructorKeyword", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "RedundantHigherOrderMapUsage", set: Some("style"), default_active: true, options: "" },
    Earlier { id: "ReplaceSafeCallChainWithRun", set: Some("complexity"), default_active: false, options: "" },
    Earlier { id: "StringShouldBeRawString", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "TrimMultilineRawString", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "UnnecessaryAny", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "UnnecessaryApply", set: Some("style"), default_active: true, options: "" },
    Earlier { id: "UnnecessaryBracesAroundTrailingLambda", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "UnnecessaryChainedSafeCall", set: None, default_active: false, options: "" },
    Earlier { id: "UnnecessaryCompanionObjectAccess", set: None, default_active: false, options: "" },
    Earlier { id: "UnnecessaryFilter", set: Some("style"), default_active: true, options: "" },
    Earlier { id: "UnnecessaryLet", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "UnnecessaryReversed", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "UnnecessarySubjectlessWhen", set: None, default_active: false, options: "" },
    Earlier { id: "UnusedImport", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "UseAnyOrNoneInsteadOfFind", set: Some("style"), default_active: true, options: "" },
    Earlier { id: "UseCheckNotNull", set: Some("style"), default_active: true, options: "" },
    Earlier { id: "UseCheckOrError", set: Some("style"), default_active: true, options: "" },
    Earlier { id: "UseEmptyCounterpart", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "UseIfEmptyOrIfBlank", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "UseIsNullOrEmpty", set: Some("style"), default_active: true, options: "" },
    Earlier { id: "UseLet", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "UseOrEmpty", set: Some("style"), default_active: true, options: "" },
    Earlier { id: "UseRequire", set: Some("style"), default_active: true, options: "" },
    Earlier { id: "UseRequireNotNull", set: Some("style"), default_active: true, options: "" },
    Earlier { id: "UseSumOfInsteadOfFlatMapSize", set: Some("style"), default_active: false, options: "" },
    Earlier { id: "UselessCallOnNotNull", set: Some("style"), default_active: true, options: "" },
];

/// Every detekt rule greenlight knows, with its rule set and default in alpha.7: the ported ones
/// and those in `inventory::NOT_PORTED`.
pub fn known_rules() -> Vec<(&'static str, &'static str, bool)> {
    let mut v: Vec<(&'static str, &'static str, bool)> = crate::rules::detekt::known().into_iter().map(|(m, _)| (m.id, m.set, m.default_active)).collect();
    for (o, set, id, on, _) in crate::rules::inventory::NOT_PORTED {
        if *o == crate::rules::Origin::Detekt && !v.iter().any(|(i, _, _)| i == id) {
            v.push((id, set, *on));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each entry names a rule greenlight knows and differs from that rule's alpha.7 place.
    #[test]
    fn alpha5_entries_are_known_and_differ() {
        let known = known_rules();
        for e in ALPHA5 {
            let Some(&(_, set, on)) = known.iter().find(|(i, _, _)| *i == e.id) else { panic!("{}: not a known rule", e.id) };
            assert!(e.set != Some(set) || e.default_active != on || !e.options.is_empty(), "{}: same as alpha.7", e.id);
            if e.set.is_none() {
                assert!(!e.default_active && e.options.is_empty(), "{}", e.id);
            }
        }
        let mut ids: Vec<&str> = ALPHA5.iter().map(|e| e.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ALPHA5.len());
    }

    #[test]
    fn places() {
        let v = DetektVersion::Alpha5;
        assert_eq!(v.place("ForEachOnRange", "standard-library", true), (Some("performance"), true));
        assert_eq!(v.place("RedundantConstructorKeyword", "style", true), (Some("style"), false));
        assert_eq!(v.place("EqualsWithHashCodeUseSameFields", "potential-bugs", false), (None, false));
        assert_eq!(v.place("MaxLineLength", "style", true), (Some("style"), true));
        let v = DetektVersion::Alpha7;
        assert_eq!(v.place("ForEachOnRange", "standard-library", true), (Some("standard-library"), true));
        assert_eq!(DetektVersion::Alpha5.option_defaults("DestructuringDeclarationWithTooManyEntries").and_then(|y| y.get("maxDestructuringEntries")).and_then(|v| v.as_i64()), Some(3));
        assert!(DetektVersion::Alpha5.option_defaults("ForEachOnRange").is_none());
        assert!(DetektVersion::Alpha7.option_defaults("DestructuringDeclarationWithTooManyEntries").is_none());
        assert_eq!(DetektVersion::parse("2.0.0-alpha.5"), Some(DetektVersion::Alpha5));
        assert_eq!(DetektVersion::parse("2.0.0-alpha.6"), None);
        assert_eq!(DetektVersion::parse("1.23"), Some(DetektVersion::V1_23));
        assert_eq!(DetektVersion::parse("1.23.x"), Some(DetektVersion::V1_23));
        assert_eq!(DetektVersion::parse("1.23.8"), Some(DetektVersion::V1_23));
        assert_eq!(DetektVersion::parse("1.22.0"), None);
        assert_eq!(DetektVersion::V1_23.place("NoUnusedImports", "ktlint", true), (Some("formatting"), true));
        assert_eq!(DetektVersion::V1_23.config_id("MayBeConstant"), Some("MayBeConst"));
        assert_eq!(DetektVersion::V1_23.canonical_id("MayBeConst"), Some("MayBeConstant"));
        assert_eq!(DetektVersion::V1_23.option_alias("LongMethod", "allowedLines"), Some("threshold"));
        assert_eq!(DetektVersion::V1_23.option_alias_int_delta("LongParameterList", "allowedFunctionParameters"), Some(("functionThreshold", -1)));
        assert_eq!(DetektVersion::V1_23.option_alias_int_delta("NamedArguments", "allowedArguments"), Some(("threshold", 0)));
        assert_eq!(DetektVersion::V1_23.option_defaults("LongMethod").and_then(|y| y.get("allowedLines")).and_then(|v| v.as_i64()), Some(59));
    }

    #[test]
    fn v1_23_threshold_boundary_matches_inclusive_semantics() {
        let dir = std::env::temp_dir().join(format!("greenlight-detekt-123-boundary-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let kt = r#"package p

fun twoParams(a: Int, b: Int) {
    if (a > 0 && b > 0) {
        if (a > 1) {
            val s1 = "abcdef"
            val s2 = "abcdef"
        }
    }
}

fun ov(a: Int) = a
fun ov(a: String) = a

interface TwoIf {
    fun a()
    fun b()
}

class TwoCls(val a: Int, val b: Int) {
    fun x() {}
    fun y() {}
}
"#;
        std::fs::write(dir.join("Boundary.kt"), kt).unwrap();
        let yml = r#"complexity:
  active: true
  ComplexCondition:
    active: true
    threshold: 2
  ComplexInterface:
    active: true
    threshold: 2
  CyclomaticComplexMethod:
    active: true
    threshold: 4
  LargeClass:
    active: true
    threshold: 4
  LongParameterList:
    active: true
    functionThreshold: 2
    constructorThreshold: 2
  MethodOverloading:
    active: true
    threshold: 2
  NestedBlockDepth:
    active: true
    threshold: 2
  StringLiteralDuplication:
    active: true
    threshold: 2
  TooManyFunctions:
    active: true
    thresholdInFiles: 3
    thresholdInClasses: 2
    thresholdInInterfaces: 2
"#;
        let mut cfg = crate::config::Config::new(dir.clone());
        cfg.detekt = crate::yaml::parse(yml);
        cfg.detekt_defaults = false;
        cfg.detekt_version = DetektVersion::V1_23;
        cfg.lint_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.types_enabled = false;
        let run = crate::engine::Engine::new(cfg).run();
        let ids: Vec<&str> = run.findings.iter().map(|f| run.metas[f.rule as usize].id).collect();
        for expected in [
            "LongParameterList",
            "ComplexCondition",
            "ComplexInterface",
            "CyclomaticComplexMethod",
            "LargeClass",
            "MethodOverloading",
            "NestedBlockDepth",
            "StringLiteralDuplication",
            "TooManyFunctions",
        ] {
            assert!(ids.contains(&expected), "expected {expected} to fire at exact 1.23 threshold boundary, got {ids:?}");
        }
        // LongParameterList should fire for both twoParams (2 == 2) and TwoCls constructor (2 == 2).
        assert_eq!(ids.iter().filter(|&&id| id == "LongParameterList").count(), 2, "got {ids:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
