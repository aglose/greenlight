# Plan: two CI jobs, one baseline

Status: WP1 to WP5 implemented on `feat/two-tier-ci` (2026-12-11), not yet merged; measured against
`origin/main` at `e2fea4a7` (v0.3.0). WP1 (marked, held imported entries), WP2 (`--imported-only`
for `check` and `baseline`), WP3 (`rules --lint-handoff`) and WP4 (`--require-imports`, globs in the
import flags, duplicates across reports dropped) match the text below, with the WP3 details recorded
there as done. Deviations: the `lint-xml` hand-off format is refused (see WP3); documentation is
`docs/CUSTOM-RULES.md` ("Two jobs, one baseline"), `docs/TRYING-IT-OUT.md` step 8, `README.md` and
`docs/KNOWN-GAPS.md`; the `--help` texts came with the code, and there is no change log in the
repository to add to. The "Left open" items are in `docs/KNOWN-GAPS.md`. Mark this done when merged.

## Goal

A project can, if it wants to, split its checks across two CI jobs that share one baseline file:

- **Fast job.** `greenlight check` runs ktlint, detekt and every Android lint check greenlight has,
  with no compilation.
- **Deep job.** The job that already builds the APK runs `./gradlew lint` for the lint checks
  greenlight does not have (and the project's own lint jars). greenlight reads that report and
  gates it against the same baseline.

Nothing here is required. A project that runs only the fast job, or one job with `[import]`, sees
no change.

Not in this plan: porting more lint checks, running lint from inside greenlight, Java sources.

```yaml
# Target shape (sketch)
fast:
  steps:
    - run: greenlight check .                       # ktlint + detekt + native lint
deep:
  steps:
    - run: greenlight rules --lint-handoff --output greenlight-lint.init.gradle
    - run: ./gradlew assembleDebug lintDebug -I greenlight-lint.init.gradle
    - run: greenlight check . --imported-only --require-imports
             --import-lint 'app/build/reports/lint-results-debug.xml'
```

## What exists already

- One baseline format for every tool, and `baseline --import` for existing detekt, lint and
  ktlint baselines (`src/baseline.rs`, `src/baseline_import.rs`).
- `--import-lint` / `--import-detekt` / `--import-ktlint` and `[import]`: findings of a real
  report join the run, the baseline and the gate (`src/import.rs`, `src/cli.rs:1057`).
- Held entries: baseline entries of a rule that `--no-types` or a stale model turned off are
  neither matched nor counted as gone, and are kept on a rewrite (`Engine::types_off_for`,
  `Baseline::diff_judging`, `Baseline::prune`). The fast job can therefore run with or without
  `greenlight model`.
- A hand-off generator for detekt source rules:
  `rules --sources --not-running --format detekt-yml` (`src/rulesrc/handoff.rs`). There is no
  lint equivalent.
- Native and imported findings already get separate ordinals in a fingerprint, because
  `import::merge` gives every imported rule its own meta. The fast job's fingerprints do not move
  when a report is absent.

## Measured gaps

Toy project: one native finding (`UnusedVariable`), one lint report with an unported id
(`GuardedBy`), and one with a ported id at a place greenlight does not report (`DefaultLocale`).

| # | Gap | Measured on v0.3.0 |
|---|---|---|
| G1 | The fast job destroys the deep job's baseline entries | `baseline` and `baseline --prune` without the report drop the `GuardedBy` entry and the imported `DefaultLocale` entry. `check` prints "1 baseline entries no longer found (run `greenlight baseline` to drop them)". `check --strict` exits 1. |
| G2 | The deep job cannot gate only the report | `check --import-lint` reports and gates native findings too. `--only GuardedBy` does not narrow it, and counts the other rules' entries as gone. |
| G3 | No lint hand-off | The list of issues Gradle lint should skip (590 ported, 236 of them typed) has to be written by hand. `docs/CUSTOM-RULES.md` shows a hand-written `checkOnly`. |
| G4 | A missing report is silent | `--import-lint nope.xml` is skipped without a word (`cli.rs:1061`), so a deep job whose lint step wrote nothing passes. |
| G5 | The same finding in two reports is two findings | Two identical reports give two `GuardedBy` findings (debug and release variants, or overlapping module reports). |

G1 is the one that breaks the setup. G2 to G5 make it awkward or unsafe.

## Decisions

**D1. The baseline records which entries came from a report.** A fingerprint that was imported is
written after an origin marker on the rule's line:

```
src/main/java/a/Foo.kt
  DefaultLocale 11aa22bb @lint 9d01ce45
  GuardedBy @lint 9d01ce45
```

- The header stays `# greenlight baseline v1`. Today's loader skips a token that is not hex
  (`baseline.rs:66`), so an older greenlight reads these as ordinary entries, which is today's
  behaviour.
- A finding is imported when `import::merge` added it (its meta's set is `imported`).
- Matching ignores the marker. A rewrite marks each entry by what the current run says, and
  carries held entries as they are.
- Rejected: holding every entry whose rule greenlight does not know. It misses the
  `DefaultLocale` case (a ported rule where the report fills a place greenlight is silent).

**D2. An imported entry is judged only when a report of its origin was read in the run.**
Otherwise it is held: not counted as gone, not failed by `--strict`, kept by `baseline`,
`--prune` and `--update`. This is the same "held" notion as `--no-types`.

**D3. `--imported-only` is a filter on the result, not a different run.** Native rules still run
(about 2 s), reports are merged as usual, then only imported findings are reported and gated and
only imported entries are judged. Skipping the native run would change which imported findings
the merge drops as duplicates of native ones, and with them the fingerprints.

**D4. The hand-off is a skip list, not a `checkOnly` list.** Lint keeps its own defaults and the
project's `lint.xml` for everything greenlight does not run, including the project's own lint
jars, whose ids greenlight does not know. `checkOnly` would also turn on issues that are off by
default.

**D5. Everything is a flag or a generated file.** No default changes, except G1's fix, which only
stops data loss.

## Work packages

### WP1. Imported entries survive the fast job (G1)

- `src/baseline.rs`: entries carry an optional origin per fingerprint; `load`, `save`,
  `write_keeping`, `add_findings`, `update_targeted` read and write the marker; `diff_judging`
  and `prune` take the set of origins read in this run and hold the rest.
- `src/cli.rs`: pass the origins of the reports actually read; the "no longer found" hint stays,
  and is now safe to follow.
- `src/baseline_import.rs`: `baseline --import` output keeps markers of an existing baseline.
- Tests (`tests/cli.rs` or a new `tests/two_tier.rs`):
  - fast `check`, `check --strict`, `baseline`, `baseline --prune`, `baseline --update FILE`
    without a report leave marked entries untouched and exit 0;
  - with the report, a fixed imported finding is counted gone and pruned;
  - a rule ported later: the native finding matches the marked entry, and the rewrite drops the
    marker;
  - an unmarked v1 baseline from v0.3.0 loads and behaves as today;
  - round trip: `save(load(x)) == x` for a file with markers and `#pending` lines.

Done when the G1 measurements above all come out held, and `cargo test` is unchanged elsewhere.

### WP2. `check --imported-only` (G2)

- `src/cli.rs`: after the merge and `lintopts::soften`, keep only imported findings for the
  report, the gate and the exit status; judge only marked entries. Usage error (exit 2) with no
  `--import-*` flag and no `[import]` table.
- `baseline --imported-only`: rewrite only marked entries from the reports, leaving native
  entries as they are, so the deep job (or a developer with the CI artifact) can accept a new
  deep finding without a full rewrite.
- Tests: a native error does not fail the deep job; a new imported error does; baselined
  imported findings are held; a fixed one is "no longer found"; ordinals on identical lines match
  a baseline the full run wrote.

### WP3. Lint hand-off (G3)

Done: `greenlight rules --lint-handoff [ROOT] [--format init-script|gradle-kts|ids] [--no-types]
[--keep-typed] [--keep ID,...] [--output FILE]` (`src/lint_handoff.rs`).

- The list is built from the engine `check` builds (greenlight.toml, lint.xml, the build's lint
  options, the model): every lint issue on, less what greenlight would not report everywhere lint
  would. Those stay with lint, each with a note in the output:
  - with `--no-types` or `[types] enabled = false`: the checks that need types, and those that read
    the libraries outside the second pass (as `baseline --import` counts them);
  - with no model and no `--classpath`: the checks that need types too (measured: greenlight
    misses `getSharedPreferences(..).edit()` for `CommitPrefEdits` without the libraries);
  - with no model: the checks that read it (`wants_model`; `MockLocation` says nothing without it);
  - `--keep-typed`, `--keep ID,...`;
  - the checks held in modules whose model is out of date;
  - with a `.java` file in the project: every check of Kotlin sources; with a Groovy
    `build.gradle`: every check of build scripts (greenlight reads neither, lint reads both);
  - `NewApi`, `InlinedApi`, `UnusedAttribute`, `RtlCompat` while minSdk is not known for every
    Android module (no `[lint] min-sdk`, no model);
  - `MissingClass`, `Instantiatable`, `InnerclassSeparator` unless every Android module is
    decided: the model says all that `lintDebug`'s class lookup sees there (each debug variant's
    compile classpath, the project modules on it and their source sets, the namespace, no code
    generators, every source directory read, none with a directory the walk skips), the debug
    variants agree, no manifest names a class through a placeholder, no XML that can name a class
    is in a source set no debug variant builds, and the run reads every file (#186;
    `missing_class::undecidable`, the predicate `check` reports by, and `unjudged_xml`;
    `docs/KNOWN-GAPS.md`);
  - the checks of libraries' lint.jars: skipped per module (`greenlightSkipIn` in the init
    script) only where the model says a lint.jar of the module has the id, which is where
    greenlight reports them (`lintjars::gate`); with no such model, nowhere. Disabling an id a
    module's lint does not know makes lint report `UnknownIssueId` (Q1).
- `init-script` (default) is the spike's hook with the ids embedded, plus `abortOnError = false`.
  `gradle-kts` is an `android { lint { } }` block for modules without convention plugins, with the
  per-module library ids as comments. `ids` is the every-module list, one per line, newline
  ended; its notes go to stderr. Both commented formats say where the reports are and give the
  `--import-lint` and `[import]` lines.
- `lint-xml` is refused: lint.xml beats `lint { }` (Q2), and a generated lint.xml as `lintConfig`
  would take the place of the project's own (inferred, not tested).
- No lint baseline: not possible from the DSL (`lint.baseline = null` throws an NPE in AGP
  9.6.0-alpha02). The output says to take a build's lint baseline over with
  `greenlight baseline --import` and remove it.
- Tests: `tests/two_tier.rs` (the list against `rules --json` with an issue disabled and one
  enabled, under no flag, `--no-types`, `--keep-typed`, `--keep`, `[types] enabled = false`;
  what stays without libraries and minSdk; golden files in `tests/fixtures/lint-handoff/`), and
  `src/lint_handoff.rs` (per-module library checks from a model).
- End to end, by hand, on the spike's app + library project (AGP 9.6.0-alpha02, Gradle 9.9.3):
  the generated init script, with and without a model, left lint with only `GradleDependency`
  (not ported) and the project's own `UnknownIssueId` for a made-up id in its lint.xml;
  greenlight's run reported the handed-off issues. With androidx.fragment on the classpath and a
  model, the 14 library ids skipped per module added no `UnknownIssueId`.

Spike answers (real lint; a self-made app + library project on AGP 9.6.0-alpha02 / lint
9.6.0-alpha02 unless stated; timing on Element X with AGP / lint 9.3.2):

1. **Unknown ids.** Yes. Disabling an id the module's lint does not know (made up, or a library
   check whose lint.jar is not on the classpath) adds `UnknownIssueId` (Warning, category Lint):
   from the DSL at the module's build file with no line, 2 per id per report; from lint.xml at its
   line, 3 per id. Element X with all 590 ported ids on lint 9.3.2: 29 unknown ids (library checks:
   `BadConfigurationProvider`, `TilePreviews`, `WrongNavigateRouteType`, ...), 58 findings per
   module. Disabling `UnknownIssueId` too hides them, and the project's own lint.xml typos with
   them; the generator avoids it by skipping library checks only where the module has them.
2. **Precedence.** lint.xml / `lintConfig` beats a DSL severity for the same id (`warning`,
   `error`, `fatal`, `informational`, `enable` all lost to it). A DSL severity for an id lint.xml
   does not name applies. A DSL `disable` beats lint.xml and `lintConfig` severities, `checkOnly`
   and `enable`. Ids outside the skip list kept identical severity and count with and without the
   init script. Not investigated: with `checkOnly`, ids with an explicit severity in lint.xml or
   the DSL still appeared. With `checkDependencies = true` the app's lint.xml beat the library's
   `lintConfig` for the same id.
3. **Init script reach.** Yes on AGP 9.1.1, 9.3.2, 9.4.1, 9.5.3, 9.6.0-alpha02, 9.6.0-alpha06
   (Gradle 9.9.3) and 8.13.0 (Gradle 8.14.2): application and library modules, modules that apply
   the Android plugin through a build-logic convention plugin, a Kotlin JVM module with
   `com.android.lint`, and about 56 Element X modules under Isolated Projects and the
   configuration cache. `androidComponents.finalizeDsl` runs after the module's own `lint { }`
   and survives a `disable.clear()`; `afterEvaluate` fails on Android modules in AGP 9.6 ("too
   late to modify disable"). For `com.android.lint` JVM modules `afterEvaluate` works.
   `gradle.allprojects` is rejected under Isolated Projects; `gradle.lifecycle.beforeProject`
   (Gradle 8.8+) works. Not verified: AGP 7.x, `com.android.dynamic-feature`,
   `com.android.test`, the KMP Android library plugin (not hooked: lint runs everything there),
   Element X's JVM modules, the `allprojects` fallback. One AGP 8.13.0 run failed in 270 ms with
   an uncaptured cause; the retry passed.
4. **Time saved.** Element X, warm daemon, `--no-build-cache`, 3 to 5 runs each on a loaded Mac:
   `:features:messages:impl:lintDebug` (329 .kt files) about 52 s with every issue, about 18.6 s
   with the 590 ids disabled; `:libraries:designsystem:lintDebug` about 20.5 s against about
   9.8 s. About half or more of `lintDebug`'s wall time; configuration, model generation and
   setup remain. All 68 original findings of messages:impl were of ported ids.
5. **Report paths.** `lintDebug` writes `MODULE/build/reports/lint-results-debug.xml`; a
   `com.android.lint` JVM module `MODULE/build/reports/lint-results.xml`. `file=` paths are
   absolute; `absolutePaths = false` makes them relative to the module, not the root, and with
   `checkDependencies = true` mixes the two in one report. Keep them absolute. With
   `checkDependencies = true` the app's report also holds the library's findings, which the
   library's own report has too (exact duplicates, dropped by WP4). `xmlOutput` set from an init
   script is honored.

### WP4. Safer report handling (G4, G5)

- `--require-imports` and `[import] required = true`: a named report that does not exist is an
  error (exit 2).
- Globs in `--import-lint`, `--import-detekt`, `--import-ktlint` (flags only). `[import]` stays
  literal, for the reason `CUSTOM-RULES.md` gives: a local run must not pick up an old report
  under `build/`. With `--require-imports`, a glob that matches nothing is an error.
- Drop exact duplicates (origin, rule, file, line, column, message) across reports of one run.
- Tests for each.

### WP5. Documentation

- `docs/CUSTOM-RULES.md`, "One baseline, one gate": the two-job recipe with CI YAML for both
  jobs; remove "Don't rewrite the baseline there"; `checkOnly` example replaced by the hand-off.
- `docs/TRYING-IT-OUT.md` step 8, `README.md` (deep tier, `[import]`), `greenlight check
  --help`, `baseline --help`, `rules --help`.
- `docs/KNOWN-GAPS.md`: what stays open (below).
- `docs/PLAN.md`: link this plan; mark it done when merged.

## Order

1. WP1, alone, first. It fixes data loss for anyone using `[import]` today.
2. WP2 and WP4 (independent of each other, both after WP1).
3. WP3 spike, then the generator.
4. WP5 with each package; the recipe last, once WP3's answers are in.

Rough cost: 0.8 to 1.5M output tokens in total. WP1 and WP3 are about a third each.

## Left open

- **Partial reports.** If the deep job reads some modules' lint reports and not others, entries of
  the missing modules are judged gone. `--require-imports` catches a missing file; it cannot tell
  that a report covers fewer modules than before. Per-file judging would need lint to say which
  files it checked.
- **One report, one commit.** A report must be of the checkout being checked (unchanged).
- **Lint's time.** The skip list removes detector work, not lint's parsing and type analysis. The
  deep job is as slow as the APK job's lint step is today, less whatever the spike measures.
- **An older lint.** The ids are lint 9.6's; a lint that lacks one reports `UnknownIssueId` for
  it (Element X on lint 9.3.2: 29 ids, most of them library checks, which the model's lint.jars
  now gate; #189: six core ids on AGP 9.3.2). Done for #189: `SINCE` in `src/lint_handoff.rs`
  (generated by `tools/lint/handoff-since.py` from the `.0` lint-checks / lint-api jars of AGP 8.13
  to 9.6.0-alpha02) gives each core id newer than AGP 8.13's lint the AGP line that added it; the
  init script reads the AGP version each module applies (`androidComponents.pluginVersion`, else
  `com.android.Version` through the plugin's class loader for `com.android.lint` modules) and
  leaves the newer ids out, falling back to the version the list was made for, or to all ids;
  `--lint-version X.Y`, or the lowest `agp` record of the model, filters every format when it is
  made. `UnknownIssueId` is never disabled. Measured with `tools/lint/handoff-regression.sh` (plain
  run against the hand-off run, a Kotlin-only app with a made-up id in its own `lint { disable }`):
  no added `UnknownIssueId` and the app's own still reported on AGP 8.13.0 (Gradle 8.14.2), 9.3.2,
  9.5.3 and 9.6.0-alpha02 (Gradle 9.7.1); greenlight 0.4.0's script adds the six on 9.3.2. Older
  than 8.13 is not measured. The spike's idea of dropping, in the importer, an `UnknownIssueId`
  whose quoted id is in the skip list is not done, as it would change what `--import-lint` reports
  for projects that do not use the hand-off.
- **`greenlight init`** could print the hand-off command when it finds lint set up. Later.
- **The GitHub Action** passes flags through `args`; it needs no change.
