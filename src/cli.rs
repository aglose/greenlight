//! The `greenlight` command line: `crate::cli::run` is what the `greenlight` binary runs, and
//! `crate::cli::run_with` is how a crate builds a `greenlight` that also runs its own rules.

use crate::baseline::Baseline;
use crate::config::Config;
use crate::engine::{Engine, Run};
use crate::kotlin::{KtFile, KtWorkspace, K};
use crate::oracle;
use crate::report::{self, Format};
use crate::rules::Origin;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

// The option lists, each once: the full usage and each command's `--help` are put together from them.
macro_rules! run_options {
    () => {
        "  --config FILE          greenlight.toml (default: ROOT/greenlight.toml, if there is one)
  --detekt-config FILE   A detekt configuration file to read rules' settings from; several,
                         separated by `,` or `;`, are merged in order (later files win)
  --all-rules            Turn on every detekt rule, as detekt's --all-rules does
  --no-default-config    Only rules the detekt configuration turns on are active
  --ktlint               Run ktlint's rules too, as each file's .editorconfig says
  --include GLOB         Check only files matching (may repeat)
  --exclude GLOB         Skip files matching (may repeat)
  --only RULE[,RULE]     Run only these rules
  --only-set SET         Run only the rules of one rule set (e.g. Compose, style)
  --min-sdk N            minSdkVersion, for the lint checks that need it (default: the manifest's)
  --target-sdk N         targetSdkVersion, likewise
  --compile-sdk N        Android SDK platform for InvalidPackage
  --sdk-home DIR         Android SDK location for InvalidPackage
  --lint-config FILE     A lint.xml to read issues' severities and ignored paths from
  --app-modules MOD,...  Scope lint findings to these app modules and their transitive project
                         dependencies (`*` = all app modules; greenlight.toml: [lint] app-modules)
  --rules PACK           A custom rule pack (YAML) to run as well (may repeat)
  --plugin LIB           A rule plugin (shared library) to run as well (may repeat)
  --rule-sources DIR     A detekt rule module read from its Kotlin source ([detekt] rule-sources;
                         may repeat). Its active rules that greenlight admits run; each other one
                         is named in a warning with why (`greenlight rules --sources`)
  --threads N            Worker threads (default: one per core)
  --classpath FILE       A file listing the libraries the code compiles against, for the rules that need types
                         (default: from the model `greenlight model` wrote)
  --no-types             Turn off every rule that needs types, and never read the libraries: a fast,
                         syntax-only run (greenlight.toml: [types] enabled = false)
  --detekt-type-resolution MODE
                         Whether detekt rules marked type-resolution-only run: full, auto, or off
                         (greenlight.toml: [detekt] type-resolution; use `off` to match plain
                         `./gradlew detekt`)
  --require-model        Fail (exit 2) if .greenlight/model is missing, unreadable, out of date or
                         incomplete (libraries not on disk, or not in the --libraries bundle, or
                         something Gradle could not resolve when it was made), instead of running
                         with library types unknown ([types] require-model = true)
  --libraries DIR        Read the model's libraries from DIR, a bundle `greenlight model --bundle DIR`
                         made, and from nowhere else ([model] libraries)
  --variant NAME         Active Android variant for source-set filtering ([model] variant)
  --build-type NAME      Active Android build type for source-set filtering ([model] build-type)
  --stale-model POLICY   What a .greenlight/model older than the build files does ([model] stale):
                         hold (the default): when only some modules' own build files changed, keep
                           it, and do not judge the rules that need types or the model in those
                           modules and the ones that depend on them (a warning names them, and
                           `greenlight model --only-stale` re-resolves them); when a file every
                           module depends on changed, fail (exit 2)
                         drop: go on without the model, with a warning
                         fail: fail (exit 2) on any change
                         (partial and ignore are the older names of hold and drop)
  --no-cache             Read those libraries afresh, and keep nothing of them for the next run
  --stats                Print timings and counts to standard error
  --quiet                Print nothing but the report
"
    };
}

macro_rules! target_options {
    () => {
        "  PATH...                Only these files and directories: the others' findings are not reported.
                         One directory alone (and no --root) is the ROOT, the whole project
  --root DIR             The project root (default: the nearest directory above the paths, or above
                         the current directory, with greenlight.toml, settings.gradle(.kts) or .git)
  --changed-since REF    Only the files changed since the commit REF (git diff --diff-filter=ACMR REF,
                         the working tree's changes, staged or not) and untracked files git does not
                         ignore; deleted files are skipped. With PATHs, those of them under the PATHs
  --staged               Only the files staged in git's index (against HEAD, or REF with
                         --changed-since); their content is read from the working tree
  --no-untracked         With --changed-since, leave out the untracked files (and the walk of the
                         working tree that finds them): for CI, where the checkout has none
  --files-from FILE      Only the files FILE lists, one a line (`-`: standard input); those that do
                         not exist or are outside the root are skipped
"
    };
}

macro_rules! baseline_options {
    () => {
        "  --baseline FILE        The baseline file (default: from greenlight.toml)
  --no-baseline          Report every finding
"
    };
}

macro_rules! report_options {
    () => {
        "  --strict               Also fail if the baseline holds findings that are gone
  --import-lint FILE     Also take findings from a real lint XML report (may repeat; FILE may be a glob,
                         expanded from the current directory, sorted)
  --import-detekt FILE   Also take findings from a real detekt checkstyle report (may repeat; a glob likewise)
  --import-ktlint FILE   Also take findings from a real ktlint checkstyle or SARIF report (may repeat; a glob likewise)
  --require-imports      Exit 2 when a named report does not exist or a glob matches nothing, instead of
                         skipping it (or `[import] required = true`); identical findings of several
                         reports count once
  --format FORMAT        text (default; github when GITHUB_ACTIONS is set and no --format is given), github, json, sarif, agent
  --output FILE          Write the report there instead of to standard output
  --exit-zero            Exit 0 even when there are findings (errors still exit 2)
  --imported-only        Report and gate only the findings taken from those reports (or [import]'s):
                         greenlight's own rules still run, as the merge needs them, but their
                         findings are not reported and their baseline entries are held; only the
                         entries marked as imported are judged (exit 2 with no report named)
"
    };
}

macro_rules! import_options {
    () => {
        "  --import GLOB          Take the entries of existing detekt-baseline.xml, lint-baseline.xml
                         and ktlint-baseline.xml files (told apart by content; GLOB is a path or a glob
                         over the root, `**/*baseline.xml`, may repeat) into the baseline, each matched
                         as its tool matches; the entries of rules that do not run are kept, and those
                         that match nothing listed. --output FILE writes that report to a file
"
    };
}

macro_rules! init_options {
    () => {
        "  --force                Replace an existing greenlight.toml (without it, init exits 2 and changes nothing)
  --quiet                Print nothing
"
    };
}

macro_rules! parity_options {
    () => {
        "  --detekt-report FILE   detekt's checkstyle (XML) report, or a glob under ROOT (may repeat)
  --lint-report FILE     A lint XML report, lint baseline, or glob under ROOT (may repeat)
  --ktlint-report FILE   ktlint's checkstyle/SARIF report, or a glob under ROOT (may repeat)
  --lint-base DIR        The directory every lint report's relative paths start from (default:
                         a baseline's own directory, the root for other reports)
  --all                  List rules greenlight doesn't implement too
  --examples             Show a few of the findings that differ
  --custom               Compare only rules that are not greenlight's own and are on: those of
                         --rules packs, --plugin libraries and a rule crate's `cli::run_with`; lint
                         issues with --lint-report, the others with --detekt-report (with --only,
                         those of them it names)
  --baseline FILE        Filter out findings already held by FILE before comparing (shadow-mode PRs)
  --json                 Print the parity comparison as JSON
"
    };
}

macro_rules! exit_status {
    () => {
        "\
Exit status:
  0  Clean: no new failing finding (or --exit-zero)
  1  Findings: a new error-severity finding the baseline doesn't hold (warnings are reported but,
     as in lint, do not fail the run); `fix --dry-run` would change files; `--strict` with
     baseline entries no longer found; `parity` differences; `test-rules` / `parse-check` failures
  2  Usage, configuration, model (--require-model) or I/O error
"
    };
}

const USAGE: &str = concat!(
    "\
greenlight: detekt's and Android lint's rules as one fast check.

Usage:
  greenlight init [ROOT] [--force]       Write a starter greenlight.toml from the repository's detekt
                                     configuration, lint.xml, .editorconfig and minSdk, and print the
                                     command that takes over its detekt, lint and ktlint baselines
  greenlight check [ROOT|PATH...] [options]
                                     Check the project (or report on only the files given, changed
                                     or staged); exit 1 if there are findings the baseline doesn't hold
  greenlight fix [ROOT|PATH...] [options]
                                     Format Kotlin files with ktlint's standard fixers (--dry-run to check only;
                                     --lint for lint's safe quick fixes; --greenlight for those of
                                     greenlight's own rules)
  greenlight baseline [ROOT] [options]   Write the baseline from the current findings, or with
                                     --import GLOB, from the baselines of detekt, lint and ktlint
  greenlight rules [--unported] [--json] List every rule, and whether it is implemented (or only those
                                     that are not, with the reason); --json for a machine-readable list;
                                     --lint-handoff for the skip list of a Gradle lint run
  greenlight explain RULE [--json]       What one rule is: origin, rule set, default, whether it needs types
                                     (and, for greenlight's own rules, why and how to fix it)
  greenlight parity [ROOT] [options]     Compare with detekt's / lint's own reports
  greenlight model [ROOT]                Ask Gradle for the compile classpaths the type rules read
                                     (`greenlight model --help`)
  greenlight dump FILE [--leaves|--psi]  Print a Kotlin file's syntax tree (or ktlint's leaves, or
                                     the compiler's tree as ktlint walks it)
  greenlight parse-check PATH...         Parse Kotlin files and report syntax errors
  greenlight test-rules PACK...          Run the examples in custom rule packs
  greenlight mcp                         Run the built-in MCP server over stdio for AI coding agents
  greenlight lsp [ROOT]                  Run the built-in LSP server over stdio for IDEs and editors
  greenlight version                     Print the version (also --version, -V)
  greenlight help [COMMAND]              This text, or one command's (also: greenlight COMMAND --help)

Options:
",
    run_options!(),
    baseline_options!(),
    report_options!(),
    "Targeted runs (check, fix):\n",
    target_options!(),
    "Baseline options:\n",
    import_options!(),
    "Init options:\n",
    init_options!(),
    "Parity options:\n",
    parity_options!(),
    "\n",
    exit_status!(),
);

/// `greenlight COMMAND --help`: one command's usage and the options it takes.
fn command_help(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "check" => concat!(
            "\
Usage: greenlight check [ROOT|PATH...] [options]

Check the project at ROOT (default: the current directory) with detekt's, Android lint's and
(with --ktlint) ktlint's rules, and greenlight's own rules where greenlight.toml turns them on
([greenlight.<set>]; docs/OWN-RULES.md), and report the findings the baseline doesn't hold.

With PATHs, --changed-since, --staged or --files-from, report only the findings in those files.
The project is still analysed whole wherever a rule on looks across files (the rules that need
types, lint's project checks), so the findings are exactly the full run's in those files; when no
such rule is on, only those files are read. Of the other files, only what those findings may
depend on is worked out. Baseline entries of other files are neither matched nor counted as gone
(--strict does not fail on them).

With --imported-only, only the findings of the reports named (--import-lint, [import]) are
reported and gated, for a CI job that builds the project and runs the real tools, while another
job runs greenlight alone against the same baseline.

Options:
",
            run_options!(),
            baseline_options!(),
            report_options!(),
            "Targeted runs:\n",
            target_options!(),
            "\n",
            exit_status!(),
        ),
        "baseline" => concat!(
            "\
Usage: greenlight baseline [ROOT] [options]
       greenlight baseline --prune [ROOT|PATH...] [options]
       greenlight baseline --update [ROOT|PATH...] [options]

Write the baseline (--baseline FILE, or `baseline` in greenlight.toml) from the current findings,
keeping the entries of rules that do not run. With --import, build it from the baselines of
detekt, lint and ktlint instead. With --prune, drop only stale entries whose findings are gone
(never adding new findings). With --update, refresh entries only for the targeted paths/files
while preserving all other files' entries. Exits 0 once written, 2 on an error.

Options:
  --prune                Remove only stale entries whose findings no longer exist (never add new ones)
  --update               Refresh baseline entries only for the targeted PATHs / changed files
  --import-lint FILE     Also take findings from a real lint XML report (may repeat; --import-detekt
                         and --import-ktlint likewise): their entries are marked as imported, and a
                         run that reads no report of their tool keeps them as they are
  --imported-only        Rewrite only the entries of the tools whose reports were read, from those
                         reports, keeping greenlight's own entries as they are (exit 2 with no
                         report named, or with --prune, --update or --import)
",
            run_options!(),
            baseline_options!(),
            import_options!(),
            "Targeted runs (with --prune or --update):\n",
            target_options!(),
        ),
        "fix" => concat!(
            "\
Usage: greenlight fix [ROOT|PATH...] [options]
       greenlight fix --lint [ROOT|PATH...] [options]
       greenlight fix --greenlight [ROOT|PATH...] [options]
       greenlight fix --all [ROOT|PATH...] [options]

Format the Kotlin files under ROOT (or the files and directories given, or those changed, staged
or listed) with ktlint's standard fixers, as each file's .editorconfig says.

With --lint, apply the safe quick fixes of the Android lint checks greenlight has them for,
writing what `lint --apply-suggestions --check` with the same issues writes, byte for byte:
DisableBaselineAlignment, UnsupportedChromeOsHardware, UnsupportedTvHardware, EllipsizeMaxLines,
WearBackNavigation, RtlHardcoded (redundant), GridLayout, WrongCommentType, UnnecessaryArrayInit,
AppLinkWarning, UnusedQuantity, RelativeClassResolution, InvalidVectorPath, InnerclassSeparator,
TrimLambda, ShiftFlags, UseRequiresApi, ParcelCreator, GradleDeprecated,
GradleDeprecatedConfiguration, AppCompatCustomView, and KotlinNullnessAnnotation. Only the findings `greenlight check` would report are fixed
(not those suppressed, turned off by lint.xml, `[lint]` or the Gradle `lint { }` options, or held
by the baseline); --config, --baseline, --no-baseline and --lint-config apply as they do to `check`.

With --greenlight, apply the safe fixes of greenlight's own rules (`greenlight explain RULE` says
`autofix: safe`, across all four sets: algorithms, collections, compose-performance, and leaks).
Only the rules greenlight.toml turns on run ([greenlight.<set>] enabled = true), and only the
findings `check` would report are fixed. A finding's edits are made together or not at all; one
that overlaps another's waits for the next run. Files with \r\n line ends are left alone (with a
note).

--lint and --greenlight may be combined; --all runs --lint, --greenlight, and ktlint formatting in
one command (lint and own-rule rewrites first, ktlint formatting last).

Options:
  --lint                 Apply Android lint's safe quick fixes
  --greenlight           Apply the safe fixes of greenlight's own rules
  --all                  Run --lint, --greenlight, and ktlint formatting together in one pass
  --dry-run              Change nothing; list the files that would change (exit 1 if any)
  --include GLOB         Format only files matching (may repeat)
  --exclude GLOB         Skip files matching (may repeat)
  --only RULE[,RULE]     Apply only these fixers (with --lint, these lint issues, with
                         --greenlight, these own rules, where the configuration has them on)
  --threads N            Worker threads (default: one per core)
  --exit-zero            With --dry-run, exit 0 even if files would change
  --stats                Print timings and counts to standard error
  --quiet                Print nothing
Targeted runs:
",
            target_options!(),
            "
Exit status: 0 done (or nothing to change); 1 --dry-run found files to change; 2 usage or I/O error
",
        ),
        "init" => concat!(
            "\
Usage: greenlight init [ROOT] [--force]

Write ROOT/greenlight.toml (default: the current directory) for a repository that already has
detekt, lint or ktlint set up, with a comment on each choice:

  baseline                 an existing greenlight baseline (the one a replaced greenlight.toml named)
  [detekt] config          the detekt YAML a build script passes to detekt, else one where it is usually
                           kept (config/detekt/detekt.yml, detekt.yml, tools/detekt/*.yml, ...)
  [detekt] config-version  the detekt release its version catalog or plugin names, if greenlight knows it
  [detekt] build-upon-default-config   as its build sets buildUponDefaultConfig; false (detekt's
                           default) when a configuration is found and no script sets it
  [detekt] include         \"**/src/**\" when a module script applies detekt's Gradle plugin
  [lint] config            a lint.xml greenlight would not read without it: outside the module
                           directories (tools/lint/lint.xml), or of a build.gradle (Groovy) build;
                           one by a build.gradle.kts, or named by one as lintConfig, is read anyway
  [lint] min-sdk           minSdk from the build scripts, manifests or version catalog, when they agree
  [ktlint] enabled         true when the build runs ktlint on every module (a ktlint, kotlinter or
                           spotless ktlint plugin, ktlint_* properties in .editorconfig)

Existing detekt, lint and ktlint baselines are listed with the `greenlight baseline --import ...`
command that takes them over. The file is loaded once written, so it is known to be valid.
Exits 0 once written, 2 if greenlight.toml exists (without --force) or on an error.

Options:
",
            init_options!(),
        ),
        "rules" => "\
Usage: greenlight rules [--unported] [--json] [--rules PACK] [--plugin LIB]
       greenlight rules --sources [--not-running] [--json | --format detekt-yml] [--rule-sources DIR]
       greenlight rules --lint-handoff [ROOT] [--format init-script|gradle-kts|ids] [--no-types]
                        [--include-typed | --keep-typed] [--keep ID,...] [--lint-version X.Y] [--output FILE]

List every rule greenlight knows of: its origin (detekt, lint, ktlint, custom, greenlight), rule
set, whether it is implemented and whether it is on by default. greenlight's own rules are off
until greenlight.toml turns them on: \"on with its set\" ([greenlight.<set>] enabled = true), or
\"heuristic\" (only when named: [greenlight.<set>.<Rule>] enabled = true, or --only).

With --sources, list the project's own detekt rules read from source ([detekt] rule-sources): rule
set, id, detekt API generation (1.x / 2.x), status under the project's detekt configuration, and
the first construct known to keep the rule from running. An active rule greenlight admits
\"runs\"; one it refuses is \"not run\" with the construct, its place and why (keep those in the
detekt run: --not-running --format detekt-yml).

With --lint-handoff, print the lint issues `check` runs natively under the project's configuration
(greenlight.toml, lint.xml, the build's lint options, .greenlight/model) as a skip list for the
Gradle lint run of a second CI job, so lint runs only the issues greenlight does not have. The
init script (the default; `./gradlew lintDebug -I FILE`) disables them in every Android module
and sets abortOnError = false; its comments say where the reports go and how `check
--import-lint` reads them back. The checks of libraries' lint.jars are skipped only in the modules
the model says have those lint.jars. An issue greenlight would not report everywhere lint would
stays with lint: one that is off, one that needs the libraries or the model when there are none
or the model is incomplete (--require-model then fails, as `check` does), one held where the model
is out of date, the minSdk checks while minSdk is not known, the checks
of Kotlin sources when the project has .java files, and those of build scripts when it has a
Groovy build.gradle. Make the list with the model and classpath the job running `check` has.

The ids are AGP 9.6's lint's; an older lint reports UnknownIssueId for one it does not know. The
init script reads the Android Gradle plugin version each module applies and leaves those out;
with --lint-version, or else the lowest AGP version .greenlight/model records, every format
leaves out the ids that version's lint does not know. UnknownIssueId itself is never disabled.

Options:
  --unported             Only the rules that are not run natively, with the reason
  --maturity TIER        Filter rules by maturity tier: stable or beta (see docs/STABILITY.md)
  --json                 A JSON array, one object per rule: id, origin, set, implemented,
                         default_active, severity, maturity, requires_types (null if not implemented),
                         aliases, default_excludes (with --unported: id, origin, set, reason);
                         greenlight's own rules also active_with_set, heuristic, remediation
  --rules PACK           Include the rules of a custom rule pack (may repeat)
  --plugin LIB           Include the rules of a rule plugin (may repeat)
  --sources              The rules of [detekt] rule-sources (and --rule-sources DIR), with their status:
                         `runs` (`check` runs it from its source), `off`, or `not run` with why
  --not-running          With --sources: only the rules the detekt run is still needed for
  --format detekt-yml    With --sources --not-running: the detekt configuration that runs exactly
                         those rules, and the [import] lines that bring its report back
  --source-subset        The allow-list source rules are admitted against: rows per table, with
                         those not yet proven (pending) and those refused on purpose
  --lint-handoff         The lint issues greenlight runs, as a skip list for Gradle lint
  --format FORMAT        With --lint-handoff: init-script (a Gradle init script, the default),
                         gradle-kts (an android { lint { } } block), or ids (one per line)
  --no-types             With --lint-handoff: the checks that need types (or read the libraries)
                         stay with lint, for a fast job that runs with --no-types; likewise with
                         [types] enabled = false
  --keep-typed           With --lint-handoff: keep the checks that need types with lint so its
                         report fills the places greenlight is silent on Unknown (the default)
  --include-typed        With --lint-handoff: also hand off the checks that need types (when a
                         fresh .greenlight/model or --classpath is present)
  --keep ID,...          With --lint-handoff: these issues stay with lint
  --lint-version X.Y     With --lint-handoff: leave out the ids this lint does not know; the
                         Android Gradle plugin's version (9.3.2, 8.13, 9.6.0-alpha06) or lint's
                         (32.3.2). Default: the lowest AGP version the model records
  --output FILE          With --lint-handoff: write to FILE instead of standard output
",
        "explain" => "\
Usage: greenlight explain RULE [--json] [--rules PACK] [--plugin LIB]

Describe a rule (by id, or by a name @Suppress accepts for it): its origin, rule set, whether it
is implemented and on by default, its default severity, whether it needs types (rules that do are
off with --no-types), and the paths it skips by default. For greenlight's own rules, also how to
turn it on and suppress it, whether `fix --greenlight` fixes it, what is wrong, why, how to fix it,
and an example before and after. Exits 2 if no rule has that name.

Options:
  --json                 A JSON array of the matching rules, as `rules --json` prints them
  --rules PACK           Look among the rules of a custom rule pack too (may repeat)
  --plugin LIB           Look among the rules of a rule plugin too (may repeat)
",
        "parity" => concat!(
            "\
Usage: greenlight parity [ROOT|PATH...] [options]

Run the rules of the tools whose reports are given and compare the findings with those reports,
rule by rule. Exits 1 if any finding differs.

Parity options:
",
            parity_options!(),
            "  --output FILE          Write the table or JSON there instead of to standard output\n",
            "Targeted runs:\n",
            target_options!(),
            "Options:\n",
            run_options!(),
        ),
        "dump" => "\
Usage: greenlight dump FILE [--leaves|--psi|--psi-members [--api 1|2]]

Print a Kotlin file's syntax tree.

Options:
  --leaves               Print ktlint's leaves (white space and comments included) instead
  --psi                  Print the compiler's tree as ktlint walks it (every element and leaf)
  --psi-members          Print the PSI view source rules see (elements and members), as
                         tools/rulesrc/members-dump.sh prints the compiler's; --api 1: detekt 1.x's
",
        "parse-check" => "\
Usage: greenlight parse-check PATH...

Parse the Kotlin files given (and those under the directories given) and report syntax errors,
with timings. Exits 1 if any file has a syntax error.
",
        "test-rules" => "\
Usage: greenlight test-rules PACK... [--rules PACK]

Run the examples (`matching` / `not-matching`) of custom rule packs. Exits 1 if any fails.
",
        "mcp" => "\
Usage: greenlight mcp

Start the built-in Model Context Protocol (MCP) JSON-RPC 2.0 server over stdio, exposing
greenlight_check, greenlight_fix, greenlight_explain and greenlight_rules for AI coding agents.
",
        "lsp" => "\
Usage: greenlight lsp [ROOT]

Start the built-in Language Server Protocol (LSP) server over stdio, serving incremental
diagnostics and source.fixAll.greenlight code actions for editors and IDEs.
",
        "version" => "\
Usage: greenlight version (or greenlight --version, greenlight -V)

Print greenlight's version, the commit it was built from and the target it was built for.
",
        "help" => "\
Usage: greenlight help [COMMAND]

Print the usage of greenlight, or of one command.
",
        _ => return None,
    })
}

/// What `greenlight --version` prints: `greenlight <version> (<commit> <target>)`. The commit is
/// `unknown` in a build from a source tarball.
///
/// ```
/// let line = greenlight::cli::version_line();
/// assert!(line.starts_with("greenlight ") && line.ends_with(')'), "{line}");
/// ```
pub fn version_line() -> String {
    format!("greenlight {} ({} {})", env!("CARGO_PKG_VERSION"), env!("GREENLIGHT_GIT_SHA"), env!("GREENLIGHT_BUILD_TARGET"))
}

struct Args {
    root: PathBuf,
    config: Option<PathBuf>,
    detekt_config: Option<PathBuf>,
    all_rules: bool,
    no_default_config: bool,
    include: Vec<String>,
    exclude: Vec<String>,
    baseline: Option<PathBuf>,
    no_baseline: bool,
    strict: bool,
    import: Vec<String>,
    only: Vec<String>,
    only_sets: Vec<String>,
    min_sdk: Option<u32>,
    target_sdk: Option<u32>,
    compile_sdk: Option<u32>,
    sdk_home: Option<PathBuf>,
    lint_config: Option<PathBuf>,
    rule_packs: Vec<PathBuf>,
    plugins: Vec<PathBuf>,
    import_lint: Vec<PathBuf>,
    import_detekt: Vec<PathBuf>,
    import_ktlint: Vec<PathBuf>,
    require_imports: bool,
    format: Format,
    /// `--format` was given: then GITHUB_ACTIONS does not switch text to github annotations.
    format_given: bool,
    output: Option<PathBuf>,
    threads: usize,
    classpath: Vec<PathBuf>,
    stats: bool,
    no_cache: bool,
    quiet: bool,
    detekt_reports: Vec<String>,
    lint_reports: Vec<String>,
    ktlint_reports: Vec<String>,
    ktlint: bool,
    lint_base: Option<String>,
    all: bool,
    examples: bool,
    /// `parity --custom`: compare only the rules that are not greenlight's own.
    custom: bool,
    unported: bool,
    /// `rules --maturity stable|beta`: filter rules by maturity tier.
    maturity: Option<String>,
    /// `dump --leaves`: print ktlint's leaves (white space and comments included) instead of the tree.
    leaves: bool,
    /// `dump --psi`: print the compiler's tree as ktlint walks it (every element and leaf).
    psi: bool,
    /// `fix --dry-run`: report files that would change without modifying them (exit 1 if any).
    dry_run: bool,
    /// `fix --lint`: apply lint's safe quick fixes instead of ktlint's formatting.
    lint_fix: bool,
    /// `fix --greenlight`: apply the safe fixes of greenlight's own rules instead.
    own_fix: bool,
    /// `--exit-zero`: findings do not fail the run (exit 1 becomes 0; errors still exit 2).
    exit_zero: bool,
    /// `--no-types`: the rules that need types are off, and the libraries are never read.
    no_types: bool,
    /// `--detekt-type-resolution full|auto|off`: overrides `[detekt] type-resolution`.
    detekt_type_resolution: Option<crate::config::DetektTypeResolution>,
    /// `--require-model`: a missing or out-of-date `.greenlight/model` is an error.
    require_model: bool,
    /// `--libraries DIR`: the library bundle the model's libraries are read from.
    libraries: Option<PathBuf>,
    /// `--variant NAME` / `--build-type NAME`: active Android variant / build type.
    variant: Option<String>,
    build_type: Option<String>,
    /// `--stale-model`: what an out-of-date `.greenlight/model` does.
    stale_model: Option<crate::config::StaleModel>,
    /// `baseline --prune`: drop only stale entries whose findings are gone, without adding new ones.
    prune: bool,
    /// `baseline --update`: refresh entries only for targeted paths/files, keeping other files untouched.
    update: bool,
    /// `--imported-only`: report, gate and write only the findings taken from reports.
    imported_only: bool,
    /// `rules --json`, `explain --json`, `parity --json`: print JSON.
    json: bool,
    /// `init --force`: replace an existing `greenlight.toml`.
    force: bool,
    /// `--root DIR`: the root of a targeted `check` / `fix` / `parity` / `baseline`, every path given then a target.
    explicit_root: Option<PathBuf>,
    /// `--changed-since`, `--staged`, `--files-from`.
    sources: crate::targets::Sources,
    /// `--app-modules`: scope lint findings to these app modules and their transitive dependencies.
    app_modules: Vec<String>,
    /// `--rule-sources DIR`: detekt rule modules to read from source, as `[detekt] rule-sources`.
    rule_sources: Vec<String>,
    /// `rules --sources`: the inventory of the rule sources.
    sources_inventory: bool,
    /// `rules --sources --not-running`: only the rules the detekt run is still needed for.
    not_running: bool,
    /// `rules --sources --format detekt-yml`: the hand-off configuration.
    detekt_yml: bool,
    /// `rules --source-subset`: the allow-list source rules are admitted against.
    source_subset: bool,
    /// `rules --lint-handoff`: the lint issues greenlight checks, as a skip list for Gradle lint.
    lint_handoff: bool,
    /// `rules --lint-handoff --format ...`: `init-script`, `gradle-kts`, `ids` (or `lint-xml`, refused).
    handoff_format: Option<String>,
    /// `rules --lint-handoff --keep-typed` / `--include-typed`, `--keep ID,...`: whether typed
    /// checks stay with lint (the safe default) or are handed off too.
    keep_typed: bool,
    include_typed: bool,
    keep: Vec<String>,
    /// `rules --lint-handoff --lint-version X.Y[.Z]`: the lint the list is for.
    lint_version: Option<String>,
    /// `dump --psi-members`: the PSI view's member dump (`tests/rulesrc/members`).
    psi_members: bool,
    /// `dump --psi-members --api 1`: detekt 1.x's compiler (default 2).
    psi_api: Option<String>,
    rest: Vec<String>,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        root: PathBuf::from("."),
        config: None,
        detekt_config: None,
        all_rules: false,
        no_default_config: false,
        include: Vec::new(),
        exclude: Vec::new(),
        baseline: None,
        no_baseline: false,
        strict: false,
        import: Vec::new(),
        only: Vec::new(),
        only_sets: Vec::new(),
        min_sdk: None,
        target_sdk: None,
        compile_sdk: None,
        sdk_home: None,
        lint_config: None,
        rule_packs: Vec::new(),
        plugins: Vec::new(),
        import_lint: Vec::new(),
        import_detekt: Vec::new(),
        import_ktlint: Vec::new(),
        require_imports: false,
        format: Format::Text,
        format_given: false,
        output: None,
        threads: 0,
        classpath: Vec::new(),
        stats: false,
        no_cache: false,
        quiet: false,
        detekt_reports: Vec::new(),
        lint_reports: Vec::new(),
        ktlint_reports: Vec::new(),
        ktlint: false,
        lint_base: None,
        all: false,
        examples: false,
        custom: false,
        unported: false,
        maturity: None,
        leaves: false,
        psi: false,
        dry_run: false,
        lint_fix: false,
        own_fix: false,
        exit_zero: false,
        no_types: false,
        detekt_type_resolution: None,
        require_model: false,
        libraries: None,
        variant: None,
        build_type: None,
        stale_model: None,
        prune: false,
        update: false,
        imported_only: false,
        json: false,
        force: false,
        explicit_root: None,
        sources: Default::default(),
        app_modules: Vec::new(),
        rule_sources: Vec::new(),
        sources_inventory: false,
        not_running: false,
        detekt_yml: false,
        source_subset: false,
        lint_handoff: false,
        handoff_format: None,
        keep_typed: false,
        include_typed: false,
        keep: Vec::new(),
        lint_version: None,
        psi_members: false,
        psi_api: None,
        rest: Vec::new(),
    };
    let mut i = 0;
    let mut root_set = false;
    while i < args.len() {
        let arg = args[i].as_str();
        let mut value = || -> Result<String, String> {
            i += 1;
            args.get(i).cloned().ok_or_else(|| format!("{arg} needs a value"))
        };
        match arg {
            "--config" => a.config = Some(PathBuf::from(value()?)),
            "--detekt-config" => a.detekt_config = Some(PathBuf::from(value()?)),
            "--all-rules" => a.all_rules = true,
            "--no-default-config" => a.no_default_config = true,
            "--include" => a.include.extend(split_globs(&value()?)),
            "--exclude" => a.exclude.extend(split_globs(&value()?)),
            "--baseline" => a.baseline = Some(PathBuf::from(value()?)),
            "--no-baseline" => a.no_baseline = true,
            "--strict" => a.strict = true,
            "--import" => a.import.extend(split_globs(&value()?)),
            "--only" => a.only = value()?.split(',').map(|s| s.trim().to_string()).collect(),
            "--only-set" => a.only_sets.extend(value()?.split(',').map(|s| s.trim().to_string())),
            "--min-sdk" => a.min_sdk = Some(value()?.parse().map_err(|_| "--min-sdk needs a number".to_string())?),
            "--target-sdk" => a.target_sdk = Some(value()?.parse().map_err(|_| "--target-sdk needs a number".to_string())?),
            "--compile-sdk" => a.compile_sdk = Some(value()?.parse().map_err(|_| "--compile-sdk needs a number".to_string())?),
            "--sdk-home" => a.sdk_home = Some(PathBuf::from(value()?)),
            "--lint-config" => a.lint_config = Some(PathBuf::from(value()?)),
            "--app-modules" => a.app_modules.extend(value()?.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty())),
            "--rules" => a.rule_packs.push(PathBuf::from(value()?)),
            "--plugin" => a.plugins.push(PathBuf::from(value()?)),
            "--import-lint" => a.import_lint.push(PathBuf::from(value()?)),
            "--import-detekt" => a.import_detekt.push(PathBuf::from(value()?)),
            "--import-ktlint" => a.import_ktlint.push(PathBuf::from(value()?)),
            "--format" => {
                let v = value()?;
                if v == "detekt-yml" {
                    // `rules --sources --not-running --format detekt-yml`: not a report format.
                    a.detekt_yml = true;
                } else if matches!(v.as_str(), "init-script" | "gradle-kts" | "ids" | "lint-xml") {
                    // `rules --lint-handoff --format ...`.
                    a.handoff_format = Some(v);
                } else {
                    a.format = Format::parse(&v).ok_or_else(|| format!("unknown format `{v}`"))?;
                    a.format_given = true;
                }
            }
            "--rule-sources" => a.rule_sources.extend(split_globs(&value()?)),
            "--sources" => a.sources_inventory = true,
            "--not-running" => a.not_running = true,
            "--source-subset" => a.source_subset = true,
            "--lint-handoff" => a.lint_handoff = true,
            "--keep-typed" => a.keep_typed = true,
            "--include-typed" => a.include_typed = true,
            "--keep" => a.keep.extend(value()?.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty())),
            "--lint-version" => a.lint_version = Some(value()?),
            "--psi-members" => a.psi_members = true,
            "--api" => a.psi_api = Some(value()?),
            "--output" => a.output = Some(PathBuf::from(value()?)),
            "--threads" => a.threads = value()?.parse().map_err(|_| "--threads needs a number".to_string())?,
            "--classpath" => a.classpath.push(PathBuf::from(value()?)),
            "--stats" => a.stats = true,
            "--no-cache" => a.no_cache = true,
            "--quiet" => a.quiet = true,
            "--detekt-report" => a.detekt_reports.push(value()?),
            "--lint-report" => a.lint_reports.push(value()?),
            "--ktlint-report" => a.ktlint_reports.push(value()?),
            "--ktlint" => a.ktlint = true,
            "--lint-base" => a.lint_base = Some(value()?),
            "--all" => a.all = true,
            "--unported" => a.unported = true,
            "--maturity" => {
                let v = value()?;
                if !matches!(v.as_str(), "stable" | "beta") {
                    return Err(format!("--maturity takes stable or beta, not `{v}`"));
                }
                a.maturity = Some(v);
            }
            "--leaves" => a.leaves = true,
            "--psi" => a.psi = true,
            "--dry-run" => a.dry_run = true,
            "--lint" => a.lint_fix = true,
            "--greenlight" => a.own_fix = true,
            "--examples" => a.examples = true,
            "--custom" => a.custom = true,
            "--exit-zero" => a.exit_zero = true,
            "--no-types" => a.no_types = true,
            "--detekt-type-resolution" => {
                let v = value()?;
                let mode = match v.as_str() {
                    "full" | "true" => crate::config::DetektTypeResolution::Full,
                    "auto" => crate::config::DetektTypeResolution::Auto,
                    "off" | "false" => crate::config::DetektTypeResolution::Off,
                    _ => return Err(format!("--detekt-type-resolution takes full, auto or off, not `{v}`")),
                };
                a.detekt_type_resolution = Some(mode);
            }
            "--require-model" => a.require_model = true,
            "--libraries" => {
                let p = PathBuf::from(value()?);
                a.libraries = Some(if p.is_absolute() { p } else { std::env::current_dir().map(|d| d.join(&p)).unwrap_or(p) });
            }
            "--variant" => a.variant = Some(value()?),
            "--build-type" => a.build_type = Some(value()?),
            "--stale-model" => {
                let v = value()?;
                a.stale_model = Some(crate::config::StaleModel::parse(&v).ok_or_else(|| format!("--stale-model takes hold, drop or fail, not `{v}`"))?);
            }
            "--prune" => a.prune = true,
            "--update" => a.update = true,
            "--imported-only" => a.imported_only = true,
            "--require-imports" => a.require_imports = true,
            "--json" => a.json = true,
            "--force" => a.force = true,
            "--root" => a.explicit_root = Some(PathBuf::from(value()?)),
            "--changed-since" => a.sources.changed_since = Some(value()?),
            "--no-untracked" => a.sources.no_untracked = true,
            "--staged" => a.sources.staged = true,
            "--files-from" => a.sources.files_from = Some(value()?),
            _ if arg.starts_with("--") => return Err(format!("unknown option `{arg}`")),
            _ => {
                if !root_set {
                    a.root = PathBuf::from(arg);
                    root_set = true;
                }
                a.rest.push(arg.to_string());
            }
        }
        i += 1;
    }
    if (a.detekt_yml || a.not_running) && !a.sources_inventory {
        return Err("--not-running and --format detekt-yml go with `greenlight rules --sources`".into());
    }
    if (a.handoff_format.is_some() || a.keep_typed || a.include_typed || !a.keep.is_empty() || a.lint_version.is_some()) && !a.lint_handoff {
        return Err("--keep-typed, --include-typed, --keep, --lint-version and --format init-script|gradle-kts|ids go with `greenlight rules --lint-handoff`".into());
    }
    if a.keep_typed && a.include_typed {
        return Err("--keep-typed and --include-typed contradict each other".into());
    }
    Ok(a)
}

/// The directory a user's programs keep what they can work out again in, and ours in it.
fn default_cache_dir() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Caches")
    } else if cfg!(windows) {
        var("LOCALAPPDATA")?
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|h| h.join(".cache")))?
    };
    Some(base.join("greenlight"))
}

/// `--stats`: the time `build_config` spent loading plugins and rule packs.
static PACKS_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// `--stats`: the parts of the time before the run, in microseconds.
#[derive(Default, Clone, Copy)]
struct SetupParts {
    config: u64,
    packs: u64,
    model_read: u64,
    engine_new: u64,
    model_apply: u64,
}

fn build_config(a: &Args, root: &Path) -> Result<Config, String> {
    let root = crate::paths::canonical(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let toml = a.config.clone().or_else(|| {
        // `dittomark.toml`: the file's name before the project was renamed, still read.
        ["greenlight.toml", "dittomark.toml"].iter().map(|n| root.join(n)).find(|p| p.exists())
    });
    let mut cfg = match toml {
        Some(p) => Config::load(root, &p)?,
        None => Config::new(root),
    };
    if let Some(p) = &a.detekt_config {
        // Several files, separated by `,` or `;` as detekt's `--config` takes them.
        let paths: Vec<PathBuf> = p.to_string_lossy().split([',', ';']).map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from).collect();
        cfg.load_detekt_configs(&paths)?;
    }
    if a.all_rules {
        cfg.detekt_all_rules = true;
    }
    if a.ktlint || !a.ktlint_reports.is_empty() {
        cfg.ktlint_enabled = true;
    }
    if let Some(p) = &a.lint_config {
        cfg.load_lint_xml(p)?;
    }
    if a.no_default_config {
        cfg.detekt_defaults = false;
    }
    cfg.include.extend(a.include.iter().cloned());
    cfg.exclude.extend(a.exclude.iter().cloned());
    if let Some(b) = &a.baseline {
        cfg.baseline = Some(b.clone());
    }
    if a.no_baseline {
        cfg.baseline = None;
    }
    if !a.only.is_empty() {
        cfg.only = a.only.clone();
    }
    cfg.only_sets.extend(a.only_sets.iter().cloned());
    if let Some(m) = a.min_sdk {
        cfg.min_sdk = m;
        cfg.min_sdk_known = true;
    }
    if let Some(t) = a.target_sdk {
        cfg.target_sdk = Some(t);
    }
    if let Some(c) = a.compile_sdk { cfg.compile_sdk = Some(c); }
    if let Some(s) = &a.sdk_home { cfg.sdk_home = Some(s.clone()); }
    if !a.app_modules.is_empty() {
        cfg.lint_app_modules = a.app_modules.clone();
    }
    for p in &a.classpath {
        cfg.read_classpath_file(p);
    }
    // Where what is read from the libraries is kept: the command line's word first, then the
    // environment's, then the configuration file's, then the user's cache directory.
    if a.no_cache {
        cfg.lib_cache = None;
    } else if let Some(dir) = std::env::var_os("GREENLIGHT_CACHE_DIR") {
        cfg.lib_cache = (!dir.is_empty()).then(|| PathBuf::from(dir));
    } else if !cfg.lib_cache_set {
        cfg.lib_cache = default_cache_dir();
    }
    if a.threads > 0 {
        cfg.threads = a.threads;
    }
    // The command line's word on types over the configuration file's.
    if a.no_types && a.require_model {
        return Err("--no-types and --require-model contradict each other: without types the model is not read".into());
    }
    if a.no_types {
        // Over `[types] require-model = true` too: a quick local run of a strict project.
        cfg.types_enabled = false;
        cfg.require_model = false;
        // Without an explicit `[detekt] type-resolution` or `--detekt-type-resolution`, match
        // plain `./gradlew detekt` by skipping detekt's type-resolution-only rules too.
        if a.detekt_type_resolution.is_none() && !cfg.detekt_type_resolution_set {
            cfg.detekt_type_resolution = crate::config::DetektTypeResolution::Off;
        }
    }
    if let Some(mode) = a.detekt_type_resolution {
        cfg.detekt_type_resolution = mode;
        cfg.detekt_type_resolution_set = true;
    }
    if a.require_model {
        cfg.require_model = true;
    }
    if let Some(dir) = &a.libraries {
        cfg.libraries = Some(dir.clone());
    }
    if let Some(v) = &a.variant {
        cfg.variant = Some(v.clone());
    }
    if let Some(bt) = &a.build_type {
        cfg.build_type = Some(bt.clone());
    }
    if let Some(policy) = a.stale_model {
        cfg.stale_model = policy;
    }
    if cfg.require_model && !cfg.types_enabled {
        return Err("require-model with types turned off ([types] enabled = false): without types the model is not read".into());
    }
    cfg.rule_sources.extend(a.rule_sources.iter().cloned());
    cfg.rule_packs.extend(a.rule_packs.iter().cloned());
    cfg.plugins.extend(a.plugins.iter().cloned());
    let t_packs = Instant::now();
    for p in &cfg.plugins {
        crate::plugin::load(p)?;
    }
    for p in &cfg.rule_packs {
        crate::custom::load(p)?;
    }
    PACKS_US.store(t_packs.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
    cfg.require_imports |= a.require_imports;
    // The flags' paths are the current directory's; a glob among them is expanded there.
    for (flags, into, flag) in [(&a.import_lint, &mut cfg.import_lint, "--import-lint"), (&a.import_detekt, &mut cfg.import_detekt, "--import-detekt"), (&a.import_ktlint, &mut cfg.import_ktlint, "--import-ktlint")] {
        for p in flags {
            let text = p.to_string_lossy();
            if !crate::glob::is_glob(&text) {
                into.push(p.clone());
                continue;
            }
            let found = crate::glob::expand(&text);
            if found.is_empty() && cfg.require_imports {
                return Err(format!("{flag} {text}: the glob matches no report (--require-imports)"));
            }
            into.extend(found);
        }
    }
    Ok(cfg)
}

thread_local! {
    static CAPTURE_OUT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    static CAPTURE_ERR: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

fn capture_err(text: &str) -> bool {
    CAPTURE_ERR.with(|cell| {
        if let Some(buf) = cell.borrow_mut().as_mut() {
            if !buf.is_empty() && !buf.ends_with('\n') {
                buf.push('\n');
            }
            buf.push_str(text);
            true
        } else {
            false
        }
    })
}

fn write_stderr_line(text: &str) {
    if !capture_err(text) {
        eprintln!("{text}");
    }
}

fn write_stdout(text: &str) -> Result<(), String> {
    let captured = CAPTURE_OUT.with(|cell| {
        if let Some(buf) = cell.borrow_mut().as_mut() {
            buf.push_str(text);
            true
        } else {
            false
        }
    });
    if captured {
        return Ok(());
    }
    let out = std::io::stdout();
    let mut lock = out.lock();
    lock.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

fn emit(a: &Args, text: &str) -> Result<(), String> {
    match &a.output {
        Some(p) => std::fs::write(p, text).map_err(|e| format!("{}: {e}", p.display())),
        None => write_stdout(text),
    }
}

/// Split a comma-separated list of globs, leaving the commas of `{a,b}` alone.
fn split_globs(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut cur = String::new();
    for c in s.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                if !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                }
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn print_stats(run: &Run, engine: &Engine, setup: std::time::Duration, total: std::time::Duration, parts: SetupParts) {
    let s = run.stats;
    eprintln!(
        "greenlight: {} Kotlin + {} XML + {} Gradle files, {} lines, {:.1} MB in {:.1} ms (setup {:.1} ms); {} rules on; {} findings",
        s.kotlin_files,
        s.xml_files,
        s.gradle_files,
        s.lines,
        s.bytes as f64 / 1e6,
        total.as_secs_f64() * 1e3,
        setup.as_secs_f64() * 1e3,
        engine.states.iter().filter(|st| st.active).count(),
        run.findings.len(),
    );
    {
        let ms = |us: u64| us as f64 / 1e3;
        eprintln!(
            "greenlight: setup: config and YAML {:.1} ms, plugins and rule packs {:.1} ms, model read {:.1} ms, Engine::new {:.1} ms, model and classpath {:.1} ms",
            ms(parts.config),
            ms(parts.packs),
            ms(parts.model_read),
            ms(parts.engine_new),
            ms(parts.model_apply),
        );
    }
    if !engine.cfg.types_enabled {
        eprintln!("greenlight: type rules: off (--no-types or [types] enabled = false): no second pass, no libraries read");
        if engine.cfg.detekt_type_resolution == crate::config::DetektTypeResolution::Full {
            let extra: usize = engine
                .metas
                .iter()
                .zip(&engine.states)
                .filter(|(m, st)| st.active && m.origin == Origin::Detekt && engine.cfg.detekt_version.runs_only_with_types(m.id))
                .count();
            if extra > 0 {
                eprintln!(
                    "greenlight: note: {extra} detekt {} marked type-resolution-only still ran syntactically (pass --detekt-type-resolution off or set [detekt] type-resolution = \"off\" to match plain `./gradlew detekt`)",
                    if extra == 1 { "rule" } else { "rules" },
                );
            }
        }
    }
    if s.java_files > 0 {
        eprintln!(
            "greenlight: skipped {} .java {} (Java sources are not parsed)",
            s.java_files,
            if s.java_files == 1 { "file" } else { "files" },
        );
    }
    if engine.cfg.lint_enabled {
        let mut unported: usize = crate::rules::lint::unported().len() + crate::rules::inventory::NOT_PORTED.len();
        if !engine.cfg.only.is_empty() {
            unported = crate::rules::lint::unported()
                .into_iter()
                .map(|(id, _)| id)
                .chain(crate::rules::inventory::NOT_PORTED.iter().map(|(_, id, _, _, _)| *id))
                .filter(|id| engine.cfg.only.iter().any(|o| o == id))
                .count();
        }
        if unported > 0 {
            eprintln!(
                "greenlight: note: {unported} unported Android lint {} not checked (run `greenlight rules --unported` to list)",
                if unported == 1 { "check is" } else { "checks are" },
            );
        }
    }
    if s.syntax_errors > 0 {
        eprintln!("greenlight: {} syntax errors in {} files (they are checked as far as they parse)", s.syntax_errors, s.files_with_syntax_errors);
    }
    if s.sem_files > 0 {
        let m = &s.sem;
        let pct = |a: u64, b: u64| if b == 0 { 100.0 } else { a as f64 * 100.0 / b as f64 };
        eprintln!(
            "greenlight: type rules: {} files again in {:.1} ms (declarations and libraries {:.1} ms); known: lambdas {:.1}% of {}, calls {:.1}% of {}, expression types {:.1}% of {}",
            s.sem_files,
            s.sem_pass_us as f64 / 1e3,
            s.sem_world_us as f64 / 1e3,
            pct(m.lambdas_known, m.lambdas),
            m.lambdas,
            pct(m.calls_known, m.calls),
            m.calls,
            pct(m.types_known, m.types),
            m.types,
        );
        eprintln!(
            "greenlight: type rules, summed over the threads: declarations {:.1} ms, parsing {:.1} ms, rules and resolver {:.1} ms, of which libraries {:.1} ms ({} classes, {} packages, {:.1} MB inflated)",
            s.sem_stub_us as f64 / 1e3,
            s.sem_parse_us as f64 / 1e3,
            s.sem_rules_us as f64 / 1e3,
            s.lib_us as f64 / 1e3,
            s.lib_classes,
            s.lib_packages,
            s.lib_inflated as f64 / 1e6,
        );
        if s.lib_kept > 0 || s.lib_saved {
            let mode = match s.lib_cache_hit {
                crate::classpath::CacheHit::Local => format!("cache hit (local, {:.1} ms)", s.lib_open_us as f64 / 1e3),
                crate::classpath::CacheHit::Relocated => format!("cache hit (relocated, {} hashed in {:.1} ms)", s.lib_hashed, s.lib_open_us as f64 / 1e3),
                crate::classpath::CacheHit::Miss => format!("cache miss ({} hashed in {:.1} ms)", s.lib_hashed, s.lib_open_us as f64 / 1e3),
            };
            eprintln!(
                "greenlight: libraries: {} questions answered from the {} answers an earlier run kept; {}; archives {}{}",
                s.lib_cached,
                s.lib_kept,
                mode,
                if s.lib_opened { "opened" } else { "not opened" },
                if s.lib_saved { format!("; kept for the next run in {:.1} ms", s.lib_save_us as f64 / 1e3) } else { String::new() },
            );
        }
        let names = ["library", "lambda", "receiver", "supertype", "import", "overload", "unsupported", "unresolved"];
        let parts: Vec<String> = names.iter().zip(m.unknown.iter()).filter(|(_, n)| **n > 0).map(|(w, n)| format!("{w} {n}")).collect();
        if !parts.is_empty() {
            eprintln!("greenlight: unknown answers by cause: {}", parts.join(", "));
        }
    }
    print_timings(&engine.timings(), engine, s.sem_world_us + s.sem_pass_us);
}

/// `--stats`: where the time went, pass by pass, and the rules that took most of it.
fn print_timings(t: &crate::engine::Timings, engine: &Engine, second_us: u64) {
    if t.rule_us.is_empty() {
        return;
    }
    let ms = |us: u64| us as f64 / 1e3;
    let mut parts = vec![format!("pass one {:.1} ms", ms(t.pass_one_us))];
    if second_us > 0 {
        parts.push(format!("second pass {:.1} ms", ms(second_us)));
    }
    if t.conclude_us > 0 {
        parts.push(format!("conclude {:.1} ms (second pass included)", ms(t.conclude_us)));
    }
    if t.project_us > 0 {
        parts.push(format!("project checks {:.1} ms", ms(t.project_us)));
    }
    if t.classpath_open_us > 0 {
        parts.push(format!("classpath and library cache open {:.1} ms", ms(t.classpath_open_us)));
    }
    for (include, us) in &t.sets {
        parts.push(format!("[[detekt.sets]] {include}: {:.1} ms", ms(*us)));
    }
    eprintln!("greenlight: time: {}", parts.join(", "));
    let mut checks: Vec<(usize, u64)> = t.check_us.iter().copied().filter(|&(_, us)| us >= 1000).collect();
    checks.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    if !checks.is_empty() {
        let top: Vec<String> = checks.iter().take(10).map(|&(r, us)| format!("{} {:.1} ms", engine.timed_rule_name(r), ms(us))).collect();
        eprintln!("greenlight: slowest project checks: {}", top.join(", "));
    }
    let mut rules: Vec<(usize, u64)> = t.rule_us.iter().copied().enumerate().filter(|&(_, us)| us >= 1000).collect();
    rules.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    if !rules.is_empty() {
        let top: Vec<String> = rules.iter().take(15).map(|&(r, us)| format!("{} {:.1} ms", engine.timed_rule_name(r), ms(us))).collect();
        eprintln!("greenlight: slowest rules (their second-pass and project parts, summed over the threads): {}", top.join(", "));
    }
}

/// An empty report, in the format asked for, for a targeted run with no file to check.
fn nothing_to_check(a: &Args) -> Result<i32, String> {
    let run = Run { files: Vec::new(), findings: Vec::new(), stats: Default::default(), metas: Vec::new(), severities: Vec::new(), lint_held: Vec::new(), fixes: Vec::new() };
    emit(a, &report::render(&run, None, report_format(a)))?;
    if !a.quiet {
        eprintln!("greenlight: no files to check");
    }
    Ok(0)
}

fn report_format(a: &Args) -> Format {
    if !a.format_given && a.output.is_none() && std::env::var_os("GITHUB_ACTIONS").is_some() {
        Format::Github
    } else {
        a.format
    }
}

fn cmd_check(a: &Args, write_baseline: bool) -> Result<i32, String> {
    let t0 = Instant::now();
    if write_baseline {
        if a.prune && a.update {
            return Err("baseline: --prune and --update cannot be used together".into());
        }
        if (a.prune || a.update) && !a.import.is_empty() {
            return Err("baseline: --import cannot be combined with --prune or --update".into());
        }
        if a.imported_only && (a.prune || a.update || !a.import.is_empty()) {
            return Err("baseline: --imported-only cannot be combined with --prune, --update or --import".into());
        }
    }
    let scope = if write_baseline && !a.prune && !a.update {
        // A full baseline is the whole project's: one written from some files would drop the others'.
        if a.rest.len() > 1 || a.explicit_root.is_some() || a.sources.any() || a.rest.first().is_some_and(|p| !Path::new(p).is_dir()) {
            return Err("baseline takes the whole project: give at most a ROOT directory, no files, --root, --changed-since, --staged or --files-from (or pass --update / --prune)".into());
        }
        crate::targets::Scope { root: a.root.clone(), targets: None }
    } else {
        crate::targets::resolve(a.explicit_root.as_deref(), &a.rest, &a.sources)?
    };
    // Targeting the whole root is no targeting.
    let targets = scope.targets.filter(|t| !t.everything());
    if targets.as_ref().is_some_and(|t| t.is_empty()) {
        if write_baseline {
            if !a.quiet {
                eprintln!("greenlight: no targeted files; baseline unchanged");
            }
            return Ok(0);
        }
        return nothing_to_check(a);
    }
    let mut cfg = build_config(a, &scope.root)?;
    let t_cfg = Instant::now();
    // The reports as named: a flag's glob that matches nothing is skipped below, as a missing file is.
    let named = !a.import_lint.is_empty() || !a.import_detekt.is_empty() || !a.import_ktlint.is_empty();
    if a.imported_only && !named && cfg.import_detekt.is_empty() && cfg.import_lint.is_empty() && cfg.import_ktlint.is_empty() {
        return Err("--imported-only needs a report to take findings from: pass --import-lint, --import-detekt or --import-ktlint, or name them in [import]".into());
    }
    cfg.targets = targets.clone().map(std::sync::Arc::new);
    cfg.last_run = std::env::var_os("GREENLIGHT_SEM_REPEAT").is_none();
    if write_baseline && crate::baseline_import::has_ktlint_baseline(&a.import, &cfg.root) {
        cfg.ktlint_enabled = true;
    }
    let baseline_path = cfg.baseline.clone();
    // When `.greenlight/model` is on disk, read it before `Engine::new` so Gradle lint options,
    // custom source sets, vectorDrawable flags, detekt configs and the classpath apply when the
    // checks are configured (the warnings about the libraries wait for `engine.needs_types()`).
    // A model older than the build files stops the run here, or is kept for the modules it is
    // still good for (`[model] stale`).
    let model_read = crate::model::attach_for_run(&mut cfg);
    let model_incomplete = cfg.model_incomplete.clone();
    let t_model = Instant::now();
    let mut engine = Engine::new(cfg);
    let t_engine = Instant::now();
    if !engine.config_errors.is_empty() {
        // detekt fails the run on an invalid configuration, before analysing anything.
        for e in &engine.config_errors {
            eprintln!("greenlight: invalid configuration: {e}");
        }
        return Ok(2);
    }
    let judges = engine.judges_from_model();
    crate::model::settle(&mut engine.cfg, judges)?;
    if engine.needs_types() {
        engine.cfg.warnings.extend(model_read.types_warnings());
    }
    // `require-rule-sources = true`: an active source rule that does not run fails the run.
    if let Some(e) = engine.rule_sources.as_ref().and_then(|s| s.strict_failure(&engine.cfg)) {
        return Err(e);
    }
    if engine.cfg.require_model && engine.cfg.model.is_none() {
        // A model that is absent, unreadable or older than the build files is never attached.
        return Err(format!("--require-model: {}", crate::model::problem(&engine.cfg.root)));
    }
    if (engine.cfg.variant.is_some() || engine.cfg.build_type.is_some()) && engine.cfg.model.is_none() {
        engine.cfg.warnings.push("--variant / --build-type has no effect without `.greenlight/model` (run `greenlight model` first)".into());
    }
    if !engine.cfg.types_enabled && engine.cfg.detekt_type_resolution == crate::config::DetektTypeResolution::Full && !a.quiet && !a.stats {
        let extra: usize = engine
            .metas
            .iter()
            .zip(&engine.states)
            .filter(|(m, st)| st.active && m.origin == Origin::Detekt && engine.cfg.detekt_version.runs_only_with_types(m.id))
            .count();
        if extra > 0 {
            engine.cfg.warnings.push(format!(
                "{extra} detekt {} marked type-resolution-only still ran syntactically (pass --detekt-type-resolution off or set [detekt] type-resolution = \"off\" to match plain `./gradlew detekt`)",
                if extra == 1 { "rule" } else { "rules" },
            ));
        }
    }
    if let (true, Some(why)) = (engine.cfg.require_model, &model_incomplete) {
        return Err(format!("--require-model: {why}"));
    }
    engine.time_rules(a.stats);
    let t1 = Instant::now();
    let mut run = engine.run();
    let t2 = Instant::now();
    if a.stats {
        let packs = PACKS_US.load(std::sync::atomic::Ordering::Relaxed);
        let us = |d: std::time::Duration| d.as_micros() as u64;
        let parts = SetupParts {
            config: us(t_cfg - t0).saturating_sub(packs),
            packs,
            model_read: us(t_model - t_cfg),
            engine_new: us(t_engine - t_model),
            model_apply: us(t1 - t_engine),
        };
        print_stats(&run, &engine, t1 - t0, t2 - t0, parts);
        if let Some(t) = &targets {
            let n = run.files.iter().filter(|f| t.contains(&f.rel)).count();
            if engine.narrows() {
                eprintln!("greenlight: targeted: {n} files checked, and only they (no rule on looks across files)");
            } else {
                eprintln!("greenlight: targeted: findings of {n} of the {} files reported (the whole project analysed: rules on look across files)", run.files.len());
            }
        }
    }
    for w in &engine.cfg.warnings {
        eprintln!("greenlight: warning: {w}");
    }
    // Source rules that stopped during the run (their findings are already dropped).
    for w in engine.cfg.rulesrc_session.warnings() {
        eprintln!("greenlight: warning: {w}");
    }
    // Typed source rules that reported nothing where a type could not be told for certain, and
    // files with syntax errors no source rule ran on.
    if !a.quiet {
        for n in engine.cfg.rulesrc_session.notes() {
            eprintln!("greenlight: note: {n}");
        }
    }
    // `require-rule-sources = true`: a rule that stopped on a file is a rule that did not run.
    if engine.cfg.require_rule_sources && engine.cfg.rulesrc_session.any_stopped() {
        return Err("require-rule-sources: a source rule stopped during the run (see the warnings above)".to_string());
    }
    if !a.quiet {
        for n in engine.notes.lock().unwrap().iter() {
            eprintln!("greenlight: note: {n}");
        }
        // The paths named on the command line that no run looks at, once for each directory. Not
        // those in a hidden one (a pre-commit hook passes what was committed, `.idea/` too), nor
        // those that git or a list names.
        if let Some(t) = targets.as_ref().filter(|_| !a.sources.any()) {
            let mut unread: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
            for (rel, dir) in t.dirs().iter().map(|d| (d, true)).chain(t.files().iter().map(|f| (f, false))) {
                if let Some(skipped) = engine.skipped.first_in(&engine.cfg.root, rel, dir) {
                    unread.entry(skipped).or_default().push(rel);
                }
            }
            for (dir, paths) in unread.iter().filter(|(dir, _)| !dir.rsplit('/').next().unwrap().starts_with('.')) {
                let more = if paths.len() > 1 { format!(" (and {} more)", paths.len() - 1) } else { String::new() };
                eprintln!("greenlight: note: {}{more} not checked: greenlight takes {dir} for dependencies or build output and reads nothing in it", paths[0]);
            }
        }
    }
    // The deep tier: findings the real tools made elsewhere join the same baseline and gate.
    let native = |id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
    let root = engine.cfg.root.clone();
    // The tools a report was read of: the baseline's entries imported from another tool's report
    // are held, neither matched nor gone, and a rewrite carries them.
    let mut read: Vec<Origin> = Vec::new();
    let mut seen: std::collections::HashSet<(u8, String, String, u32, u32, String)> = std::collections::HashSet::new();
    for (paths, origin) in [(&engine.cfg.import_detekt, Origin::Detekt), (&engine.cfg.import_lint, Origin::Lint), (&engine.cfg.import_ktlint, Origin::Ktlint)] {
        for p in paths.iter() {
            if !p.is_file() {
                if engine.cfg.require_imports {
                    return Err(format!("{}: the report does not exist (--require-imports)", p.display()));
                }
                continue;
            }
            let mut found = match origin {
                Origin::Detekt => oracle::read_detekt(p, &root)?,
                Origin::Lint => oracle::read_lint(p, &root, Some(""))?,
                Origin::Ktlint => oracle::read_ktlint(p, &root)?,
                Origin::Custom | Origin::Greenlight => continue,
            };
            // The same finding in two reports (a module's report named twice, a glob over
            // overlapping files) counts once; distinct findings of one place stay.
            found.retain(|e| seen.insert((origin as u8, e.rule.clone(), e.file.clone(), e.line, e.col, e.msg.clone())));
            if !read.contains(&origin) {
                read.push(origin);
            }
            let n = crate::import::merge(&mut run, &root, found, origin, &native);
            if !a.quiet {
                eprintln!("greenlight: {n} findings taken from {}", p.display());
            }
        }
    }
    // A lint error that does not fail the run (`abortOnError = false`), its own or an imported
    // report's, is reported as a warning.
    crate::lintopts::soften(&mut run, &engine.cfg);
    // A targeted run reports the targeted files' findings, and only theirs.
    if let Some(t) = &targets {
        let files = &run.files;
        run.findings.retain(|f| t.contains(&files[f.file as usize].rel));
    }
    let active = |o: Origin, id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| crate::rulesrc::run::origin_is(m, o) && m.id == id && st.active);
    // The rules `--no-types` turned off (the engine's answer, after configuration, per file: a
    // `[[detekt.sets]]` run answers for its own files): their baseline entries there are neither
    // matched nor gone.
    let typed_off = |file: &str, rule: &str| engine.types_off_for(file, rule);
    if write_baseline {
        let path = baseline_path.ok_or("no baseline file: pass --baseline FILE or set `baseline` in greenlight.toml")?;
        if a.imported_only {
            // Only the entries of the reports read are rewritten: greenlight's own stay as they are,
            // so rules that did not run (types off, a stale model) lose nothing.
            let mut b = if path.exists() { Baseline::load(&path)? } else { Baseline::default() };
            let n = b.rewrite_imported(&run, &read, &|f, r| !typed_off(f, r));
            b.save(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if !a.quiet {
                eprintln!("greenlight: wrote {n} imported findings to {} ({} entries in all)", path.display(), b.count + b.pending.len());
            }
            return Ok(0);
        }
        // Likewise the rules withheld where the model is out of date: a baseline written from this
        // run (other than by --prune, which keeps them) would drop their entries there.
        if !a.prune && engine.any_stale_held() && path.exists() {
            let targeted = |file: &str| targets.as_ref().is_none_or(|t| !a.update || t.contains(file));
            if Baseline::load(&path)?.holds_any(&|f, r| targeted(f) && engine.stale_held_for(f, r), &read) {
                return Err(format!(
                    "{}: holds findings of rules that are not judged in the modules {} is out of date for; run `greenlight model`, then write the baseline",
                    path.display(),
                    crate::model::MODEL_FILE
                ));
            }
        }
        // Likewise what typed source rules withheld (types greenlight cannot tell for certain): an
        // entry of such a rule in such a file that this run does not reproduce may be a finding it
        // withheld, which the rewritten baseline would drop. `--prune` keeps those entries and
        // `--import` only adds to the baseline.
        if !a.prune && a.import.is_empty() && engine.cfg.rulesrc_session.any_withheld() && path.exists() {
            let targeted = |file: &str| targets.as_ref().is_none_or(|t| !a.update || t.contains(file));
            if Baseline::load(&path)?.unmatched_any(&run, &|f, r| targeted(f) && engine.cfg.rulesrc_session.withheld_on(f, r)) {
                return Err(format!(
                    "{}: holds findings of typed source rules that this run does not reproduce, in files where greenlight withheld them (a type it cannot tell for certain; see the notes): writing it would drop them; run `greenlight baseline --prune`, which keeps them",
                    path.display()
                ));
            }
        }
        if a.prune {
            if !path.exists() {
                return Err(format!("{}: baseline file does not exist (cannot --prune)", path.display()));
            }
            let mut b = Baseline::load(&path)?;
            let targeted = |file: &str| targets.as_ref().is_none_or(|t| t.contains(file));
            let removed = b.prune(&run, &root, &active, &|file, rule| !typed_off(file, rule) && targeted(file), &read, targets.as_ref().map(|_| &targeted as &dyn Fn(&str) -> bool));
            b.save(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if !a.quiet {
                eprintln!("greenlight: pruned {removed} stale baseline entries ({} remaining) in {}", b.count + b.pending.len(), path.display());
            }
            return Ok(0);
        }
        if a.update {
            if let Some(t) = &targets {
                let mut b = if path.exists() { Baseline::load(&path)? } else { Baseline::default() };
                if engine.any_types_off() && b.holds_any(&|f, r| t.contains(f) && typed_off(f, r), &read) {
                    return Err(format!("{}: holds findings of rules that need types in targeted files, which are off (--no-types or [types] enabled = false); update the baseline with types on", path.display()));
                }
                let (written, total) = b.update_targeted(&run, &root, &active, &|f| t.contains(f), &read);
                b.save(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                if !a.quiet {
                    eprintln!("greenlight: updated {written} findings in targeted files ({total} total) in {}", path.display());
                }
                return Ok(0);
            }
        }
        if engine.any_types_off() && path.exists() && Baseline::load(&path)?.holds_any(&typed_off, &read) {
            // Writing it from this run would drop them.
            return Err(format!("{}: holds findings of rules that need types, which are off (--no-types or [types] enabled = false); write the baseline with types on", path.display()));
        }
        if !a.import.is_empty() {
            // What the run says of each rule, for the report's reasons.
            // A check that reads the libraries outside the second pass (`UseKtx`'s
            // `require-present`) needs them as much.
            let mut typed = engine.registry.typed();
            let mut at = engine.registry.kt.len();
            for c in &engine.registry.checks {
                let n = c.issues().len();
                if c.reads_classpath() {
                    typed[at..at + n].iter_mut().for_each(|t| *t = true);
                }
                at += n;
            }
            let no_libraries = engine.cfg.classpath.is_empty() && engine.cfg.model.is_none();
            let status = |o: Origin, id: &str| {
                use crate::baseline_import::RuleStatus;
                let Some(i) = engine.metas.iter().position(|m| crate::rulesrc::run::origin_is(m, o) && m.id == id) else { return RuleStatus::NotPorted };
                let typed = typed.get(i).copied().unwrap_or(false);
                if engine.states[i].active {
                    if typed && no_libraries {
                        RuleStatus::RunsWithoutTypes
                    } else {
                        RuleStatus::Runs
                    }
                } else if typed && engine.any_types_off() {
                    RuleStatus::TypesOff
                } else {
                    RuleStatus::Off
                }
            };
            let report = crate::baseline_import::import_with(&run, &root, &a.import, &path, &active, &status)?;
            emit(a, &report.text)?;
            return Ok(0);
        }
        let keep = Baseline::carried(&path, &active);
        // An unreadable baseline is overwritten, as it was before imported entries were carried.
        let old = Baseline::load(&path).ok();
        let (n, held) = Baseline::write_keeping(&run, &path, &keep, old.as_ref(), &read).map_err(|e| format!("{}: {e}", path.display()))?;
        if !a.quiet {
            if held > 0 {
                eprintln!("greenlight: wrote {} findings to {}, keeping {held} entries of reports this run did not read", n, path.display());
            } else {
                eprintln!("greenlight: wrote {} findings to {}", n, path.display());
            }
        }
        return Ok(0);
    }
    let (fresh, stale): (Vec<usize>, usize) = match &baseline_path {
        Some(p) if p.exists() => {
            let b = Baseline::load(p)?;
            // Entries of rules that did not run, or of files a targeted run does not report on, are
            // held: neither matched nor gone.
            let targeted = |file: &str| targets.as_ref().is_none_or(|t| t.contains(file));
            let judged = |file: &str, rule: &str| !typed_off(file, rule) && targeted(file);
            // `--imported-only`: matched as the full run matches, but greenlight's own entries are held.
            let (fresh, stale) = if a.imported_only { b.diff_imported(&run, &judged, &read) } else { b.diff_judging(&run, &judged, &read) };
            b.diff_pending_judging(&run, &root, &active, fresh, stale, targets.as_ref().map(|_| &targeted as &dyn Fn(&str) -> bool), !a.imported_only)
        }
        _ => ((0..run.findings.len()).collect(), 0),
    };
    // `--imported-only`: greenlight's own findings are neither reported nor gated.
    let imported = |i: &usize| crate::import::imported_from(run.metas[run.findings[*i].rule as usize]).is_some();
    let (fresh, total) = if a.imported_only { (fresh.into_iter().filter(imported).collect(), (0..run.findings.len()).filter(imported).count()) } else { (fresh, run.findings.len()) };
    emit(a, &report::render_with_root(&run, Some(&fresh), report_format(a), Some(&engine.cfg.root)))?;
    // An error fails the run, except one lint was told not to abort on (`abortOnError = false`).
    let errors = crate::lintopts::failing(&run, &engine.cfg, &fresh);
    if !a.quiet {
        let held = total - fresh.len();
        // A rewrite without the reports carries their entries: the hint names the flags.
        let drop = if a.imported_only {
            "`greenlight baseline --imported-only` with the same --import-* flags"
        } else if !a.import_lint.is_empty() || !a.import_detekt.is_empty() || !a.import_ktlint.is_empty() {
            "`greenlight baseline` with the same --import-* flags"
        } else {
            "`greenlight baseline`"
        };
        eprintln!(
            "greenlight: {} new finding{} ({} error{}), {} in the baseline{}",
            fresh.len(),
            if fresh.len() == 1 { "" } else { "s" },
            errors,
            if errors == 1 { "" } else { "s" },
            held,
            if stale > 0 { format!(", {stale} baseline entries no longer found (run {drop} to drop them)") } else { String::new() },
        );
    }
    if errors > 0 || (a.strict && stale > 0) {
        return Ok(1);
    }
    Ok(0)
}

fn origin_name(o: Origin) -> &'static str {
    match o {
        Origin::Detekt => "detekt",
        Origin::Lint => "lint",
        Origin::Custom => "custom",
        Origin::Ktlint => "ktlint",
        Origin::Greenlight => "greenlight",
    }
}

/// One rule as `rules` and `explain` describe it.
struct RuleInfo {
    meta: &'static crate::rules::RuleMeta,
    implemented: bool,
    /// Whether it needs names and types (the second pass), or reads the `--classpath` libraries
    /// outside it (`classpath_only`); `None` for a rule not implemented.
    typed: Option<bool>,
    /// It needs types only as it reads the `--classpath` libraries outside the second pass
    /// (`LintCheck::reads_classpath`): `--no-types` turns it off when a classpath is given.
    classpath_only: bool,
}

/// Every rule greenlight knows of: its own (implemented or not), then those a crate added
/// (`cli::run_with`), and those of the `--rules` packs and `--plugin` libraries.
fn rule_infos(a: &Args) -> Result<Vec<RuleInfo>, String> {
    let mut known = crate::rules::detekt::known();
    known.extend(crate::rules::lint::known());
    known.extend(crate::rules::ktlint::known());
    known.extend(crate::rules::own::known());
    let mut registry = crate::rules::Registry::all();
    for p in &a.rule_packs {
        let pack = crate::custom::load(p)?;
        registry.kt.extend(pack.kt);
        registry.checks.extend(pack.checks);
    }
    for p in &a.plugins {
        registry.checks.push(Box::new(crate::plugin::load(p)?));
    }
    let metas = registry.metas();
    // Whether a rule has a part in the second pass can depend on its options (ForbiddenMethodCall
    // has one only with methods to forbid): answered under the default configuration, as a run
    // (and `--no-types`, which turns such rules off) answers it under its own.
    let defaults = Config::new(PathBuf::from("."));
    let all_on = vec![true; metas.len()];
    let mut at = 0;
    for r in registry.kt.iter_mut() {
        r.configure(&defaults.rule_config(metas[at]));
        at += 1;
    }
    for c in registry.checks.iter_mut() {
        let n = c.issues().len();
        c.configure(&defaults.rule_config(metas[at]).with_issues(c.issues(), &all_on[at..at + n]));
        at += n;
    }
    let mut typed = registry.typed();
    // A check reading the `--classpath` libraries outside the second pass is off with --no-types
    // too (when there is a classpath to read).
    let mut classpath_only = vec![false; metas.len()];
    let mut at = registry.kt.len();
    for c in &registry.checks {
        let n = c.issues().len();
        if c.reads_classpath() {
            for i in at..at + n {
                classpath_only[i] = !typed[i];
                typed[i] = true;
            }
        }
        at += n;
    }
    for &m in &metas {
        if !known.iter().any(|(k, _)| k.id == m.id && k.set == m.set) {
            known.push((m, true));
        }
    }
    let same = |x: &crate::rules::RuleMeta, y: &crate::rules::RuleMeta| std::ptr::eq(x, y) || (x.id == y.id && x.set == y.set && x.origin == y.origin);
    Ok(known
        .into_iter()
        .map(|(meta, implemented)| {
            let at = if implemented { metas.iter().position(|m| same(m, meta)) } else { None };
            RuleInfo { meta, implemented, typed: at.map(|i| typed[i]), classpath_only: at.is_some_and(|i| classpath_only[i]) }
        })
        .collect())
}

/// Syntactic Android lint checks that have known `gap-*` fixtures or unreviewed `LintImpl*`
/// heuristics, so they report `maturity: "beta"` rather than `stable` until gaps are closed.
const LINT_KNOWN_GAP_IDS: &[&str] = &[
    // Optional source parsers, snapshots and partial binary or project inputs.
    "AccidentalOctal",
    "AndroidGradlePluginVersion",
    "AppLinksAutoVerify",
    "BadPeriodicWorkRequestEnqueue",
    "ContextCastToActivity",
    "DevModeObsolete",
    "EditedTargetSdkVersion",
    "FindViewByIdCast",
    "GradleDependency",
    "GradleGetter",
    "GradleIdeError",
    "GradlePluginVersion",
    "InvalidPackage",
    "KotlinPropertyAccess",
    "KtxExtensionAvailable",
    "LambdaLast",
    "LintImplUseKotlin",
    "NewerVersionAvailable",
    "NoHardKeywords",
    "NotInterpolated",
    "NotificationTrampoline",
    "OutdatedLibrary",
    "PlaySdkIndexDeprecated",
    "PlaySdkIndexGenericIssues",
    "PlaySdkIndexNonCompliant",
    "PlaySdkIndexVulnerability",
    "R8GradualApi",
    "RiskyLibrary",
    "TrulyRandom",
    // Existing gap fixtures.
    "BomWithoutPlatform",
    "CoreLibDesugaringV1",
    "DefaultLocale",
    "ExpiredTargetSdkVersion",
    "ExportedReceiver",
    "ExportedService",
    "FragmentGradleConfiguration",
    "GradleDeprecatedConfiguration",
    "GradleDynamicVersion",
    "InstantAppDeprecation",
    "KtxExtensionAvailable",
    "LifecycleAnnotationProcessorWithJava8",
    "LintError",
    "LintImplTextFormat",
    "MissingClass",
    "MissingKeepAnnotationPlugin",
    "ObsoleteSdkInt",
    "OldTargetApi",
    "PackagedPrivateKey",
    "RecyclerView",
    "RtlHardcoded",
    "SimilarGradleDependency",
    "StartActivityAndCollapseDeprecated",
    "UseOfBundledGooglePlayServices",
    "UseTomlInstead",
    "ViewConstructor",
    "WearWidgetDuplicateContainerType",
    "WearWidgetMissingProviderConfigCategory",
    "WearWidgetUnrecognizedContainerType",
    "WearWidgetUnsupportedContainerType",
    "WorldReadableFiles",
    "WorldWriteableFiles",
    "WrongSdkInt",
];

impl RuleInfo {
    /// Maturity tier (`docs/STABILITY.md`):
    /// - `unported` when not implemented;
    /// - `Origin::Greenlight`: `stable` when non-heuristic, `beta` when heuristic;
    /// - typed/classpath-dependent upstream rules: `beta`;
    /// - syntactic `Origin::Lint` checks with known `gap-*` fixtures or `LintImpl*` checks: `beta`;
    /// - all other deterministic syntax/formatting rules (`ktlint`, untyped `detekt`/`compose-rules`,
    ///   and clean syntactic `lint` checks): `stable`.
    fn maturity(&self) -> &'static str {
        if !self.implemented {
            return "unported";
        }
        if let Some(r) = crate::rules::own::remedy(self.meta) {
            return if r.heuristic { "beta" } else { "stable" };
        }
        if self.typed == Some(true) || self.classpath_only {
            return "beta";
        }
        if self.meta.origin == Origin::Lint
            && (LINT_KNOWN_GAP_IDS.contains(&self.meta.id) || self.meta.id.starts_with("LintImpl"))
        {
            return "beta";
        }
        "stable"
    }
}

/// Print to standard output; a reader that stopped reading (`greenlight rules | head`) is no error.
fn print_out(text: &str) {
    let _ = write_stdout(text);
}

fn json_str(s: &str, out: &mut String) {
    out.push('"');
    report::json_escape(s, out);
    out.push('"');
}

fn json_str_list(v: &[&str], out: &mut String) {
    out.push('[');
    for (i, s) in v.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_str(s, out);
    }
    out.push(']');
}

/// A rule as one JSON object (`rules --json`, `explain --json`).
fn rule_json(r: &RuleInfo, out: &mut String) {
    let m = r.meta;
    out.push_str("{\"id\":");
    json_str(m.id, out);
    out.push_str(",\"origin\":");
    json_str(origin_name(m.origin), out);
    out.push_str(",\"set\":");
    json_str(m.set, out);
    // An own rule is off unless the configuration turns it on: `default_active` is the truth
    // under no configuration, and `active_with_set` whether its set's table turns it on.
    let own = crate::rules::own::remedy(m);
    out.push_str(&format!(",\"implemented\":{},\"default_active\":{},\"severity\":", r.implemented, m.default_active && own.is_none()));
    json_str(report::sev(m.severity), out);
    out.push_str(",\"requires_types\":");
    out.push_str(match r.typed {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    });
    out.push_str(",\"aliases\":");
    json_str_list(m.aliases, out);
    out.push_str(",\"default_excludes\":");
    json_str_list(m.default_excludes, out);
    out.push_str(",\"maturity\":");
    json_str(r.maturity(), out);
    if let Some(remedy) = own {
        own_rule_json(m, remedy, out);
    }
    out.push('}');
}

/// What an own rule's JSON object has besides any rule's: whether its set turns it on, whether it
/// is heuristic, and its remediation.
fn own_rule_json(m: &crate::rules::RuleMeta, r: &crate::rules::own::Remedy, out: &mut String) {
    out.push_str(&format!(",\"active_with_set\":{},\"heuristic\":{},\"remediation\":{{\"summary\":", m.default_active, r.heuristic));
    json_str(r.summary, out);
    for (key, text) in [("rationale", r.rationale), ("how_to_fix", r.how_to_fix), ("before", r.before), ("after", r.after), ("autofix", r.autofix.name())] {
        out.push_str(&format!(",\"{key}\":"));
        json_str(text, out);
    }
    out.push_str(",\"options\":[");
    for (i, o) in r.options.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"key\":");
        json_str(o.key, out);
        out.push_str(",\"default\":");
        json_str(o.default, out);
        out.push_str(",\"doc\":");
        json_str(o.doc, out);
        out.push('}');
    }
    out.push_str("]}");
}

/// The lines `explain` adds for an own rule: when it is on, its fix, why, and an example.
fn own_explain(m: &crate::rules::RuleMeta, r: &crate::rules::own::Remedy, out: &mut String) {
    let indent = |text: &str| text.lines().map(|l| format!("      {l}\n")).collect::<String>();
    out.push_str(&format!("  heuristic:         {}\n", if r.heuristic { "yes (info; reports a likely problem, not a certain one)" } else { "no" }));
    out.push_str(&format!(
        "  autofix:           {}\n",
        match r.autofix {
            crate::rules::own::Autofix::Safe => "safe (greenlight fix --greenlight applies it)",
            crate::rules::own::Autofix::Suggested => "suggested (shown in the JSON and SARIF reports, never applied)",
            crate::rules::own::Autofix::None => "none",
        }
    ));
    out.push_str(&format!("  turn on:           [greenlight.{}.{}] enabled = true{}\n", m.set, m.id, if r.heuristic { "" } else { " (or its set's table)" }));
    out.push_str(&format!("  suppress:          @Suppress(\"{}\")\n", m.id));
    out.push_str(&format!("  what:              {}\n", r.summary));
    out.push_str(&format!("  why:               {}\n", r.rationale));
    out.push_str(&format!("  fix:               {}\n", r.how_to_fix));
    out.push_str(&format!("  before:\n{}", indent(r.before)));
    out.push_str(&format!("  after:\n{}", indent(r.after)));
    if !r.options.is_empty() {
        out.push_str("  options:\n");
        for o in r.options {
            out.push_str(&format!("      {} (default {}): {}\n", o.key, o.default, o.doc));
        }
    }
}

fn json_array<T>(items: &[T], one: impl Fn(&T, &mut String)) -> String {
    let mut out = String::from("[");
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('\n');
        one(it, &mut out);
    }
    out.push_str("\n]\n");
    out
}

fn cmd_explain(a: &Args) -> Result<i32, String> {
    let rest: Vec<&String> = a.rest.iter().collect();
    let [name] = rest.as_slice() else {
        return Err("explain needs one rule id: greenlight explain RULE".into());
    };
    let infos = rule_infos(a)?;
    let found: Vec<&RuleInfo> = infos.iter().filter(|r| r.meta.id == name.as_str() || r.meta.aliases.contains(&name.as_str())).collect();
    // Rules that are known but not ported: their reason, from the inventory.
    let unported: Vec<(Origin, &str, &str)> = crate::rules::inventory::NOT_PORTED
        .iter()
        .filter(|(_, _, id, _, _)| *id == name.as_str())
        .map(|(o, set, _, _, reason)| (*o, *set, *reason))
        .chain(crate::rules::lint::unported().into_iter().filter(|(id, _)| *id == name.as_str()).map(|(_, reason)| (Origin::Lint, "", reason)))
        .collect();
    if found.is_empty() && unported.is_empty() {
        let lower = name.to_ascii_lowercase();
        let mut near: Vec<&str> = infos.iter().map(|r| r.meta.id).filter(|id| id.to_ascii_lowercase().contains(&lower)).collect();
        near.sort_unstable();
        near.dedup();
        near.truncate(8);
        let hint = if near.is_empty() { "see `greenlight rules`".to_string() } else { format!("did you mean {}?", near.join(", ")) };
        return Err(format!("no rule `{name}`: {hint}"));
    }
    if a.json {
        let mut out = json_array(&found, |r, out| rule_json(r, out));
        if found.is_empty() {
            out = json_array(&unported, |(o, set, reason), out| unported_json(*o, set, name, reason, out));
        }
        print_out(&out);
        return Ok(0);
    }
    let mut out = String::new();
    for r in &found {
        let m = r.meta;
        out.push_str(&format!("{}\n", m.id));
        out.push_str(&format!("  origin:            {}\n", origin_name(m.origin)));
        out.push_str(&format!("  rule set:          {}\n", m.set));
        out.push_str(&format!("  implemented:       {}\n", if r.implemented { "yes" } else { "no" }));
        let own = crate::rules::own::remedy(m);
        let on = match own {
            Some(r) if r.heuristic => format!("no (heuristic: on only when named, [greenlight.{}.{}] or --only)", m.set, m.id),
            Some(_) => format!("no (on with its set: [greenlight.{}] enabled = true)", m.set),
            None => (if m.default_active { "yes" } else { "no" }).to_string(),
        };
        out.push_str(&format!("  on by default:     {on}\n"));
        out.push_str(&format!("  default severity:  {}\n", report::sev(m.severity)));
        out.push_str(&format!("  maturity:          {}\n", r.maturity()));
        out.push_str(&format!(
            "  needs types:       {}\n",
            match r.typed {
                Some(true) if r.classpath_only => "yes, those of --classpath (off with --no-types when --classpath is given)",
                Some(true) => "yes (off with --no-types; reads the libraries of .greenlight/model or --classpath)",
                Some(false) => "no",
                None => "-",
            }
        ));
        if !m.aliases.is_empty() {
            out.push_str(&format!("  also suppressed by: {}\n", m.aliases.join(", ")));
        }
        if !m.default_excludes.is_empty() {
            out.push_str(&format!("  skips by default:  {}\n", m.default_excludes.join(", ")));
        }
        if let Some(r) = own {
            own_explain(m, r, &mut out);
        }
    }
    if found.is_empty() {
        for (o, set, reason) in &unported {
            out.push_str(&format!("{name}\n  origin:            {}\n", origin_name(*o)));
            if !set.is_empty() {
                out.push_str(&format!("  rule set:          {set}\n"));
            }
            out.push_str(&format!("  implemented:       no ({reason})\n"));
        }
    }
    print_out(&out);
    Ok(0)
}

fn unported_json(o: Origin, set: &str, id: &str, reason: &str, out: &mut String) {
    out.push_str("{\"id\":");
    json_str(id, out);
    out.push_str(",\"origin\":");
    json_str(origin_name(o), out);
    out.push_str(",\"set\":");
    json_str(set, out);
    out.push_str(",\"reason\":");
    if reason.is_empty() {
        out.push_str("null");
    } else {
        json_str(reason, out);
    }
    out.push('}');
}

/// `rules --sources`: the project's detekt rules read from source, each with its status under
/// the project's configuration; `--not-running --format detekt-yml`: the hand-off for the rules
/// the detekt run is still needed for.
fn cmd_rule_sources(a: &Args) -> Result<i32, String> {
    if a.rest.len() > 1 {
        return Err("rules --sources takes one ROOT directory at most".into());
    }
    let cfg = build_config(a, &a.root)?;
    if cfg.rule_sources.is_empty() {
        return Err("rules --sources: no rule sources: set `[detekt] rule-sources = [\"path/to/detekt-rules\"]` in greenlight.toml or pass --rule-sources DIR (`greenlight init` finds `detektPlugins(project(...))`)".into());
    }
    // A pack's or plugin's rule of the same set and id runs in a source rule's place.
    let mut registry = crate::rules::Registry::all();
    for p in &cfg.plugins {
        registry.checks.push(Box::new(crate::plugin::load(p)?));
    }
    for p in &cfg.rule_packs {
        let pack = crate::custom::load(p)?;
        registry.kt.extend(pack.kt);
        registry.checks.extend(pack.checks);
    }
    let sources = crate::rulesrc::RuleSources::load(&cfg, &registry.metas());
    let out = if a.detekt_yml {
        if !a.not_running {
            return Err("--format detekt-yml writes the configuration for the rules that do not run: pass --not-running with it".into());
        }
        crate::rulesrc::handoff::detekt_yml(&sources, &cfg)
    } else if a.json {
        crate::rulesrc::render_json(&sources, a.not_running)
    } else {
        crate::rulesrc::render_text(&sources, a.not_running)
    };
    emit(a, &out)?;
    Ok(0)
}

/// `rules --lint-handoff`: the lint issues `check` runs under this configuration (the project's
/// greenlight.toml, lint.xml, lint options and model), as a skip list for the Gradle lint run.
fn cmd_lint_handoff(a: &Args) -> Result<i32, String> {
    if a.rest.len() > 1 {
        return Err("rules --lint-handoff takes one ROOT directory at most".into());
    }
    let format = crate::lint_handoff::Format::parse(a.handoff_format.as_deref().unwrap_or("init-script"))?;
    let lint_version = a.lint_version.as_deref().map(crate::lint_handoff::LintVersion::parse).transpose()?;
    let mut cfg = build_config(a, &a.root)?;
    // As `check` reads it: the model's lint options, minSdk and lint.jars decide too, and its
    // classpath is the one the checks are configured with, as in `check`.
    let _ = crate::model::attach_for_run(&mut cfg);
    let model_incomplete = cfg.model_incomplete.clone();
    let mut engine = Engine::new(cfg);
    if !engine.config_errors.is_empty() {
        for e in &engine.config_errors {
            eprintln!("greenlight: invalid configuration: {e}");
        }
        return Ok(2);
    }
    let judges = engine.judges_from_model();
    crate::model::settle(&mut engine.cfg, judges)?;
    // As `check` does: the list is only as good as the model it was made with.
    if engine.cfg.require_model && engine.cfg.model.is_none() {
        return Err(format!("--require-model: {}", crate::model::problem(&engine.cfg.root)));
    }
    if let Some(why) = &model_incomplete {
        if engine.cfg.require_model {
            return Err(format!("--require-model: {why}"));
        }
        engine.cfg.warnings.push(why.clone());
    }
    for w in &engine.cfg.warnings {
        eprintln!("greenlight: warning: {w}");
    }
    let opts = crate::lint_handoff::Options { keep_typed: !a.include_typed, keep: a.keep.clone(), lint_version };
    let h = crate::lint_handoff::plan(&engine, &opts);
    if format == crate::lint_handoff::Format::Ids && !a.quiet {
        // The other formats carry these as comments.
        for n in h.notes.iter().chain(crate::lint_handoff::version_notes(&h, format).iter()) {
            eprintln!("greenlight: note: {n}");
        }
        if !h.by_module.is_empty() {
            eprintln!("greenlight: note: the checks of libraries' lint.jars greenlight checks per module are not in this list (--format init-script has them)");
        }
    }
    emit(a, &crate::lint_handoff::render(&h, format))?;
    Ok(0)
}

fn cmd_rules(a: &Args) -> Result<i32, String> {
    if a.source_subset {
        print_out(&crate::rulesrc::render_subset());
        return Ok(0);
    }
    if a.sources_inventory {
        return cmd_rule_sources(a);
    }
    if a.lint_handoff {
        return cmd_lint_handoff(a);
    }
    let mut infos = rule_infos(a)?;
    if let Some(ref tier) = a.maturity {
        infos.retain(|r| r.maturity() == tier.as_str());
    }
    let known: Vec<(&'static crate::rules::RuleMeta, bool)> = infos.iter().map(|r| (r.meta, r.implemented)).collect();
    let origin = origin_name;
    if a.json {
        let out = if a.unported {
            let mut items: Vec<(Origin, &str, &str, &str)> = known.iter().filter(|(_, imp)| !imp).map(|(m, _)| (m.origin, m.set, m.id, "")).collect();
            let reasons = crate::rules::lint::unported();
            items.extend(reasons.iter().map(|(id, reason)| (Origin::Lint, "", *id, *reason)));
            items.extend(crate::rules::inventory::NOT_PORTED.iter().map(|(o, set, id, _, reason)| (*o, *set, *id, *reason)));
            json_array(&items, |(o, set, id, reason), out| unported_json(*o, set, id, reason, out))
        } else {
            json_array(&infos, rule_json)
        };
        print_out(&out);
        return Ok(0);
    }
    let mut out = String::new();
    if a.unported {
        // Every known rule greenlight does not run natively, with the reason where the port gives one.
        let reasons = crate::rules::lint::unported();
        let mut n = 0;
        for (m, imp) in &known {
            if *imp {
                continue;
            }
            n += 1;
            out.push_str(&format!("{:<8} {:<16} {}\n", origin(m.origin), m.set, m.id));
        }
        for (id, reason) in &reasons {
            n += 1;
            out.push_str(&format!("{:<8} {:<16} {:<44} {}\n", "lint", "", id, reason));
        }
        for (o, set, id, _, reason) in crate::rules::inventory::NOT_PORTED {
            n += 1;
            out.push_str(&format!("{:<8} {:<16} {:<44} {}\n", origin(*o), set, id, reason));
        }
        out.push_str(&format!("{n} rules not run natively (import the original tool's report for them: [import] in greenlight.toml)\n"));
        print_out(&out);
        return Ok(0);
    }
    let implemented = known.iter().filter(|(_, i)| *i).count();
    for (m, imp) in &known {
        out.push_str(&format!(
            "{:<8} {:<16} {:<48} {} {}\n",
            origin(m.origin),
            m.set,
            m.id,
            if *imp { "implemented" } else { "-          " },
            match crate::rules::own::remedy(m) {
                Some(r) if r.heuristic => "heuristic",
                Some(_) => "on with its set",
                None if m.default_active => "on by default",
                None => "",
            },
        ));
    }
    out.push_str(&format!("{} rules known, {} implemented\n", known.len(), implemented));
    print_out(&out);
    Ok(0)
}

fn cmd_test_rules(a: &Args) -> Result<i32, String> {
    let mut paths: Vec<PathBuf> = a.rest.iter().map(PathBuf::from).collect();
    if a.root != Path::new(".") {
        paths.insert(0, a.root.clone());
    }
    paths.extend(a.rule_packs.iter().cloned());
    paths.dedup();
    if paths.is_empty() {
        return Err("test-rules needs one or more rule packs".into());
    }
    let mut failed = 0;
    for p in &paths {
        let pack = crate::custom::load(p)?;
        let examples: usize = pack.tests.iter().map(|(_, t)| t.matching.len() + t.not_matching.len()).sum();
        let failures = crate::custom::run_tests(&pack);
        println!("{}: {} rules, {} examples, {} failed", p.display(), pack.tests.len(), examples, failures.len());
        for f in &failures {
            println!("  {f}");
        }
        failed += failures.len();
    }
    Ok(if failed == 0 { 0 } else { 1 })
}

fn expand_report_paths(patterns: &[String], root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut walked: Option<Vec<String>> = None;
    let root_prefix = format!("{}/", root.to_string_lossy().replace('\\', "/").trim_end_matches('/'));
    for p in patterns {
        if !p.contains(['*', '?', '{']) {
            let pb = PathBuf::from(p);
            if !out.contains(&pb) {
                out.push(pb);
            }
            continue;
        }
        let norm = p.replace('\\', "/");
        let pat = norm.strip_prefix(&root_prefix).or_else(|| norm.strip_prefix("./")).unwrap_or(&norm);
        let all = walked.get_or_insert_with(|| {
            let mut v = Vec::new();
            walk_reports(root, "", &mut v);
            v
        });
        let mut matched = 0usize;
        for rel in all.iter().filter(|r| crate::glob::glob_match(pat.as_bytes(), r.as_bytes())) {
            let pb = root.join(rel);
            if !out.contains(&pb) {
                out.push(pb);
            }
            matched += 1;
        }
        if matched == 0 {
            return Err(format!("no report files matched `{p}` under {}", root.display()));
        }
    }
    Ok(out)
}

fn walk_reports(dir: &Path, rel: &str, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        let Ok(ty) = e.file_type() else { continue };
        if ty.is_dir() {
            if !matches!(name.as_str(), ".git" | ".gradle" | "node_modules" | ".idea" | ".greenlight") {
                walk_reports(&e.path(), &path, out);
            }
        } else if ty.is_file() {
            out.push(path);
        }
    }
}

fn parity_json(table: &std::collections::BTreeMap<String, oracle::RuleParity>, active: &dyn Fn(&str) -> bool, examples: bool) -> (String, u32, u32) {
    let (mut both, mut missed, mut extra) = (0u32, 0u32, 0u32);
    let (mut compared, mut exact) = (0u32, 0u32);
    let mut rules_json = String::from("[");
    let mut first = true;
    for (rule, p) in table {
        let implemented = active(rule);
        if implemented {
            both += p.both;
            missed += p.missed;
            extra += p.extra;
            compared += 1;
            if p.exact() {
                exact += 1;
            }
        }
        let status = if !implemented {
            "not_implemented"
        } else if p.exact() {
            "exact"
        } else if p.missed == 0 && p.extra == 0 {
            if p.same_sev != p.both && p.same_col == p.both && p.same_msg == p.both { "differs_severity" } else { "differs_col_msg" }
        } else {
            "differs"
        };
        if !first {
            rules_json.push(',');
        }
        first = false;
        rules_json.push_str("\n    {\"rule\":");
        json_str(rule, &mut rules_json);
        rules_json.push_str(&format!(
            ",\"implemented\":{implemented},\"exact\":{},\"status\":",
            implemented && p.exact()
        ));
        json_str(status, &mut rules_json);
        rules_json.push_str(&format!(
            ",\"both\":{},\"missed\":{},\"extra\":{},\"col_ok\":{},\"msg_ok\":{},\"sev_ok\":{}",
            p.both, p.missed, p.extra, p.same_col, p.same_msg, p.same_sev
        ));
        if examples {
            let push_list = |name: &str, items: &[String], out: &mut String| {
                out.push_str(",\"");
                out.push_str(name);
                out.push_str("\":[");
                for (i, s) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    json_str(s, out);
                }
                out.push(']');
            };
            push_list("missed_examples", &p.missed_examples, &mut rules_json);
            push_list("extra_examples", &p.extra_examples, &mut rules_json);
            push_list("msg_examples", &p.msg_examples, &mut rules_json);
            push_list("sev_examples", &p.sev_examples, &mut rules_json);
        }
        rules_json.push('}');
    }
    if !first {
        rules_json.push_str("\n  ");
    }
    rules_json.push(']');
    let pct = if both + missed > 0 { 100.0 * both as f64 / (both + missed) as f64 } else { 100.0 };
    let out = format!(
        "{{\n  \"summary\": {{\"rules_compared\": {compared}, \"rules_exact\": {exact}, \"matched\": {both}, \"missed\": {missed}, \"extra\": {extra}, \"reproduced_pct\": {pct:.2}}},\n  \"rules\": {rules_json}\n}}\n"
    );
    (out, missed, extra)
}

fn cmd_parity(a: &Args) -> Result<i32, String> {
    let scope = crate::targets::resolve(a.explicit_root.as_deref(), &a.rest, &a.sources)?;
    let targets = scope.targets.filter(|t| !t.everything());
    let mut cfg = build_config(a, &scope.root)?;
    cfg.targets = targets.clone().map(std::sync::Arc::new);
    if a.custom {
        // The rules of this run that greenlight does not have built in, by id.
        let builtin: std::collections::HashSet<&str> = crate::rules::Registry::builtin().metas().iter().map(|m| m.id).collect();
        let probe = Engine::new(cfg);
        // Each compared with the report of its kind: lint issues with lint's report, the rest
        // (detekt-style rules, packs, plugins' rules) with detekt's; those the run has on.
        let compared = |o: Origin| match o {
            Origin::Lint => !a.lint_reports.is_empty(),
            Origin::Custom | Origin::Detekt => !a.detekt_reports.is_empty(),
            Origin::Ktlint => !a.ktlint_reports.is_empty(),
            // No tool has greenlight's own rules: there is no report to compare them with.
            Origin::Greenlight => false,
        };
        let custom: Vec<String> = probe
            .metas
            .iter()
            .zip(&probe.states)
            .filter(|(m, st)| st.active && !builtin.contains(m.id) && compared(m.origin))
            .map(|(m, _)| m.id.to_string())
            .filter(|id| a.only.is_empty() || a.only.contains(id))
            .collect();
        drop(probe);
        if custom.is_empty() {
            return Err("parity --custom: no rules of your own in this run (give --rules, --plugin, or run the greenlight your rule crate builds)".into());
        }
        cfg = build_config(a, &scope.root)?;
        cfg.targets = targets.clone().map(std::sync::Arc::new);
        cfg.only = custom;
    }
    // Compare only the rules of the tool whose report is given.
    if a.detekt_reports.is_empty() {
        cfg.detekt_enabled = false;
    }
    if a.lint_reports.is_empty() {
        cfg.lint_enabled = false;
    }
    if a.ktlint_reports.is_empty() {
        cfg.ktlint_enabled = false;
    }
    // No tool has greenlight's own rules: no report could hold their findings.
    cfg.own.enabled = Some(false);
    let root = cfg.root.clone();
    // Match `cmd_check`: read `.greenlight/model` before `Engine::new` so Gradle lint options,
    // custom source sets, vectorDrawable flags, detekt configs and the classpath apply during
    // parity runs.
    let model_read = crate::model::attach_for_run(&mut cfg);
    let model_incomplete = cfg.model_incomplete.clone();
    let mut engine = Engine::new(cfg);
    for e in &engine.config_errors {
        eprintln!("greenlight: invalid configuration: {e}");
    }
    let judges = engine.judges_from_model();
    crate::model::settle(&mut engine.cfg, judges)?;
    if engine.needs_types() {
        engine.cfg.warnings.extend(model_read.types_warnings());
    } else if engine.needs_model() && model_read.model_file {
        engine.cfg.warnings.extend(model_read.warnings);
    }
    if engine.cfg.require_model && engine.cfg.model.is_none() {
        return Err(format!("--require-model: {}", crate::model::problem(&engine.cfg.root)));
    }
    if let (true, Some(why)) = (engine.cfg.require_model, &model_incomplete) {
        return Err(format!("--require-model: {why}"));
    }
    for w in &engine.cfg.warnings {
        eprintln!("greenlight: warning: {w}");
    }
    let detekt_files = expand_report_paths(&a.detekt_reports, &root)?;
    let lint_files = expand_report_paths(&a.lint_reports, &root)?;
    let ktlint_files = expand_report_paths(&a.ktlint_reports, &root)?;
    let mut run = if targets.as_ref().is_some_and(|t| t.is_empty()) {
        crate::engine::Run {
            files: Vec::new(),
            metas: engine.metas.clone(),
            severities: engine.metas.iter().zip(&engine.states).map(|(m, s)| s.severity.unwrap_or(m.severity)).collect(),
            findings: Vec::new(),
            stats: Default::default(),
            lint_held: Vec::new(),
            fixes: Vec::new(),
        }
    } else {
        engine.run()
    };
    for w in engine.cfg.rulesrc_session.warnings() {
        eprintln!("greenlight: warning: {w}");
    }
    let mut expected = Vec::new();
    for p in &detekt_files {
        expected.extend(oracle::read_detekt(p, &root)?);
    }
    for p in &lint_files {
        expected.extend(oracle::read_lint(p, &root, a.lint_base.as_deref())?);
    }
    for p in &ktlint_files {
        expected.extend(oracle::read_ktlint(p, &root)?);
    }
    oracle::place_by_text(&mut expected, &run, &root);
    if let Some(t) = &targets {
        let files = &run.files;
        run.findings.retain(|f| t.contains(&files[f.file as usize].rel));
        expected.retain(|e| t.contains(&e.file));
    }
    // Shadow-mode baseline filtering: only applied when `--baseline FILE` is explicitly passed.
    if a.baseline.is_some() && !a.no_baseline {
        if let Some(bl_path) = &engine.cfg.baseline {
            let b = Baseline::load(bl_path)?;
            let active_origin = |o: Origin, id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| crate::rulesrc::run::origin_is(m, o) && m.id == id && st.active);
            let typed_off = |file: &str, rule: &str| engine.types_off_for(file, rule);
            let targeted = |file: &str| targets.as_ref().is_none_or(|t| t.contains(file));
            // No report joins this run: imported entries are held.
            let (fresh, stale) = b.diff_judging(&run, &|file, rule| !typed_off(file, rule) && targeted(file), &[]);
            let (fresh, _) = b.diff_pending(&run, &root, &active_origin, fresh, stale, targets.as_ref().map(|_| &targeted as &dyn Fn(&str) -> bool));
            let mut is_fresh = vec![false; run.findings.len()];
            for &i in &fresh {
                is_fresh[i] = true;
            }
            let mut baselined_run: std::collections::HashMap<(String, String, u32), usize> = std::collections::HashMap::new();
            for (i, f) in run.findings.iter().enumerate() {
                if !is_fresh[i] {
                    *baselined_run.entry((run.files[f.file as usize].rel.clone(), run.metas[f.rule as usize].id.to_string(), f.line)).or_insert(0) += 1;
                }
            }
            let mut idx = 0usize;
            run.findings.retain(|_| {
                let keep = is_fresh[idx];
                idx += 1;
                keep
            });
            expected = b.filter_expected(expected, &root, &baselined_run);
        }
    }
    let active = |id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
    let table = oracle::compare(&run, &expected, &active, a.all);
    if a.json {
        let (out, missed, extra) = parity_json(&table, &active, a.examples);
        emit(a, &out)?;
        return Ok(if missed + extra == 0 { 0 } else { 1 });
    }
    let mut out = String::new();
    out.push_str(&format!("{:<44} {:>8} {:>8} {:>8} {:>8} {:>8}\n", "rule", "both", "missed", "extra", "col ok", "msg ok"));
    let (mut both, mut missed, mut extra) = (0u32, 0u32, 0u32);
    let mut exact = 0;
    let mut compared = 0;
    for (rule, p) in &table {
        let implemented = active(rule);
        if implemented {
            both += p.both;
            missed += p.missed;
            extra += p.extra;
            compared += 1;
            if p.exact() {
                exact += 1;
            }
        }
        out.push_str(&format!(
            "{:<44} {:>8} {:>8} {:>8} {:>8} {:>8}  {}\n",
            rule,
            p.both,
            p.missed,
            p.extra,
            p.same_col,
            p.same_msg,
            if !implemented {
                "not implemented"
            } else if p.exact() {
                "exact"
            } else if p.missed == 0 && p.extra == 0 {
                // Every finding found, but some at another column, with another message or at
                // another severity.
                if p.same_sev != p.both && p.same_col == p.both && p.same_msg == p.both { "DIFFERS (severity)" } else { "DIFFERS (col/msg)" }
            } else {
                "DIFFERS"
            }
        ));
        if a.examples {
            for e in &p.sev_examples {
                out.push_str(&format!("    severity  {e}\n"));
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
    out.push_str(&format!(
        "\n{} rules compared, {} exact. Findings: {} matched, {} missed, {} extra ({:.2}% of the other tool's findings reproduced)\n",
        compared,
        exact,
        both,
        missed,
        extra,
        if both + missed > 0 { 100.0 * both as f64 / (both + missed) as f64 } else { 100.0 }
    ));
    emit(a, &out)?;
    Ok(if missed + extra == 0 { 0 } else { 1 })
}

fn walk(skipped: &crate::skipped::Skipped, dir: &Path, rel: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name();
        let name = name.to_string_lossy();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            let rel = format!("{rel}/{name}");
            if !skipped.skips(dir, &rel, &name) {
                walk(skipped, &p, &rel, out);
            }
        } else if name.ends_with(".kt") || name.ends_with(".kts") {
            out.push(p);
        }
    }
}

fn dump(f: &KtFile, n: u32, depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("  ");
    }
    let t = f.text_str(n);
    let short: String = t.chars().take(60).map(|c| if c == '\n' { ' ' } else { c }).collect();
    let (line, col) = f.lexed.line_col(f.src, f.span(n).0);
    out.push_str(&format!("{:?} {}:{} {:?}\n", f.tree.k(n), line, col, short));
    for c in f.tree.children(n) {
        dump(f, c, depth + 1, out);
    }
}

fn cmd_dump(a: &Args) -> Result<i32, String> {
    let path = a.rest.first().ok_or("dump needs a file")?;
    let src = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let mut src = src;
    crate::engine::normalize_line_ends(&mut src);
    let mut ws = KtWorkspace::default();
    if path.ends_with(".kts") {
        ws.parse_script(&src);
    } else {
        ws.parse(&src);
    }
    let mut f = KtFile::new(path, &src, &ws.lexed, &ws.tree);
    f.script = ws.script;
    let mut out = String::new();
    if a.psi_members {
        // The PSI view's member dump (`tests/rulesrc/members/*.members`; `--api 1`: detekt 1.x's compiler).
        let gen = match a.psi_api.as_deref() {
            None | Some("2") => crate::rulesrc::ApiGen::V2,
            Some("1") => crate::rulesrc::ApiGen::V1,
            Some(v) => return Err(format!("--api takes 1 or 2, not `{v}`")),
        };
        print!("{}", crate::rulesrc::psi::dump::psi_members(&f, gen)?);
        return Ok(0);
    }
    if a.psi {
        out = crate::rules::ktlint::psi_ast::dump(&f);
    } else if a.leaves {
        out = crate::kotlin::leaves::dump(&f);
    } else {
        dump(&f, 0, 0, &mut out);
    }
    print!("{out}");
    eprintln!("syntax errors: {}", ws.syntax_errors);
    Ok(0)
}

fn cmd_parse_check(a: &Args) -> Result<i32, String> {
    let t0 = Instant::now();
    let mut files = Vec::new();
    for p in &a.rest {
        let p = Path::new(p);
        if p.is_dir() {
            walk(&crate::skipped::Skipped::new(p), p, "", &mut files);
        } else {
            files.push(p.to_path_buf());
        }
    }
    files.sort();
    let t1 = Instant::now();
    let mut ws = KtWorkspace::default();
    let (mut bytes, mut toks, mut nodes, mut bad, mut errs) = (0usize, 0usize, 0usize, 0u32, 0u32);
    let zero = std::time::Duration::ZERO;
    let (mut d_read, mut d_lex, mut d_parse, mut d_build) = (zero, zero, zero, zero);
    for p in &files {
        let t = Instant::now();
        let Ok(src) = std::fs::read(p) else { continue };
        let t_read = Instant::now();
        crate::kotlin::lex(&src, &mut ws.lexed);
        let t_lex = Instant::now();
        // As every other command parses: a script (`.kts`) as a script, which a `.kt` parse
        // rejects at its first top-level statement.
        ws.syntax_errors = if p.extension().is_some_and(|e| e == "kts") {
            crate::kotlin::parser::parse_script(&mut ws.lexed.toks, &mut ws.pnodes)
        } else {
            crate::kotlin::parser::parse_mut(&mut ws.lexed.toks, &mut ws.pnodes)
        };
        let t_parse = Instant::now();
        ws.tree.build(&ws.pnodes);
        let t_build = Instant::now();
        d_read += t_read - t;
        d_lex += t_lex - t_read;
        d_parse += t_parse - t_lex;
        d_build += t_build - t_parse;
        bytes += src.len();
        toks += ws.lexed.toks.len();
        nodes += ws.tree.len() as usize;
        if ws.syntax_errors > 0 {
            bad += 1;
            errs += ws.syntax_errors;
            if bad <= 60 {
                let f = KtFile::new("", &src, &ws.lexed, &ws.tree);
                let first = (0..ws.tree.len()).find(|&n| ws.tree.k(n) == K::Error).unwrap();
                let (off, _) = f.span(first);
                let (line, col) = ws.lexed.line_col(&src, off);
                let ls = ws.lexed.line_starts[(line - 1) as usize] as usize;
                let le = src[ls..].iter().position(|&b| b == b'\n').map(|x| ls + x).unwrap_or(src.len());
                println!("{}:{}:{}: {} errors\n    {}", p.display(), line, col, ws.syntax_errors, String::from_utf8_lossy(&src[ls..le]).trim());
            }
        }
    }
    let t2 = Instant::now();
    println!("read {d_read:?}, lex {d_lex:?}, parse {d_parse:?}, build {d_build:?}");
    println!(
        "{} files, {} bytes, {} tokens, {} nodes; {} files with errors ({} errors); walk {:?}, read+parse {:?} ({:.0} MB/s)",
        files.len(),
        bytes,
        toks,
        nodes,
        bad,
        errs,
        t1 - t0,
        t2 - t1,
        bytes as f64 / 1e6 / (t2 - t1).as_secs_f64()
    );
    Ok(if bad > 0 { 1 } else { 0 })
}

/// The Kotlin files at `path`: itself, or those below it that are not in a directory greenlight
/// skips. `rel` is `path` relative to the root.
fn collect_kt_files(skipped: &crate::skipped::Skipped, path: &Path, rel: &str, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        if matches!(path.extension().and_then(|e| e.to_str()), Some("kt" | "kts")) {
            out.push(path.to_path_buf());
        }
        return;
    }
    let Ok(rd) = std::fs::read_dir(path) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        let rel = format!("{rel}/{name}");
        // (A `build` that is a link leads out of the sources: `check` follows none.)
        if name.starts_with('.') || matches!(&*name, "target" | "node_modules") || p.is_dir() && (skipped.skips(path, &rel, &name) || name == "build" && p.is_symlink()) {
            continue;
        }
        collect_kt_files(skipped, &p, &rel, out);
    }
}

fn cmd_fix(a: &Args) -> Result<i32, String> {
    if a.all || (a.lint_fix && a.own_fix) {
        if !a.only.is_empty() {
            return Err("--only cannot be combined with --all or both --lint and --greenlight: pass one fixer mode with --only".into());
        }
        let mut status = 0;
        let run_lint = a.all || a.lint_fix;
        let run_own = a.all || a.own_fix;
        let run_ktlint = a.all;
        if run_lint {
            let c = cmd_fix_lint(a)?;
            if c == 2 {
                return Ok(2);
            }
            status = status.max(c);
        }
        if run_own {
            let c = cmd_fix_own(a)?;
            if c == 2 {
                return Ok(2);
            }
            status = status.max(c);
        }
        if run_ktlint {
            let c = cmd_fix_ktlint(a)?;
            if c == 2 {
                return Ok(2);
            }
            status = status.max(c);
        }
        return Ok(status);
    }
    if a.lint_fix {
        return cmd_fix_lint(a);
    }
    if a.own_fix {
        return cmd_fix_own(a);
    }
    cmd_fix_ktlint(a)
}

fn cmd_fix_ktlint(a: &Args) -> Result<i32, String> {
    let t0 = Instant::now();
    let scope = crate::targets::resolve(a.explicit_root.as_deref(), &a.rest, &a.sources)?;
    let mut files = Vec::new();
    let skipped = crate::skipped::Skipped::new(&scope.root);
    match &scope.targets {
        None => collect_kt_files(&skipped, &scope.root, "", &mut files),
        Some(t) => {
            for rel in t.dirs().iter().chain(t.files()) {
                collect_kt_files(&skipped, &scope.root.join(rel), rel, &mut files);
            }
            files.sort();
            files.dedup();
        }
    }
    if !a.include.is_empty() || !a.exclude.is_empty() {
        files.retain(|path| {
            let rel = path.strip_prefix(&scope.root).unwrap_or(path).to_string_lossy().replace('\\', "/");
            let b = rel.as_bytes();
            let excluded = a.exclude.iter().any(|g| crate::glob::glob_match(g.as_bytes(), b));
            !excluded && (a.include.is_empty() || a.include.iter().any(|g| crate::glob::glob_match(g.as_bytes(), b)))
        });
    }
    let ec_root = scope.root;
    let ec = crate::editorconfig::EditorConfigs::default();

    // Each file on its own: the threads take them in turn, and each result goes in the file's slot,
    // so what is printed is in path order whatever thread did what.
    let threads = if a.threads > 0 { a.threads } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4) };
    let threads = threads.min(files.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    // Per file: `None` if unchanged (or not UTF-8), else the edits made, or the error writing it.
    let mut results: Vec<Option<Result<usize, String>>> = (0..files.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..threads {
            let (files, next, ec, ec_root) = (&files, &next, &ec, &ec_root);
            let handle = std::thread::Builder::new()
                .stack_size(32 << 20)
                .spawn_scoped(scope, move || {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(path) = files.get(i) else { break };
                        let src = match std::fs::read(path) {
                            Ok(b) => b,
                            Err(e) => {
                                done.push((i, Some(Err(format!("{}: {e}", path.display())))));
                                continue;
                            }
                        };
                        // A file that is not UTF-8 is not Kotlin ktlint could read: left alone.
                        let Ok(src) = String::from_utf8(src) else { continue };
                        let props = ec.props_for(path);
                        let rel = path.strip_prefix(ec_root).unwrap_or(path).to_string_lossy();
                        let res = crate::rules::ktlint::fix::fix_source(&rel, &src, &props, &a.only);
                        if !res.changed {
                            continue;
                        }
                        let r = if a.dry_run {
                            Ok(res.edits_applied)
                        } else {
                            std::fs::write(path, res.output.as_bytes()).map(|_| res.edits_applied).map_err(|e| format!("{}: {e}", path.display()))
                        };
                        done.push((i, Some(r)));
                    }
                    done
                })
                .expect("spawn fix worker");
            handles.push(handle);
        }
        for h in handles {
            for (i, r) in h.join().expect("fix worker panicked") {
                results[i] = r;
            }
        }
    });

    let mut changed = 0usize;
    let mut total_edits = 0usize;
    let mut errors = Vec::new();
    let mut out = String::new();
    for (path, r) in files.iter().zip(results) {
        match r {
            None => {}
            Some(Err(e)) => errors.push(e),
            Some(Ok(edits)) => {
                changed += 1;
                total_edits += edits;
                if !a.quiet {
                    if a.dry_run {
                        out.push_str(&format!("would fix: {}\n", path.display()));
                    } else {
                        out.push_str(&format!("fixed: {} ({} edits)\n", path.display(), edits));
                    }
                }
            }
        }
    }
    write_stdout(&out)?;
    if !errors.is_empty() {
        // An I/O error fails the run (exit 2), after the files that could be fixed were.
        let n = errors.len();
        let last = errors.pop().unwrap_or_default();
        for e in &errors {
            eprintln!("greenlight: {e}");
        }
        return Err(if n == 1 { last } else { format!("{last} ({n} files could not be read or written)") });
    }
    if a.stats && !a.quiet {
        eprintln!(
            "greenlight fix: {} files scanned, {} {} ({} edits) in {:.1} ms",
            files.len(),
            changed,
            if a.dry_run { "would change" } else { "changed" },
            total_edits,
            t0.elapsed().as_secs_f64() * 1e3
        );
    }
    Ok(if a.dry_run && changed > 0 { 1 } else { 0 })
}

/// `fix --lint`: run the lint checks that have a safe quick fix greenlight ports, keep the findings
/// `check` would report, and apply their fixes (`lintfix`), each file once.
fn cmd_fix_lint(a: &Args) -> Result<i32, String> {
    let t0 = Instant::now();
    let fixable: Vec<&str> = crate::lintfix::FIXES.iter().map(|(id, _)| *id).collect();
    if let Some(bad) = a.only.iter().find(|id| !fixable.contains(&id.as_str())) {
        return Err(format!("`{bad}` has no lint fix greenlight applies; --lint fixes {}", fixable.join(", ")));
    }
    let scope = crate::targets::resolve(a.explicit_root.as_deref(), &a.rest, &a.sources)?;
    let targets = scope.targets.filter(|t| !t.everything());
    if targets.as_ref().is_some_and(|t| t.is_empty()) {
        return Ok(0);
    }
    let mut cfg = build_config(a, &scope.root)?;
    // The fixable issues (or those of --only) run as `check` has them: `cfg.only` would turn them
    // on whatever lint.xml, `[lint]` or the Gradle `lint { }` options say, and so fix what neither
    // `check` nor lint reports (lint's `--check` keeps lint.xml's `severity="ignore"`).
    cfg.restrict = if a.only.is_empty() { fixable.iter().map(|s| s.to_string()).collect() } else { a.only.clone() };
    cfg.only.clear();
    cfg.only_sets.clear();
    cfg.detekt_enabled = false;
    cfg.ktlint_enabled = false;
    // Every rule of a rule pack or a source rule is `Origin::Custom`, never a lint finding that is
    // fixed, and off under `restrict` (none has a fixable issue's id: those are lint's): they are
    // not loaded. (`build_config` has loaded the packs once, so a pack that does not load is still
    // an error.) A plugin is kept only if it has an issue `restrict` names: any other plugin, too,
    // has only rules that are off, and would keep a targeted run from narrowing to its files.
    cfg.rule_sources.clear();
    cfg.rule_packs.clear();
    let restrict = cfg.restrict.clone();
    cfg.plugins.retain(|p| crate::plugin::load(p).is_ok_and(|plugin| crate::rules::LintCheck::issues(&plugin).iter().any(|m| restrict.iter().any(|r| r == m.id))));
    cfg.targets = targets.clone().map(std::sync::Arc::new);
    let baseline_path = cfg.baseline.clone();
    // The model carries the Gradle lint options (lint.xml, severities) the findings depend on.
    crate::model::attach_for_run(&mut cfg);
    let mut engine = Engine::new(cfg);
    if !engine.config_errors.is_empty() {
        for e in &engine.config_errors {
            eprintln!("greenlight: invalid configuration: {e}");
        }
        return Ok(2);
    }
    // A model out of date for the build files is held, dropped or fails the run as it does `check`.
    let judges = engine.judges_from_model();
    crate::model::settle(&mut engine.cfg, judges)?;
    let mut run = engine.run();
    for w in &engine.cfg.warnings {
        eprintln!("greenlight: warning: {w}");
    }
    if let Some(t) = &targets {
        let files = &run.files;
        run.findings.retain(|f| t.contains(&files[f.file as usize].rel));
    }
    let root = engine.cfg.root.clone();
    // What the baseline holds is not reported, so not fixed (lint fixes the incidents it reports).
    // Without a finding there is nothing to look up (the baseline is still read: one that cannot
    // be is an error, as with findings).
    let fresh: Vec<usize> = match &baseline_path {
        Some(p) if p.exists() && run.findings.is_empty() => {
            Baseline::load(p)?;
            Vec::new()
        }
        Some(p) if p.exists() => {
            let b = Baseline::load(p)?;
            let targeted = |file: &str| targets.as_ref().is_none_or(|t| t.contains(file));
            let judged = |file: &str, _: &str| targeted(file);
            let active = |o: Origin, id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| crate::rulesrc::run::origin_is(m, o) && m.id == id && st.active);
            let (fresh, stale) = b.diff_judging(&run, &judged, &[]);
            b.diff_pending_judging(&run, &root, &active, fresh, stale, targets.as_ref().map(|_| &targeted as &dyn Fn(&str) -> bool), true).0
        }
        _ => (0..run.findings.len()).collect(),
    };
    // Per file, in path order: where each finding is, its message, and its fix.
    let mut by_file: std::collections::BTreeMap<&str, Vec<(u32, u32, &str, &crate::lintfix::Fix)>> = std::collections::BTreeMap::new();
    for i in fresh {
        let f = &run.findings[i];
        let meta = run.metas[f.rule as usize];
        if meta.origin != Origin::Lint {
            continue;
        }
        let Some(fix) = crate::lintfix::fix_for(meta.id) else { continue };
        by_file.entry(run.files[f.file as usize].rel.as_str()).or_default().push((f.line, f.col, f.msg.as_str(), fix));
    }
    // Prepare edits in parallel, then write in path order so errors leave later files untouched.
    let by_file: Vec<(&str, Vec<(u32, u32, &str, &crate::lintfix::Fix)>)> = by_file.into_iter().collect();
    let threads = engine.cfg.threads;
    let threads = if threads > 0 { threads } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4) };
    let fixed: Vec<Result<Option<crate::lintfix::Fixed>, String>> = parallel_map(&by_file, threads, |(rel, at)| {
        let path = root.join(rel);
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut fixed = crate::lintfix::fix_file(rel, bytes, at);
        if a.dry_run {
            if let Some(f) = &mut fixed {
                f.output = Vec::new();
            }
        }
        Ok(fixed)
    });
    let (mut changed, mut total_edits) = (0usize, 0usize);
    let mut out = String::new();
    for ((rel, _), fixed) in by_file.iter().zip(fixed) {
        let path = root.join(rel);
        let Some(fixed) = fixed? else { continue };
        if !a.dry_run {
            std::fs::write(&path, &fixed.output).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        changed += 1;
        total_edits += fixed.edits;
        if !a.quiet {
            if a.dry_run {
                out.push_str(&format!("would fix: {}\n", path.display()));
            } else {
                out.push_str(&format!("fixed: {} ({} edits)\n", path.display(), fixed.edits));
            }
        }
    }
    write_stdout(&out)?;
    if a.stats && !a.quiet {
        eprintln!(
            "greenlight fix --lint: {} files checked, {} {} ({} edits) in {:.1} ms",
            run.files.len(),
            changed,
            if a.dry_run { "would change" } else { "changed" },
            total_edits,
            t0.elapsed().as_secs_f64() * 1e3
        );
    }
    Ok(if a.dry_run && changed > 0 { 1 } else { 0 })
}

/// `fix --greenlight`: run greenlight's own rules that have a safe fix, as `greenlight.toml` turns
/// them on, keep the findings `check` would report, and apply their edits (`ownfix`).
fn cmd_fix_own(a: &Args) -> Result<i32, String> {
    let t0 = Instant::now();
    let fixable: Vec<&str> = crate::rules::own::rules().iter().filter(|(_, r)| r.autofix == crate::rules::own::Autofix::Safe).map(|(m, _)| m.id).collect();
    if let Some(bad) = a.only.iter().find(|id| !fixable.contains(&id.as_str())) {
        return Err(format!("`{bad}` has no fix greenlight applies; --greenlight fixes {}", fixable.join(", ")));
    }
    let scope = crate::targets::resolve(a.explicit_root.as_deref(), &a.rest, &a.sources)?;
    let targets = scope.targets.filter(|t| !t.everything());
    if targets.as_ref().is_some_and(|t| t.is_empty()) {
        return Ok(0);
    }
    let mut cfg = build_config(a, &scope.root)?;
    // The rules run as `check` has them (`restrict`, not `only`): a rule greenlight.toml leaves
    // off fixes nothing. Nothing else runs: no other origin has a fix this applies.
    cfg.restrict = if a.only.is_empty() { fixable.iter().map(|s| s.to_string()).collect() } else { a.only.clone() };
    cfg.only.clear();
    cfg.only_sets.clear();
    cfg.detekt_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.lint_enabled = false;
    cfg.rule_sources.clear();
    cfg.rule_packs.clear();
    cfg.plugins.clear();
    cfg.targets = targets.clone().map(std::sync::Arc::new);
    let baseline_path = cfg.baseline.clone();
    // The model carries the libraries the typed rules resolve against.
    crate::model::attach_for_run(&mut cfg);
    let mut engine = Engine::new(cfg);
    if !engine.config_errors.is_empty() {
        for e in &engine.config_errors {
            eprintln!("greenlight: invalid configuration: {e}");
        }
        return Ok(2);
    }
    if !engine.metas.iter().zip(&engine.states).any(|(m, st)| st.active && m.origin == Origin::Greenlight) {
        if !a.quiet {
            eprintln!("greenlight: note: no greenlight rule with a safe fix is on ({}): turn one on in greenlight.toml, e.g. [greenlight.algorithms] enabled = true", fixable.join(", "));
        }
        return Ok(0);
    }
    let judges = engine.judges_from_model();
    crate::model::settle(&mut engine.cfg, judges)?;
    let mut run = engine.run();
    for w in &engine.cfg.warnings {
        eprintln!("greenlight: warning: {w}");
    }
    if let Some(t) = &targets {
        let files = &run.files;
        run.findings.retain(|f| t.contains(&files[f.file as usize].rel));
    }
    let root = engine.cfg.root.clone();
    // What the baseline holds is not reported, so not fixed (as `fix --lint`).
    let fresh: Vec<usize> = match &baseline_path {
        Some(p) if p.exists() && run.findings.is_empty() => {
            Baseline::load(p)?;
            Vec::new()
        }
        Some(p) if p.exists() => {
            let b = Baseline::load(p)?;
            let targeted = |file: &str| targets.as_ref().is_none_or(|t| t.contains(file));
            let judged = |file: &str, _: &str| targeted(file);
            let active = |o: Origin, id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| crate::rulesrc::run::origin_is(m, o) && m.id == id && st.active);
            let (fresh, stale) = b.diff_judging(&run, &judged, &[]);
            b.diff_pending_judging(&run, &root, &active, fresh, stale, targets.as_ref().map(|_| &targeted as &dyn Fn(&str) -> bool), true).0
        }
        _ => (0..run.findings.len()).collect(),
    };
    // Per file, in path order: the fixes of its findings.
    let mut by_file: std::collections::BTreeMap<&str, Vec<&crate::engine::FixEntry>> = std::collections::BTreeMap::new();
    for i in fresh {
        let f = &run.findings[i];
        let meta = run.metas[f.rule as usize];
        if crate::rules::own::remedy(meta).is_none_or(|r| r.autofix != crate::rules::own::Autofix::Safe) {
            continue;
        }
        let Some(fix) = run.fix_of(f) else { continue };
        by_file.entry(run.files[f.file as usize].rel.as_str()).or_default().push(fix);
    }
    let by_file: Vec<(&str, Vec<&crate::engine::FixEntry>)> = by_file.into_iter().collect();
    let threads = engine.cfg.threads;
    let threads = if threads > 0 { threads } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4) };
    let fixed: Vec<Result<crate::ownfix::Outcome, String>> = parallel_map(&by_file, threads, |(rel, fixes)| {
        let path = root.join(rel);
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(crate::ownfix::fix_file(&bytes, fixes))
    });
    let (mut changed, mut total_edits) = (0usize, 0usize);
    let mut out = String::new();
    for ((rel, _), fixed) in by_file.iter().zip(fixed) {
        let path = root.join(rel);
        let fixed = match fixed? {
            crate::ownfix::Outcome::Unchanged => continue,
            crate::ownfix::Outcome::LeftAlone(why) => {
                if !a.quiet {
                    eprintln!("greenlight: note: {} left alone: {why}", path.display());
                }
                continue;
            }
            crate::ownfix::Outcome::Fixed(f) => f,
        };
        if !a.dry_run {
            std::fs::write(&path, &fixed.output).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        changed += 1;
        total_edits += fixed.edits;
        if !a.quiet {
            let more = if fixed.skipped > 0 { format!(", {} overlapping fixes left: run again", fixed.skipped) } else { String::new() };
            if a.dry_run {
                out.push_str(&format!("would fix: {}\n", path.display()));
            } else {
                out.push_str(&format!("fixed: {} ({} edits{more})\n", path.display(), fixed.edits));
            }
        }
    }
    write_stdout(&out)?;
    if a.stats && !a.quiet {
        eprintln!(
            "greenlight fix --greenlight: {} files checked, {} {} ({} edits) in {:.1} ms",
            run.files.len(),
            changed,
            if a.dry_run { "would change" } else { "changed" },
            total_edits,
            t0.elapsed().as_secs_f64() * 1e3
        );
    }
    Ok(if a.dry_run && changed > 0 { 1 } else { 0 })
}

/// `f` of each item, on up to `threads` threads taking the items in turn; the
/// results in the items' order.
fn parallel_map<T: Sync, R: Send>(items: &[T], threads: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = threads.min(items.len());
    if threads <= 1 {
        return items.iter().map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut results: Vec<Option<R>> = (0..items.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                let (next, f) = (&next, &f);
                scope.spawn(move || {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(t) = items.get(i) else { break };
                        done.push((i, f(t)));
                    }
                    done
                })
            })
            .collect();
        for h in handles {
            for (i, r) in h.join().expect("worker panicked") {
                results[i] = Some(r);
            }
        }
    });
    results.into_iter().map(|r| r.expect("every item done")).collect()
}

/// Options the shared parser reads that `cmd` would ignore: `init` takes ROOT, `--force` and
/// `--quiet` only (`--root` too would be ignored, and the file written elsewhere), and `--force`
/// is init's alone.
fn only_options_of(cmd: &str, args: &[String]) -> Result<(), String> {
    if cmd == "init" {
        if let Some(bad) = args.iter().find(|a| a.starts_with("--") && !matches!(a.as_str(), "--force" | "--quiet")) {
            let hint = if bad == "--root" { " (give the directory as ROOT: `greenlight init DIR`)" } else { "" };
            return Err(format!("init takes ROOT, --force and --quiet, not `{bad}`{hint}"));
        }
    } else if args.iter().any(|a| a == "--force") {
        return Err(format!("`--force` is an option of `init`, not of `{cmd}`"));
    } else if cmd != "fix" && args.iter().any(|a| a == "--lint") {
        return Err(format!("`--lint` is an option of `fix`, not of `{cmd}`"));
    } else if cmd != "fix" && args.iter().any(|a| a == "--greenlight") {
        return Err(format!("`--greenlight` is an option of `fix`, not of `{cmd}`"));
    }
    Ok(())
}

fn cmd_init(a: &Args) -> Result<i32, String> {
    if a.rest.len() > 1 {
        return Err("init takes one ROOT directory at most".into());
    }
    let shown = a.rest.first().map(String::as_str).filter(|r| *r != ".");
    crate::init::command(&a.root, shown, a.force, a.quiet)
}

/// Run the `greenlight` command with these arguments (the program name first, as `std::env::args`
/// gives them), and return its exit code: 0 clean, 1 findings, 2 an error (see `greenlight help`).
///
/// ```
/// let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
/// assert_eq!(greenlight::cli::run(args(&["greenlight", "--version"])), 0);
/// assert_eq!(greenlight::cli::run(args(&["greenlight", "no-such-command"])), 2);
/// ```
/// Run a `greenlight` command in-process, capturing its standard output and error messages (used by `greenlight mcp`).
pub(crate) fn run_capture(argv: Vec<String>) -> Result<(i32, String), String> {
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            CAPTURE_OUT.with(|c| {
                *c.borrow_mut() = None;
            });
            CAPTURE_ERR.with(|c| {
                *c.borrow_mut() = None;
            });
        }
    }
    CAPTURE_OUT.with(|c| {
        *c.borrow_mut() = Some(String::new());
    });
    CAPTURE_ERR.with(|c| {
        *c.borrow_mut() = Some(String::new());
    });
    let _guard = Guard;
    let code = run(argv);
    let out = CAPTURE_OUT.with(|c| c.borrow_mut().take().unwrap_or_default());
    let err = CAPTURE_ERR.with(|c| c.borrow_mut().take().unwrap_or_default());
    if code == 2 && out.is_empty() && !err.is_empty() {
        return Ok((code, err));
    }
    Ok((code, out))
}

pub fn run(argv: Vec<String>) -> i32 {
    let args: Vec<String> = argv.into_iter().skip(1).collect();
    let Some(cmd) = args.first().cloned() else {
        eprint!("{USAGE}");
        return 2;
    };
    // `model` has options of its own, and passes the rest to Gradle.
    if cmd == "model" {
        return match crate::model::gradle::command(&args[1..]) {
            Ok(code) => code,
            Err(e) => {
                eprintln!("greenlight: {e}");
                2
            }
        };
    }
    match cmd.as_str() {
        "--version" | "-V" => {
            println!("{}", version_line());
            return 0;
        }
        "help" | "--help" | "-h" => {
            return match args.get(1).map(String::as_str).filter(|c| !matches!(*c, "--help" | "-h")) {
                None => {
                    print!("{USAGE}");
                    0
                }
                Some("model") => crate::model::gradle::command(&["--help".to_string()]).unwrap_or(0),
                Some(c) => match command_help(c) {
                    Some(text) => {
                        print!("{text}");
                        0
                    }
                    None => {
                        eprintln!("greenlight: unknown command `{c}`; try `greenlight help`");
                        2
                    }
                },
            };
        }
        _ => {}
    }
    let Some(help) = command_help(&cmd) else {
        write_stderr_line(&format!("greenlight: unknown command `{cmd}`; try `greenlight help`"));
        return 2;
    };
    // `COMMAND --help` anywhere among the arguments (Gradle's go after `--` only for `model`).
    if args[1..].iter().any(|a| a == "--help" || a == "-h") {
        let _ = write_stdout(help);
        return 0;
    }
    let parsed = match only_options_of(&cmd, &args[1..]).and_then(|()| parse_args(&args[1..])) {
        Ok(a) => a,
        Err(e) => {
            write_stderr_line(&format!("greenlight: {e}; see `greenlight {cmd} --help`"));
            return 2;
        }
    };
    let result = match cmd.as_str() {
        "check" => cmd_check(&parsed, false),
        "init" => cmd_init(&parsed),
        "fix" => cmd_fix(&parsed),
        "baseline" => cmd_check(&parsed, true),
        "rules" => cmd_rules(&parsed),
        "explain" => cmd_explain(&parsed),
        "version" => {
            println!("{}", version_line());
            Ok(0)
        }
        "parity" => cmd_parity(&parsed),
        "dump" => cmd_dump(&parsed),
        "parse-check" => cmd_parse_check(&parsed),
        "test-rules" => cmd_test_rules(&parsed),
        "mcp" => crate::mcp::run_stdio(),
        "lsp" => crate::lsp::run_stdio(parsed.rest.first().map(PathBuf::from)),
        other => Err(format!("unknown command `{other}`; try `greenlight help`")),
    };
    match result {
        // `--exit-zero`: findings are reported, and the run still passes.
        Ok(1) if parsed.exit_zero => 0,
        Ok(code) => code,
        Err(e) => {
            write_stderr_line(&format!("greenlight: {e}"));
            2
        }
    }
}

/// Run the `greenlight` command with rules of your own added to the built-in ones: `extend` is
/// called with the registry every time greenlight builds one, and adds to it
/// (`registry.kt.push(Box::new(MyRule::default()))`, `registry.checks.push(…)`). Your rules then
/// run in the same pass as greenlight's own, with the same configuration, suppression, baseline and
/// reports. See docs/CUSTOM-RULES.md.
///
/// ```
/// use greenlight::api::detekt::{rule, Finding, Entity, Rule, RuleContext, RuleInfo};
///
/// static INFO: RuleInfo = RuleInfo::new("team", "NoRunBlocking", "Don't block a thread with runBlocking.");
///
/// struct NoRunBlocking;
///
/// impl Rule for NoRunBlocking {
///     fn info(&self) -> &'static RuleInfo { &INFO }
///     fn visit_call_expression(&self, cx: &mut RuleContext, call: u32) {
///         if cx.resolves_to(call, "kotlinx.coroutines.runBlocking") == Some(true) {
///             cx.report(Finding::new(Entity::from(call), "Don't block a thread with runBlocking."));
///         }
///     }
/// }
///
/// fn register(registry: &mut greenlight::rules::Registry) {
///     registry.kt.push(rule(NoRunBlocking));
/// }
///
/// // The crate's binary is then
/// //     fn main() { std::process::exit(greenlight::cli::run_with(std::env::args().collect(), register)) }
/// // and its rule is one of greenlight's: here, `greenlight explain NoRunBlocking` knows it.
/// let argv = ["greenlight", "explain", "NoRunBlocking"].map(String::from).to_vec();
/// assert_eq!(greenlight::cli::run_with(argv, register), 0);
/// ```
pub fn run_with(argv: Vec<String>, extend: impl Fn(&mut crate::rules::Registry) + Send + Sync + 'static) -> i32 {
    crate::rules::extend_registry(extend);
    run(argv)
}
