# Public OSS Parity & Performance Scorecard

This document records reproducible precision, recall, wall-time, and peak-memory measurements of
`greenlight` against real upstream `ktlint`, `detekt`, and Android `lint` reports (`tools/ci/scorecard.sh`).

## Running the Scorecard

```bash
cargo build --release
tools/ci/scorecard.sh \
  --repo /path/to/android-project \
  --name MyApp \
  --detekt-report 'build/reports/detekt/*.xml' \
  --ktlint-report 'build/reports/ktlint/**/*.xml' \
  --lint-report 'app/build/reports/lint-results-debug.xml' \
  --json scorecard.json
```

Pass `--detekt-type-resolution off` when comparing against plain `./gradlew detekt` (without type
resolution), or generate `.greenlight/model` first when comparing against `detektMain` / `lintDebug`.

## Measured Held-Out OSS Parity (`v0.6.1` release binary, Apple M4 Pro 12-core)

Upstream baselines: `detekt 2.0.0-alpha.7` (all rules, syntactic) and `ktlint 1.8.0`.
Thunderbird Android and Pocket Casts are held-out repositories not used during rule tuning.

| Project | Kotlin Files | Tool | Matched | Missed | Extra | Precision | Recall | Wall | Peak RSS |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| Thunderbird Android | 3,602 | detekt | 17,177 | 0 | 0 | 100.00% | 100.00% | 640 ms | — |
| Thunderbird Android | 3,602 | ktlint | 26,714 | 7 | 0 | 100.00% | 99.97% | (combined) | — |
| Pocket Casts | 2,566 | detekt | 36,427 | 0 | 0 | 100.00% | 100.00% | 880 ms | — |
| Pocket Casts | 2,566 | ktlint | 40,432 | 11 | 0 | 100.00% | 99.97% | (combined) | — |
| HomeSafe | 1,301 | detekt | 32,441 | 0 | 0 | 100.00% | 100.00% | 160–200 ms | ~50 MB |
| HomeSafe | 1,301 | ktlint | 110 | 0 | 0 | 100.00% | 100.00% | (combined) | ~50 MB |

For comparison on HomeSafe (same machine, cold JVM CLIs): `ktlint 1.8.0` took `9.8–10.9 s` (~560 MB),
and `detekt 2.0.0-alpha.7` (no types) took `24.5–25.1 s` (0.8–1.1 GB).

## Android Lint & Detekt Typed Oracle Corpora (`tests/lint_types.rs` & `tests/fixtures.rs`)

Measured against real AGP / lint `9.6` (Android SDK 35 + Compose/AndroidX) and `detekt 2.0.0-alpha.7`
`expected.xml` reports:

| Corpus | Fixtures | Matched | Missed (`missed.txt`) | Extra (Over-Reports) | Precision | Recall |
|---|---:|---:|---:|---:|---:|---:|
| `tests/fixtures/lint-types/` (Android/Compose lint) | 549 | 22,251 | 4,410 | 0 | 100.00% | 83.46% |
| `tests/fixtures/types/` (typed detekt) | 102 | 5,160 | 453 | 0 | 100.00% | 91.93% |
| `tests/fixtures/lint/` (syntactic Android lint) | 1,179 | exact | 0 | 0 | 100.00% | 100.00% |
| `tests/fixtures/detekt/` (syntactic detekt) | 552 | exact | 0 | 0 | 100.00% | 100.00% |
| `tests/fixtures/ktlint/` (ktlint 1.8.0) | 219 | exact | 0 | 0 | 100.00% | 100.00% |
