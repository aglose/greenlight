//! Custom detekt rules run from their Kotlin source, end to end: each case under
//! `tests/fixtures/rulesrc/<case>/` is a rule module, the code it checks, a detekt configuration
//! and the reports of the real detekt (`expected.xml`, and the baseline it wrote:
//! `baseline.xml`), made with `tools/rulesrc/oracle.sh` (`tests/fixtures/rulesrc/regen.sh`).
//! One greenlight run over the case must report exactly what detekt reported: same file, line,
//! column, message and severity, and nothing more.
//!
//! A rule a case's real detekt run reported is admitted and runs here; a source rule that stops
//! fails the case (its findings would be dropped), and so does any baseline entry detekt wrote
//! that no greenlight finding matches.
//!
//! A case is a directory with a rule module (`rules/`, the key `rules` of `case.txt` says
//! otherwise), the input (`src/`), `detekt.yml` and `case.txt` (`version = 1.23.8 |
//! 2.0.0-alpha.7`, `also = 2.0.0-alpha.5`, `flags = --build-upon-default-config`, `flags =
//! --analysis-mode full`, `config = ...`).
//! A `greenlight.toml` in the case is the project's own (the case of two detekt runs has one);
//! otherwise one is written from `case.txt`.

use greenlight::baseline_import;
use greenlight::config::Config;
use greenlight::engine::{Engine, Run};
use greenlight::oracle;
use greenlight::rulesrc::run::origin_is;
use greenlight::rules::Origin;
use std::path::{Path, PathBuf};

fn base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rulesrc")
}

fn case_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(base()).unwrap().flatten().map(|e| e.path()).filter(|p| p.join("expected.xml").is_file()).collect();
    v.sort();
    v
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

/// A `key = value` of `case.txt`, the last one.
fn key(dir: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("case.txt")).ok()?;
    text.lines().filter_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('=').map(|v| v.trim().to_string())).last()
}

/// The case in a project of its own: a copy, with its `greenlight.toml`.
fn project(case: &Path, version: &str) -> PathBuf {
    let name = case.file_name().unwrap().to_string_lossy().into_owned();
    let root = std::env::temp_dir().join(format!("greenlight-rulesrc-{}-{name}-{version}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(case, &root);
    let root = greenlight::paths::canonical(&root).unwrap();
    if !root.join("greenlight.toml").is_file() {
        let rules = key(case, "rules").unwrap_or_else(|| "rules".into());
        let config = key(case, "config").unwrap_or_else(|| "detekt.yml".into());
        let upon = key(case, "flags").is_some_and(|f| f.contains("--build-upon-default-config"));
        let full = full_analysis(case);
        // The module is a directory of its own, or (the template's layout) the case itself: then
        // its `src/main` is the rule sources, not an input.
        let module = if rules == "." { "src/main".to_string() } else { rules.clone() };
        let mut toml = format!("exclude = [\"{module}/**\", \"*.xml\", \"*.txt\", \"*.yml\", \"*.md\", \"LICENSE\"]\n\n[detekt]\nconfig = \"{config}\"\nbuild-upon-default-config = {upon}\nrule-sources = [\"{rules}\"]\n");
        if version.starts_with("2.0.0-alpha") {
            toml.push_str(&format!("config-version = \"{version}\"\n"));
        }
        if full {
            toml.push_str("type-resolution = \"full\"\n");
        }
        std::fs::write(root.join("greenlight.toml"), toml).unwrap();
    }
    root
}

/// Whether detekt ran the case in full analysis (`flags = --analysis-mode full`): greenlight then
/// runs it with `type-resolution = "full"`, and with the libraries of `GREENLIGHT_TEST_CLASSPATH`
/// (oracle.sh's default classpath) where that is set.
fn full_analysis(case: &Path) -> bool {
    key(case, "flags").is_some_and(|f| f.contains("--analysis-mode full"))
}

fn engine(root: &Path) -> Engine {
    let mut cfg = Config::load(root.to_path_buf(), &root.join("greenlight.toml")).unwrap();
    cfg.lint_enabled = false;
    cfg.ktlint_enabled = false;
    let engine = Engine::new(cfg);
    assert!(engine.config_errors.is_empty(), "{:?}", engine.config_errors);
    engine
}

/// Every `expected*.xml` of a case with the detekt release that wrote it and its baseline.
fn variants(case: &Path) -> Vec<(String, PathBuf, Option<PathBuf>)> {
    let version = key(case, "version").unwrap_or_else(|| "2.0.0-alpha.7".into());
    let mut out = vec![(version, case.join("expected.xml"), Some(case.join("baseline.xml")).filter(|p| p.is_file()))];
    let mut also: Vec<String> = std::fs::read_to_string(case.join("case.txt")).unwrap_or_default().lines().filter_map(|l| l.strip_prefix("also")?.trim_start().strip_prefix('=').map(|v| v.trim().to_string())).collect();
    also.sort();
    for v in also {
        out.push((v.clone(), case.join(format!("expected-{v}.xml")), Some(case.join(format!("baseline-{v}.xml"))).filter(|p| p.is_file())));
    }
    out
}

/// greenlight's findings against the real detekt's: a failure message per difference.
fn differences(run: &Run, expected: &[oracle::Expected], label: &str) -> Vec<String> {
    let table = oracle::compare(run, expected, &|_| true, true);
    let mut out = Vec::new();
    let (mut both, mut missed, mut extra) = (0, 0, 0);
    for (rule, p) in &table {
        both += p.both;
        missed += p.missed;
        extra += p.extra;
        if !p.exact() {
            out.push(format!("{label}: {rule}: both {} missed {} extra {} col ok {} msg ok {} severity ok {}\n  missed {:?}\n  extra {:?}", p.both, p.missed, p.extra, p.same_col, p.same_msg, p.same_sev, p.missed_examples, p.extra_examples));
        }
    }
    if both as usize != expected.len() || missed != 0 || extra != 0 {
        out.push(format!("{label}: {} expected, {both} matched, {missed} missed, {extra} extra", expected.len()));
    }
    out
}

/// The baseline detekt wrote for the case's findings, imported: every entry of it names a finding
/// greenlight reports (by file name, rule and signature).
fn baseline_failures(root: &Path, engine: &Engine, run: &Run, baseline: &Path, label: &str, stops: &[String]) -> Vec<String> {
    // A stopped rule's entries are not greenlight's to match.
    let active = |o: Origin, id: &str| !stops.iter().any(|s| s == id) && engine.metas.iter().zip(&engine.states).any(|(m, st)| origin_is(m, o) && m.id == id && st.active);
    let out = root.join("imported-baseline.xml");
    let _ = std::fs::remove_file(&out);
    match baseline_import::import(run, root, &[baseline.to_string_lossy().into_owned()], &out, &active) {
        Ok(r) if r.unmatched == 0 && r.matched > 0 => Vec::new(),
        Ok(r) => vec![format!("{label}: baseline: {} read, {} matched, {} unmatched\n{}", r.read, r.matched, r.unmatched, r.text)],
        Err(e) => vec![format!("{label}: baseline: {e}")],
    }
}

fn check_case(case: &Path) -> Vec<String> {
    let mut failures = Vec::new();
    for (version, expected_xml, baseline) in variants(case) {
        let label = format!("{} ({version})", case.file_name().unwrap().to_string_lossy());
        let root = project(case, &version);
        let mut expected = oracle::read_detekt(&root.join(expected_xml.file_name().unwrap()), &root).unwrap();
        // `stops = A B`: rules whose findings depend on what detekt keeps from one file to the
        // next; each must stop (and warn), and report nothing.
        let stops: Vec<String> = key(case, "stops").map(|s| s.split_whitespace().map(String::from).collect()).unwrap_or_default();
        for s in &stops {
            if !expected.iter().any(|e| &e.rule == s) {
                failures.push(format!("{label}: `stops` names {s}, which detekt did not report"));
            }
        }
        expected.retain(|e| !stops.contains(&e.rule));
        let engine = match std::env::var_os("GREENLIGHT_TEST_CLASSPATH").filter(|_| full_analysis(case)) {
            Some(cp) => {
                let mut cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
                cfg.lint_enabled = false;
                cfg.ktlint_enabled = false;
                cfg.read_classpath_file(Path::new(&cp));
                cfg.lib_cache = None;
                let engine = Engine::new(cfg);
                assert!(engine.config_errors.is_empty(), "{:?}", engine.config_errors);
                engine
            }
            None => engine(&root),
        };
        let run = engine.run();
        failures.extend(differences(&run, &expected, &label));
        let warnings = engine.cfg.rulesrc_session.warnings();
        let stopped = |id: &str| warnings.iter().any(|w| w.starts_with("rule sources: ") && w.contains(&format!(" > {id} stopped on ")));
        let unexpected: Vec<&String> = warnings.iter().filter(|w| !stops.iter().any(|s| w.contains(&format!(" > {s} stopped on ")))).collect();
        if !unexpected.is_empty() {
            failures.push(format!("{label}: a source rule stopped: {unexpected:?}"));
        }
        for s in &stops {
            if !stopped(s) {
                failures.push(format!("{label}: {s} did not stop: {warnings:?}"));
            }
        }
        if let Some(b) = baseline {
            let copy = root.join(b.file_name().unwrap());
            failures.extend(baseline_failures(&root, &engine, &run, &copy, &label, &stops));
        }
    }
    failures
}

fn case(name: &str) {
    let dir = base().join(name);
    assert!(dir.join("expected.xml").is_file(), "no case {name}");
    let failures = check_case(&dir);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_cases_are_all_listed_here() {
    let names: Vec<String> = case_dirs().iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["actual-modifier", "autocorrect-guarded", "aws-toolkit-jetbrains", "bundled-config", "bundled-config-v1", "detekt-custom-rule-template", "detekt-sets", "diff2-bom", "diff2-ext-report", "diff2-null-let", "diff2-psi-names", "element-x-style", "forwarding-call", "gdiff-overload", "helper-module", "is-public-local", "is-public-local-v1", "kts-scripts", "parameter-symbol", "sets-same-id", "shared-state", "shared-state-v1", "string-let", "suppress-config", "v1-module", "v2-module", "variable-access-call"]);
}

#[test]
fn a_parameter_symbol_name_matches_detekt_full_analysis() {
    // Issue 172: `parameter.symbol.name.asString()` in `analyze(parameter) { }`, detekt's full
    // analysis with the stdlib on the classpath: `input` at 3:10, nothing on `value`.
    case("parameter-symbol");
}

#[test]
fn a_variable_access_symbol_name_matches_detekt_full_analysis() {
    // Issue 183: `resolveToCall()?.successfulVariableAccessCall()?.symbol?.name` of every name in
    // `analyze(expression) { }`, detekt's full analysis with the stdlib on the classpath: the read
    // of `input` at 3:27, nothing on line 4.
    case("variable-access-call");
}

#[test]
fn a_forwarded_parameter_matches_detekt_full_analysis() {
    // Issue 183: the enclosing call's `singleFunctionCallOrNull()?.argumentMapping` of a parameter
    // passed on, in `analyze(expression) { }`, detekt's full analysis with the stdlib on the
    // classpath: forwarding to the same-named parameter (10:33, 12:51, 13:75) told apart from
    // another overload's parameter (11:39) and another name (12:58, 13:60); nothing for a local.
    case("forwarding-call");
}

#[test]
fn has_modifier_actual_keyword_matches_detekt_alpha_7_and_alpha_5() {
    // `KtTokens.ACTUAL_KEYWORD` on ordinary, `actual` and `actual`-named properties (issue 168).
    case("actual-modifier");
}

#[test]
fn a_fix_behind_auto_correct_never_runs_and_the_rule_reports_exactly() {
    // `autoCorrect` is false (detekt runs without `--auto-correct`, whatever detekt.yml says), so
    // the PSI change and the `modifiedText` write behind it are never reached.
    case("autocorrect-guarded");
}

#[test]
fn element_x_style_rules_report_what_detekt_reports() {
    case("element-x-style");
}

#[test]
fn a_2x_module_matches_detekt_alpha_7_and_alpha_5() {
    case("v2-module");
}

#[test]
fn a_project_extension_named_report_is_called_with_an_element_and_a_message() {
    // 2.x `Rule.report` takes one Finding: `report(element, message)` is the project's extension
    // (differential gate: MartinStyk/apk-analyzer's `Psi.kt`).
    case("diff2-ext-report");
}

#[test]
fn scope_functions_run_on_a_null_receiver() {
    // `null.let { it == null }` is valid Kotlin: the scope functions are extensions of `T`
    // (differential gate: MartinStyk/apk-analyzer's `typeReference?.baseTypeName().let { ... }`);
    // `declaration.name.orEmpty()` of a PSI element with no name is the empty String.
    case("diff2-null-let");
}

/// `x?.let { "…" }.orEmpty()` with a template or literal body is the empty String when `x` is null,
/// and `StringBuilder.setCharAt` changes one unit in place (detekt alpha.7 and alpha.5 agree).
#[test]
fn a_safe_string_let_or_empty_and_set_char_at_match_detekt() {
    case("string-let");
}

#[test]
fn the_names_the_compiler_gives_companions_and_scripts_are_its_own() {
    // An unnamed companion object is `Companion` in a class body and has no name at the top
    // level; a script's name is made from its file's (`1st.kts` is `_1st`): the differential gate's
    // extras (MartinStyk/apk-analyzer over detekt's own fixtures).
    case("diff2-psi-names");
}

#[test]
fn a_file_with_a_byte_order_mark_is_seen_as_2x_sees_it() {
    // 2.x strips the mark before the compiler (the package is `with.bom`, the class starts at 18);
    // 1.x does not, and its view is not modelled (`psi_view_of_a_1x_file_with_a_bom_is_skipped`).
    case("diff2-bom");
}

#[test]
fn overloads_of_one_name_and_arity_are_told_apart_by_the_argument_type() {
    // A rule's private `report(KtExpression)` beside the inherited `report(Finding)`, and two
    // project functions `describe(KtNamedFunction)` / `describe(KtProperty)`: the call with a
    // `Finding(...)` goes to the inherited one (differential gate: getknit/knit's
    // `HardcodedUiText`, whose every finding was lost to the wrong overload).
    case("gdiff-overload");
}

#[test]
fn a_1x_module_matches_detekt_1_23() {
    case("v1-module");
}

#[test]
fn rules_that_import_a_helper_module_match_detekt() {
    // `rules/build.gradle.kts` has `implementation(project(":shared"))`: the helper's top-level
    // function, object, class, extension and abstract base class are lowered with the rules.
    case("helper-module");
}

#[test]
fn kts_script_files_are_checked_as_detekt_checks_them() {
    case("kts-scripts");
}

#[test]
fn state_detekt_keeps_across_files_stops_the_rules_that_change_or_share_it() {
    case("shared-state");
    case("shared-state-v1");
}

#[test]
fn a_modules_bundled_config_gives_excludes_includes_aliases_and_severity() {
    case("bundled-config");
    case("bundled-config-v1");
}

#[test]
fn is_public_is_false_for_local_declarations() {
    case("is-public-local");
    case("is-public-local-v1");
}

#[test]
fn detekt_sets_give_source_rules_each_sets_configuration() {
    case("detekt-sets");
}

#[test]
fn two_rule_sets_rules_of_one_id_stay_two_rules_across_detekt_sets() {
    case("sets-same-id");
}

#[test]
fn suppress_aliases_excludes_includes_and_severity_follow_detekt() {
    case("suppress-config");
}

#[test]
fn the_custom_rule_template_runs_unmodified() {
    case("detekt-custom-rule-template");
}

#[test]
fn a_provider_only_the_other_generation_lists_is_not_loaded() {
    // Real detekt 2.x reports nothing for the 1.x-only registration (`expected.xml` has no finding):
    // nor does greenlight, and it does not hand the rules to the JVM run either.
    case("aws-toolkit-jetbrains");
}

/// A project of a rule module and its input, for the cases with no oracle.
fn synthetic(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("greenlight-rulesrc-synthetic-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    greenlight::paths::canonical(&root).unwrap()
}

const SYNTH_RULES: &str = r#"package com.example.rules

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.Rule
import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider
import org.jetbrains.kotlin.psi.KtClass

class Provider : RuleSetProvider {
    override val ruleSetId = RuleSetId("Synth")
    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::EveryClass, ::Explodes))
}

class EveryClass(config: Config) : Rule(config, "Reports every class") {
    override fun visitClass(klass: KtClass) {
        super.visitClass(klass)
        report(Finding(Entity.atName(klass), "class ${klass.name}"))
    }
}

class Explodes(config: Config) : Rule(config, "Throws on one class") {
    override fun visitClass(klass: KtClass) {
        super.visitClass(klass)
        if (klass.name == "Bad") error("boom")
        report(Finding(Entity.atName(klass), "fine ${klass.name}"))
    }
}
"#;

const SYNTH_CONFIG: &str = "Synth:\n  active: true\n  EveryClass:\n    active: true\n  Explodes:\n    active: true\n";

fn synthetic_project(name: &str, sources: &[(&str, &str)]) -> PathBuf {
    let mut files: Vec<(&str, &str)> = vec![
        ("rules/src/main/kotlin/com/example/rules/Rules.kt", SYNTH_RULES),
        ("rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider", "com.example.rules.Provider\n"),
        ("detekt.yml", SYNTH_CONFIG),
        ("greenlight.toml", "exclude = [\"rules/**\"]\n\n[detekt]\nconfig = \"detekt.yml\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\n"),
    ];
    files.extend_from_slice(sources);
    synthetic(name, &files)
}

#[test]
fn a_safe_let_returning_a_string_can_use_or_empty() {
    let rules = SYNTH_RULES.replace(
        r#"report(Finding(Entity.atName(klass), "class ${klass.name}"))"#,
        r#"val suffix = klass.name?.takeIf { it == "First" }?.let { " [$it]" }.orEmpty()
        report(Finding(Entity.atName(klass), "class$suffix"))"#,
    );
    let root = synthetic_project("string-let", &[
        ("rules/src/main/kotlin/com/example/rules/Rules.kt", &rules),
        ("src/A.kt", "class First\nclass Second\n"),
    ]);
    let engine = engine(&root);
    let run = engine.run();
    let messages: Vec<_> = run.findings.iter().filter(|f| run.metas[f.rule as usize].id == "EveryClass").map(|f| f.msg.as_str()).collect();
    assert_eq!(messages, ["class [First]", "class"], "{:?}", engine.cfg.rulesrc_session.warnings());
}

#[test]
fn or_empty_does_not_assume_a_list_returning_let_produces_a_string() {
    let rules = SYNTH_RULES.replace(
        r#"report(Finding(Entity.atName(klass), "class ${klass.name}"))"#,
        r#"val items = klass.name?.takeIf { it == "Other" }?.let { listOf(it) }.orEmpty()
        report(Finding(Entity.atName(klass), "items $items"))"#,
    );
    let root = synthetic_project("list-let", &[
        ("rules/src/main/kotlin/com/example/rules/Rules.kt", &rules),
        ("src/A.kt", "class First\n"),
    ]);
    let engine = engine(&root);
    let run = engine.run();
    assert!(!run.findings.iter().any(|f| run.metas[f.rule as usize].id == "EveryClass"));
    assert!(engine.cfg.rulesrc_session.warnings().iter().any(|w| w.contains("orEmpty")));
}

/// `h?.let { "x" }` calls a project's own `let` where one is declared (here a member returning a
/// `List`, so `orEmpty()` on its null makes `[]`): only the standard library's `let` is known to make
/// a `String?`, so the rule is refused (and the evaluator would stop on the null).
#[test]
fn or_empty_does_not_assume_a_project_let_produces_a_string() {
    let rules = SYNTH_RULES.replace(
        r#"report(Finding(Entity.atName(klass), "class ${klass.name}"))"#,
        r#"val h: Holder? = if (klass.name == "First") Box() else null
        val s = h?.let { "x" }.orEmpty()
        report(Finding(Entity.atName(klass), "v$s"))"#,
    ) + "\ninterface Holder {\n    fun let(f: (Holder) -> String): List<String>\n}\n\nclass Box : Holder {\n    override fun let(f: (Holder) -> String): List<String> = listOf(f(this))\n}\n";
    let root = synthetic_project("member-let", &[
        ("rules/src/main/kotlin/com/example/rules/Rules.kt", &rules),
        ("src/A.kt", "class First\nclass Second\n"),
    ]);
    let engine = engine(&root);
    let run = engine.run();
    assert!(!run.findings.iter().any(|f| run.metas[f.rule as usize].id == "EveryClass"));
    let loaded = engine.cfg.rulesrc_session.loaded(&engine.cfg);
    let refusals: Vec<String> = loaded.modules.iter().flat_map(|m| &m.sets).flat_map(|s| &s.rules).filter_map(|r| r.refusal()).map(|r| format!("{r:?}")).collect();
    assert!(refusals.iter().any(|r| r.contains("StaticDispatch") && r.contains(".let(")), "{refusals:?}");
}

/// A local, a parameter or an import alias named `let` is what `n?.let { "x" }` calls (Kotlin takes
/// it before the standard library's; detekt reports `v[x]` / `v[]` for these): the rule is refused.
#[test]
fn a_local_parameter_or_alias_named_let_is_not_the_standard_librarys() {
    let shapes = [
        ("local", "", r#"val let: String.((String) -> String) -> List<String> = { g -> listOf(g(this)) }
        val s = klass.name?.takeIf { it == "First" }?.let { "x" }.orEmpty()"#, ""),
        ("param", "", r#"val s = pick(klass.name) { g -> listOf(g(this)) }"#, "\nfun pick(n: String?, let: String.((String) -> String) -> List<String>): List<String> = n?.takeIf { it == \"First\" }?.let { \"x\" }.orEmpty()\n"),
        ("member-property", "", r#"val s = klass.name?.let { "x" }.orEmpty()"#, ""),
        ("top-property", "", r#"val s = klass.name?.let { "x" }.orEmpty()"#, "\nprivate val let: String.((String) -> String) -> List<String> = { g -> listOf(g(this)) }\n"),
        ("alias", "import kotlin.collections.map as let\n", r#"val s = listOf(klass.name.orEmpty()).takeIf { klass.name == "First" }?.let { "x" }.orEmpty()"#, ""),
    ];
    for (name, import, body, extra) in shapes {
        let rules = if name == "member-property" {
            SYNTH_RULES.replace("override fun visitClass(klass: KtClass) {\n        super.visitClass(klass)\n        report(Finding(Entity.atName(klass), \"class ${klass.name}\"))", "private val let: String.((String) -> String) -> List<String> = { g -> listOf(g(this)) }\n\n    override fun visitClass(klass: KtClass) {\n        super.visitClass(klass)\n        report(Finding(Entity.atName(klass), \"class ${klass.name}\"))")
        } else {
            SYNTH_RULES.to_string()
        };
        let rules = rules.replace("import org.jetbrains.kotlin.psi.KtClass\n", &format!("import org.jetbrains.kotlin.psi.KtClass\n{import}")).replace(
            r#"report(Finding(Entity.atName(klass), "class ${klass.name}"))"#,
            &format!("{body}\n        report(Finding(Entity.atName(klass), \"v$s\"))"),
        ) + extra;
        let root = synthetic_project(&format!("let-{name}"), &[
            ("rules/src/main/kotlin/com/example/rules/Rules.kt", &rules),
            ("src/A.kt", "class First\nclass Second\n"),
        ]);
        let engine = engine(&root);
        let run = engine.run();
        let messages: Vec<_> = run.findings.iter().filter(|f| run.metas[f.rule as usize].id == "EveryClass").map(|f| f.msg.as_str()).collect();
        assert!(messages.is_empty(), "{name}: {messages:?}");
        let loaded = engine.cfg.rulesrc_session.loaded(&engine.cfg);
        let refusals: Vec<String> = loaded.modules.iter().flat_map(|m| &m.sets).flat_map(|s| &s.rules).filter_map(|r| r.refusal()).map(|r| format!("{r:?}")).collect();
        assert!(refusals.iter().any(|r| r.contains("StaticDispatch") && r.contains(".let(")), "{name}: {refusals:?}");
    }
}

/// Any library extension, not only `let`, loses to a local, a parameter or a property (a member
/// extension property too) of an extension function type of its name, or to an import aliased to
/// it (detekt 2.0.0-alpha.7: `map=101`, `filter=P`, `any=M1`, `join=top-1`, `alias=[zz]`,
/// `safe=202`, `for=505`, `when=505`, `mep=MEP`, `upper=707`, `box=LOCAL`, `B1`, `A1` where greenlight called
/// the library's): the call is refused. A declaration of another type (a nullable function type
/// included) does not shadow the call, nor does one the call cannot see (private to another
/// file), nor one where the receiver's own class has the member (`contains`): those run, with
/// detekt's messages.
#[test]
fn a_function_typed_local_parameter_property_or_alias_shadows_a_library_extension() {
    // (name, import, rule-class member, body setting `s`, top-level code, another file)
    type Case<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str, &'a str);
    let project = |(name, import, member, body, extra, other): Case| {
        let rules = SYNTH_RULES
            .replace("import org.jetbrains.kotlin.psi.KtClass\n", &format!("import org.jetbrains.kotlin.psi.KtClass\n{import}"))
            .replace("class EveryClass(config: Config) : Rule(config, \"Reports every class\") {\n", &format!("class EveryClass(config: Config) : Rule(config, \"Reports every class\") {{\n{member}\n"))
            .replace(r#"report(Finding(Entity.atName(klass), "class ${klass.name}"))"#, &format!("{body}\n        report(Finding(Entity.atName(klass), \"v$s\"))"))
            + extra;
        let mut files = vec![("rules/src/main/kotlin/com/example/rules/Rules.kt", rules), ("src/A.kt", "class First\n".to_string())];
        if !other.is_empty() {
            files.push(("rules/src/main/kotlin/com/example/rules/Other.kt", format!("package com.example.rules\n\n{other}")));
        }
        let files: Vec<(&str, &str)> = files.iter().map(|(p, c)| (*p, c.as_str())).collect();
        let root = synthetic_project(&format!("shadow-{name}"), &files);
        let engine = engine(&root);
        let run = engine.run();
        let messages: Vec<String> = run.findings.iter().filter(|f| run.metas[f.rule as usize].id == "EveryClass").map(|f| f.msg.clone()).collect();
        let loaded = engine.cfg.rulesrc_session.loaded(&engine.cfg);
        let refusals: Vec<String> = loaded.modules.iter().flat_map(|m| &m.sets).flat_map(|s| &s.rules).filter_map(|r| r.refusal()).map(|r| format!("{r:?}")).collect();
        (messages, refusals)
    };
    let shadowed: [(Case, &str); 14] = [
        (("local", "", "", r#"val map: List<String>.((String) -> String) -> Int = { g -> 101 }
        val s = listOf(klass.name.orEmpty()).map { it + "x" }"#, "", ""), ".map("),
        (("param", "", "", r#"val s = pick(listOf(klass.name.orEmpty(), "b")) { p -> "P" }"#, "\nfun pick(xs: List<String>, filter: List<String>.((String) -> Boolean) -> String): String = xs.filter { it == \"b\" }.toString()\n", ""), ".filter("),
        (("member-property", "", "    private val any: List<String>.() -> String = { \"M1\" }\n", r#"val s = listOf(klass.name.orEmpty()).any()"#, "", ""), ".any("),
        (("top-property", "", "", r#"val s = listOf(klass.name.orEmpty()).joinToString("-")"#, "\nprivate val joinToString: List<String>.(String) -> String = { s -> \"top${s}1\" }\n", ""), ".joinToString("),
        (("alias", "import kotlin.collections.filter as firstOrNull\n", "", r#"val s = listOf(klass.name.orEmpty(), "zz").firstOrNull { it.length == 2 }"#, "", ""), ".firstOrNull("),
        (("safe", "", "", r#"val map: List<String>.((String) -> String) -> Int = { g -> 202 }
        val s = klass.name?.let { listOf(it) }?.map { it + "s" }"#, "", ""), ".map("),
        (("for-loop", "", "", r#"val fs: List<List<String>.((String) -> String) -> Int> = listOf({ g -> 505 })
        var s = ""
        for (map in fs) {
            s += listOf(klass.name.orEmpty()).map { it + "f" }.toString()
        }"#, "", ""), ".map("),
        (("when-subject", "", "", r#"val s = when (val map: List<String>.((String) -> String) -> Int = { g -> 505 }) {
            else -> listOf(klass.name.orEmpty()).map { it + "w" }.toString()
        }"#, "", ""), ".map("),
        (("member-extension-property", "", "    private val List<String>.any: () -> String get() = { \"MEP\" }\n", r#"val s = listOf(klass.name.orEmpty()).any()"#, "", ""), ".any("),
        (("capitalised-factory", "", "", r#"val map = Mapper()
        val s = listOf(klass.name.orEmpty()).map { it + "p" }"#, "\nfun Mapper(): List<String>.((String) -> String) -> Int = { g -> 707 }\n", ""), ".map("),
        (("property-not-invoked", "", "", r#"val map: Box.((String) -> String) -> String = { g -> "LOCAL" }
        val s = Box(1).map { it + "!" }"#, "\nclass Box(val map: Int)\n\nfun Box.map(f: (String) -> String): String = f(\"bx\")\n", ""), ".map("),
        (("other-file-public", "", "", r#"val s = listOf(klass.name.orEmpty(), "b").first()"#, "", "val first: List<String>.() -> String = { \"OTHER\" }\n"), ".first("),
        (("anonymous-function-top", "", "", r#"val s = listOf(klass.name.orEmpty()).last()"#, "\nprivate val last = run { fun List<String>.(): String = \"B1\" }\n", ""), ".last("),
        (("alias-of-object-property", "import com.example.rules.Obj.helper as first\n", "", r#"val s = listOf(klass.name.orEmpty()).first()"#, "\nobject Obj {\n    val helper: List<String>.() -> String = { \"A1\" }\n}\n", ""), ".first("),
    ];
    for (case, call) in shadowed {
        let name = case.0;
        let (messages, refusals) = project(case);
        assert!(messages.is_empty(), "{name}: {messages:?}");
        assert!(refusals.iter().any(|r| r.contains("StaticDispatch") && r.contains(call)), "{name}: {refusals:?}");
    }
    // Not shadowed: detekt reports these messages, and so does greenlight.
    let runs: [(Case, &str); 7] = [
        (("plain-locals", "", "", r#"val count = 7
        val map = mapOf("a" to 1)
        val filter = { s: String -> s.isEmpty() }
        val any = listOf(klass.name.orEmpty()).size + 1
        val n = listOf(klass.name.orEmpty(), "q").count { it.length > 1 }
        val m = listOf(klass.name.orEmpty()).map { it.lowercase() }.filter { it.isNotEmpty() }.any()
        val s = "$count $n $m ${map.size} ${filter("")} $any""#, "", ""), "v7 1 true 1 true 2"),
        (("untyped-call-locals", "", "", r#"val names = listOf(klass.name.orEmpty(), "zz")
        val first = names.first()
        val count = names.count()
        val last = names.last()
        val s = "$first $count $last " + names.first() + names.count { it.length == 2 } + names.last()"#, "", ""), "vFirst 2 zz First1zz"),
        (("lazy-property", "", "    private val filter by lazy { setOf(\"First\") }\n", r#"val s = listOf(klass.name.orEmpty(), "b").filter { it in filter }"#, "", ""), "v[First]"),
        (("member-wins", "", "", r#"val contains: List<String>.(String) -> Boolean = { false }
        val l: List<String> = listOf(klass.name.orEmpty())
        val s = l.contains(klass.name.orEmpty())"#, "", ""), "vtrue"),
        (("non-function-param", "", "", r#"val s = pick(listOf(klass.name.orEmpty(), "b"), 3)"#, "\nfun pick(xs: List<String>, filter: Int): List<String> = xs.filter { it == \"b\" }\n", ""), "v[b]"),
        (("nullable-function-type", "", "", r#"val map: (List<String>.((String) -> String) -> Int)? = null
        val s = listOf(klass.name.orEmpty()).map { it + "x" }"#, "", ""), "v[Firstx]"),
        (("other-file-private", "", "", r#"val s = listOf(klass.name.orEmpty(), "b").first()"#, "", "private val first: List<String>.() -> String = { \"OTHER\" }\n"), "vFirst"),
    ];
    for (case, want) in runs {
        let name = case.0;
        let (messages, refusals) = project(case);
        assert_eq!(messages, [want], "{name}: {refusals:?}");
    }
}

/// `setCharAt` and `deleteCharAt` change a top-level builder that detekt keeps from one file to
/// the next, as `append` does: the rule is refused when it is loaded.
#[test]
fn set_char_at_on_a_top_level_builder_is_shared_state() {
    for call in ["SB.setCharAt(0, 'z')", "SB.deleteCharAt(0)"] {
        let rules = SYNTH_RULES.replace(
            r#"report(Finding(Entity.atName(klass), "class ${klass.name}"))"#,
            &format!("{call}\n        report(Finding(Entity.atName(klass), \"class ${{klass.name}}\"))"),
        ) + "\nval SB = StringBuilder(\"ab\")\n";
        let root = synthetic_project("shared-set-char", &[
            ("rules/src/main/kotlin/com/example/rules/Rules.kt", &rules),
            ("src/A.kt", "class First\n"),
        ]);
        let engine = engine(&root);
        let run = engine.run();
        assert!(!run.findings.iter().any(|f| run.metas[f.rule as usize].id == "EveryClass"), "{call}");
        let loaded = engine.cfg.rulesrc_session.loaded(&engine.cfg);
        let refusals: Vec<String> = loaded.modules.iter().flat_map(|m| &m.sets).flat_map(|s| &s.rules).filter_map(|r| r.refusal()).map(|r| format!("{r:?}")).collect();
        let construct = call.trim_start_matches("SB.");
        assert!(refusals.len() == 1 && refusals[0].contains("SharedState") && refusals[0].contains(construct), "{call}: {refusals:?}");
    }
}

#[test]
fn a_rule_that_stops_on_one_file_loses_all_its_findings_and_warns_once() {
    let root = synthetic_project("stop", &[("src/A.kt", "class Good\n"), ("src/B.kt", "class Bad\n"), ("src/C.kt", "class AlsoGood\n")]);
    let engine = engine(&root);
    let run = engine.run();
    let by_rule = |id: &str| run.findings.iter().filter(|f| run.metas[f.rule as usize].id == id).count();
    assert_eq!(by_rule("Explodes"), 0, "a stopped rule reports nothing, anywhere");
    assert_eq!(by_rule("EveryClass"), 3, "the other rules of the module run on");
    let warnings = engine.cfg.rulesrc_session.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("rule sources: Synth > Explodes stopped on "), "{}", warnings[0]);
}

#[test]
fn a_psi_change_is_admitted_and_stops_the_rule_where_it_runs() {
    let rules = SYNTH_RULES.replace("listOf(::EveryClass, ::Explodes)", "listOf(::EveryClass, ::Mutates)")
        + "\nclass Mutates(config: Config) : Rule(config, \"Deletes one class\") {\n    override fun visitClass(klass: KtClass) {\n        super.visitClass(klass)\n        if (klass.name == \"Bad\") klass.delete()\n        report(Finding(Entity.atName(klass), \"kept ${klass.name}\"))\n    }\n}\n";
    let config = "Synth:\n  active: true\n  EveryClass:\n    active: true\n  Mutates:\n    active: true\n";
    let root = synthetic_project("mutation", &[("rules/src/main/kotlin/com/example/rules/Rules.kt", &rules), ("detekt.yml", config), ("src/A.kt", "class Good\n"), ("src/B.kt", "class Bad\n")]);
    let engine = engine(&root);
    let run = engine.run();
    let by_rule = |id: &str| run.findings.iter().filter(|f| run.metas[f.rule as usize].id == id).count();
    assert_eq!(by_rule("Mutates"), 0, "the rule changed the PSI: none of its findings stand");
    assert_eq!(by_rule("EveryClass"), 2);
    let warnings = engine.cfg.rulesrc_session.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("rule sources: Synth > Mutates stopped on "), "{}", warnings[0]);
}

/// A rule that changes a top-level set and undoes it before the file ends: detekt's next file sees
/// what greenlight's fresh one does, so it runs; a rule of the module stopping drops it too, since
/// that rule may have changed the set in detekt, and so does an active rule greenlight does not
/// run (refused). A refused rule that is off is no such rule.
#[test]
fn shared_state_changed_and_undone_within_a_file_runs_unless_another_rule_may_change_it() {
    let restore = "\nprivate val inFlight = mutableSetOf<String>()\n\nclass Restore(config: Config) : Rule(config, \"Changes and restores\") {\n    override fun visitClass(klass: KtClass) {\n        super.visitClass(klass)\n        val s = inFlight\n        s.add(klass.name.orEmpty())\n        report(Finding(Entity.atName(klass), \"in flight ${s.size}\"))\n        s.remove(klass.name.orEmpty())\n    }\n}\n";
    let sources = [("src/A.kt", "class Good\n"), ("src/B.kt", "class Bad\n")];
    let refused = "\nclass Refused(config: Config) : Rule(config, \"Not run here\") {\n    override fun visitClass(klass: KtClass) {\n        try {\n            report(Finding(Entity.atName(klass), \"refused\"))\n        } catch (e: IllegalStateException) {\n        }\n    }\n}\n";
    let run_with = |name: &str, others: &str| {
        let rules = SYNTH_RULES.replace("listOf(::EveryClass, ::Explodes)", &format!("listOf({others}, ::Restore)")) + restore + refused;
        let refused_on = if others.contains("::Refused") { "true" } else { "false" };
        let config = format!("{SYNTH_CONFIG}  Restore:\n    active: true\n  Refused:\n    active: {}\n", if name.ends_with("-off") { "false" } else { refused_on });
        let mut files = vec![("rules/src/main/kotlin/com/example/rules/Rules.kt", rules.as_str()), ("detekt.yml", config.as_str())];
        files.extend_from_slice(&sources);
        let root = synthetic_project(name, &files);
        let engine = engine(&root);
        let run = engine.run();
        let msgs: Vec<String> = run.findings.iter().filter(|f| run.metas[f.rule as usize].id == "Restore").map(|f| f.msg.clone()).collect();
        (msgs, engine.cfg.rulesrc_session.warnings())
    };
    let (msgs, warnings) = run_with("restore", "::EveryClass");
    assert_eq!(msgs, ["in flight 1", "in flight 1"]);
    assert!(warnings.is_empty(), "{warnings:?}");
    let (msgs, warnings) = run_with("restore-stop", "::EveryClass, ::Explodes");
    assert!(msgs.is_empty(), "{msgs:?}");
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[1].starts_with("rule sources: Synth > Restore stopped on src/A.kt: ") && warnings[1].contains("reads top-level property inFlight, which another rule (Synth > Explodes, which stopped)"), "{}", warnings[1]);
    let (msgs, warnings) = run_with("restore-refused", "::EveryClass, ::Refused");
    assert!(msgs.is_empty(), "{msgs:?}");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("rule sources: Synth > Restore stopped on src/A.kt: ") && warnings[0].contains("which another rule (Synth > Refused (") && warnings[0].contains("which greenlight does not run)"), "{}", warnings[0]);
    let (msgs, warnings) = run_with("restore-refused-off", "::EveryClass, ::Refused");
    assert_eq!(msgs, ["in flight 1", "in flight 1"]);
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn a_file_with_syntax_errors_is_not_run() {
    let root = synthetic_project("syntax", &[("src/A.kt", "class Good\n"), ("src/Broken.kt", "class Broken {\n    fun (\n")]);
    let engine = engine(&root);
    let run = engine.run();
    let files: Vec<&str> = run.findings.iter().filter(|f| run.metas[f.rule as usize].id == "EveryClass").map(|f| run.files[f.file as usize].rel.as_str()).collect();
    assert_eq!(files, ["src/A.kt"]);
    assert!(engine.cfg.rulesrc_session.warnings().is_empty());
    // Two rules would have run on it: one note, one file.
    assert_eq!(engine.cfg.rulesrc_session.notes(), ["rule sources: no source rule runs on 1 file with syntax errors (src/Broken.kt); detekt may report there"]);
}

/// `check` says, once, how many files no source rule ran on for their syntax errors and which is
/// the first; stdout, the exit code and `--quiet` are as for the other notes.
#[test]
fn check_notes_the_files_with_syntax_errors_source_rules_skip() {
    let note = "greenlight: note: rule sources: no source rule runs on";
    let check = |root: &Path, extra: &[&str]| {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_greenlight"))
            .args(["check", "--no-baseline", "--format", "json"])
            .args(extra)
            .current_dir(root)
            .env_remove("GITHUB_ACTIONS")
            .env("GREENLIGHT_CACHE_DIR", root.join("cache"))
            .output()
            .unwrap();
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    let good = [("src/A.kt", "class Good\n"), ("src/C.kt", "class AlsoGood\n")];
    let mut sources = good.to_vec();
    sources.push(("src/B.kt", "class Broken {\n    fun (\n"));
    let root = synthetic_project("syntax-note", &sources);
    let (code, out, err) = check(&root, &[]);
    assert_eq!(code, 1, "{out}\n{err}");
    let lines: Vec<&str> = err.lines().filter(|l| l.starts_with(note)).collect();
    assert_eq!(lines, ["greenlight: note: rule sources: no source rule runs on 1 file with syntax errors (src/B.kt); detekt may report there"], "{err}");
    assert!(!err.contains("greenlight: warning"), "{err}");
    for name in ["class Good", "fine Good", "class AlsoGood", "fine AlsoGood"] {
        assert!(out.contains(&format!("\"{name}\"")), "{name}: {out}");
    }
    assert!(!out.contains("src/B.kt") && !out.contains("Broken"), "{out}");
    let (quiet_code, quiet_out, quiet_err) = check(&root, &["--quiet"]);
    assert_eq!((quiet_code, quiet_out.as_str()), (code, out.as_str()));
    assert!(!quiet_err.contains(note), "{quiet_err}");
    let _ = std::fs::remove_dir_all(&root);
    // No broken file: no note, the same findings.
    let root = synthetic_project("syntax-note-clean", &good);
    let (clean_code, clean_out, clean_err) = check(&root, &[]);
    assert_eq!((clean_code, clean_out.as_str()), (code, out.as_str()));
    assert!(!clean_err.contains(note), "{clean_err}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A module's own `isOverride()` (here deliberately inverted, so the binding shows) and detekt's
/// `dev.detekt.psi.isOverride()`: a file that does not import detekt's calls the module's (it is
/// the only one Kotlin sees); a file that imports it explicitly calls detekt's (an explicit
/// import beats the file's package).
#[test]
fn a_modules_own_is_override_binds_unless_detekts_is_imported() {
    let helper = "package com.example.rules\n\nimport org.jetbrains.kotlin.lexer.KtTokens\nimport org.jetbrains.kotlin.psi.KtModifierListOwner\n\ninternal fun KtModifierListOwner.isOverride(): Boolean = !hasModifier(KtTokens.OVERRIDE_KEYWORD)\n";
    let rule = |name: &str, imports: &str| format!("package com.example.rules\n\nimport dev.detekt.api.Config\nimport dev.detekt.api.Entity\nimport dev.detekt.api.Finding\nimport dev.detekt.api.Rule\n{imports}import org.jetbrains.kotlin.psi.KtNamedFunction\n\nclass {name}(config: Config) : Rule(config, \"d\") {{\n    override fun visitNamedFunction(function: KtNamedFunction) {{\n        super.visitNamedFunction(function)\n        if (function.isOverride()) report(Finding(Entity.atName(function), \"{name} ${{function.name}}\"))\n    }}\n}}\n");
    let provider = SYNTH_RULES.replace("listOf(::EveryClass, ::Explodes)", "listOf(::EveryClass, ::Helper, ::Imported)");
    let helper_rule = rule("Helper", "");
    let imported_rule = rule("Imported", "import dev.detekt.psi.isOverride\n");
    let config = format!("{SYNTH_CONFIG}  Helper:\n    active: true\n  Imported:\n    active: true\n");
    let root = synthetic_project(
        "is-override",
        &[
            ("rules/src/main/kotlin/com/example/rules/Rules.kt", provider.as_str()),
            ("rules/src/main/kotlin/com/example/rules/Psi.kt", helper),
            ("rules/src/main/kotlin/com/example/rules/Helper.kt", helper_rule.as_str()),
            ("rules/src/main/kotlin/com/example/rules/Imported.kt", imported_rule.as_str()),
            ("detekt.yml", config.as_str()),
            ("src/A.kt", "open class Base {\n    open fun f() {}\n}\n\nclass Derived : Base() {\n    override fun f() {}\n\n    fun g() {}\n}\n"),
        ],
    );
    let engine = engine(&root);
    let run = engine.run();
    let mut msgs: Vec<String> = run.findings.iter().filter(|f| run.metas[f.rule as usize].id != "EveryClass").map(|f| f.msg.clone()).collect();
    msgs.sort();
    let warnings = engine.cfg.rulesrc_session.warnings();
    assert!(warnings.is_empty(), "{warnings:?}");
    // The module's (inverted): the functions without `override`; detekt's: the one with it.
    assert_eq!(msgs, ["Helper f", "Helper g", "Imported f"]);
}

#[test]
fn a_stop_in_a_detekt_set_run_drops_the_rule_everywhere_and_warns_once() {
    let toml = "exclude = [\"rules/**\"]\n\n[detekt]\nconfig = \"detekt.yml\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\n\n[[detekt.sets]]\ninclude = [\"src/other/**\"]\nconfig = \"detekt.yml\"\n";
    let root = synthetic_project("sets-stop", &[("src/A.kt", "class Good\n"), ("src/other/B.kt", "class Bad\n")]);
    std::fs::write(root.join("greenlight.toml"), toml).unwrap();
    let engine = engine(&root);
    let run = engine.run();
    assert_eq!(run.findings.iter().filter(|f| run.metas[f.rule as usize].id == "Explodes").count(), 0);
    assert_eq!(engine.cfg.rulesrc_session.warnings().len(), 1);
}

/// The probe rule sets of `tools/rulesrc/probe` (visit order, pruning, entities, one rule
/// instance per run, options, default activation, and the configuration probe: severity,
/// aliases, `ignoreAnnotated`, excludes, `@Suppress` by set, `--all-rules`), against what
/// `tools/rulesrc/run-probes.sh` recorded from each detekt release in
/// `tests/fixtures/rulesrc/_probe/<version>/`.
fn probe_project(version: &str, label: &str, rules: &str, src: &str, config: Option<&str>, upon: bool, all_rules: bool) -> PathBuf {
    let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/rulesrc/probe");
    let root = std::env::temp_dir().join(format!("greenlight-rulesrc-probe-{}-{version}-{label}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&probe.join(rules), &root.join("rules"));
    copy_dir(&probe.join(src), &root.join(src));
    let root = greenlight::paths::canonical(&root).unwrap();
    let mut toml = String::from("exclude = [\"rules/**\", \"*.xml\", \"*.yml\"]\n\n[detekt]\n");
    if let Some(c) = config {
        std::fs::copy(probe.join(c), root.join("detekt.yml")).unwrap();
        toml.push_str("config = \"detekt.yml\"\n");
    }
    toml.push_str(&format!("build-upon-default-config = {upon}\nall-rules = {all_rules}\nrule-sources = [\"rules\"]\n"));
    if version.starts_with("2.0.0-alpha") {
        toml.push_str(&format!("config-version = \"{version}\"\n"));
    }
    std::fs::write(root.join("greenlight.toml"), toml).unwrap();
    root
}

fn check_probe(version: &str) -> Vec<String> {
    let one = version.starts_with("1.");
    let (main, main_cfg, cfg_rules, cfg_cfg) = if one { ("detekt1", "detekt1.yml", "config1", "config1.yml") } else { ("detekt2", "detekt2.yml", "config2", "config2.yml") };
    let golden = base().join("_probe").join(version);
    // (label, rules, input, configuration, build upon default, all rules, expected, baseline)
    let runs: [(&str, &str, &str, Option<&str>, bool, bool, PathBuf, Option<PathBuf>); 7] = [
        ("main", main, "src", Some(main_cfg), false, false, golden.join("expected.xml"), Some(golden.join("baseline.xml"))),
        ("upon", main, "src", Some(main_cfg), true, false, golden.join("expected-build-upon-default.xml"), None),
        ("empty", main, "src", Some("empty.yml"), false, false, golden.join("expected-empty.xml"), None),
        ("empty-upon", main, "src", Some("empty.yml"), true, false, golden.join("expected-empty-build-upon-default.xml"), None),
        ("no-config", main, "src", None, false, false, golden.join("expected-no-config.xml"), None),
        ("config", cfg_rules, "config-src", Some(cfg_cfg), false, false, golden.join("config/expected.xml"), Some(golden.join("config/baseline.xml"))),
        ("config-all", cfg_rules, "config-src", Some(cfg_cfg), false, true, golden.join("config/expected-all-rules.xml"), None),
    ];
    let mut failures = Vec::new();
    for (label, rules, src, config, upon, all, expected_xml, baseline) in runs {
        let name = format!("_probe {label} ({version})");
        let root = probe_project(version, label, rules, src, config, upon, all);
        let mut expected = oracle::read_detekt(&expected_xml, &root).unwrap();
        // `ProbeStateful` prints the shape of `virtualFilePath` (and `KtFile.name` in 1.23.8:
        // `abs:` when it starts with `/`), recorded on a Unix host; on Windows the path starts
        // with a drive letter, so only the rest of the message is compared there.
        let host_neutral = |m: &mut String| {
            if cfg!(windows) {
                let cut = if one { m.find(" name=").filter(|_| m.contains(" vfPath=")) } else { None }.or_else(|| m.find(" vfPath="));
                if let Some(i) = cut {
                    m.truncate(i);
                }
            }
        };
        expected.iter_mut().for_each(|e| host_neutral(&mut e.msg));
        // The probe ran with `--disable-default-rulesets`: only the module's rules.
        let mut engine = engine(&root);
        for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
            if !greenlight::rulesrc::run::is_source_meta(m) {
                st.active = false;
            }
        }
        let mut run = engine.run();
        run.findings.iter_mut().for_each(|f| host_neutral(&mut f.msg));
        failures.extend(differences(&run, &expected, &name));
        let warnings = engine.cfg.rulesrc_session.warnings();
        if !warnings.is_empty() {
            failures.push(format!("{name}: a source rule stopped: {warnings:?}"));
        }
        if let Some(b) = baseline {
            failures.extend(baseline_failures(&root, &engine, &run, &b, &name, &[]));
        }
    }
    failures
}

#[test]
fn the_probe_rule_sets_match_what_each_detekt_release_recorded() {
    let mut failures = Vec::new();
    for version in ["2.0.0-alpha.7", "2.0.0-alpha.5", "1.23.8"] {
        failures.extend(check_probe(version));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The `by config(default) { transform }` probe (`probe/transform2`, `PROBE-FINDINGS.md` 11.4):
/// the transform runs on the configured value and on the default.
fn check_transform_probe(version: &str) -> Vec<String> {
    let golden = base().join("_probe").join(version).join("transform");
    let runs = [("transform", "transform2.yml", golden.join("expected.xml"), Some(golden.join("baseline.xml"))), ("transform-defaults", "transform2-defaults.yml", golden.join("expected-defaults.xml"), None)];
    let mut failures = Vec::new();
    for (label, config, expected_xml, baseline) in runs {
        let name = format!("_probe {label} ({version})");
        let root = probe_project(version, label, "transform2", "transform-src", Some(config), false, false);
        let expected = oracle::read_detekt(&expected_xml, &root).unwrap();
        let mut engine = engine(&root);
        for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
            if !greenlight::rulesrc::run::is_source_meta(m) {
                st.active = false;
            }
        }
        let run = engine.run();
        failures.extend(differences(&run, &expected, &name));
        let warnings = engine.cfg.rulesrc_session.warnings();
        if !warnings.is_empty() {
            failures.push(format!("{name}: a source rule stopped: {warnings:?}"));
        }
        if let Some(b) = baseline {
            failures.extend(baseline_failures(&root, &engine, &run, &b, &name, &[]));
        }
    }
    failures
}

#[test]
fn a_config_delegate_with_a_transform_reads_what_detekt_reads() {
    let mut failures = Vec::new();
    for version in ["2.0.0-alpha.7", "2.0.0-alpha.5"] {
        failures.extend(check_transform_probe(version));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// One typed probe run (`probe/typed2`, `PROBE-FINDINGS.md` 11) with `type-resolution` set: the
/// engine after the run, the run, and the expected findings.
fn typed_probe_run(version: &str, label: &str, src: &str, resolution: &str) -> (PathBuf, Engine, Run) {
    typed_probe_run_with(version, label, "typed2", src, "typed2.yml", resolution)
}

fn typed_probe_run_with(version: &str, label: &str, rules: &str, src: &str, config: &str, resolution: &str) -> (PathBuf, Engine, Run) {
    let root = probe_project(version, label, rules, src, Some(config), false, false);
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    std::fs::write(root.join("greenlight.toml"), toml.replace("[detekt]\n", &format!("[detekt]\ntype-resolution = \"{resolution}\"\n"))).unwrap();
    let mut engine = engine(&root);
    for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
        if !greenlight::rulesrc::run::is_source_meta(m) {
            st.active = false;
        }
    }
    let run = engine.run();
    (root, engine, run)
}

/// `typed_probe_run`, full mode, with the libraries of the list `classpath`.
fn typed_probe_run_with_classpath(version: &str, label: &str, src: &str, classpath: &Path) -> (PathBuf, Engine, Run) {
    let root = probe_project(version, label, "typed2", src, Some("typed2.yml"), false, false);
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    std::fs::write(root.join("greenlight.toml"), toml.replace("[detekt]\n", "[detekt]\ntype-resolution = \"full\"\n")).unwrap();
    let mut cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    cfg.lint_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.read_classpath_file(classpath);
    cfg.lib_cache = None;
    let mut engine = Engine::new(cfg);
    assert!(engine.config_errors.is_empty(), "{:?}", engine.config_errors);
    for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
        if !greenlight::rulesrc::run::is_source_meta(m) {
            st.active = false;
        }
    }
    let run = engine.run();
    (root, engine, run)
}

/// greenlight against detekt where a typed rule may withhold: every greenlight finding is one of
/// detekt's (file, line, column, rule, message), never one more; in a file where no rule withheld
/// anything, exactly detekt's. Returns the failures and how many of detekt's findings matched.
fn typed_differences(engine: &Engine, run: &Run, expected: &[oracle::Expected], label: &str) -> (Vec<String>, usize) {
    let mut failures = Vec::new();
    let key = |file: &str, line: u32, col: u32, rule: &str, msg: &str| format!("{file}:{line}:{col} {rule}: {msg}");
    let mut want: Vec<String> = expected.iter().map(|e| key(&e.file, e.line, e.col, &e.rule, &e.msg)).collect();
    want.sort();
    let mut got: Vec<(String, String, String)> = run
        .findings
        .iter()
        .map(|f| {
            let file = run.files[f.file as usize].rel.clone();
            let rule = run.metas[f.rule as usize].id.to_string();
            (key(&file, f.line, f.col, &rule, &f.msg), file, rule)
        })
        .collect();
    got.sort();
    let mut matched = 0;
    for (k, _, _) in &got {
        match want.binary_search(k) {
            Ok(_) => matched += 1,
            Err(_) => failures.push(format!("{label}: extra (detekt does not report it): {k}")),
        }
    }
    let session = &engine.cfg.rulesrc_session;
    for e in expected {
        let k = key(&e.file, e.line, e.col, &e.rule, &e.msg);
        if got.iter().any(|(g, _, _)| *g == k) {
            continue;
        }
        if !session.withheld_on(&e.file, &e.rule) {
            failures.push(format!("{label}: missed where nothing was withheld: {k}"));
        } else if std::env::var_os("GREENLIGHT_TYPED_PROBE_DEBUG").is_some() {
            eprintln!("withheld: {k}");
        }
    }
    (failures, matched)
}

fn check_typed_probe(version: &str) -> Vec<String> {
    let golden = base().join("_probe").join(version).join("typed");
    let mut failures = Vec::new();
    // Full: a subset of detekt's, exact where nothing is withheld; the baseline entries of what
    // greenlight reports are detekt's.
    let name = format!("_probe typed ({version})");
    let (root, engine, run) = typed_probe_run(version, "typed", "typed-src", "full");
    let expected = oracle::read_detekt(&golden.join("expected.xml"), &root).unwrap();
    let (f, matched) = typed_differences(&engine, &run, &expected, &name);
    failures.extend(f);
    let warnings = engine.cfg.rulesrc_session.warnings();
    if !warnings.is_empty() {
        failures.push(format!("{name}: a source rule stopped: {warnings:?}"));
    }
    // What greenlight answers for certain with no classpath: 656 of detekt's 831 (written types,
    // literals, the Booleans it infers). Fewer is a regression; more, raise the floor.
    if matched < 656 {
        failures.push(format!("{name}: only {matched} of detekt's {} findings reported", expected.len()));
    }
    // Every rule reports, and BooleanPropertyNaming's template reports what detekt reports on the
    // written and literal Booleans.
    for rule in ["ProbeReturnType", "ProbeNotBoolean", "ProbeNullable", "ProbeClassIdForms", "ProbeBooleanNaming", "ProbeDeclarationHelper", "ProbeDeclarationHelperExpr"] {
        if !run.findings.iter().any(|f| run.metas[f.rule as usize].id == rule) {
            failures.push(format!("{name}: {rule} reports nothing"));
        }
    }
    let notes = engine.cfg.rulesrc_session.notes();
    if std::env::var_os("GREENLIGHT_TYPED_PROBE_DEBUG").is_some() {
        eprintln!("notes: {notes:#?}");
    }
    if notes.is_empty() {
        failures.push(format!("{name}: nothing withheld, though the probe has inferred and platform types"));
    }
    // The baseline: each entry of a finding greenlight reports names it.
    failures.extend(typed_baseline_failures(&root, &engine, &run, &golden.join("baseline.xml"), &name));
    // Light: detekt runs no RequiresAnalysisApi rule; nor does greenlight with type resolution off.
    let name = format!("_probe typed light ({version})");
    let (root, engine, run) = typed_probe_run(version, "typed-light", "typed-src", "off");
    let expected = oracle::read_detekt(&golden.join("expected-light.xml"), &root).unwrap();
    failures.extend(differences(&run, &expected, &name));
    if !engine.cfg.rulesrc_session.warnings().is_empty() {
        failures.push(format!("{name}: {:?}", engine.cfg.rulesrc_session.warnings()));
    }
    // Unresolved names: detekt calls an error type not Boolean (and a negated rule reports it);
    // greenlight withholds.
    let name = format!("_probe typed broken ({version})");
    let (root, engine, run) = typed_probe_run(version, "typed-broken", "typed-broken-src", "full");
    let expected = oracle::read_detekt(&golden.join("expected-broken.xml"), &root).unwrap();
    failures.extend(typed_differences(&engine, &run, &expected, &name).0);
    for (file, rule, msg) in [("typed-broken-src/Broken.kt", "ProbeNotBoolean", "not Boolean: unresolvedType"), ("typed-broken-src/Broken.kt", "ProbeNotBoolean", "not Boolean: flag")] {
        if run.findings.iter().any(|f| run.files[f.file as usize].rel == file && run.metas[f.rule as usize].id == rule && f.msg == msg) {
            failures.push(format!("{name}: reports `{msg}`, an unresolved type"));
        }
    }
    // Rules that carry state from one visit to the next (`probe/typed2-state`): a node whose type
    // greenlight cannot tell is not withheld alone, since the rest of its visit (which detekt
    // runs) changes what later visits and the file hook report; the whole file is withheld.
    let name = format!("_probe typed state ({version})");
    let (root, engine, run) = typed_probe_run_with(version, "typed-state", "typed2-state", "typed-state-src", "typed2-state.yml", "full");
    let expected = oracle::read_detekt(&golden.join("expected-state.xml"), &root).unwrap();
    failures.extend(typed_differences(&engine, &run, &expected, &name).0);
    let warnings = engine.cfg.rulesrc_session.warnings();
    if !warnings.is_empty() {
        failures.push(format!("{name}: a source rule stopped: {warnings:?}"));
    }
    // With the classpath detekt had (kotlin-stdlib, coroutines, java.base): a Java member's type
    // parameter bound to `Boolean` is `Boolean!` (`AtomicReference(true).get()`), no class type to
    // the Analysis API, where the resolver binds it to `kotlin.Boolean`; never one more finding.
    match std::env::var_os("GREENLIGHT_TEST_CLASSPATH") {
        Some(cp) => {
            for (label, src, expected) in [("typed-cp", "typed-src", "expected.xml"), ("typed-platform", "typed-platform-src", "expected-platform.xml")] {
                let name = format!("_probe {label} ({version})");
                let (root, engine, run) = typed_probe_run_with_classpath(version, label, src, Path::new(&cp));
                let expected = oracle::read_detekt(&golden.join(expected), &root).unwrap();
                let (f, matched) = typed_differences(&engine, &run, &expected, &name);
                failures.extend(f);
                let warnings = engine.cfg.rulesrc_session.warnings();
                if !warnings.is_empty() {
                    failures.push(format!("{name}: a source rule stopped: {warnings:?}"));
                }
                if matched == 0 {
                    failures.push(format!("{name}: nothing of detekt's reported"));
                }
            }
        }
        None if std::env::var_os("GREENLIGHT_REQUIRE_CLASSPATH").is_some() => failures.push(format!("_probe typed ({version}): GREENLIGHT_TEST_CLASSPATH is not set")),
        None => eprintln!("_probe typed ({version}): the classpath runs skipped (GREENLIGHT_TEST_CLASSPATH is not set)"),
    }
    let session = &engine.cfg.rulesrc_session;
    for (file, rule) in [("typed-state-src/First.kt", "ProbeFirstBoolean"), ("typed-state-src/Count.kt", "ProbeAllBoolean"), ("typed-state-src/Inferred.kt", "ProbeNoBoolean")] {
        if !session.withheld_on(file, rule) {
            failures.push(format!("{name}: {rule} withheld nothing on {file} (greenlight now types the JDK call: pick another)"));
        }
        if run.findings.iter().any(|f| run.files[f.file as usize].rel == file && run.metas[f.rule as usize].id == rule) {
            failures.push(format!("{name}: {rule} reports on {file}, past a node it withheld"));
        }
    }
    failures
}

/// detekt's baseline over the typed probe: every entry of a finding greenlight reports is matched
/// by it (the entries of withheld findings are held, not judged).
fn typed_baseline_failures(root: &Path, engine: &Engine, run: &Run, baseline: &Path, label: &str) -> Vec<String> {
    let active = |o: Origin, id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| origin_is(m, o) && m.id == id && st.active);
    let out = root.join("imported-baseline.xml");
    let _ = std::fs::remove_file(&out);
    if let Err(e) = baseline_import::import(run, root, &[baseline.to_string_lossy().into_owned()], &out, &active) {
        return vec![format!("{label}: baseline: {e}")];
    }
    // The imported baseline holds, as greenlight's fingerprints, each finding an entry matched.
    let imported = greenlight::baseline::Baseline::load(&out).unwrap();
    let (fresh, _) = imported.diff(run);
    fresh.iter().map(|&i| {
        let f = &run.findings[i];
        format!("{label}: baseline: no entry of detekt's names {}:{} {} {}", run.files[f.file as usize].rel, f.line, run.metas[f.rule as usize].id, f.msg)
    }).collect()
}

/// The symbol probe (`probe/typed2-symbol` over `probe/typed-symbol-src`, `PROBE-FINDINGS.md`
/// 11.9): `KtParameter.symbol` and `mainReference.resolveToSymbol()`. Every greenlight finding is
/// one of detekt's, exact where nothing is withheld; the findings that need the identity of a
/// declaration (same-named parameters, a local `val`, a lambda and a `for` variable in nested
/// scopes) are reported, so the test cannot pass by withholding everything.
fn check_symbol_probe(version: &str) -> Vec<String> {
    let golden = base().join("_probe").join(version).join("typed");
    let mut failures = Vec::new();
    let must = [
        // The issue: the parameter named `input`, not the one named `value`.
        ("typed-symbol-src/Issue.kt", 3, 10, "ParameterCheck", "Avoid input"),
        ("typed-symbol-src/Kinds.kt", 3, 11, "ParameterCheck", "Avoid input"),
        ("typed-symbol-src/Kinds.kt", 21, 25, "ProbeParameterName", "parameter symbol <unused var>"),
        ("typed-symbol-src/Kinds.kt", 20, 31, "ProbeParameterName", "parameter symbol <destruct>"),
        ("typed-symbol-src/Kinds.kt", 43, 19, "ProbeParameterName", "parameter symbol in put"),
        // A parameter used before a local `val` of the same name shadows it (the use after it
        // resolves to the `val`: no finding there, `References.kt:10:9`).
        ("typed-symbol-src/References.kt", 8, 9, "ProbeArgumentIsParameter", "argument name is a parameter of shadowLocal"),
        ("typed-symbol-src/References.kt", 10, 9, "ProbeArgumentDeclaration", "argument name resolves to no parameter"),
        // A lambda parameter shadows the function's in the lambda, not after it.
        ("typed-symbol-src/References.kt", 15, 39, "ProbeArgumentDeclaration", "argument name resolves to the parameter at offset 219"),
        ("typed-symbol-src/References.kt", 17, 31, "ProbeArgumentIsParameter", "argument name is a parameter of shadowLambda"),
        // Nested functions, each with a parameter `name`: the inner one's in it (and not the
        // outer's), the outer's outside it.
        ("typed-symbol-src/References.kt", 22, 13, "ProbeArgumentOwner", "argument name is a parameter of inner (depth 0)"),
        ("typed-symbol-src/References.kt", 24, 9, "ProbeArgumentOwner", "argument name is a parameter of outer (depth 0)"),
        ("typed-symbol-src/References.kt", 25, 11, "ProbeArgumentIsParameter", "argument name is a parameter of outer"),
        // A `for` variable and a `catch` parameter shadow the function's in their bodies.
        ("typed-symbol-src/References.kt", 29, 33, "ProbeArgumentDeclaration", "argument name resolves to the parameter at offset 464"),
        ("typed-symbol-src/References.kt", 30, 9, "ProbeArgumentIsParameter", "argument name is a parameter of loops"),
        ("typed-symbol-src/References.kt", 37, 13, "ProbeArgumentDeclaration", "argument error resolves to the parameter at offset 581"),
        ("typed-symbol-src/References.kt", 42, 20, "ProbeArgumentDeclaration", "argument plain resolves to the parameter at offset 660"),
        ("typed-symbol-src/References.kt", 49, 36, "ProbeArgumentIsParameter", "argument held is a parameter of member"),
    ];
    let has = |run: &Run, (file, line, col, rule, msg): (&str, u32, u32, &str, &str)| run.findings.iter().any(|f| run.files[f.file as usize].rel == file && f.line == line && f.col == col && run.metas[f.rule as usize].id == rule && f.msg == msg);
    let mut runs = vec![("typed-symbol", "typed-symbol-src", "expected-symbol-no-classpath.xml", None), ("typed-symbol-broken", "typed-symbol-broken-src", "expected-symbol-broken.xml", None)];
    match std::env::var_os("GREENLIGHT_TEST_CLASSPATH") {
        Some(cp) => runs.push(("typed-symbol-cp", "typed-symbol-src", "expected-symbol.xml", Some(PathBuf::from(cp)))),
        None if std::env::var_os("GREENLIGHT_REQUIRE_CLASSPATH").is_some() => failures.push(format!("_probe typed-symbol ({version}): GREENLIGHT_TEST_CLASSPATH is not set")),
        None => eprintln!("_probe typed-symbol ({version}): the classpath run skipped (GREENLIGHT_TEST_CLASSPATH is not set)"),
    }
    for (label, src, expected, classpath) in runs {
        let name = format!("_probe {label} ({version})");
        let (root, engine, run) = match &classpath {
            Some(cp) => typed_probe_run_with_rules_and_classpath(version, label, "typed2-symbol", src, "typed2-symbol.yml", cp),
            None => typed_probe_run_with(version, label, "typed2-symbol", src, "typed2-symbol.yml", "full"),
        };
        let expected = oracle::read_detekt(&golden.join(expected), &root).unwrap();
        failures.extend(typed_differences(&engine, &run, &expected, &name).0);
        let warnings = engine.cfg.rulesrc_session.warnings();
        if !warnings.is_empty() {
            failures.push(format!("{name}: a source rule stopped: {warnings:?}"));
        }
        if src == "typed-symbol-src" {
            for m in must {
                if !has(&run, m) {
                    failures.push(format!("{name}: does not report {}:{}:{} {}: {}", m.0, m.1, m.2, m.3, m.4));
                }
            }
            // An `it`, a property and a library or top-level name are withheld, never answered.
            if engine.cfg.rulesrc_session.notes().is_empty() {
                failures.push(format!("{name}: nothing withheld, though the probe has `it`, properties and library names"));
            }
        } else {
            // An unresolved name (`missingName`, detekt: no symbol) is withheld: nothing on it.
            if run.findings.iter().any(|f| f.msg.contains("missingName")) {
                failures.push(format!("{name}: reports on an unresolved name"));
            }
            if !engine.cfg.rulesrc_session.withheld_on("typed-symbol-broken-src/Broken.kt", "ProbeArgumentDeclaration") || engine.cfg.rulesrc_session.notes().is_empty() {
                failures.push(format!("{name}: the unresolved name is not withheld, or no note says so"));
            }
            if !has(&run, ("typed-symbol-broken-src/Broken.kt", 5, 12, "ParameterCheck", "Avoid input")) {
                failures.push(format!("{name}: no finding on a parameter of an unresolved type"));
            }
        }
    }
    failures
}

/// `typed_probe_run_with`, full mode, with the libraries of the list `classpath`.
fn typed_probe_run_with_rules_and_classpath(version: &str, label: &str, rules: &str, src: &str, config: &str, classpath: &Path) -> (PathBuf, Engine, Run) {
    let root = probe_project(version, label, rules, src, Some(config), false, false);
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    std::fs::write(root.join("greenlight.toml"), toml.replace("[detekt]\n", "[detekt]\ntype-resolution = \"full\"\n")).unwrap();
    let mut cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    cfg.lint_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.read_classpath_file(classpath);
    cfg.lib_cache = None;
    let mut engine = Engine::new(cfg);
    assert!(engine.config_errors.is_empty(), "{:?}", engine.config_errors);
    for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
        if !greenlight::rulesrc::run::is_source_meta(m) {
            st.active = false;
        }
    }
    let run = engine.run();
    (root, engine, run)
}

/// The call probe (`probe/typed2-call` over `probe/typed-symbol-src` and `probe/typed-call-src`,
/// `PROBE-FINDINGS.md` 11.10): `resolveToCall()`, `successfulVariableAccessCall()` and its
/// `symbol`. Every greenlight finding is one of detekt's, exact where nothing is withheld; the
/// findings that need a declaration's identity (same-named declarations in nested scopes) and the
/// positions the probe measured are reported, so the test cannot pass by withholding everything.
fn check_call_probe(version: &str) -> Vec<String> {
    let golden = base().join("_probe").join(version).join("typed");
    let mut failures = Vec::new();
    let must: &[(&str, u32, u32, &str, &str)] = &[
        // The issue: the read of `input`, not of `value`.
        ("typed-symbol-src/Issue.kt", 3, 27, "ParameterCheck", "Read of input"),
        ("typed-symbol-src/Kinds.kt", 3, 40, "ParameterCheck", "Read of input"),
        ("typed-symbol-src/Issue.kt", 4, 28, "ProbeAccessName", "reads value"),
        // A parameter read before a local `val` of the same name, and the local after it.
        ("typed-symbol-src/References.kt", 8, 9, "ProbeAccessIsParameter", "reads a parameter of shadowLocal"),
        ("typed-symbol-src/References.kt", 10, 9, "ProbeAccessDeclaration", "name reads no parameter"),
        ("typed-symbol-src/References.kt", 10, 9, "ProbeAccessName", "reads name"),
        // A lambda parameter shadows the function's in the lambda, not after it.
        ("typed-symbol-src/References.kt", 15, 39, "ProbeAccessDeclaration", "name reads the parameter at offset 219"),
        ("typed-symbol-src/References.kt", 17, 31, "ProbeAccessIsParameter", "reads a parameter of shadowLambda"),
        // Nested functions, each with a parameter `name`.
        ("typed-symbol-src/References.kt", 22, 13, "ProbeAccessIsParameter", "reads a parameter of inner"),
        ("typed-symbol-src/References.kt", 24, 9, "ProbeAccessIsParameter", "reads a parameter of outer"),
        // A `for` variable and a `catch` parameter shadow the function's in their bodies.
        ("typed-symbol-src/References.kt", 29, 33, "ProbeAccessDeclaration", "name reads the parameter at offset 464"),
        ("typed-symbol-src/References.kt", 30, 9, "ProbeAccessIsParameter", "reads a parameter of loops"),
        ("typed-symbol-src/References.kt", 37, 13, "ProbeAccessDeclaration", "error reads the parameter at offset 581"),
        // A destructuring entry, a `when` subject, a constructor's plain parameter from the body.
        ("typed-symbol-src/References.kt", 70, 9, "ProbeAccessName", "reads a"),
        ("typed-symbol-src/References.kt", 75, 22, "ProbeAccessName", "reads s"),
        ("typed-symbol-src/References.kt", 42, 20, "ProbeAccessDeclaration", "plain reads the parameter at offset 660"),
        // The same symbol as the reference's.
        ("typed-symbol-src/Issue.kt", 3, 27, "ProbeAccessSameAsReference", "access symbol same as reference: true"),
        // An assignment to a local `var` (a write access), a read in a compound assignment.
        ("typed-call-src/Positions.kt", 104, 5, "ProbeAccessName", "reads shadow"),
        ("typed-call-src/Positions.kt", 105, 5, "ProbeAccessName", "reads shadow"),
        // A constructor parameter seen from a property of its own name's initializer.
        ("typed-call-src/Positions.kt", 110, 17, "ParameterCheck", "Read of input"),
        // Positions the probe measured: a template, `!!`, a `when` subject, a `for` range, `throw`.
        ("typed-call-src/Positions.kt", 32, 11, "ParameterCheck", "Read of input"),
        ("typed-call-src/Positions.kt", 33, 9, "ParameterCheck", "Read of input"),
        ("typed-call-src/Positions.kt", 41, 11, "ParameterCheck", "Read of input"),
        ("typed-call-src/Positions.kt", 90, 15, "ProbeAccessName", "reads items"),
        ("typed-call-src/Positions.kt", 99, 22, "ProbeAccessName", "reads e"),
        ("typed-call-src/Positions.kt", 126, 5, "ParameterCheck", "Read of input"),
        ("typed-call-src/Positions.kt", 127, 17, "ProbeAccessName", "reads n"),
    ];
    let has = |run: &Run, (file, line, col, rule, msg): (&str, u32, u32, &str, &str)| run.findings.iter().any(|f| run.files[f.file as usize].rel == file && f.line == line && f.col == col && run.metas[f.rule as usize].id == rule && f.msg == msg);
    let mut runs = vec![
        ("typed-call", "typed-symbol-src", "expected-call-no-classpath.xml", None),
        ("typed-call-positions", "typed-call-src", "expected-call-positions-no-classpath.xml", None),
        ("typed-call-broken", "typed-symbol-broken-src", "expected-call-broken.xml", None),
    ];
    match std::env::var_os("GREENLIGHT_TEST_CLASSPATH") {
        Some(cp) => {
            runs.push(("typed-call-cp", "typed-symbol-src", "expected-call.xml", Some(PathBuf::from(&cp))));
            runs.push(("typed-call-positions-cp", "typed-call-src", "expected-call-positions.xml", Some(PathBuf::from(&cp))));
        }
        None if std::env::var_os("GREENLIGHT_REQUIRE_CLASSPATH").is_some() => failures.push(format!("_probe typed-call ({version}): GREENLIGHT_TEST_CLASSPATH is not set")),
        None => eprintln!("_probe typed-call ({version}): the classpath runs skipped (GREENLIGHT_TEST_CLASSPATH is not set)"),
    }
    for (label, src, expected, classpath) in runs {
        let name = format!("_probe {label} ({version})");
        let (root, engine, run) = match &classpath {
            Some(cp) => typed_probe_run_with_rules_and_classpath(version, label, "typed2-call", src, "typed2-call.yml", cp),
            None => typed_probe_run_with(version, label, "typed2-call", src, "typed2-call.yml", "full"),
        };
        let expected = oracle::read_detekt(&golden.join(expected), &root).unwrap();
        let (f, matched) = typed_differences(&engine, &run, &expected, &name);
        failures.extend(f);
        if std::env::var_os("GREENLIGHT_TYPED_PROBE_DEBUG").is_some() {
            eprintln!("{name}: {matched} of {} reported", expected.len());
        }
        let warnings = engine.cfg.rulesrc_session.warnings();
        if !warnings.is_empty() {
            failures.push(format!("{name}: a source rule stopped: {warnings:?}"));
        }
        if src == "typed-symbol-broken-src" {
            // An unresolved name (detekt: an error call info, no variable access) is withheld.
            if run.findings.iter().any(|f| f.msg.contains("missingName")) {
                failures.push(format!("{name}: reports on an unresolved name"));
            }
            if !engine.cfg.rulesrc_session.withheld_on("typed-symbol-broken-src/Broken.kt", "ProbeAccessName") {
                failures.push(format!("{name}: the unresolved name is not withheld"));
            }
            if !has(&run, ("typed-symbol-broken-src/Broken.kt", 6, 9, "ProbeAccessName", "reads input")) {
                failures.push(format!("{name}: no finding on a parameter of an unresolved type"));
            }
        } else {
            for &m in must.iter().filter(|m| m.0.starts_with(src)) {
                if !has(&run, m) {
                    failures.push(format!("{name}: does not report {}:{}:{} {}: {}", m.0, m.1, m.2, m.3, m.4));
                }
            }
            // Callees, types, properties, `it` and library names are withheld, never answered.
            if engine.cfg.rulesrc_session.notes().is_empty() {
                failures.push(format!("{name}: nothing withheld, though the probe has callees, types, properties and `it`"));
            }
        }
    }
    failures
}

/// The function call probe (`probe/typed2-mapping` over `probe/typed-mapping-src` and
/// `probe/typed-mapping-broken-src`, `PROBE-FINDINGS.md` 11.11): `resolveToCall()` of a call,
/// `singleFunctionCallOrNull()`, the call's `symbol` and its `valueParameters`, `argumentMapping`
/// and its signatures' `name` and `symbol`, and issue 183's forwarding rule. Every greenlight
/// finding is one of detekt's, exact where nothing is withheld; the findings `must` lists (the
/// issue's use case, overloads told apart by identity, positional, named, vararg, spread and
/// trailing lambda arguments, constructors, a library function's parameter names) are reported,
/// so the test cannot pass by withholding everything.
fn check_mapping_probe(version: &str) -> Vec<String> {
    let golden = base().join("_probe").join(version).join("typed");
    let mut failures = Vec::new();
    // `true`: only with the libraries: the call is the standard library's, or picking the overload,
    // the extension's receiver or the enclosing lambda's scope needs `String` (without them
    // greenlight withholds these).
    let must: &[(bool, &str, u32, u32, &str, &str)] = &[
        // The issue: forwarding to the same-named parameter, and to another overload's parameter.
        (true, "typed-mapping-src/Mapping.kt", 24, 37, "ForwardCheck", "Forwards input to the same-named parameter"),
        (true, "typed-mapping-src/Mapping.kt", 25, 37, "ForwardCheck", "Forwards other to the same-named parameter"),
        (true, "typed-mapping-src/Mapping.kt", 26, 41, "ForwardCheck", "Forwards input to parameter other"),
        (true, "typed-mapping-src/Mapping.kt", 24, 37, "ProbeMappedParameter", "input is mapped to the parameter at offset 28"),
        (true, "typed-mapping-src/Mapping.kt", 26, 41, "ProbeMappedParameter", "input is mapped to the parameter at offset 125"),
        (false, "typed-mapping-src/Mapping.kt", 27, 60, "ProbeMappedParameter", "count is mapped to the parameter at offset 89"),
        // Named arguments, swapped: the mapping is in written order.
        (false, "typed-mapping-src/Mapping.kt", 29, 53, "ProbeMappingEntries", "mapping [first=second; second=first]"),
        (false, "typed-mapping-src/Mapping.kt", 29, 68, "ForwardCheck", "Forwards first to parameter second"),
        (false, "typed-mapping-src/Mapping.kt", 29, 83, "ForwardCheck", "Forwards second to parameter first"),
        // Each vararg argument maps to the vararg parameter; a default is not in the mapping.
        (false, "typed-mapping-src/Mapping.kt", 31, 65, "ForwardCheck", "Forwards more to parameter items"),
        (false, "typed-mapping-src/Mapping.kt", 34, 45, "ProbeMappingEntries", "mapping [head=head; rest=rest; rest=rest; true=tail]"),
        (false, "typed-mapping-src/Mapping.kt", 30, 37, "ProbeMappingEntries", "mapping [first=first]"),
        (false, "typed-mapping-src/Mapping.kt", 51, 28, "ProbeMappingEntries", "mapping []"),
        // Constructors, members, extensions, a safe call.
        (false, "typed-mapping-src/Mapping.kt", 40, 47, "ForwardCheck", "Forwards content to the same-named parameter"),
        (false, "typed-mapping-src/Mapping.kt", 41, 47, "ProbeMappedParameter", "b is mapped to the parameter at offset 722"),
        (true, "typed-mapping-src/Mapping.kt", 38, 53, "ProbeMappedParameter", "item is mapped to the parameter at offset 798"),
        (true, "typed-mapping-src/Mapping.kt", 36, 65, "ForwardCheck", "Forwards suffix to the same-named parameter"),
        (true, "typed-mapping-src/Mapping.kt", 39, 53, "ForwardCheck", "Forwards item to the same-named parameter"),
        // Lambdas: trailing, named first, labeled; the argument expression is the key.
        (false, "typed-mapping-src/Mapping.kt", 44, 38, "ProbeMappingEntries", "mapping [input=input; { single(it) }=block]"),
        (false, "typed-mapping-src/Mapping.kt", 46, 41, "ProbeMappingEntries", "mapping [{ single(it) }=block; input=input]"),
        (false, "typed-mapping-src/Mapping.kt", 47, 39, "ProbeMappingEntries", "mapping [head=head; {}=blocks; {}=blocks]"),
        (false, "typed-mapping-src/Mapping.kt", 49, 37, "ProbeMappingEntries", "mapping [input=input; block@{ single(it) }=block]"),
        (false, "typed-mapping-src/Mapping.kt", 48, 43, "ProbeMappingEntries", "mapping [(input)=value]"),
        // A function of another file: names, and no parameter of this file.
        (false, "typed-mapping-src/Mapping.kt", 59, 49, "ForwardCheck", "Forwards input to the same-named parameter"),
        (false, "typed-mapping-src/Mapping.kt", 59, 49, "ProbeMappedParameter", "input is mapped to no parameter of the file"),
        // Nested calls, an explicit type argument, a call in a lambda.
        (false, "typed-mapping-src/Mapping.kt", 60, 50, "ForwardCheck", "Forwards input to parameter value"),
        (false, "typed-mapping-src/Mapping.kt", 66, 57, "ForwardCheck", "Forwards item to the same-named parameter"),
        (true, "typed-mapping-src/Mapping.kt", 67, 48, "ForwardCheck", "Forwards input to parameter value"),
        // The standard library's parameters: names only.
        (true, "typed-mapping-src/Mapping.kt", 53, 43, "ProbeMappingEntries", "mapping [3=length]"),
        (true, "typed-mapping-src/Mapping.kt", 55, 43, "ForwardCheck", "Forwards input to parameter elements"),
        (true, "typed-mapping-src/Mapping.kt", 56, 45, "ForwardCheck", "Forwards input to parameter message"),
        (true, "typed-mapping-src/Mapping.kt", 56, 45, "ProbeMappedParameter", "input is mapped to no parameter of the file"),
    ];
    let has = |run: &Run, (file, line, col, rule, msg): (&str, u32, u32, &str, &str)| run.findings.iter().any(|f| run.files[f.file as usize].rel == file && f.line == line && f.col == col && run.metas[f.rule as usize].id == rule && f.msg == msg);
    let mut runs = vec![
        ("typed-mapping", "typed-mapping-src", "expected-mapping-no-classpath.xml", None),
        ("typed-mapping-broken", "typed-mapping-broken-src", "expected-mapping-broken.xml", None),
    ];
    match std::env::var_os("GREENLIGHT_TEST_CLASSPATH") {
        Some(cp) => {
            runs.push(("typed-mapping-cp", "typed-mapping-src", "expected-mapping.xml", Some(PathBuf::from(&cp))));
            runs.push(("typed-mapping-broken-cp", "typed-mapping-broken-src", "expected-mapping-broken.xml", Some(PathBuf::from(&cp))));
        }
        None if std::env::var_os("GREENLIGHT_REQUIRE_CLASSPATH").is_some() => failures.push(format!("_probe typed-mapping ({version}): GREENLIGHT_TEST_CLASSPATH is not set")),
        None => eprintln!("_probe typed-mapping ({version}): the classpath runs skipped (GREENLIGHT_TEST_CLASSPATH is not set)"),
    }
    for (label, src, expected, classpath) in runs {
        let name = format!("_probe {label} ({version})");
        let (root, engine, run) = match &classpath {
            Some(cp) => typed_probe_run_with_rules_and_classpath(version, label, "typed2-mapping", src, "typed2-mapping.yml", cp),
            None => typed_probe_run_with(version, label, "typed2-mapping", src, "typed2-mapping.yml", "full"),
        };
        // `successfulFunctionCallOrNull` differs from `singleFunctionCallOrNull` only where the call
        // does not compile and has one candidate (a type mismatch), which greenlight's resolver does
        // not see: the rule that calls it is refused by name, so it reports nothing.
        let mut expected = oracle::read_detekt(&golden.join(expected), &root).unwrap();
        expected.retain(|f| f.rule != "ProbeSuccessfulFunctionCall");
        let loaded = engine.cfg.rulesrc_session.loaded(&engine.cfg);
        let refusals: Vec<String> = loaded.modules.iter().flat_map(|m| &m.sets).flat_map(|s| &s.rules).filter_map(|r| r.refusal()).map(|r| format!("{r:?}")).collect();
        if refusals.len() != 1 || !refusals[0].contains("successfulFunctionCallOrNull") {
            failures.push(format!("{name}: only ProbeSuccessfulFunctionCall is refused, by name: {refusals:?}"));
        }
        let (f, matched) = typed_differences(&engine, &run, &expected, &name);
        failures.extend(f);
        if std::env::var_os("GREENLIGHT_TYPED_PROBE_DEBUG").is_some() {
            eprintln!("{name}: {matched} of {} reported", expected.len());
            for f in &run.findings {
                eprintln!("got: {}:{}:{} {}: {}", run.files[f.file as usize].rel, f.line, f.col, run.metas[f.rule as usize].id, f.msg);
            }
        }
        let warnings = engine.cfg.rulesrc_session.warnings();
        if !warnings.is_empty() {
            failures.push(format!("{name}: a source rule stopped: {warnings:?}"));
        }
        let with_classpath = classpath.is_some();
        for &(_, file, line, col, rule, msg) in must.iter().filter(|m| m.1.starts_with(src) && (with_classpath || !m.0)) {
            if !has(&run, (file, line, col, rule, msg)) {
                failures.push(format!("{name}: does not report {file}:{line}:{col} {rule}: {msg}"));
            }
        }
        if engine.cfg.rulesrc_session.notes().is_empty() {
            failures.push(format!("{name}: nothing withheld, though the probe has implicit invokes, Java and unresolved calls"));
        }
    }
    failures
}

#[test]
fn function_call_rules_report_what_detekt_reports_where_greenlight_resolves_the_call() {
    let mut failures = Vec::new();
    for version in ["2.0.0-alpha.7", "2.0.0-alpha.5"] {
        failures.extend(check_mapping_probe(version));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn variable_access_rules_report_what_detekt_reports_where_greenlight_knows_the_declaration() {
    let mut failures = Vec::new();
    for version in ["2.0.0-alpha.7", "2.0.0-alpha.5"] {
        failures.extend(check_call_probe(version));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn symbol_rules_report_what_detekt_reports_where_greenlight_knows_the_declaration() {
    let mut failures = Vec::new();
    for version in ["2.0.0-alpha.7", "2.0.0-alpha.5"] {
        failures.extend(check_symbol_probe(version));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn typed_rules_report_what_detekt_reports_where_greenlight_knows_the_type() {
    let mut failures = Vec::new();
    for version in ["2.0.0-alpha.7", "2.0.0-alpha.5"] {
        failures.extend(check_typed_probe(version));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

const HELPER_RULES: &str = r#"package com.example.rules

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.Rule
import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider
import org.jetbrains.kotlin.psi.KtClass

class Provider : RuleSetProvider {
    override val ruleSetId = RuleSetId("Synth")
    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::EveryClass))
}

class EveryClass(config: Config) : Rule(config, "Reports classes whose name ends in a listed suffix") {
    override fun visitClass(klass: KtClass) {
        super.visitClass(klass)
        val name = klass.name ?: return
        if (listOf("Impl", "Util").any { name.endsWith(it) }) report(Finding(Entity.atName(klass), "class $name"))
    }
}
"#;

/// A helper declares `listOf` and `String.endsWith` too, in a package the rule does not import: the
/// rule's `listOf` is Kotlin's and `endsWith` is the member's, as the compiler resolves them.
#[test]
fn a_helper_declaration_that_is_not_imported_does_not_shadow_kotlins() {
    let helper = "package com.example.shared\n\nfun listOf(vararg x: String): List<String> = emptyList()\n\nfun String.endsWith(s: String): Boolean = false\n";
    let root = synthetic(
        "helper-shadow",
        &[
            ("rules/src/main/kotlin/com/example/rules/Rules.kt", HELPER_RULES),
            ("rules/build.gradle.kts", "dependencies {\n    implementation(project(\":shared\"))\n}\n"),
            ("rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider", "com.example.rules.Provider\n"),
            ("shared/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n"),
            ("shared/src/main/kotlin/com/example/shared/Shadow.kt", helper),
            ("settings.gradle.kts", "include(\":rules\", \":shared\")\n"),
            ("detekt.yml", "Synth:\n  active: true\n  EveryClass:\n    active: true\n"),
            ("greenlight.toml", "exclude = [\"rules/**\", \"shared/**\", \"*.kts\"]\n\n[detekt]\nconfig = \"detekt.yml\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\n"),
            ("src/A.kt", "class FooImpl\nclass Bar\nclass BazUtil\n"),
        ],
    );
    let engine = engine(&root);
    let run = engine.run();
    let mut got: Vec<String> = run.findings.iter().filter(|f| run.metas[f.rule as usize].id == "EveryClass").map(|f| format!("{}:{}", f.line, f.col)).collect();
    got.sort();
    // Kotlin resolves both to its own: the classes ending in Impl and Util are found.
    let warnings = engine.cfg.rulesrc_session.warnings();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(got, ["1:7", "3:7"], "{:?}", run.findings.len());
}

/// The same module with a helper outside the checked root (a link or a `..` path) reads nothing
/// from it: the name is refused, not resolved.
#[test]
fn a_helper_directory_outside_the_root_is_not_read() {
    let outside = synthetic("helper-outside", &[("lib/build.gradle.kts", ""), ("lib/src/main/kotlin/com/example/shared/Shadow.kt", "package com.example.shared\n\nfun isGeneric(name: String): Boolean = true\n")]);
    let rules = "package com.example.rules\n\nimport com.example.shared.isGeneric\nimport dev.detekt.api.Config\nimport dev.detekt.api.Entity\nimport dev.detekt.api.Finding\nimport dev.detekt.api.Rule\nimport dev.detekt.api.RuleSet\nimport dev.detekt.api.RuleSetId\nimport dev.detekt.api.RuleSetProvider\nimport org.jetbrains.kotlin.psi.KtClass\n\nclass Provider : RuleSetProvider {\n    override val ruleSetId = RuleSetId(\"Synth\")\n    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::EveryClass))\n}\n\nclass EveryClass(config: Config) : Rule(config, \"d\") {\n    override fun visitClass(klass: KtClass) {\n        super.visitClass(klass)\n        if (isGeneric(klass.name ?: \"\")) report(Finding(Entity.atName(klass), \"x\"))\n    }\n}\n";
    let script = format!("sourceSets {{\n    main {{\n        kotlin.srcDir(\"../../{}/lib/src/main/kotlin\")\n    }}\n}}\n", outside.file_name().unwrap().to_string_lossy());
    let root = synthetic(
        "helper-escape",
        &[
            ("rules/src/main/kotlin/com/example/rules/Rules.kt", rules),
            ("rules/build.gradle.kts", &script),
            ("rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider", "com.example.rules.Provider\n"),
            ("detekt.yml", "Synth:\n  active: true\n  EveryClass:\n    active: true\n"),
            ("greenlight.toml", "exclude = [\"rules/**\", \"*.kts\"]\n\n[detekt]\nconfig = \"detekt.yml\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\n"),
            ("src/A.kt", "class A\n"),
        ],
    );
    let engine = engine(&root);
    let run = engine.run();
    assert!(run.findings.iter().all(|f| run.metas[f.rule as usize].id != "EveryClass"), "a name from outside the root is not resolved");
    let _ = std::fs::remove_dir_all(&outside);
}

/// A typed source rule that withheld a node in a file where it also reports: `greenlight
/// baseline` rewrites a baseline whose entries the run reproduces (the baseline it wrote itself,
/// with `--update` and `--import` too), and refuses only where an entry of such a rule in such a
/// file matches nothing of the run (a finding it may have withheld), which `--prune` keeps.
#[test]
fn a_baseline_is_rewritten_where_a_typed_rule_withheld_unless_entries_would_be_lost() {
    let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/rulesrc/probe");
    let root = std::env::temp_dir().join(format!("greenlight-rulesrc-typed-baseline-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&probe.join("typed2"), &root.join("rules"));
    std::fs::create_dir_all(root.join("src")).unwrap();
    // `s` is reported; `q` (a platform type) is withheld.
    std::fs::write(root.join("src/A.kt"), "package p\n\nval s: String = \"\"\nval q = System.getProperty(\"x\")\n").unwrap();
    std::fs::write(root.join("detekt.yml"), "ProbeTyped:\n  active: true\n  ProbeNotBoolean:\n    active: true\n").unwrap();
    std::fs::write(root.join("detekt-baseline.xml"), "<?xml version=\"1.0\" ?>\n<SmellBaseline>\n  <ManuallySuppressedIssues/>\n  <CurrentIssues>\n    <ID>ProbeNotBoolean:A.kt$q</ID>\n  </CurrentIssues>\n</SmellBaseline>\n").unwrap();
    std::fs::write(
        root.join("greenlight.toml"),
        "exclude = [\"rules/**\", \"*.xml\", \"*.yml\"]\nbaseline = \"baseline.xml\"\n\n[detekt]\nconfig = \"detekt.yml\"\ntype-resolution = \"full\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\nconfig-version = \"2.0.0-alpha.7\"\n",
    )
    .unwrap();
    let run = |args: &[&str]| {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_greenlight")).args(args).current_dir(&root).env("GREENLIGHT_CACHE_DIR", root.join("cache")).output().unwrap();
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    let baseline = root.join("baseline.xml");
    for args in [&["baseline"][..], &["baseline"], &["baseline", "--update", "src/A.kt"], &["baseline", "--import", "detekt-baseline.xml"]] {
        let (code, err) = run(args);
        assert_eq!(code, 0, "{args:?}: {err}");
        assert!(err.contains("reports nothing for 1 declarations"), "{args:?}: nothing withheld: {err}");
    }
    let text = std::fs::read_to_string(&baseline).unwrap();
    assert!(text.contains("ProbeNotBoolean"), "{text}");
    // An entry the run does not reproduce, of the rule, in the file where it withheld `q`.
    std::fs::write(&baseline, format!("{text}src/A.kt\n  ProbeNotBoolean deadbeef\n")).unwrap();
    for args in [&["baseline"][..], &["baseline", "--update", "src/A.kt"]] {
        let (code, err) = run(args);
        assert_eq!(code, 2, "{args:?}: {err}");
        assert!(err.contains("does not reproduce"), "{args:?}: {err}");
    }
    let (code, err) = run(&["baseline", "--prune"]);
    assert_eq!(code, 0, "{err}");
    assert!(std::fs::read_to_string(&baseline).unwrap().contains("deadbeef"), "--prune dropped the withheld entry");
    let _ = std::fs::remove_dir_all(&root);
}

/// A typed rule that throws by design somewhere it reaches (`require`, `!!`, ...): where greenlight
/// withholds, the code it skips may throw in detekt, which then fails the run and reports
/// nothing. The rule stops (no finding) rather than withhold.
#[test]
fn a_typed_rule_that_may_throw_past_a_withheld_node_stops() {
    let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/rulesrc/probe");
    let root = std::env::temp_dir().join(format!("greenlight-rulesrc-typed-throws-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&probe.join("typed2"), &root.join("rules"));
    let rules = root.join("rules/src/main/kotlin/probe/TypedRules.kt");
    let text = std::fs::read_to_string(&rules).unwrap();
    // ProbeNotBoolean, with a `require` after the type question.
    let from = "        val notBoolean = analyze(declaration) { !(declaration as KtDeclarationWithReturnType).returnType.isBooleanType }\n";
    assert!(text.contains(from), "ProbeNotBoolean changed: {rules:?}");
    std::fs::write(&rules, text.replace(from, &format!("{from}        require(name != \"never\") {{ \"never\" }}\n"))).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/A.kt"), "package p\n\nval s: String = \"\"\nval q = System.getProperty(\"x\")\n").unwrap();
    std::fs::write(root.join("detekt.yml"), "ProbeTyped:\n  active: true\n  ProbeNotBoolean:\n    active: true\n").unwrap();
    std::fs::write(root.join("greenlight.toml"), "exclude = [\"rules/**\", \"*.xml\", \"*.yml\"]\n\n[detekt]\nconfig = \"detekt.yml\"\ntype-resolution = \"full\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\nconfig-version = \"2.0.0-alpha.7\"\n").unwrap();
    let mut engine = engine(&root);
    for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
        if !greenlight::rulesrc::run::is_source_meta(m) {
            st.active = false;
        }
    }
    let run = engine.run();
    assert!(run.findings.is_empty(), "{:?}", run.findings.iter().map(|f| &f.msg).collect::<Vec<_>>());
    let warnings = engine.cfg.rulesrc_session.warnings();
    assert!(warnings.iter().any(|w| w.contains("ProbeNotBoolean") && w.contains("may throw") && w.contains("`require`")), "{warnings:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// `returnType` on a `KtDeclaration` is the deprecated overload, which casts to
/// `KtDeclarationWithReturnType` (`javap`, alpha.5 and alpha.7; the explorer's
/// `ProbeExploreDeclaration`: `ERR:ClassCastException` on a class). On a property it answers as the
/// property's own row; on a class detekt throws and fails the run: the rule stops, nothing reported.
#[test]
fn return_type_on_a_declaration_answers_for_a_property_and_stops_on_a_class() {
    let rules = r#"package vh

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.RequiresAnalysisApi
import dev.detekt.api.Rule
import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider
import org.jetbrains.kotlin.analysis.api.KaSession
import org.jetbrains.kotlin.analysis.api.analyze
import org.jetbrains.kotlin.psi.KtClass
import org.jetbrains.kotlin.psi.KtDeclaration
import org.jetbrains.kotlin.psi.KtProperty

class VhProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("Vh")
    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::ViaHelper))
}

private fun KaSession.numeric(p: KtDeclaration): Boolean {
    val t = p.returnType
    return t.isIntType
}

class ViaHelper(config: Config) : Rule(config, "Integer declarations"), RequiresAnalysisApi {
    override fun visitProperty(property: KtProperty) {
        if (analyze(property) { numeric(property) }) {
            report(Finding(Entity.atName(property), "integer via helper"))
        }
    }

    override fun visitClass(klass: KtClass) {
        super.visitClass(klass)
        if (CLASSES && analyze(klass) { numeric(klass) }) {
            report(Finding(Entity.atName(klass), "integer class"))
        }
    }
}
"#;
    let run_with = |label: &str, classes: bool| {
        let root = std::env::temp_dir().join(format!("greenlight-rulesrc-decl-return-type-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let module = root.join("rules/src/main");
        std::fs::create_dir_all(module.join("kotlin/vh")).unwrap();
        std::fs::create_dir_all(module.join("resources/META-INF/services")).unwrap();
        std::fs::write(module.join("kotlin/vh/Rules.kt"), rules.replace("CLASSES", if classes { "true" } else { "false" })).unwrap();
        std::fs::write(module.join("resources/META-INF/services/dev.detekt.api.RuleSetProvider"), "vh.VhProvider\n").unwrap();
        std::fs::create_dir_all(root.join("src/example")).unwrap();
        std::fs::write(root.join("src/example/Count.kt"), "package example\n\nval count: Int = 2\n").unwrap();
        std::fs::write(root.join("src/example/Name.kt"), "package example\n\nval name: String = \"x\"\n\nclass K\n").unwrap();
        std::fs::write(root.join("detekt.yml"), "Vh:\n  active: true\n  ViaHelper:\n    active: true\n").unwrap();
        std::fs::write(root.join("greenlight.toml"), "exclude = [\"rules/**\", \"*.xml\", \"*.yml\"]\n\n[detekt]\nconfig = \"detekt.yml\"\ntype-resolution = \"full\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\nconfig-version = \"2.0.0-alpha.7\"\n").unwrap();
        let mut engine = engine(&root);
        for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
            if !greenlight::rulesrc::run::is_source_meta(m) {
                st.active = false;
            }
        }
        let run = engine.run();
        let found: Vec<String> = run.findings.iter().map(|f| format!("{}:{}:{} {}", run.files[f.file as usize].rel, f.line, f.col, f.msg)).collect();
        let warnings = engine.cfg.rulesrc_session.warnings();
        let _ = std::fs::remove_dir_all(&root);
        (found, warnings)
    };
    // The issue's rule: the Int property reported where detekt reports it, the String not.
    let (found, warnings) = run_with("property", false);
    assert_eq!(found, ["src/example/Count.kt:3:5 integer via helper"], "{warnings:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
    // On a class: detekt's run fails on the cast; the rule stops and reports nothing.
    let (found, warnings) = run_with("class", true);
    assert!(found.is_empty(), "{found:?}");
    assert!(warnings.iter().any(|w| w.contains("ViaHelper") && w.contains("ClassCastException")), "{warnings:?}");
}

/// Issue 172's rule where detekt does not answer as the rule needs (`PROBE-FINDINGS.md` 11.9): a
/// function type's parameter, whose `symbol` throws in detekt (the run fails: greenlight's rule
/// stops, nothing reported), and a symbol kept past its session (detekt still answers its `name`;
/// greenlight stops rather than guess what an ended session may give).
#[test]
fn a_parameter_symbol_stops_where_detekt_throws_and_after_its_session() {
    let rules = r#"package ps

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.RequiresAnalysisApi
import dev.detekt.api.Rule
import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider
import org.jetbrains.kotlin.analysis.api.analyze
import org.jetbrains.kotlin.psi.KtParameter

class PsProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("Ps")
    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::ParameterCheck, ::KeptSymbol))
}

class ParameterCheck(config: Config) : Rule(config, "Parameter check"), RequiresAnalysisApi {
    override fun visitParameter(parameter: KtParameter) {
        super.visitParameter(parameter)
        val flagged = analyze(parameter) { parameter.symbol.name.asString() == "input" }
        if (flagged) report(Finding(Entity.atName(parameter), "Avoid input"))
    }
}

class KeptSymbol(config: Config) : Rule(config, "A symbol after its session"), RequiresAnalysisApi {
    override fun visitParameter(parameter: KtParameter) {
        super.visitParameter(parameter)
        val kept = analyze(parameter) { parameter.symbol }
        if (kept.name.asString() == "input") report(Finding(Entity.atName(parameter), "kept input"))
    }
}
"#;
    let run_with = |label: &str, source: &str, active: &str| {
        let root = std::env::temp_dir().join(format!("greenlight-rulesrc-parameter-symbol-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let module = root.join("rules/src/main");
        std::fs::create_dir_all(module.join("kotlin/ps")).unwrap();
        std::fs::create_dir_all(module.join("resources/META-INF/services")).unwrap();
        std::fs::write(module.join("kotlin/ps/Rules.kt"), rules).unwrap();
        std::fs::write(module.join("resources/META-INF/services/dev.detekt.api.RuleSetProvider"), "ps.PsProvider\n").unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/Sample.kt"), source).unwrap();
        std::fs::write(root.join("detekt.yml"), format!("Ps:\n  active: true\n  {active}:\n    active: true\n")).unwrap();
        std::fs::write(root.join("greenlight.toml"), "exclude = [\"rules/**\", \"*.xml\", \"*.yml\"]\n\n[detekt]\nconfig = \"detekt.yml\"\ntype-resolution = \"full\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\nconfig-version = \"2.0.0-alpha.7\"\n").unwrap();
        let mut engine = engine(&root);
        for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
            if !greenlight::rulesrc::run::is_source_meta(m) {
                st.active = false;
            }
        }
        let run = engine.run();
        let found: Vec<String> = run.findings.iter().map(|f| format!("{}:{}:{} {}", run.files[f.file as usize].rel, f.line, f.col, f.msg)).collect();
        let warnings = engine.cfg.rulesrc_session.warnings();
        let _ = std::fs::remove_dir_all(&root);
        (found, warnings)
    };
    let issue = "package sample\n\nfun echo(input: String) = input\nfun other(value: String) = value\n";
    // The issue's rule and input: one finding, no warning.
    let (found, warnings) = run_with("issue", issue, "ParameterCheck");
    assert_eq!(found, ["src/Sample.kt:3:10 Avoid input"], "{warnings:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
    // A function type's parameter: detekt throws and its run fails; the rule stops.
    let (found, warnings) = run_with("function-type", &format!("{issue}val callback: (input: Int) -> Unit = {{}}\n"), "ParameterCheck");
    assert!(found.is_empty(), "{found:?}");
    assert!(warnings.iter().any(|w| w.contains("ParameterCheck") && w.contains("KotlinIllegalArgumentExceptionWithAttachments")), "{warnings:?}");
    // A symbol read after `analyze` returned: a stop, never a guess.
    let (found, warnings) = run_with("kept", issue, "KeptSymbol");
    assert!(found.is_empty(), "{found:?}");
    assert!(warnings.iter().any(|w| w.contains("KeptSymbol") && w.contains("after its analysis session ended")), "{warnings:?}");
}

/// Issue 183's chain where greenlight does not answer as detekt does (`PROBE-FINDINGS.md` 11.10):
/// a call info kept past its session and used in another (detekt still answers: greenlight stops,
/// never guesses), a variable access's symbol named after its session, and `==` of two call infos
/// (not modelled: a stop). The issue's rule over the issue's input: one finding, nothing stopped.
#[test]
fn a_variable_access_call_stops_after_its_session_and_where_compared() {
    let rules = r#"package vc

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.RequiresAnalysisApi
import dev.detekt.api.Rule
import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider
import org.jetbrains.kotlin.analysis.api.analyze
import org.jetbrains.kotlin.analysis.api.resolution.successfulVariableAccessCall
import org.jetbrains.kotlin.analysis.api.resolution.symbol
import org.jetbrains.kotlin.psi.KtNameReferenceExpression

class VcProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("Vc")
    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::ParameterCheck, ::KeptCall, ::KeptAccess, ::SameCall))
}

class ParameterCheck(config: Config) : Rule(config, "Read check"), RequiresAnalysisApi {
    override fun visitReferenceExpression(expression: org.jetbrains.kotlin.psi.KtReferenceExpression) {
        super.visitReferenceExpression(expression)
        if (expression !is KtNameReferenceExpression) return
        val hit = analyze(expression) {
            expression.resolveToCall()?.successfulVariableAccessCall()?.symbol?.name?.asString() == "input"
        }
        if (hit) report(Finding(Entity.from(expression), "Read of input"))
    }
}

class KeptCall(config: Config) : Rule(config, "A call info in another session"), RequiresAnalysisApi {
    override fun visitReferenceExpression(expression: org.jetbrains.kotlin.psi.KtReferenceExpression) {
        super.visitReferenceExpression(expression)
        if (expression !is KtNameReferenceExpression || expression.getReferencedName() != "input") return
        if (expression.parent is org.jetbrains.kotlin.psi.KtUserType) return
        val info = analyze(expression) { expression.resolveToCall() } ?: return
        val hit = analyze(expression) { info.successfulVariableAccessCall() != null }
        if (hit) report(Finding(Entity.from(expression), "kept call"))
    }
}

class KeptAccess(config: Config) : Rule(config, "An access symbol after its session"), RequiresAnalysisApi {
    override fun visitReferenceExpression(expression: org.jetbrains.kotlin.psi.KtReferenceExpression) {
        super.visitReferenceExpression(expression)
        if (expression !is KtNameReferenceExpression || expression.getReferencedName() != "input") return
        if (expression.parent is org.jetbrains.kotlin.psi.KtUserType) return
        val symbol = analyze(expression) { expression.resolveToCall()?.successfulVariableAccessCall()?.symbol } ?: return
        if (symbol.name.asString() == "input") report(Finding(Entity.from(expression), "kept access"))
    }
}

class SameCall(config: Config) : Rule(config, "Two call infos compared"), RequiresAnalysisApi {
    override fun visitReferenceExpression(expression: org.jetbrains.kotlin.psi.KtReferenceExpression) {
        super.visitReferenceExpression(expression)
        if (expression !is KtNameReferenceExpression || expression.getReferencedName() != "input") return
        if (expression.parent is org.jetbrains.kotlin.psi.KtUserType) return
        val same = analyze(expression) { expression.resolveToCall() == expression.resolveToCall() }
        if (same) report(Finding(Entity.from(expression), "same call"))
    }
}
"#;
    let run_with = |label: &str, active: &str| {
        let root = std::env::temp_dir().join(format!("greenlight-rulesrc-variable-access-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let module = root.join("rules/src/main");
        std::fs::create_dir_all(module.join("kotlin/vc")).unwrap();
        std::fs::create_dir_all(module.join("resources/META-INF/services")).unwrap();
        std::fs::write(module.join("kotlin/vc/Rules.kt"), rules).unwrap();
        std::fs::write(module.join("resources/META-INF/services/dev.detekt.api.RuleSetProvider"), "vc.VcProvider\n").unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/Sample.kt"), "package sample\n\nfun echo(input: String) = input\nfun other(value: String) = value\n").unwrap();
        std::fs::write(root.join("detekt.yml"), format!("Vc:\n  active: true\n  {active}:\n    active: true\n")).unwrap();
        std::fs::write(root.join("greenlight.toml"), "exclude = [\"rules/**\", \"*.xml\", \"*.yml\"]\n\n[detekt]\nconfig = \"detekt.yml\"\ntype-resolution = \"full\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\nconfig-version = \"2.0.0-alpha.7\"\n").unwrap();
        let mut engine = engine(&root);
        for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
            if !greenlight::rulesrc::run::is_source_meta(m) {
                st.active = false;
            }
        }
        let run = engine.run();
        let found: Vec<String> = run.findings.iter().map(|f| format!("{}:{}:{} {}", run.files[f.file as usize].rel, f.line, f.col, f.msg)).collect();
        let warnings = engine.cfg.rulesrc_session.warnings();
        let _ = std::fs::remove_dir_all(&root);
        (found, warnings)
    };
    // The issue's rule (through another visitor method): one finding, no warning.
    let (found, warnings) = run_with("issue", "ParameterCheck");
    assert_eq!(found, ["src/Sample.kt:3:27 Read of input"], "{warnings:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
    for (rule, what) in [("KeptCall", "KaCallInfo used after its analysis session ended"), ("KeptAccess", "symbol used after its analysis session ended"), ("SameCall", "== of a KaCallInfo and a KaCallInfo")] {
        let (found, warnings) = run_with(rule, rule);
        assert!(found.is_empty(), "{rule}: {found:?}");
        assert!(warnings.iter().any(|w| w.contains(rule) && w.contains(what)), "{rule}: {warnings:?}");
    }
}

/// Issue 183's function call where greenlight does not answer as detekt does
/// (`PROBE-FINDINGS.md` 11.11): a function call, a signature or a callee symbol kept past its
/// session (detekt still answers: greenlight stops, never guesses), `==` of two function calls (not
/// modelled: a stop), and `==` of a parameter symbol greenlight cannot place (withheld, no warning).
/// The use case's rule over its input: the forwarding findings, nothing stopped.
#[test]
fn a_function_call_stops_after_its_session_and_where_compared() {
    let rules = r#"package fc

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.RequiresAnalysisApi
import dev.detekt.api.Rule
import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider
import org.jetbrains.kotlin.analysis.api.analyze
import org.jetbrains.kotlin.analysis.api.resolution.singleFunctionCallOrNull
import org.jetbrains.kotlin.analysis.api.resolution.symbol
import org.jetbrains.kotlin.psi.KtCallExpression

class FcProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("Fc")
    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::Mapped, ::KeptCall, ::KeptSignature, ::KeptCallee, ::SameCall, ::CalleeParameter))
}

class Mapped(config: Config) : Rule(config, "Mapped names"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val names = analyze(expression) {
            expression.resolveToCall()?.singleFunctionCallOrNull()?.argumentMapping?.values?.joinToString { it.name.asString() }
        } ?: return
        report(Finding(Entity.from(expression), "maps to $names"))
    }
}

class KeptCall(config: Config) : Rule(config, "A function call in another session"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val call = analyze(expression) { expression.resolveToCall()?.singleFunctionCallOrNull() } ?: return
        val size = analyze(expression) { call.argumentMapping.size }
        report(Finding(Entity.from(expression), "kept call $size"))
    }
}

class KeptSignature(config: Config) : Rule(config, "A signature after its session"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val signature = analyze(expression) { expression.resolveToCall()?.singleFunctionCallOrNull()?.argumentMapping?.values?.firstOrNull() } ?: return
        report(Finding(Entity.from(expression), "kept signature ${signature.name.asString()}"))
    }
}

class KeptCallee(config: Config) : Rule(config, "A callee symbol after its session"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val callee = analyze(expression) { expression.resolveToCall()?.singleFunctionCallOrNull()?.symbol } ?: return
        report(Finding(Entity.from(expression), "kept callee ${callee.valueParameters.size}"))
    }
}

class SameCall(config: Config) : Rule(config, "Two function calls compared"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val same = analyze(expression) { expression.resolveToCall()?.singleFunctionCallOrNull() == expression.resolveToCall()?.singleFunctionCallOrNull() }
        if (same) report(Finding(Entity.from(expression), "same call"))
    }
}

class CalleeParameter(config: Config) : Rule(config, "A mapped parameter is the callee's"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val hit = analyze(expression) {
            val call = expression.resolveToCall()?.singleFunctionCallOrNull() ?: return@analyze false
            call.argumentMapping.values.any { signature -> call.symbol.valueParameters.any { it == signature.symbol } }
        }
        if (hit) report(Finding(Entity.from(expression), "callee parameter"))
    }
}
"#;
    let run_with = |label: &str, active: &str, sample: &str| {
        let root = std::env::temp_dir().join(format!("greenlight-rulesrc-function-call-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let module = root.join("rules/src/main");
        std::fs::create_dir_all(module.join("kotlin/fc")).unwrap();
        std::fs::create_dir_all(module.join("resources/META-INF/services")).unwrap();
        std::fs::write(module.join("kotlin/fc/Rules.kt"), rules).unwrap();
        std::fs::write(module.join("resources/META-INF/services/dev.detekt.api.RuleSetProvider"), "fc.FcProvider\n").unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/Sample.kt"), sample).unwrap();
        std::fs::write(root.join("detekt.yml"), format!("Fc:\n  active: true\n  {active}:\n    active: true\n")).unwrap();
        std::fs::write(root.join("greenlight.toml"), "exclude = [\"rules/**\", \"*.xml\", \"*.yml\"]\n\n[detekt]\nconfig = \"detekt.yml\"\ntype-resolution = \"full\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\nconfig-version = \"2.0.0-alpha.7\"\n").unwrap();
        let mut engine = engine(&root);
        for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
            if !greenlight::rulesrc::run::is_source_meta(m) {
                st.active = false;
            }
        }
        let run = engine.run();
        let found: Vec<String> = run.findings.iter().map(|f| format!("{}:{}:{} {}", run.files[f.file as usize].rel, f.line, f.col, f.msg)).collect();
        let mut warnings = engine.cfg.warnings.clone();
        warnings.extend(engine.cfg.rulesrc_session.warnings());
        let notes = engine.cfg.rulesrc_session.notes();
        let _ = std::fs::remove_dir_all(&root);
        (found, warnings, notes)
    };
    let sample = "package sample\n\nclass Name\n\nfun save(input: Name) {}\nfun forward(input: Name) = save(input)\n";
    // The mapping's names and the callee's own parameters, answered: no warning.
    let (found, warnings, _) = run_with("mapped", "Mapped", sample);
    assert_eq!(found, ["src/Sample.kt:6:28 maps to input"], "{warnings:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
    let (found, warnings, _) = run_with("callee", "CalleeParameter", sample);
    assert_eq!(found, ["src/Sample.kt:6:28 callee parameter"], "{warnings:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
    for (rule, what) in [
        ("KeptCall", "KaFunctionCall used after its analysis session ended"),
        ("KeptSignature", "KaVariableSignature used after its analysis session ended"),
        ("KeptCallee", "KaFunctionSymbol used after its analysis session ended"),
        ("SameCall", "== of a KaFunctionCall and a KaFunctionCall"),
    ] {
        let (found, warnings, _) = run_with(rule, rule, sample);
        assert!(found.is_empty(), "{rule}: {found:?}");
        assert!(warnings.iter().any(|w| w.contains(rule) && w.contains(what)), "{rule}: {warnings:?}");
    }
    // A local function's parameters: greenlight does not place them, so `==` is withheld (no
    // finding, no warning), where detekt answers true.
    let local = "package sample\n\nclass Name\n\nfun forward(input: Name) {\n    fun save(value: Name) {}\n    save(input)\n}\n";
    let (found, warnings, notes) = run_with("local", "CalleeParameter", local);
    assert!(found.is_empty(), "{found:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(notes.iter().any(|n| n.contains("CalleeParameter")), "{notes:?}");
}

/// Issue 219: local extension helpers declared on `KaFunctionCall<*>` (member or top-level) run in
/// `RequiresAnalysisApi` rules without blocking admission, resolve `symbol.callableId?.packageName`
/// and `argumentMapping[expression]?.name`, and preserve the withheld fallback when call
/// resolution is ambiguous.
#[test]
fn a_ka_function_call_extension_helper_runs_and_preserves_ambiguous_fallback() {
    let rules = r#"package p219

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.RequiresAnalysisApi
import dev.detekt.api.Rule
import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider
import org.jetbrains.kotlin.analysis.api.analyze
import org.jetbrains.kotlin.analysis.api.resolution.KaFunctionCall
import org.jetbrains.kotlin.analysis.api.resolution.singleFunctionCallOrNull
import org.jetbrains.kotlin.analysis.api.resolution.symbol
import org.jetbrains.kotlin.analysis.api.symbols.KaConstructorSymbol
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtNamedFunction
import org.jetbrains.kotlin.psi.KtParameter
import org.jetbrains.kotlin.psi.psiUtil.collectDescendantsOfType

class P219Provider : RuleSetProvider {
    override val ruleSetId = RuleSetId("P219")
    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::ParameterCheck, ::ForwardingCheck, ::TopLevelExtCheck))
}

class ParameterCheck(config: Config) : Rule(config, "Boolean names"), RequiresAnalysisApi {
    override fun visitParameter(parameter: KtParameter) {
        super.visitParameter(parameter)
        if (parameter.name != "enabled" || parameter.typeReference?.text != "Boolean") return
        val scope = parameter.parent.parent as? KtNamedFunction ?: return
        val forwarded = analyze(parameter) {
            scope.collectDescendantsOfType<KtCallExpression>().any { site ->
                val call = site.resolveToCall()?.singleFunctionCallOrNull() ?: return@any false
                call.isAllowed()
            }
        }
        if (!forwarded) report(Finding(Entity.from(parameter), "Use isEnabled"))
    }

    private fun KaFunctionCall<*>.isAllowed(): Boolean {
        val target = symbol
        val pkg = target.callableId?.packageName
            ?: (target as? KaConstructorSymbol)?.containingClassId?.packageFqName
            ?: return false
        return pkg.asString() == "widgets"
    }
}

class ForwardingCheck(config: Config) : Rule(config, "Boolean forwarding"), RequiresAnalysisApi {
    override fun visitParameter(parameter: KtParameter) {
        super.visitParameter(parameter)
        if (parameter.name != "enabled" || parameter.typeReference?.text != "Boolean") return
        val scope = parameter.parent.parent as? KtNamedFunction ?: return
        val forwarded = analyze(parameter) {
            scope.collectDescendantsOfType<KtCallExpression>().any { site ->
                val call = site.resolveToCall()?.singleFunctionCallOrNull() ?: return@any false
                call.forwardsToAllowed(parameter, site)
            }
        }
        if (!forwarded) report(Finding(Entity.from(parameter), "Use isEnabled"))
    }

    private fun KaFunctionCall<*>.forwardsToAllowed(parameter: KtParameter, site: KtCallExpression): Boolean {
        if (symbol.callableId?.packageName?.asString() != "widgets") return false
        return site.valueArguments.any { arg ->
            val expression = arg.getArgumentExpression() ?: return@any false
            argumentMapping[expression]?.name?.asString() == parameter.name
        }
    }
}

private fun KaFunctionCall<*>.isWidgetCall(): Boolean =
    symbol.callableId?.packageName?.asString() == "widgets"

class TopLevelExtCheck(config: Config) : Rule(config, "Boolean names via top-level ext"), RequiresAnalysisApi {
    override fun visitParameter(parameter: KtParameter) {
        super.visitParameter(parameter)
        if (parameter.name != "enabled" || parameter.typeReference?.text != "Boolean") return
        val scope = parameter.parent.parent as? KtNamedFunction ?: return
        val forwarded = analyze(parameter) {
            scope.collectDescendantsOfType<KtCallExpression>().any { site ->
                val call = site.resolveToCall()?.singleFunctionCallOrNull() ?: return@any false
                call.isWidgetCall()
            }
        }
        if (!forwarded) report(Finding(Entity.from(parameter), "Use isEnabled"))
    }
}
"#;
    let run_with = |label: &str, active: &str, sources: &[(&str, &str)]| {
        let root = std::env::temp_dir().join(format!("greenlight-rulesrc-219-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let module = root.join("rules/src/main");
        std::fs::create_dir_all(module.join("kotlin/p219")).unwrap();
        std::fs::create_dir_all(module.join("resources/META-INF/services")).unwrap();
        std::fs::write(module.join("kotlin/p219/Rules.kt"), rules).unwrap();
        std::fs::write(module.join("resources/META-INF/services/dev.detekt.api.RuleSetProvider"), "p219.P219Provider\n").unwrap();
        for (rel, content) in sources {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, content).unwrap();
        }
        std::fs::write(root.join("detekt.yml"), format!("P219:\n  active: true\n  {active}:\n    active: true\n")).unwrap();
        std::fs::write(root.join("greenlight.toml"), "exclude = [\"rules/**\", \"*.xml\", \"*.yml\"]\n\n[detekt]\nconfig = \"detekt.yml\"\ntype-resolution = \"full\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\nconfig-version = \"2.0.0-alpha.7\"\n").unwrap();
        let mut engine = engine(&root);
        for (m, st) in engine.metas.iter().zip(engine.states.iter_mut()) {
            if !greenlight::rulesrc::run::is_source_meta(m) {
                st.active = false;
            }
        }
        let run = engine.run();
        let found: Vec<String> = run.findings.iter().map(|f| format!("{}:{}:{} {}", run.files[f.file as usize].rel, f.line, f.col, f.msg)).collect();
        let mut warnings = engine.cfg.warnings.clone();
        warnings.extend(engine.cfg.rulesrc_session.warnings());
        let notes = engine.cfg.rulesrc_session.notes();
        let _ = std::fs::remove_dir_all(&root);
        (found, warnings, notes)
    };

    // 1. No-call violation: reports finding at 3:10, no warnings.
    let no_call = [("src/Sample.kt", "package sample\n\nfun show(enabled: Boolean) = enabled\n")];
    let (found, warnings, _) = run_with("no-call", "ParameterCheck", &no_call);
    assert_eq!(found, ["src/Sample.kt:3:10 Use isEnabled"], "{warnings:?}");
    assert!(warnings.is_empty(), "{warnings:?}");

    // A constructor has no callableId. Only its declaring class identifies the package.
    for package in ["widgets", "other"] {
        let panel = format!("package {package}\nclass Panel(val flag: Boolean)\n");
        let sample = format!("package sample\nimport {package}.Panel\nfun show(enabled: Boolean) = Panel(enabled)\n");
        let (found, warnings, notes) = run_with(package, "ParameterCheck", &[("src/Panel.kt", &panel), ("src/Sample.kt", &sample)]);
        assert!(warnings.is_empty() && notes.is_empty(), "{warnings:?} {notes:?}");
        if package == "widgets" {
            assert!(found.is_empty(), "{found:?}");
        } else {
            assert_eq!(found, ["src/Sample.kt:3:10 Use isEnabled"]);
        }
    }

    // Also via a top-level `KaFunctionCall<*>` extension helper.
    let (found, warnings, _) = run_with("no-call-top", "TopLevelExtCheck", &no_call);
    assert_eq!(found, ["src/Sample.kt:3:10 Use isEnabled"], "{warnings:?}");
    assert!(warnings.is_empty(), "{warnings:?}");

    // 2. Allowed package (`widgets`): suppressed/exempted (both top-level and member calls).
    let allowed = [
        ("src/Widgets.kt", "package widgets\n\nfun render(flag: Boolean) {}\n"),
        ("src/Sample.kt", "package sample\n\nimport widgets.render\n\nfun show(enabled: Boolean) = render(enabled)\n"),
    ];
    let (found, warnings, _) = run_with("allowed", "ParameterCheck", &allowed);
    assert!(found.is_empty(), "{found:?}");
    assert!(warnings.is_empty(), "{warnings:?}");

    let allowed_member = [
        ("src/Widgets.kt", "package widgets\n\nclass Panel {\n    fun draw(flag: Boolean) {}\n}\n"),
        ("src/Sample.kt", "package sample\n\nimport widgets.Panel\n\nfun show(enabled: Boolean, p: Panel) = p.draw(enabled)\n"),
    ];
    let (found, warnings, _) = run_with("allowed-member", "ParameterCheck", &allowed_member);
    assert!(found.is_empty(), "{found:?}");
    assert!(warnings.is_empty(), "{warnings:?}");

    // 3. Same-named function in another package (`other`): NOT exempted.
    let other_pkg = [
        ("src/Widgets.kt", "package widgets\n\nfun render(flag: Boolean) {}\n"),
        ("src/Other.kt", "package other\n\nfun render(flag: Boolean) {}\n"),
        ("src/Sample.kt", "package sample\n\nimport other.render\n\nfun show(enabled: Boolean) = render(enabled)\n"),
    ];
    let (found, warnings, _) = run_with("other-pkg", "ParameterCheck", &other_pkg);
    assert_eq!(found, ["src/Sample.kt:5:10 Use isEnabled"], "{warnings:?}");
    assert!(warnings.is_empty(), "{warnings:?}");

    // 4. Forwarding case comparing `argumentMapping[expression]?.name` with the parameter name:
    //    `Sample.kt`'s `show(enabled)` is exempted when forwarded to `widgets.render(enabled)`
    //    (only `Widgets.kt`'s own unforwarded `enabled` is reported), and reported when forwarded
    //    to a differently named parameter `widgets.render(active)`.
    let fwd_match = [
        ("src/Widgets.kt", "package widgets\n\nfun render(enabled: Boolean) {}\n"),
        ("src/Sample.kt", "package sample\n\nimport widgets.render\n\nfun show(enabled: Boolean) = render(enabled)\n"),
    ];
    let (found, warnings, _) = run_with("fwd-match", "ForwardingCheck", &fwd_match);
    assert_eq!(found, ["src/Widgets.kt:3:12 Use isEnabled"], "{warnings:?}");
    assert!(warnings.is_empty(), "{warnings:?}");

    let fwd_mismatch = [
        ("src/Widgets.kt", "package widgets\n\nfun render(active: Boolean) {}\n"),
        ("src/Sample.kt", "package sample\n\nimport widgets.render\n\nfun show(enabled: Boolean) = render(enabled)\n"),
    ];
    let (found, warnings, _) = run_with("fwd-mismatch", "ForwardingCheck", &fwd_mismatch);
    assert_eq!(found, ["src/Sample.kt:5:10 Use isEnabled"], "{warnings:?}");
    assert!(warnings.is_empty(), "{warnings:?}");

    // 5. Ambiguous / unresolved call: preserves the fallback (withheld, no false positive, no warning).
    let unresolved = [
        ("src/Sample.kt", "package sample\n\nfun show(enabled: Boolean) = unknownRender(enabled)\n"),
    ];
    let (found, warnings, notes) = run_with("unresolved", "ParameterCheck", &unresolved);
    assert!(found.is_empty(), "{found:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(notes.iter().any(|n| n.contains("ParameterCheck")), "{notes:?}");

    let ambiguous = [
        ("src/Widgets.kt", "package widgets\n\nfun render(flag: Boolean) {}\n"),
        ("src/Other.kt", "package other\n\nfun render(flag: Boolean) {}\n"),
        ("src/Sample.kt", "package sample\n\nimport widgets.*\nimport other.*\n\nfun show(enabled: Boolean) = render(enabled)\n"),
    ];
    let (found, warnings, notes) = run_with("ambiguous", "ParameterCheck", &ambiguous);
    assert!(found.is_empty(), "{found:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(notes.iter().any(|n| n.contains("ParameterCheck")), "{notes:?}");
}
