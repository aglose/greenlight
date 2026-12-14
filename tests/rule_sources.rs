//! `[detekt] rule-sources` as the binary runs it: `greenlight rules --sources` (the inventory with
//! each rule's status, its JSON, the hand-off configuration), the warnings and
//! `require-rule-sources` of `check`, and the
//! detekt configuration keys a custom-origin rule reads (`severity`, `aliases`, `ignoreAnnotated`,
//! `excludes`, as `tools/rulesrc/PROBE-FINDINGS.md` section 8 measured them for a plugin's rule).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_greenlight");

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", "").output().expect("run greenlight")
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

const PROVIDER: &str = r#"package com.example.rules

import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider

class ExampleRuleSetProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("ExampleRules")
    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::NoRunCatching, ::Quiet, ::Careful))
}
"#;

const RULES: &str = r#"package com.example.rules

import dev.detekt.api.Config
import dev.detekt.api.Rule
import org.jetbrains.kotlin.psi.KtClass

class NoRunCatching(config: Config) : Rule(config, "Avoid runCatching")

class Quiet(config: Config) : Rule(config, "Off unless turned on")

class Careful(config: Config) : Rule(config, "Catches what it calls") {
    override fun visitClass(klass: KtClass) {
        try {
            super.visitClass(klass)
        } catch (e: Exception) {
        }
    }
}
"#;

/// A project with a 2.x rule module (`rules/`) and a clean source file; `toml_extra` goes under
/// `[detekt]`.
fn project(tag: &str, toml_extra: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("greenlight-rule-sources-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "greenlight.toml", &format!("[detekt]\nconfig = \"detekt.yml\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\n{toml_extra}"));
    write(&root, "detekt.yml", "ExampleRules:\n  NoRunCatching:\n    active: true\n    excludes: ['**/generated/**']\n  Careful:\n    active: true\n");
    write(&root, "rules/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    write(&root, "rules/src/main/kotlin/com/example/rules/Provider.kt", PROVIDER);
    write(&root, "rules/src/main/kotlin/com/example/rules/Rules.kt", RULES);
    write(&root, "rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider", "com.example.rules.ExampleRuleSetProvider\n");
    write(&root, "app/src/main/kotlin/App.kt", "fun main() = Unit\nclass App\n");
    root
}

#[test]
fn rules_sources_lists_each_rule_with_its_status_and_why_one_does_not_run() {
    let root = project("list", "");
    let o = run(&["rules", "--sources", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    let lines: Vec<String> = out.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    assert!(lines.contains(&"ExampleRules NoRunCatching 2.x runs -".to_string()), "{out}");
    assert!(lines.contains(&"ExampleRules Quiet 2.x off: not turned on in the detekt configuration -".to_string()), "{out}");
    let careful = "ExampleRules Careful 2.x not run: `try { … }` (try-catch) at rules/src/main/kotlin/com/example/rules/Rules.kt:13:9 try { … } (try / catch) rules/src/main/kotlin/com/example/rules/Rules.kt:13";
    assert!(lines.contains(&careful.to_string()), "{out}");
    assert!(out.contains("3 rules in 1 rule set from 1 rule source: 1 run, 1 on and not run, 1 off"), "{out}");
    assert!(out.contains("1 active rule is not run here: keep it in the detekt run"), "{out}");

    let o = run(&["rules", "--sources", "--json", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let json = stdout(&o);
    assert!(json.contains("\"set\":\"ExampleRules\",\"id\":\"NoRunCatching\",\"id_from\":\"class-name\",\"class\":\"NoRunCatching\",\"api\":\"2.x\""), "{json}");
    assert!(json.contains("\"id\":\"NoRunCatching\"") && json.contains("\"status\":\"runs\",\"reason\":\"runs\",\"runs\":true"), "{json}");
    assert!(json.contains("\"status\":\"not-run\",\"reason\":\"not run: `try { … }` (try-catch) at rules/src/main/kotlin/com/example/rules/Rules.kt:13:9\",\"runs\":false"), "{json}");
    assert!(json.contains("\"blocker\":{\"construct\":\"try { … }\",\"reason\":\"try / catch\",\"file\":\"rules/src/main/kotlin/com/example/rules/Rules.kt\",\"line\":13}"), "{json}");

    // Only the rules the detekt run is still needed for, and the configuration for that run.
    let o = run(&["rules", "--sources", "--not-running", s(&root)]);
    assert!(stdout(&o).contains("Careful") && !stdout(&o).contains("NoRunCatching") && !stdout(&o).contains("Quiet "), "{}", stdout(&o));
    let o = run(&["rules", "--sources", "--not-running", "--format", "detekt-yml", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let yml = stdout(&o);
    assert!(yml.ends_with("ExampleRules:\n  active: true\n  Careful:\n    active: true\n"), "{yml}");
    assert!(yml.contains("#   [import]\n#   detekt = [\"build/reports/detekt/rule-sources.xml\"]"), "{yml}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rules_sources_usage_errors() {
    let root = project("usage", "");
    // The hand-off is for the rules that do not run.
    let o = run(&["rules", "--sources", "--format", "detekt-yml", s(&root)]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("pass --not-running"), "{}", stderr(&o));
    // Not a report format of `check`.
    let o = run(&["check", "--format", "detekt-yml", s(&root)]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("go with `greenlight rules --sources`"), "{}", stderr(&o));
    // No rule sources at all.
    let empty = root.join("app");
    let o = run(&["rules", "--sources", s(&empty)]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("no rule sources") && stderr(&o).contains("rule-sources"), "{}", stderr(&o));
    // --rule-sources names one on the command line instead.
    let o = run(&["rules", "--sources", "--rule-sources", "../rules", s(&empty)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stdout(&o).contains("NoRunCatching"), "{}", stdout(&o));
    // The allow-list, by table; the PSI members (P-psi) and their dump.
    let o = run(&["rules", "--source-subset"]);
    assert_eq!(code(&o), 0);
    assert!(stdout(&o).starts_with("language: ") && stdout(&o).contains("\npsi: ") && !stdout(&o).contains("source execution arrives in v0.3.0"), "{}", stdout(&o));
    let o = run(&["dump", "--psi-members", s(&root.join("app/src/main/kotlin/App.kt"))]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stdout(&o).starts_with("# members-v1 file=App.kt "), "{}", stdout(&o));
    let o = run(&["dump", "--psi-members", "--api", "3", s(&root.join("app/src/main/kotlin/App.kt"))]);
    assert_eq!(code(&o), 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn check_warns_about_each_active_source_rule_it_does_not_run_and_strict_mode_fails() {
    let root = project("check", "");
    let o = run(&["check", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let err = stderr(&o);
    assert!(err.contains("rule sources: ExampleRules > Careful (rules/src/main/kotlin/com/example/rules/Rules.kt:11) is on but does not run: `try { … }` (try-catch) at rules/src/main/kotlin/com/example/rules/Rules.kt:13:9"), "{err}");
    assert!(!err.contains("NoRunCatching"), "a rule that runs needs no word: {err}");
    assert!(!err.contains("Quiet"), "an inactive rule needs no word: {err}");
    // The source rule set is known: no "not detekt's" warning for it.
    assert!(!err.contains("rule set `ExampleRules`"), "{err}");

    let strict = project("strict", "require-rule-sources = true\n");
    let o = run(&["check", s(&strict)]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("require-rule-sources: 1 active source rule is not run"), "{}", stderr(&o));
    assert!(stderr(&o).contains("ExampleRules > Careful") && !stderr(&o).contains("ExampleRules > NoRunCatching"), "{}", stderr(&o));

    // A rule kept out of greenlight on purpose does not fail strict mode.
    let off = project("off", "require-rule-sources = true\nrule-sources-off = [\"Careful\"]\n");
    let o = run(&["check", s(&off)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let o = run(&["rules", "--sources", s(&off)]);
    assert!(stdout(&o).contains("off: kept out by rule-sources-off (on in detekt)"), "{}", stdout(&o));
    // It is still on in detekt: the hand-off keeps it.
    let o = run(&["rules", "--sources", "--not-running", "--format", "detekt-yml", s(&off)]);
    assert!(stdout(&o).contains("  Careful:\n    active: true\n"), "{}", stdout(&o));
    for r in [root, strict, off] {
        let _ = std::fs::remove_dir_all(&r);
    }
}

#[test]
fn a_missing_rule_source_fails_strict_mode_and_is_said() {
    let root = project("missing", "require-rule-sources = true\n");
    write(&root, "greenlight.toml", "[detekt]\nconfig = \"detekt.yml\"\nrule-sources = [\"nope\"]\nrequire-rule-sources = true\n");
    let o = run(&["check", s(&root)]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("nope: no such directory"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&root);
}

/// The detekt configuration of a custom-origin rule (a rule pack's here), as detekt reads it for a
/// plugin's rule: `severity` under the rule or else its set, `aliases` for `@Suppress`,
/// `ignoreAnnotated`, `excludes`.
#[test]
fn a_custom_rule_reads_severity_aliases_ignore_annotated_and_excludes() {
    let root = std::env::temp_dir().join(format!("greenlight-rule-sources-custom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "pack.yml", "pack: team\nrules:\n  - id: NoPrintln\n    message: No println.\n    any: [\"println($$$)\"]\n  - id: NoPrint\n    message: No print.\n    any: [\"print($$$)\"]\n");
    write(
        &root,
        "detekt.yml",
        "team:\n  severity: info\n  NoPrintln:\n    aliases: ['PrintAlias']\n    ignoreAnnotated: ['Skip']\n    excludes: ['**/Excluded.kt']\n  NoPrint:\n    severity: error\n",
    );
    write(
        &root,
        "src/A.kt",
        "annotation class Skip\n\nfun a() = println(1)\n\n@Suppress(\"PrintAlias\")\nfun b() = println(2)\n\n@Skip\nfun c() = println(3)\n\nfun d() = print(4)\n",
    );
    write(&root, "src/Excluded.kt", "fun e() = println(5)\n");
    let o = run(&["check", "--rules", s(&root.join("pack.yml")), "--detekt-config", s(&root.join("detekt.yml")), "--format", "json", "--no-baseline", s(&root.join("src"))]);
    let out = stdout(&o);
    assert_eq!(code(&o), 1, "{out}{}", stderr(&o));
    let custom: Vec<&str> = out.lines().filter(|l| l.contains("\"origin\":\"custom\"")).collect();
    // `a` (the set's severity) and `d` (its own); `b` by alias, `c` by annotation and
    // `Excluded.kt` by `excludes` are not reported.
    assert_eq!(custom.len(), 2, "{out}");
    assert!(custom[0].contains("\"rule\":\"NoPrintln\",\"origin\":\"custom\",\"file\":\"A.kt\",\"line\":3,\"col\":11,\"severity\":\"note\""), "{out}");
    assert!(custom[1].contains("\"rule\":\"NoPrint\",\"origin\":\"custom\",\"file\":\"A.kt\",\"line\":11,\"col\":11,\"severity\":\"error\""), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

/// Real rule modules (Apache-2.0, each with its `ORIGIN.md` and `LICENSE`), inventoried as
/// committed in `expected-inventory.txt`: detekt's 1.x template, and a 2.x module keyed by
/// `RuleName(…)` with a typed rule and a services file of the other generation.
#[test]
fn real_rule_modules_are_inventoried_as_committed() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rulesrc");
    for (name, module) in [("detekt-custom-rule-template", "."), ("aws-toolkit-jetbrains", "detekt-rules")] {
        let dir = base.join(name);
        let o = run(&["rules", "--sources", "--rule-sources", module, s(&dir)]);
        assert_eq!(code(&o), 0, "{name}: {}", stderr(&o));
        let want = std::fs::read_to_string(dir.join("expected-inventory.txt")).unwrap();
        assert_eq!(stdout(&o), want, "{name}");
    }
}

/// `init` finds the rule module a convention plugin adds to `detektPlugins` (Element X's form) and
/// writes `rule-sources`; a project it cannot find a directory for is named in a comment.
#[test]
fn init_writes_rule_sources_from_a_convention_plugin() {
    let root = std::env::temp_dir().join(format!("greenlight-rule-sources-init-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "settings.gradle.kts", "pluginManagement { includeBuild(\"build-logic\") }\ninclude(\":app\", \":tests:detekt-rules\")\n");
    write(&root, "build-logic/settings.gradle.kts", "rootProject.name = \"build-logic\"\n");
    write(&root, "build-logic/build.gradle.kts", "plugins { `kotlin-dsl` }\n");
    write(
        &root,
        "build-logic/src/main/kotlin/Conventions.kt",
        "fun Project.setupDetekt() {\n    dependencies.add(\"detektPlugins\", dependencies.project(mapOf(\"path\" to \":tests:detekt-rules\")))\n    dependencies.add(\"detektPlugins\", project(\":gone\"))\n}\n",
    );
    write(&root, "app/build.gradle.kts", "plugins { id(\"conventions\") }\n");
    write(&root, "tests/detekt-rules/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    write(&root, "tests/detekt-rules/src/main/kotlin/com/example/rules/Provider.kt", PROVIDER);
    write(&root, "tests/detekt-rules/src/main/kotlin/com/example/rules/Rules.kt", RULES);
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("#   tests/detekt-rules (by build-logic/src/main/kotlin/Conventions.kt)\n"), "{toml}");
    assert!(toml.contains("\nrule-sources = [\"tests/detekt-rules\"]\n"), "{toml}");
    assert!(toml.contains("adds the project :gone to detektPlugins, whose directory init did not find"), "{toml}");
    let cfg = greenlight::config::Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert_eq!(cfg.rule_sources, ["tests/detekt-rules"]);
    let o = run(&["rules", "--sources", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stdout(&o).contains("ExampleRules  NoRunCatching"), "{}", stdout(&o));
    let _ = std::fs::remove_dir_all(&root);
}

const HELPER_PROVIDER: &str = r#"package com.example.rules

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.Rule
import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider
import com.example.shared.isGeneric
import org.jetbrains.kotlin.psi.KtClass

class HelperProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("HelperSet")
    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::Generic))
}

class Generic(config: Config) : Rule(config, "Generic names") {
    override fun visitClass(klass: KtClass) {
        super.visitClass(klass)
        if (isGeneric(klass.name ?: "")) report(Finding(Entity.atName(klass), "generic"))
    }
}
"#;

/// The text with each line's runs of spaces made one.
fn squash(text: &str) -> String {
    text.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}

/// A rule module that imports a helper from a sibling module, and a build script that says
/// whether it depends on it.
fn helper_project(tag: &str, rules_script: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("greenlight-rule-sources-helper-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "greenlight.toml", "exclude = [\"rules/**\", \"shared/**\", \"*.kts\"]\n\n[detekt]\nconfig = \"detekt.yml\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\"]\n");
    write(&root, "detekt.yml", "HelperSet:\n  Generic:\n    active: true\n");
    write(&root, "settings.gradle.kts", "include(\":rules\", \":shared\")\n");
    write(&root, "rules/build.gradle.kts", rules_script);
    write(&root, "rules/src/main/kotlin/com/example/rules/Provider.kt", HELPER_PROVIDER);
    write(&root, "rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider", "com.example.rules.HelperProvider\n");
    write(&root, "shared/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    write(&root, "shared/src/main/kotlin/com/example/shared/Names.kt", "package com.example.shared\n\nfun isGeneric(name: String): Boolean = name == \"Manager\"\n");
    write(&root, "app/src/main/kotlin/App.kt", "class Manager\nclass Fine\n");
    root
}

#[test]
fn a_rule_module_reads_the_helper_module_its_build_script_depends_on() {
    let root = helper_project("dep", "dependencies {\n    implementation(project(\":shared\"))\n}\n");
    let o = run(&["rules", "--sources", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = squash(&stdout(&o));
    assert!(out.contains("HelperSet Generic 2.x runs"), "{out}");
    assert!(out.contains("note: rules: reads shared as helper code, which it depends on (implementation(project(\":shared\")) in rules/build.gradle.kts); no rule set of it is registered"), "{out}");
    // greenlight runs the rule with the helper's function, as detekt would.
    let o = run(&["check", "--format", "json", s(&root)]);
    assert!(stdout(&o).contains("Generic"), "{} {}", stdout(&o), stderr(&o));
    assert!(!stderr(&o).contains("does not run"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn without_the_dependency_the_helpers_name_is_refused_and_the_rule_does_not_run() {
    // `testImplementation` and an external coordinate are not followed.
    let root = helper_project("nodep", "dependencies {\n    testImplementation(project(\":shared\"))\n    implementation(\"com.example:shared:1.0\")\n}\n");
    let o = run(&["rules", "--sources", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = squash(&stdout(&o));
    assert!(out.contains("not run: `isGeneric"), "{out}");
    assert!(!out.contains("reads shared"), "{out}");
    let o = run(&["check", "--format", "json", s(&root)]);
    assert!(!stdout(&o).contains("Generic"), "a refused rule reports nothing: {}", stdout(&o));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn init_names_the_helper_modules_of_a_rule_module() {
    let root = std::env::temp_dir().join(format!("greenlight-rule-sources-init-helper-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "settings.gradle.kts", "include(\":app\", \":tests:detekt-rules\", \":tests:shared\")\n");
    write(&root, "app/build.gradle.kts", "dependencies {\n    detektPlugins(project(\":tests:detekt-rules\"))\n}\n");
    write(&root, "tests/detekt-rules/build.gradle.kts", "dependencies {\n    implementation(projects.tests.shared)\n}\n");
    write(&root, "tests/detekt-rules/src/main/kotlin/com/example/rules/Provider.kt", HELPER_PROVIDER);
    write(&root, "tests/detekt-rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider", "com.example.rules.HelperProvider\n");
    write(&root, "tests/shared/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    write(&root, "tests/shared/src/main/kotlin/com/example/shared/Names.kt", "package com.example.shared\n\nfun isGeneric(name: String): Boolean = name == \"Manager\"\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("\nrule-sources = [\"tests/detekt-rules\"]\n"), "{toml}");
    assert!(toml.contains("# tests/detekt-rules depends on helper code in this checkout"), "{toml}");
    assert!(toml.contains("#   tests/shared (implementation(projects.tests.shared) in tests/detekt-rules/build.gradle.kts)\n"), "{toml}");
    // The helper is not listed: it is read from the module's build script.
    let o = run(&["rules", "--sources", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stdout(&o).contains("reads tests/shared as helper code"), "{}", stdout(&o));
    assert!(squash(&stdout(&o)).contains("HelperSet Generic 2.x"), "{}", stdout(&o));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_listed_module_without_a_provider_is_helper_code_of_the_others() {
    let root = helper_project("listed", "plugins { kotlin(\"jvm\") }\n");
    write(&root, "greenlight.toml", "exclude = [\"rules/**\", \"shared/**\", \"*.kts\"]\n\n[detekt]\nconfig = \"detekt.yml\"\nbuild-upon-default-config = false\nrule-sources = [\"rules\", \"shared\"]\n");
    let o = run(&["rules", "--sources", s(&root)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = squash(&stdout(&o));
    assert!(out.contains("HelperSet Generic 2.x runs"), "{out}");
    assert!(out.contains("note: shared: provides no rule set; read as helper code of the other rule sources"), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

/// Issue 172, as reported: a 2.x rule that reads `parameter.symbol.name` in an analysis session runs
/// (`rules --sources`), and `check` with the stdlib on the classpath reports what detekt's full
/// analysis reports (`tests/fixtures/rulesrc/parameter-symbol`): `input` at 3:10, nothing on line 4.
#[test]
fn a_rule_reading_a_parameter_symbol_runs_and_reports_what_detekt_reports() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rulesrc/parameter-symbol");
    let root = std::env::temp_dir().join(format!("greenlight-rule-sources-symbol-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let read = |rel: &str| std::fs::read_to_string(case.join(rel)).unwrap();
    write(&root, "rules/src/main/kotlin/ps/Rules.kt", &read("rules/src/main/kotlin/ps/Rules.kt"));
    write(&root, "rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider", &read("rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider"));
    write(&root, "project/src/Sample.kt", &read("src/Sample.kt"));
    write(&root, "project/detekt.yml", &read("detekt.yml"));
    // With no library list, the typed rule runs only with `type-resolution = "full"`.
    let classpath = std::env::var_os("GREENLIGHT_TEST_CLASSPATH").map(PathBuf::from);
    let full = if classpath.is_some() { "" } else { "type-resolution = \"full\"\n" };
    write(&root, "project/greenlight.toml", &format!("[detekt]\nconfig = \"detekt.yml\"\nbuild-upon-default-config = false\n{full}"));
    let project = root.join("project");
    let rules = root.join("rules");
    let o = run(&["rules", "--sources", "--rule-sources", s(&rules), s(&project)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(squash(&stdout(&o)).contains("ParameterRules ParameterCheck 2.x runs -"), "{}", stdout(&o));
    let mut args = vec!["check", s(&project), "--no-baseline", "--format", "json", "--rule-sources", s(&rules)];
    if let Some(cp) = &classpath {
        args.extend(["--classpath", s(cp)]);
    }
    let o = run(&args);
    let out = stdout(&o);
    assert_eq!(code(&o), 1, "{out}{}", stderr(&o));
    assert!(out.contains("{\"rule\":\"ParameterCheck\",\"origin\":\"custom\",\"file\":\"src/Sample.kt\",\"line\":3,\"col\":10,\"severity\":\"error\",\"message\":\"Avoid input\"}"), "{out}");
    assert_eq!(out.matches("\"rule\":").count(), 1, "{out}");
    assert!(!stderr(&o).contains("ParameterCheck"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&root);
}

/// Issue 183, as reported: a 2.x rule that reads `resolveToCall()?.successfulVariableAccessCall()
/// ?.symbol?.name` of every name expression runs (`rules --sources`), and `check` with the stdlib
/// on the classpath reports what detekt's full analysis reports
/// (`tests/fixtures/rulesrc/variable-access-call`): the read of `input` at 3:27, nothing on line 4.
#[test]
fn a_rule_reading_a_variable_access_symbol_runs_and_reports_what_detekt_reports() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rulesrc/variable-access-call");
    let root = std::env::temp_dir().join(format!("greenlight-rule-sources-access-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let read = |rel: &str| std::fs::read_to_string(case.join(rel)).unwrap();
    write(&root, "rules/src/main/kotlin/vc/Rules.kt", &read("rules/src/main/kotlin/vc/Rules.kt"));
    write(&root, "rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider", &read("rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider"));
    write(&root, "project/src/Sample.kt", &read("src/Sample.kt"));
    write(&root, "project/detekt.yml", &read("detekt.yml"));
    // With no library list, the typed rule runs only with `type-resolution = "full"`.
    let classpath = std::env::var_os("GREENLIGHT_TEST_CLASSPATH").map(PathBuf::from);
    let full = if classpath.is_some() { "" } else { "type-resolution = \"full\"\n" };
    write(&root, "project/greenlight.toml", &format!("[detekt]\nconfig = \"detekt.yml\"\nbuild-upon-default-config = false\n{full}"));
    let project = root.join("project");
    let rules = root.join("rules");
    let o = run(&["rules", "--sources", "--rule-sources", s(&rules), s(&project)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(squash(&stdout(&o)).contains("ReadRules ParameterCheck 2.x runs -"), "{}", stdout(&o));
    let mut args = vec!["check", s(&project), "--no-baseline", "--format", "json", "--rule-sources", s(&rules)];
    if let Some(cp) = &classpath {
        args.extend(["--classpath", s(cp)]);
    }
    let o = run(&args);
    let out = stdout(&o);
    assert_eq!(code(&o), 1, "{out}{}", stderr(&o));
    assert!(out.contains("{\"rule\":\"ParameterCheck\",\"origin\":\"custom\",\"file\":\"src/Sample.kt\",\"line\":3,\"col\":27,\"severity\":\"error\",\"message\":\"Read of input\"}"), "{out}");
    assert_eq!(out.matches("\"rule\":").count(), 1, "{out}");
    // Nothing stopped: the names greenlight does not answer (the package, the types) are withheld.
    assert!(!stderr(&o).contains("warning"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&root);
}

/// Issue 183, the related use case: a 2.x rule that reads the enclosing call's
/// `singleFunctionCallOrNull()?.argumentMapping` of each parameter passed on runs
/// (`rules --sources`), and `check` reports what detekt's full analysis reports
/// (`tests/fixtures/rulesrc/forwarding-call`): forwarding to the same-named parameter told apart
/// from another overload's parameter, nothing for a local.
#[test]
fn a_rule_reading_an_argument_mapping_runs_and_reports_what_detekt_reports() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rulesrc/forwarding-call");
    let root = std::env::temp_dir().join(format!("greenlight-rule-sources-mapping-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let read = |rel: &str| std::fs::read_to_string(case.join(rel)).unwrap();
    write(&root, "rules/src/main/kotlin/fc/Rules.kt", &read("rules/src/main/kotlin/fc/Rules.kt"));
    write(&root, "rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider", &read("rules/src/main/resources/META-INF/services/dev.detekt.api.RuleSetProvider"));
    write(&root, "project/src/Sample.kt", &read("src/Sample.kt"));
    write(&root, "project/detekt.yml", &read("detekt.yml"));
    let classpath = std::env::var_os("GREENLIGHT_TEST_CLASSPATH").map(PathBuf::from);
    let full = if classpath.is_some() { "" } else { "type-resolution = \"full\"\n" };
    write(&root, "project/greenlight.toml", &format!("[detekt]\nconfig = \"detekt.yml\"\nbuild-upon-default-config = false\n{full}"));
    let project = root.join("project");
    let rules = root.join("rules");
    let o = run(&["rules", "--sources", "--rule-sources", s(&rules), s(&project)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(squash(&stdout(&o)).contains("ForwardRules ForwardCheck 2.x runs -"), "{}", stdout(&o));
    let mut args = vec!["check", s(&project), "--no-baseline", "--format", "json", "--rule-sources", s(&rules)];
    if let Some(cp) = &classpath {
        args.extend(["--classpath", s(cp)]);
    }
    let o = run(&args);
    let out = stdout(&o);
    assert_eq!(code(&o), 1, "{out}{}", stderr(&o));
    let finding = |line: u32, col: u32, message: &str| format!("{{\"rule\":\"ForwardCheck\",\"origin\":\"custom\",\"file\":\"src/Sample.kt\",\"line\":{line},\"col\":{col},\"severity\":\"error\",\"message\":\"{message}\"}}");
    for (line, col, message) in [
        (10, 33, "Forwards input to the same-named parameter"),
        (11, 39, "Forwards input to parameter other"),
        (12, 51, "Forwards input to the same-named parameter"),
        (12, 58, "Forwards total to parameter count"),
        (13, 60, "Forwards total to parameter count"),
        (13, 75, "Forwards input to the same-named parameter"),
    ] {
        assert!(out.contains(&finding(line, col, message)), "{line}:{col} {message}\n{out}");
    }
    assert_eq!(out.matches("\"rule\":").count(), 6, "{out}");
    assert!(!stderr(&o).contains("warning"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&root);
}
