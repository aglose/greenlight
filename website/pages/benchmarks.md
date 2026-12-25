---
title: Parity & Benchmarks
---

<div class="page-hero" markdown>

# Parity & Benchmarks

<p class="lead">What fits between edits, and what belongs in CI? We measured local command time, full scans, and Gradle builds. Agent inference is outside these timings. For each upstream comparison, check both the timing and the findings.</p>

</div>

## Can a local agent check finish under 200 ms? { #agent-loop }

**Yes, for the focused Kotlin check we measured.** All 50 runs finished under 200 ms.
When we enabled Android lint checks that read the whole project, none did. Passing a
single path limits the findings you see. Rules that depend on other files can still read them.

| One Kotlin file per invocation | Median | p95 | Slowest | Under 200 ms |
|---|---:|---:|---:|---:|
| File-local detekt, compose-rules and ktlint | 23.7 ms | **24.4 ms** | 25.0 ms | 50/50 |
| Same configuration with Android lint enabled | 470.2 ms | **501.8 ms** | 620.2 ms | 0/50 |

Both commands used `--no-types --ktlint --format agent` on the same synthetic Android app
with **400 modules and 11,087 main Kotlin files**. The focused configuration disabled
Android lint. Each invocation launched a fresh greenlight v0.6.3 release binary on a 12-core
Apple M4 Pro running macOS 26.1. Wall time includes startup, configuration, analysis and
collecting the report. It excludes editing, applying fixes, building the app, MCP transport
and any LLM request. Your hardware, repository and enabled rules will affect the result.

We used the generator’s ten selected Kotlin files. For each, the benchmark creates a temporary
sibling copy with a deliberate empty function and requires the corresponding diagnostic.
After a warm-up round, it alternates command order across five measured rounds. The p95 is
the 48th fastest of 50 runs. See the [agent setup](agents-and-editors.md#after-edit) to
try the same approach on your app.

### Reproduce the one-file benchmark

With JDK 21, Android SDK platform 35 and the repository’s
[benchmark prerequisites](https://github.com/aglose/greenlight/tree/main/bench/synth)
available, run from the greenlight checkout with a fresh output directory.

```bash
cargo build --locked --release --bin greenlight
tools/ci/lint-classpath.sh
python3 bench/synth/gen.py --strict --out work/synth-400
python3 bench/synth/agent.py --binary target/release/greenlight --project work/synth-400
```

## Held-out OSS parity & speed (Apple M4 Pro, 12 cores)

Upstream baselines: `detekt 2.0.0-alpha.7` (all rules, syntactic), `ktlint 1.8.0`, and AGP `lintDebug` (`lint 9.6.0-alpha08`). All timings use a release binary (`cargo build --release`).

| Project (Pinned Commit) | Scope | Tool | Matched | Missed | Extra | Precision | Recall | Wall | Peak RSS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| **Thunderbird Android** | 3,602 `.kt` | detekt | 17,177 | 0 | **0** | **100.00%** | **100.00%** | 640 ms | — |
| **Thunderbird Android** | 3,602 `.kt` | ktlint | 26,714 | 7 | **0** | **100.00%** | 99.97% | *(combined)* | — |
| **Pocket Casts** | 2,566 `.kt` | detekt | 36,427 | 0 | **0** | **100.00%** | **100.00%** | 880 ms | — |
| **Pocket Casts** | 2,566 `.kt` | ktlint | 40,432 | 11 | **0** | **100.00%** | 99.97% | *(combined)* | — |
| **Element X Android** (`79b83b25`) | `:features:messages:impl` | lint (`lintDebug`) | 68 | 0 | **0** | **100.00%** | **100.00%** | 3.07 s | 576 MB |
| **Element X Android** (`79b83b25`) | `:libraries:designsystem` | lint (`lintDebug`) | 10 | 0 | **0** | **100.00%** | **100.00%** | 3.15 s | 554 MB |
| **HomeSafe** (`6f32fc3b`) | `:androidApp` (full `lintDebug`) | lint (`lintDebug`) | 163 | 6 | **0** | **100.00%** | **96.45%** | **478 ms** | 277 MB |
| **HomeSafe** (`6f32fc3b`) | 1,301 `.kt` | detekt | 32,441 | 0 | **0** | **100.00%** | **100.00%** | 160–200 ms | ~50 MB |
| **HomeSafe** (`6f32fc3b`) | 1,301 `.kt` | ktlint | 110 | 0 | **0** | **100.00%** | **100.00%** | *(combined)* | ~50 MB |

For comparison on HomeSafe (`6f32fc3b`, same machine): `./gradlew :androidApp:lintDebug` took **160 s** (`2m 40s`) vs. **478 ms** in `greenlight` (**335x faster**); cold JVM `ktlint 1.8.0` took **9.8–10.9 s** (~560 MB RSS), and `detekt 2.0.0-alpha.7` took **24.5–25.1 s** (0.8–1.1 GB RSS).

---

## `ktlint 1.8.0 -F` inter-formatter churn test

Measured on all 1,301 `.kt` files of `homesafe-corpus` (`6f32fc3b`) forced to `ktlint_code_style = ktlint_official` and `max_line_length = 120`:

| Direction | Files Tested | Files Modified on Follow-Up | Churn |
|---|---:|---:|---:|
| `greenlight fix` → `ktlint 1.8.0 -F` | 1,301 | **0** | **0.00%** |
| converged `ktlint 1.8.0 -F` → `greenlight fix` | 1,301 | **0** | **0.00%** |

One-shot `greenlight fix` leaves **0** auto-correctable `ktlint 1.8.0` violations (vs. 3 left by `ktlint -F` itself at its `MAX_FORMAT_RUNS = 3` cap) and neither formatter rewrites the other's output.

---

## Piggybacked model & Gradle Isolated Projects benchmark

Measured on the 22-module `homesafe-corpus` Android build (`6f32fc3b`) under **Gradle 9.9.3 with Isolated Projects enabled** (`org.gradle.unsafe.isolated-projects=true`):

- Baseline `./gradlew :androidApp:compileDebugKotlin`: **82.94 s** cold / **1.15 s** warm.
- Piggybacked `:androidApp:compileDebugKotlin` (1st run, exports all 17 modules / 16 Android): **8.26 s** (**+7.11 s** overhead, **0 Isolated Projects violations**).
- Warm piggybacked `:androidApp:compileDebugKotlin` (Configuration Cache hit): **0.73 s** (**~0 s** overhead).
- `greenlight model --ingest <outDir>`: **81.5 ms** (writes `greenlight-model v2` with 17 modules, 16 Android, 87 compile classpaths, and 282 resolved libraries).

---

## Oracle fixture corpora

Measured against real AGP / Android lint `9.6` (Android SDK 35 + Compose/AndroidX) and `detekt 2.0.0-alpha.7` `expected.xml` reports:

| Corpus / Rule | Fixtures | Matched | Missed (`missed.txt`) | Extra | Precision | Recall |
|---|---:|---:|---:|---:|---:|---:|
| `tests/fixtures/lint-types/` (all typed Android & Compose lint) | 549 | 22,315+ | 4,346 | **0** | **100.00%** | 83.70%+ |
| — `CompileTimeConstant` | 6 | 323 | 25 | **0** | **100.00%** | **92.82%** |
| — `ThreadConstraint` / `StaticInitializerThreadConstraint` | 6 | 271 | 22 | **0** | **100.00%** | **92.49%** |
| — Compose runtime checks (all 9 runtime modules) | 9 suites | 1,729 | 53 | **0** | **100.00%** | **97.03%** |
| `tests/fixtures/types/` (all typed detekt) | 102 | 5,160 | 453 | **0** | **100.00%** | 91.93% |
| — `Deprecation` | 1 | 255 | 20 | **0** | **100.00%** | **92.73%** |
| `tests/fixtures/lint/` (syntactic Android lint) | 1,208 | exact | 0 | **0** | **100.00%** | **100.00%** |
| `tests/fixtures/detekt/` (syntactic detekt & compose-rules) | 552 | exact | 0 | **0** | **100.00%** | **100.00%** |
| `tests/fixtures/ktlint/` (ktlint 1.8.0) | 219 | exact | 0 | **0** | **100.00%** | **100.00%** |

---

## Reproducing the scorecard on your own repo

```bash
greenlight parity . \
  --detekt-report '**/build/reports/detekt/*.xml' \
  --ktlint-report '**/build/reports/ktlint/**/*.xml' \
  --lint-report '**/build/reports/lint-results-debug.xml' \
  --baseline greenlight-baseline.txt \
  --json --output parity-scorecard.json
```

Or run the bundled scorecard harness directly:

```bash
tools/ci/scorecard.sh \
  --repo /path/to/android-project \
  --target features/messages/impl \
  --name "MyApp" \
  --detekt-report 'build/reports/detekt/*.xml' \
  --ktlint-report 'build/reports/ktlint/**/*.xml' \
  --lint-report 'features/messages/impl/build/reports/lint-results-debug.xml' \
  --json scorecard.json
```
