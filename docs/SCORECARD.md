# Public OSS Parity & Performance Scorecard

This document records reproducible precision, recall, wall-time, peak-memory, formatter-churn, and
Gradle piggyback measurements of `greenlight` against real upstream `ktlint`, `detekt`, and Android
`lint` reports (`tools/ci/scorecard.sh`).

## Running the Scorecard

```bash
cargo build --release
tools/ci/scorecard.sh \
  --repo /path/to/android-project \
  --target features/messages/impl \
  --name "MyApp (:features:messages:impl)" \
  --detekt-report 'build/reports/detekt/*.xml' \
  --ktlint-report 'build/reports/ktlint/**/*.xml' \
  --lint-report 'features/messages/impl/build/reports/lint-results-debug.xml' \
  --json scorecard.json
```

Pass `--detekt-type-resolution off` when comparing against plain `./gradlew detekt` (without type
resolution), or generate `.greenlight/model` first when comparing against `detektMain` / `lintDebug`.

## Release measurements on JDK 21

The [release workflow](../.github/workflows/scorecard.yml) runs one isolated job per
project on publication. It installs the published binary with checksum verification.
A manual dispatch builds the selected ref. Each job writes the Markdown table to the
job summary and retains Markdown and JSON as workflow artifacts for 90 days.
The [runner](../tools/ci/oss_scorecard.py) pins the commit and archive SHA-256.

| Source | Module | Variant | Upstream lint |
|---|---|---|---|
| [FossifyOrg/Commons `dc33ebc5`](https://github.com/FossifyOrg/Commons/tree/dc33ebc5ed3c2871b670098d40f93b1f9a20c32d) | `commons` | debug | lint 9.4.1 |
| [FossifyOrg/File-Manager `80b4f729`](https://github.com/FossifyOrg/File-Manager/tree/80b4f729c806a988db91a154e4dd7707f848e6c0) | `app` | fossDebug | lint 9.4.1 |
| [element-hq/element-x-android `79b83b25`](https://github.com/element-hq/element-x-android/tree/79b83b25962c3c209395c9f0e85010cdece2ff1b) | `libraries/designsystem` | debug | lint 9.3.2 |

To reproduce, use a disposable runner with JDK 21, Android SDK platforms 35 and 36,
Gradle 9.9.3, Python 3.9+ and a release build. The runner executes the pinned projects'
Gradle scripts. Keep credentials out of its environment.

```sh
for project in commons files element; do
  python3 tools/ci/oss_scorecard.py "$project" --bin target/release/greenlight --out target/scorecard
done
```

The following local run used the pre-1.0 release build on Apple M4 Pro. Wall time
and peak RSS measure a single Greenlight parity process, excluding upstream builds.
Detekt 2.0.0-alpha.7 uses all rules without type resolution. Ktlint 1.8.0 reads the
project's EditorConfig. Both examine `src/main` Kotlin files. Lint uses the module's
debug variant and requires the exported compile classpath. To expose existing debt,
the temporary Fossify copies disable their lint baselines and allow lint to finish
with errors.

| Project | Tool | Matched | Missed | Extra | Precision | Recall | Exact rules | Wall | Peak RSS |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| FossifyOrg/Commons | detekt | 4998 | 0 | 0 | 100.00% | 100.00% | 59/59 | 52 ms | 19.0 MB |
| FossifyOrg/Commons | ktlint | 4146 | 0 | 0 | 100.00% | 100.00% | 43/43 | 23 ms | 21.0 MB |
| FossifyOrg/Commons | lint | 1046 | 210 | 4 | 99.62% | 83.28% | 32/49 | 752 ms | 477.2 MB |
| FossifyOrg/File-Manager | detekt | 521 | 0 | 0 | 100.00% | 100.00% | 36/36 | 14 ms | 11.0 MB |
| FossifyOrg/File-Manager | ktlint | 670 | 0 | 0 | 100.00% | 100.00% | 27/27 | 11 ms | 12.8 MB |
| FossifyOrg/File-Manager | lint | 75 | 29 | 1 | 98.68% | 72.12% | 8/17 | 295 ms | 161.3 MB |
| element-hq/element-x-android | detekt | 1278 | 0 | 0 | 100.00% | 100.00% | 23/23 | 20 ms | 11.7 MB |
| element-hq/element-x-android | ktlint | 0 | 0 | 0 | — | — | 0/0 | 12 ms | 13.0 MB |
| element-hq/element-x-android | lint | 10 | 0 | 0 | 100.00% | 100.00% | 5/5 | 1406 ms | 668.7 MB |

“Matched” counts findings at the same rule, file and line among active rules. Exact
rules must also agree on column, message and severity. An empty denominator produces
a dash and JSON `null`. Element X had no ktlint findings in this module. The
[known gaps](KNOWN-GAPS.md#adversarial-lint-audits) include the five extra lint
findings. These results cover the named modules only.

## HomeSafe pull requests

The [HomeSafe benchmark](../bench/homesafe/README.md) measures the default source
check including process startup and baseline processing. Each snapshot must match
the pinned v0.5.1 diagnostics before timing. In the 32-pair M4 Pro run, all seven
had 3,401 identical unfiltered findings and eight remaining warnings. The percentage
is calculated from paired ratios, independently for each snapshot.

| HomeSafe PR | Findings | Base | Candidate | Time saved | Gate |
|---|---:|---:|---:|---:|---|
| #410 | 3401 | 160.6 ms | 107.6 ms | 34.32% | pass |
| #411 | 3401 | 159.0 ms | 106.1 ms | 33.96% | pass |
| #413 | 3401 | 161.8 ms | 108.9 ms | 32.12% | pass |
| #412 | 3401 | 161.6 ms | 108.7 ms | 31.31% | pass |
| #384 | 3401 | 160.7 ms | 109.2 ms | 32.76% | pass |
| #416 | 3401 | 159.9 ms | 107.9 ms | 32.80% | pass |
| #417 | 3401 | 160.1 ms | 107.5 ms | 33.16% | pass |

The Greenlight pull request workflow repeats the comparison on Ubuntu 24.04.
This does not measure setup, downloaded artifacts or the separate Gradle lint job.

## Measured Held-Out OSS Parity (Apple M4 Pro 12-core)

Upstream baselines: `detekt 2.0.0-alpha.7` (all rules, syntactic), `ktlint 1.8.0`, and AGP `lintDebug`
(`lint 9.6.0-alpha08`). Thunderbird Android, Pocket Casts, and Element X Android are public OSS
repositories. All timings below use a release binary (`cargo build --release`).

| Project (Pinned Commit) | Scope | Tool | Matched | Missed | Extra | Precision | Recall | Wall | Peak RSS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| Thunderbird Android | 3,602 `.kt` | detekt | 17,177 | 0 | 0 | 100.00% | 100.00% | 640 ms | — |
| Thunderbird Android | 3,602 `.kt` | ktlint | 26,714 | 7 | 0 | 100.00% | 99.97% | (combined) | — |
| Pocket Casts | 2,566 `.kt` | detekt | 36,427 | 0 | 0 | 100.00% | 100.00% | 880 ms | — |
| Pocket Casts | 2,566 `.kt` | ktlint | 40,432 | 11 | 0 | 100.00% | 99.97% | (combined) | — |
| Element X Android (`79b83b25`) | `:features:messages:impl` | lint (`lintDebug`) | 68 | 0 | 0 | 100.00% | 100.00% | 3.07 s | 576 MB |
| Element X Android (`79b83b25`) | `:libraries:designsystem` | lint (`lintDebug`) | 10 | 0 | 0 | 100.00% | 100.00% | 3.15 s | 554 MB |
| HomeSafe (`6f32fc3b`) | `:androidApp` (full `lintDebug`) | lint (`lintDebug`) | 163 | 6 | 0 | 100.00% | 96.45% | **478 ms** | 277 MB |
| HomeSafe (`6f32fc3b`) | 1,301 `.kt` | detekt | 32,441 | 0 | 0 | 100.00% | 100.00% | 160–200 ms | ~50 MB |
| HomeSafe (`6f32fc3b`) | 1,301 `.kt` | ktlint | 110 | 0 | 0 | 100.00% | 100.00% | (combined) | ~50 MB |

For comparison on HomeSafe (`6f32fc3b`, same machine):
- `./gradlew :androidApp:lintDebug` took **160 s** (`2m 40s`) vs. **478 ms** in `greenlight` (**335x faster**),
  reproducing **163 / 169** findings (`18 / 21` rules exact on line, column, and message, `0` extra).
- Cold JVM CLIs: `ktlint 1.8.0` took `9.8–10.9 s` (~560 MB), and `detekt 2.0.0-alpha.7` (no types)
  took `24.5–25.1 s` (0.8–1.1 GB).

## `ktlint 1.8.0 -F` Inter-Formatter Churn Stress Test (`ktlint_official`, 120 columns)

Measured on all 1,301 `.kt` files of `homesafe-corpus` (`6f32fc3b`) forced to `ktlint_code_style = ktlint_official`
and `max_line_length = 120`:

| Direction | Files Tested | Files Modified on Follow-Up | Churn |
|---|---:|---:|---:|
| `greenlight fix` -> `ktlint 1.8.0 -F` | 1,301 | **0** | **0.00%** |
| converged `ktlint 1.8.0 -F` -> `greenlight fix` | 1,301 | **0** | **0.00%** |

When formatting raw unformatted source in one shot, `greenlight fix` leaves **0** auto-correctable
`ktlint 1.8.0` violations (vs. 3 left behind by `ktlint 1.8.0 -F` itself at its `MAX_FORMAT_RUNS = 3`
cap on `multiline-expression-wrapping`) and **10 fewer** non-autocorrectable wrapping/line-length
violations than `ktlint 1.8.0 -F`, while achieving **`0.00%` churn (`0/1,301` files modified)** on a
follow-up `ktlint 1.8.0 -F` pass. Adding `standard:wrapping` to `MULTI_STEP` eliminated 14 of 17
cases where greenlight previously over-wrapped short inner calls inside long outer calls.

## Piggybacked Model & Gradle Isolated Projects Benchmark

Measured on the 22-module `homesafe-corpus` Android build (`6f32fc3b`) running **Gradle 9.9.3 with
Isolated Projects enabled** (`org.gradle.unsafe.isolated-projects=true`):

| Run | Wall Time | Overhead vs. Warm Baseline | Isolated Projects Violations |
|---|---:|---:|---:|
| Baseline `./gradlew :androidApp:compileDebugKotlin` (cold) | 82.94 s | — | 0 |
| Baseline `./gradlew :androidApp:compileDebugKotlin` (warm) | 1.15 s | — | 0 |
| Piggybacked `:androidApp:compileDebugKotlin` (1st run, exports all 17 modules / 16 Android) | **8.26 s** | **+7.11 s** (`<10 s` target) | **0** |
| Piggybacked `:androidApp:compileDebugKotlin` (warm, Configuration Cache hit) | **0.73 s** | **~0 s** | **0** |
| `greenlight model --ingest <outDir>` (17 modules, 16 Android, 87 compile classpaths, 282 libs) | **81.5 ms** | — | — |

## Android Lint & Detekt Typed Oracle Corpora (`tests/lint_types.rs` & `tests/fixtures.rs`)

Measured against real AGP / lint `9.6` (Android SDK 35 + Compose/AndroidX) and `detekt 2.0.0-alpha.7`
`expected.xml` reports:

| Corpus / Rule | Fixtures | Matched | Missed (`missed.txt`) | Extra (Over-Reports) | Precision | Recall |
|---|---:|---:|---:|---:|---:|---:|
| `tests/fixtures/lint-types/` (all Android/Compose lint) | 555 | 22,378 | 4,295 | 0 | 100.00% | 83.90% |
| — `CompileTimeConstant` | 6 | 323 | 25 | 0 | 100.00% | **92.82%** |
| — `ThreadConstraint` / `StaticInitializerThreadConstraint` | 6 | 271 | 22 | 0 | 100.00% | **92.49%** |
| — Compose runtime checks (all 9 runtime modules) | 9 suites | 1,729 | 53 | 0 | 100.00% | **97.03%** |
| `tests/fixtures/types/` (all typed detekt) | 102 | 5,160 | 453 | 0 | 100.00% | 91.93% |
| — `Deprecation` | 1 | 255 | 20 | 0 | 100.00% | **92.73%** |
| `tests/fixtures/lint/` (syntactic Android lint) | 1,193 | exact | 0 | 0 | 100.00% | 100.00% |
| `tests/fixtures/detekt/` (syntactic detekt) | 552 | exact | 0 | 0 | 100.00% | 100.00% |
| `tests/fixtures/ktlint/` (ktlint 1.8.0) | 219 | exact | 0 | 0 | 100.00% | 100.00% |
