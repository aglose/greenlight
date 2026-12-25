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
| `tests/fixtures/lint-types/` (all Android/Compose lint) | 549 | 22,315+ | 4,346 | 0 | 100.00% | 83.70%+ |
| — `CompileTimeConstant` | 6 | 323 | 25 | 0 | 100.00% | **92.82%** |
| — `ThreadConstraint` / `StaticInitializerThreadConstraint` | 6 | 271 | 22 | 0 | 100.00% | **92.49%** |
| — Compose runtime checks (all 9 runtime modules) | 9 suites | 1,729 | 53 | 0 | 100.00% | **97.03%** |
| `tests/fixtures/types/` (all typed detekt) | 102 | 5,160 | 453 | 0 | 100.00% | 91.93% |
| — `Deprecation` | 1 | 255 | 20 | 0 | 100.00% | **92.73%** |
| `tests/fixtures/lint/` (syntactic Android lint) | 1,208 | exact | 0 | 0 | 100.00% | 100.00% |
| `tests/fixtures/detekt/` (syntactic detekt) | 552 | exact | 0 | 0 | 100.00% | 100.00% |
| `tests/fixtures/ktlint/` (ktlint 1.8.0) | 219 | exact | 0 | 0 | 100.00% | 100.00% |
