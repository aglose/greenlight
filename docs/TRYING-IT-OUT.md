# Trying greenlight on another repository

A checklist for the first run of greenlight on a repository other than HomeSafe, once greenlight is
feature complete. Work through it in order; each step says what to record. The aim is to answer
three questions with evidence: does greenlight report what the repository's own detekt and lint jobs
report, how much faster is it, and can it replace those jobs on pull requests.

## 0. Before you start: is greenlight feature complete?

Do not start until all of these hold on greenlight's `main`:

- [ ] `greenlight rules` shows no stub left: every detekt rule that runs without type resolution, every
      compose-rules rule, and every lint issue that can be decided from source is implemented;
      every other lint issue is listed as not ported, with its reason (`greenlight rules --unported`).
- [ ] `scripts/verify.sh` is green: every fixture and every project oracle exact (missed 0, extra
      0, columns and messages equal).
- [ ] Every port has been through the adversarial second pass, or the ones that have not are
      accepted as they are (`docs/KNOWN-GAPS.md`, "Reviews not done"), and no over-report risk
      listed there applies to this repository (a Java module, a non-Gradle layout, ...).
- [ ] Custom rules work in all three forms (YAML packs, Rust rule crates, plugins); see
      `docs/CUSTOM-RULES.md`.
- [ ] A release exists: a `v*` tag has built the binaries (`gh release list --repo aglose/greenlight`).
      (Not needed for a trial: a CI job can build greenlight from a pinned commit and cache the
      binary, as HomeSafe's `greenlight` job does.)
- [ ] HomeSafe runs greenlight in CI as a pull-request gate, and it has been green for a week of
      pull requests.

## 1. Pick the repository

- [ ] Kotlin/Android, with detekt and/or Android lint already running in CI. That is the
      comparison; a repository without them can try greenlight, but can't measure it.
- [ ] Record the versions it uses, because greenlight reproduces specific ones:
  - detekt: greenlight follows **2.0.0-alpha.7** (and compose-rules 0.6.8, which is built for
    alpha.6). A configuration written for **2.0.0-alpha.5** is read as alpha.5 reads it with
    `[detekt] config-version = "2.0.0-alpha.5"`: alpha.5's rule sets and its default-active rules
    (the rules themselves still behave as in alpha.7; see `docs/KNOWN-GAPS.md`). Other alphas are
    not supported. A repository on detekt 1.x has renamed rules and option keys; note them, since
    each difference will show up in step 4.
  - AGP / lint: greenlight follows lint **9.6** (AGP 9.6). Older lint has fewer checks and a few
    different messages.
  - Plugins: detekt plugins (compose-rules, its own rules), and lint checks from libraries
    (`lint.jar` in AARs: Compose, lifecycle, …) and from the repository (`lintChecks project(...)`).
- [ ] Record how big it is: Kotlin files and lines, resource XML files, modules
      (`greenlight check . --no-baseline --stats --quiet` prints the counts).

## 2. Measure what it costs today

- [ ] From CI history: the durations of the detekt job and the lint job over the last 10–20 runs
      (median, min, max).

      gh run list --repo OWNER/REPO --workflow CI --limit 20 --json databaseId,conclusion
      gh run view RUN_ID --repo OWNER/REPO --json jobs --jq '.jobs[] | [.name, .startedAt, .completedAt] | @tsv'

- [ ] Locally, cold, the way CI runs them: a fresh clone, dependencies already downloaded,
      then `./gradlew <detekt task> --no-daemon --no-build-cache --no-configuration-cache` and the
      same for the lint task, three times each; record wall time. `bench/cold.sh` in greenlight does
      exactly this (on a scratch clone: it deletes `build/`, `.gradle/` and `.kotlin/`).
- [ ] The target: greenlight's wall time at most 10% of the detekt and lint jobs' combined.

## 3. Install and configure greenlight

- [ ] Get the release binary (e.g. `v0.6.2` or `latest`):
      `brew tap aglose/tap && brew trust aglose/tap && brew install --cask greenlight` (macOS),
      `curl -fsSL https://github.com/aglose/greenlight/releases/latest/download/install.sh | sh` (Linux and macOS),
      `irm https://github.com/aglose/greenlight/releases/latest/download/install.ps1 | iex` (Windows), or
      `gh release download v0.6.2 --repo aglose/greenlight --pattern 'greenlight-<target>.tar.gz'`.
      Or build from source: `cargo install --git https://github.com/aglose/greenlight` (or
      `cargo build --release` in a clone of greenlight).
- [ ] `greenlight init` at the repository root writes a first `greenlight.toml` from what the
      repository has (its detekt YAML and detekt version, a `lint.xml` greenlight would not
      otherwise read, whether ktlint runs, `minSdk`), with a comment on each choice, and prints the command that
      takes over its baselines (step 5). Record what it found, then check each choice against the
      build, as below; what it cannot see (a convention plugin's settings, several detekt runs)
      is yours to add.
- [ ] Review `greenlight.toml` against what its build already says:
  - `include` / `exclude`: the source sets its detekt task checks (its `detekt { source = … }`),
    plus `**/res/**/*.xml` and `**/AndroidManifest.xml` for lint.
  - `[detekt] config`: its detekt YAML, unchanged; `build-upon-default-config` as its build sets it;
    `config-version = "2.0.0-alpha.5"` if that is its detekt version. A stderr warning names each
    rule the YAML configures under a rule set it is not in for that version (its settings there are
    not read).
  - `[lint] config`: its `lint.xml`; `min-sdk` (and `target-sdk`) from its Gradle files;
    `check-test-sources` if its lint options turn that on.
  - Its custom detekt rules and repository lint checks: list them for step 9.
- [ ] `greenlight check . --no-baseline --stats` runs without errors. Record the time and the
      count of findings.

## 4. Check fidelity against the real tools on this repository

- [ ] Make the oracles: the real tools' reports, every finding, no baseline.
  - detekt: its own task with the baseline removed (or the detekt CLI with its config and
    plugins), checkstyle XML report.
  - lint: its lint task with the baseline removed (`lint { baseline = … }` commented out, in a
    scratch clone), XML report; with several modules, merge the per-module reports' `<issue>`s
    into one file.
- [ ] Compare:

      greenlight parity . --detekt-report detekt.xml --examples --all
      greenlight parity . --lint-report lint-results.xml --examples --all

  `--lint-report` repeats, one per module's report; a lint baseline can stand in for a report
  (`--lint-report app/lint-baseline.xml --lint-report core/lint-baseline.xml`): its paths are
  read from its own directory, and an entry without a line is matched by its line's text
  (`errorLine1`), so a baseline older than the code shows as missed where that line changed.

- [ ] Every rule greenlight implements is `exact`. For each one that `DIFFERS`:
  - reduce the difference to the smallest Kotlin or XML file that shows it;
  - run the real tool on it to confirm;
  - add it as a fixture in greenlight (`tests/fixtures/…`, with the real tool's `expected.xml`) and
    fix the rule or the parser until `scripts/verify.sh` is green again;
  - file it in greenlight's issues if it can't be fixed now.
- [ ] Record the rules marked `not implemented` that had findings. These need types: they are
      the deep tier (step 8).
- [ ] Record the parity table (rules compared, exact, findings matched / missed / extra) for the
      write-up.

## 5. Move the baseline

- [ ] `greenlight baseline . --baseline greenlight-baseline.txt` records today's findings. If the
      repository has detekt, lint or ktlint baselines, take them over instead with the
      `greenlight baseline --import …` command `greenlight init` printed (README, "Taking over
      existing baselines"), and record its report: entries matched, kept, and matched nothing.
- [ ] The counts agree with the repository's own detekt and lint baselines for the rules greenlight
      runs (a mismatch means step 4 is not done).
- [ ] `greenlight check .` exits 0 on the default branch.
- [ ] Introduce a known violation on a branch (a magic number, a hard-coded string in a layout);
      `greenlight check .` reports it, and only it.

## 6. Measure greenlight

- [ ] Cold on a CI runner: a job that checks out the repository, downloads greenlight and runs
      `greenlight check . --stats`; record the step's duration and greenlight's own timing over several
      runs.
- [ ] Locally, cold and warm (`greenlight check . --stats`, five runs).
- [ ] Compare with step 2. Record the table: tool, job wall time, greenlight wall time, ratio.

## 7. Run it in CI next to the existing jobs (shadow mode)

- [ ] Add the job, not required at first. Either from a release, with the action (the
      repository is public, so the job's own `GITHUB_TOKEN` reads its releases; no secret needed):

      greenlight:
        runs-on: ubuntu-latest
        timeout-minutes: 5
        steps:
          - uses: actions/checkout@v7
          - uses: aglose/greenlight@vX.Y.Z
            id: greenlight
            with:
              version: vX.Y.Z
              # working-directory: android   # if the project is not at the repository root

      The action caches the binary and the libraries' type index between runs (see the README's
      "GitHub Action" section for its inputs, outputs and the SARIF / Code Scanning set-up).
      Record `steps.greenlight.outputs.findings-count` next to the step's duration for step 6.

      or built from a pinned commit and cached under it (no release needed; one cold build per
      commit, a cache restore after that): copy the `greenlight` job of HomeSafe's
      `.github/workflows/ci.yml`. Keep the job out of the required checks while it shadows.

- [ ] With `.greenlight/model` in the job (step 8's typed rules): its paths are portable
      (`$GRADLE_USER_HOME`, `$ANDROID_HOME`, `$JAVA_HOME`, `$ROOT`), so the model can be cached keyed on the
      build files' hash and restored on any runner; record whether a restored model was used
      (`--stats`, no "out of date" warning) or `--require-model` passes.
- [ ] For a week or ~20 pull requests, compare each pull request's greenlight annotations with its
      detekt and lint results. Any finding one reports and the other doesn't is a step-4 bug.

## 8. Split the fast gate from the deep tier

- [ ] Make greenlight the required pull-request check.
- [ ] Keep the real detekt (with type resolution) and lint running where time matters less: on
      `main`, nightly, in a merge queue, or in the job that already builds the APK. Upload their XML
      reports as artifacts.
- [ ] For lint, let it run only what greenlight does not: `greenlight rules --lint-handoff --output
      greenlight-lint.init.gradle`, then `./gradlew lintDebug -I greenlight-lint.init.gradle`. Record
      the `lintDebug` time with and without the init script, and which ids stayed with lint (the
      notes in the generated file). Make it with the model and classpath the fast job has, and
      add `lint<Flavor>Debug` / `lint` for flavored and `com.android.lint` modules.
- [ ] Gate the deep job on the reports alone: `greenlight check . --imported-only --require-imports
      --import-lint '**/build/reports/lint-results*.xml'` (`--import-detekt` and
      `--import-ktlint` likewise). Both jobs use the one `greenlight-baseline.txt`: write it once
      with the reports (`greenlight baseline . --import-lint ...`), and check that the fast job's
      `check --strict` and `baseline` leave the imported entries (marked `@lint`, `@detekt`,
      `@ktlint`) alone. Do it on the checkout the tools ran on: a report of an older commit does not
      line up. The recipe, with CI YAML for both jobs, is in `docs/CUSTOM-RULES.md`, "Two jobs, one
      baseline" (and "One baseline, one gate" for `[import]` in a single job).

## 9. Custom rules

- [ ] Rules in jars (`detektPlugins`, `lintChecks`) that are not ported yet: run only them in the deep
      tier and import their reports
      ([CUSTOM-RULES.md, section 4](CUSTOM-RULES.md#4-rules-you-already-have-as-jars)).
- [ ] Port the repository's own detekt rules and lint checks: as a YAML rule pack where patterns
      can express them, otherwise as a Rust rule crate or plugin.
- [ ] Each one is exact against the original on a fixture (`greenlight parity` with the original's
      report), and its examples pass (`greenlight test-rules`).

## 10. Write it up

- [ ] Versions (repository, detekt, AGP, greenlight), size of the codebase.
- [ ] The timing table from step 6 against step 2.
- [ ] The parity table from step 4, and what stayed in the deep tier, with reasons.
- [ ] Every greenlight bug found, with its fixture and fix (or open issue).
- [ ] Recommendation: replace, shadow longer, or stop, and why.

## Exit criteria

Stop and go back to greenlight if any of these happens: a rule greenlight implements differs from the
original on this repository and can't be fixed quickly; greenlight misses a finding the existing jobs
catch on a real pull request; or greenlight is not at least 10× faster than the jobs it replaces.
