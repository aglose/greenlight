# Synthetic monorepo benchmark

A generated Android monorepo shaped like a large Hilt + KSP + Compose app, and a runner that
compares two greenlight binaries on it. CI runs it nightly and on pull requests labelled `perf`
(`.github/workflows/perf.yml`); docs/PLAN.md's speed rules are what it guards.

## Run it locally

```sh
# 1. The libraries the generated model points at (once; they land in target/ci-libs)
export ANDROID_HOME=~/Library/Android/sdk          # needs platforms/android-35
tools/ci/lint-classpath.sh                         # also runs tools/ci/classpath.sh

# 2. The project (~25 s, ~370 MB; never commit it)
python3 bench/synth/gen.py --strict --out /tmp/synth-400    # --modules 400 --seed 1 are the defaults

# 3. Two release builds, e.g. main and your branch
git worktree add /tmp/gl-base origin/main && (cd /tmp/gl-base && cargo build --release --bin greenlight)
cargo build --release --bin greenlight

# 4. Interleaved rounds, BASE vs HEAD
python3 bench/synth/run.py --base /tmp/gl-base/target/release/greenlight \
  --head target/release/greenlight --project /tmp/synth-400 --markdown /tmp/perf.md
```

`--rounds` (default 10), `--warmup` (1), `--scenarios full,no-types,...`, `--threshold` (0.05),
`--budget-seconds` (includes warmup and confirmation rounds, with a 180-second limit per invocation),
`--threads N` and `--json FILE` are the useful knobs. With BASE = HEAD (the same binary twice),
every ratio should land within a few percent of 1.000 and the run should pass: a quick check of the
machine's noise.

To request it on a pull request, add the **`perf`** label. It then runs again on every push to the
PR while the label is on (not on drafts). It can also be started by hand (Actions → Perf → Run
workflow) with any two refs, the module count, rounds and threshold.

## What gen.py writes

Deterministic for a given `--modules` and `--seed` (a module's content depends only on the seed
and its own path). At the default 400 modules:

| | |
|---|---|
| modules | 1 app, 1 `com.android.test` benchmark, 34 Android core + 2 JVM core, 68 JVM domain, 69 data, 100 feature api + 100 feature impl + 25 feature testing |
| hand-written | ~11,100 main Kotlin files, ~2,100 unit-test and ~270 androidTest files (~634k lines), 29 checked-in generated files, ~1,060 resources and manifests, 404 build scripts, a 9-file `build-logic` included build |
| generated under `build/` | ~24,800 sources (~1.07M lines) for the debug and release variants: Dagger/Hilt Java from KSP (`*_Factory`, `*_MembersInjector`, `*_HiltModules*`, `Hilt_*`, `*_GeneratedInjector`, `hilt_aggregated_deps`, module `*_Provide*Factory`, assisted and HiltWorker factories), Room `*_Impl` and Moshi `*JsonAdapter` Kotlin from KSP, the same on kapt for the 26 kapt modules (plus `kaptKotlin` and `tmp/kapt3/stubs`), the app's Hilt component sources (`*_HiltComponents`, `Dagger*_SingletonC`), `BuildConfig`, `resValues` |
| build noise | ~22,900 more files: `.class` files, `R.txt`, merged manifests, KSP/kapt caches, an APK |

The rest: `settings.gradle.kts` with `includeBuild("build-logic")` and convention plugins (Kotlin
DSL); `gradle/libs.versions.toml` (AGP, Kotlin, KSP, Hilt, Room, Moshi, Compose BOM, coroutines,
...); module scripts in three styles (convention plugins; catalog accessors; literal ids and
coordinates), `ksp(...)` in most modules and `kapt(...)` in ~12% of data/feature modules (so
`KaptUsageInsteadOfKsp` fires); a layered DAG (feature impl → its api, other features' apis,
domain, core; data → domain, core; domain → JVM core). Sources cover Hilt entry points and
components, `@Module`/`@InstallIn`/`@Binds`/`@Provides`/`@IntoSet`/`@IntoMap`, assisted
injection, qualifiers and scopes, a plain Dagger `@Component` with a `@Subcomponent`, Room
entities/DAOs/databases (with exported schemas), Moshi DTOs, Retrofit interfaces, repositories,
use cases, mappers, Compose screens (state hoisting, `LazyColumn`, `LaunchedEffect`, previews),
ViewModels with `StateFlow`, sealed UI state, Activities, Fragments with layouts, Services,
BroadcastReceivers, WorkManager workers and navigation graphs. Resources: strings in five locales,
plurals, dimens, colors, themes, vectors, mipmaps, raw and xml. `src/main/gen` (Wire-style code)
and a `generated` package are excluded from detekt through `greenlight.toml` and
`config/detekt/detekt.yml`, and from ktlint through `.editorconfig`.

Findings: about 3% of main files get one deliberate defect (magic numbers, long lines, `TODO:`,
empty blocks, complex conditions, unused privates, swallowed exceptions, wildcard imports,
semicolons, trailing spaces, obsolete SDK checks, default-locale formatting, long log tags), plus
hardcoded text and missing content descriptions in some layouts, a missing translation in a few
modules and kapt use: ~360 findings with detekt + lint, ~460 with ktlint added, so reporting and the
baseline run. The templates themselves are clean under the shipped configuration.

`.greenlight/model` is written without Gradle: modules, kinds, SDK levels, project and test
dependencies, `classpath-projects`, `codegen ksp`/`kapt`, source sets, detekt settings,
`boot` = `$ANDROID_HOME/platforms/android-35/android.jar`, `jdk` = `$JAVA_HOME/jmods/java.base.jmod`,
and a pinned subset of the jars `tools/ci/classpath.sh` and `tools/ci/lint-classpath.sh` fetch (Kotlin
stdlib, coroutines, AndroidX core/lifecycle/activity/fragment/navigation/work, Compose
runtime/ui/foundation/material3, ...) with the AARs' manifests extracted to `.synth/`. Dagger,
Hilt, Room, Moshi, Retrofit, OkHttp, javax.inject, JUnit, MockK and Turbine are not fetched: the
typed pass sees their annotations and types as unresolved and, as designed, reports nothing it
cannot resolve (`check --stats` shows ~78% of calls resolved). The model's `key` is set by run.py
from each binary's `greenlight model --print-key`.

`.synth/summary.json` has the exact file and line counts by category, and the ten files of the
narrow scenarios (`.synth/narrow-files.txt`). Unless `--no-git`, the project is a git repository
with one commit, and those ten files are then edited in the working tree for `--changed-since`.

## What run.py measures

Each round runs every scenario once with each binary, back to back, in a shuffled scenario
order, alternating which binary goes first; the first round is a warmup.

| scenario | command |
|---|---|
| `full` | `check ROOT --require-model`: detekt + lint, typed, warm library cache |
| `full-ktlint` | the same with `--ktlint` |
| `full-cold` | the same with `--no-cache` (library index read afresh) |
| `no-types` | `check ROOT --no-types`: the syntactic path the speed rules protect |
| `no-types-ktlint` | `--no-types --ktlint` |
| `narrow`, `narrow-no-types` | `check --root ROOT --files-from LIST`: 10 files, typed and not |
| `changed` | `check ROOT --changed-since HEAD`: the same 10 files, edited |
| `baseline` | `check ROOT --baseline FILE` with a baseline BASE wrote of every finding |
| `fix-dry-run` | `fix ROOT --dry-run`: ktlint's formatters over every file |

Per run: wall time, user + system CPU and peak RSS (from `wait4` of that process), the finding
count of the JSON report. Each binary has its own library cache (`GREENLIGHT_CACHE_DIR`).

**Gate.** A scenario regresses when, over the measured rounds, all of these hold:

- the median of its same-round HEAD/BASE wall ratios is above 1 + threshold (5%);
- the 25th percentile of those ratios is above 1 + threshold/2;
- the median slowdown is over 20 ms.

The runner interpolates quartiles and averages the middle two ratios for even sample sizes.
The best-of ratio is diagnostic because the fastest runs can come from different rounds.
Suspected regressions get up to six confirmation rounds within the budget. The final verdict
uses all paired measurements. A budget that prevents completing the smaller of `--min-rounds`
(default 5) and `--rounds` fails the run.

**Guards.** HEAD must run every selected scenario and produce no findings under `build/`.
BASE findings there are reported for comparison. BASE must run `full` and `no-types` when
selected. Older binaries may lack optional flags, but at least one comparison must succeed.
Inconsistent counts across rounds fail the run. Differences between binaries are reported
per rule, even when totals match, and fail only with `PERF_FAIL_ON_FINDINGS_DELTA=1`.

CI uses `gen.py --strict` to require a complete model and git setup. The application classpath
is pinned in `APP_LIBRARIES` in `gen.py`. Update it deliberately when changing the workload.
Run `python3 -m unittest discover -s bench/synth` to test the generator and gate.

Exit status: 0 pass, 1 regression or failed guard, 2 setup error. The markdown goes to the job
summary; the JSON (raw runs and per-scenario medians, absolute and relative) is uploaded as an
artifact for 90 days, which is where the nightly's trend lives.

## Local agent latency

With the default 400-module project and release binary from the steps above, run
`python3 bench/synth/agent.py --binary target/release/greenlight --project /tmp/synth-400`.
Use a disposable generated project. The script sets its model key, then creates temporary
Kotlin files and a configuration copy. It times one fresh process per file, alternating the
project configuration and the same configuration with Android lint disabled. Both use
`--no-types --ktlint --format agent`. Each must report the injected empty function.

See the [method and results](../../website/pages/benchmarks.md) for the scope of the
200 ms target. This experiment is separate from the relative regression gate in `run.py`.
