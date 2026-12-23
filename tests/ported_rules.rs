//! The Detector- and Rule-shaped API (`greenlight::api`): the three ported rules of
//! `examples/ported/` on `tests/fixtures/ported`, their configuration and suppression, the type
//! queries' three answers, and `greenlight parity --custom` against the originals' reports.

#[path = "../examples/ported/mod.rs"]
mod ported;

use greenlight::api::lint::{detector, Category, Detector, GradleContext, GradleDependency, Issue, JavaContext, Severity, Uast};
use greenlight::config::Config;
use greenlight::engine::Engine;
use greenlight::rules::Registry;
use std::path::{Path, PathBuf};

/// A detector that says, for every class, what the type queries answer about it.
struct Probe;

static PROBE: Issue = Issue::create("TypeQueryProbe", "Probe", "Reports the type queries' answers.", Category::LINT, 1, Severity::Info).disabled_by_default();
static PROBES: &[&Issue] = &[&PROBE];

fn say(a: Option<bool>) -> &'static str {
    match a {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    }
}

impl Detector for Probe {
    fn issues(&self) -> &'static [&'static Issue] {
        PROBES
    }

    fn applicable_uast_types(&self) -> &'static [Uast] {
        &[Uast::Class]
    }

    fn visit_class(&self, cx: &mut JavaContext, class: u32) {
        let base = cx.is_subtype_of(class, "p.Base");
        let marker = cx.has_annotation(class, "p.Marker");
        let anns = cx.annotations(class).map(|a| a.join(",")).unwrap_or_else(|| "unknown".into());
        let at = cx.name_location(class);
        cx.report(&PROBE, at, format!("Base: {}, Marker: {}, annotations: {}", say(base), say(marker), anns));
    }
}

fn register(r: &mut Registry) {
    ported::register(r);
    r.checks.push(detector(Probe));
    r.kt.push(greenlight::api::detekt::rule(BooleanParamNaming));
    r.kt.push(greenlight::api::detekt::rule(TransitiveSerializable));
    r.kt.push(greenlight::api::detekt::rule(GradleKaptRule));
    r.checks.push(detector(ExpandedUastDetector));
    r.checks.push(detector(GradleKaptDetector));
    r.checks.push(detector(CallProbe));
    r.checks.push(detector(DependencyProbe));
}

const IDS: &[&str] = &["DesignSystemComposable", "DesignSystemDialog", "NoInitBlockWithInject", "SemanticColorToken"];

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ported")
}

/// Run the registered rules named `only` on `root`, with a detekt-style configuration.
fn run(root: &Path, only: &[&str], yaml: &str) -> Vec<String> {
    greenlight::rules::extend_registry(register);
    let mut cfg = Config::new(root.to_path_buf());
    cfg.only = only.iter().map(|s| s.to_string()).collect();
    cfg.detekt_text = yaml.to_string();
    cfg.detekt = greenlight::yaml::parse(yaml);
    let run = Engine::new(cfg).run();
    let mut out: Vec<String> = run.findings.iter().map(|f| format!("{}:{}:{} {} {}", run.files[f.file as usize].rel, f.line, f.col, run.metas[f.rule as usize].id, f.msg)).collect();
    out.sort();
    out
}

#[test]
fn the_ported_rules_report_what_their_originals_do() {
    let found = run(&fixture(), IDS, "");
    let expected = [
        "app/src/main/java/com/example/Injected.kt:15:5 NoInitBlockWithInject `Cache` has an `@Inject` constructor: move the work of its `init` block out of construction.",
        "app/src/main/java/com/example/Injected.kt:6:5 NoInitBlockWithInject `Repository` has an `@Inject` constructor: move the work of its `init` block out of construction.",
        "app/src/main/java/com/example/Screens.kt:11:5 DesignSystemComposable Use `DsButton` from the design system instead of Material's `Button`",
        "app/src/main/java/com/example/Screens.kt:12:5 DesignSystemComposable Use `DsOutlinedButton` from the design system instead of Material's `OutlinedButton`",
        "app/src/main/java/com/example/Screens.kt:14:5 DesignSystemDialog Use `DsDialog` instead of `AlertDialog.Builder`",
        "app/src/main/res/layout/screen.xml:12:28 SemanticColorToken Use a semantic colour token (`?attr/…`) instead of the palette colour `@color/blue_500`",
        "app/src/main/res/layout/screen.xml:24:19 SemanticColorToken Use a semantic colour token (`?attr/…`) instead of the palette colour `@color/palette_brand`",
        "app/src/main/res/layout/screen.xml:7:25 SemanticColorToken Use a semantic colour token (`?attr/…`) instead of the palette colour `@color/grey_50`",
        "app/src/main/res/values/styles.xml:4:9 SemanticColorToken Use a semantic colour token (`?attr/…`) instead of the palette colour `@color/blue_700`",
    ];
    assert_eq!(found, expected);
}

#[test]
fn a_detekt_shaped_rule_reads_its_options_and_switch_from_the_detekt_configuration() {
    // Another annotation: only the class whose constructor carries it.
    let found = run(&fixture(), &["NoInitBlockWithInject"], "team-rules:\n  NoInitBlockWithInject:\n    injectAnnotations: ['com.example.ds.Inject']\n");
    assert_eq!(found, ["app/src/main/java/com/example/Injected.kt:27:5 NoInitBlockWithInject `OtherInject` has an `@Inject` constructor: move the work of its `init` block out of construction."]);
    // `active: false` turns it off (`--only` would turn it back on, as for detekt's rules).
    greenlight::rules::extend_registry(register);
    let mut cfg = Config::new(fixture());
    cfg.detekt = greenlight::yaml::parse("team-rules:\n  NoInitBlockWithInject:\n    active: false\n");
    let engine = Engine::new(cfg);
    let i = engine.metas.iter().position(|m| m.id == "NoInitBlockWithInject").unwrap();
    assert!(!engine.states[i].active);
    // `excludes` keeps it out of files.
    let found = run(&fixture(), &["NoInitBlockWithInject"], "team-rules:\n  NoInitBlockWithInject:\n    excludes: ['**/Injected.kt']\n");
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn type_queries_answer_yes_no_or_unknown() {
    let dir = std::env::temp_dir().join(format!("greenlight-api-probe-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("src/P.kt"),
        "package p\n\nannotation class Marker\n\nopen class Base\n\n@Marker\nclass Direct : Base()\n\nclass Indirect : Direct2()\n\nopen class Direct2 : Base()\n\nclass Other\n\n@Unknown\nclass Unresolved : Missing()\n",
    )
    .unwrap();
    let found = run(&dir, &["TypeQueryProbe"], "");
    let _ = std::fs::remove_dir_all(&dir);
    let expected = [
        "src/P.kt:10:7 TypeQueryProbe Base: yes, Marker: no, annotations: ",
        "src/P.kt:12:12 TypeQueryProbe Base: yes, Marker: no, annotations: ",
        "src/P.kt:14:7 TypeQueryProbe Base: no, Marker: no, annotations: ",
        "src/P.kt:17:7 TypeQueryProbe Base: unknown, Marker: unknown, annotations: unknown",
        // An annotation class's supertype `kotlin.Annotation` is not known without the standard
        // library: whether it is a `Base` cannot be told.
        "src/P.kt:3:18 TypeQueryProbe Base: unknown, Marker: no, annotations: ",
        "src/P.kt:5:12 TypeQueryProbe Base: yes, Marker: no, annotations: ",
        "src/P.kt:8:7 TypeQueryProbe Base: yes, Marker: yes, annotations: p.Marker",
    ];
    assert_eq!(found, expected);
}

/// `greenlight parity --custom`, as a rule crate's own `greenlight` runs it: the ports against the
/// originals' reports, every finding matched.
#[test]
fn parity_compares_custom_ids_with_the_originals_reports() {
    let root = fixture();
    let out = std::env::temp_dir().join(format!("greenlight-api-parity-{}.txt", std::process::id()));
    let args = |report: &str, file: &str| -> Vec<String> {
        ["greenlight", "parity", root.to_str().unwrap(), "--custom", report, root.join(file).to_str().unwrap(), "--output", out.to_str().unwrap(), "--quiet"].iter().map(|s| s.to_string()).collect()
    };
    let lint = greenlight::cli::run_with(args("--lint-report", "lint-results.xml"), register);
    let table = std::fs::read_to_string(&out).unwrap();
    assert_eq!(lint, 0, "{table}");
    for id in ["DesignSystemComposable", "DesignSystemDialog", "SemanticColorToken"] {
        assert!(table.lines().any(|l| l.starts_with(id) && l.ends_with("exact")), "{id} not exact:\n{table}");
    }
    // A built-in rule is not compared, and the probe (off by default) does not run.
    assert!(!table.contains("TypeQueryProbe") && !table.contains("HardcodedText"), "{table}");
    let detekt = greenlight::cli::run_with(args("--detekt-report", "detekt-results.xml"), register);
    let table = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    assert_eq!(detekt, 0, "{table}");
    assert!(table.lines().any(|l| l.starts_with("NoInitBlockWithInject") && l.ends_with("exact")), "{table}");
}

// --- Batch 3.2 worked custom rules ------------------------------------------------------------

static BOOL_PARAM_INFO: greenlight::api::detekt::RuleInfo =
    greenlight::api::detekt::RuleInfo::new("team", "BooleanParamNaming", "Boolean parameters must start with is/has.").inactive();

struct BooleanParamNaming;

impl greenlight::api::detekt::Rule for BooleanParamNaming {
    fn info(&self) -> &'static greenlight::api::detekt::RuleInfo {
        &BOOL_PARAM_INFO
    }

    fn visit_value_parameter(&self, cx: &mut greenlight::api::detekt::RuleContext, parameter: u32) {
        let f = cx.file();
        let Some(tref) = f.tree.child(parameter, greenlight::api::detekt::K::TypeReference) else { return };
        let Some(ty) = cx.type_of_ref(tref) else { return };
        if !ty.is("kotlin.Boolean") {
            return;
        }
        let Some(name_bytes) = f.name(parameter) else { return };
        let name = std::str::from_utf8(name_bytes).unwrap_or("");
        if !name.starts_with("is") && !name.starts_with("has") {
            cx.report(greenlight::api::detekt::Finding::new(
                greenlight::api::detekt::Entity::at_name(parameter),
                format!("Boolean parameter `{name}` (nullable={}) should start with `is` or `has`.", ty.is_nullable()),
            ));
        }
    }
}

static TRANSITIVE_SER_INFO: greenlight::api::detekt::RuleInfo =
    greenlight::api::detekt::RuleInfo::new("team", "TransitiveSerializable", "Properties of @Serializable classes must be @Serializable.").inactive();

struct TransitiveSerializable;

impl greenlight::api::detekt::Rule for TransitiveSerializable {
    fn info(&self) -> &'static greenlight::api::detekt::RuleInfo {
        &TRANSITIVE_SER_INFO
    }

    fn visit_class(&self, cx: &mut greenlight::api::detekt::RuleContext, class: u32) {
        if cx.has_annotation(class, "p.Serializable") != Some(true) {
            return;
        }
        let f = cx.file();
        let Some(name_bytes) = f.name(class) else { return };
        let fq = format!("p.{}", std::str::from_utf8(name_bytes).unwrap_or(""));
        let Some(props) = cx.class_properties(&fq) else { return };
        for prop in props {
            let Some(ty) = &prop.ty else { continue };
            let target_fq = if ty.is("p.Box") {
                ty.args.first().and_then(|a| a.as_ref()).map(|t| t.fq.as_str())
            } else {
                Some(ty.fq.as_str())
            };
            let Some(tfq) = target_fq else { continue };
            if tfq.starts_with("kotlin.") {
                continue;
            }
            if cx.class_has_annotation(tfq, "p.Serializable") == Some(false) {
                cx.report(greenlight::api::detekt::Finding::new(
                    greenlight::api::detekt::Entity::at_name(class),
                    format!("property `{}` references non-@Serializable `{tfq}`", prop.name),
                ));
            }
        }
    }
}

static GRADLE_KAPT_RULE_INFO: greenlight::api::detekt::RuleInfo =
    greenlight::api::detekt::RuleInfo::new("team", "NoKaptInGradleScript", "Prefer ksp over kapt.").inactive();

struct GradleKaptRule;

impl greenlight::api::detekt::Rule for GradleKaptRule {
    fn info(&self) -> &'static greenlight::api::detekt::RuleInfo {
        &GRADLE_KAPT_RULE_INFO
    }

    fn visits_scripts(&self) -> bool {
        true
    }

    fn visit_call_expression(&self, cx: &mut greenlight::api::detekt::RuleContext, call: u32) {
        if cx.file().script && greenlight::api::detekt::psi::callee_name(cx.file(), call) == Some(b"kapt") {
            cx.report(greenlight::api::detekt::Finding::new(
                greenlight::api::detekt::Entity::from(call),
                "Use ksp instead of kapt in Gradle scripts.",
            ));
        }
    }
}

static EXPANDED_UAST_ISSUE: Issue =
    Issue::create("ExpandedUastProbe", "Expanded UAST probe", "Exercises new UAST hooks and Resolver queries.", Category::CORRECTNESS, 5, Severity::Warning)
        .disabled_by_default();
static EXPANDED_UAST_ISSUES: &[&Issue] = &[&EXPANDED_UAST_ISSUE];

struct ExpandedUastDetector;

impl Detector for ExpandedUastDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        EXPANDED_UAST_ISSUES
    }

    fn applicable_uast_types(&self) -> &'static [Uast] {
        &[Uast::File, Uast::Import, Uast::Property, Uast::ValueParameter, Uast::CallExpression, Uast::ReferenceExpression]
    }

    fn visit_file(&self, cx: &mut JavaContext, file: u32) {
        let at = cx.location(file);
        cx.report(&EXPANDED_UAST_ISSUE, at, "visited file");
    }

    fn visit_import(&self, cx: &mut JavaContext, import: u32) {
        if cx.text(import).contains("DeprecatedApi") {
            let at = cx.location(import);
            cx.report(&EXPANDED_UAST_ISSUE, at, "forbidden import");
        }
    }

    fn visit_property(&self, cx: &mut JavaContext, property: u32) {
        if cx.file().name(property) == Some(b"badProp") {
            let init = greenlight::api::lint::psi::initializer(cx.file(), property);
            let ty = init.and_then(|e| cx.type_of_expr(e)).map(|t| t.fq).unwrap_or_else(|| "unknown".into());
            let at = cx.name_location(property);
            cx.report(&EXPANDED_UAST_ISSUE, at, format!("prop init type={ty}"));
        }
    }

    fn visit_value_parameter(&self, cx: &mut JavaContext, param: u32) {
        if cx.file().name(param) == Some(b"flag") {
            let at = cx.name_location(param);
            cx.report(&EXPANDED_UAST_ISSUE, at, "visited value param");
        }
    }

    fn visit_call_expression(&self, cx: &mut JavaContext, call: u32) {
        if greenlight::api::lint::psi::callee_name(cx.file(), call) == Some(b"draw") {
            let in_comp = cx.is_in_composable(call);
            let recv = cx.receiver_type(call).map(|t| t.fq).unwrap_or_else(|| "none".into());
            let at = cx.location(call);
            cx.report(&EXPANDED_UAST_ISSUE, at, format!("draw recv={recv} composable={}", say(in_comp)));
        }
    }

    fn visit_reference_expression(&self, cx: &mut JavaContext, reference: u32) {
        if cx.text(reference) == "magicRef" {
            let ty = cx.type_of_expr(reference).map(|t| t.fq).unwrap_or_else(|| "unknown".into());
            let at = cx.location(reference);
            cx.report(&EXPANDED_UAST_ISSUE, at, format!("ref type={ty}"));
        }
    }
}

static GRADLE_KAPT_LINT_ISSUE: Issue =
    Issue::create("GradleKaptLint", "Gradle kapt detector", "Detects kapt in build.gradle.kts.", Category::CORRECTNESS, 5, Severity::Warning)
        .disabled_by_default();
static GRADLE_KAPT_LINT_ISSUES: &[&Issue] = &[&GRADLE_KAPT_LINT_ISSUE];

struct GradleKaptDetector;

impl Detector for GradleKaptDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        GRADLE_KAPT_LINT_ISSUES
    }

    fn visits_scripts(&self) -> bool {
        true
    }

    fn applicable_uast_types(&self) -> &'static [Uast] {
        &[Uast::CallExpression]
    }

    fn visit_call_expression(&self, cx: &mut JavaContext, call: u32) {
        if cx.file().script && greenlight::api::lint::psi::callee_name(cx.file(), call) == Some(b"kapt") {
            let at = cx.location(call);
            cx.report(&GRADLE_KAPT_LINT_ISSUE, at, "lint: avoid kapt in Gradle script");
        }
    }
}

#[test]
fn expanded_resolver_queries_uast_hooks_and_gradle_scripts() {
    let dir = std::env::temp_dir().join(format!("greenlight-api-expanded-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("app/src/main/kotlin/p")).unwrap();
    std::fs::create_dir_all(dir.join("app/src/main/kotlin/kotlin")).unwrap();
    std::fs::create_dir_all(dir.join("app/src/main/kotlin/androidx/compose/runtime")).unwrap();
    std::fs::write(dir.join("settings.gradle.kts"), "include(\":app\")\n").unwrap();
    std::fs::write(
        dir.join("app/build.gradle.kts"),
        "plugins { kotlin(\"jvm\") }\ndependencies {\n    kapt(\"com.example:proc:1.0\")\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("app/src/main/kotlin/kotlin/Boolean.kt"),
        "package kotlin\n\nclass Boolean\nclass Int\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("app/src/main/kotlin/androidx/compose/runtime/Composable.kt"),
        "package androidx.compose.runtime\n\nannotation class Composable\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("app/src/main/kotlin/p/Model.kt"),
        "package p\n\nannotation class Serializable\nclass Box<T>(val value: T)\nclass Plain(val x: Int)\n@Serializable class GoodChild(val id: Int)\nclass Canvas { fun draw() {} }\nobject DeprecatedApi\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("app/src/main/kotlin/p/Usage.kt"),
        r#"package p

import androidx.compose.runtime.Composable
import p.DeprecatedApi

@Serializable
data class Payload(val ok: GoodChild, val bad: Plain, val boxed: Box<Plain>)

fun render(flag: Boolean, isReady: Boolean, count: Int) {
    val c = Canvas()
    c.draw()
    val badProp = Canvas()
    val magicRef = c
    magicRef.draw()
}

@Composable
fun Screen(c: Canvas) {
    c.draw()
}
"#,
    )
    .unwrap();

    // 1. BooleanParamNaming + TransitiveSerializable (typed detekt rules).
    let detekt_found = run(&dir, &["BooleanParamNaming", "TransitiveSerializable"], "");
    assert_eq!(
        detekt_found,
        [
            "app/src/main/kotlin/p/Usage.kt:7:12 TransitiveSerializable property `bad` references non-@Serializable `p.Plain`",
            "app/src/main/kotlin/p/Usage.kt:7:12 TransitiveSerializable property `boxed` references non-@Serializable `p.Plain`",
            "app/src/main/kotlin/p/Usage.kt:9:12 BooleanParamNaming Boolean parameter `flag` (nullable=false) should start with `is` or `has`.",
        ]
    );

    // 2. Expanded UAST hooks (File, Import, Property, ValueParameter, CallExpression, ReferenceExpression)
    //    plus type_of_expr, receiver_type, and is_in_composable.
    let uast_found = run(&dir, &["ExpandedUastProbe"], "");
    assert!(uast_found.iter().any(|s| s.contains("Usage.kt:1:1 ExpandedUastProbe visited file")), "{uast_found:?}");
    assert!(uast_found.iter().any(|s| s.contains("Usage.kt:4:1 ExpandedUastProbe forbidden import")), "{uast_found:?}");
    assert!(uast_found.iter().any(|s| s.contains("Usage.kt:9:12 ExpandedUastProbe visited value param")), "{uast_found:?}");
    assert!(uast_found.iter().any(|s| s.contains("Usage.kt:11:5 ExpandedUastProbe draw recv=p.Canvas composable=no")), "{uast_found:?}");
    assert!(uast_found.iter().any(|s| s.contains("Usage.kt:12:9 ExpandedUastProbe prop init type=p.Canvas")), "{uast_found:?}");
    assert!(uast_found.iter().any(|s| s.contains("Usage.kt:14:5 ExpandedUastProbe ref type=p.Canvas")), "{uast_found:?}");
    assert!(uast_found.iter().any(|s| s.contains("Usage.kt:19:5 ExpandedUastProbe draw recv=p.Canvas composable=yes")), "{uast_found:?}");

    // 3. Gradle Kotlin script visiting for both custom detekt::Rule and custom lint::Detector.
    let gradle_found = run(&dir, &["NoKaptInGradleScript", "GradleKaptLint"], "");
    assert_eq!(
        gradle_found,
        [
            "app/build.gradle.kts:3:5 GradleKaptLint lint: avoid kapt in Gradle script",
            "app/build.gradle.kts:3:5 NoKaptInGradleScript Use ksp instead of kapt in Gradle scripts.",
        ]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// --- Member calls on classes declared in the sources (#207) -----------------------------------

static CALL_PROBE: Issue = Issue::create("CallResolveProbe", "Call probe", "Reports what each call resolves to.", Category::LINT, 1, Severity::Info).disabled_by_default();
static CALL_PROBES: &[&Issue] = &[&CALL_PROBE];

/// Says, for every call named `Button`, `Text` or `forEach`, what `visit_method_call` is given.
struct CallProbe;

impl Detector for CallProbe {
    fn issues(&self) -> &'static [&'static Issue] {
        CALL_PROBES
    }

    fn applicable_method_names(&self) -> &'static [&'static str] {
        &["Button", "Text", "forEach"]
    }

    fn visit_method_call(&self, cx: &mut JavaContext, call: u32, method: &greenlight::api::lint::Method) {
        let at = cx.location(call);
        let class = method.containing_class().unwrap_or("-");
        let pkg = method.package().unwrap_or("-");
        cx.report(&CALL_PROBE, at, format!("{} class={class} package={pkg}", method.name));
    }
}

fn run_call_probe(root: &Path, classpath: Option<&Path>) -> Vec<String> {
    greenlight::rules::extend_registry(register);
    let mut cfg = Config::new(root.to_path_buf());
    cfg.only = vec!["CallResolveProbe".into()];
    if let Some(cp) = classpath {
        cfg.read_classpath_file(cp);
        cfg.lib_cache = None;
    }
    let run = Engine::new(cfg).run();
    let mut out: Vec<String> = run.findings.iter().map(|f| format!("{}:{}:{} {}", run.files[f.file as usize].rel, f.line, f.col, f.msg)).collect();
    out.sort();
    out
}

#[test]
fn member_calls_on_classes_declared_in_the_sources_resolve() {
    let dir = std::env::temp_dir().join(format!("greenlight-api-members-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/androidx/compose/material3")).unwrap();
    std::fs::create_dir_all(dir.join("src/p")).unwrap();
    std::fs::write(
        dir.join("src/androidx/compose/material3/Material.kt"),
        "package androidx.compose.material3\n\nfun Text(text: String) {}\n\nclass Toolbox {\n    fun Text(text: String) {}\n    companion object {\n        fun Button(label: String) {}\n    }\n}\n\nobject Kit {\n    fun Button(label: String) {}\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/p/Screen.kt"),
        r#"package p

import androidx.compose.material3.Kit
import androidx.compose.material3.Text
import androidx.compose.material3.Toolbox

class Holder(val toolbox: Toolbox)

fun Toolbox.Text(size: Int) {}

fun Screen(holder: Holder, maybe: Toolbox?) {
    Text("x")
    Toolbox().Text("x")
    Kit.Button("x")
    val toolbox: Toolbox = Toolbox()
    toolbox.Text("x")
    val inferred = Toolbox()
    inferred.Text("x")
    holder.toolbox.Text("x")
    Toolbox.Button("x")
    Toolbox.Companion.Button("x")
    androidx.compose.material3.Text("x")
    androidx.compose.material3.Kit.Button("x")
    maybe?.Text("x")
    toolbox.Text(5)
    toolbox.Text(mystery())
}
"#,
    )
    .unwrap();
    let found = run_call_probe(&dir, None);
    let cp = std::env::var_os("GREENLIGHT_TEST_CLASSPATH").map(PathBuf::from);
    let with_cp = cp.map(|cp| run_call_probe(&dir, Some(&cp)));
    let _ = std::fs::remove_dir_all(&dir);
    // Each location starts at the call's receiver, as lint's `getLocation(call)` does.
    let member = |line: u32, name: &str, class: &str| format!("src/p/Screen.kt:{line}:5 {name} class=androidx.compose.material3.{class} package=-");
    let top = |line: u32, pkg: &str| format!("src/p/Screen.kt:{line}:5 Text class=- package={pkg}");
    // A constructor call, an object, a typed local, an inferred one, a property, the companion
    // (named or not), a `?.` call: the member, as a library class's would be. `toolbox.Text(5)`
    // is not (an `Int` is no `String`: the extension beside it, which with no classpath cannot be
    // told from the others of that name, is what applies), nor is a call with an argument of
    // unknown type.
    let mut expected = vec![
        top(12, "androidx.compose.material3"),
        member(13, "Text", "Toolbox"),
        member(14, "Button", "Kit"),
        member(16, "Text", "Toolbox"),
        member(18, "Text", "Toolbox"),
        member(19, "Text", "Toolbox"),
        member(20, "Button", "Toolbox.Companion"),
        member(21, "Button", "Toolbox.Companion"),
        member(24, "Text", "Toolbox"),
    ];
    expected.sort();
    assert_eq!(found, expected);
    // With the standard library, the extensions of a name are known: the fully qualified calls
    // resolve, and `toolbox.Text(5)` is the extension.
    if let Some(with_cp) = with_cp {
        expected.extend([top(22, "androidx.compose.material3"), member(23, "Button", "Kit"), top(25, "p")]);
        expected.sort();
        assert_eq!(with_cp, expected);
    }
}

/// Members of `androidx.compose.material3` classes beside extensions of the same name in the
/// caller's package. Real lint (lint-tests 32.6.0-alpha02, a detector reporting
/// `method.containingClass?.qualifiedName` for every `Text`/`forEach` call, these two files with
/// the caller's package `test.pkg`) resolves them as the comments below say. Wherever lint names
/// the extension (`CallsKt`) or the standard library, the member does not apply or is not the
/// call: with no classpath the extensions cannot all be told, so greenlight must leave those
/// calls unresolved, never take the member.
#[test]
fn member_calls_that_do_not_surely_apply_stay_unresolved() {
    let dir = std::env::temp_dir().join(format!("greenlight-api-members-not-sure-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/androidx/compose/material3")).unwrap();
    std::fs::create_dir_all(dir.join("src/p")).unwrap();
    std::fs::write(
        dir.join("src/androidx/compose/material3/Probe.kt"),
        r#"package androidx.compose.material3

class W {
    fun Text(f: (Int) -> Unit) {}
}

class Hider {
    @Deprecated("x", level = DeprecationLevel.HIDDEN)
    fun Text(text: String) {}
}

class Warned {
    @Deprecated("x")
    fun Text(text: String) {}
}

class N {
    fun Text(text: String) {}
}

class P {
    private fun Text(text: String) {}
}

open class Q {
    protected fun Text(text: String) {}
}

class I {
    internal fun Text(text: String) {}
}

class G {
    fun <T : Number> Text(t: T) {}
}

class V {
    fun Text(vararg n: Int) {}
}

class FE : Iterable<String> {
    override fun iterator(): Iterator<String> = emptyList<String>().iterator()
    fun forEach(action: (String) -> Unit) {}
}

class Errored {
    @Deprecated("x", level = DeprecationLevel.ERROR)
    fun Text(text: String) {}
}
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("src/p/Calls.kt"),
        r#"package p

import androidx.compose.material3.Errored
import androidx.compose.material3.FE
import androidx.compose.material3.G
import androidx.compose.material3.Hider
import androidx.compose.material3.I
import androidx.compose.material3.N
import androidx.compose.material3.P
import androidx.compose.material3.Q
import androidx.compose.material3.V
import androidx.compose.material3.W
import androidx.compose.material3.Warned

fun W.Text(f: (String) -> Unit) {}
fun Hider.Text(text: String) {}
fun Warned.Text(text: String) {}
fun N?.Text(text: String) {}
fun P.Text(text: String) {}
fun Q.Text(text: String) {}
fun I.Text(text: String) {}
fun G.Text(t: String) {}
fun V.Text(s: String) {}
fun Errored.Text(text: String) {}

fun Screen(n: N?) {
    W().Text { s: String -> }
    W().Text { i: Int -> }
    W().Text { }
    Hider().Text("x")
    Warned().Text("x")
    n.Text("x")
    n?.Text("x")
    P().Text("x")
    Q().Text("x")
    I().Text("x")
    G().Text("x")
    V().Text("x")
    FE().forEach { }
    Errored().Text("x")
}
"#,
    )
    .unwrap();
    let found = run_call_probe(&dir, None);
    let cp = std::env::var_os("GREENLIGHT_TEST_CLASSPATH").map(PathBuf::from);
    let with_cp = cp.map(|cp| run_call_probe(&dir, Some(&cp)));
    let _ = std::fs::remove_dir_all(&dir);
    let member = |line: u32, class: &str| format!("src/p/Calls.kt:{line}:5 Text class=androidx.compose.material3.{class} package=-");
    // Real lint, line by line:
    //   27 `W().Text { s: String -> }`  CallsKt: the lambda's declared `String` is no `Int`
    //   28 `W().Text { i: Int -> }`     W (greenlight: unresolved, a typed lambda is never sure)
    //   29 `W().Text { }`               W
    //   30 `Hider().Text("x")`          CallsKt: a HIDDEN member is not seen
    //   31 `Warned().Text("x")`         Warned: a WARNING-level deprecation hides nothing
    //   32 `n.Text("x")`, `n: N?`       CallsKt: the member needs a receiver that is not null
    //   33 `n?.Text("x")`               N
    //   34 `P().Text("x")`              CallsKt: private
    //   35 `Q().Text("x")`              CallsKt: protected
    //   36 `I().Text("x")`              I, as `Text$app` (greenlight: unresolved, internal)
    //   37 `G().Text("x")`              CallsKt: a `String` is no `Number`
    //   38 `V().Text("x")`              CallsKt: a `String` is no `Int`
    //   39 `FE().forEach { }`           kotlin.collections.CollectionsKt___CollectionsKt (@HidesMembers)
    //   40 `Errored().Text("x")`        Errored: an ERROR-level deprecation hides nothing
    let mut expected = vec![member(29, "W"), member(31, "Warned"), member(33, "N"), member(40, "Errored")];
    expected.sort();
    assert_eq!(found, expected);
    // With the standard library the extensions are known: whatever resolves is what lint says
    // (today the private and vararg cases, to the extension; a member and an extension that
    // both fit are left to `narrow`, which leaves them unresolved).
    if let Some(with_cp) = with_cp {
        let ext = |line: u32| format!("src/p/Calls.kt:{line}:5 Text class=- package=p");
        let mut lint: Vec<String> = [27, 30, 32, 34, 35, 37, 38].into_iter().map(ext).collect();
        lint.extend([member(28, "W"), member(29, "W"), member(31, "Warned"), member(33, "N"), member(40, "Errored")]);
        lint.push("src/p/Calls.kt:39:5 forEach class=- package=kotlin.collections".into());
        let wrong: Vec<&String> = with_cp.iter().filter(|s| !lint.contains(s)).collect();
        assert!(wrong.is_empty(), "not as lint resolves them: {wrong:?}");
        assert!(with_cp.contains(&ext(34)) && with_cp.contains(&ext(38)), "{with_cp:?}");
    }
}

/// A Java getter's `int` stays one where the project overrides it without a written type: no
/// override can narrow it. The finding is what detekt 2.0.0-alpha.7 reports with full analysis.
#[test]
fn an_overridden_java_getter_keeps_its_primitive_type() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_CLASSPATH").map(PathBuf::from) else { return };
    let dir = std::env::temp_dir().join(format!("greenlight-java-getter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("Format.kt"),
        "package p\n\nimport java.text.DecimalFormat\n\nclass Format(private val items: List<String>) : DecimalFormat() {\n    override fun getMultiplier() = items.size\n}\n\nfun multiplier(format: Format) {\n    (0 until format.multiplier).forEach {\n        println()\n        println(it)\n    }\n}\n",
    )
    .unwrap();
    let mut cfg = Config::new(dir.clone());
    cfg.only = vec!["MultilineLambdaItParameter".into()];
    cfg.read_classpath_file(&cp);
    cfg.lib_cache = None;
    let run = Engine::new(cfg).run();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(run.findings.iter().map(|f| (f.line, f.col)).collect::<Vec<_>>(), [(10, 41)]);
}

// --- Dependency declarations of build scripts (issue #192) -------------------------------------

static DEPENDENCY_PROBE: Issue =
    Issue::create("DependencyProbe", "Dependency probe", "Reports every dependency declaration it is handed, at each cookie.", Category::LINT, 1, Severity::Info).disabled_by_default();
static DEPENDENCY_PROBES: &[&Issue] = &[&DEPENDENCY_PROBE];

/// Reports every declaration it is handed: what, and where each of lint's three cookies is.
struct DependencyProbe;

impl Detector for DependencyProbe {
    fn issues(&self) -> &'static [&'static Issue] {
        DEPENDENCY_PROBES
    }
    fn wants_gradle_dependencies(&self) -> bool {
        true
    }
    fn check_dsl_property_assignment(&self, cx: &mut GradleContext, dep: &GradleDependency) {
        let (value, property, statement) = (cx.value_location(dep), cx.property_location(dep), cx.statement_location(dep));
        let msg = |at: &str| format!("{at} {} {} {:?} {} {}/{}", dep.property, dep.value, dep.kind, dep.notation, dep.parent, dep.parent_parent.unwrap_or("-"));
        cx.report(&DEPENDENCY_PROBE, value, msg("value"));
        cx.report(&DEPENDENCY_PROBE, property, msg("property"));
        cx.report(&DEPENDENCY_PROBE, statement, msg("statement"));
    }
}

fn gradle_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ported-gradle")
}

/// The port of a lint `GradleScanner` (`examples/ported/sample_only_dependency.rs`): a
/// sample-only dependency is reported in `app`, at the value as lint's `valueCookie` (a comment
/// before it moves nothing), and not under `samples/`, not in `constraints { }` (lint's `parent`
/// is then `constraints`), not where a `//noinspection` comment suppresses it, not as a string
/// coordinate (lint's `value` is then the string), and not in a Groovy `build.gradle`.
#[test]
fn a_gradle_scanner_port_reports_a_dependency_outside_the_allowed_directories() {
    let found = run(&gradle_fixture(), &["SampleOnlyDependency"], "");
    assert_eq!(
        found,
        [
            "app/build.gradle.kts:12:20 SampleOnlyDependency `libs.example.images` is for the samples only: declare it in a module under `samples/`",
            "app/build.gradle.kts:13:45 SampleOnlyDependency `libs.example.images` is for the samples only: declare it in a module under `samples/`",
        ]
    );
    // A lint issue: `lint.xml` turns it off, as lint's.
    let dir = std::env::temp_dir().join(format!("greenlight-ported-gradle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&gradle_fixture(), &dir);
    std::fs::write(dir.join("lint.xml"), "<lint>\n    <issue id=\"SampleOnlyDependency\">\n        <ignore path=\"app/build.gradle.kts\" />\n    </issue>\n</lint>\n").unwrap();
    assert!(run(&dir, &["SampleOnlyDependency"], "").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

/// What a subscribing rule is handed, and where each cookie is: every declaration greenlight
/// recognises in the Kotlin build scripts, and nothing of the Groovy one.
#[test]
fn a_subscribing_rule_is_handed_each_declaration_with_lints_three_locations() {
    let found = run(&gradle_fixture(), &["DependencyProbe"], "");
    let expected: Vec<String> = [
        ("app", 11, 5, 20, "implementation libs.example.core Catalog libs.example.core dependencies/-"),
        ("app", 12, 5, 20, "implementation libs.example.images Catalog libs.example.images dependencies/-"),
        ("app", 13, 5, 45, "debugImplementation libs.example.images Catalog libs.example.images dependencies/-"),
        ("app", 15, 5, 24, "testImplementation libs.example.images Catalog libs.example.images dependencies/-"),
        ("app", 16, 5, 20, "implementation \"com.example:images:1.0.0\" Coordinate com.example:images dependencies/-"),
        ("app", 18, 9, 24, "implementation libs.example.images Catalog libs.example.images constraints/dependencies"),
        ("samples/demo", 11, 5, 20, "implementation libs.example.images Catalog libs.example.images dependencies/-"),
    ]
    .iter()
    .flat_map(|&(module, line, at, value_at, what)| {
        let file = format!("{module}/build.gradle.kts");
        [format!("{file}:{line}:{value_at} DependencyProbe value {what}"), format!("{file}:{line}:{at} DependencyProbe property {what}"), format!("{file}:{line}:{at} DependencyProbe statement {what}")]
    })
    .collect();
    let mut expected = expected;
    expected.sort();
    // Line 15's `//noinspection SampleOnlyDependency` names another issue: the probe's stay.
    assert_eq!(found, expected);
    assert!(!found.iter().any(|l| l.starts_with("legacy/")), "a Groovy build script has no declarations: {found:#?}");
}

/// A Groovy `build.gradle` hands nothing over, whatever it holds (even text a Kotlin parser would
/// take): greenlight never parses Groovy; such checks stay with Android Lint.
#[test]
fn a_groovy_build_script_hands_no_declaration_over() {
    let dir = std::env::temp_dir().join(format!("greenlight-groovy-deps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("app")).unwrap();
    std::fs::write(dir.join("settings.gradle"), "include ':app'\n").unwrap();
    std::fs::write(dir.join("app/build.gradle"), "plugins { id(\"com.android.application\") }\n\ndependencies {\n    implementation(libs.example.images)\n}\n").unwrap();
    assert!(run(&dir, &["DependencyProbe", "SampleOnlyDependency"], "").is_empty());
    // The same script as `build.gradle.kts`: handed over.
    std::fs::rename(dir.join("app/build.gradle"), dir.join("app/build.gradle.kts")).unwrap();
    assert_eq!(run(&dir, &["SampleOnlyDependency"], "").len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What greenlight adds to lint's three: the notation and its kind, for the aliases of the
/// reference fixture (`tests/fixtures/ported-gradle-lint/aliases/`): a catalog accessor of any
/// depth, a bundle or a second catalog's, and a coordinate with or without a version, `@aar`, a
/// classifier or a template, all as `group:artifact`; a parenthesised accessor unwrapped.
#[test]
fn a_declaration_carries_its_notation_and_kind() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ported-gradle-lint");
    let found = run(&root, &["DependencyProbe"], "");
    let at = |line: u32| -> String {
        let prefix = format!("aliases/build.gradle.kts:{line}:");
        let hit = found.iter().find(|l| l.starts_with(&prefix) && l.contains(" DependencyProbe value ")).unwrap_or_else(|| panic!("line {line}: {found:#?}"));
        hit.split_once(" DependencyProbe value ").unwrap().1.to_string()
    };
    assert_eq!(at(16), "implementation libs.example.images Catalog libs.example.images dependencies/-");
    assert_eq!(at(17), "implementation libs.example.images.extra Catalog libs.example.images.extra dependencies/-");
    assert_eq!(at(18), "implementation libs.example.ui.compose.material Catalog libs.example.ui.compose.material dependencies/-");
    assert_eq!(at(19), "implementation libs.bundles.ui Catalog libs.bundles.ui dependencies/-");
    assert_eq!(at(20), "implementation deps.extra Catalog deps.extra dependencies/-");
    assert_eq!(at(22), "extras \"com.example:images\" Coordinate com.example:images dependencies/-");
    assert_eq!(at(23), "implementation \"com.example:images:1.0.0\" Coordinate com.example:images dependencies/-");
    assert_eq!(at(24), "extras \"com.example:images:1.0.0@aar\" Coordinate com.example:images dependencies/-");
    assert_eq!(at(25), "extras \"com.example:images:1.0.0:sources@jar\" Coordinate com.example:images dependencies/-");
    assert_eq!(at(26), "implementation \"com.example:images:$version\" Coordinate com.example:images dependencies/-");
    assert_eq!(at(28), "implementation (libs.example.images) Catalog libs.example.images dependencies/-");
}
