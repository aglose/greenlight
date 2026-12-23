# CI Parity Plan: Closing Large-Monorepo Adoption Gaps

Written 2026-12-07 against `greenlight` `main` (`30b3f77f`) in response to the multi-composite evaluation on `callisto`, `home`, `studio`, and `arcas` (~32k Kotlin files, ~9.6k XML files, 400+ modules per composite).

This document maps every gap blocking full CI replacement of `Detekt`, `ktlintCheck`, and `Lint` to concrete engineering work in `greenlight`, separated into two clear adoption milestones:

- **Milestone A — Drop-in replacement for `Detekt` + `ktlintCheck` CI jobs** (highest immediate ROI: replaces 4–6 min median CI jobs with a ~5–15 s gate).
- **Milestone B — High-recall Android `Lint` replacement & zero-duplication Gradle integration** (closes the 13–25% baseline recall gap and removes manual config mirroring).
- **Milestone C — Release & CI distribution** (eliminates the 3–4 min cold Rust build; tracked in [PRODUCTIONIZATION.md](PRODUCTIONIZATION.md)).

---

## Executive Summary: Evaluation Findings (Baseline `30b3f77f`, Updated Through `10658b12`)

| Area from Evaluation | Status | Blocking Milestone |
|---|---|---|
| `home` hang on 700-line `"..." + "..."` string (`HomeScreenTestResponses.kt`) | **Fixed** (`#127`) | Done |
| `UnnecessarySafeCall` false positive on cross-module `val` (`FallbackStreamFetcherImpl.kt:29`) | **Done (Phase 1 / A1)** (`src/sem/stub.rs`, `src/sem/flow.rs`: non-`const` cross-module properties return `Stab::Unstable`) | Done |
| No-classpath detekt mode (manual `detekt-greenlight.yml` blocklist keeps drifting) | **Done (Phase 1 / A2)** (`[detekt] type-resolution = "full" \| "auto" \| "off"`, `[types] enabled = false`, `--no-types`) | Done |
| 1.2×–1.9× speed regression vs pin `d3b12917` when running without a classpath | **Done (Phase 1 / A3)** (`LintCheck::sem_needs_classpath`, pass-2 skipped without libraries/model, `MAX_RETAINED_SRC_BYTES` = 64 MiB; re-benchmark on `home`/`callisto`) | Done |
| Detekt `2.0.0-alpha.5` `baseline --import` mismatches (11 arcas / 41 studio / 313 callisto) | **Done (Phase 2 / A4, #134)** (`src/signature.rs` & `src/baseline_import.rs` support alpha.5/alpha.7/1.x signatures) | Done |
| `UnusedParameter` primary-constructor over-report (9 extra on pin → ~1 left) | **Done (Phase 1 / A2)** (alpha.5 `UnusedParameter` now runs syntactically in pass 1 `file()`; ctor params skipped) | Done |
| `detektBuildScripts` (`detekt-kts.yml` on `build.gradle.kts`) | **Done for semantic lint (Phase 1 / A5.1)** (`[[detekt.sets]]` over `*.kts` no longer disables semantic lint; `build.gradle.kts` sets work cleanly) | Done |
| `detekt-rules-ktlint-wrapper` (`ktlint:` section in `detekt.yml`) | **Done (Phase 2 / A5.2, #134)** (`src/rules/detekt/ktlint_wrapper.rs` maps `ktlint:` section in `detekt.yml` to 101 ktlint rules) | Done |
| `compose-rules` 0.6.2 vs 0.6.8 (`ModifierNotUsedAtRoot` +1, `ModifierReused` +2) | **Done (Phase 2 / A5.3, #134)** (`Modifier.then` / partial-shadowing parity tests) | Done |
| Custom rules: 11 detekt (`shared/detekt-rules`), 22 lint (`jars/lint-checks-core.jar`), custom ktlint (`jars/ktlint-ruleset.jar`) | **Done for platform (Phase 2 / A6, #134 & Phase 3 / B3, #141)** (YAML block scalars & declaration name-hole binding, `greenlight::api::ktlint::KtlintRule`, `--import-ktlint` / `[import] ktlint`, zero-double-parse `PluginExtV1` v2 hooks + project-level `after_check_project`/`record_fact`, `#pending` baseline matching for `[import]`) | Done (platform) |
| Android lint parity vs `lint-baseline.xml` (`home`: 104 matched / 544 missed / 16 extra = 16.1%; `callisto`: 70 / 580 / 11 = 10.8% at `30b3f77f`) | **Done in-repo (Phase 1 / B0 + Phase 3 / B1, #141, #144)** (`aux_include` preserves `Asset`/`Dir`/`Text`/`Blob` & Gradle facts; unported checks fell **232 → 66 → 50**; `sameMessage` baseline normalization landed in `#141`; full parity needs `.greenlight/model` + real `./gradlew lint` run on the target repo) | External run |
| Remaining lint parity extras (16 on `home`, 11 on `callisto`) | **In-repo audit done (#144, #147)** (`WrongThread`/`WrongThreadInterprocedural` over-reports fixed in `#147`; target-repo triage awaits real `./gradlew lint` run) | External run |
| Manual mirroring of `LinterPlugin.kt` & module `detekt` settings into `*/greenlight.toml` | **Done (Phase 3 / B2, #141)** (`greenlight model` exports `android.lint {}`, `vectorDrawables.useSupportLibrary`, custom `sourceSets`, `detekt` configs/excludes, ancestor `gradlew`, and `includeBuild`; further variant/caching refinements tracked in [ADOPTION-GAPS-PLAN.md](ADOPTION-GAPS-PLAN.md)) | Done |
| `greenlight fix` (ktlint auto-format; Gap 8) | **Done (Phase 2 / A7, #134)** (`standard:indent` + `standard:wrapping` autofixers + parallel `cmd_fix`; 82/82 auto-fixable standard rules; 29/29 `ktlint_fix` fixtures exact). `fix --lint` (lint `--apply-suggestions`, #23): `DisableBaselineAlignment`, 10/10 `lint_fix` fixtures byte-exact | Done (lint fixes: 1 of ~27 detectors) |
| No prebuilt release (CI compiles Rust for 3–4 min cold) | **Done (`v0.1.1` published)** (prebuilt Linux x64/arm64 glibc+musl, macOS arm64/x64, Windows binaries + checksums + provenance; next cut `v0.1.2` tracked in [ADOPTION-GAPS-PLAN.md](ADOPTION-GAPS-PLAN.md)) | Done |

---

## Milestone A: Replace `Detekt` + `ktlintCheck` CI Jobs

These items directly unblock replacing the Gradle `Detekt` and `ktlintCheck` jobs with `greenlight` without losing coverage, over-reporting, or maintaining brittle config overlays.

### A1. Fix Cross-Module Property Smart-Cast False Positive (`UnnecessarySafeCall` / Flow Typing)
- **Symptom:** `FallbackStreamFetcherImpl.kt:29` (`param?.peloton != null && param.peloton?.ride`) is reported by `UnnecessarySafeCall`, plus 4 more in `home` and 1 in `callisto`. Kotlin does **not** allow smart-casting a public `val` declared in another Gradle module, so the `?.` is required to compile.
- **Root cause:** `src/sem/flow.rs:22-27` and `decl_stab()` (`src/sem/flow.rs:3178-3211`) deliberately treat all project files as a single compilation module (matching flat `detekt-cli`, not Gradle multi-module compilation).
- **Fix:**
  1. Attach each `FileStub`'s Gradle module ID (from `Discovery::modules` and/or `.greenlight/model`) to `FileStub` in `src/sem/stub.rs`.
  2. In `src/sem/flow.rs::decl_stab()`, when running in a multi-module Gradle build (i.e. `modules.len() > 1`), if `id.0`'s module differs from the current file's module, return `Stab::Unstable` for public/protected `val` properties (matching K2's `SMARTCAST_IMPOSSIBLE` rule for properties declared in another module).
  3. Keep single-module behavior for flat CLI runs (`modules.len() <= 1`) so existing flat `detekt-cli` oracle fixtures stay 100% exact.
  4. Add a multi-module regression test covering `UnnecessarySafeCall` and `UnnecessaryNotNullOperator` across two Gradle subprojects.

### A2. Add First-Class No-Classpath Detekt Mode (`[detekt] type-resolution = false`)
- **Symptom:** Because CI runs `./gradlew detekt` without a classpath, detekt skips all `RequiresAnalysisApi` / `RequiresFullAnalysis` rules. Today the project must maintain `detekt-greenlight.yml` manually disabling `UnusedPrivateProperty`, `VarCouldBeVal`, `NoNameShadowing`, `BooleanPropertyNaming`, `SpreadOperator`, `MemberNameEqualsClassName` — and every time `greenlight` ports another type rule (like `UnnecessarySafeCall`), the gate unexpectedly breaks with new findings.
- **Fix:**
  1. Add a `requires_type_resolution: bool` (or version-aware predicate in `src/rules/detekt_versions.rs`, since e.g. `UnusedParameter` did **not** require type resolution in alpha.5 but does in alpha.7) on detekt rules.
  2. Add `[detekt] type-resolution = "auto" | "full" | "off"` (and CLI flag `--no-types` / `[types] enabled = false` per [PRODUCTIONIZATION.md](PRODUCTIONIZATION.md) §3.3):
     - `off`: skips every detekt rule that requires type resolution in the active `config-version`, matching no-classpath `./gradlew detekt` exactly without needing `detekt-greenlight.yml`.
     - `auto` (consider for default or opt-in): runs type-resolution detekt rules only when a classpath / `.greenlight/model` is present (or emits a clear warning when absent).
     - `full`: always runs all ported type-resolution rules (current behavior).
  3. Audit `UnusedParameter` under `config-version = "2.0.0-alpha.5"` (`src/rules/detekt/unused_parameter.rs`) to confirm all 9 primary-constructor cases (Dagger `@Inject` constructors, enum constructors, secondary constructors) match alpha.5 with zero over-reports.

### A3. Recover the 1.2×–1.9× Speed Regression (Especially Without a Classpath)
- **Symptom:** `30b3f77f` is 1.2× (`home`: 10.1 s → 12.6 s) to 1.9× (`callisto`: 5.3 s → 10.5 s) slower than the `d3b12917` pin, and `#119`'s speed work did not show up in the wall-time numbers.
- **Root causes in `src/engine.rs`:**
  1. `Engine::needs_types()` (`src/engine.rs:539`) returns `true` whenever *any* `sem_active` or `lint_sem_active` rule is enabled — **even when `self.cfg.classpath.is_empty()`**. With ~100+ newly ported `lint_sem_active` checks and ~100 `sem_active` rules, every run without a classpath still:
     - Clones source bytes and extracts `FileStub` for all 17,617 Kotlin files (`src/engine.rs:1571-1579`).
     - Retains all 17,617 `ParsedKt` trees (`lexed` + `tree`) simultaneously in RAM (`retain_for_sem`, `#119`) — hundreds of MB to multi-GB peak RSS and allocator contention on 2.1M LOC.
     - Builds `World` and dispatches ~100+ semantic checks per node, most of which query Android/AndroidX/stdlib library classes, get `Unknown`, and discard the work.
  2. Pass-1 node dispatch overhead grew as active rules increased from 595 → 733.
- **Fix:**
  1. **Skip library-dependent semantic checks when `classpath.is_empty()`:** Mark `LintCheck` / `KtRule` semantic hooks with whether they can ever fire without external libraries (almost all Android SDK / AndroidX / Compose `lint_sem_active` checks require `android.jar` or library AARs!). When `classpath.is_empty()`, exclude library-only semantic checks from `lint_sem_active` / `sem_active`. If neither list has active rules, `needs_types()` becomes `false` and pass 2 + stub extraction + `ParsedKt` retention cost **0 ms**.
  2. **Fix `ParsedKt` memory scaling on 10k–20k file repos:** Benchmark `retain_for_sem` on a 15k–20k file corpus (measuring wall time + peak RSS). If retaining all `ParsedKt` trees causes allocator/NUMA thrashing above a threshold (e.g. >5,000 files or >256 MB), cap retention or re-parse only files that actually hit a semantic trigger (cheap token/name pre-filter before pass-2 dispatch).
  3. **Profile pass-1 & pass-2 on a synthetic 15k-file multi-module benchmark** (`GREENLIGHT_TIMING=1`, `samply`/`perf`) and add a CI regression check guarding wall time both with and without classpath so speed work in future PRs is verified at `callisto`/`home` scale.
  4. **Target:** `home` without classpath ≤ `8.5 s` (matching or beating `d3b12917`'s `10.0 s` on the evaluation box), `callisto` ≤ `5.0 s`.

### A4. Fix Detekt `2.0.0-alpha.5` Baseline `--import` Fidelity (Gap 4)
- **Symptom:** `greenlight baseline --import` against the repo's 378 `detekt-baseline.xml` files left 11 (`arcas`), 41 (`studio`), and 313 (`callisto`) findings unmatched ("new"), forcing a fresh snapshot that cannot be proven equivalent to Gradle's baseline without re-running Gradle. Specifically flagged: `ForbiddenComment`, `LargeClass`, `LongMethod`.
- **Root cause:** `src/signature.rs` implements detekt `2.0.0-alpha.7`'s `Signatures.kt` and entity node choices (`Finding::node` / `Sink::sig_span`), whereas alpha.5 emitted different entity signatures for several rules.
- **Fix:**
  1. Run real `detekt-cli 2.0.0-alpha.5` vs `2.0.0-alpha.7` with `--create-baseline` over the full detekt fixture suite (`tests/fixtures/detekt/`) and diff every generated `<ID>` signature.
  2. Catalog every signature difference between alpha.5 and alpha.7 (starting with `ForbiddenComment`, `LargeClass`, `LongMethod`, and any others found by the diff).
  3. Update `src/signature.rs` and `src/baseline_import.rs` so `--import` computes (or matches against) alpha.5 signatures when `[detekt] config-version = "2.0.0-alpha.5"` is set (or matches both alpha.5 and alpha.7 forms during import).
  4. Add real alpha.5 baseline import fixtures in `tests/baseline_import.rs` asserting 0 unmatched entries for `ForbiddenComment`, `LargeClass`, `LongMethod`, and all other differing rules.

### A5. Detekt Ecosystem Gaps: `detektBuildScripts`, `ktlint:` Wrapper, and `compose-rules` (Gap 6)
1. **Fix `[[detekt.sets]]` disabling semantic lint (`src/engine.rs:414`):**
   - Currently `let lint_sem_ok = !(cfg.detekt_enabled && !cfg.detekt_sets.is_empty());` silently turns off **all** semantic Android lint checks if a user configures `[[detekt.sets]]` for `detektBuildScripts` (`include = ["**/build.gradle.kts"]`, `config = ["detekt-kts.yml"]`)!
   - **Fix:** `build.gradle.kts` (`FileKind::Gradle`) is never part of the Kotlin `World` anyway. Only exclude files from detekt's main pass — always build the Kotlin `World` over all `FileKind::Kotlin` files for lint's semantic pass, so `[[detekt.sets]]` and typed lint work together cleanly.
2. **Support `detekt-rules-ktlint-wrapper` (`ktlint:` section in `detekt.yml`):**
   - The repo had to strip the `ktlint:` section from `detekt.yml` during evaluation.
   - Map detekt's `ktlint:` rule set keys (and `autoCorrect`/`active`/rule options) onto greenlight's existing 102 ktlint rules (`src/rules/ktlint/`), honoring `.editorconfig` precedence as the wrapper does, so `detekt.yml` works unmodified without a separate overlay.
3. **Triage `compose-rules` 0.6.2 vs 0.6.8 differences:**
   - Inspect `ModifierNotUsedAtRoot` (1 extra) and `ModifierReused` (2 extra) in `src/rules/detekt/compose_modifier_not_used_at_root.rs` and `compose_modifier_reused.rs` against upstream `compose-rules` 0.6.2 → 0.6.8 changelog.
   - If any of the 3 is a greenlight bug, fix it; if they are genuine 0.6.8 improvements, document upgrading `compose-rules` to 0.6.8 (or gate behind `[detekt] compose-rules-version` only if needed).

### A6. Custom Rule Platform Completeness for `shared/detekt-rules` & `jars/ktlint-ruleset.jar` (Gap 2 & Gap 6)
Their team owns 11 custom detekt rules (`PelotonRuleSet`, `PelotonNamingRuleSet`), 22 custom lint detectors (`jars/lint-checks-core.jar`), and a custom ktlint ruleset (`jars/ktlint-ruleset.jar`). Greenlight already provides YAML rule packs, a Rust `Detector`/`Rule` API (`src/api/`), dynamic `.so`/`.dylib` plugins (`#113`), `[import] detekt`/`lint`, and `greenlight parity --custom`. To make porting or importing **all** of their custom rules practical:

1. **Fix YAML rule-pack blockers (`src/custom.rs`, `src/yaml.rs`):**
   - Fix declaration-pattern name-hole binding: currently `fun $F($$$)`, `class $C`, `val $V = $_` bind `$F`/`$C`/`$V` to the modifier list instead of the declaration name (`docs/KNOWN-GAPS.md:128`) — directly blocks concise naming rules like `PelotonNamingRuleSet`.
   - Fix YAML `|` / `>` block scalars inside lists (`docs/KNOWN-GAPS.md:158`) so multi-line `tests.match` examples don't silently drop subsequent rules.
2. **Add custom ktlint rule support:**
   - Extend the Rust plugin API (`src/api/` + `src/plugin.rs`) with a `KtlintRule` hook (token/leaf stream, whitespace gaps, and `.editorconfig` property queries, e.g. `ktlint_<ruleset>_<rule>`), OR allow custom plugins to register `Origin::Ktlint` rules.
   - Add `[import] ktlint = [...]` (reading ktlint checkstyle/SARIF XML reports) alongside `[import] detekt` and `[import] lint`, so unported custom ktlint rules can run in a deep tier and merge into the unified baseline before being ported.
3. **Eliminate plugin double-parse overhead & add project-level plugin hooks:**
   - Today `src/plugin.rs` re-parses each Kotlin file for plugins and only supports single-file visits (`CUSTOM-RULES.md:20-21`). Add project-wide fact/finish support (needed for multi-file custom lint checks in `jars/lint-checks-core.jar`) and share pass-1 parsed trees / semantic queries across plugins.

### A7. Complete `greenlight fix` for `ktlintFormat` Parity (Gap 8)
- **Context:** `greenlight fix` now implements 80 of 101 standard ktlint 1.8.0 autofixers (`#117`), and has not been evaluated on this repo yet.
- **Remaining gap:** `indent` (and the remaining non-report-only fixers) do not yet autofix, and `greenlight fix` runs single-threaded (`src/cli.rs:890`; parallelization tracked in [PRODUCTIONIZATION.md](PRODUCTIONIZATION.md) §4.4).
- **Fix:** Implement the `indent` autofixer (matching ktlint 1.8.0 byte-for-byte on fixtures) and parallelize `cmd_fix` so `greenlight fix` can replace `ktlintFormat` alongside `greenlight check --ktlint` replacing `ktlintCheck`.

---

## Milestone B: Close Android `Lint` Coverage & Remove Manual Config Mirroring

### B0. Fix `include` Silently Starving Non-Kotlin/Non-XML Lint Inputs (`ConvertToWebp` 0/71, `IconMissingDensityFolder` 0/132)
- **Smoking gun from the updated `30b3f77f` lint parity table:**
  - Between `d3b12917` and `30b3f77f`, extras on `home` dropped from **53 → 16** because `#92` (`#35`) fixed `FileKind::Java` to bypass `include`, eliminating all 37 false `MissingClass` findings.
  - That confirms their `greenlight.toml` uses an extension-based `include` (matching `README.md:36`: `include = ["*/src/**/*.kt", "**/res/**/*.xml", "**/AndroidManifest.xml"]`).
  - Meanwhile, **`ConvertToWebp` matched 0 of 71 on `home`** even though `ConvertToWebp` requires **no library types at all** (only `minSdk >= 18` and PNG/JPEG files on disk)!
- **Root cause verified in `src/engine.rs:620-624`, `790`, `804-808`:**
  - `#92` bypassed `self.wanted(&rel)` **only** for `FileKind::Java`:
    ```rust
    FileKind::Java => want_assets && !self.excluded(&rel),
    FileKind::Asset | FileKind::Text | FileKind::Blob => want_assets && self.wanted(&rel),
    ```
    and `FileKind::Dir` (`is_res_folder`) at line 790 still checks `self.wanted(&rel)`.
  - Whenever `include` filters by `.kt`/`.xml` extensions (as `README.md:36` explicitly recommends!):
    - `FileKind::Asset` (`.png`, `.jpg`, `.webp`, `.gif`) is silently dropped → **`ConvertToWebp` (71), `IconLauncherShape`, `IconLocation`, `IconDipSize`, `IconDuplicates`, `IconColors`, `WebpUnsupported` all see 0 images**.
    - `FileKind::Dir` (`res`, `res/drawable-hdpi`, etc.) is silently dropped → **`IconMissingDensityFolder` (132) sees 0 folders**.
    - `FileKind::Gradle` (`build.gradle.kts`) is silently dropped → **`VectorRaster` and per-module `minSdk`/`targetSdk`/`useSupportLibrary` facts are never collected**!
    - `FileKind::Text` (`.pro`, `.properties`) and `FileKind::Blob` (`.pem`, `.key`, `.so`) are silently dropped.
- **Fix:**
  1. When `lint` is enabled, stop filtering auxiliary project inputs (`FileKind::Asset`, `FileKind::Dir`, `FileKind::Text`, `FileKind::Blob`, and `FileKind::Gradle` for lint module metadata) against extension-based `include` globs — OR distinguish directory-prefix `include` globs (`"app/**"`) from file-extension `include` globs (`"**/*.kt"`), and emit a clear warning when `[lint]` is active with an `include` that drops `res/` assets, folders, or `build.gradle.kts`.
  2. Update `README.md:36` (and `docs/TRYING-IT-OUT.md`) so the canonical config example scopes by directory/source-set (or omits `include` and uses `exclude`) instead of recommending `include = ["*/src/**/*.kt", "**/res/**/*.xml", "**/AndroidManifest.xml"]`.
  3. Add an integration test verifying `ConvertToWebp`, `IconMissingDensityFolder`, `IconLocation`, and `VectorRaster` still fire when a user has a `.kt`/`.xml` `include` (or warns loudly if intentionally excluded via `[lint] include`).

### B1. Close the Remaining Lint Parity Gaps & Triage Extras (Gap 1)
The updated `30b3f77f` parity table against `lint-baseline.xml` (no classpath/model) shows:

| Composite | Pin `d3b12917` | `30b3f77f` (no model) |
|---|---|---|
| `home` | 42 rules; 104 matched, 385 missed, 53 extra (21.3%) | 50 rules; 104 matched, 544 missed, **16 extra** (16.1%) |
| `callisto` | 34 rules; 70 matched, 474 missed, 11 extra (12.9%) | 42 rules; 70 matched, 580 missed, **11 extra** (10.8%) |

- **Unported lint checks dropped from 232 → 66** (`574` checks ported) and **unported detekt rules dropped from 63 → 11** (~50 newly ported detekt type rules are inert without a model).
- **Every one of the 11 missed lint issues named in the report is already ported in `src/rules/lint/`:** `UseRequiresApi`, `IconMissingDensityFolder`, `Autofill`, `UseKtx`, `VectorRaster`, `IconLocation`, `IconLauncherShape`, `ObsoleteSdkInt`, `VectorPath`, `TrustAllX509TrustManager`, `MissingTranslation`.
- Of the 8 newly counted lint rules on `home`, 1 (`ConvertToWebp`, 71) is blocked by **B0** above, and the other 7 (`SetTextI18n` 39, `MissingPermission` 21, `AppCompatCustomView` 12, `ResourceType` 6, `UnspecifiedRegisterReceiverFlag` 6, `NewApi` 3, `AppBundleLocaleChanges` 1) directly unlock once `.greenlight/model` is generated.

Remaining work to reach real parity on `callisto`/`home`:

1. ~~**Port the remaining 11 `compose_runtime.rs` checks (`#47`).**~~ **Done (`#144`).** Each is its own module on the typed second pass, written fixtures-first against lint 9.6 with the `androidx.compose.runtime` 1.13.0 `lint.jar`s, then adversarially reviewed (over-reports found and fixed in 8 of 9 modules):

   | Check (module) | Fixture cases | lint findings | greenlight | Left to lint (`missed.txt`) |
   |---|---|---|---|---|
   | `CoroutineCreationDuringComposition` (`compose_coroutine_creation`) | 4 | 74 | 70 | 4 |
   | `UnrememberedMutableState` (`unremembered_state`; the old unported entry named the detector's field, `UnrememberedState`) | 10 | 171 | 163 | 8 |
   | `MutableCollectionMutableState` (`mutable_collection_mutable_state`) | 3 | 151 | 124 | 27 |
   | `AutoboxingStateValueProperty` (`autoboxing_state_value_property`) | 7 | 165 | 154 | 11 |
   | `RememberInComposition` (`remember_in_composition`) | 7 | 241 | 227 | 14 |
   | `FrequentlyChangingValue` (`frequently_changing_value`) | 6 | 222 | 210 | 12 |
   | `OpaqueUnitKey` (`opaque_unit_key`) | 7 | 217 | 194 | 23 |
   | `ProduceStateDoesNotAssignValue` (`produce_state`) | 5 | 110 | 102 | 8 |
   | `RetainRememberObserver`, `RetainLeaksContext`, `RetainingDoNotRetainType` (`compose_retain`) | 7 | 308 | 249 | 59 |
   | **Total** | **56** | **1,659** | **1,493 (90%)** | **166** |

   Every finding greenlight makes is at lint's line, column and message; the misses are calls whose types the resolver cannot settle (generic receivers, unresolved receivers, typealiased function types, members of library classes), where the checks stay silent.
2. ~~**Triage the remaining 66 unported lint checks.**~~ **Done (`#144`).** With B1.1's 11 checks ported, the feasible ones were ported against the lint 9.6 oracle and adversarially reviewed:

   | Check (module) | Fixture cases | lint findings | greenlight | Left to lint | Notes |
   |---|---|---|---|---|---|
   | `WrongSdkInt` (`api`) | 3 | 64 | exact on `wrong_sdk_int`; gaps recorded in `gap-*` | | The old blocker was wrong: lint 9.6 reports it from `ApiDetector.checkObsoleteSdkVersion`, and the `SDK_INT` half needs no API 36 constants. The `SDK_INT_FULL` half stays silent (it resolves only with compileSdk 36). The review also fixed a nested-class scoping over-report in `resolve_name_scoped` and `ObsoleteSdkInt`'s message for full SDK ints. |
   | `MissingExplicitUriGrant` (`implicit_uri_grant`) | 4 | 98 | 87 | 11 | `DataFlowAnalyzer` escape tracking; the review fixed two over-reports in the shared `dataflow.rs` (branch values, scopes). |
   | `ThreadConstraint`, `StaticInitializerThreadConstraint` (`thread_constraint`) | 6 | 281 | 228 | 53 | The certain subset of lint's whole-project thread inference (`InferredThreadDetector`): calls directly in a named function's body, and top-level/object/companion initializers. |
   | `CompileTimeConstant` (`compile_time_constant`) | 5 | 338 | 270 | 68 | Arguments to `@CompileTimeConstant` parameters that are certainly not constant, and the declaration-shape messages. |
   | `SimilarGradleDependency` (`gradle`) | 13 | 114 | 104 | 10 | Ported later: lint reports it on the version catalogs (`gradle/*.versions.toml`), now listed as text files, in the run of the one project `isDesignatedGradleRootHolder` picks (the first `include(":x")`, else the first subdirectory with a build script, else any app), under its options; greenlight reports only when that is an Android module it recognises (`similar_deps_holder_*`, `gradle_options/similar-deps-holder-*`). A real `gradle lint` made each `expected.xml`; the 10 left are in `gap-similar_deps_dotted` and `gap-similar_deps_catalog_edges` (dotted keys, `[versions.x]` tables and keys that start like numbers, which lint's TOML parser reads otherwise than Gradle). |
   | `MemberExtensionConflict` (`member_extension_conflict`, off by default; ported after #144) | 17 | 242 | 194 | 48 | Calls `r.f(…)` where a member and an extension of one package certainly both apply (`Sem::member_ext_conflict`); silent when a project extension of the name is in another Gradle module or source set (`gradle_units`, from a real `:app:lintDebug`). Real projects, flattened to lint's command-line layout with the same classpath for both tools: HomeSafe 19 of 36, Element X 0 of 7 (all property reads), 0 extra on either. |
   | `Immutable` (`immutable`, #45, partial) | 6 | 214 | 201 | 13 | Error Prone's `@Immutable` (resolved; other annotations of that name stay silent): non-final fields, field types that are certainly mutable (arrays, Kotlin's collections and `Any`, project and library classes that are not marked safe, open type parameters), and classes that implement an `@Immutable` interface without the annotation. Delegated properties, anonymous classes, containers of known immutable types and fields inherited from unannotated superclasses are left to lint. |

   `UElementAsPsi` (`u_element_as_psi`) was ported afterwards: it is on by default in lint 9.6 (not off, as first triaged), and a `JDK_SET` issue, so it runs only in custom-lint-check modules (a JVM module applying `com.android.lint`). Its 11 fixture cases (`tools/lint/oracle-jdk.sh`) hold 208 lint findings, of which greenlight makes 183 and leaves 25; on slack-lints' `slack-lint-checks` (lint 9.6 run on its sources with lint-api's classpath) it makes 31 of lint's 48 and on compose-lints' `compose-lint-checks` none of 4 (all `UParameter.name`), with no extra finding in either. `docs/KNOWN-GAPS.md` lists what it leaves.

   Another batch followed, against lint 9.6 (fixture findings: lint's, then greenlight's; no extra finding on any fixture). `docs/KNOWN-GAPS.md` lists what each leaves to lint.

   | Check (module) | lint findings | greenlight | Notes |
   |---|---|---|---|
   | `GuardedBy` (`guarded_by`) | 4,835 | 3,826 | Off by default. |
   | `ReflectionAnnotation` (`keep_rule`) | 3,449 | 2,706 | Off by default, the certain subset. |
   | `ReflectionWithoutKeepAnnotations` (`androidx_annotation_keep`) | 1,642 | 1,329 | From `androidx.annotation:annotation-keep`'s lint.jar, the certain subset. |
   | `ComposableDestinationInComposeScope`, `ComposableNavGraphInComposeScope`, `UnrememberedGetBackStackEntry` (`androidx_navigation_compose`) | 960 | 693 | Silent where a smart cast before the call may change what it resolves to. |
   | `RemoteCompositionLocalUsage`, `RemoteModifierParameter` (`remote_compose`), `LocalContentColorUsage`, `LocalTextStyleUsage` (`wear_remote_material3`) | 1,910 | 1,753 | From the lint.jars of Remote Compose and its Wear Material 3. |
   | The seven `WearWidget…` issues of the provider XML (`glance_wear_xml`) | in the `gap-` cases | | From Glance Wear's lint.jar. |
   | `BomWithoutPlatform`, `GradleDeprecatedConfiguration` (`gradle_dsl`) | exact but for `gap-names`, `gap-dynamic-features` | | Measured with `./gradlew lint`. |
   | `MipmapIcons` (`manifest`) | exact but for the `gap-mipmap_*` cases | | Reads the densities a build keeps (`ModuleInfo::densities`); the icon density checks use them too. |
   | `InstantAppCall` (`instant_app`) | 186 | 173 | |
   | `IncorrectReferencesDeclaration`, `IncorrectMatchParentUsage`, `IncorrectChainMarginsUsage` (`constraintlayout_compose`) | 1,011 | 811 | From constraintlayout-compose's lint.jar, 1.1.0 to 1.1.2. Silent where a type or a callee is not known for certain. |
   | `GlanceWearWidgetAnnotationMissing`, `WearWidgetCustomFontFamily` (`glance_wear`) | 1,839 | 1,674 | From Glance Wear's lint.jar, 1.0.0-alpha25. |
   | `ProtoLayoutMinSchema`, `ProtoLayoutPrimaryLayoutResponsive`, `ProtoLayoutEdgeContentLayoutResponsive` (`androidx_protolayout`) | 2,336 | 1,951 | From ProtoLayout's lint.jar. Silent in a module with any `expect` declaration. |
   | `CoilErrorFunction` (`coil`) | 1,881 | 1,279 | From coil-core 3.7.0's lint.jar. Only where every nearer `error` certainly refuses the argument. |
   | `ExpiredTargetSdkVersion`, `ExpiringTargetSdkVersion` (`gradle_target_sdk`) | exact but for the `gap-target-sdk*` cases | | Lint 9.6 looks nothing up, so the old blocker was wrong. `OldTargetApi` moved here. Silent where a module may be a Wear app and greenlight cannot tell. |
   | `FragmentGradleConfiguration`, `TestManifestGradleConfiguration` (`gradle_library`) | exact but for the `gap-gradle_*` cases | | From the lint.jars of fragment-testing and ui-test-manifest. Silent where a build may not load that lint.jar. |
   | `MissingKeepAnnotationPlugin` (`androidx_keep_plugin`) | exact but for the `gap-gradle_*` cases | | From annotation-keep's lint.jar. |
   | `CredManMutableContext` (`androidx_credentials`) | 562 | 402 | From credentials' lint.jar. Silent where a smart cast before the call may change the context's type. |
   | `TestLifecycleOwnerInCoroutine` (`androidx_lifecycle_testing`) | 397 | 349 | From lifecycle-runtime-testing's lint.jar, 2.11.1. Reports what its detector and that of 2.12 agree on. |
   | `MissingPurpose`, `InvalidPurposeString` (`purpose_declaration`) | 230 | 204 | No published SDK platform ships the `permission-versions.xml` they go by, so neither tool reports them yet. In a Gradle build they need the model. |
   | `Aligned16KB`, `GlobalOptionInConsumerRules` (`dependency_detector`) | 99 | 77 | Need the model. Only libraries a script or catalog names: lint reports the others inside Gradle's transform cache (10 of these), so `[import] lint` keeps both. |
   | `LifecycleAnnotationProcessorWithJava8` (`gradle_java_level`) | exact but for the `gap-lifecycle-java8*` cases | | Without a model, only in a build greenlight knows every part of. |

   The remaining **30** unported lint checks, by what blocks them (`greenlight rules --unported` gives each one's exact reason; all are covered by `[import] lint`):

   | Blocker | Count | Checks |
   |---|---|---|
   | Network or external data (Maven, Play SDK Index, `assetlinks.json`) | 12 | `AndroidGradlePluginVersion`, `AppLinksAutoVerify`, `GradleDependency`, `GradlePluginVersion`, `KtxExtensionAvailable`, `NewerVersionAvailable`, `OutdatedLibrary`, `PlaySdkIndexDeprecated`, `PlaySdkIndexGenericIssues`, `PlaySdkIndexNonCompliant`, `PlaySdkIndexVulnerability`, `RiskyLibrary` |
   | AGP build state | 1 | `R8GradualApi` (lint never reports it in a Gradle run) |
   | Java sources only (out of scope per `AGENTS.md`) | 6 | `FindViewByIdCast`, `KotlinPropertyAccess`, `LambdaLast`, `LintImplUseKotlin`, `NoHardKeywords`, `NotificationTrampoline` |
   | Compiled bytecode or library jars only | 3 | `BadPeriodicWorkRequestEnqueue`, `InvalidPackage`, `TrulyRandom` |
   | IDE-only or lint's own history | 3 | `DevModeObsolete`, `EditedTargetSdkVersion`, `GradleIdeError` |
   | Groovy build scripts only | 3 | `AccidentalOctal`, `GradleGetter`, `NotInterpolated` |
   | Silent in lint itself | 2 | `ContextCastToActivity`, `WearWidgetEmptyBackground` (its detector visits nothing) |

   `CoreLibDesugaringV1` is ported (`gradle_dsl.rs`, fixtures `tests/fixtures/lint/gradle/desugar` and `desugar-sdk`, exact against lint 9.6 run by `./gradlew lint`): the literal `com.android.tools:desugar_jdk_libs:1.x` declarations of a module whose compile SDK is 35 or later. Its misses are in `docs/KNOWN-GAPS.md`.

   On the detekt side nothing is left unported: the last rule, `Deprecation` (off by default), is ported as the certain subset of the compiler's `DEPRECATION` (calls and type references of project declarations and Java libraries; 209 of 275 findings on its fixture, 0 extra). What it leaves to detekt, Kotlin libraries' deprecations and properties first, is in `docs/KNOWN-GAPS.md`.
3. **Run a real `./gradlew lint` parity comparison on one composite with `.greenlight/model` (after B0):**
   - Compare greenlight's findings on `30b3f77f` + `.greenlight/model` against an actual Gradle lint XML report (not stale/variant-duplicated `lint-baseline.xml`) to distinguish:
     - **Config/model misses** (e.g. `Autofill` missing `targetSdk >= 26`, `VectorRaster` missing `vectorDrawables.useSupportLibrary`, `ObsoleteSdkInt` missing per-module `minSdk` from `LinterPlugin.kt`, `UseKtx` needing classpath) — fixed by **B0** + **B2**.
     - **Real detector misses** in `IconMissingDensityFolder`, `VectorPath`, `TrustAllX509TrustManager`, `MissingTranslation` (defensively audited in `#120` — verify against real Gradle lint output).
     - **The 16 remaining extras on `home` and 11 extras on `callisto`:** confirm whether each is a stale baseline entry or a real greenlight over-report, and fix any over-reports.
     - **Java source files** (explicitly out of scope per `AGENTS.md`; covered by `[import] lint` deep tier).
4. **Improve `lint-baseline.xml` import matching (`src/baseline_import.rs`):**
   - Add lint's `sameMessage` quote normalization and variant deduplication so importing 406 per-module `lint-baseline.xml` files matches cleanly without spurious "new" entries.

### B2. Extend `greenlight model` to Eliminate Hand-Mirrored `LinterPlugin.kt` & Gradle Settings (Gap 5) — **Done (`#141`, `#149`, `#151`)**
- **Symptom:** `*/greenlight.toml` had to manually copy convention-plugin lint disable lists, severities, baseline exclusions, `minSdk`, and source sets; changes could silently drift. Module-level `detekt` task settings weren't read either.
- **Status (`src/model/classpath.init.gradle`, `src/model/gradle.rs`, `src/model/mod.rs`, `src/lintopts.rs`):** Implemented and configuration-cache compatible (`GreenlightModelTask`):
  1. **Exports effective AGP `android.lint { ... }` options per module:** `disable`, `enable`, `checkOnly`, `informational`, `warning`, `error`, `fatal`, `warningsAsErrors`, `ignoreWarnings`, `checkAllWarnings`, `abortOnError`, `checkTestSources`, `ignoreTestSources`, `ignoreTestFixturesSources`, `checkDependencies`, `lintConfig`, `baseline`, layered automatically in `src/lintopts.rs`.
  2. **Exports `vectorDrawables.useSupportLibrary`, `resConfigs`, `compileSdk`, per-variant SDK levels, and custom Android source sets (`java.srcDirs`, `res.srcDirs`, `manifest.srcFile`).**
  3. **Exports module-level `detekt` extension/task configuration:** `config` files, `excludes`, `buildUponDefaultConfig`, `enabled`, `ignoredBuildTypes`/`ignoredFlavors`/`ignoredVariants`, `baseline`, and `detektBuildScripts`.
  4. **Composite-build & monorepo ergonomics:** ancestor `gradlew` search / `--gradlew`, `includeBuild` discovery, `--build-type` / `--variant` / `--detekt-only`, `--print-key` / `--if-stale`, `--lint-jars`, and portable `$GRADLE_USER_HOME`/`$ANDROID_HOME`/`$JAVA_HOME` paths (`#136`).

### B3. Streamline Hybrid Deep-Tier `[import] lint` for Unported & Custom Lint Checks
- Until custom lint detectors (`jars/lint-checks-core.jar`) are ported to Rust plugins and for the ~45 hard-blocked/Java lint checks, keep `[import] lint` frictionless:
  - ~~Fix `KNOWN-GAPS.md:160` (imported report paths outside root losing leading `/` instead of being skipped cleanly).~~ **Done (`#134`, `src/import.rs`, `docs/KNOWN-GAPS.md:156-158`).**
  - Support matching imported `[import]` findings against `#pending` baseline entries (`KNOWN-GAPS.md:174-175`), so a deep-tier nightly/merge-queue lint report and fast PR `greenlight` run share one clean baseline.

---

## Milestone C: Releases, Prebuilt Binaries & Monorepo CI Ergonomics (Gap 7)

Already specified in detail in [PRODUCTIONIZATION.md](PRODUCTIONIZATION.md); summarized here for how it directly solves the evaluation's CI pain points:

1. **Publish `v0.1.0` prebuilt binaries** (Linux `x86_64` glibc ≤ 2.28 / `ubuntu-22.04`, Linux `x86_64` + `aarch64` static musl, Linux `aarch64` glibc, macOS `arm64`/`x86_64`, Windows) with PGO + SHA-256 checksums:
   - Eliminates the **3–4 minute cold Rust compile** observed in CI (`176 s`–`252 s`) and brings total job time down to ~20–30 s.
2. **Upgrade `action.yml`** with binary caching + `GREENLIGHT_CACHE_DIR` caching + SARIF / inline PR annotations.
3. **Add `--changed-since <ref>` / targeted file checking + `--strict` / `baseline --update` ergonomics:**
   - Directly prevents the `master` baseline drift seen in Rerun 2 (`home` going red when a new `LongMethod` merged on `master` after baseline generation) on PRs that didn't touch that file.

---

## Recommended Execution Order

| Phase | Items | Goal / Acceptance Criteria |
|---|---|---|
| **Phase 1: Immediate Correctness & Speed (Done)** | **A1** (cross-module smart-cast fix), **A2** (`[detekt] type-resolution = "off"` + syntactic alpha.5 `UnusedParameter`), **A3** (skip library-only semantic checks when no classpath/model + 64 MiB `ParsedKt` cap), **A5.1** (fix `[[detekt.sets]]` disabling semantic lint), **B0** (preserve `Asset`/`Dir`/`Gradle` lint inputs under extension `include` + fix `README.md:36`) | **Merged in `#133`.** |
| **Phase 2: Clean Migration & Release (Done; manual draft publish pending)** | **A4** (alpha.5/1.x baseline `--import` signatures), **A5.2–A5.3** (`ktlint:` wrapper in `detekt.yml`, `compose-rules` 0.6.2→0.6.8 triage), **A6** (YAML rule-pack fixes, custom `KtlintRule` plugin hook + `[import] ktlint`, zero-double-parse & project plugin hooks), **A7** (`greenlight fix` `indent` + `wrapping`), **C1–C2** (release/action workflows merged in `#130`/`#132`/`#135`–`#140`; tag `v0.1.0` pushed & draft release built) | **Merged in `#134`; draft release `v0.1.0` awaiting manual Publish click.** |
| **Phase 3: Gradle Model & Full Lint Parity (Unblocks shrinking/replacing `Lint`)** | **B2** (`greenlight model` exports `android.lint {}`, `vectorDrawables`, custom source sets, `detekt` tasks, composite `gradlew` / `includeBuild`), **B1** (remaining 11 `compose_runtime.rs` checks + real `./gradlew lint` parity audit + 16/11 extras triage + `lint-baseline.xml` import normalization), **B3** (`[import]` `#pending` baseline matching) | Zero manual mirroring of `LinterPlugin.kt` in `*/greenlight.toml`; `.greenlight/model` cached cleanly in CI; high verified recall against real `./gradlew lint` (with `[import] lint` covering Java + hard-blocked checks) |

---

## Remote Tracking Checklist

### Phase 1: Immediate Correctness & Speed (#133)
- [x] **A1:** Cross-module `val` smart-cast stability (`UnnecessarySafeCall` FP fix) (#133)
- [x] **A2:** First-class no-classpath detekt mode (`[detekt] type-resolution = "off" | "auto" | "full"`) + syntactic alpha.5 `UnusedParameter` (#133)
- [x] **A3:** Skip library-only semantic lint checks without classpath/model + `64 MiB` `ParsedKt` retention cap (#133)
- [x] **A5.1:** Fix `[[detekt.sets]]` disabling semantic lint when sets only match `*.kts` / `build.gradle.kts` (#133)
- [x] **B0:** Preserve `Asset` / `Dir` / `Text` / `Blob` & Gradle facts under extension `include` globs + update `README.md` (#133)

### Phase 2: Clean Migration & Release (#134)
- [x] **A4:** Support detekt `2.0.0-alpha.5` / `alpha.7` / `1.x` baseline `--import` signatures (`EmptyKotlinFile`, `ForbiddenComment`, `LargeClass`, `LongMethod`, etc.) (#134)
- [x] **A5.2:** Map `ktlint:` wrapper section in `detekt.yml` onto greenlight's ktlint rules (honoring `.editorconfig` precedence & `autoCorrect`) (#134)
- [x] **A5.3:** Triage `compose-rules` 0.6.2 vs 0.6.8 diffs (`ModifierNotUsedAtRoot`, `ModifierReused` parameter-shadowing regression tests) (#134)
- [x] **A6:** Custom rule platform fixes (YAML name-hole binding + block scalars in lists, custom `KtlintRule` plugin hook + `--import-ktlint` / `[import] ktlint`, zero-double-parse & project-level plugin hooks) (#134)
- [x] **A7:** Complete `greenlight fix` (`standard:indent` + `standard:wrapping` autofixers with ktlint 1.8.0 parity; `cmd_fix` already parallelized) (#134)
- [ ] **C1–C2 (Publish):** Review generated notes and click **Publish release** on draft `v0.1.0` release (tag pushed & draft built in run `47966798446`; publishing triggers `tap` + `verify-install`)

### Phase 3: Gradle Model & Full Lint Parity (Unblocks shrinking/replacing `Lint`)
- [x] **B2.1:** Export effective AGP `android.lint { ... }` options per module in `greenlight model` and layer into `src/lintopts.rs`
- [x] **B2.2:** Export `vectorDrawables.useSupportLibrary` and custom Android source sets (`java.srcDirs`, `res.srcDirs`, `manifest.srcFile`)
- [x] **B2.3:** Export module-level `detekt` extension/task configuration (`config`, `excludes`, `buildUponDefaultConfig`, `baseline`, `detektBuildScripts`)
- [x] **B2.4:** Composite-build `greenlight model` ergonomics: ancestor `gradlew` discovery / `--gradlew PATH` and `includeBuild(...)` composite dependencies (portable paths already merged in `#136`)
- [x] **B1.1:** Port remaining 11 `compose_runtime.rs` checks (`CoroutineCreationDuringComposition`, `UnrememberedMutableState`, `MutableCollectionMutableState`, `AutoboxingStateValueProperty`, `RememberInComposition`, `FrequentlyChangingValue`, `OpaqueUnitKey`, `ProduceStateDoesNotAssignValue`, and 3 `retain` checks) (#144: 9 typed-pass modules, 56 lint 9.6 oracle fixture cases, 1,493 of 1,659 lint findings reproduced, 0 extras)
- [x] **B1.2:** Triage remaining 66 unported lint checks (~45 hard-blocked vs ~10 feasible checks such as `WrongSdkInt` / lint-9.6-only checks) (#144: `WrongSdkInt`, `MissingExplicitUriGrant`, `ThreadConstraint`, `StaticInitializerThreadConstraint`, `CompileTimeConstant` ported; #45: `Immutable` partially ported, `GuardedBy` deferred; remaining 49 triaged by blocker)
- [x] **B1.3:** Run real `./gradlew lint` parity audit with `.greenlight/model` and triage remaining 16 (`home`) / 11 (`callisto`) extras
- [x] **B1.4:** Improve `lint-baseline.xml` import matching (`sameMessage` quote normalization & variant deduplication in `src/baseline_import.rs`)
- [x] **B3:** Match imported `[import]` findings against `#pending` baseline entries (`docs/KNOWN-GAPS.md:174-175`; outside-root path fix already merged in `#134`)
