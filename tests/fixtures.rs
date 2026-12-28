//! Every fixture under `tests/fixtures` is a small project with the real tool's report beside it
//! (`expected.xml`, made by detekt's or lint's own command line). greenlight must report exactly the
//! same findings: same rule, file, line, column and message.
//!
//! - `tests/fixtures/detekt/<RuleId>[-<variant>]/`: Kotlin files, an optional `config.yml`.
//! - `tests/fixtures/lint/<module>/<case>/`: a project in lint's command-line layout.
//!
//! A fixture may carry a `greenlight.toml` with the settings its real-tool run had (lint's
//! `check-test-sources`, a `[lint] config = "lint.xml"`, SDK levels): one `expected.xml` per case,
//! the case's options beside it.

use greenlight::config::Config;
use greenlight::engine::Engine;
use greenlight::oracle;
use std::path::{Path, PathBuf};

fn dirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = match std::fs::read_dir(p) {
        Ok(rd) => rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect(),
        Err(_) => Vec::new(),
    };
    v.sort();
    v
}

/// Run one fixture; the differences, if any, as text. A known-gap case (its directory's name starts
/// with `gap-`) shows what greenlight deliberately does not report (lint's answer needs types there):
/// it may miss findings, but never report one lint does not, nor at another column or with
/// another message.
fn check(root: &Path, only: Vec<String>, detekt: bool, min_sdk: Option<u32>) -> Option<String> {
    let gap = root.file_name().is_some_and(|n| n.to_string_lossy().starts_with("gap-"));
    // A case's own settings (`greenlight.toml`: lint's `check-test-sources`, a `lint.xml`, SDK levels)
    // stand for the options its real-tool command line was run with.
    let toml = root.join("greenlight.toml");
    let mut cfg = if toml.is_file() { Config::load(root.to_path_buf(), &toml).unwrap() } else { Config::new(root.to_path_buf()) };
    cfg.only = only;
    // Only the rules of the tool that made expected.xml: lint and compose-rules share some ids
    // (ComposableNaming, CompositionLocalNaming).
    if detekt {
        cfg.lint_enabled = false;
    } else {
        cfg.detekt_enabled = false;
    }
    cfg.exclude.push("expected.xml".into());
    cfg.exclude.push("greenlight.toml".into());
    if detekt {
        cfg.detekt_all_rules = true;
        let yml = root.join("config.yml");
        if yml.is_file() {
            cfg.detekt = greenlight::yaml::parse(&std::fs::read_to_string(yml).unwrap());
            // detekt was run with `--config config.yml` and without
            // `--build-upon-default-config`: only that file's rules and settings exist.
            cfg.detekt_defaults = false;
        }
    }
    if let Some(sdk) = min_sdk {
        if !cfg.min_sdk_known {
            cfg.min_sdk = sdk;
            cfg.min_sdk_known = true;
        }
    }
    let expected_path = root.join("expected.xml");
    let mut expected = if detekt { oracle::read_detekt(&expected_path, root) } else { oracle::read_lint(&expected_path, root, Some("")) }.ok()?;
    let engine = Engine::new(cfg);
    let run = engine.run();
    // ConvertToWebp breaks equal-size ties by Java HashMap<File, Long> bucket order of the
    // absolute path where lint ran. When a checked-in expected.xml was generated under a different
    // checkout root, accept any tied largest file in the same res/ directory.
    if !detekt {
        for exp in &mut expected {
            if exp.rule != "ConvertToWebp" {
                continue;
            }
            let exp_res = exp.file.rsplit_once('/').and_then(|(d, _)| d.rsplit_once('/')).map(|(r, _)| r);
            let exp_len = std::fs::metadata(root.join(&exp.file)).ok().map(|m| m.len());
            if let (Some(er), Some(el)) = (exp_res, exp_len) {
                if let Some(act_file) = run.findings.iter().find_map(|f| {
                    if run.metas[f.rule as usize].id != "ConvertToWebp" {
                        return None;
                    }
                    let af = &run.files[f.file as usize].rel;
                    let ar = af.rsplit_once('/').and_then(|(d, _)| d.rsplit_once('/')).map(|(r, _)| r);
                    if ar == Some(er) && std::fs::metadata(root.join(af)).ok().map(|m| m.len()) == Some(el) {
                        Some(af.clone())
                    } else {
                        None
                    }
                }) {
                    exp.file = act_file;
                }
            }
        }
    }
    let active = |id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
    let table = oracle::compare(&run, &expected, &active, false);
    let mut out = String::new();
    for (rule, p) in &table {
        let wrong = if gap { p.extra != 0 || p.same_col != p.both || p.same_msg != p.both || p.same_sev != p.both } else { !p.exact() };
        if wrong {
            out.push_str(&format!(
                "  {rule}: both {} missed {} extra {} col ok {} msg ok {} severity ok {}\n",
                p.both, p.missed, p.extra, p.same_col, p.same_msg, p.same_sev
            ));
            for e in &p.sev_examples {
                out.push_str(&format!("    severity {e}\n"));
            }
            for e in &p.missed_examples {
                out.push_str(&format!("    missed  {e}\n"));
            }
            for e in &p.extra_examples {
                out.push_str(&format!("    extra   {e}\n"));
            }
            for e in &p.msg_examples {
                out.push_str(&format!("    message {e}\n"));
            }
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Fixtures that once crashed `check --all-rules` with every rule on, the libraries unread, as
/// the command line runs them without a model: CoroutineLaunchedInTestWithoutRunTest indexed the
/// project's files by a file id (out of bounds on the lint fixtures), and the nullness flow typed a
/// function calling itself, its stated type unknown without the libraries, until the stack
/// overflowed (`Own16Nullness.kt`'s `h6`), and the resolver followed `const val SELF = SELF`
/// around for ever (`non_constant_resource_id/scopes`). Run in the debug build of the tests,
/// where frames are largest. Only that it finishes is checked: each fixture's own test checks the findings.
#[test]
fn all_rules_without_libraries_do_not_crash() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for dir in [
        "lint/gradle_options",
        "lint/ignore_without_reason",
        "lint/sdk_suppress",
        "lint/non_constant_resource_id/scopes",
        "types/UnnecessaryNotNullOperator",
        "types/UnnecessarySafeCall",
        "types/UnreachableCode",
        "types/UnsafeCallOnNullableType",
    ] {
        let root = base.join(dir);
        assert!(root.is_dir(), "{dir} is gone");
        let mut cfg = Config::new(root);
        cfg.detekt_all_rules = true;
        cfg.exclude.push("expected.xml".into());
        let run = Engine::new(cfg).run();
        assert!(run.stats.sem_files > 0, "{dir}: no file was resolved, so the type rules did not run");
    }
}

/// Custom rule packs: `tests/fixtures/custom/<name>/` holds `rules.yml`, sources, and the report
/// of the tool the pack reproduces (detekt with the original plugin), `expected.xml`.
#[test]
fn custom_packs_match_their_originals() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/custom");
    let mut failures = Vec::new();
    for dir in dirs(&base) {
        let pack = dir.join("rules.yml");
        let loaded = greenlight::custom::load(&pack).unwrap();
        let examples = greenlight::custom::run_tests(&loaded);
        if !examples.is_empty() {
            failures.push(format!("{}: examples\n  {}", dir.display(), examples.join("\n  ")));
        }
        let ids: Vec<String> = loaded.tests.iter().map(|(id, _)| id.clone()).collect();
        let mut cfg = Config::new(dir.clone());
        cfg.only = ids;
        cfg.exclude = vec!["expected.xml".into(), "rules.yml".into()];
        cfg.rule_packs = vec![pack];
        let expected = oracle::read_detekt(&dir.join("expected.xml"), &dir).unwrap();
        let engine = Engine::new(cfg);
        let run = engine.run();
        let active = |id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
        for (rule, p) in oracle::compare(&run, &expected, &active, false) {
            if p.missed != 0 || p.extra != 0 || p.same_col != p.both || p.same_msg != p.both {
                failures.push(format!("{}: {rule} both {} missed {} extra {}", dir.display(), p.both, p.missed, p.extra));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `android:minSdkVersion` of the fixture's manifest, if it has one.
fn manifest_min_sdk(root: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(root.join("AndroidManifest.xml")).ok()?;
    let at = text.find("minSdkVersion=\"")? + "minSdkVersion=\"".len();
    text[at..].split('"').next()?.parse().ok()
}

#[test]
fn detekt_fixtures_match_detekt() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/detekt");
    let known: Vec<&str> = greenlight::rules::detekt::known().iter().filter(|(_, on)| *on).map(|(m, _)| m.id).collect();
    let (mut ran, mut failures) = (0, Vec::new());
    for dir in dirs(&base) {
        if !dir.join("expected.xml").is_file() {
            continue;
        }
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let rule = name.split('-').next().unwrap().to_string();
        if !known.contains(&rule.as_str()) {
            continue;
        }
        // A path with `|` (`src/adv/a|b/Pipe.kt`) can't exist on Windows, so CI leaves it out of
        // the checkout there; the fixture's expected.xml still names it.
        if cfg!(windows) && name == "InvalidPackageDeclaration" {
            continue;
        }
        ran += 1;
        if let Some(diff) = check(&dir, vec![rule], true, None) {
            failures.push(format!("{name}\n{diff}"));
        }
    }
    eprintln!("detekt fixtures: {ran} run, {} differ", failures.len());
    assert!(failures.is_empty(), "fixtures that differ from detekt:\n{}", failures.join("\n"));
}

#[test]
fn lint_fixtures_match_lint() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint");
    let modules = greenlight::rules::lint::modules();
    let (mut ran, mut failures) = (0, Vec::new());
    for module_dir in dirs(&base) {
        let module = module_dir.file_name().unwrap().to_string_lossy().to_string();
        let Some((_, issues, true)) = modules.iter().find(|(m, _, _)| *m == module) else { continue };
        let only: Vec<String> = issues.iter().map(|m| m.id.to_string()).collect();
        // A case is a directory with an `expected.xml`; a directory without one groups cases.
        let mut cases = Vec::new();
        for d in dirs(&module_dir) {
            if d.join("expected.xml").is_file() {
                cases.push(d);
            } else {
                cases.extend(dirs(&d).into_iter().filter(|c| c.join("expected.xml").is_file()));
            }
        }
        for case in cases {
            ran += 1;
            // lint was run with the case's `lint.xml`: an issue it sets to `ignore` is off, so the
            // detector's `isEnabled` branches for that subset are what expected.xml shows.
            // Cross-detector adversarial cases record the oracle's --check list.
            // The parent directory alone would exercise just the first detector.
            let mut only = only.clone();
            // --only forces issues on, even when the Gradle oracle's checkOnly
            // omitted them. Use the union of the fixture modules' explicit lists.
            if module == "gradle" {
                let mut cfg = Config::new(case.clone());
                greenlight::lintopts::scan(&mut cfg);
                let selected: Vec<_> = cfg.lint_found.scopes.iter().flat_map(|s| &s.opts.check_only).map(String::as_str).collect();
                if !selected.is_empty() {
                    let expected = oracle::read_lint(&case.join("expected.xml"), &case, Some("")).unwrap();
                    assert!(expected.iter().all(|e| selected.contains(&e.rule.as_str())), "incomplete checkOnly in {}", case.display());
                    only.retain(|id| selected.contains(&id.as_str()));
                }
            }
            let ids = case.join("ISSUES");
            if ids.exists() {
                let text = std::fs::read_to_string(&ids).unwrap();
                for id in text.split([',', '\n']).map(str::trim).filter(|id| !id.is_empty()) {
                    if !only.iter().any(|other| other == id) {
                        only.push(id.to_string());
                    }
                }
            }
            let lint_xml = case.join("lint.xml");
            if lint_xml.is_file() {
                let mut c = Config::new(case.clone());
                c.load_lint_xml(&lint_xml).unwrap();
                // `<issue id="all" severity="ignore"/>` turns off every issue not named on its own.
                let named = |id: &str| c.lint_issues.iter().find(|i| i.id == id).map(|i| i.severity);
                let all_off = named("all") == Some(Some(None));
                only.retain(|id| match named(id) {
                    Some(sev) => sev != Some(None),
                    None => !all_off,
                });
            }
            if let Some(diff) = check(&case, only, false, manifest_min_sdk(&case)) {
                failures.push(format!("{module}/{}\n{diff}", case.strip_prefix(&module_dir).unwrap().display()));
            }
        }
    }
    eprintln!("lint fixtures: {ran} run, {} differ", failures.len());
    assert!(failures.is_empty(), "fixtures that differ from lint:\n{}", failures.join("\n"));
}

/// Rules that resolve names and types: `tests/fixtures/types/<RuleId>/` holds detekt's own test
/// cases for the rule and the report of detekt run with `--analysis-mode full` against the Kotlin
/// standard library and the JDK. greenlight may leave a finding out where it cannot resolve
/// (`missed.txt` holds how many it is known to; more is a regression), but must never report
/// one detekt does not, nor at another place or with another message.
///
/// Needs the libraries: `GREENLIGHT_TEST_CLASSPATH` names a file listing kotlin-stdlib's jar and
/// the JDK's `java.base.jmod` (`tools/ci/classpath.sh` makes one). Skipped without it, with the
/// reason printed, unless the libraries are required (`CI` or `GREENLIGHT_REQUIRE_CLASSPATH` is
/// set): then a missing classpath, a missing archive or a fixture skipped for lacking a library
/// fails the test. A fixture that needs another library says so in `requires.txt`, and is skipped
/// when the classpath does not have it.
///
/// Each rule runs three times: reading the libraries and keeping nothing, reading them and
/// keeping what was read, and from what was kept. The three must find the same.
#[test]
fn type_fixtures_never_over_report() {
    let required = ["CI", "GREENLIGHT_REQUIRE_CLASSPATH"].iter().any(|v| std::env::var(v).is_ok_and(|v| !matches!(v.trim(), "" | "0" | "false")));
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_CLASSPATH") else {
        assert!(!required, "types fixtures: GREENLIGHT_TEST_CLASSPATH is not set, and the libraries are required here (CI or GREENLIGHT_REQUIRE_CLASSPATH is set); run tools/ci/classpath.sh");
        println!("types fixtures: skipped (GREENLIGHT_TEST_CLASSPATH is not set)");
        return;
    };
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/types");
    let mut failures = Vec::new();
    let (mut both, mut missed) = (0, 0);
    let kept = std::env::temp_dir().join(format!("greenlight-test-{}-fixtures", std::process::id()));
    let _ = std::fs::remove_dir_all(&kept);
    let cp_text = std::fs::read_to_string(&cp).unwrap_or_default();
    if required {
        let entries: Vec<&str> = greenlight::paths::classpath_entries(&cp_text);
        let gone: Vec<&&str> = entries.iter().filter(|e| !Path::new(e).is_file()).collect();
        assert!(entries.len() >= 3 && gone.is_empty(), "types fixtures: the classpath list {} must name existing archives (kotlin-stdlib, java.base.jmod, kotlinx-coroutines), missing: {gone:?}", cp.to_string_lossy());
    }
    for dir in dirs(&base) {
        let rule = dir.file_name().unwrap().to_string_lossy().to_string();
        // `requires.txt`: libraries the fixture compiles against besides the standard library,
        // one part of a jar's file name per line. Without them on the classpath it is skipped.
        let requires = std::fs::read_to_string(dir.join("requires.txt")).unwrap_or_default();
        let lacking: Vec<&str> = requires.lines().map(str::trim).filter(|r| !r.is_empty() && !cp_text.lines().any(|l| Path::new(l.trim()).file_name().is_some_and(|n| n.to_string_lossy().contains(r)))).collect();
        if !lacking.is_empty() {
            assert!(!required, "types fixtures: {rule} needs {}, which the classpath does not have, and the libraries are required here", lacking.join(", "));
            println!("types fixtures: {rule} skipped (the classpath has no {})", lacking.join(", "));
            continue;
        }
        let run_with = |lib_cache: Option<&Path>| {
            let mut cfg = Config::new(dir.clone());
            cfg.only = vec![rule.clone()];
            cfg.lint_enabled = false;
            cfg.detekt_all_rules = true;
            cfg.exclude.push("expected.xml".into());
            cfg.read_classpath_file(Path::new(&cp));
            cfg.lib_cache = lib_cache.map(Path::to_path_buf);
            let engine = Engine::new(cfg);
            let run = engine.run();
            (engine, run)
        };
        let found = |run: &greenlight::engine::Run| run.findings.iter().map(|f| (f.rule, f.file, f.line, f.col, f.msg.clone())).collect::<Vec<_>>();
        let expected = oracle::read_detekt(&dir.join("expected.xml"), &dir).unwrap();
        let (engine, run) = run_with(None);
        let (_, cold) = run_with(Some(&kept));
        let (_, warm) = run_with(Some(&kept));
        if found(&cold) != found(&run) || found(&warm) != found(&run) {
            failures.push(format!("{rule}: the findings differ with the libraries kept between runs ({} plain, {} keeping, {} from what was kept)\n", run.findings.len(), cold.findings.len(), warm.findings.len()));
        }
        // A rule that is syntax alone with the fixture's options (LongParameterList's defaults) asks
        // the libraries nothing, so nothing is read or kept.
        let resolves = run.stats.sem_files > 0;
        if cold.stats.lib_opened && !cold.stats.lib_saved {
            failures.push(format!("{rule}: the libraries were read and nothing was kept\n"));
        }
        if resolves && (warm.stats.lib_opened || warm.stats.lib_cached == 0) {
            failures.push(format!("{rule}: the second run read the libraries again\n"));
        }
        let active = |id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
        let allowed: u32 = std::fs::read_to_string(dir.join("missed.txt")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        for (r, p) in &oracle::compare(&run, &expected, &active, false) {
            both += p.both;
            missed += p.missed;
            if p.extra != 0 || p.same_col != p.both || p.same_msg != p.both || p.missed as u32 > allowed {
                let mut out = format!("{r}: both {} missed {} (allowed {allowed}) extra {} col ok {} msg ok {}\n", p.both, p.missed, p.extra, p.same_col, p.same_msg);
                for e in p.extra_examples.iter().chain(&p.missed_examples).chain(&p.msg_examples) {
                    out.push_str(&format!("    {e}\n"));
                }
                failures.push(out);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&kept);
    println!("types fixtures: {both} findings decided, {missed} left to the real tool");
    assert!(failures.is_empty(), "type fixtures differ:\n{}", failures.join("\n"));
}

/// `tests/fixtures/ktlint/<rule>[--<variant>]/`: Kotlin files, a `.editorconfig` (with `root = true`,
/// so nothing above the fixture counts), and ktlint 1.8.0's checkstyle report of them as
/// `expected.xml` (`tools/ktlint/run.sh lint --out expected.xml DIR`). `<rule>` is the id in the
/// `standard` rule set. The report holds every rule's findings; only the fixture's rule is
/// compared.
#[test]
fn ktlint_fixtures_match_ktlint() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ktlint");
    let known: Vec<&str> = greenlight::rules::ktlint::known().iter().filter(|(_, on)| *on).map(|(m, _)| m.id).collect();
    let (mut ran, mut failures) = (0, Vec::new());
    for dir in dirs(&base) {
        if !dir.join("expected.xml").is_file() {
            continue;
        }
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        // `ktlint-suppression` is the engine's own rule, of the `internal` rule set.
        let base_name = name.split("--").next().unwrap();
        let rule = if base_name == "ktlint-suppression" { format!("internal:{base_name}") } else { format!("standard:{base_name}") };
        assert!(known.contains(&rule.as_str()), "{name}: {rule} is not implemented");
        ran += 1;
        let mut cfg = Config::new(dir.clone());
        cfg.only = vec![rule.clone()];
        cfg.detekt_enabled = false;
        cfg.lint_enabled = false;
        cfg.ktlint_enabled = true;
        cfg.exclude.push("expected.xml".into());
        let expected = oracle::read_ktlint(&dir.join("expected.xml"), &dir).unwrap();
        let engine = Engine::new(cfg);
        let run = engine.run();
        let active = |id: &str| id == rule;
        for (r, p) in oracle::compare(&run, &expected, &active, false) {
            if !p.exact() {
                let mut s = format!("{name}: {r} both {} missed {} extra {} col ok {} msg ok {}\n", p.both, p.missed, p.extra, p.same_col, p.same_msg);
                for e in p.missed_examples.iter() {
                    s.push_str(&format!("    missed  {e}\n"));
                }
                for e in p.extra_examples.iter() {
                    s.push_str(&format!("    extra   {e}\n"));
                }
                for e in p.msg_examples.iter() {
                    s.push_str(&format!("    message {e}\n"));
                }
                failures.push(s);
            }
        }
    }
    eprintln!("ktlint fixtures: {ran} run, {} differ", failures.len());
    assert!(failures.is_empty(), "fixtures that differ from ktlint:\n{}", failures.join("\n"));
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

/// lint's baselines have no line or column, one per module with paths relative to it, and an app
/// module's (`checkDependencies`) holds its dependencies' findings as `../core/…`. Made from a
/// fixture's real report by taking those away, they must compare as the report itself does.
#[test]
fn lint_baselines_without_lines_match_as_the_report_does() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint/hardcoded_values/engine_xml");
    let root = std::env::temp_dir().join(format!("greenlight-baseline-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&case, &root.join("core"));
    std::fs::create_dir_all(root.join("app")).unwrap();
    let report = std::fs::read_to_string(case.join("expected.xml")).unwrap();
    // Each `<issue …/>` element, without its location's line and column.
    let issues: Vec<String> = report
        .split("\n    <issue")
        .skip(1)
        .map(|s| {
            let s = &s[..s.find("</issue>").unwrap() + "</issue>".len()];
            let s: Vec<&str> = s.lines().filter(|l| !l.trim_start().starts_with("line=\"") && !l.trim_start().starts_with("column=\"")).collect();
            format!("    <issue{}", s.join("\n"))
        })
        .collect();
    assert!(issues.len() >= 4);
    let baseline = |issues: &[String]| format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<issues format=\"6\" by=\"lint 9.6.0\" type=\"baseline\">\n{}\n</issues>\n", issues.join("\n"));
    let (core, app) = issues.split_at(issues.len() / 2);
    // The location's file attribute ends the element when line and column are gone.
    let close = |s: &String| s.replace("\"\n    </issue>", "\"/>\n    </issue>");
    let core: Vec<String> = core.iter().map(close).collect();
    let app: Vec<String> = app.iter().map(close).map(|s| s.replace("file=\"", "file=\"../core/")).collect();
    std::fs::write(root.join("core/lint-baseline.xml"), baseline(&core)).unwrap();
    std::fs::write(root.join("app/lint-baseline.xml"), baseline(&app)).unwrap();

    let parity = |root: &Path, reports: &[PathBuf]| {
        let mut cfg = Config::new(greenlight::paths::canonical(&root).unwrap());
        cfg.only = vec!["HardcodedText".to_string()];
        cfg.detekt_enabled = false;
        cfg.exclude = vec!["**/expected.xml".into(), "**/lint-baseline.xml".into()];
        cfg.min_sdk = 21;
        cfg.min_sdk_known = true;
        let root = cfg.root.clone();
        let engine = Engine::new(cfg);
        let run = engine.run();
        let mut expected = Vec::new();
        for r in reports {
            expected.extend(oracle::read_lint(r, &root, None).unwrap());
        }
        oracle::place_by_text(&mut expected, &run, &root);
        let active = |id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
        let p = &oracle::compare(&run, &expected, &active, false)["HardcodedText"];
        (p.both, p.missed, p.extra, p.same_col, p.same_msg)
    };
    let want = parity(&case, &[case.join("expected.xml")]);
    let got = parity(&root, &[root.join("core/lint-baseline.xml"), root.join("app/lint-baseline.xml")]);
    // Another message on a line that reads the same is a match with a different message; an entry
    // whose line no longer reads the same is missed, and meets no finding without a line.
    let mut changed = app.clone();
    changed[0] = changed[0].replacen("message=\"Hardcoded string", "message=\"Hard-coded string", 1);
    changed.push(changed[0].replacen("errorLine1=\"", "errorLine1=\"gone ", 1));
    std::fs::write(root.join("app/lint-baseline.xml"), baseline(&changed)).unwrap();
    let stale = parity(&root, &[root.join("core/lint-baseline.xml"), root.join("app/lint-baseline.xml")]);
    let _ = std::fs::remove_dir_all(&root);
    let n = issues.len() as u32;
    assert_eq!(want, (n, 0, 0, n, n));
    assert_eq!(got, want);
    assert_eq!(stale, (n, 1, 0, n, n - 1));
}
