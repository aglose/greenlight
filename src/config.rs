//! Configuration: `greenlight.toml`, and through it the project's existing detekt and lint settings.
//!
//! greenlight reads a detekt configuration file as it is, so a project that has one keeps it. The
//! rest (which files, where the baseline is, lint's options) is a few lines of TOML.

use crate::rules::detekt_versions::DetektVersion;
use crate::rules::{Origin, RuleMeta, Severity};
use crate::yaml::{self, Yaml};
use std::path::{Path, PathBuf};

pub mod own;
pub use own::OwnConfig;

/// Whether a `LintCheck`'s semantic hooks need external libraries, or detekt's type-resolution
/// policy (`[detekt] type-resolution`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DetektTypeResolution {
    /// Run all ported detekt type-resolution rules regardless of classpath (default).
    #[default]
    Full,
    /// Run detekt type-resolution rules only when a classpath / `.greenlight/model` is present.
    Auto,
    /// Never run detekt type-resolution rules (matches no-classpath `./gradlew detekt`).
    Off,
}

/// What `check` does when `.greenlight/model` is older than the build files (`[model] stale`,
/// `--stale-model`; `[types] stale-model` is the older spelling).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum StaleModel {
    /// `hold` (also `partial`): a model out of date for some modules only (a module's own build
    /// script, properties or lockfile changed) is kept: in those modules, the modules under them
    /// and the modules that depend on them, the rules that need types or the model are not
    /// judged (they lose findings there, never gain any), and a warning names them and suggests
    /// `greenlight model --only-stale`. A model out of date as a whole (settings, a version
    /// catalog, the root's script or properties, a script plugin, the wrapper, build logic) fails
    /// the run when a rule on needs it.
    #[default]
    Hold,
    /// `drop` (also `ignore`): the model is not read, with a warning: the rules that need library
    /// types find less. What every release before 0.2.4 did.
    Drop,
    /// `fail`: any out-of-date model fails the run.
    Fail,
}

/// What `model::read_for` found out of date, for `model::settle` to act on once the run knows
/// whether a rule on needs the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StaleNote {
    /// The run stops with `error` if a rule on needs the model, and goes on with `warning` if not.
    Fail { error: String, warning: String },
    /// The model is kept but for `Config::stale_modules`: a warning if a rule on needs it.
    Held(String),
}

impl StaleModel {
    pub fn parse(s: &str) -> Option<StaleModel> {
        match s {
            "hold" | "partial" => Some(StaleModel::Hold),
            "drop" | "ignore" => Some(StaleModel::Drop),
            "fail" => Some(StaleModel::Fail),
            _ => None,
        }
    }
}

/// A compose-rules (`io.nlopez.compose.rules`) release, `0.6.2`: `[detekt] compose-rules-version`,
/// the plugin release whose behaviour the `Compose` rules follow where releases differ.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ComposeRulesVersion(pub u32, pub u32, pub u32);

impl ComposeRulesVersion {
    /// The newest release greenlight follows; what an unstated version means.
    pub const LATEST: ComposeRulesVersion = ComposeRulesVersion(0, 6, 10);
    /// The oldest release whose differences greenlight knows.
    pub const OLDEST: ComposeRulesVersion = ComposeRulesVersion(0, 6, 0);

    /// `0.6.2` (a `v` before it, and a suffix after a `-`, are allowed).
    pub fn parse(s: &str) -> Option<ComposeRulesVersion> {
        let s = s.trim().trim_start_matches('v');
        let s = s.split('-').next()?;
        let mut parts = s.split('.').map(|p| p.parse::<u32>().ok());
        let v = ComposeRulesVersion(parts.next()??, parts.next()??, parts.next().unwrap_or(Some(0))?);
        parts.next().is_none().then_some(v)
    }

    pub fn name(&self) -> String {
        format!("{}.{}.{}", self.0, self.1, self.2)
    }
}

impl Default for ComposeRulesVersion {
    fn default() -> Self {
        ComposeRulesVersion::LATEST
    }
}

/// One `[[detekt.sets]]` table: the files it takes and the detekt configuration they are checked
/// with, as a separate detekt run would be (see the README, "A separate detekt configuration").
pub struct DetektSet {
    /// Where its table starts in `greenlight.toml`, for messages.
    pub line: usize,
    pub include: Vec<String>,
    /// The configuration files as read, merged in order; `Null` when the table names none.
    pub yaml: Yaml,
    /// `build-upon-default-config`, if the table says; else the main configuration's setting.
    pub defaults: Option<bool>,
    /// `inherit = true`: the main configuration is the base this set's files are merged over.
    pub inherit: bool,
}

pub struct Config {
    pub root: PathBuf,
    /// Globs of files to check, relative to the root. Empty means everything.
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    /// Not a setting: when not empty, only files matching one of these are checked (as well as
    /// `include`). A detekt set's own run uses it to see only its files.
    pub files_within: Vec<String>,
    /// Not a setting: the files a targeted run (`check FILE…`, `--changed-since`) reports on.
    /// The engine skips the other files only where that cannot change what it reports in these
    /// (`Engine::files_independent`); the command line drops the other files' findings.
    pub targets: Option<std::sync::Arc<crate::targets::Targets>>,
    pub baseline: Option<PathBuf>,
    pub detekt: Yaml,
    /// `[[detekt.sets]]`, in the order written: each takes the files matching its globs (a file
    /// goes to the first set that matches it) and is checked by detekt's rules under its own
    /// configuration, the main one's rules skipping those files.
    pub detekt_sets: Vec<DetektSet>,
    /// detekt's `buildUponDefaultConfig`: rules active by default stay active unless turned off.
    pub detekt_defaults: bool,
    /// Turns on every detekt rule (detekt's `allRules`), for measuring against detekt itself.
    pub detekt_all_rules: bool,
    pub detekt_enabled: bool,
    /// `[detekt] config-version`: the detekt release the configuration is written for. It picks
    /// that release's rule sets (where a rule's settings are read from) and default-active rules.
    pub detekt_version: DetektVersion,
    /// `[detekt] compose-rules-version`, else what the project model or `init` found the build
    /// applying; `None`: not stated (the newest release greenlight follows).
    pub compose_rules_version: Option<ComposeRulesVersion>,
    /// `[detekt] type-resolution`: whether detekt rules that need type resolution run (`full`,
    /// `auto`, or `off`).
    pub detekt_type_resolution: DetektTypeResolution,
    /// Whether `[detekt] type-resolution` was explicitly set in `greenlight.toml`.
    pub detekt_type_resolution_set: bool,
    pub lint_enabled: bool,
    /// ktlint's rules: off unless `[ktlint] enabled = true`, `--ktlint` or a ktlint report to
    /// compare with. Which of them run on a file is then up to its `.editorconfig`, as in ktlint.
    pub ktlint_enabled: bool,
    /// `[detekt] include` / `exclude`: the files detekt's rules look at, within the project's
    /// (detekt's `source` and `excludes`, when lint reads more of the project than detekt does).
    pub detekt_include: Vec<String>,
    pub detekt_exclude: Vec<String>,
    /// `[lint] include` / `exclude`: likewise for lint's checks.
    pub lint_include: Vec<String>,
    pub lint_exclude: Vec<String>,
    /// `[ktlint] include` / `exclude`: likewise for ktlint's rules (its Gradle plugin's `filter`).
    pub ktlint_include: Vec<String>,
    pub ktlint_exclude: Vec<String>,
    pub lint_disable: Vec<String>,
    pub lint_enable: Vec<String>,
    /// What the project's `lint.xml` says about each issue it names.
    pub lint_issues: Vec<LintIssue>,
    /// lint's `checkTestSources`: off by default, as in lint, so test source sets are skipped.
    pub lint_check_tests: bool,
    /// The other `[lint]` options (`warnings-as-errors`, `informational`, …), which apply to every
    /// module; see `lintopts`.
    pub lint_opts: crate::lintopts::LintOptions,
    /// What the modules' build scripts say about lint (unless `[lint] gradle = false`).
    pub lint_found: crate::lintopts::Found,
    /// Whether the build scripts are read for lint's options.
    pub lint_gradle: bool,
    /// `[lint] today = "2023-06-01"`: the date lint's checks that ask for today's go by, as a day
    /// number (days since 1970-01-01), for a fixture recorded on another day; `None`: the clock's.
    pub lint_today: Option<i64>,
    /// `[lint] app-modules` / `--app-modules`: scope lint findings to these app modules and their
    /// transitive project dependencies (`"*"` = every app module). Empty checks all modules.
    pub lint_app_modules: Vec<String>,
    /// `[[lint.modules]]`, in the order written: per-module SDK levels and options, under what a
    /// module's own build script (and the model) says.
    pub lint_modules: Vec<LintModule>,
    /// Reports of the real tools to take findings from (the deep tier): detekt checkstyle XML
    /// and lint XML. A report that does not exist is skipped, so a pull request without the
    /// deep job's artifact is still checked by the native rules.
    pub import_detekt: Vec<PathBuf>,
    /// Custom rule packs (YAML), loaded on every run.
    pub rule_packs: Vec<PathBuf>,
    /// Plugins (shared libraries exporting `greenlight_plugin_v1`), loaded on every run.
    pub plugins: Vec<PathBuf>,
    /// The detekt configuration's text, as read (plugins parse it with their own greenlight).
    pub detekt_text: String,
    pub import_lint: Vec<PathBuf>,
    pub import_ktlint: Vec<PathBuf>,
    /// `[import] required = true` or `--require-imports`: a named report that does not exist, or
    /// a flag's glob that matches nothing, is an error instead of being skipped.
    pub require_imports: bool,
    /// Things in the configuration greenlight read but cannot honour, to be shown to the user.
    pub warnings: Vec<String>,
    /// lint's minSdkVersion: from the configuration or `--min-sdk`, else the project's
    /// `AndroidManifest.xml` (`<uses-sdk>`), else 1 with `min_sdk_known` false.
    pub min_sdk: u32,
    /// Whether `min_sdk` was stated anywhere (lint tells "not specified" from 1).
    pub min_sdk_known: bool,
    /// lint's targetSdkVersion as stated (configuration, `--target-sdk`, the manifest), if it is.
    pub target_sdk: Option<u32>,
    /// lint's compileSdkVersion as stated (configuration, `--compile-sdk`), if it is.
    pub compile_sdk: Option<u32>,
    /// Android SDK root directory (`[lint] sdk-home`, `--sdk-home`), if explicitly configured.
    pub sdk_home: Option<PathBuf>,
    pub threads: usize,
    /// The libraries the code is compiled against (jars, AARs, `.jmod`s), for the rules that
    /// need types: `[types] classpath`, a file listing them, or `--classpath`.
    pub classpath: Vec<PathBuf>,
    /// The directory where what was read from those libraries is kept for the next run
    /// (`[types] cache`, `GREENLIGHT_CACHE_DIR`, by default the user's cache directory); `None`:
    /// nothing is kept, and every run reads the libraries itself.
    pub lib_cache: Option<PathBuf>,
    /// Whether the configuration file said where, or that nothing is to be kept.
    pub lib_cache_set: bool,
    /// A classpath file was named (even a missing one), so the project model is not asked.
    pub classpath_given: bool,
    /// The parsed project model (`.greenlight/model`), when fresh and available.
    pub model: Option<std::sync::Arc<crate::model::Model>>,
    /// Whether the rules that need names and types (the second pass) run at all: `[types]
    /// enabled = false` or `--no-types` turns them off, and the libraries are never read.
    pub types_enabled: bool,
    /// `[types] require-model = true` or `--require-model`: a missing, unreadable, out-of-date or
    /// incomplete `.greenlight/model` fails the run instead of leaving library types unknown.
    pub require_model: bool,
    /// `[model] libraries` or `--libraries DIR`: the library bundle `greenlight model --bundle`
    /// made, which the model's libraries are read from instead of this machine's caches.
    pub libraries: Option<PathBuf>,
    /// `[model] variant` or `--variant NAME`: active Android variant for source-set filtering.
    pub variant: Option<String>,
    /// `[model] build-type` or `--build-type NAME`: active Android build type (default: debug).
    pub build_type: Option<String>,
    /// Why the model read is incomplete (libraries not on disk or not in the bundle, something
    /// Gradle could not resolve when it was made), set by `model::read_for`: `require-model`
    /// fails the run on it.
    pub model_incomplete: Option<String>,
    /// `[model] stale` (or `[types] stale-model`) or `--stale-model`: what an out-of-date
    /// `.greenlight/model` does.
    pub stale_model: StaleModel,
    /// The directories of the modules whose part of the model is out of date, when the rest of it
    /// is kept (`StaleModel::Hold`): in their files the rules that need types or the model are
    /// not judged. Set by `model::read_for`.
    pub stale_modules: Vec<String>,
    /// What `model::read_for` found out of date, until `model::settle` acts on it.
    pub stale: Option<StaleNote>,
    /// The process ends after this run (the command line's case): the workers' tables are then
    /// left to the operating system instead of being freed entry by entry.
    pub last_run: bool,
    /// If set, only these rule ids run.
    pub only: Vec<String>,
    /// Not a setting: when not empty, the rules not named here are off, and those named are on
    /// only as the configuration has them (`lint.xml`, `[lint] disable`, the Gradle `lint { }`
    /// options), unlike `only`, which turns them on whatever it says. `fix --lint` runs with it.
    pub restrict: Vec<String>,
    /// If set, only rules of these rule sets run (those the configuration turns on).
    pub only_sets: Vec<String>,
    /// `[detekt] rule-sources`: the project's detekt rule modules (Gradle module directories or
    /// source roots, relative to the root), read from their Kotlin source (`crate::rulesrc`).
    pub rule_sources: Vec<String>,
    /// `[detekt] require-rule-sources = true`: an active source rule that does not run fails the
    /// run (exit 2) instead of being noted.
    pub require_rule_sources: bool,
    /// `[detekt] rule-sources-off`: ids of source rules greenlight keeps out of its own run.
    pub rule_sources_off: Vec<String>,
    /// Not a setting: the rule sets the rule sources provide, once read (`rulesrc::attach`). The
    /// notes on them are per rule, so `check_unknown_detekt_config` passes them over.
    pub rule_source_sets: Vec<String>,
    /// Not a setting: the detekt configuration each source rule reads, by (rule set, rule id):
    /// the project's over its module's own `config/config.yml` where detekt merges that
    /// (`rulesrc::run::register`). `rule_state` reads a source rule's settings from it.
    pub rule_source_configs: std::collections::HashMap<(&'static str, &'static str), std::sync::Arc<Yaml>>,
    /// Not a setting: what one check run learns about its source rules (the modules read once,
    /// the rules that stopped, the warnings), shared by the main run and its `[[detekt.sets]]`
    /// runs (`detekt_set_config` clones the handle).
    pub rulesrc_session: crate::rulesrc::run::Session,
    /// `[greenlight]`, `[greenlight.<set>]`, `[greenlight.<set>.<Rule>]`: greenlight's own rules
    /// (`rules::own`), all off without them. Not copied into a `[[detekt.sets]]` run's
    /// configuration: own rules run once, in the main run.
    pub own: OwnConfig,
}

impl Config {
    pub fn new(root: PathBuf) -> Config {
        Config {
            root,
            include: Vec::new(),
            exclude: Vec::new(),
            files_within: Vec::new(),
            targets: None,
            baseline: None,
            detekt: Yaml::Null,
            detekt_sets: Vec::new(),
            detekt_defaults: true,
            detekt_all_rules: false,
            detekt_enabled: true,
            detekt_version: DetektVersion::default(),
            compose_rules_version: None,
            detekt_type_resolution: DetektTypeResolution::default(),
            detekt_type_resolution_set: false,
            lint_enabled: true,
            ktlint_enabled: false,
            detekt_include: Vec::new(),
            detekt_exclude: Vec::new(),
            lint_include: Vec::new(),
            lint_exclude: Vec::new(),
            ktlint_include: Vec::new(),
            ktlint_exclude: Vec::new(),
            lint_disable: Vec::new(),
            lint_enable: Vec::new(),
            lint_issues: Vec::new(),
            lint_check_tests: false,
            lint_opts: Default::default(),
            lint_found: Default::default(),
            lint_gradle: true,
            lint_today: None,
            lint_app_modules: Vec::new(),
            lint_modules: Vec::new(),
            import_detekt: Vec::new(),
            rule_packs: Vec::new(),
            plugins: Vec::new(),
            detekt_text: String::new(),
            import_lint: Vec::new(),
            import_ktlint: Vec::new(),
            warnings: Vec::new(),
            min_sdk: 1,
            min_sdk_known: false,
            target_sdk: None,
            compile_sdk: None,
            sdk_home: None,
            threads: 0,
            classpath: Vec::new(),
            lib_cache: None,
            lib_cache_set: false,
            classpath_given: false,
            model: None,
            types_enabled: true,
            require_model: false,
            libraries: None,
            variant: None,
            build_type: None,
            model_incomplete: None,
            stale_model: StaleModel::default(),
            stale_modules: Vec::new(),
            stale: None,
            last_run: false,
            only: Vec::new(),
            restrict: Vec::new(),
            only_sets: Vec::new(),
            rule_sources: Vec::new(),
            require_rule_sources: false,
            require_imports: false,
            rule_sources_off: Vec::new(),
            rule_source_sets: Vec::new(),
            rule_source_configs: Default::default(),
            rulesrc_session: Default::default(),
            own: OwnConfig::default(),
        }
    }

    /// Load `greenlight.toml` from `path`, resolving the files it names against the root.
    pub fn load(root: PathBuf, path: &Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut cfg = Config::new(root);
        let mut section = String::new();
        let mut set_tables: Vec<SetTable> = Vec::new();
        let mut seen_keys: std::collections::HashMap<(String, String), usize> = std::collections::HashMap::new();
        let mut seen_set_keys: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        // A list may run over several lines: gather them until its bracket closes.
        let mut pending = String::new();
        for (n, raw) in text.lines().enumerate() {
            let part = strip_toml_comment(raw).trim();
            if part.is_empty() {
                continue;
            }
            let joined;
            let line = if pending.is_empty() && !(part.contains("= [") && !part.ends_with(']')) && !(part.ends_with("=[")) {
                part
            } else {
                pending.push_str(part);
                pending.push(' ');
                if !part.ends_with(']') {
                    continue;
                }
                joined = std::mem::take(&mut pending);
                joined.trim()
            };
            if line.starts_with("[[") && line.ends_with("]]") {
                let name = line[2..line.len() - 2].trim();
                if name == "lint.modules" {
                    cfg.lint_modules.push(LintModule { line: n + 1, ..LintModule::default() });
                    seen_set_keys.clear();
                    section = "[[lint.modules]]".to_string();
                    continue;
                }
                if name != "detekt.sets" {
                    return Err(format!("{}:{}: unknown table `[[{name}]]` (only `[[detekt.sets]]` and `[[lint.modules]]` may repeat)", path.display(), n + 1));
                }
                set_tables.push(SetTable { line: n + 1, ..SetTable::default() });
                seen_set_keys.clear();
                section = "[[detekt.sets]]".to_string();
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].trim().to_string();
                continue;
            }
            let Some(eq) = line.find('=') else {
                return Err(format!("{}:{}: expected `key = value`", path.display(), n + 1));
            };
            let key = line[..eq].trim();
            let value = line[eq + 1..].trim();
            if section == "[[lint.modules]]" {
                if let Some(prev) = seen_set_keys.insert(key.to_string(), n + 1) {
                    return Err(format!("{}:{}: duplicate key `{key}` in [[lint.modules]] (first set on line {prev})", path.display(), n + 1));
                }
                let m = cfg.lint_modules.last_mut().expect("a lint.modules table is open");
                let level = |v: &str| v.parse::<u32>().map_err(|_| format!("{}:{}: [[lint.modules]] {key} must be a number", path.display(), n + 1));
                match key {
                    "path" => m.paths = if value.starts_with('[') { toml_list(value) } else { vec![toml_str(value)] },
                    "min-sdk" => m.min_sdk = Some(level(value)?),
                    "target-sdk" => m.target_sdk = Some(level(value)?),
                    "disable" => m.opts.add("disable", &toml_list(value)),
                    "enable" => m.opts.add("enable", &toml_list(value)),
                    "check-test-sources" => m.opts.check_test_sources = Some(value == "true"),
                    "config" => m.opts.lint_config.push(toml_str(value)),
                    k if set_lint_option_on(&mut m.opts, k, value) => {}
                    _ => return Err(format!("{}:{}: unknown key `{key}` in [[lint.modules]] (known: path, min-sdk, target-sdk, config, and the options of [lint])", path.display(), n + 1)),
                }
                continue;
            }
            if section == "[[detekt.sets]]" {
                if let Some(prev) = seen_set_keys.insert(key.to_string(), n + 1) {
                    return Err(format!(
                        "{}:{}: duplicate key `{key}` in [[detekt.sets]] (first set on line {prev})",
                        path.display(),
                        n + 1
                    ));
                }
                let t = set_tables.last_mut().expect("a set table is open");
                match key {
                    "include" => t.include = toml_list(value),
                    "config" => t.config = toml_list(value),
                    "build-upon-default-config" => t.defaults = Some(value == "true"),
                    "inherit" => t.inherit = value == "true",
                    _ => return Err(format!("{}:{}: unknown key `{key}` in [[detekt.sets]] (known: include, config, build-upon-default-config, inherit)", path.display(), n + 1)),
                }
                continue;
            }
            if let Some(prev) = seen_keys.insert((section.clone(), key.to_string()), n + 1) {
                let where_ = if section.is_empty() { "top-level".to_string() } else { format!("[{section}]") };
                return Err(format!(
                    "{}:{}: duplicate key `{key}` in {where_} (first set on line {prev})",
                    path.display(),
                    n + 1
                ));
            }
            match (section.as_str(), key) {
                ("", "include") => cfg.include = toml_list(value),
                ("", "exclude") => cfg.exclude = toml_list(value),
                ("", "baseline") => cfg.baseline = Some(cfg.root.join(toml_str(value))),
                ("", "plugins") => cfg.plugins = toml_list(value).iter().map(|p| cfg.root.join(p)).collect(),
                ("", "rules") => cfg.rule_packs = toml_list(value).iter().map(|p| cfg.root.join(p)).collect(),
                ("", "threads") => cfg.threads = value.parse().unwrap_or(0),
                ("types", "classpath") => {
                    for p in toml_list(value) {
                        cfg.read_classpath_file(&cfg.root.join(p));
                    }
                }
                ("types", "enabled") => cfg.types_enabled = toml_bool(value).ok_or_else(|| format!("{}:{}: [types] enabled must be true or false", path.display(), n + 1))?,
                ("model", "libraries") => cfg.libraries = Some(cfg.root.join(toml_str(value))),
                ("model", "variant") => cfg.variant = Some(toml_str(value)),
                ("model", "build-type") => cfg.build_type = Some(toml_str(value)),
                ("types", "require-model") => cfg.require_model = toml_bool(value).ok_or_else(|| format!("{}:{}: [types] require-model must be true or false", path.display(), n + 1))?,
                ("types", "stale-model") | ("model", "stale") => {
                    let v = toml_str(value);
                    let name = if section == "model" { "[model] stale" } else { "[types] stale-model" };
                    cfg.stale_model = StaleModel::parse(&v).ok_or_else(|| format!("{}:{}: {name} must be \"hold\", \"drop\" or \"fail\", not `{v}`", path.display(), n + 1))?;
                }
                ("types", "cache") => {
                    cfg.lib_cache = (value != "false").then(|| cfg.root.join(toml_str(value)));
                    cfg.lib_cache_set = true;
                }
                ("detekt", "enabled") => cfg.detekt_enabled = value == "true",
                ("detekt", "config") => {
                    let paths: Vec<PathBuf> = toml_list(value).iter().map(|p| cfg.root.join(p)).collect();
                    cfg.load_detekt_configs(&paths)?;
                }
                ("detekt", "build-upon-default-config") => cfg.detekt_defaults = value == "true",
                ("detekt", "all-rules") => cfg.detekt_all_rules = value == "true",
                ("detekt", "config-version") => {
                    let v = toml_str(value);
                    cfg.detekt_version = DetektVersion::parse(&v).ok_or_else(|| {
                        let names: Vec<&str> = DetektVersion::ALL.iter().map(|v| v.name()).collect();
                        format!("{}:{}: unsupported detekt config-version `{v}` (supported: {})", path.display(), n + 1, names.join(", "))
                    })?;
                }
                ("detekt", "compose-rules-version") => {
                    let v = toml_str(value);
                    let parsed = ComposeRulesVersion::parse(&v).ok_or_else(|| format!("{}:{}: compose-rules-version `{v}` is not a version (such as \"0.6.2\")", path.display(), n + 1))?;
                    if parsed < ComposeRulesVersion::OLDEST || parsed > ComposeRulesVersion::LATEST {
                        cfg.warnings.push(format!(
                            "compose-rules-version {v}: greenlight follows compose-rules {} to {}; the Compose rules behave as the nearest of those",
                            ComposeRulesVersion::OLDEST.name(),
                            ComposeRulesVersion::LATEST.name()
                        ));
                    }
                    cfg.compose_rules_version = Some(parsed);
                }
                ("detekt", "type-resolution") => {
                    let v = toml_str(value);
                    cfg.detekt_type_resolution = match v.as_str() {
                        "full" | "true" => DetektTypeResolution::Full,
                        "auto" => DetektTypeResolution::Auto,
                        "off" | "false" => DetektTypeResolution::Off,
                        _ => return Err(format!("{}:{}: unsupported detekt type-resolution `{v}` (expected \"full\", \"auto\", or \"off\")", path.display(), n + 1)),
                    };
                    cfg.detekt_type_resolution_set = true;
                }
                ("detekt", "rule-sources") => cfg.rule_sources = toml_list(value),
                ("detekt", "require-rule-sources") => cfg.require_rule_sources = toml_bool(value).ok_or_else(|| format!("{}:{}: [detekt] require-rule-sources must be true or false", path.display(), n + 1))?,
                ("detekt", "rule-sources-off") => cfg.rule_sources_off = toml_list(value),
                ("lint", "enabled") => cfg.lint_enabled = value == "true",
                ("ktlint", "enabled") => cfg.ktlint_enabled = value == "true",
                ("detekt", "include") => cfg.detekt_include = toml_list(value),
                ("detekt", "exclude") => cfg.detekt_exclude = toml_list(value),
                ("lint", "include") => cfg.lint_include = toml_list(value),
                ("lint", "exclude") => cfg.lint_exclude = toml_list(value),
                ("ktlint", "include") => cfg.ktlint_include = toml_list(value),
                ("ktlint", "exclude") => cfg.ktlint_exclude = toml_list(value),
                ("lint", "disable") => cfg.lint_disable = toml_list(value),
                ("lint", "enable") => cfg.lint_enable = toml_list(value),
                ("lint", "min-sdk") => {
                    if let Ok(v) = value.parse() {
                        cfg.min_sdk = v;
                        cfg.min_sdk_known = true;
                    }
                }
                ("lint", "target-sdk") => cfg.target_sdk = value.parse().ok(),
                ("lint", "compile-sdk") => cfg.compile_sdk = value.parse().ok(),
                ("lint", "sdk-home") => cfg.sdk_home = Some(cfg.root.join(toml_str(value))),
                ("lint", "check-test-sources") => cfg.lint_check_tests = value == "true",
                ("lint", "gradle") => cfg.lint_gradle = value != "false",
                ("lint", "app-modules") => cfg.lint_app_modules = toml_list(value),
                ("lint", "today") => {
                    let day = crate::rules::lint::network_security_config::parse_iso_local_date(toml_str(value).as_bytes());
                    cfg.lint_today = Some(day.ok_or_else(|| format!("{}:{}: [lint] today must be a date (such as \"2023-06-01\")", path.display(), n + 1))?);
                }
                ("lint", k) if cfg.set_lint_option(k, value) => {}
                ("import", "detekt") => cfg.import_detekt = toml_list(value).iter().map(|p| cfg.root.join(p)).collect(),
                ("import", "lint") => cfg.import_lint = toml_list(value).iter().map(|p| cfg.root.join(p)).collect(),
                ("import", "required") => cfg.require_imports = toml_bool(value).ok_or_else(|| format!("{}:{}: [import] required must be true or false", path.display(), n + 1))?,
                ("import", "ktlint") => cfg.import_ktlint = toml_list(value).iter().map(|p| cfg.root.join(p)).collect(),
                ("lint", "config") => {
                    let p = cfg.root.join(toml_str(value));
                    cfg.load_lint_xml(&p)?;
                }
                (s, k) if s == "greenlight" || s.starts_with("greenlight.") => cfg.own.set_key(s, k, value).map_err(|e| format!("{}:{}: {e}", path.display(), n + 1))?,
                _ => return Err(format!("{}:{}: unknown key `{key}` in [{section}]", path.display(), n + 1)),
            }
        }
        if cfg.own.enabled == Some(true) && !cfg.own.any_on() {
            cfg.warnings.push("[greenlight] enabled = true turns no rule on by itself: turn a set on (`[greenlight.<set>] enabled = true`) or a rule (`[greenlight.<set>.<Rule>] enabled = true`)".to_string());
        }
        if let Some(m) = cfg.lint_modules.iter().find(|m| m.paths.is_empty()) {
            return Err(format!("{}:{}: [[lint.modules]] has no `path`: it would name no module", path.display(), m.line));
        }
        for (i, t) in set_tables.into_iter().enumerate() {
            let which = format!("{}:{}: [[detekt.sets]] number {}", path.display(), t.line, i + 1);
            if t.include.is_empty() {
                return Err(format!("{which} has no `include` globs: it would take no file"));
            }
            let mut yaml = Yaml::Null;
            for c in &t.config {
                let p = cfg.root.join(c);
                let text = std::fs::read_to_string(&p).map_err(|e| format!("{which}: detekt configuration {}: {e}", p.display()))?;
                yaml = yaml::merge(yaml, yaml::parse(&text));
            }
            cfg.detekt_sets.push(DetektSet { line: t.line, include: t.include, yaml, defaults: t.defaults, inherit: t.inherit });
        }
        Ok(cfg)
    }

    /// The configuration of the detekt run over the files of `[[detekt.sets]]` number `i`: only
    /// detekt's rules, only the files of its globs that no earlier set took (and that `include` /
    /// `exclude` leave in), and nothing of the main run's own `[detekt] include` / `exclude`,
    /// custom rules or plugins. A separate run shares nothing with the main one, so its
    /// configuration is the set's own files alone, unless the set says `inherit = true`.
    pub fn detekt_set_config(&self, i: usize) -> Config {
        let set = &self.detekt_sets[i];
        let mut c = Config::new(self.root.clone());
        c.include = self.include.clone();
        c.exclude = self.exclude.clone();
        for earlier in &self.detekt_sets[..i] {
            c.exclude.extend(earlier.include.iter().cloned());
        }
        c.files_within = set.include.clone();
        c.detekt = if set.inherit { yaml::merge(self.detekt.clone(), set.yaml.clone()) } else { set.yaml.clone() };
        c.detekt_defaults = set.defaults.unwrap_or(self.detekt_defaults);
        c.detekt_all_rules = self.detekt_all_rules;
        c.detekt_enabled = self.detekt_enabled;
        c.detekt_exclude = self.detekt_exclude.clone();
        c.detekt_version = self.detekt_version;
        c.compose_rules_version = self.compose_rules_version;
        c.detekt_type_resolution = self.detekt_type_resolution;
        c.detekt_type_resolution_set = self.detekt_type_resolution_set;
        c.lint_enabled = false;
        c.lint_gradle = false;
        c.ktlint_enabled = false;
        c.only = self.only.clone();
        c.restrict = self.restrict.clone();
        c.only_sets = self.only_sets.clone();
        c.threads = self.threads;
        c.classpath = self.classpath.clone();
        c.classpath_given = self.classpath_given;
        c.model = self.model.clone();
        c.types_enabled = self.types_enabled;
        c.require_model = self.require_model;
        c.libraries = self.libraries.clone();
        c.variant = self.variant.clone();
        c.build_type = self.build_type.clone();
        c.stale_model = self.stale_model;
        c.stale_modules = self.stale_modules.clone();
        c.lib_cache = self.lib_cache.clone();
        c.lib_cache_set = self.lib_cache_set;
        c.last_run = self.last_run;
        c.min_sdk = self.min_sdk;
        c.min_sdk_known = self.min_sdk_known;
        c.target_sdk = self.target_sdk;
        c.targets = self.targets.clone();
        // Source rules run in every detekt run, sets included (detekt loads its plugins for
        // each); one session collects their stops.
        c.rule_sources = self.rule_sources.clone();
        c.rule_sources_off = self.rule_sources_off.clone();
        c.require_rule_sources = self.require_rule_sources;
        c.rulesrc_session = self.rulesrc_session.clone();
        c
    }

    /// Read detekt configuration files, merged in order as detekt merges several `--config`
    /// files: a later file's settings win over an earlier one's (see `yaml::merge`).
    pub fn load_detekt_configs(&mut self, paths: &[PathBuf]) -> Result<(), String> {
        if paths.is_empty() {
            return Err("no detekt configuration file given".into());
        }
        let mut texts = Vec::new();
        for p in paths {
            texts.push(std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?);
        }
        self.set_detekt_configs(texts);
        Ok(())
    }

    fn set_detekt_configs(&mut self, mut texts: Vec<String>) {
        if texts.len() == 1 {
            // One file: plugins are given its text as written.
            let text = texts.pop().unwrap_or_default();
            self.detekt = yaml::parse(&text);
            self.detekt_text = text;
            return;
        }
        let merged = texts.iter().fold(Yaml::Null, |acc, t| yaml::merge(acc, yaml::parse(t)));
        // Plugins take the configuration as text: give them the merged one, written back.
        self.detekt_text = yaml::to_text(&merged);
        self.detekt = merged;
    }

    /// Read a classpath file: archive paths, one per line or `:`-separated. A file that is not
    /// there adds nothing (the type rules then know no library).
    pub fn read_classpath_file(&mut self, path: &Path) {
        self.classpath_given = true;
        let Ok(text) = std::fs::read_to_string(path) else {
            self.warnings.push(format!("classpath file {} not found: library types are unknown", path.display()));
            return;
        };
        for p in crate::paths::classpath_entries(&text) {
            self.classpath.push(PathBuf::from(p));
        }
    }

    pub fn load_lint_xml(&mut self, path: &Path) -> Result<(), String> {
        let (issues, warnings) = parse_lint_xml(path)?;
        self.lint_issues.extend(issues);
        self.warnings.extend(warnings);
        Ok(())
    }

    /// The value of option `name` of lint issue `id` in the configuration's `lint.xml` files
    /// (`<option name="..." value="..."/>`): the later `<issue>` of the same id wins, and
    /// `<issue id="all">` supplies what the issue's own entries do not. For one module's chain
    /// of `lint.xml` files see `lintopts::Resolver::option`.
    pub fn lint_option(&self, id: &str, name: &str) -> Option<&str> {
        lint_issue_option(&self.lint_issues, id, name)
    }

    /// One of the `[lint]` keys that are lint's Gradle options; false for any other key.
    fn set_lint_option(&mut self, key: &str, value: &str) -> bool {
        set_lint_option_on(&mut self.lint_opts, key, value)
    }

    /// The first `[[lint.modules]]` table that names the module directory `dir` (relative to the
    /// root, `""` for the root project).
    pub fn lint_module(&self, dir: &str) -> Option<&LintModule> {
        self.lint_modules.iter().find(|m| m.names(dir))
    }
}

/// One `[[lint.modules]]` table: lint's settings for some modules of a build without a model (or
/// whose build sets them where greenlight cannot read them, as a convention plugin does).
#[derive(Clone, Debug, Default)]
pub struct LintModule {
    /// Where its table starts in `greenlight.toml`, for messages.
    pub line: usize,
    /// The modules it is about: directories relative to the root (`app`, `feature/*`, `.` for
    /// the root project) or Gradle paths (`:app`).
    pub paths: Vec<String>,
    pub min_sdk: Option<u32>,
    pub target_sdk: Option<u32>,
    /// `disable`, `enable`, `warnings-as-errors` and the other options `[lint]` takes; `config`
    /// is a `lintConfig`, `baseline` the module's baseline (both relative to the root).
    pub opts: crate::lintopts::LintOptions,
}

impl LintModule {
    /// Whether the table names the module directory `dir`.
    pub fn names(&self, dir: &str) -> bool {
        self.paths.iter().any(|p| {
            let p = if let Some(g) = p.strip_prefix(':') { g.replace(':', "/") } else { p.trim_matches('/').to_string() };
            let p = if p == "." { String::new() } else { p };
            if p.contains('*') || p.contains('?') {
                crate::glob::glob_match(p.as_bytes(), dir.as_bytes())
            } else {
                p == dir
            }
        })
    }
}

/// A `[lint]` (or `[[lint.modules]]`) option that is one of lint's own, onto `o`.
fn set_lint_option_on(o: &mut crate::lintopts::LintOptions, key: &str, value: &str) -> bool {
    let b = value == "true";
    {
        match key {
            "warnings-as-errors" => o.warnings_as_errors = Some(b),
            "ignore-warnings" => o.ignore_warnings = Some(b),
            "check-all-warnings" => o.check_all_warnings = Some(b),
            "ignore-test-sources" => o.ignore_test_sources = Some(b),
            "ignore-test-fixtures-sources" => o.ignore_test_fixtures_sources = Some(b),
            "check-dependencies" => o.check_dependencies = Some(b),
            "abort-on-error" => o.abort_on_error = Some(b),
            "check-release-builds" => o.check_release_builds = Some(b),
            "check-only" => o.check_only = toml_list(value),
            "informational" => o.informational = toml_list(value),
            "warning" => o.warning = toml_list(value),
            "error" => o.error = toml_list(value),
            "fatal" => o.fatal = toml_list(value),
            "baseline" => o.baseline = Some(toml_str(value)),
            _ => return false,
        }
    }
    true
}

impl Config {
    /// Why the run may not read every file of the project: `include`, `exclude` (greenlight.toml
    /// or the command line) or a `[[detekt.sets]]` run's own files leave some out, so that what a
    /// project check learns from all the files (the classes the project declares) may lack what
    /// those files hold. `None`: every file is read. (`[lint] include` / `exclude` and a targeted
    /// run narrow what is reported, not what is read, while a project check is on.)
    pub fn narrows_walk(&self) -> Option<String> {
        if !self.files_within.is_empty() {
            return Some("this run reads only the files of a [[detekt.sets]] table".into());
        }
        let globs = |what: &str, g: &[String]| (!g.is_empty()).then(|| format!("{what} = [{}] (greenlight.toml or the command line) leaves files out of the run", g.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(", ")));
        globs("include", &self.include).or_else(|| globs("exclude", &self.exclude))
    }

    /// Fill in the SDK levels the configuration does not state from the project's own
    /// `AndroidManifest.xml` at the root (lint's command-line layout), as lint reads `<uses-sdk>`.
    pub fn read_manifest_sdk(&mut self) {
        if self.min_sdk_known && self.target_sdk.is_some() {
            return;
        }
        let Ok(src) = std::fs::read(self.root.join("AndroidManifest.xml")) else { return };
        let mut doc = crate::xml::XmlDoc::default();
        doc.parse(&src);
        let f = crate::xml::XmlFile { path: "AndroidManifest.xml", src: &src, doc: &doc, kind: crate::rules::XmlKind::Manifest };
        let Some(root) = f.root() else { return };
        let Some(uses) = f.children(root).find(|&c| f.name(c) == b"uses-sdk") else { return };
        let level = |name: &[u8]| -> Option<u32> {
            let v = f.android(uses, name).map(|a| f.value(a))?;
            std::str::from_utf8(&v).ok()?.trim().parse().ok()
        };
        if !self.min_sdk_known {
            if let Some(m) = level(b"minSdkVersion") {
                self.min_sdk = m;
                self.min_sdk_known = true;
            }
        }
        if self.target_sdk.is_none() {
            self.target_sdk = level(b"targetSdkVersion");
        }
    }

    /// Note each rule the detekt configuration names under a rule set that rule is not in, in the
    /// detekt release the configuration is written for: its settings there are not read. Only
    /// detekt's own rule sets are looked at (a plugin's set may hold rules of the same names), and
    /// it is a warning, not an error, for the same reason.
    pub fn check_detekt_rule_sets(&mut self) {
        let empty = Vec::new();
        let sets = match &self.detekt {
            Yaml::Map(sets) => sets,
            _ => &empty,
        };
        let known = crate::rules::detekt_versions::known_rules();
        let place = |v: DetektVersion, id: &str, set: &'static str, on: bool| v.place(id, set, on).0;
        let ours = self.detekt_version;
        let builtin = |s: &str| {
            if s == "formatting" && ours != DetektVersion::V1_23 {
                return false;
            }
            DetektVersion::ALL.iter().any(|&v| known.iter().any(|&(id, set, on)| place(v, id, set, on) == Some(s)))
        };
        let mut warnings = Vec::new();
        for (set, rules) in sets {
            let Yaml::Map(rules) = rules else { continue };
            if !builtin(set) {
                continue;
            }
            for (raw_id, _) in rules {
                let lookup_id = ours.canonical_id(raw_id).unwrap_or(raw_id.as_str());
                let Some(&(id, set7, on7)) = known.iter().find(|(i, _, _)| *i == lookup_id) else { continue };
                let mut w = match place(ours, id, set7, on7) {
                    Some(s) if s == set => continue,
                    Some(s) => format!("detekt configuration: the settings of {raw_id} under `{set}` are not read: detekt {} has it in `{s}`", ours.name()),
                    None => format!("detekt configuration: the settings of {raw_id} under `{set}` are not read: detekt {} has no such rule", ours.name()),
                };
                if let Some(v) = DetektVersion::ALL.iter().find(|&&v| v != DetektVersion::V1_23 && place(v, id, set7, on7) == Some(set.as_str())).or_else(|| DetektVersion::ALL.iter().find(|&&v| place(v, id, set7, on7) == Some(set.as_str()))) {
                    w.push_str(&format!(" (detekt {0} has it there: `[detekt] config-version = \"{0}\"` in greenlight.toml)", v.name()));
                }
                warnings.push(w);
            }
        }
        for id in &self.only {
            if let Some(&(id, set7, on7)) = known.iter().find(|(i, _, _)| i == id) {
                if place(ours, id, set7, on7).is_none() {
                    warnings.push(format!("--only {id}: detekt {} has no such rule, so it does not run", ours.name()));
                }
            }
        }
        self.warnings.extend(warnings);
    }

    /// Note each active part of the detekt configuration no rule of the run reads: a top-level
    /// rule set that is neither detekt's (any release), compose-rules', a section detekt reads
    /// for itself (`build`, `config`, `processors`, the reports, ...), nor a loaded plugin's or
    /// rule pack's; and, under a set that is, a rule turned on (`active: true`) that no release
    /// of detekt and no loaded rule has. Their rules do not run: without the note a custom rule
    /// set would go unenforced in silence. `metas` are the run's rules, packs' and plugins'
    /// included.
    pub fn check_unknown_detekt_config(&mut self, metas: &[&RuleMeta]) {
        const META_SECTIONS: &[&str] = &["build", "config", "processors", "console-reports", "output-reports", "baseline"];
        let Yaml::Map(sets) = &self.detekt else { return };
        let known = crate::rules::detekt_versions::known_rules();
        let builtin_set = |s: &str| {
            // `formatting:` is only a built-in set when `config-version = "1.23"`.
            if s == "formatting" && self.detekt_version != DetektVersion::V1_23 {
                return false;
            }
            known.iter().any(|&(id, set, on)| set == s || DetektVersion::ALL.iter().any(|&v| v.place(id, set, on).0 == Some(s)))
        };
        let rule_set = |s: &str| metas.iter().any(|m| matches!(m.origin, Origin::Detekt | Origin::Custom) && m.set == s);
        let rule_known = |s: &str, id: &str| {
            let lookup = self.detekt_version.canonical_id(id).unwrap_or(id);
            known.iter().any(|&(i, _, _)| i == lookup) || metas.iter().any(|m| m.id == lookup && (m.set == s || m.origin == Origin::Detekt))
        };
        let off = |v: &Yaml| v.get("active").and_then(|a| a.as_bool()) == Some(false);
        let on = |v: &Yaml| v.get("active").and_then(|a| a.as_bool()) == Some(true);
        let mut warnings = Vec::new();
        for (set, body) in sets {
            let Yaml::Map(rules) = body else { continue };
            if META_SECTIONS.contains(&set.as_str()) || off(body) || self.rule_source_sets.contains(set) {
                continue;
            }
            let active_rules: Vec<&str> = rules.iter().filter(|(_, v)| matches!(v, Yaml::Map(_)) && on(v)).map(|(id, _)| id.as_str()).collect();
            if !builtin_set(set) && !rule_set(set) {
                if on(body) || !active_rules.is_empty() {
                    let hint = if set == "formatting" { ": detekt-formatting's rules are ktlint's; greenlight runs them under `ktlint:` (detekt 2), or as ktlint with `[ktlint] enabled = true`" } else { "" };
                    warnings.push(format!(
                        "detekt configuration: rule set `{set}` is not detekt's, compose-rules', or a loaded plugin's or rule pack's, so its rules do not run{}{hint}",
                        if active_rules.is_empty() { String::new() } else { format!(" ({})", active_rules.join(", ")) }
                    ));
                }
                continue;
            }
            for id in active_rules {
                if !rule_known(set, id) {
                    warnings.push(format!("detekt configuration: {id} under `{set}` is on, but no release of detekt and no loaded rule has it, so it does not run"));
                }
            }
        }
        self.warnings.extend(warnings);
    }

    /// Whether detekt's own default configuration is part of the configuration in effect: it is
    /// when no detekt configuration file is given, or when one is given to build upon it.
    pub fn detekt_defaults_in_effect(&self) -> bool {
        self.detekt_defaults || self.detekt == Yaml::Null
    }

    /// A rule's rule set and whether it is on by default, in the detekt release the
    /// configuration is written for (`None` for a detekt rule that release does not have).
    /// Other rules keep their own.
    pub fn rule_place(&self, meta: &RuleMeta) -> (Option<&'static str>, bool) {
        match meta.origin {
            Origin::Detekt => self.detekt_version.place(meta.id, meta.set, meta.default_active),
            Origin::Lint | Origin::Custom | Origin::Ktlint | Origin::Greenlight => (Some(meta.set), meta.default_active),
        }
    }

    /// The settings of one rule, resolved once before the run.
    pub fn rule_state(&self, meta: &RuleMeta) -> RuleState {
        let (place, default_active) = self.rule_place(meta);
        let mut st = RuleState {
            active: default_active,
            set: place.unwrap_or(meta.set),
            excludes: meta.default_excludes.iter().map(|s| s.to_string()).collect(),
            ..RuleState::default()
        };
        if !self.only.is_empty() {
            st.active = self.only.iter().any(|o| o == meta.id);
            if !st.active {
                return st;
            }
        }
        if !self.restrict.is_empty() && !self.restrict.iter().any(|o| o == meta.id) {
            st.active = false;
            return st;
        }
        if !self.only_sets.is_empty() && !self.only_sets.iter().any(|s| place == Some(s.as_str())) {
            st.active = false;
            return st;
        }
        match meta.origin {
            Origin::Detekt => {
                // A rule the configuration's detekt release does not have: detekt would not run it.
                if !self.detekt_enabled || place.is_none() {
                    st.active = false;
                    return st;
                }
                let set = self.detekt.get(st.set);
                let rule = set.and_then(|s| s.get(meta.id).or_else(|| self.detekt_version.config_id(meta.id).and_then(|old| s.get(old))));
                // compose-rules is a detekt plugin: detekt runs its rules only where the plugin is
                // loaded, which a project says by configuring it. greenlight runs them only when the
                // configuration has a `Compose:` section (or `--only` names them).
                if matches!(meta.set, "Compose" | "ktlint") && set.is_none() && self.only.is_empty() && self.only_sets.is_empty() {
                    st.active = false;
                    return st;
                }
                // Full-analysis Compose and deprecation checks require a named
                // opt-in, even for configurations that enable all other rules.
                if self.only.is_empty() && matches!(meta.id,
                    "ConditionHoist" | "InvalidReadOnlyComposable" | "MissingNonRestartableComposable"
                    | "MissingReadOnlyComposable" | "ModifierShouldBeForwardedToEveryBranch"
                    | "StaleRememberUpdatedStateInRemember" | "UnnecessaryComposable"
                    | "UnnecessaryLaunchedEffect" | "VarsWithoutStateBacking" | "Deprecation")
                    && rule.and_then(|r| r.get("active")).and_then(|a| a.as_bool()) != Some(true)
                {
                    st.active = false;
                    return st;
                }
                let defaults = self.detekt_defaults_in_effect();
                if !defaults {
                    // detekt instantiates the rules its configuration names (`subConfigKeys`); a
                    // file that does not build upon the default configuration names only some,
                    // and `--all-rules` activates only those. Their defaults (excludes, aliases,
                    // ignoreAnnotated) came from the default configuration, so they are absent too.
                    st.excludes.clear();
                    if rule.is_none() {
                        st.active = false;
                        return st;
                    }
                } else {
                    st.aliases = meta.aliases.iter().map(|a| a.to_string()).collect();
                    st.ignore_annotated = default_ignore_annotated(meta.id).iter().map(|s| s.to_string()).collect();
                }
                if let Some(a) = rule.and_then(|r| r.get("aliases")) {
                    st.aliases = a.as_str_list();
                }
                if self.only.is_empty() {
                    st.active = if self.detekt_all_rules {
                        true
                    } else if self.detekt_defaults {
                        default_active
                    } else {
                        false
                    };
                    if let Some(a) = rule.and_then(|r| r.get("active")).and_then(|a| a.as_bool()) {
                        st.active = a;
                    }
                    if set.and_then(|s| s.get("active")).and_then(|a| a.as_bool()) == Some(false) {
                        st.active = false;
                    }
                }
                if let Some(r) = rule {
                    if let Some(v) = r.get("excludes") {
                        st.excludes = v.as_str_list();
                    }
                    st.includes = r.get("includes").map(|v| v.as_str_list()).unwrap_or_default();
                    if let Some(v) = r.get("ignoreAnnotated") {
                        st.ignore_annotated = v.as_str_list();
                    }
                    st.ignore_function = r.get("ignoreFunction").map(|v| v.as_str_list()).unwrap_or_default();
                }
            }
            Origin::Custom => {
                // Packs say whether a rule is on (`active:`); `--only` and the detekt-style
                // `@Suppress` work as for any rule. A rule of a Rust rule crate or a plugin is
                // configured as a detekt plugin's rule is, under its set and id in the
                // detekt-style configuration: `active`, `excludes`, `includes`. A source rule
                // reads the configuration its `Config` reads: the project's over its module's
                // own `config/config.yml` when detekt merges that in.
                let detekt = self.rule_source_configs.get(&(meta.set, meta.id)).filter(|_| crate::rulesrc::run::is_source_meta(meta)).map_or(&self.detekt, |y| &**y);
                let set = detekt.get(meta.set);
                // A 1.x rule's `defaultRuleIdAliases`, which the configuration's `aliases` replace.
                st.aliases = meta.aliases.iter().map(|a| a.to_string()).collect();
                if let Some(r) = set.and_then(|s| s.get(meta.id)) {
                    if self.only.is_empty() {
                        if let Some(a) = r.get("active").and_then(|a| a.as_bool()) {
                            st.active = a;
                        }
                    }
                    if let Some(v) = r.get("excludes") {
                        st.excludes = v.as_str_list();
                    }
                    st.includes = r.get("includes").map(|v| v.as_str_list()).unwrap_or_default();
                    // As detekt reads them for a plugin's rule (`tools/rulesrc/PROBE-FINDINGS.md`,
                    // section 8): the other names `@Suppress` accepts, and the annotations whose
                    // declarations the rule does not report in.
                    if let Some(a) = r.get("aliases") {
                        st.aliases = a.as_str_list();
                    }
                    st.ignore_annotated = r.get("ignoreAnnotated").map(|v| v.as_str_list()).unwrap_or_default();
                }
                // `severity:` under the rule, else under its rule set.
                let severity = |n: Option<&Yaml>| n.and_then(|n| n.get("severity")).and_then(|v| v.as_str()).and_then(detekt_severity);
                st.severity = severity(set.and_then(|s| s.get(meta.id))).or(severity(set));
                if self.only.is_empty() && set.and_then(|s| s.get("active")).and_then(|a| a.as_bool()) == Some(false) {
                    st.active = false;
                }
            }
            Origin::Ktlint => {
                // Built-in standard/internal ktlint rules run only when ktlint is enabled; custom
                // ktlint plugin rules are active unless turned off via `--only` or `.editorconfig`.
                if self.only.is_empty() {
                    st.active = self.ktlint_enabled || !matches!(meta.set, "standard" | "internal");
                }
            }
            Origin::Greenlight => {
                // greenlight's own rules (`config::own`): off unless a `[greenlight.<set>]` table
                // turns their set on (a heuristic rule, `default_active: false`, not even then),
                // or their own table, or `--only`, turns them on. The most specific wins, and
                // `[greenlight] enabled = false` over all of them. `--only-set` lifts the set's
                // gate, as it does for compose-rules' `Compose`.
                let set = self.own.set(meta.set);
                let rule = self.own.rule(meta.id);
                if self.only.is_empty() {
                    st.active = if self.own.enabled == Some(false) {
                        false
                    } else if let Some(on) = rule.and_then(|r| r.enabled) {
                        on
                    } else {
                        match set.and_then(|s| s.enabled) {
                            Some(on) => on && default_active,
                            None => !self.only_sets.is_empty() && default_active,
                        }
                    };
                }
                st.severity = rule.and_then(|r| r.severity).or(set.and_then(|s| s.severity));
                if let Some(s) = set {
                    st.excludes.extend(s.exclude.iter().cloned());
                    st.includes = s.include.clone();
                }
                if let Some(r) = rule {
                    st.excludes.extend(r.exclude.iter().cloned());
                    if !r.include.is_empty() {
                        st.includes = r.include.clone();
                    }
                }
                st.aliases = meta.aliases.iter().map(|a| a.to_string()).collect();
            }
            Origin::Lint => {
                if !self.lint_enabled {
                    st.active = false;
                    return st;
                }
                if !self.lint_check_tests && !LINT_TEST_SCOPE.contains(&meta.id) && !crate::lintopts::tests_anywhere(self) {
                    st.excludes = LINT_TEST_SOURCES.iter().map(|s| s.to_string()).collect();
                    if let Some(model) = self.model.as_deref() {
                        for m in &model.modules {
                            for sd in &m.source_dirs {
                                if sd.set.starts_with("test") || sd.set.starts_with("androidTest") || sd.set.ends_with("Test") {
                                    let p = sd.path.trim_matches('/');
                                    if !p.is_empty() {
                                        if sd.kind == "manifest" {
                                            st.excludes.push(p.to_string());
                                        } else {
                                            st.excludes.push(format!("{p}/**"));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                for issue in self.lint_issues.iter().filter(|i| i.id == meta.id || i.id == "all") {
                    match issue.severity {
                        Some(None) => {
                            if self.only.is_empty() {
                                st.active = false;
                            }
                        }
                        Some(Some(sev)) => {
                            if self.only.is_empty() {
                                st.active = true;
                            }
                            st.severity = Some(sev);
                        }
                        None => {}
                    }
                    for p in &issue.ignore_paths {
                        // lint matches the path against the file's path from the project root, or
                        // as a glob; a plain path covers everything under it.
                        if p.contains('*') || p.contains('?') {
                            st.excludes.push(p.clone());
                        } else {
                            st.excludes.push(format!("**/{p}"));
                            st.excludes.push(format!("**/{p}/**"));
                            st.excludes.push(p.clone());
                            st.excludes.push(format!("{p}/**"));
                        }
                    }
                }
                if self.only.is_empty() {
                    if matches!(meta.id, "AccidentalOctal" | "GradleGetter" | "NotInterpolated" | "GradleIdeError" | "PlaySdkIndexGenericIssues" | "FindViewByIdCast" | "NotificationTrampoline" | "KotlinPropertyAccess"
                        | "LambdaLast" | "NoHardKeywords" | "LintImplUseKotlin")
                        && !self.lint_enable.iter().any(|id| id == meta.id)
                        && !self.lint_issues.iter().any(|issue| issue.id == meta.id && matches!(issue.severity, Some(Some(_))))
                        && !crate::lintopts::explicitly_enabled(self, meta.id)
                    {
                        st.active = false;
                        return st;
                    }
                    if self.lint_enable.iter().any(|i| i == meta.id) {
                        st.active = true;
                    }
                    if self.lint_disable.iter().any(|i| i == meta.id) {
                        st.active = false;
                    }
                    // lint's other options, from `[lint]` and the build scripts: an issue that is
                    // off by default runs if some module turns it on; what each module turns off
                    // is dropped from the findings afterwards (`lintopts::apply`).
                    if crate::lintopts::in_play(self) && !st.active && crate::lintopts::may_be_enabled(self, meta.id) {
                        st.active = true;
                    }
                }
            }
        }
        st
    }

    /// The options of one rule, for the rule itself to read.
    pub fn rule_config<'a>(&'a self, meta: &RuleMeta) -> RuleConfig<'a> {
        let (node, set_node, defaults) = match meta.origin {
            Origin::Detekt => {
                let set = self.rule_place(meta).0;
                // detekt generates its default configuration from the rules' own defaults, so a
                // release's default option values hold without `build-upon-default-config` too (the
                // alpha.5 `DestructuringDeclarationWithTooManyEntries` fixture: 3 with a config
                // file that sets no maximum).
                let sn = set.and_then(|set| self.detekt.get(set));
                let rn = sn.and_then(|s| s.get(meta.id).or_else(|| self.detekt_version.config_id(meta.id).and_then(|old| s.get(old))));
                (rn, sn, self.detekt_version.option_defaults(meta.id))
            }
            // A Rust rule crate's or a plugin's rule reads its options where a detekt plugin's
            // would be (rule packs read none).
            Origin::Custom => {
                let sn = self.detekt.get(meta.set);
                (sn.and_then(|s| s.get(meta.id)), sn, None)
            }
            Origin::Lint | Origin::Ktlint => (None, None, None),
            // The keys of its `[greenlight.<set>.<Rule>]` table other than the common ones.
            Origin::Greenlight => (self.own.rule(meta.id).map(|r| &r.options), None, None),
        };
        RuleConfig {
            lint_issues: &self.lint_issues,
            node,
            set_node,
            defaults,
            detekt_version: self.detekt_version,
            compose_rules_version: self.compose_rules_version.or_else(|| self.model.as_deref()?.compose_rules_version()).unwrap_or_default(),
            min_sdk: self.min_sdk,
            min_sdk_known: self.min_sdk_known,
            target_sdk: self.target_sdk,
            today: self.lint_today,
            classpath: &self.classpath,
            lib_cache: self.lib_cache.as_deref(),
            id: meta.id,
            issues: &[],
            enabled: &[],
            all_metas: &[],
            all_enabled: &[],
            errors: std::cell::RefCell::new(Vec::new()),
        }
    }
}

/// A detekt configuration's `severity:` value (`error`, `warning`, `info`, in any case, as both
/// detekt generations read it); `None` for anything else.
fn detekt_severity(v: &str) -> Option<Severity> {
    match v.to_ascii_lowercase().as_str() {
        "error" => Some(Severity::Error),
        "warning" => Some(Severity::Warning),
        "info" => Some(Severity::Info),
        _ => None,
    }
}

/// Rules whose entry in detekt's default configuration sets `ignoreAnnotated`.
fn default_ignore_annotated(id: &str) -> &'static [&'static str] {
    match id {
        "ImplicitUnitReturnType" => &["Test"],
        _ => &[],
    }
}

fn lint_issue_option<'a>(issues: &'a [LintIssue], id: &str, name: &str) -> Option<&'a str> {
    [id, "all"].into_iter().find_map(|want| issues.iter().rev().filter(|i| i.id == want).find_map(|i| i.option(name)))
}

/// Read a `lint.xml`: per issue, its severity (`ignore` turns it off; anything else turns it
/// on) and the paths it is not reported in; and what in it is not read.
pub fn parse_lint_xml(path: &Path) -> Result<(Vec<LintIssue>, Vec<String>), String> {
    let src = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut doc = crate::xml::XmlDoc::default();
    doc.parse(&src);
    let f = crate::xml::XmlFile { path: "lint.xml", src: &src, doc: &doc, kind: crate::rules::XmlKind::Other };
    let (mut issues, mut warnings) = (Vec::new(), Vec::new());
    for e in f.elems() {
        if f.name(e) != b"issue" {
            continue;
        }
        let Some(ids) = f.attr_str(e, b"id") else { continue };
        let severity = f.attr_str(e, b"severity").map(|s| match s {
            b"ignore" | b"hide" => None,
            b"error" | b"fatal" => Some(Severity::Error),
            b"informational" | b"info" => Some(Severity::Info),
            _ => Some(Severity::Warning),
        });
        let mut ignore_paths = Vec::new();
        let mut ignore_regexps = Vec::new();
        let mut options: Vec<(String, String)> = Vec::new();
        for c in f.children(e) {
            if f.name(c) == b"option" {
                // `<option name="..." value="..."/>`: both must be given and not empty, else lint
                // reports an error and the option is not set.
                let text = |a: &[u8]| f.attr_str(c, a).map(|v| xml_attr_text(&String::from_utf8_lossy(v))).filter(|v| !v.is_empty());
                match (text(b"name"), text(b"value")) {
                    (Some(n), Some(v)) => options.push((n, v)),
                    _ => warnings.push(format!("{}: Must specify both name and value in <option> under {}", path.display(), String::from_utf8_lossy(ids))),
                }
                continue;
            }
            if f.name(c) != b"ignore" {
                continue;
            }
            if let Some(p) = f.attr_str(c, b"path") {
                ignore_paths.push(String::from_utf8_lossy(p).into_owned());
            } else if let Some(r) = f.attr_str(c, b"regexp") {
                // lint compiles it with `Pattern.compile` and drops one that does not.
                let r = xml_attr_text(&String::from_utf8_lossy(r));
                match crate::regex::Regex::new(&r) {
                    Ok(re) => ignore_regexps.push((r.to_string(), re)),
                    Err(e) => warnings.push(format!("{}: invalid <ignore regexp=\"{r}\"> under {}: {e}", path.display(), String::from_utf8_lossy(ids))),
                }
            }
        }
        // One element may name several issues, comma-separated.
        for id in ids.split(|&b| b == b',') {
            let id = String::from_utf8_lossy(id).trim().to_string();
            issues.push(LintIssue { id, severity, ignore_paths: ignore_paths.clone(), ignore_regexps: ignore_regexps.clone(), options: options.clone() });
        }
    }
    Ok((issues, warnings))
}

/// An attribute's value with the five predefined entities and character references replaced
/// (the XML parser's own work, which the raw text of `XmlFile::attr_str` has not had).
fn xml_attr_text(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else { break };
        let ent = &rest[1..end];
        let c = match ent {
            "quot" => Some('"'),
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "apos" => Some('\''),
            _ => ent.strip_prefix('#').and_then(|n| match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok(),
                None => n.parse().ok(),
            }).and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// One `<issue>` of a `lint.xml`.
#[derive(Clone, Debug)]
pub struct LintIssue {
    pub id: String,
    /// `None`: not stated. `Some(None)`: `ignore`. `Some(Some(s))`: reported with severity `s`.
    pub severity: Option<Option<Severity>>,
    pub ignore_paths: Vec<String>,
    /// `<ignore regexp>`: matched (a search, not a whole match) against the message and against the
    /// file's path relative to the `lint.xml`'s directory.
    pub ignore_regexps: Vec<(String, crate::regex::Regex)>,
    /// `<option name="..." value="..."/>`: the issue's options in the file's order (an option set
    /// twice has the later value: see `LintIssue::option`).
    pub options: Vec<(String, String)>,
}

impl LintIssue {
    /// The value of option `name` (the last one set, as lint's per-issue map keeps it).
    pub fn option(&self, name: &str) -> Option<&str> {
        self.options.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

/// lint issues whose scope includes `Scope.TEST_SOURCES`: lint runs their detectors on test sources
/// even when `checkTestSources` is off (`LintDriver.filterTestScanners`; the scopes in lint 9.6's
/// `Issue.create` calls). `UnusedResources` also has that scope, but only to count the references
/// test code makes; its findings are never in test sources, so it is not listed.
pub const LINT_TEST_SCOPE: &[&str] = &[
    "CheckResult",
    "IgnoreWithoutReason",
    "LintDocExample",
    "LintImplDollarEscapes",
    "LintImplTrimIndent",
    "UnspecifiedRegisterReceiverFlag",
    "UseCheckPermission",
    "UseSdkSuppress",
    "ComposableNaming",
    "ComposableLambdaParameterNaming",
    "ComposableLambdaParameterPosition",
    "CompositionLocalNaming",
    "RememberReturnType",
    "RetainUnitType",
    "UnrememberedMutableState",
    "FrequentlyChangingValue",
    "RememberSaveableSaverParameter",
    "UsingMaterialAndMaterial3Libraries",
    "UnusedMaterial3ScaffoldPaddingParameter",
    "UnusedMaterialScaffoldPaddingParameter",
    "SceneEqualsHashCode",
    "ComposableDestinationInComposeScope",
    "ComposableNavGraphInComposeScope",
    "UnrememberedGetBackStackEntry",
    "CredManMutableContext",
    "TestLifecycleOwnerInCoroutine",
    "ModifierParameter",
    "ModifierFactoryExtensionFunction",
    "LocalContextConfigurationRead",
    "LocalContextGetResourceValueCall",
    "LocalContextResourcesRead",
    "ReturnFromAwaitPointerEventScope",
    "SuspiciousCompositionLocalModifierRead",
    "NonObservableLocale",
    "MissingColorAlphaChannel",
    "InvalidColorHexValue",
    "InvalidLanguageTagDelimiter",
    "UnusedContentLambdaTargetStateParameter",
    "UnusedTargetStateInContentKeyLambda",
    "UnusedCrossfadeTargetStateParameter",
    "UnusedSharedTransitionModifierParameter",
    "UnusedTransitionTargetStateParameter",
    "UseOfNonLambdaOffsetOverload",
    "NoCollectCallFound",
    "PermissionLaunchedDuringComposition",
    "ProduceStateDoesNotAssignValue",
    "RemoteCompositionLocalUsage",
    "RemoteModifierParameter",
    "LocalContentColorUsage",
    "LocalTextStyleUsage",
];

/// Test source sets, which lint does not check unless `checkTestSources` is on.
pub const LINT_TEST_SOURCES: &[&str] = &[
    "**/src/test/**",
    "**/src/testDebug/**",
    "**/src/testRelease/**",
    "**/src/testFixtures/**",
    "**/src/androidTest/**",
    "**/src/androidTestDebug/**",
    "**/src/commonTest/**",
    "**/src/jvmTest/**",
    "**/src/iosTest/**",
    "**/src/androidUnitTest/**",
    "**/src/androidInstrumentedTest/**",
    "**/src/androidHostTest/**",
    "**/src/androidDeviceTest/**",
];

#[derive(Default, Clone)]
pub struct RuleState {
    pub active: bool,
    /// The rule's set (detekt) or category (lint), as the configuration's detekt release has it:
    /// what `@Suppress` accepts by set.
    pub set: &'static str,
    /// The severity the configuration gives the rule, if it gives one.
    pub severity: Option<Severity>,
    pub excludes: Vec<String>,
    pub includes: Vec<String>,
    /// detekt's `ignoreAnnotated`: findings inside a declaration carrying one of these are dropped.
    pub ignore_annotated: Vec<String>,
    /// detekt's `ignoreFunction`: findings inside a function with one of these names are dropped.
    pub ignore_function: Vec<String>,
    /// detekt: the other names `@Suppress` accepts for the rule, from its configuration's
    /// `aliases` key (detekt 2 reads them from the configuration; the default configuration's
    /// are `RuleMeta::aliases`).
    pub aliases: Vec<String>,
}

pub struct RuleConfig<'a> {
    lint_issues: &'a [LintIssue],
    node: Option<&'a Yaml>,
    set_node: Option<&'a Yaml>,
    /// The default options of the configuration's detekt release where they differ from the
    /// ones the rule falls back to (alpha.7's).
    defaults: Option<&'a Yaml>,
    /// The configured detekt release (`[detekt] config-version`).
    pub detekt_version: DetektVersion,
    /// The compose-rules release the `Compose` rules follow (`[detekt] compose-rules-version`).
    pub compose_rules_version: ComposeRulesVersion,
    /// lint's minSdkVersion (1 when not stated: see `min_sdk_known`).
    pub min_sdk: u32,
    /// Whether the minSdkVersion was stated (configuration, `--min-sdk`, the manifest).
    pub min_sdk_known: bool,
    /// The targetSdkVersion as stated, if it is; `target_sdk()` applies lint's fallback.
    pub target_sdk: Option<u32>,
    /// The day a lint check takes for today, if not the clock's (`Config::lint_today`).
    pub today: Option<i64>,
    /// The classpath entries for checks that need the SDK's API database in the first pass.
    pub classpath: &'a [PathBuf],
    /// The library cache directory, if enabled.
    pub lib_cache: Option<&'a Path>,
    id: &'a str,
    /// For a lint check: its issues and, index for index, whether each is on.
    issues: &'a [&'static RuleMeta],
    enabled: &'a [bool],
    /// Every rule of the run and whether it is on, for `is_id_enabled`.
    all_metas: &'a [&'static RuleMeta],
    all_enabled: &'a [bool],
    errors: std::cell::RefCell<Vec<String>>,
}

impl<'a> RuleConfig<'a> {
    /// The options under one rule's node of a detekt-style YAML document (a plugin's rules read
    /// theirs this way).
    pub fn for_node(node: Option<&'a Yaml>) -> RuleConfig<'a> {
        RuleConfig { node, ..RuleConfig::empty() }
    }

    pub fn empty() -> RuleConfig<'static> {
        RuleConfig {
            lint_issues: &[],
            node: None,
            set_node: None,
            defaults: None,
            detekt_version: DetektVersion::Alpha7,
            compose_rules_version: ComposeRulesVersion::LATEST,
            min_sdk: 1,
            min_sdk_known: false,
            target_sdk: None,
            today: None,
            classpath: &[],
            lib_cache: None,
            id: "",
            issues: &[],
            enabled: &[],
            all_metas: &[],
            all_enabled: &[],
            errors: std::cell::RefCell::new(Vec::new()),
        }
    }

    /// A global lint.xml option, with issue-specific values taking precedence over "all".
    pub fn lint_option(&self, id: &str, name: &str) -> Option<&str> {
        lint_issue_option(self.lint_issues, id, name)
    }

    /// The same configuration, telling a lint check which of its issues are on.
    pub(crate) fn with_issues(mut self, issues: &'a [&'static RuleMeta], enabled: &'a [bool]) -> RuleConfig<'a> {
        self.issues = issues;
        self.enabled = enabled;
        self
    }

    /// The same configuration, able to say which of all the run's rules are on.
    pub(crate) fn with_run(mut self, metas: &'a [&'static RuleMeta], enabled: &'a [bool]) -> RuleConfig<'a> {
        self.all_metas = metas;
        self.all_enabled = enabled;
        self
    }

    /// Whether any rule or lint issue of the run, by id, is on: for a detector whose findings
    /// depend on another detector's issue (lint runs `MissingPrefixDetector`, which reports
    /// `UnusedNamespace` too, only when one of its own issues is on). `false` for an unknown id.
    pub fn is_id_enabled(&self, id: &str) -> bool {
        self.all_metas.iter().zip(self.all_enabled).any(|(m, &on)| on && m.id == id)
    }

    /// lint's `project.targetSdk`: the stated targetSdkVersion, else the minSdkVersion if that is
    /// stated, else `None` (lint's -1, "unknown").
    pub fn target_sdk(&self) -> Option<u32> {
        self.target_sdk.or(if self.min_sdk_known { Some(self.min_sdk) } else { None })
    }

    /// Whether one of a lint check's issues is on in this run (`context.isEnabled(ISSUE)` /
    /// `configuration.isEnabled(ISSUE)`); for another check's issue, as `is_id_enabled`.
    pub fn is_enabled(&self, issue: &'static RuleMeta) -> bool {
        match self.issues.iter().position(|m| std::ptr::eq(*m, issue)) {
            Some(i) => self.enabled.get(i).copied().unwrap_or(true),
            None if self.all_metas.is_empty() => true,
            None => self.is_id_enabled(issue.id),
        }
    }

    /// Say that an option's value is invalid. detekt fails the run on such a configuration
    /// (a value of the wrong type, a pattern that does not compile); so does greenlight.
    pub fn invalid(&self, key: &str, why: impl std::fmt::Display) {
        self.errors.borrow_mut().push(format!("{}: option `{key}`: {why}", self.id));
    }

    /// The errors `invalid` and the typed accessors noted.
    pub fn take_errors(&self) -> Vec<String> {
        std::mem::take(&mut *self.errors.borrow_mut())
    }

    fn get(&self, key: &str) -> Option<&'a Yaml> {
        self.node
            .and_then(|n| n.get(key).or_else(|| self.detekt_version.option_alias(self.id, key).and_then(|old| n.get(old))))
            .or_else(|| self.defaults.and_then(|d| d.get(key)))
    }

    pub fn int(&self, key: &str, default: i64) -> i64 {
        if let Some(n) = self.node {
            if let Some(v) = n.get(key) {
                return match v {
                    Yaml::Null => default,
                    _ => v.as_i64().unwrap_or_else(|| {
                        self.invalid(key, format!("`{}` is not an integer", v.as_str().unwrap_or("(a list or map)")));
                        default
                    }),
                };
            }
            if let Some((old, delta)) = self.detekt_version.option_alias_int_delta(self.id, key) {
                if let Some(v) = n.get(old) {
                    return match v {
                        Yaml::Null => default,
                        _ => v.as_i64().map(|x| (x + delta).max(0)).unwrap_or_else(|| {
                            self.invalid(old, format!("`{}` is not an integer", v.as_str().unwrap_or("(a list or map)")));
                            default
                        }),
                    };
                }
            }
        }
        match self.defaults.and_then(|d| d.get(key)) {
            None | Some(Yaml::Null) => default,
            Some(v) => v.as_i64().unwrap_or_else(|| {
                self.invalid(key, format!("`{}` is not an integer", v.as_str().unwrap_or("(a list or map)")));
                default
            }),
        }
    }

    pub fn bool(&self, key: &str, default: bool) -> bool {
        match self.get(key) {
            None | Some(Yaml::Null) => default,
            Some(v) => v.as_bool().unwrap_or_else(|| {
                self.invalid(key, format!("`{}` is not a boolean", v.as_str().unwrap_or("(a list or map)")));
                default
            }),
        }
    }

    pub fn str(&self, key: &str, default: &str) -> String {
        self.get(key).and_then(|v| v.as_str()).unwrap_or(default).to_string()
    }

    pub fn set_str(&self, key: &str, default: &str) -> String {
        self.set_node.and_then(|n| n.get(key)).and_then(|v| v.as_str()).unwrap_or(default).to_string()
    }

    pub fn str_opt(&self, key: &str) -> Option<String> {
        self.get(key).and_then(|v| v.as_str()).map(|s| s.to_string())
    }

    /// A list option: a YAML list or a comma-separated string, else the default.
    pub fn list(&self, key: &str, default: &[&str]) -> Vec<String> {
        match self.get(key) {
            Some(v) => v.as_str_list(),
            None => default.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// A values-with-reason option (detekt's `valuesWithReason`): each entry's value and its
    /// reason, if it gives one. Entries are `- value: x` / `reason: y` maps, or plain strings
    /// (no reason); a comma-separated string is a list without reasons.
    pub fn values_with_reason(&self, key: &str, default: &[(&str, Option<&str>)]) -> Vec<(String, Option<String>)> {
        match self.get(key) {
            Some(Yaml::List(items)) => items
                .iter()
                .filter_map(|i| match i {
                    Yaml::Scalar(s) => Some((s.clone(), None)),
                    Yaml::Map(_) => {
                        let value = i.get("value").and_then(|v| v.as_str())?;
                        Some((value.to_string(), i.get("reason").and_then(|r| r.as_str()).map(|r| r.to_string())))
                    }
                    _ => None,
                })
                .collect(),
            Some(v) => v.as_str_list().into_iter().map(|s| (s, None)).collect(),
            None => default.iter().map(|(v, r)| (v.to_string(), r.map(|r| r.to_string()))).collect(),
        }
    }

    /// A pattern option, compiled as `java.util.regex` would; a pattern that does not compile is
    /// an invalid option (`None`).
    pub fn regex(&self, key: &str, default: &str) -> Option<crate::regex::Regex> {
        let p = self.str(key, default);
        match crate::regex::Regex::new(&p) {
            Ok(r) => Some(r),
            Err(e) => {
                self.invalid(key, e);
                None
            }
        }
    }

    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_str = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_str = !in_str,
            '#' if !in_str => return &line[..i],
            _ => {}
        }
    }
    line
}

/// A `[[detekt.sets]]` table while `greenlight.toml` is being read.
#[derive(Default)]
struct SetTable {
    line: usize,
    include: Vec<String>,
    config: Vec<String>,
    defaults: Option<bool>,
    inherit: bool,
}

/// A TOML boolean: `true` or `false`, nothing else.
fn toml_bool(v: &str) -> Option<bool> {
    match v {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn toml_str(v: &str) -> String {
    let v = v.trim();
    // A literal string, `'…'`, as written.
    match v.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
        Some(literal) => literal.to_string(),
        None => v.trim_matches('"').to_string(),
    }
}

fn toml_list(v: &str) -> Vec<String> {
    let v = v.trim();
    if !v.starts_with('[') {
        return vec![toml_str(v)];
    }
    // Split at the commas between items, not those in a string (`"**/{test,androidTest}/**"`).
    let inner = &v[1..v.len().saturating_sub(1)];
    let mut items = Vec::new();
    let (mut start, mut quote, mut escaped) = (0, None, false);
    for (i, c) in inner.char_indices() {
        match (c, quote) {
            // A basic string's `\"` and `\\`; a literal string ('…') has no escapes.
            (_, Some('"')) if escaped => escaped = false,
            ('\\', Some('"')) => escaped = true,
            ('"' | '\'', None) => quote = Some(c),
            (q, Some(open)) if q == open => quote = None,
            (',', None) => {
                items.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    items.push(&inner[start..]);
    items.into_iter().map(toml_str).filter(|s| !s.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_splits_between_items_not_in_strings() {
        assert_eq!(toml_list(r#"["**/{test,androidTest}/**", "a,b", "c"]"#), ["**/{test,androidTest}/**", "a,b", "c"]);
        assert_eq!(toml_list(r#"["x", ]"#), ["x"]);
        assert_eq!(toml_list(r#""one""#), ["one"]);
        // A literal string's backslash is not an escape; a basic string's `\\` is one.
        assert_eq!(toml_list(r#"['a\', 'x/**']"#), ["a\\", "x/**"]);
        assert_eq!(toml_list(r#"["C:\\libs\\", "b"]"#).len(), 2);
    }

    #[test]
    fn todays_date_for_lint() {
        let dir = std::env::temp_dir().join(format!("greenlight-config-today-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let load = |date: &str| {
            std::fs::write(dir.join("greenlight.toml"), format!("[lint]\ntoday = \"{date}\"\n")).unwrap();
            Config::load(dir.clone(), &dir.join("greenlight.toml")).map(|c| c.lint_today)
        };
        assert_eq!(load("2023-08-31"), Ok(Some(19_600)));
        assert!(load("31/08/2023").is_err_and(|e| e.ends_with(":2: [lint] today must be a date (such as \"2023-06-01\")")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn detekt_config_list_merges_in_order() {
        let dir = std::env::temp_dir().join(format!("greenlight-config-{}", std::process::id()));
        let app = dir.join("app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(dir.join("detekt.yml"), "style:\n  MagicNumber:\n    active: true\n    ignoreNumbers: ['-1', '0']\n  MaxLineLength:\n    maxLineLength: 120\n").unwrap();
        std::fs::write(app.join("detekt.yml"), "style:\n  MagicNumber:\n    ignoreNumbers: ['2']\n").unwrap();

        std::fs::write(app.join("one.toml"), "[detekt]\nconfig = \"detekt.yml\"\n").unwrap();
        let one = Config::load(app.clone(), &app.join("one.toml")).unwrap();
        assert_eq!(one.detekt_text, "style:\n  MagicNumber:\n    ignoreNumbers: ['2']\n");

        std::fs::write(app.join("two.toml"), "[detekt]\nconfig = [\"../detekt.yml\", \"detekt.yml\"]\n").unwrap();
        let two = Config::load(app.clone(), &app.join("two.toml")).unwrap();
        let style = two.detekt.get("style").unwrap();
        assert_eq!(style.get("MagicNumber").unwrap().get("active").unwrap().as_bool(), Some(true));
        assert_eq!(style.get("MagicNumber").unwrap().get("ignoreNumbers").unwrap().as_str_list(), vec!["2"]);
        assert_eq!(style.get("MaxLineLength").unwrap().get("maxLineLength").unwrap().as_i64(), Some(120));
        // Plugins are given the merged configuration.
        assert_eq!(yaml::parse(&two.detekt_text), two.detekt);

        std::fs::write(app.join("missing.toml"), "[detekt]\nconfig = [\"detekt.yml\", \"nope.yml\"]\n").unwrap();
        assert!(Config::load(app.clone(), &app.join("missing.toml")).err().unwrap().contains("nope.yml"));
        std::fs::write(app.join("empty.toml"), "[detekt]\nconfig = []\n").unwrap();
        assert!(Config::load(app.clone(), &app.join("empty.toml")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn meta(id: &str) -> &'static RuleMeta {
        crate::rules::detekt::known().into_iter().find(|(m, _)| m.id == id).unwrap().0
    }

    fn config(version: DetektVersion, detekt: &str) -> Config {
        let mut cfg = Config::new(PathBuf::from("."));
        cfg.detekt_version = version;
        if !detekt.is_empty() {
            cfg.detekt = yaml::parse(detekt);
        }
        cfg
    }

    const ALPHA5: DetektVersion = DetektVersion::Alpha5;
    const ALPHA7: DetektVersion = DetektVersion::Alpha7;

    /// Issue 1: a rule's settings are read from the set it has in the configuration's release.
    #[test]
    fn settings_are_read_from_the_versions_rule_set() {
        let off_in = |set: &str| format!("{set}:\n  ForEachOnRange:\n    active: false\n");
        let m = meta("ForEachOnRange");
        assert!(!config(ALPHA5, &off_in("performance")).rule_state(m).active);
        assert!(config(ALPHA5, &off_in("standard-library")).rule_state(m).active);
        assert!(!config(ALPHA7, &off_in("standard-library")).rule_state(m).active);
        assert!(config(ALPHA7, &off_in("performance")).rule_state(m).active);
        for id in ["IteratorHasNextCallsNextMethod", "IteratorNotThrowingNoSuchElementException"] {
            let yml = format!("potential-bugs:\n  {id}:\n    active: false\n");
            assert!(!config(ALPHA5, &yml).rule_state(meta(id)).active, "{id}");
            assert!(config(ALPHA7, &yml).rule_state(meta(id)).active, "{id}");
        }
        // Options too, and the set `@Suppress` names.
        let yml = "performance:\n  ForEachOnRange:\n    active: true\n    excludes: ['**/x/**']\n";
        assert_eq!(config(ALPHA5, yml).rule_state(m).excludes, vec!["**/x/**"]);
        assert_eq!(config(ALPHA5, yml).rule_state(m).set, "performance");
        assert_eq!(config(ALPHA7, yml).rule_state(m).set, "standard-library");
    }

    /// Issue 2: the release's default-active rules.
    #[test]
    fn default_active_rules_follow_the_version() {
        for id in ["RedundantConstructorKeyword", "StringShouldBeRawString"] {
            assert!(config(ALPHA7, "").rule_state(meta(id)).active, "{id}");
            assert!(!config(ALPHA5, "").rule_state(meta(id)).active, "{id}");
            assert!(!config(ALPHA5, "style:\n  MaxLineLength:\n    active: true\n").rule_state(meta(id)).active, "{id}");
            assert!(config(ALPHA5, &format!("style:\n  {id}:\n    active: true\n")).rule_state(meta(id)).active, "{id}");
        }
        assert!(config(ALPHA5, "").rule_state(meta("ForEachOnRange")).active);
        assert!(config(ALPHA5, "").rule_state(meta("MaxLineLength")).active);
    }

    /// A rule the release does not have does not run, not even with every rule on.
    #[test]
    fn rules_the_version_lacks_do_not_run() {
        let m = meta("EqualsWithHashCodeUseSameFields");
        let mut cfg = config(ALPHA5, "potential-bugs:\n  EqualsWithHashCodeUseSameFields:\n    active: true\n");
        assert!(!cfg.rule_state(m).active);
        cfg.detekt_all_rules = true;
        assert!(!cfg.rule_state(m).active);
        cfg.detekt_version = ALPHA7;
        assert!(cfg.rule_state(m).active);
        let mut cfg = config(ALPHA5, "");
        cfg.only = vec!["EqualsWithHashCodeUseSameFields".into(), "ForEachOnRange".into()];
        cfg.check_detekt_rule_sets();
        assert_eq!(cfg.warnings, vec!["--only EqualsWithHashCodeUseSameFields: detekt 2.0.0-alpha.5 has no such rule, so it does not run"]);
    }

    #[test]
    fn only_set_uses_the_versions_rule_set() {
        let mut cfg = config(ALPHA5, "");
        cfg.only_sets = vec!["performance".into()];
        assert!(cfg.rule_state(meta("ForEachOnRange")).active);
        cfg.detekt_version = ALPHA7;
        assert!(!cfg.rule_state(meta("ForEachOnRange")).active);
    }

    #[test]
    fn option_defaults_follow_the_version() {
        let m = meta("DestructuringDeclarationWithTooManyEntries");
        assert_eq!(config(ALPHA5, "").rule_config(m).int("maxDestructuringEntries", 5), 3);
        assert_eq!(config(ALPHA7, "").rule_config(m).int("maxDestructuringEntries", 5), 5);
        let yml = "style:\n  DestructuringDeclarationWithTooManyEntries:\n    maxDestructuringEntries: 4\n";
        assert_eq!(config(ALPHA5, yml).rule_config(m).int("maxDestructuringEntries", 5), 4);
        let yml = "performance:\n  ForEachOnRange:\n    excludes: []\n";
        assert!(config(ALPHA5, yml).rule_config(meta("ForEachOnRange")).has("excludes"));
        assert!(!config(ALPHA7, yml).rule_config(meta("ForEachOnRange")).has("excludes"));
    }

    #[test]
    fn unknown_active_rule_sets_and_rules_are_noted() {
        let yml = "build:\n  maxIssues: 0\nconfig:\n  validation: true\nmyrules:\n  active: true\n  NoFoo:\n    active: true\n  NoBar:\n    active: false\nofftoo:\n  active: false\n  NoBaz:\n    active: true\nquiet:\n  NoQux:\n    active: false\nstyle:\n  active: true\n  NoSuchStyleRule:\n    active: true\n  AnotherOne:\n    active: false\n  MagicNumber:\n    active: true\nCompose:\n  ModifierMissing:\n    active: true\n";
        let mut cfg = config(ALPHA7, yml);
        let reg = crate::rules::Registry::all();
        cfg.check_unknown_detekt_config(&reg.metas());
        assert_eq!(
            cfg.warnings,
            vec![
                "detekt configuration: rule set `myrules` is not detekt's, compose-rules', or a loaded plugin's or rule pack's, so its rules do not run (NoFoo)",
                "detekt configuration: NoSuchStyleRule under `style` is on, but no release of detekt and no loaded rule has it, so it does not run",
            ]
        );
    }

    #[test]
    fn rules_under_another_set_are_noted() {
        let yml = "performance:\n  ForEachOnRange:\n    active: false\n  SpreadOperator:\n    active: false\nstandard-library:\n  UseLet:\n    active: true\npotential-bugs:\n  EqualsWithHashCodeUseSameFields:\n    active: true\nformatting:\n  ForEachOnRange:\n    active: false\n";
        let mut cfg = config(ALPHA7, yml);
        cfg.check_detekt_rule_sets();
        assert_eq!(
            cfg.warnings,
            vec!["detekt configuration: the settings of ForEachOnRange under `performance` are not read: detekt 2.0.0-alpha.7 has it in `standard-library` (detekt 2.0.0-alpha.5 has it there: `[detekt] config-version = \"2.0.0-alpha.5\"` in greenlight.toml)"]
        );
        let mut cfg = config(ALPHA5, yml);
        cfg.check_detekt_rule_sets();
        assert_eq!(
            cfg.warnings,
            vec![
                "detekt configuration: the settings of UseLet under `standard-library` are not read: detekt 2.0.0-alpha.5 has it in `style` (detekt 2.0.0-alpha.7 has it there: `[detekt] config-version = \"2.0.0-alpha.7\"` in greenlight.toml)",
                "detekt configuration: the settings of EqualsWithHashCodeUseSameFields under `potential-bugs` are not read: detekt 2.0.0-alpha.5 has no such rule (detekt 2.0.0-alpha.7 has it there: `[detekt] config-version = \"2.0.0-alpha.7\"` in greenlight.toml)",
            ]
        );
    }

    #[test]
    fn compose_rules_version_key() {
        assert_eq!(ComposeRulesVersion::parse("0.6.2"), Some(ComposeRulesVersion(0, 6, 2)));
        assert_eq!(ComposeRulesVersion::parse("v0.6.10"), Some(ComposeRulesVersion(0, 6, 10)));
        assert_eq!(ComposeRulesVersion::parse("0.6"), Some(ComposeRulesVersion(0, 6, 0)));
        assert_eq!(ComposeRulesVersion::parse("0.6.3-SNAPSHOT"), Some(ComposeRulesVersion(0, 6, 3)));
        assert_eq!(ComposeRulesVersion::parse("latest"), None);
        assert_eq!(ComposeRulesVersion::parse("0.6.2.1"), None);
        let dir = std::env::temp_dir().join(format!("greenlight-compose-version-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let toml = dir.join("greenlight.toml");
        std::fs::write(&toml, "[detekt]\ncompose-rules-version = \"0.6.2\"\n").unwrap();
        let c = Config::load(dir.clone(), &toml).unwrap();
        assert_eq!(c.compose_rules_version, Some(ComposeRulesVersion(0, 6, 2)));
        assert!(c.warnings.is_empty());
        let meta = crate::rules::detekt::known().into_iter().map(|(m, _)| m).find(|m| m.id == "ModifierReused").unwrap();
        assert_eq!(c.rule_config(meta).compose_rules_version, ComposeRulesVersion(0, 6, 2));
        assert_eq!(Config::new(dir.clone()).rule_config(meta).compose_rules_version, ComposeRulesVersion::LATEST);
        std::fs::write(&toml, "[detekt]\ncompose-rules-version = \"0.7.1\"\n").unwrap();
        let c = Config::load(dir.clone(), &toml).unwrap();
        assert_eq!(c.warnings.len(), 1, "{:?}", c.warnings);
        std::fs::write(&toml, "[detekt]\ncompose-rules-version = \"new\"\n").unwrap();
        let err = Config::load(dir.clone(), &toml).err().unwrap();
        assert!(err.ends_with(":2: compose-rules-version `new` is not a version (such as \"0.6.2\")"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_version_key() {
        let dir = std::env::temp_dir().join(format!("greenlight-config-version-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let toml = dir.join("greenlight.toml");
        std::fs::write(&toml, "[detekt]\nconfig-version = \"2.0.0-alpha.5\"\n").unwrap();
        assert_eq!(Config::load(dir.clone(), &toml).unwrap().detekt_version, ALPHA5);
        std::fs::write(&toml, "[detekt]\nconfig-version = \"2.0.0-alpha.7\"\n").unwrap();
        assert_eq!(Config::load(dir.clone(), &toml).unwrap().detekt_version, ALPHA7);
        std::fs::write(&toml, "[detekt]\nenabled = true\n").unwrap();
        assert_eq!(Config::load(dir.clone(), &toml).unwrap().detekt_version, ALPHA7);
        std::fs::write(&toml, "[detekt]\nconfig-version = \"2.0.0-alpha.6\"\n").unwrap();
        let err = Config::load(dir.clone(), &toml).err().unwrap();
        assert!(err.ends_with(":2: unsupported detekt config-version `2.0.0-alpha.6` (supported: 1.23, 2.0.0-alpha.5, 2.0.0-alpha.7)"), "{err}");
        std::fs::write(&toml, "[detekt]\nconfig-version = \"1.23.8\"\n").unwrap();
        assert_eq!(Config::load(dir.clone(), &toml).unwrap().detekt_version, DetektVersion::V1_23);

        // Detekt 1.23.x compatibility: renamed rule IDs, renamed option keys, and `formatting:` set.
        let yml = "\
style:
  MayBeConst:
    active: true
  UnusedImports:
    active: true
complexity:
  LongMethod:
    active: true
    threshold: 42
  LongParameterList:
    active: true
    functionThreshold: 8
    constructorThreshold: 9
formatting:
  active: true
  NoUnusedImports:
    active: true
";
        let mut c123 = config(DetektVersion::V1_23, yml);
        c123.detekt_defaults = false;
        c123.check_detekt_rule_sets();
        assert!(c123.warnings.is_empty(), "{:?}", c123.warnings);
        let known = crate::rules::detekt::known();
        let meta = |id: &str| known.iter().find(|(m, _)| m.id == id).unwrap().0;
        assert!(c123.rule_state(meta("MayBeConstant")).active);
        assert!(c123.rule_state(meta("UnusedImport")).active);
        assert!(c123.rule_state(meta("NoUnusedImports")).active);
        // detekt 1.23 `threshold*` reported at `>= N`, which maps to `allowed* = N - 1` under `>`.
        assert_eq!(c123.rule_config(meta("LongMethod")).int("allowedLines", 60), 41);
        assert_eq!(c123.rule_config(meta("LongParameterList")).int("allowedFunctionParameters", 5), 7);
        assert_eq!(c123.rule_config(meta("LongParameterList")).int("allowedConstructorParameters", 6), 8);
        std::fs::write(&toml, "[detekt]\ntype-resolution = \"off\"\n[types]\nenabled = false\n").unwrap();
        let loaded = Config::load(dir.clone(), &toml).unwrap();
        assert_eq!(loaded.detekt_type_resolution, DetektTypeResolution::Off);
        assert!(!loaded.types_enabled);
        std::fs::write(&toml, "[detekt]\ntype-resolution = \"auto\"\n").unwrap();
        assert_eq!(Config::load(dir.clone(), &toml).unwrap().detekt_type_resolution, DetektTypeResolution::Auto);
        std::fs::write(&toml, "[detekt]\ntype-resolution = \"bogus\"\n").unwrap();
        assert!(Config::load(dir.clone(), &toml).err().unwrap().contains("unsupported detekt type-resolution `bogus`"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn duplicate_toml_keys_are_refused() {
        let dir = std::env::temp_dir().join(format!("greenlight-dup-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let toml = dir.join("greenlight.toml");

        std::fs::write(&toml, "[detekt]\nexclude = [\"a/**\"]\nexclude = [\"b/**\"]\n").unwrap();
        let err = Config::load(dir.clone(), &toml).err().unwrap();
        assert!(err.contains("duplicate key `exclude` in [detekt]"), "got {err}");

        std::fs::write(&toml, "exclude = [\"a/**\"]\nexclude = [\"b/**\"]\n").unwrap();
        let err = Config::load(dir.clone(), &toml).err().unwrap();
        assert!(err.contains("duplicate key `exclude` in top-level"), "got {err}");

        std::fs::write(&toml, "[[detekt.sets]]\ninclude = [\"a/**\"]\ninclude = [\"b/**\"]\n").unwrap();
        let err = Config::load(dir.clone(), &toml).err().unwrap();
        assert!(err.contains("duplicate key `include` in [[detekt.sets]]"), "got {err}");

        std::fs::write(dir.join("a.yml"), "style:\n  MagicNumber:\n    active: false\n").unwrap();
        std::fs::write(
            &toml,
            "[[detekt.sets]]\ninclude = [\"a/**\"]\nconfig = \"a.yml\"\n[[detekt.sets]]\ninclude = [\"b/**\"]\nconfig = \"a.yml\"\n",
        )
        .unwrap();
        assert_eq!(Config::load(dir.clone(), &toml).unwrap().detekt_sets.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn implicit_unit_return_type_applies_default_ignore_annotated() {
        let m = meta("ImplicitUnitReturnType");
        // No config (defaults in effect) and build-upon-default-config without explicit ignoreAnnotated.
        assert_eq!(config(ALPHA7, "").rule_state(m).ignore_annotated, vec!["Test"]);
        assert_eq!(
            config(ALPHA7, "potential-bugs:\n  ImplicitUnitReturnType:\n    active: true\n").rule_state(m).ignore_annotated,
            vec!["Test"]
        );
        // Explicit override (including empty list) replaces the default.
        assert_eq!(
            config(ALPHA7, "potential-bugs:\n  ImplicitUnitReturnType:\n    active: true\n    ignoreAnnotated: []\n").rule_state(m).ignore_annotated,
            Vec::<String>::new()
        );
        assert_eq!(
            config(ALPHA7, "potential-bugs:\n  ImplicitUnitReturnType:\n    active: true\n    ignoreAnnotated: ['Custom']\n").rule_state(m).ignore_annotated,
            vec!["Custom"]
        );
        // Without build-upon-default-config, the default ignoreAnnotated does not apply.
        let mut no_def = config(ALPHA7, "potential-bugs:\n  ImplicitUnitReturnType:\n    active: true\n");
        no_def.detekt_defaults = false;
        assert_eq!(no_def.rule_state(m).ignore_annotated, Vec::<String>::new());
    }

    /// greenlight's own rules: `[greenlight]`, `[greenlight.<set>]`, `[greenlight.<set>.<Id>]`.
    fn own(toml: &str) -> Result<Config, String> {
        // One directory per call: tests run in parallel and may load the same text.
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("greenlight-own-config-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("greenlight.toml");
        std::fs::write(&path, toml).unwrap();
        let cfg = Config::load(dir.clone(), &path);
        let _ = std::fs::remove_dir_all(&dir);
        cfg
    }

    #[test]
    fn own_rules_are_off_until_a_table_turns_them_on() {
        let (mapped, _) = crate::rules::own::by_id("MappedNullFiltering").unwrap();
        let (regex, _) = crate::rules::own::by_id("RegexInLoop").unwrap();
        let on = |toml: &str, m: &RuleMeta| own(toml).unwrap().rule_state(m).active;
        // No table: off, both.
        assert!(!on("", mapped) && !on("", regex));
        assert!(!on("[detekt]\nall-rules = true\n", mapped));
        // The set: its rules that are not heuristic.
        let set = "[greenlight.algorithms]\nenabled = true\n";
        assert!(on(set, mapped) && !on(set, regex));
        // The rule's own table, heuristic or not, and over the set's.
        assert!(on(&format!("{set}[greenlight.algorithms.RegexInLoop]\nenabled = true\n"), regex));
        assert!(on("[greenlight.algorithms.RegexInLoop]\nenabled = true\n", regex));
        assert!(!on(&format!("{set}[greenlight.algorithms.MappedNullFiltering]\nenabled = false\n"), mapped));
        assert!(on("[greenlight.algorithms]\nenabled = false\n[greenlight.algorithms.MappedNullFiltering]\nenabled = true\n", mapped));
        // The kill switch over all of them; `--only` over the kill switch.
        let killed = format!("[greenlight]\nenabled = false\n{set}[greenlight.algorithms.RegexInLoop]\nenabled = true\n");
        assert!(!on(&killed, mapped) && !on(&killed, regex));
        let mut only = own(&killed).unwrap();
        only.only = vec!["RegexInLoop".into()];
        assert!(only.rule_state(regex).active && !only.rule_state(mapped).active);
        // `--only-set algorithms` lifts the set's gate (not a heuristic rule's).
        let mut sets = own("").unwrap();
        sets.only_sets = vec!["algorithms".into()];
        assert!(sets.rule_state(mapped).active && !sets.rule_state(regex).active);
    }

    #[test]
    fn own_rules_take_severity_and_paths_from_the_most_specific_table() {
        let (mapped, _) = crate::rules::own::by_id("MappedNullFiltering").unwrap();
        let cfg = own("[greenlight]\nexclude = [\"**/gen/**\"]\n[greenlight.algorithms]\nenabled = true\nseverity = \"error\"\ninclude = [\"app/**\"]\nexclude = [\"**/test/**\"]\n").unwrap();
        assert_eq!(cfg.own.exclude, ["**/gen/**"]);
        let st = cfg.rule_state(mapped);
        assert_eq!(st.severity, Some(Severity::Error));
        assert_eq!(st.includes, ["app/**"]);
        assert_eq!(st.excludes, ["**/test/**"]);
        assert_eq!(st.set, "algorithms");
        let cfg = own("[greenlight.algorithms]\nenabled = true\nseverity = \"error\"\ninclude = [\"app/**\"]\n[greenlight.algorithms.MappedNullFiltering]\nseverity = \"info\"\ninclude = [\"lib/**\"]\nexclude = [\"**/x/**\"]\n").unwrap();
        let st = cfg.rule_state(mapped);
        assert!(st.active);
        assert_eq!(st.severity, Some(Severity::Info));
        assert_eq!(st.includes, ["lib/**"]);
        assert_eq!(st.excludes, ["**/x/**"]);
        // No table: the rule's own severity.
        assert_eq!(own("").unwrap().rule_state(mapped).severity, None);
    }

    #[test]
    fn own_tables_refuse_what_greenlight_does_not_have() {
        let err = |toml: &str| own(toml).err().unwrap_or_else(|| panic!("accepted: {toml}"));
        assert!(err("[greenlight]\nseverity = \"error\"\n").contains("unknown key `severity` in [greenlight]"));
        assert!(err("[greenlight.nope]\nenabled = true\n").contains("greenlight has no rule set `nope` (its sets: leaks, collections, algorithms, compose-performance)"));
        let nope = err("[greenlight.algorithms.Nope]\nenabled = true\n");
        assert!(nope.contains("set `algorithms` has no rule `Nope` (its rules: ") && nope.contains("MappedNullFiltering, ") && nope.contains("RegexInLoop"), "{nope}");
        assert!(err("[greenlight.leaks.Nope]\nenabled = true\n").contains("set `leaks` has no rule `Nope`"));
        assert!(err("[greenlight.leaks.RegexInLoop]\nenabled = true\n").contains("RegexInLoop is in set `algorithms`, not `leaks`: write [greenlight.algorithms.RegexInLoop]"));
        assert!(err("[greenlight.algorithms]\nactive = true\n").contains("unknown key `active` in [greenlight.algorithms]"));
        assert!(err("[greenlight.algorithms.RegexInLoop]\nthreshold = 3\n").contains("unknown key `threshold` in [greenlight.algorithms.RegexInLoop] (known: enabled, severity, include, exclude)"));
        assert!(err("[greenlight.algorithms]\nseverity = \"fatal\"\n").contains("severity must be \"info\", \"warning\" or \"error\""));
        assert!(err("[greenlight.algorithms]\nenabled = yes\n").contains("enabled must be true or false"));
        // The error names the file and the line.
        assert!(err("\n\n[greenlight.algorithms]\nenabled = true\nfoo = 1\n").contains("greenlight.toml:5: "));
    }
}
