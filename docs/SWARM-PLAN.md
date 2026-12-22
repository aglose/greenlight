# Swarm Execution Plan — Remaining Priorities

> **Historical record:** its waves are complete, and its worker rules, paths and counts were for one VM. Do not follow them.

> **Baseline:** `main` @ `d29e437f` (after PRs #93–#97)
>
> **Current unported count (`greenlight rules --unported`):** **200** rules (`53` detekt [`44` type + `9` compose-rules placeholders], `147` Android lint, `0` ktlint check mode)
>
> **Live status (2026-12-06, `main` @ `25361694`):** **Waves 0–7 complete (`#99`–`#125`).**
> All feasible in-repo priorities are merged: Waves 0–4 (`#99`–`#112`, `#116`), Wave 5 (`#117` ktlint autofixers `44 -> 80/101`, `#119` `#40` speedup `-29%` full-corpus / `0.0ms` pass-2 parse, `#120` Priority 2 audit + `#21` `<option>` + `#16` model fields + `GetLocales`/`VulnerableCordovaVersion`), plugin `OnceLock`/`RwLock` race fix (`#122`), Wave 6 (`#121` `#41`, `#123` `#42`/`#44`, `#124`+`#125` `#43` — all `42/42` feasible detekt type rules), and Wave 7 (`#113` `#26` custom API, `#114` lint 9.6 audit).
> **`greenlight rules --unported`:** **77** (`11` detekt [`2` Layer-7 diagnostics + `9` compose-rules placeholders], `66` Android lint, `0` ktlint check mode).
> **`greenlight rules` (ported):** **953** (`574` lint, `277` detekt, `102` ktlint).
> **Oracle note:** new lint fixtures must use lint **9.6** (`tools/lint/oracle.sh` is AAR-aware; see Section 3 gate 2 & Wave 7 sign-off).
>
> **Goal:** Execute every remaining in-repo priority in one coordinated multi-wave swarm with zero over-reports, zero compiler warnings (`RUSTFLAGS="-D warnings"`), zero new crate dependencies, and real-tool oracle parity on every PR.

---

## 1. Status of Priorities & Scope Boundaries

### Already Done on `main`
- **Priority 1 (`ConvertToWebp`)**: Done (#79).
- **Priority 3 (`UnclosedTrace`, `PictureInPictureIssue`, `AppBundleLocaleChanges`)**: Done (#80, #86, #90).
- **Priority 4 (`AppCompatCustomView`, `MissingPermission` CLI + `.greenlight/model` AAR manifests)**: Done (#82, #84, #86).
- **Priority 5 (`StaticFieldLeak`, `PrivateApi`, `DiscouragedPrivateApi`, `SoonBlockedPrivateApi`, `BlockedPrivateApi`)**: Done (#85, #92).
- **Parity & Cleanup (`#33`, `#35`, inventory guard, +20 lint type checks across `#45`/`#46`/`#49`)**: Done (#92–#97).

### Remaining Open Checklist Counts (`main` @ `d29e437f`)

| Issue | Scope | Total | Ported | Left | Swarm Wave |
|---|---|---:|---:|---:|---|
| `#41` | detekt potential-bugs | 23 | 12 | 11 | Wave 6 (9 checks; 2 Layer-7 compiler diagnostics gated) |
| `#42` | detekt standard-library | 24 | 15 | 9 | Wave 6 |
| `#43` | detekt style | 27 | 9 | 18 | Wave 6 |
| `#44` | detekt coroutines / perf / misc | 19 | 13 | 6 | Wave 6 |
| `#45` | lint Correctness | 50 | 29 | 21 | Waves 1–2 |
| `#46` | lint Security, Performance, Accessibility | 19 | 10 | 9 | Wave 1 (8 checks; `NotificationTrampoline` excluded below) |
| `#47` | lint Compose and Navigation | 29 | 2 | 27 | Wave 4 (unclaimed ~14 checks; **11 runtime checks CLAIMED**) |
| `#48` | lint AndroidX | 24 | 5 | 19 | Waves 3–4 |
| `#49` | lint platform APIs and SDK levels | 29 | 22 | 7 | Waves 1 & 3 (6 checks; `WrongSdkInt` blocked on API 36) |
| `#50` | lint Wear, build, lint-implementation | 19 | 3 | 16 | Wave 4 |
| `#23` | ktlint autofix (steps 5–6) | 101 | 44 | 57 | Wave 5 |
| `#16` / `#19` / `#21` / `#26` | Model placeholders, binary/ELF checks, lint `<option>`, custom API, Wave-2 speed | — | partial | open | Waves 5 & 7 |

### Explicitly Quarantined / Out of Scope for This Swarm

1. **Claimed by another session — DO NOT TOUCH (PR #89 / `docs/PLAN.md` lines 101–107):**
   - The **11 remaining `#47` Compose runtime checks** in `src/rules/lint/compose_runtime.rs`:
     `CoroutineCreationDuringComposition`, `UnrememberedState`, `MutableCollectionMutableState`, `AutoboxingStateValueProperty`, `RememberInComposition`, `FrequentlyChangingValue`, `OpaqueUnitKey`, `ProduceStateDoesNotAssignValue`, `RetainRememberObserver`, `RetainLeaksContext`, `RetainingDoNotRetainType`.
2. **External-project-only priorities (require access to the external large Android repo):**
   - **Priority 2**: Running real `./gradlew lint` on the large Android project to separate stale baseline entries from real misses on `IconMissingDensityFolder` (132), `VectorPath` (42), `TrustAllX509TrustManager` (28), and `MissingTranslation` (13). *(In-repo action in Wave 5: adversarial code audit & fixture hardening of those 4 detectors so known local edge cases are fixed before the external run.)*
   - **Priority 6**: Configuring `[import] lint` on the external large Android project for its custom lint jar (greenlight's `[import]` support already works).
3. **Hard blockers / intentionally out of scope (34 lint checks — keep in `UNPORTED` / `NOT_PORTED`):**
   - **Java-source-only (`#15`, Track J — 5 checks):** `KotlinPropertyAccess`, `LambdaLast`, `NoHardKeywords`, `LintImplUseKotlin`, `NotificationTrampoline` (lint 8.9.0 rejects Kotlin `KtLightClassForSourceDeclaration` as `PsiBinaryFile`).
   - **Groovy scripts / IDE-only / non-CLI-measurable (7 checks):** `AccidentalOctal`, `GradleGetter`, `NotInterpolated`, `DevModeObsolete`, `GradleIdeError`, `TestManifestGradleConfiguration`, `FragmentGradleConfiguration`.
   - **Network / Play SDK Index / Date / AGP-version-dependent (18 checks):** `AppLinksAutoVerify`, `AndroidGradlePluginVersion`, `BomWithoutPlatform`, `GradleDependency`, `NewerVersionAvailable`, `OutdatedLibrary`, `PlaySdkIndexDeprecated`, `PlaySdkIndexGenericIssues`, `PlaySdkIndexNonCompliant`, `PlaySdkIndexVulnerability`, `RiskyLibrary`, `EditedTargetSdkVersion`, `ExpiredTargetSdkVersion`, `ExpiringTargetSdkVersion`, `GradleDeprecatedConfiguration`, `GradlePluginVersion`, `R8GradualApi`, `LifecycleAnnotationProcessorWithJava8`.
   - **Missing SDK platform data / oracle-silent (4 checks):** `WrongSdkInt` (needs API 36 `VERSION_CODES_FULL`), `InvalidPurposeString` & `MissingPurpose` (`data/permission-versions.xml` absent from `platforms/android-35/data/`), `ContextCastToActivity` (measured silent on `activity-compose 1.13.0`).

---

## 2. Swarm Architecture & Concurrency Protocol

This VM has **2 vCPUs / 7.8 GiB RAM / 83 GiB free disk**, and `swarm(workspace: "share")` shares the main directory rather than creating separate worktrees automatically. Every wave MUST obey these rules:

### Worktree & Build Isolation
1. **Explicit git worktrees created by `@coordinator` before spawning each wave:**
   ```bash
   git worktree add /home/antigravity/aglose/wt-<worker> -b swarm/<worker> main
   ```
   - Workers work **exclusively** inside `/home/antigravity/aglose/wt-<worker>` (all `Cwd` and absolute file paths).
   - Workers NEVER touch `/home/antigravity/aglose/greenlight`, NEVER run `git checkout`/`git branch`, NEVER edit `docs/PLAN.md`, and NEVER push or open PRs directly.
2. **Concurrency cap:** At most **3 active workers** per wave (prevents RAM/swap OOM and API quota spikes). Kill finished workers and `git worktree remove` each worktree immediately after its branch is pushed so disk and worker slots stay clean.
3. **Mandatory build env for every worker command:**
   ```bash
   [ -f "$HOME/.local/share/dittomark-env.sh" ] && source "$HOME/.local/share/dittomark-env.sh"
   CARGO_BUILD_JOBS=1
   RUST_MIN_STACK=16777216
   RUSTFLAGS="-D warnings"
   GREENLIGHT_CI_JARS=/home/antigravity/aglose/greenlight/target/ci-libs
   ```
   - Never override `CARGO_TARGET_DIR` (each worktree uses its own `target/` to avoid Cargo package lock contention).
   - Always write per-worktree classpath files:
     - `./tools/ci/lint-classpath.sh -o target/lint-classpath.txt`
     - `./tools/ci/classpath.sh -o target/classpath.txt`
4. **Conflict-free ownership & live doc updates per wave:**
   - No two concurrent workers in the same wave edit the same `.rs` rule file, `src/rules/lint/types.rs`, `src/sem/*`, `tools/ci/*`, or `docs/PLAN.md`.
   - **Mandatory doc update by every agent:** Before requesting `@verifier` review, every worker MUST update its dedicated subsection under `## 6. Live Execution Log` in `docs/SWARM-PLAN.md` (recording status, checks ported, oracle fixture counts, commit SHA, and any measured gaps/blockers). Because each worker has its own separated subsection, parallel updates rebase/merge cleanly; `verifier` rejects any branch that forgets this update.
   - Any shared infrastructure (`DataFlowAnalyzer` helper, AndroidX/Compose AARs in `lint-classpath.sh`, `Sem` helpers) lands in **Wave 0** (or between waves) BEFORE dependent workers branch from `main`.
   - When multiple workers in a wave add new lint modules, only `src/rules/lint/mod.rs`, `src/rules/inventory.rs`, and separate Section 6 subsections in `docs/SWARM-PLAN.md` overlap — coordinator merges sequentially and rebases any conflict cleanly.
5. **Quota / stall resilience:**
   - Coordinator checks `read_board(status=true)` if a worker goes quiet; wake any worker that parked on `waiting` without posting.
   - If a worker hits quota exhaustion, switch model via `swarm(action: "model", ...)` (or replace under a fresh name reusing the intact `wt-<worker>` directory if already unloaded).

---

## 3. Mandatory Code Accuracy & Verification Gates

Every single worker branch MUST pass all 7 gates (enforced independently by the read-only `verifier` worker before `@coordinator` merges to `main`):

1. **Source-truth specification (no guessing):**
   - **Android lint checks:** Disassemble the real detector in `/opt/android-sdk/cmdline-tools/latest/lib/lint/tools.lint-checks.jar` (and `tools.lint-api.jar` or AndroidX AAR `lint.jar` when applicable) via `javap -p -c`. Verify exact issue ID, `default_active`, `Severity`, `Constraints` (`minSdk`/`targetSdk`/`isAndroidProject`/`notAndroidProject`), UAST location (`getLocation` vs `getNameLocation`), and message formatting.
   - **Detekt type rules:** Match detekt `2.0.0-alpha.7` (`--analysis-mode full`) messages, spans, config options, and default active state per `docs/PORTING-TYPES.md`.
   - **ktlint fixers:** Match ktlint `1.8.0` byte-for-byte before/after edits per `tests/ktlint_fix.rs`.
2. **Real oracle fixtures (zero over-reports):**
   - Lint checks: fixtures under `tests/fixtures/lint-types/<module>/<case>/` with `expected.xml` generated by `tools/lint/oracle.sh`.
   - **Lint oracle version (from the w7 audit, #114):** generate `expected.xml` with lint **9.6** (32.6.0-alpha02, K2 UAST), the project oracle in `docs/PORTING-LINT.md`, not lint 8.9.0 (K1). Waves 1–4 used 8.9.0, and 20 of their 87 fixtures differed under 9.6 (fixed or recorded in `docs/KNOWN-GAPS.md`). `tools/lint/oracle.sh` now extracts AARs (`classes.jar` on `--libraries`, `lint.jar` on `--lint-rule-jars`), because 9.6's command line silently ignores `.aar` files on `--libraries` and reports no AndroidX findings. Check that each `expected.xml` header says `by="lint 9.6.0-alpha02 …"`. On the Mac host, the wrapper is `tools/lint96` in a scratchpad (see `docs/PORTING-LINT.md`), built from `~/.gradle/caches/modules-2/files-2.1/com.android.tools.lint/*/32.6.0-alpha02`. On the VM, assemble the same jars.
   - Detekt checks: fixtures under `tests/fixtures/types/<RuleName>/` with `expected.xml` generated by `tools/types/oracle.sh`.
   - **Zero over-reports** (`0 extra`) and exact file, line, column, message, and severity parity. If a check is measured silent or Java-only under the real oracle (like `NotificationTrampoline` or `ContextCastToActivity`), move it to detector `UNPORTED` with the exact measured reason instead of risking over-reports.
3. **Adversarial negative & boundary coverage:**
   - Every fixture set must include negative cases: safe workarounds, subclass/interface boundaries, nullability/safe-call cases, `minSdk`/`targetSdk` gating (separate fixture dir when manifest-gated), `@Suppress`/`@SuppressLint`, and opt-in toggling (`greenlight.toml` / `requires.txt`).
4. **Warm-cache integrity:**
   - `tests/lint_types.rs` runs every fixture cold, recording, and warm (`!warm.stats.lib_opened`). All 3 passes must produce identical findings and the warm pass must open zero archives.
5. **Full test suite & zero warnings (verified independently by `verifier`):**
   ```bash
   CARGO_BUILD_JOBS=1 RUSTFLAGS="-D warnings" RUST_MIN_STACK=16777216 \
     GREENLIGHT_CI_JARS=/home/antigravity/aglose/greenlight/target/ci-libs \
     GREENLIGHT_TEST_CLASSPATH=$(./tools/ci/classpath.sh -o target/classpath.txt) \
     GREENLIGHT_TEST_LINT_CLASSPATH=$(./tools/ci/lint-classpath.sh -o target/lint-classpath.txt) \
     GREENLIGHT_REQUIRE_CLASSPATH=1 \
     cargo test --locked --no-fail-fast
   CARGO_BUILD_JOBS=1 RUSTFLAGS="-D warnings" cargo check --release --all-targets --locked
   ```
   - Zero failures across unit tests (including `inventory_has_no_duplicates_or_ported_rules`), `fixtures`, `lint_types`, `model_lint`, `baseline_import`, `detekt_sets`, `ktlint_fix`, `lint_options`, `parser`, and `plugin`.
6. **Hygiene, scope, & doc updates:**
   - Worker updated its dedicated `## 6. Live Execution Log` subsection in `docs/SWARM-PLAN.md` (and did not touch `docs/PLAN.md` or other workers' files/subsections).
   - `git diff --check` clean (no trailing whitespace or extra EOF blank lines).
   - Zero new dependencies in `Cargo.toml`.
   - All existing `tests/fixtures/` (`ktlint`: 216, `detekt`: 527, `lint`: 1057) have `0 differ`.
7. **GitHub Actions CI green before squash-merge:**
   - Push branch, open PR, wait for GitHub Actions `test` (`tools/ci/test.sh` in `--release`) to pass, squash-merge with `--delete-branch`, and roll up `docs/PLAN.md` at wave boundaries.

---

## 4. Detailed Wave-by-Wave Execution Plan

### Wave 0 — Shared Infrastructure & Oracle Preparation (`w0-infra`, 1 PR)
*Land on `main` before spawning Wave 1's `dataflow` workers so no two workers contend on shared files.*

1. **Shared `DataFlowAnalyzer` helper (`src/rules/lint/dataflow.rs`, exported via `src/rules/lint/mod.rs`):**
   - Lightweight intra-procedural local-variable / chained-builder / receiver-escape / call-tracking helper over `Typed` matching lint's `DataFlowAnalyzer` (`returnsSelf`, local assignments, scope functions `apply`/`also`/`let`/`run`, field escapes, return escapes).
   - Unblocks Wave 1 (`Recycle`, `Wakelock`, `WakelockTimeout`, `ApplySharedPref`, `CommitPrefEdits`, `CommitTransaction`) and Wave 3 (`DetachAndAttachSameFragment`, `EnqueueWork`, `IdleBatteryChargingConstraints`, `PendingBindings`).
2. **Checksummed AndroidX & unclaimed Compose AARs (`tools/ci/lint-classpath.sh` + `tools/ci/lint-classpath.sha256`):**
   - Add pinned, SHA-256-verified Maven artifacts needed for Waves 3 & 4 (`#48` and unclaimed `#47`):
     - AndroidX: `androidx.appcompat:appcompat`, `androidx.fragment:fragment`, `androidx.activity:activity`, `androidx.activity:activity-compose`, `androidx.lifecycle:lifecycle-livedata-core`, `androidx.lifecycle:lifecycle-runtime`, `androidx.lifecycle:lifecycle-viewmodel`, `androidx.navigation:navigation-runtime`, `androidx.navigation:navigation-common`, `androidx.work:work-runtime`, `androidx.work:work-rxjava2`, `androidx.recyclerview:recyclerview`, `androidx.test.uiautomator:uiautomator`.
     - Compose (unclaimed non-runtime): `androidx.compose.ui:ui-android`, `androidx.compose.foundation:foundation-android`, `androidx.compose.material3:material3-android`, `androidx.compose.animation:animation-android`.
   - Extract each AAR's `lint.jar` into `/tmp/androidx-lint-jars/` so Wave 3/4 workers can `javap -p -c` the real AndroidX/Compose detectors and pass custom rule jars for oracle parity.
3. **Detekt `2.0.0-alpha.7` oracle jar (for Wave 6):**
   - Download `detekt-cli-2.0.0-alpha.7-all.jar` to `/home/antigravity/.cache/greenlight-tools/` (not committed to git) and smoke-test `tools/types/oracle.sh` on one existing fixture.
4. **9-check `lint 8.9.0` jar audit:**
   - Audit the 9 checks absent from `/opt/android-sdk/cmdline-tools/latest/lib/lint/tools.lint-checks.jar` (`CompileTimeConstant`, `GuardedBy`, `Immutable`, `ReflectionAnnotation`, `ThreadConstraint`, `StaticInitializerThreadConstraint`, `MemberExtensionConflict`, `MissingExplicitUriGrant`, `Aligned16KB`) against extracted AndroidX AAR `lint.jar`s and Google Maven `com.android.tools.lint:lint-checks`, recording findings in Section 6 (`### Wave 0 — w0-infra`).

---

### Wave 1 — Finish `#49` Platform APIs & `#46` Security / Performance / Accessibility (3 Workers)
*All checks need only `android.jar` + `kotlin-stdlib` (plus Wave 0 `dataflow.rs` for `w1-cleanup-flow`).*

| Worker | Branch / Worktree | Owned Files | Target Checks (Count) | Notes |
|---|---|---|---|---|
| `w1-platform-49` | `swarm/w1-platform-49` (`wt-w1-platform-49`) | `src/rules/lint/view_type.rs`, `src/rules/lint/missing_class.rs`, `src/rules/lint/sdk_int.rs`, `src/rules/lint/instant_app.rs` (upgrade existing stubs; zero `mod.rs`/`inventory.rs` edits) | `WrongViewCast`, `FindViewByIdCast`, `Instantiatable`, `InnerclassSeparator`, `AnnotateVersionCheck`, `InstantAppCall` (**6**, `#49` + `#45`) | `AnnotateVersionCheck` uses `Model::kind == Library` (plus CLI fixture). If `InstantAppCall` or any check is provably blocked/silent under lint 8.9.0, keep it in `UNPORTED` with the exact measured reason. |
| `w1-security-46` | `swarm/w1-security-46` (`wt-w1-security-46`) | `src/rules/lint/accessibility_scroll.rs`, `src/rules/lint/object_animator.rs`, `src/rules/lint/synthetic_accessor.rs`, `src/rules/lint/unsafe_intent_launch.rs`, `mod.rs`, `inventory.rs` | `AccessibilityScrollActions`, `AnimatorKeep`, `ObjectAnimatorBinding`, `SyntheticAccessor`, `UnsafeIntentLaunch` (**5**, `#46` + `#45`) | `AnimatorKeep` + `ObjectAnimatorBinding` share `ObjectAnimatorDetector`. `SyntheticAccessor` is opt-in (`default_active: false`). |
| `w1-cleanup-flow` | `swarm/w1-cleanup-flow` (`wt-w1-cleanup-flow`) | `src/rules/lint/cleanup.rs`, `src/rules/lint/wakelock.rs`, `mod.rs`, `inventory.rs` | `Recycle`, `Wakelock`, `WakelockTimeout` (**3**, `#46`), `ApplySharedPref`, `CommitPrefEdits`, `CommitTransaction` (**3**, `#45`) | Built on Wave 0 `dataflow.rs` (`CleanupDetector` + `WakelockDetector`). Starts right after `w0-infra` merges. |

**Wave 1 checkpoint:** Verifier + Coordinator merge all 3 PRs and roll up `docs/PLAN.md`. Expected drop: **-16 to -17** unported (`200 -> ~183`).

---

### Wave 2 — Finish `#45` Lint Correctness (3 Workers)
*Completes the remaining checks in `#45` (plus any external-lint checks identified by `w0-infra`'s 9-check audit).*

| Worker | Branch / Worktree | Owned Files | Target Checks (Count) | Notes |
|---|---|---|---|---|
| `w2-correctness-ann` | `swarm/w2-correctness-ann` (`wt-w2-correctness-ann`) | `src/rules/lint/guarded_by.rs`, `src/rules/lint/half_float.rs`, `src/rules/lint/immutable.rs`, `src/rules/lint/reflection_annotation.rs`, `src/rules/lint/thread_constraint.rs`, `src/rules/lint/compile_time_constant.rs`, `mod.rs`, `inventory.rs` | `HalfFloat`, plus `CompileTimeConstant`, `GuardedBy`, `Immutable`, `ReflectionAnnotation`, `ThreadConstraint`, `StaticInitializerThreadConstraint` per Wave 0 audit (**#45/#46**) | Check `default_active` per `javap` and check Wave 0 audit for whether the absent-in-8.9.0 checks live in newer lint jars or AndroidX AARs vs stay cleanly documented in `UNPORTED`/`NOT_PORTED`. |
| `w2-correctness-calls` | `swarm/w2-correctness-calls` (`wt-w2-correctness-calls`) | `src/rules/lint/appcompat_method.rs`, `src/rules/lint/diff_util.rs`, `src/rules/lint/member_extension_conflict.rs`, `src/rules/lint/missing_explicit_uri_grant.rs`, `src/rules/lint/on_click.rs`, `mod.rs`, `inventory.rs` | `AppCompatMethod`, `DiffUtilEquals`, `OnClick`, plus `MemberExtensionConflict` & `MissingExplicitUriGrant` per Wave 0 audit (**#45**) | `AppCompatMethod` is opt-in; `DiffUtilEquals` uses Wave 0 `recyclerview` AAR. |
| `w2-correctness-misc` | `swarm/w2-correctness-misc` (`wt-w2-correctness-misc`) | `src/rules/lint/registered.rs`, `src/rules/lint/slices.rs`, `src/rules/lint/view_binding_type.rs`, `src/rules/lint/webview_api_availability.rs`, `src/rules/lint/wrong_thread_interprocedural.rs`, `mod.rs`, `inventory.rs` | `Registered`, `Slices`, `ViewBindingType`, `WebViewApiAvailability`, `WrongThreadInterprocedural` (**5**, `#45`) | `WebViewApiAvailability`: read `webview-api-versions.xml` lazily from `tools.lint-checks.jar` (same pattern as `PrivateApiDb` in PR #92). `WrongThreadInterprocedural` is opt-in; bounded intra-project call-graph walk. |

**Wave 2 checkpoint:** Verifier + Coordinator merge all 3 PRs and roll up `docs/PLAN.md`. Completes **#45**!

---

### Wave 3 — Priority 7: `#48` AndroidX Components + `#49` UIAutomator (3 Workers)
*Uses the checksummed AndroidX AARs & `lint.jar`s prepared in Wave 0. Zero edits to `mod.rs` or `inventory.rs` (all upgrade existing `src/rules/lint/androidx_*.rs` and `pending_bindings.rs` files).*

| Worker | Branch / Worktree | Owned Files | Target Checks (Count) | Notes |
|---|---|---|---|---|
| `w3-androidx-fragment` | `swarm/w3-androidx-fragment` (`wt-w3-androidx-fragment`) | `src/rules/lint/androidx_activity_fragment.rs` | `FragmentLiveDataObserve`, `FragmentBackPressedCallback`, `FragmentAddMenuProvider`, `UseRequireInsteadOfGet`, `DetachAndAttachSameFragment`, `InvalidFragmentVersionForActivityResult` (**6**, `#48`) | `InvalidFragmentVersionForActivityResult` checks `Model::depends_on` version (`fragment < 1.3.0`) with unit/model tests in `tests/model_lint.rs`; others via `Typed` + Wave 0 `dataflow.rs` + real `fragment` AAR `lint.jar` oracle. |
| `w3-androidx-lifecycle-nav` | `swarm/w3-androidx-lifecycle-nav` (`wt-w3-androidx-lifecycle-nav`) | `src/rules/lint/androidx_appcompat.rs`, `src/rules/lint/androidx_lifecycle.rs`, `src/rules/lint/androidx_annotation_experimental.rs`, `src/rules/lint/androidx_navigation.rs` | `UseSupportActionBar`, `UnsafeLifecycleWhenUsage`, `NullSafeMutableLiveData`, `UnsafeOptInUsageError`, `UnsafeOptInUsageWarning`, `WrongStartDestinationType`, `WrongNavigateRouteType`, `MissingSerializableAnnotation`, `MissingKeepAnnotation` (**9**, `#48` + `#47` nav) | All 4 files already registered in `mod.rs`; move each check from `UNPORTED` to `ISSUES`. |
| `w3-androidx-work-misc` | `swarm/w3-androidx-work-misc` (`wt-w3-androidx-work-misc`) | `src/rules/lint/androidx_work.rs`, `src/rules/lint/androidx_uiautomator.rs`, `src/rules/lint/pending_bindings.rs` (or existing module) | `BadConfigurationProvider`, `IdleBatteryChargingConstraints`, `BadPeriodicWorkRequestEnqueue`, `RemoveWorkManagerInitializer`, `EnqueueWork`, `SpecifyForegroundServiceType`, `SpecifyJobSchedulerIdRange`, `UseRxSetProgress2`, `PendingBindings` (**9**, `#48` + Work), `DontUseAccessibilityNodeInfoGetText` (**1**, `#49`) | Completes `#49` (all 28/29 feasible checks; only `WrongSdkInt` awaits API 36) and leaves only `KtxExtensionAvailable` in `#48` (handled in Wave 4). |

**Wave 3 checkpoint:** Coordinator verifies, merges all 3 PRs, updates `docs/PLAN.md`. Expected drop: **-25** unported (`166 -> 141`).

---

### Wave 4 — Priority 7: Unclaimed `#47` Compose + `#50` Wear / Build / Lint-Impl (3 Workers)
*STRICTLY preserves the 11 claimed checks in `src/rules/lint/compose_runtime.rs` untouched.*

| Worker | Branch / Worktree | Owned Files | Target Checks (Count) | Notes |
|---|---|---|---|---|
| `w4-compose-ui-mod` | `swarm/w4-compose-ui-mod` (`wt-w4-compose-ui-mod`) | `src/rules/lint/compose_ui.rs`, `src/rules/lint/compose_foundation.rs` | `ModifierFactoryReturnType`, `ModifierFactoryUnreferencedReceiver`, `UnnecessaryComposedModifier`, `MultipleAwaitPointerEventScopes`, `SuspiciousModifierThen`, `ConfigurationScreenWidthHeight`, `UnusedBoxWithConstraintsScope`, `TextFieldBufferInternalAppend` (**8**, `#47` unclaimed) | Builds on `rules/lint/composable.rs` + Wave 0 Compose UI/Foundation AARs. Does NOT touch `compose_runtime.rs`. |
| `w4-compose-activity-mat` | `swarm/w4-compose-activity-mat` (`wt-w4-compose-activity-mat`) | `src/rules/lint/androidx_activity_fragment.rs` (`LaunchDuringComposition`), `src/rules/lint/androidx_lifecycle.rs` (`LifecycleCurrentStateInComposition`, `ViewModelConstructorInComposable`), `src/rules/lint/compose_material.rs`, `src/rules/lint/compose_animation.rs`, `src/rules/lint/coil.rs` | `LaunchDuringComposition`, `LifecycleCurrentStateInComposition`, `ViewModelConstructorInComposable`, `ConflictingOnColor`, `ConstantContentStateKeyInItemsCall`, `CoilErrorFunction` (**6**, `#47` unclaimed + Coil) | All use `composable.rs`'s `in_composition` port from #91. `CoilErrorFunction` requires Coil 3 AAR (skip & document if unavailable on Google/Maven Central). |
| `w4-wear-build-50` | `swarm/w4-wear-build-50` (`wt-w4-wear-build-50`) | `src/rules/lint/gradle.rs`, `src/rules/lint/manifest.rs`, `src/rules/lint/desugaring.rs`, `src/rules/lint/wear_recents.rs`, `src/rules/lint/activity_icon_color.rs`, `src/rules/lint/lint_detector.rs`, `src/rules/lint/private_resource.rs`, `src/rules/lint/proguard.rs`, `mod.rs`, `inventory.rs` | `CoreLibDesugaringV1`, `DuplicatePlatformClasses`, `GradleCompatible`, `SimilarGradleDependency`, `KaptUsageInsteadOfKsp`, `KtxExtensionAvailable` (`#48`), `WearableBindListener`, `NioDesugaring`, `WearRecents`, `ActivityIconColor`, `GlobalOptionInConsumerRules`, `PrivateResource`, `LintDocExample`, `LintImplDollarEscapes`, `LintImplPsiEquals`, `LintImplUseUast`, `KotlincFE10`, `UElementAsPsi`, `UastImplementation`, `AppIndexingService`, `GradleOverrides`, `MipmapIcons`, `MockLocation`, `IncompatibleMediaBrowserServiceCompatVersion` (**up to 24**, `#50` + `#48` + Gradle-model checks) | Model-driven checks tested in `tests/model_lint.rs`; AAR `proguard.txt`/`public.txt`/`R.txt` read via existing `src/classpath/` zip reader (zero deps). Note: split into 2 PRs if scope exceeds ~2,500 LOC. |

**Wave 4 checkpoint:** Coordinator verifies, merges all 3 PRs, updates `docs/PLAN.md`. Expected drop: **-35 to -38** unported (`141 -> ~103`).

---

### Wave 5 — Speed Work (Wave 2), Track W/M/K Polish, & Priority 2 Defensive Audit (3 Workers)
*Zero rule-port overlap with Waves 1–4; cleanly parallelizable.*

| Worker | Branch / Worktree | Owned Files | Scope | Verification |
|---|---|---|---|---|
| `w5-engine-speed` | `swarm/w5-engine-speed` (`wt-w5-engine-speed`) | `src/engine.rs`, `src/sem/mod.rs`, `src/sem/infer.rs`, `src/sem/flow.rs`, `src/rules/detekt/unused_import.rs` | **Wave 2 Speed Work (`docs/PLAN.md` lines 189–190):** (1) Shared call-resolution memo across rules & flow typing so each call is resolved at most once per file; (2) Cheaper `UnusedImport` lookup; (3) Retain pass-1 syntax trees for pass 2 (gated by memory benchmark) so files are not re-parsed. | Byte-for-byte identical findings across all fixtures (`lint_types`, `fixtures`, `type_fixtures`), plus syntactic-only benchmark check (Speed Rule 1: `<= 5%` regression). |
| `w5-priority2-track-mw` | `swarm/w5-priority2-track-mw` (`wt-w5-priority2-track-mw`) | `src/rules/lint/icon.rs`, `src/rules/lint/vector_path.rs`, `src/rules/lint/trust_all_x509.rs`, `src/rules/lint/translation.rs`, `src/lintopts.rs`, `src/model/`, `src/rules/lint/binary_checks.rs` | (1) **Priority 2 defensive audit:** adversarial fixture audit of `IconMissingDensityFolder`, `VectorPath`, `TrustAllX509TrustManager`, and `MissingTranslation` against real lint 9.6 (32.6.0-alpha02); (2) **`#21`:** read `lint.xml` `<option name=... value=.../>` elements; (3) **`#16`:** `manifestPlaceholders`, `resValue`, `buildConfigField` in `.greenlight/model`; (4) **`#19` binary/ELF checks:** `Aligned16KB` (ELF PT_LOAD `p_align` header check), `TrulyRandom`, `InvalidPackage`, `VulnerableCordovaVersion`, `GetLocales`. | Real lint 9.6 oracle fixtures + `tests/model_lint.rs` + `tests/lint_options.rs`. |
| `w5-ktlint-fix` | `swarm/w5-ktlint-fix` (`wt-w5-ktlint-fix`) | `src/rules/ktlint/*.rs`, `src/fix.rs`, `tests/ktlint_fix.rs` | **`#23` ktlint autofix completion:** implement remaining standard ktlint 1.8.0 fixers (moving from 44/101 toward full standard coverage — token/comment/comma/annotation/wrapping/indentation groups, prioritizing non-destructive deterministic fixers). | Byte-for-byte parity in `tests/ktlint_fix.rs` + idempotency check (<= 3 passes) + 0 regressions in `ktlint_fixtures_match_ktlint` (216 fixtures). |

**Wave 5 checkpoint:** Coordinator verifies benchmarks + full suite, merges all 3 PRs, updates `docs/PLAN.md` & `docs/KNOWN-GAPS.md`.

---

### Wave 6 — Detekt Type Rules (`#41`–`#44`) & Compose-Rules Placeholders (3 Workers)
*Uses `detekt-cli-2.0.0-alpha.7-all.jar` prepared in Wave 0 (`tools/types/oracle.sh`). Zero overlap with lint files.*

| Worker | Branch / Worktree | Owned Files | Target Checks (Count) | Notes |
|---|---|---|---|---|
| `w6-detekt-bugs-41` | `swarm/w6-detekt-bugs-41` (`wt-w6-detekt-bugs-41`) | `src/rules/detekt/*.rs` (`#41` rules), `src/rules/detekt/mod.rs`, `src/rules/inventory.rs` | `CastNullableToNonNullableType`, `NullCheckOnMutableProperty`, `NullableToStringCall`, `UnnecessaryNotNullCheck`, `ElseCaseInsteadOfExhaustiveWhen`, `IgnoredJavaDefaultMethod`, `CastToNullableType`, `ExitOutsideMain`, `PropertyUsedBeforeDeclaration` (**9**, `#41`) | Uses existing `src/sem/flow.rs` + `Sem`. Leaves `UnsafeCast` and `Deprecation` explicitly in `NOT_PORTED` unless Layer 7 diagnostics are scoped cleanly without over-reports. |
| `w6-detekt-stdlib-42-44` | `swarm/w6-detekt-stdlib-42-44` (`wt-w6-detekt-stdlib-42-44`) | `src/rules/detekt/*.rs` (`#42` & `#44` rules), `src/rules/detekt/mod.rs`, `src/rules/inventory.rs` | **#42 (9):** `CouldBeSequence`, `DontDowncastCollectionTypes`, `NestedScopeFunctions`, `ReplaceSafeCallChainWithRun`, `UnnecessaryAny`, `UnnecessaryLet`, `UnnecessaryReversed`, `UseIfEmptyOrIfBlank`, `UseSumOfInsteadOfFlatMapSize`. **#44 (6):** `CoroutineLaunchedInTestWithoutRunTest`, `MissingStackTraceRecoverable`, `SuspendFunInFinallySection`, `SuspendFunSwallowedCancellation`, `SuspendFunWithCoroutineScopeReceiver`, `UnnecessarySubjectlessWhen`. (**15 total**) | Completes **100%** of `#42` (24/24) and **100%** of `#44` (19/19). |
| `w6-detekt-style-43` | `swarm/w6-detekt-style-43` (`wt-w6-detekt-style-43`) | `src/rules/detekt/*.rs` (`#43` rules), `src/rules/detekt/mod.rs`, `src/rules/inventory.rs` | **#43 (18):** `UseDataClass`, `UnnecessaryInnerClass`, `UnnecessaryFullyQualifiedName`, `ForbiddenAnnotation`, `ForbiddenMethodCall`, `ForbiddenNamedParam`, `ForbiddenOptIn`, `ForbiddenSuperclass`, `RedundantExplicitType`, `UnnecessaryCompanionObjectAccess`, `MaxChainedCallsOnSameLine`, `CanBeNonNullable`, `NullableBooleanCheck`, `UnnecessaryChainedSafeCall`, `OptionalUnit`, `DoubleNegativeExpression`, `AvoidDollarLiteralInterpolation`, `CollapseAnnotationUseSiteTargets`. *(Plus 9 compose-rules placeholders if compose-rules oracle jar is available.)* | Completes **100%** of `#43` (27/27). Split into 2 commits/PRs if >3,000 LOC. |

**Wave 6 checkpoint:** Coordinator verifies `type_fixtures_never_over_report` (`GREENLIGHT_TEST_CLASSPATH` + `GREENLIGHT_REQUIRE_CLASSPATH=1`), zero over-reports, full test suite + release check, merges all 3 PRs, and updates `docs/PLAN.md`. Expected drop: **-42 to -51** unported (`~103 -> ~52` total — leaving only the 11 claimed Compose runtime checks, 2 Layer-7 detekt diagnostics, and the 34 hard-blocked/out-of-scope lint checks!).

---

### Wave 7 — Final Hardening, `#26` Custom Detector/Rule API, & Release Sign-Off (Coordinator + 2 Workers)
1. **Worker `w7-custom-api-26` (`#26`): DONE, merged in #113 (`e04b30f7`).** `greenlight::api::{lint,detekt}`, `greenlight parity --custom`, plugin extension `greenlight_plugin_v1_ext`, 3 examples in `docs/CUSTOM-RULES.md` §5.
   - Implement ergonomic `Detector`-shaped and `Rule`-shaped authoring hooks over `Typed` / `Sem` (`resolves_to`, `is_subtype_of`), custom-id import parity, and 3 worked examples documented in `docs/CUSTOM-RULES.md`.
2. **Worker `w7-adversarial-audit` (Accuracy Sign-Off): Waves 1–4 DONE, merged in #114 (`c0611baf`). Still to do at sign-off: the same pass over the Wave 5–6 rules, plus the ~50 Wave 1–4 checks that were only re-run on their existing fixtures (list in the Section 6 log entry).**
   - Run an adversarial parity sweep over all rules added in Waves 1–6 (especially `KNOWN-GAPS.md` "Reviews not done" + new `dataflow.rs` checks): craft edge-case Kotlin inputs (typealiases, star projections, extension receivers, companion objects, nested classes, lambdas, elvis/safe calls, `@Suppress`), run real lint 9.6 / `detekt 2.0.0-alpha.7` on them, and fix any over-report or column/message mismatch.
3. **Coordinator Final Sign-Off: PENDING (blocked on Waves 5 and 6).** `#26` can be closed now (done in #113).
   - Run full CI script (`tools/ci/test.sh` — `--release --locked --no-fail-fast` with `RUSTFLAGS="-D warnings"`).
   - Update `docs/PLAN.md` and `docs/KNOWN-GAPS.md` with exact final `greenlight rules --unported` counts and benchmark numbers.
   - Tick completed checkboxes / close finished GitHub checklist issues (`#42`, `#43`, `#44`, `#45`, `#46`, `#48`, `#49`, `#50`, `#21`, `#26`) and present the final report + handoff notes for external-project Priorities 2 & 6.

---

## 5. Coordinator & Verifier Runbook (Per Wave)

For each wave `N` (Waves 0–7):
1. Ensure `/home/antigravity/aglose/greenlight` is clean on `main` (`git pull --ff-only origin main`).
2. Create up to 3 isolated author worktrees: `git worktree add /home/antigravity/aglose/wt-<name> -b swarm/<name> main`.
3. Keep the read-only `verifier` running across waves; spawn up to 3 authors via `swarm(action: "add", workspace: "inherit", ...)` with explicit worktree path, exact file ownership, `CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`, `GREENLIGHT_CI_JARS`, `-o target/*.txt`, requirement to update their Section 6 subsection in `docs/SWARM-PLAN.md`, and all 7 accuracy gates.
4. Park via `swarm_wait` (zero tokens while waiting); answer board questions promptly.
5. Authors post `@verifier [ready] <worker> swarm/<worker> <sha> <summary>` when finished. `verifier` checks diff scope, oracle fidelity, `docs/SWARM-PLAN.md` update, and full test/release verification in `/home/antigravity/aglose/wt-<worker>`, then posts `@coordinator [verified] ...` (or sends actionable fixes back to `@<worker>`).
6. Upon `@coordinator [verified]`: push `swarm/<worker>`, open PR via separate `gh pr create`, bookmark `.url.json`, remove `wt-<worker>`, and `swarm(action: "kill", name: "<worker>")`.
7. Once all wave PRs pass GitHub Actions CI, squash-merge them into `main` (rebasing any 1-line `inventory.rs`/`mod.rs`/`SWARM-PLAN.md` conflict), roll up `docs/PLAN.md`, and start Wave `N+1`.

---

## 6. Live Execution Log

*Each worker updates ONLY its own subsection below before requesting `@verifier` review.*

### Wave 0 — w0-infra
- Status: ready for review
- Deliverables:
  1. `src/rules/lint/dataflow.rs` (exported via `pub(super) mod dataflow;` in `src/rules/lint/mod.rs`): intra-procedural `DataFlowAnalyzer` (`FlowState`, `VarId`, `DataFlowHandler`, `EscapeTracker`, `TargetMethodSpec`, `TargetMethodTracker`, `is_missing_target`, `enclosing_method`, `default_returns_self`, `default_ignore_argument`, `default_failed_resolve`, `resolve_ref`, scope functions `apply`/`also`/`let`/`run`/`with`/`takeIf`/`takeUnless`, chained receivers, assignments, `if`/`when`/`try`/`?:` including tracked local refs in branch tails, return/field/array/argument/extension escapes, callable refs, and conservative `uncertain`/`failed_resolve` silence).
  2. `tools/ci/lint-classpath.sh` + `tools/ci/lint-classpath.sha256`: pinned 46 checksummed jars/AARs from Google Maven & Maven Central including all 17 requested AndroidX/Compose libraries (using `-android` AARs where KMP root artifacts lack `classes.jar`: `lifecycle-runtime-android:2.11.0`, `lifecycle-viewmodel-android:2.11.0`, `navigation-runtime-android:2.9.6`, `navigation-common-android:2.9.6`) plus required runtime/transitive/companion artifacts (`core:1.19.1`, `annotation-experimental:1.5.1`, `lifecycle-common-jvm:2.11.0`, `lifecycle-runtime-compose-android:2.11.0`, `lifecycle-viewmodel-compose-android:2.11.0`, `lifecycle-viewmodel-savedstate-android:2.11.0`, `savedstate-android:1.4.0`, `navigationevent-android:1.0.0`, `startup-runtime:1.2.0`, `core-common:2.2.0`, `listenablefuture:1.0`, `rxjava:2.2.9`, `jspecify:1.0.0`, `kotlinx-serialization-core-jvm:1.7.3`, `ui-unit-android:1.13.0`, `ui-geometry-android:1.13.0`, `ui-graphics-android:1.13.0`, `ui-text-android:1.13.0`, `animation-core-android:1.13.0`, `foundation-layout-android:1.13.0`, `material-android:1.12.1`, `runtime-saveable-android:1.13.0`, `runtime-retain-android:1.13.0`). Extracted 25 AAR `lint.jar`s to `/tmp/androidx-lint-jars/`: `activity-compose-lint.jar`, `activity-lint.jar`, `animation-android-lint.jar`, `animation-core-android-lint.jar`, `annotation-experimental-lint.jar`, `appcompat-lint.jar`, `foundation-android-lint.jar`, `fragment-lint.jar`, `lifecycle-livedata-core-lint.jar`, `lifecycle-runtime-android-lint.jar`, `lifecycle-runtime-compose-android-lint.jar`, `lifecycle-viewmodel-compose-android-lint.jar`, `material-android-lint.jar`, `material3-android-lint.jar`, `navigation-common-android-lint.jar`, `navigation-runtime-android-lint.jar`, `recyclerview-lint.jar`, `runtime-retain-android-lint.jar`, `runtime-saveable-android-lint.jar`, `startup-runtime-lint.jar`, `ui-android-lint.jar`, `ui-graphics-android-lint.jar`, `ui-text-android-lint.jar`, `uiautomator-lint.jar`, `work-runtime-lint.jar`. Updated `tests/lint_types.rs` so each fixture only loads `android.jar`, `kotlin-stdlib*`, and entries matching its `requires.txt` (fixing `app_compat_resource/no_appcompat`, which expects `appcompat` absent, and avoiding scanning unrelated AARs), plus added `lint_classpath_opens_and_caches_cleanly` verifying all 49 `lint-classpath.txt` entries cold + warm.
  3. Detekt `2.0.0-alpha.7` oracle jar downloaded to `/home/antigravity/.cache/greenlight-tools/detekt-cli-2.0.0-alpha.7-all.jar` (Maven Central `dev/detekt/detekt-cli/2.0.0-alpha.7`); `tools/types/oracle.sh` smoke-tested against `tests/fixtures/types/ArrayPrimitive` (`96 findings; no compiler errors; diff -u expected.xml identical`).
  4. **9-check `lint 8.9.0` jar audit:**
     - All 9 IDs (`CompileTimeConstant`, `GuardedBy`, `Immutable`, `ReflectionAnnotation`, `ThreadConstraint`, `StaticInitializerThreadConstraint`, `MemberExtensionConflict`, `MissingExplicitUriGrant`, `Aligned16KB`) are **absent** from `/opt/android-sdk/cmdline-tools/latest/lib/lint/tools.lint-checks.jar` (`lint 8.9.0` / `31.9.0`: `--show` returns `Invalid id or category`) and **absent** from all 25 extracted AndroidX/Compose AAR `lint.jar`s.
     - All 9 ARE present in Google Maven `com.android.tools.lint:lint-checks:32.6.0-alpha02` (lint 9.6, and `32.6.0-alpha08`) in `BuiltinIssueRegistry`:
       - `CompileTimeConstant` (`CompileTimeConstantDetector`, Security, Error, `default_active: true`, `JAVA_FILE_SCOPE`)
       - `GuardedBy` (`GuardedByDetector`, Correctness, Error, `default_active: false`, `JAVA_FILE_SCOPE`)
       - `Immutable` (`ImmutableDetector`, Correctness, Error, `default_active: false`, `JAVA_FILE_SCOPE`)
       - `ReflectionAnnotation` (`KeepRuleDetector`, Correctness, Warning, `default_active: false`, `JAVA_FILE_SCOPE`)
       - `ThreadConstraint` (`InferredThreadDetector`, Correctness, Error, `default_active: true`, `JAVA_FILE_SCOPE`)
       - `StaticInitializerThreadConstraint` (`InferredThreadDetector`, Correctness, Warning, `default_active: true`, `JAVA_FILE_SCOPE`)
       - `MemberExtensionConflict` (`MemberExtensionConflictDetector`, Correctness, Warning, `default_active: false`, `JAVA_FILE_SCOPE`)
       - `MissingExplicitUriGrant` (`ImplicitUriGrantDetector`, Correctness, Warning, `default_active: true`, `JAVA_FILE_SCOPE`)
       - `Aligned16KB` (`PageAlignmentDetector`, Correctness, Warning, `default_active: true`, `GRADLE_AND_TOML_SCOPE` — dependency coordinate/version check on native-library dependencies, NOT ELF `.so` binary inspection)
     - Note for Wave 2 (`w2-correctness-*`) & Wave 5 (`w5-priority2-track-mw`): `lint-checks-32.6.0-alpha02.jar` lacks `META-INF/services/com.android.tools.lint.client.api.IssueRegistry`, so `lint 8.9.0 --lint-rule-jars` does not load it (`No issues found` silently). Checks without a runnable real-tool oracle must follow zero-over-report discipline (keep cleanly in `UNPORTED`/`NOT_PORTED` unless a runnable lint 9.6 oracle is assembled).
     - Oracle env note for Wave 1–4 workers: use `LINT=/opt/android-sdk/cmdline-tools/latest/bin/lint` and `KOTLIN_STDLIB=/opt/android-sdk/cmdline-tools/latest/lib/external/org/jetbrains/kotlin/kotlin-stdlib/2.1.0/kotlin-stdlib-2.1.0.jar` (`kotlin-stdlib-2.4.21.jar` emits metadata 2.4.0 mismatch warnings under `lint 8.9.0`), and list all needed artifact filename prefixes in each new fixture's `requires.txt` (`ui-android`, `foundation-android`, `material3-android`, `animation-android`, `lifecycle-runtime-android`, `lifecycle-viewmodel-android`, `navigation-runtime-android`, `navigation-common-android`, etc.).
- Verification: `git diff --check` clean; `cargo test --lib --locked` (201 passed, 0 failed, 1 ignored, both without and with `GREENLIGHT_TEST_CLASSPATH`); `cargo test --test lint_types -- --nocapture` (2 passed: `lint_classpath_opens_and_caches_cleanly` + `lint_type_fixtures_never_over_report`: 96 run, 752 findings decided, 8 left to the real tool, 0 over-reports).

### Wave 1 — w1-platform-49
- Status: ready for verifier review (`swarm/w1-platform-49`)
- Checks ported (**4**):
  - `WrongViewCast` (`src/rules/lint/view_type.rs`): `findViewById` / `requireViewById` explicit (`as` / `as?`) and implicit (`val v: T = ...`, `val v = findViewById<T>(...)`) casts + `findFragmentByTag`, `DefaultSdkInfo.isSubViewOf` + classpath/project inheritance, Java `HashSet` multi-tag ordering.
  - `Instantiatable` & `InnerclassSeparator` (`src/rules/lint/missing_class.rs`): first-reference deduplication in lint file order (`AndroidManifest.xml`, `res/layout`, `res/drawable`, `res/transition`, `res/xml`, `res/menu`), project Kotlin + library classpath visibility/staticness/default-or-`@javax.inject.Inject` constructor checks, `$` vs `.` inner class separator, expected parent checks (`Application`, `Activity`, `Service`, `BroadcastReceiver`, `ContentProvider`, `Fragment`/AndroidX/v4, `View`, `Drawable`, `Transition`, `PathMotion`), zero regressions on syntactic `MissingClass`.
  - `AnnotateVersionCheck` (`src/rules/lint/sdk_int.rs`): `Build.VERSION.SDK_INT` / `SDK_INT_FULL` / `getBuildSdkInt()` / `SdkExtensions.getExtensionVersion(...)` checks on public functions and `@JvmField` fields (including lambda parameter index, extension receiver offset, parameter checks, `&&` conjunctions, `when` entries, and field aliases), gated on Android library modules (`Model::kind == Library` / `com.android.library` / CLI `project.properties` `android.library=true`), with Gradle `Model` unit test `gradle_model_kind_gates_annotate_version_check`.
- Checks kept in `UNPORTED` (**2**, verified via `javap -p -c` & `lint 8.9.0`):
  - `FindViewByIdCast` (`src/rules/lint/view_type.rs`): Java-only — `ViewTypeDetector.checkMissingCast` calls `Lint.getLanguageLevel(node, JDK_1_7)` and returns if `< JDK_1_8`; `Lint.getLanguageLevel` only reads `PsiJavaFile`, so it always returns `JDK_1_7` for Kotlin files and never fires on Kotlin.
  - `InstantAppCall` (`src/rules/lint/instant_app.rs`): absent from Android `lint 8.9.0` (`tools.lint-checks.jar` `InstantAppDetector` only defines `InstantApps`; `lint --show InstantAppCall` fails with `Invalid id or category "InstantAppCall"`), and requires `play-services-instantapps` on classpath.
- Real `lint 8.9.0` oracle fixtures (**5** fixtures, **90** findings, **0** missed, **0** extra):
  - `tests/fixtures/lint-types/view_type/basic`: 15 `WrongViewCast`
  - `tests/fixtures/lint-types/missing_class/basic`: 30 `Instantiatable`, 3 `InnerclassSeparator`, 2 `MissingClass`
  - `tests/fixtures/lint-types/missing_class/lib_classes`: 7 `Instantiatable`, 2 `InnerclassSeparator`
  - `tests/fixtures/lint-types/sdk_int/library`: 31 `AnnotateVersionCheck`
  - `tests/fixtures/lint-types/sdk_int/app`: 0 findings (non-library negative gate)
- Verification (`RUSTFLAGS="-D warnings"`, `CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`):
  - `lint_types`: 1 passed (`101 run, 842 findings decided, 8 left to the real tool`, cold + record + warm cache)
  - `fixtures`: 6 passed (`ktlint`, `detekt`, `lint`, `custom_packs`, `type_fixtures`, `lint_baselines`)
  - `cargo test --lib --locked`: 200 passed, 0 failed, 1 ignored (incl. `gradle_model_kind_gates_annotate_version_check` and `inventory_has_no_duplicates_or_ported_rules`)
  - `git diff --check`: clean; zero edits to forbidden shared files (`mod.rs`, `inventory.rs`, `PLAN.md`, `compose_runtime.rs`, `Cargo.toml`, `src/sem/*`)

### Wave 1 — w1-security-46
- Status: ready for `@verifier-2` review (branch `swarm/w1-security-46`, worktree `wt-w1-security-46`)
- Checks ported (**5**, `#46` + `#45` — removed from `src/rules/inventory.rs` `NOT_PORTED`, registered in `src/rules/lint/mod.rs`):
  - `AccessibilityScrollActions` (`src/rules/lint/accessibility_scroll.rs`, `Warning`, `default_active: true`)
  - `AnimatorKeep` & `ObjectAnimatorBinding` (`src/rules/lint/object_animator.rs`, `Warning` / `Error`, `default_active: true`, Kotlin semantic + `MotionLayout`/`MotionScene` XML cross-check)
  - `SyntheticAccessor` (`src/rules/lint/synthetic_accessor.rs`, `Warning`, `default_active: false`, aliases `SyntheticAccessorCall` / `PrivateMemberAccessBetweenOuterAndInnerClass`)
  - `UnsafeIntentLaunch` (`src/rules/lint/unsafe_intent_launch.rs`, `Warning`, `default_active: true`, Kotlin semantic + `AndroidManifest.xml` / runtime receiver cross-check)
- Oracle fixtures (**11** fixtures verified against real `lint 8.9.0` + `kotlin-stdlib-2.1.0.jar` via `tools/lint/oracle.sh`, **93** oracle findings, **91** decided, **2** intentional conservative misses, **0** over-reports):
  - `accessibility_scroll/`: `basic` (8), `edge_cases` (4) — 12/12 decided (incl. Kotlin scope functions `apply`/`also`/`let`/`run`/`with`, KDoc span, local/anonymous views, `ScrollView` subclasses, escapes, `@SuppressLint`)
  - `object_animator/`: `basic` (16), `cross_file` (2, `missed.txt = 1` — skips lint's bogus caller-file offset for cross-file `AnimatorKeep`), `motion_scene` (1) — 18/19 decided
  - `synthetic_accessor/`: `basic` (11), `edge_cases` (14), `lint_xml` (3) — 28/28 decided (incl. opt-in unit test, `Companion` skip, `sealed` skip, custom getters/setters, `@file:JvmName` facade, `lint.xml`)
  - `unsafe_intent_launch/`: `basic` (18), `edge_cases` (6), `adversarial` (10, `missed.txt = 1` — conservatively untracks `local = Intent()` reassignment) — 33/34 decided (incl. scope functions `apply`/`also`/`let`/`run`/`with`, `Intent.parseUri`, protected broadcasts, manifest/runtime receivers, call-depth cap)
- Verification: `RUSTFLAGS="-D warnings"` clean; `git diff --check` clean; `cargo test --lib --locked` (201 passed, 0 failed); `cargo test --test fixtures --locked` (6 passed, 0 failed); `cargo test --test lint_types` (107 run, 843 decided, 10 missed, 0 over-reports, cold/recording/warm cache clean).

### Wave 1 — w1-cleanup-flow
- Status: ready for review
- Ported checks (6 total, all `Severity::Warning`, `default_active: true`, removed from `src/rules/inventory.rs` `NOT_PORTED`):
  1. `CleanupDetector` (`src/rules/lint/cleanup.rs`, built on `dataflow.rs` + `Typed`):
     - `Recycle` (`#46` Performance): covers all 24 factory methods (`MotionEvent`, `Parcel`, `VelocityTracker`, `TypedArray` from `Context`/`Resources`, `ContentProviderClient`, `Cursor`, `AssetFileDescriptor`, `ParcelFileDescriptor`, `InputStream`/`OutputStream`, `ValueAnimator`/`ObjectAnimator`/`AnimatorSet` `of*`) and all 5 constructors (`SurfaceTexture`, `Surface`, `ValueAnimator`, `ObjectAnimator`, `AnimatorSet`), `use {}`, `Surface(surfaceTexture)` / `MotionEvent.obtain(ev)` / `okio.Okio` escape suppression, `AssetFileDescriptor`/`ParcelFileDescriptor` derived-resource `returnsSelf` & synthetic Kotlin property tracking (`parcelFileDescriptor`, `fileDescriptor`, `detachFd`), and scope functions.
     - `CommitTransaction` (`#45` Correctness): platform, `android.support.v4`, and `androidx.fragment` `FragmentManager.beginTransaction()` tracked to `commit*()` or `DialogFragment.show()`.
     - `CommitPrefEdits` (`#45` Correctness): 0-arg `SharedPreferences.edit()` tracked to `Editor.commit()` / `Editor.apply()`.
     - `ApplySharedPref` (`#45` Correctness): `Editor.commit()` when return value is unused (matching UAST `UReferenceExpression` climbing and implicit lambda `UReturnExpression` exclusion).
  2. `WakelockDetector` (`src/rules/lint/wakelock.rs`, `Typed` + intra-procedural CFG + project `finish()`):
     - `Wakelock` (`#46` Performance): project-wide `acquire()` with no `release()` anywhere (respecting suppressed first `acquire()`), `Activity.onDestroy()` release check, `PowerManager.newWakeLock` `PARTIAL_WAKE_LOCK | ACQUIRE_CAUSES_WAKEUP` constant int evaluation, and intra-procedural CFG `checkFlow` with exact `ControlFlowGraph.describePath` formatting (`isHeld()` call vs `isHeld` property, `!= null`, `try`/`catch`/`finally`, early `return`/`when`/`if`).
     - `WakelockTimeout` (`#46` Performance): 0-arg `PowerManager.WakeLock.acquire()` without timeout.
- Approved shared helper fixes in `src/rules/lint/dataflow.rs` (board #36, with unit tests):
  1. `tracked_receiver`: recognize Kotlin implicit `invoke()` on tracked callable-ref locals (`val f = p::recycle; f()`).
  2. `is_extension_call`: disambiguate mixed member + extension candidates (`Any.toString` vs `Any?.toString`) using `?.` / `Null::NotNull` vs `Null::Nullable`.
- Oracle fixtures (`lint 8.9.0`, 9 fixture directories, 77 findings, `0 missed` / no `missed.txt` needed, `0 extra`, exact col/msg/sev, cold & warm cache identical):
  - `tests/fixtures/lint-types/cleanup/recycle` (34 findings: `Recycle`)
  - `tests/fixtures/lint-types/cleanup/prefs_and_tx` (8 findings: `CommitPrefEdits`, `ApplySharedPref`, `CommitTransaction`)
  - `tests/fixtures/lint-types/cleanup/androidx_tx` (1 finding: `CommitTransaction`, `requires.txt: fragment-1.9.1`)
  - `tests/fixtures/lint-types/cleanup/edge_cases` (7 findings: `ApplySharedPref`, `CommitPrefEdits`, `Recycle` adversarial cases)
  - `tests/fixtures/lint-types/wakelock/basic` (11 findings: `Wakelock`, `WakelockTimeout`)
  - `tests/fixtures/lint-types/wakelock/edge_cases` (10 findings: `Wakelock`, `WakelockTimeout` adversarial cases)
  - `tests/fixtures/lint-types/wakelock/no_release` (3 findings: project-wide `Wakelock` + `WakelockTimeout`)
  - `tests/fixtures/lint-types/wakelock/suppressed_first` (2 findings: `WakelockTimeout` only; suppressed first `acquire()` suppresses project-wide `Wakelock`)
  - `tests/fixtures/lint-types/wakelock/multi_file_release` (1 finding: cross-file `release()` prevents project-wide `Wakelock`)
- Verification: `git diff --check` clean; `RUSTFLAGS="-D warnings" cargo test --lib --locked` (201 passed, 0 failed, 1 ignored); `lint_types` (105 run, 829 findings decided, 8 left to real tool — +9 fixtures / +77 findings / 0 missed / 0 extra); `fixtures` (`ktlint`: 216/0, `detekt`: 527/0, `lint`: 1057/0).

### Wave 2 — w2-correctness-ann
- Status: rolled up cleanly with PR #104 (`docs-rollup-12`)
- Outcome: `HalfFloat` ported in PR #104 (`src/rules/lint/half_float.rs`, 42/42 oracle findings); per Wave 0's `lint 8.9.0` jar audit, the other 6 target checks (`CompileTimeConstant`, `GuardedBy`, `Immutable`, `ReflectionAnnotation`, `ThreadConstraint`, `StaticInitializerThreadConstraint`) are present only in `lint-checks:32.6.0-alpha02` (not loadable by `lint 8.9.0`) and stay deferred in `src/rules/inventory.rs` `NOT_PORTED` under Gate 2 (zero over-reports without a runnable oracle).

### Wave 2 — w2-correctness-calls
- Status: ready for `@verifier-2` review (branch `swarm/w2-correctness-calls`, worktree `wt-w2-correctness-calls`)
- Checks ported (**4**, `#45` — removed from `src/rules/inventory.rs` `NOT_PORTED`, registered in `src/rules/lint/mod.rs`):
  - `HalfFloat` (`src/rules/lint/half_float.rs`, `Error`, `default_active: true`, alias `ResourceType`): `ResourceTypeDetector.checkHalfFloat` — `@HalfFloat` parameter/method/property/field/binary-sibling checks, resource/dimension/color marker rejection (`@ColorInt`, `@Px`, `@Dimension(DP/SP/PX)`, `R.*`, `@*Res`), expression widening walk (`short` continue, `byte`/`boolean`/`void`/`android.util.Half`/`as`/`is` stop, Kotlin `Unit` vs Java `void`, unary `+/-` widening, `Short` literal coercion, SDK `android.util.Half` external annotations). `src/rules/lint/resource_type.rs` left untouched.
  - `AppCompatMethod` (`src/rules/lint/appcompat_method.rs`, `Warning`, `default_active: false`): `AppCompatCallDetector` — all 6 `Activity` methods (`getActionBar`, `startActionMode`, `setProgressBarVisibility`, `setProgressBarIndeterminateVisibility`, `setProgressBarIndeterminate`, `requestWindowFeature`), Kotlin synthetic `actionBar` getter (qualified, safe-call, and unqualified), `super.` calls, nearest-`UClass` `AppCompatActivity` check, appcompat dependency gate, plus `appcompat_method_is_opt_in_by_default` unit test.
  - `DiffUtilEquals` (`src/rules/lint/diff_util.rs`, `Error`, `default_active: true`): `DiffUtilDetector` — `DiffUtil.ItemCallback` / `DiffCallback` subclasses (named classes, objects, anonymous objects), `areContentsTheSame` 2-arg method check, `==` / `===` / `java.lang.Object` calls (`equals`/`toString`/`hashCode`, member-shadows-extension), `sealed`/`data`/`enum`/inherited-`equals` filtering, `withinCastWithEquals` (`&&` and `if` type-guard checks), un-smart-cast UAST simple name vs JVM canonical text with type arguments.
  - `OnClick` (`src/rules/lint/on_click.rs`, `Error`, `default_active: true`): `OnClickDetector` — layout XML `onClick` validation (empty/whitespace, spaces, `@`/`@{`/`@={` skips, `\uDDDD` decoding, Java keyword & identifier validation), cross-file `Activity` subclass matching (`android.view.View` single param, `internal` mangling skip, `private`/`protected` non-public reporting, `@JvmStatic` companion static reporting, last-writer-wins lint order, Levenshtein edit-distance `<= 2` `(did you mean ... ?)` suggestions), plus `on_click_helpers_match_lint` unit test.
- Un-oracleable checks kept cleanly in `inventory::NOT_PORTED` (**2**, per Wave 0 audit):
  - `MemberExtensionConflict` and `MissingExplicitUriGrant` are absent from `lint 8.9.0` (`tools.lint-checks.jar`) and all AndroidX AAR `lint.jar`s; left cleanly in `src/rules/inventory.rs` `NOT_PORTED` without guessing.
- Real `lint 8.9.0` oracle fixtures (**8** fixtures, **99/99** oracle findings decided, **0** missed, **0** extra, cold + recording + warm cache clean):
  - `appcompat_method/`: `basic` (13), `lint_xml` (3) — 16/16
  - `diff_util/`: `basic` (16), `edges` (6) — 22/22
  - `half_float/`: `basic` (33), `edges` (9) — 42/42
  - `on_click/`: `basic` (16), `similar_and_edges` (3) — 19/19
- Verification (`CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`, `RUSTFLAGS="-D warnings"`, `GREENLIGHT_REQUIRE_CLASSPATH=1`):
  - `lint_types`: 2 passed (`120 run, 1032 findings decided, 10 left to the real tool`, 0 extra)
  - `cargo test --lib --locked`: 206 passed, 0 failed, 1 ignored (incl. `inventory_has_no_duplicates_or_ported_rules`, `appcompat_method_is_opt_in_by_default`, `on_click_helpers_match_lint`)
  - `fixtures`: 6 passed, 0 failed (`ktlint`, `detekt`, `lint`, `custom_packs`, `type_fixtures`, `lint_baselines`)
  - `git diff --check`: clean; zero edits to forbidden files (`docs/PLAN.md`, `src/rules/lint/compose_runtime.rs`, `src/rules/lint/types.rs`, `src/rules/lint/resource_type.rs`, `Cargo.toml`, `src/sem/*`).

### Wave 2 — w2-correctness-misc
- Status: ready for `@verifier-2` review (branch `swarm/w2-correctness-misc`, worktree `wt-w2-correctness-misc`)
- Checks ported (**5**, `#45` — registered in `src/rules/lint/mod.rs`, removed from `src/rules/inventory.rs` `NOT_PORTED`):
  - `Registered` (`src/rules/lint/registered.rs`, `Warning`, `default_active: false`): checks concrete non-private subclasses of `Activity`, `Service`, `ContentProvider`, and `Application` (skipping `BroadcastReceiver`, libraries, abstract classes, and nested private classes) against `AndroidManifest.xml` `<application>` and its direct `<activity>`/`<service>`/`<receiver>`/`<provider>` children (`$`/`.`, relative `.Name`, bare `Name`, FQN), plus opt-in unit test `registered_is_opt_in_by_default`.
  - `Slices` (`src/rules/lint/slices.rs`, `Warning`, `default_active: true`): covers both `SliceProvider` (`android.app.slice.SliceProvider` / `androidx.slice.SliceProvider`) manifest `<provider>`/`<intent-filter>`/`android.app.slice.category.SLICE`/`onMapIntentToUri` checks and `androidx.slice.builders.*` (`ListBuilder`, `RowBuilder`, `HeaderBuilder`, `CellBuilder`) data-flow checks via `dataflow.rs`.
  - `ViewBindingType` (`src/rules/lint/view_binding_type.rs`, `Error`, `default_active: true`): checks `tools:viewBindingType` in `res/layout*/*.xml` (data-binding `<layout>`, `<include>`, `android.view.View` inheritance via `android.widget.`/`android.view.`/`android.webkit.` or FQN across project + classpath, required `android:id`, tag compatibility including `<view class="...">`, and cross-layout consistency).
  - `WebViewApiAvailability` (`src/rules/lint/webview_api_availability.rs`, `Warning`, `default_active: true`): verified via `javap -p -c` that lint 8.9.0's `WebViewApiAvailabilityDetector` uses `ApiLookup` (`cx.api()`) + 14 hardcoded `BLOCKED_METHODS` (no separate `webview-api-versions.xml`), flagging `android.webkit.WebView` methods (and Kotlin synthetic Java getters like `webView.webViewClient`) with API level in `22..=28` when guarded by an enclosing `SDK_INT` conditional (`if`/`when`/`&&`/`||`, excluding `@RequiresApi`/`@TargetApi`/early-return/`minSdk`).
  - `WrongThreadInterprocedural` (`src/rules/lint/wrong_thread_interprocedural.rs`, `Error`, `default_active: false`): bounded contextual intra-project call graph (`GRAPH_EXPANSION_LIMIT = 5000`, `ContextualEdge`-keyed multi-source BFS, instantiated receiver tracking, functional/lambda parameters, overrides, `@UiThread`/`@WorkerThread` on methods/classes/parameters/lambdas) + opt-in unit test `wrong_thread_interprocedural_is_opt_in_by_default`.
- Real `lint 8.9.0` oracle fixtures (**11** fixtures, **64** oracle findings, **64/64** decided, **0** missed, **0** extra):
  - `registered/`: `basic` (9), `library` (0), `lint_xml` (1)
  - `slices/`: `manifest` (5), `builders` (12)
  - `view_binding_type/`: `basic` (10), `inconsistent` (5)
  - `webview_api_availability/`: `basic` (13), `high_min_sdk` (1)
  - `wrong_thread_interprocedural/`: `basic` (7), `cross_file` (1)
- Verification (`CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`, `RUSTFLAGS="-D warnings"`, `GREENLIGHT_REQUIRE_CLASSPATH=1`):
  - `cargo test --lib --locked`: 206 passed, 0 failed, 1 ignored (incl. `inventory_has_no_duplicates_or_ported_rules`, `registered_is_opt_in_by_default`, `wrong_thread_interprocedural_is_opt_in_by_default`)
  - `cargo test --test lint_types --locked`: 2 passed (`123 run, 997 findings decided, 10 left to the real tool`, 0 over-reports, cold/recording/warm cache clean)
  - `cargo test --test fixtures --locked`: 6 passed (`ktlint`: 216/0, `detekt`: 527/0, `lint`: 1057/0, `types`: 4130 decided)
  - `git diff --check`: clean; zero edits to forbidden files (`docs/PLAN.md`, `Cargo.toml`, `compose_runtime.rs`, `types.rs`, `src/sem/*`)

### Wave 3 — w3-androidx-fragment
- Status: ready for `@verifier-2` review (branch `swarm/w3-androidx-fragment`, worktree `wt-w3-androidx-fragment`)
- Checks ported (**6**, `#48` — moved from `UNPORTED` to `ISSUES` in `src/rules/lint/androidx_activity_fragment.rs`; `LaunchDuringComposition`, `ContextCastToActivity`, and `FragmentGradleConfiguration` left untouched in `UNPORTED`):
  - `FragmentLiveDataObserve`, `FragmentBackPressedCallback`, `FragmentAddMenuProvider` (`UnsafeFragmentLifecycleObserverDetector`, `Error`, `default_active: true`): `LiveData.observe`, `LiveDataKt.observe` (incl. Kotlin named args), `OnBackPressedDispatcher.addCallback`, `MenuHost.addMenuProvider`, and `MenuHostHelper.addMenuProvider` reached via `onCreateView`/`onViewCreated`/`onActivityCreated`/`onViewStateRestored` of named `Fragment` subclasses (bounded depth-20 intra/cross-file recursion, cycle breaking, per-origin-file deduplication, skipping `setContent` & `@Composable` callees, excluding `DialogFragment` arguments, exact same-class vs cross-class location & message parity).
  - `UseRequireInsteadOfGet` (`Error`, `default_active: true`): `!!`, single-arg `checkNotNull`, and single-arg `requireNonNull` wrapping `Fragment`'s 7 `get*()` methods or 7 synthetic properties (incl. unqualified synthetic Java getter fallback for `parentFragment?.view!!`, local `val`/`var` shadowing vs parameter non-shadowing, and exact `removeSingleParentheses` + `replaceFirstOccurrenceAfter` UAST rendering).
  - `DetachAndAttachSameFragment` (`AttachAndDetachInSameTransactionDetector`, `Warning`, `default_active: true`): tracks `androidx.fragment.app.FragmentManager.beginTransaction()` via `dataflow.rs` (chains, local vars, reassignments, `apply`/`also`/`with`/`let`/`run`, `parentFragmentManager`/`childFragmentManager`, `this`, fields, method/ctor calls, last-write-wins overwrite semantics, and platform `FragmentManager` exclusion).
  - `InvalidFragmentVersionForActivityResult` (`ActivityResultFragmentVersionDetector`, `Error`, `default_active: true`): checks `registerForActivityResult` calls per module against `.greenlight/model` (`Model::depends_on` + `Artifact.coordinates` `androidx.fragment:fragment:<ver>` `< 1.3.0`, stripping `-suffix` pre-release tag as lint's `substringBeforeLast("-")`) and Gradle `api("androidx.fragment:fragment:...")` DSL calls, skipping test sources and function-variable invokes.
- Real `lint 8.9.0` + `fragment-lint.jar`/`activity-lint.jar` oracle fixtures (**3** fixtures, **81** oracle findings, **81/81** decided, **0** missed, **0** extra) + `tests/model_lint.rs`:
  - `tests/fixtures/lint-types/androidx_activity_fragment/unsafe_observer` (23 findings: 13 `FragmentLiveDataObserve` incl. cross-file `Helper.kt`, 4 `FragmentBackPressedCallback`, 6 `FragmentAddMenuProvider`)
  - `tests/fixtures/lint-types/androidx_activity_fragment/use_require` (42 findings: `UseRequireInsteadOfGet`)
  - `tests/fixtures/lint-types/androidx_activity_fragment/detach_attach` (16 findings: `DetachAndAttachSameFragment`)
  - `tests/model_lint.rs`: `invalid_fragment_version_for_activity_result_model_and_gradle` (10-module Gradle matrix covering `< 1.3.0`, `-rc01`, `1.3.0-alpha01`, `1.3.0`, `1.9.1`, `1.10.0`, `fragment-ktx`-only, no-fragment, library module, `api(...)` DSL with/without model, `@Suppress`/`@SuppressLint`, test sources, and function-variable invokes)
- Verification (`CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`, `RUSTFLAGS="-D warnings"`, `GREENLIGHT_REQUIRE_CLASSPATH=1`):
  - `cargo test --lib --locked`: 206 passed, 0 failed, 1 ignored (incl. `inventory_has_no_duplicates_or_ported_rules`)
  - `cargo test --test lint_types --locked -- --nocapture`: 2 passed (`135 run, 1155 findings decided, 10 left to the real tool`, 0 over-reports, cold/recording/warm cache clean with `!warm.stats.lib_opened`)
  - `cargo test --test model_lint --locked -- --nocapture`: 7 passed, 0 failed
  - `cargo test --test fixtures --locked -- --nocapture`: 6 passed (`ktlint`: 216/0, `detekt`: 527/0, `lint`: 1057/0, `types`: 4130 decided)
  - `cargo check --release --all-targets --locked`: clean (0 warnings)
  - `git diff --check`: clean; zero edits outside owned files (`src/rules/lint/androidx_activity_fragment.rs`, `tests/model_lint.rs`, `tests/fixtures/lint-types/androidx_activity_fragment/*`, `docs/SWARM-PLAN.md`)

### Wave 3 — w3-androidx-lifecycle-nav
- Status: ready for `@verifier-2` review (branch `swarm/w3-androidx-lifecycle-nav`, worktree `wt-w3-androidx-lifecycle-nav`)
- Checks ported (**9**, `#48` + `#47` nav — moved from `UNPORTED` to `ISSUES` in their 4 existing modules; zero edits to `mod.rs` or `inventory.rs`):
  - `src/rules/lint/androidx_appcompat.rs` (**1**): `UseSupportActionBar` (`Warning`, `default_active: true`, `SetActionBarDetector` — `android.app.Activity.setActionBar(android.widget.Toolbar)` on receivers extending `androidx.appcompat.app.AppCompatActivity`, including implicit `this`, `super`, extensions, scope lambdas, explicit casts, and matching UAST's un-narrowed receiver behavior on smart casts and anonymous/local classes).
  - `src/rules/lint/androidx_lifecycle.rs` (**2**):
    - `UnsafeLifecycleWhenUsage` (`Error`, `default_active: true`, `LifecycleWhenChecks` — `whenCreated`/`whenStarted`/`whenResumed` from `androidx.lifecycle.PausingDispatcherKt`, `try`/`finally` suspend tracking skipping `catch`/declarations/suspend lambdas, `android.view.View` access including synthetic getters/setters and bounded depth-3 recursion, and exact `androidx.lifecycle.Lifecycle.isAtLeast` guard check).
    - `NullSafeMutableLiveData` (`Error`, `default_active: true`, `NonNullableMutableLiveDataDetector` — `setValue`/`postValue`/`.value =` on `androidx.lifecycle.LiveData` subclasses, field `typesMap` + local explicit call type arg + non-generic Kotlin superclass chain, skipping generic type parameters, distinguishing `null` literal vs nullable calls/refs/backing fields, and respecting `Sem::flow_type`).
    - Wave 4 Compose checks `LifecycleCurrentStateInComposition` and `ViewModelConstructorInComposable` left untouched in `UNPORTED`.
  - `src/rules/lint/androidx_annotation_experimental.rs` (**2**): `UnsafeOptInUsageError` (`Error`, `default_active: true`) and `UnsafeOptInUsageWarning` (`Warning`, `default_active: true`, `ExperimentalDetector` — Kotlin usages of declarations marked with `@androidx.annotation.RequiresOptIn` / `@androidx.annotation.experimental.Experimental` markers across calls, supertype references + super-constructors, type references, inferred properties, `@JvmField`/private/Java fields, method overrides, and SAM lambdas; respects `@Marker` propagation, `@androidx.annotation.OptIn`, `@androidx.annotation.experimental.UseExperimental`, and `@file:OptIn`, while skipping `kotlin.RequiresOptIn` markers and `@kotlin.OptIn` in Kotlin as lint does). Note: `lint.xml` `<option name="opt-in">` awaits Wave 5's `#21` `RuleConfig` `<option>` plumbing.
  - `src/rules/lint/androidx_navigation.rs` (**4**): `WrongStartDestinationType` (`Error`, `navigation`/`setStartDestination`/`createGraph`), `WrongNavigateRouteType` (`Error`, `navigate`), `MissingSerializableAnnotation` (`Error`, `navigation`/`deepLink`/`setUriPattern`/`navDeepLink`/`activity` + `NavDestinationBuilder`/`NavGraphBuilder`/`ActivityNavigatorDestinationBuilder` constructors), and `MissingKeepAnnotation` (`Warning`, enum fields including inferred properties on destination classes), with cross-file `finish` reporting and declaration-site suppression.
- Real `lint 8.9.0` + AndroidX lint jar oracle fixtures (**7** fixtures, **94** oracle findings, **94/94** decided, **0** missed, **0** extra, cold + warm cache `!warm.stats.lib_opened` clean):
  - `androidx_appcompat/use_support_action_bar` (15: `UseSupportActionBar` 15)
  - `androidx_lifecycle/unsafe_when` (18: `UnsafeLifecycleWhenUsage` 18)
  - `androidx_lifecycle/null_safe_livedata` (15: `NullSafeMutableLiveData` 15)
  - `androidx_annotation_experimental/unsafe_opt_in` (16: `UnsafeOptInUsageError` 11, `UnsafeOptInUsageWarning` 2, `WrongRequiresOptIn` 3)
  - `androidx_annotation_experimental/cross_file_and_types` (7: `UnsafeOptInUsageError` 1, `UnsafeOptInUsageWarning` 4, `WrongRequiresOptIn` 2)
  - `androidx_navigation/type_safe_routes` (16: `MissingKeepAnnotation` 2, `MissingSerializableAnnotation` 7, `WrongNavigateRouteType` 3, `WrongStartDestinationType` 4)
  - `androidx_navigation/cross_file` (7: `MissingKeepAnnotation` 1, `MissingSerializableAnnotation` 4, `WrongNavigateRouteType` 1, `WrongStartDestinationType` 1)
- Verification (`CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`, `RUSTFLAGS="-D warnings"`, `GREENLIGHT_REQUIRE_CLASSPATH=1`):
  - `cargo test --lib --locked`: 206 passed, 0 failed, 1 ignored (`inventory_has_no_duplicates_or_ported_rules` ok)
  - `cargo test --test lint_types --locked`: 2 passed (`139 run, 1168 findings decided, 10 left to the real tool`, 0 over-reports, cold/recording/warm cache clean)
  - `cargo test --test fixtures --locked`: 6 passed (`ktlint`: 216/0, `detekt`: 527/0, `lint`: 1057/0, `types`: 4130 decided)
  - `cargo check --release --all-targets --locked`: passed with 0 warnings
  - `git diff --check`: clean; zero edits to forbidden files

### Wave 3 — w3-androidx-work-misc
- Status: ready for `@verifier-2` review (branch `swarm/w3-androidx-work-misc`, worktree `wt-w3-androidx-work-misc`)
- Checks ported (**9** total, moved from `UNPORTED` to `ISSUES` in their respective modules; zero edits to `mod.rs`/`inventory.rs`):
  1. `src/rules/lint/androidx_work.rs` (**6**, oracle `work-runtime 2.12.0` `work-runtime-lint.jar`):
     - `BadConfigurationProvider` (`Error`/`Fatal`, `default_active: true`): project-wide concrete `Application` vs `Configuration.Provider` check in lint visiting order, reporting at `Location.create(file)` of the last concrete `Application` subclass when a concrete `Configuration.Provider` exists and none implements both.
     - `IdleBatteryChargingConstraints` (`Warning`, `default_active: true`): `Constraints.Builder.setRequiresDeviceIdle(true)` scanning the enclosing block (matching `AbstractUastVisitor` skipping `UCallExpression` children) for matching `identifierName` `setRequiresCharging(true)` on `Constraints.Builder` (chained, local variable, `apply { ... }`, `const val`).
     - `RemoveWorkManagerInitializer` (`Error`/`Fatal`, `default_active: true`): manifest `<application>` / `androidx.startup.InitializationProvider` / `androidx.work.WorkManagerInitializer` `tools:node="remove"` check (plus `.greenlight/model` `Model::module_manifests` scanning with unit tests) when a concrete, unsuppressed `Application` implements `Configuration.Provider`.
     - `SpecifyForegroundServiceType` (`Error`/`Fatal`, `default_active: true`): `ForegroundInfo(id, notif, type)` `valueArguments[2]` constant `Int` evaluation (`ServiceInfo.FOREGROUND_SERVICE_TYPE_*`, bitwise/arithmetic ops, `const val`s) checked against `<service android:name="...SystemForegroundService" android:foregroundServiceType="...">` (plus `.greenlight/model` `Model::module_manifests` scanning with unit tests).
     - `SpecifyJobSchedulerIdRange` (`Warning`, `default_active: true`): first `JobService` subclass (excluding `JobService` and `SystemJobService`) in lint visiting order when no `Configuration.Builder.setJobSchedulerJobIdRange` call exists in the module.
     - `UseRxSetProgress2` (`Error`/`Fatal`, `default_active: true`): calls resolving to `androidx.work.RxWorker.setProgress` (`work-rxjava2`).
  2. `src/rules/lint/work_manager.rs` (**1**, builtin `lint 8.9.0` `WorkManagerDetector`):
     - `EnqueueWork` (`Warning`, `default_active: true`): `WorkManager` / `WorkContinuation` `beginWith`/`beginUniqueWork`/`then`/`combine` tracked via `dataflow.rs` (including `synchronous()`, list/local collection tracking into `combine()`, `failed_resolve` fallback, `WorkContinuation` return-type skip, and local variable name formatting).
  3. `src/rules/lint/recycler_view.rs` (**1**, builtin `lint 8.9.0` `RecyclerViewDetector`):
     - `PendingBindings` (`Error`, `default_active: true`): `onBindViewHolder` (2 or 3 params) of `RecyclerView.Adapter` subclasses checking calls on JVM `PsiField` `dataBinder` (Java library fields and Kotlin class-body `@JvmField` properties), grouping non-`executePendingBindings()` calls by enclosing statement parent, and porting `CutPasteDetector.isReachableFrom`.
  4. `src/rules/lint/androidx_uiautomator.rs` (**1**, oracle `uiautomator 2.4.1` `uiautomator-lint.jar`):
     - `DontUseAccessibilityNodeInfoGetText` (`Warning`, `default_active: true`): scans the last-argument lambda body of resolved `onView`/`onViews`/`onViewOrNull` calls for `text` property reads whose explicit or implicit receiver resolves to `AccessibilityNodeInfo` (including subclasses inheriting `getText()`).
- Check kept in `UNPORTED` (**1**, confirmed with `@coordinator` #52 via `javap -p -c` + real `oracle.sh`):
  - `BadPeriodicWorkRequestEnqueue` (`src/rules/lint/androidx_work.rs`): upstream `work-runtime 2.12.0` `PeriodicEnqueueIssueDetector.visitMethodCall` passes `method: PsiMethod` instead of `node: UCallExpression` to `context.getLocation(...)`, so real lint always emits `<location file="../androidx-classes-jars/work-runtime-2.12.0.jar!/androidx/work/WorkManager.class"/>` outside the project rather than on any user `.kt` file.
- Real oracle fixtures (**12** fixtures, **46** real findings, **46/46** decided, **0** missed, **0** extra, cold + recording + warm cache identical):
  - `androidx_uiautomator/`: `basic` (11)
  - `work_manager/`: `basic` (9)
  - `recycler_view/`: `pending_bindings` (6)
  - `androidx_work/`: `idle_and_rx` (9), `bad_config_provider` (1), `good_config_provider` (0), `remove_initializer_default` (1), `remove_initializer_provider` (1), `remove_initializer_removed` (0), `foreground_service_type` (7), `job_scheduler_id_range` (1), `job_scheduler_id_range_ok` (0)
- Verification (`CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`, `RUSTFLAGS="-D warnings"`, `GREENLIGHT_REQUIRE_CLASSPATH=1`):
  - `cargo test --lib --locked`: 208 passed, 0 failed, 1 ignored (incl. `inventory_has_no_duplicates_or_ported_rules` and 2 `androidx_work` model manifest unit tests)
  - `cargo test --test lint_types --locked -- --nocapture`: 2 passed (`144 run, 1120 findings decided, 10 left to the real tool`, 0 over-reports, cold/recording/warm cache clean)
  - `cargo test --test fixtures --locked -- --nocapture`: 6 passed (`ktlint`: 216/0, `detekt`: 527/0, `lint`: 1057/0, `types`: 4130 decided)
  - `cargo check --release --all-targets --locked`: clean (0 warnings)
  - `git diff --check`: clean; zero edits outside owned files


### Wave 4 — w4-compose-ui-mod
- Status: ready for `@verifier-2` review (branch `swarm/w4-compose-ui-mod`, worktree `wt-w4-compose-ui-mod`)
- Checks ported (**8** total, moved from `UNPORTED` to `ISSUES` in their existing modules; zero edits to `compose_runtime.rs`, `mod.rs`, `inventory.rs`, `composable.rs`, `docs/PLAN.md`, `Cargo.toml`, `src/sem/*`, or `dataflow.rs`):
  1. `src/rules/lint/compose_ui.rs` (**6**, oracle `/tmp/androidx-lint-jars/ui-android-lint.jar`; `TestManifestGradleConfiguration` left in `UNPORTED`):
     - `ModifierFactoryReturnType` (`Warning`, `default_active: true`): non-local functions and top-level `val` getters whose declared or inferred return type is a proper subtype of `androidx.compose.ui.Modifier` (excluding `ParentDataModifier` subclasses and `suspend` functions, matching `@JvmStatic` duplication).
     - `ModifierFactoryUnreferencedReceiver` (`Error`, `default_active: true`): `Modifier`-receiver factory functions with a body that never reference their own `Modifier` receiver via `this`/labeled `this` or an unqualified call whose lexical implicit receiver resolves to the factory function (plus UAST `KtPropertyAccessor` `KaNamedFunctionSymbol` parity). Also supplements `ModifierFactoryExtensionFunction` semantically for inferred/subtype returns.
     - `UnnecessaryComposedModifier` (`Warning`, `default_active: true`): `androidx.compose.ui.composed` calls whose `factory` argument invokes no `@Composable` function or `@Composable` property getter (handling library `@Composable` getters like `LocalContext.current`, project `@Composable`/`@get:Composable` getters, local functions, and matching UAST's non-composable `FunctionN.invoke` behavior on lambda parameters/variables).
     - `MultipleAwaitPointerEventScopes` (`Warning`, `default_active: true`): `androidx.compose.ui.input.pointer.awaitPointerEventScope` calls when more than one appears within the nearest enclosing `Modifier`-typed expression or UAST declaration (including `ULocalVariable` boundaries and `Modifier.pointerInput` `PointerInputEventHandler` SAM overloads).
     - `SuspiciousModifierThen` (`Error`, `default_active: true`): unqualified calls inside `Modifier.then(...)`'s argument whose receiver type inherits from `Modifier` and whose implicit receiver declaration lies outside the `then(...)` argument (including `run`/`let` extension calls and nested `then` visits).
     - `ConfigurationScreenWidthHeight` (`Warning`, `default_active: true`): `android.content.res.Configuration` `screenWidthDp`/`screenHeightDp` qualified reads inside `@Composable` (`composable::in_composition`) or on variables initialized from `LocalConfiguration.current`, suppressed on `androidx.wear` file imports and on Wear OS projects (`<uses-feature android:name="android.hardware.type.watch"/>` in project manifests or `.greenlight/model` `Model::module_manifests` AAR manifests, with unit tests `manifest_detects_wear_watch_feature` and `configuration_screen_width_height_wear_model_manifest`).
  2. `src/rules/lint/compose_foundation.rs` (**2**, oracle `/tmp/androidx-lint-jars/foundation-android-lint.jar`; `UNPORTED` now empty):
     - `UnusedBoxWithConstraintsScope` (`Error`, `default_active: true`): `androidx.compose.foundation.layout.BoxWithConstraints` `content` lambdas / anonymous functions that never use `this`, a `BoxWithConstraintsScope` member or extension property, a call with receiver inheriting `BoxWithConstraintsScope`, or a function invocation whose receiver/first parameter inherits `BoxWithConstraintsScope`.
     - `TextFieldBufferInternalAppend` (`Error`, `default_active: true`): `append(...)` calls whose receiver inherits from `androidx.compose.foundation.text.input.TextFieldBuffer` inside files whose package starts with `androidx.compose.foundation`.
- Real `lint 8.9.0` + Compose AAR `lint.jar` oracle fixtures (**8** fixtures, **96** real findings, **96/96** decided, **0** missed, **0** extra, cold + recording + warm cache `!warm.stats.lib_opened` clean):
  - `compose_foundation/box_with_constraints` (7: `UnusedBoxWithConstraintsScope` 7)
  - `compose_foundation/text_field_buffer_append` (10: `TextFieldBufferInternalAppend` 10)
  - `compose_ui/modifier_declaration` (34: `ModifierFactoryReturnType` 13, `ModifierFactoryUnreferencedReceiver` 18, `ModifierFactoryExtensionFunction` 2, `UnnecessaryComposedModifier` 1)
  - `compose_ui/unnecessary_composed` (7: `UnnecessaryComposedModifier` 7)
  - `compose_ui/multiple_await_pointer` (18: `MultipleAwaitPointerEventScopes` 8, `ModifierFactoryExtensionFunction` 8, `ReturnFromAwaitPointerEventScope` 2)
  - `compose_ui/suspicious_modifier_then` (10: `SuspiciousModifierThen` 8, `ModifierFactoryExtensionFunction` 2)
  - `compose_ui/configuration_screen_width_height` (10: `ConfigurationScreenWidthHeight` 10, incl. `WearImportCase.kt` 0)
  - `compose_ui/configuration_screen_width_height_wear` (0: Wear manifest suppression)
- Verification (`CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`, `RUSTFLAGS="-D warnings"`, `GREENLIGHT_REQUIRE_CLASSPATH=1`):
  - `cargo test --lib --locked`: 212 passed, 0 failed, 1 ignored (incl. `inventory_has_no_duplicates_or_ported_rules`, `manifest_detects_wear_watch_feature`, `configuration_screen_width_height_wear_model_manifest`)
  - `cargo test --test lint_types --locked -- --nocapture`: 2 passed (`170 run, 1490 findings decided, 10 left to the real tool`, 0 over-reports, cold/recording/warm cache clean)
  - `cargo test --test model_lint --locked -- --nocapture`: 7 passed, 0 failed
  - `cargo test --test fixtures --locked -- --nocapture`: 6 passed (`ktlint`: 216/0, `detekt`: 527/0, `lint`: 1057/0, `types`: 4130 decided)
  - `cargo check --release --all-targets --locked`: clean (0 warnings)
  - `git diff --check`: clean; zero edits outside owned files

### Wave 4 — w4-compose-activity-mat
- Status: ready for `@verifier-2` review (branch `swarm/w4-compose-act-mat`, worktree `wt-w4-compose-act-mat`)
- Checks ported (**5**, unclaimed `#47` Compose checks — moved from `UNPORTED` to `ISSUES` in their 4 existing modules; zero edits to `mod.rs`, `inventory.rs`, `composable.rs`, or `compose_runtime.rs`):
  1. `src/rules/lint/androidx_activity_fragment.rs` (**1**; `ContextCastToActivity` and `FragmentGradleConfiguration` preserved in `UNPORTED`, all Wave 3 checks untouched):
     - `LaunchDuringComposition` (`ActivityResultLaunchDetector`, `Error`, `default_active: true`, includes test sources): calls to `launch` declared in package `androidx.activity.compose` (such as `ManagedActivityResultLauncher.launch(input, options)`, while excluding `androidx.activity.result.ActivityResultLauncher.launch(input)`) invoked during composition (`composable::in_composition`), reported at `call_name_offset`.
  2. `src/rules/lint/androidx_lifecycle.rs` (**2**; `UNPORTED` now empty, all Wave 3 checks untouched):
     - `LifecycleCurrentStateInComposition` (`ComposableLifecycleCurrentStateDetector`, `Error`, `default_active: true`, includes test sources): `currentState` `K::NameRef` resolving to a property member on `androidx.lifecycle.Lifecycle` or a subclass (reads, writes like `registry.currentState = ...`, implicit receiver, safe calls, `super.currentState`, labeled `this`, excluding primary constructor `val` parameters and explicit `getCurrentState()` calls) inside `composable::in_composition`.
     - `ViewModelConstructorInComposable` (`ViewModelConstructorInComposableDetector`, `Error`, `default_active: true`, includes test sources): constructor calls (`SigKind::Ctor`, including secondary constructors, `AndroidViewModel`, transitive subclasses, generics, qualified/nested/inner classes, cross-file subclasses, and typealiases, while excluding factory functions, companion `invoke`, callable refs, anonymous objects, `viewModel()`, and `remember {}`) for `androidx.lifecycle.ViewModel` subclasses inside `composable::in_composition`.
  3. `src/rules/lint/compose_material.rs` (**1**; `UNPORTED` now empty):
     - `ConflictingOnColor` (`ColorsDetector`, `Error`, `default_active: true`): `androidx.compose.material.lightColors` / `darkColors` (named, positional, import-aliased, package-qualified; compiled `Colors(...)` constructor skipped matching lint 8.9.0's synthetic `DefaultConstructorMarker` behavior), mapping arguments to parameters, recursively resolving local `val`/`var` last assignments (including inside `if`/`for` blocks matching `UastLintUtils.findLastAssignment`) and same-/cross-file top-level/object/companion properties, grouping background colors (`primary`/`primaryVariant`, `secondary`/`secondaryVariant`, `background`, `surface`, `error`), and flagging conflicting `on*` arguments (including omitted `None` vs explicit `on*` argument).
  4. `src/rules/lint/compose_animation.rs` (**1**; `UNPORTED` now empty):
     - `ConstantContentStateKeyInItemsCall` (`SharedTransitionScopeDetector`, `Error`, `default_active: true`): `androidx.compose.animation.rememberSharedContentState` whose parameter 0 evaluates to a constant (literals, templates, unary/binary ops, immutable local/top-level/object/cross-file `val`/`const val`s, excluding `var`, `open val`, custom getters, and dynamic expressions), immediately enclosed by `sharedElement`/`sharedBounds` in `androidx.compose.animation`, then a `@Composable` call (`callee_is_composable`), then `items`/`itemsIndexed` in an `androidx.*foundation*` package (`LazyColumn`, `LazyRow`, `LazyVerticalGrid`, etc.), reported at `call_start`.
- Coil audit (`src/rules/lint/coil.rs`):
  - `CoilErrorFunction` kept cleanly in `UNPORTED` with doc note: Coil 3 AAR (`coil-core`) is absent from CI's pinned `lint-classpath.sh` / `lint-classpath.sha256` (no new Maven dependencies added).
- Real `lint 8.9.0` + AndroidX Compose AAR `lint.jar` oracle fixtures (**5** new fixtures, **84/84** real findings decided, **0** missed, **0** extra, exact col/msg/sev, cold + recording + warm cache `!warm.stats.lib_opened` clean):
  - `tests/fixtures/lint-types/androidx_activity_fragment/launch_during_composition` (10 findings)
  - `tests/fixtures/lint-types/androidx_lifecycle/lifecycle_current_state` (15 findings)
  - `tests/fixtures/lint-types/androidx_lifecycle/viewmodel_constructor` (17 findings, cross-file `OtherVm.kt`)
  - `tests/fixtures/lint-types/compose_material/conflicting_on_color` (27 findings, cross-file `Palette.kt`)
  - `tests/fixtures/lint-types/compose_animation/constant_content_state_key` (15 findings, cross-file `Keys.kt`)
- Verification (`CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`, `RUSTFLAGS="-D warnings"`, `GREENLIGHT_REQUIRE_CLASSPATH=1`):
  - `cargo test --lib --locked`: 210 passed, 0 failed, 1 ignored (`inventory_has_no_duplicates_or_ported_rules` ok)
  - `cargo test --test lint_types --locked -- --nocapture`: 2 passed (`167 run, 1478 findings decided, 10 left to the real tool`, 0 over-reports, cold/recording/warm cache clean)
  - `cargo test --test fixtures --locked -- --nocapture`: 6 passed (`ktlint`: 216/0, `detekt`: 527/0, `lint`: 1057/0, `types`: 4130 decided)
  - `cargo check --release --all-targets --locked`: passed with 0 warnings
  - `git diff --check`: clean; zero edits outside owned files

### Wave 4 — w4-wear-build-50
- Status: ready for `@verifier-2` review (branch `swarm/w4-lint-wear-50`, worktree `wt-w4-lint-wear-50`)
- Checks ported (**9**):
  - `WearRecents` (`src/rules/lint/wear_recents.rs`, `Usability`, `Warning`, `default_active: true`): gated on Wear projects (`WearDetector.isWearProject` via `wear_back_navigation::{note_watch, Wear}`), checking manifest `<activity>` (`excludeFromRecents` without `noHistory`; missing `taskAffinity`) and resolved Kotlin references (including aliased imports) to `FLAG_ACTIVITY_NEW_TASK` / `FLAG_ACTIVITY_CLEAR_TOP`.
  - `ActivityIconColor` (`src/rules/lint/activity_icon_color.rs`, `Usability:Icons`, `Warning`, `default_active: true`): resolves `androidx.wear.ongoing.OngoingActivity.Builder.setAnimatedIcon` / `setStaticIcon` resource arguments (`R.drawable.*` / `R.mipmap.*` and local/property constants), checking XML `fillColor` / `strokeColor` / `color` 6-hex non-black/non-white values at attribute value locations and decoding binary drawable/mipmap images via `crate::image::read` + `IconDetector.isWhite` (reporting at the Kotlin call argument).
  - `KotlincFE10` (`src/rules/lint/lint_impl.rs`, `Lint Implementation Issues`, `Warning`, `default_active: false`, `Platform.JDK_SET`): flags K1 compiler internal API usages (`descriptors`, `load.java.descriptors`, `resolve`, `types` minus the 7 allowlisted classes/prefixes) across parameters, type references (`is`/`as`/`when is`), class literals, callable references, name references, and calls (owner + return type), with per-`(file, line, fqName)` deduplication.
  - `UastImplementation` (`src/rules/lint/lint_impl.rs`, `Lint Implementation Issues`, `Warning`, `default_active: true`, `Platform.JDK_SET`): flags non-allowlisted `org.jetbrains.uast.java.*` / `org.jetbrains.uast.kotlin.*` imports, class literals, and `is`/`as`/`when is` type references, listing corresponding UAST super-interfaces in `InheritanceUtil.getSuperClasses` order (filtering `UElement` / `UMultiResolvable`).
  - `LintImplDollarEscapes`, `LintImplUseUast`, `LintImplPsiEquals` (`default_active: false`), `LintDocExample` (`default_active: false`) (`src/rules/lint/lint_detector.rs`, `Platform.JDK_SET`; `DollarEscapes` and `DocExample` also run on `Scope.TEST_SOURCES`): `super.visitAnnotationUsage` (4 params via `super_callees`), `PsiMethod#getBody`, `PsiVariable#getInitializer`, `UElement` `getParent`/`getContainingClass`, `PsiTreeUtil.getParentOfType(UElement, ...)`, `PsiElement` `==`/`!=`/`.equals` (excluding `null` literals), `TestLintTask.files`/`projects` raw-string `${"$"}`/`${'$'}` escapes, and `testDocumentationExample*` presence when copyright year >= 2021.
  - `NioDesugaring` (`src/rules/lint/api.rs`, `Correctness`, `Error` with per-incident `Warning` overrides, `default_active: true`): gated on `minSdk < 26` and module core library NIO desugaring (`isCoreLibraryDesugaringEnabled = true` + `desugar_jdk_libs_nio`), suppressing `NewApi` on desugared `java.nio.*` calls and reporting `AsynchronousFileChannel`, `FileSystem.newWatchService`, POSIX APIs, `FileSystemProvider.createLink`/`createSymbolicLink`, `Files.copy` `ATOMIC_MOVE`/`COPY_ATTRIBUTES` (Warning), `FileChannel.open` `SPARSE` (Error) / `DELETE_ON_CLOSE` (Warning), and `catch (NoSuchFileException)` without `IOException`.
- Checks kept in `UNPORTED`/`NOT_PORTED`:
  - `UElementAsPsi` remains in `src/rules/inventory.rs` (`NOT_PORTED`) — owned by `w2-correctness-29-31`.
  - `LintImplUseKotlin` remains in `lint_detector::UNPORTED` (Java-only).
  - `WrongSdkInt` remains in `api::UNPORTED` (API 36 `SDK_INT_FULL`).
- Real `lint 8.9.0` oracle fixtures (**8** new fixtures, **71/71** findings decided, **0** missed, **0** over-reports):
  - `tests/fixtures/lint-types/wear_recents/{basic,non_wear}`: 10 / 0
  - `tests/fixtures/lint-types/activity_icon_color/basic`: 6
  - `tests/fixtures/lint-types/lint_impl/{basic,android_module}`: 26 / 0
  - `tests/fixtures/lint-types/lint_detector/basic`: 14
  - `tests/fixtures/lint-types/api/{nio_desugaring,nio_desugaring_api26}`: 15 / 0
- Verification (`RUSTFLAGS="-D warnings"`, `CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`):
  - `cargo test --lib --locked`: 212 passed, 0 failed, 1 ignored (incl. `inventory_has_no_duplicates_or_ported_rules`, `kotlinc_fe10_is_opt_in_by_default`, `opt_in_lint_detector_issues_are_disabled_by_default`)
  - `cargo test --test lint_types --locked -- --nocapture`: 2 passed (`170 run, 1465 findings decided, 10 left to the real tool`, cold + record + warm cache clean)
  - `cargo test --test fixtures --locked -- --nocapture`: 6 passed (`ktlint: 216/0`, `detekt: 527/0`, `lint: 1057/0`)
  - `cargo check --release --all-targets --locked`: 0 warnings, 0 errors
  - `git diff --check`: clean

#### Part B — w4-build-model-50
- Status: ready for `@verifier-2` review (branch `swarm/w4-build-model-50`, worktree `wt-w4-build-model-50`)
- Checks ported (**9**, `#50` + Gradle/manifest/model checks — moved from `UNPORTED` to `ISSUES` in their 4 existing modules; zero edits to `mod.rs`, `inventory.rs`, `gradle_dsl.rs`, `src/model/*`, `Cargo.toml`, or `docs/PLAN.md`):
  1. `src/rules/lint/gradle.rs` (**3**):
     - `KaptUsageInsteadOfKsp` (`Warning`, Performance, `default_active: true`): `GradleDetector.checkKaptUsage` — all 10 `annotationProcessorsWithKspReplacements` entries across `kapt("group:artifact:version")`, version-templated literals, and `gradle/*.versions.toml` catalog aliases (`kapt(libs.alias)`).
     - `DuplicatePlatformClasses` (`Error`/`Fatal`, Correctness, `default_active: true`): `BlockedDependencies` 7 forbidden coordinates (`httpclient`, `xpp3`, `commons-logging`, `xmlParserAPIs`, `org.json:json`, `opengl-api`, `com.google.android:android`) on direct non-test compile dependencies confirmed in `.greenlight/model`, gated by `filterIncident` (`minSdk < 23 || usesLegacyHttpLibrary` via `Model::Module.boot` `org.apache.http.legacy.jar`).
     - `GradleCompatible` (`Error`/`Fatal`, Correctness, `default_active: true`): `checkConsistentLibraries` (`com.google.android.gms` / `com.google.firebase` mixed versions when second-highest `major < 14`, excluding `multidex`/`renderscript`/`firebase-jobdispatcher`/`support-annotations`) and `checkConsistentWearableLibraries` (`com.google.android.support:wearable` vs `com.google.android.wearable:wearable` missing/mismatched versions and `compile`/`implementation`/`api` instead of `compileOnly`), using `GradleDetector.getDependencyLocation`.
  2. `src/rules/lint/manifest.rs` (**4**):
     - `AppIndexingService` (`Warning`, Correctness, `default_active: true`): `<service>` -> `<intent-filter>` -> `<action android:name="com.google.firebase.appindexing.UPDATE_INDEX"/>` in Gradle projects targeting API `>= 26` (once per `<intent-filter>`).
     - `GradleOverrides` (`Warning`, Correctness, `default_active: true`): `<manifest package="...${...}...">` in Gradle projects and `<uses-sdk>` `android:minSdkVersion` (skipping `tools:overrideLibrary`) / `android:targetSdkVersion` overridden by `.greenlight/model` (`mm.min_sdk` / `mm.target_sdk`).
     - `WearableBindListener` (`Error`/`Fatal`, Performance, `default_active: true`): `<service>` -> `<intent-filter>` -> `<action android:name="com.google.android.gms.wearable.BIND_LISTENER"/>` (last per `<service>`) when `.greenlight/model` resolves `com.google.android.gms:play-services-wearable >= 8.2.0`.
     - `MockLocation` (`Error`/`Fatal`, Correctness, `default_active: true`): `<uses-permission android:name="android.permission.ACCESS_MOCK_LOCATION"/>` in `src/main/AndroidManifest.xml` when `.greenlight/model` has `Model::Module`.
  3. `src/rules/lint/private_resource.rs` (**1**):
     - `PrivateResource` (`Warning`, Correctness, `default_active: true`): zero-dep AAR ZIP reader (stored + deflated via `crate::classpath::inflate::inflate`) and unpacked Gradle AAR directory loader for `public.txt` + `R.txt` (`ResourceVisibilityLookup` single- and multi-library semantics), covering Kotlin `R.<type>.<name>` refs (reported at resource name identifier, skipping project-defined resources unless foreign-package `R`, skipping `android.R.*` and `R.id.*`), XML attribute `@type/name` / `?attr/name` refs, `<resources>` value overrides (respecting `tools:override="true"`), `<style>`/`<array>`/`<plurals>` `<item>` text refs, and unqualified file-based resource overrides.
  4. `src/rules/lint/media_browser_service_compat_version.rs` (**1**):
     - `IncompatibleMediaBrowserServiceCompatVersion` (`Warning`, Correctness, `default_active: true`): strict subclasses (`class`, `object`, anonymous `object : ...`) of `android.support.v4.media.MediaBrowserServiceCompat` via `Typed`, gated on `.greenlight/model` `com.android.support:support-v4 < 24.0.0`, reported on `build.gradle.kts` via `getDependencyLocation`.
- Checks kept cleanly in `UNPORTED` (**5**, verified via `javap -p -c` and `lint 8.9.0`):
  - `CoreLibDesugaringV1` (`gradle.rs`): absent from `lint 8.9.0` (`lint --show` returns `Invalid id or category`).
  - `GlobalOptionInConsumerRules` (`proguard_consumer_rules.rs`): absent from `lint 8.9.0` (`lint --show` returns `Invalid id or category`).
  - ~~`SimilarGradleDependency` (`gradle.rs`): fires only in `visitTomlDocument` on `gradle/*.versions.toml`, which are not in `Project::files`.~~ Ported later: the catalogs are listed as `FileKind::Text`.
  - `KtxExtensionAvailable` (`gradle.rs`, `#48`): requires `GoogleMavenRepository.findVersion(group, artifact-ktx, exactVersion)` (online Google Maven index / AGP offline snapshot); guessing over-reports on versions without `-ktx`.
  - `MipmapIcons` (`manifest.rs`): requires `Project.getApplicableDensities()` (`resConfigs` density filters), absent from `Model`.
- Real `lint 8.9.0` oracle verification & tests:
  - Cross-verified all 9 ported checks byte-for-byte (id, severity, file, line, column, message) against real `lint 8.9.0 --lint-model` (with `--client-id gradle` + `groovy-3.0.21.jar` for `GradleDetector`).
  - Added 2 real `lint 8.9.0` CLI oracle fixtures (`tests/fixtures/lint-types/private_resource/cli_silent`, `tests/fixtures/lint-types/media_browser_service_compat_version/cli_silent`), 1 deflated AAR unit test (`reads_deflated_aar_public_and_r_txt`, including real `appcompat-1.7.1.aar`), and 4 comprehensive multi-module integration tests appended to `tests/model_lint.rs`.
- Verification (`CARGO_BUILD_JOBS=1`, `RUST_MIN_STACK=16777216`, `RUSTFLAGS="-D warnings"`, `GREENLIGHT_REQUIRE_CLASSPATH=1`):
  - `cargo test --lib --locked`: 211 passed, 0 failed, 1 ignored (incl. `inventory_has_no_duplicates_or_ported_rules` and `reads_deflated_aar_public_and_r_txt`)
  - `cargo test --test model_lint --locked`: 11 passed, 0 failed
  - `cargo test --test lint_types --locked`: 2 passed (`169 run, 1478 findings decided, 10 left to the real tool`, 0 over-reports, cold/recording/warm cache clean)
  - `cargo test --test fixtures --locked`: 6 passed (`ktlint`: 216/0, `detekt`: 527/0, `lint`: 1057/0, `types`: 4130 decided)
  - `cargo check --release --all-targets --locked`: passed with 0 warnings
  - `git diff --check`: clean; zero edits outside owned files

### Wave 5 — w5-engine-speed
- Status: ready for verification (rebased on `c0611baf`; PR #113/#114 changes incl. `(NullF::NotNull, NullF::IsNull) => NullF::NotNull` in `src/sem/flow.rs` preserved)
- Changes:
  - `src/sem/{mod,infer,flow}.rs`: shared per-file call-resolution / type-reference memo across rules and flow typing; library member tables are kept per class and type arguments substituted per call (no re-walk of the supertype linearization); extension-receiver scope list and a receiver-only cursor skip local declarations; local-classifier scan bails out when a file has no local declarations.
  - `src/rules/detekt/unused_import.rs`: `UnusedImport` marks only the imported names (`FxMap` name → index, `Vec<bool>`) instead of building sets of every identifier/KDoc word; KDoc comments with neither `[` nor `@` are skipped.
  - `src/engine.rs`: pass-1 syntax trees (`ParsedKt`) are retained only for files a semantic rule/check will read, so pass 2 does not re-parse; syntactic-only runs retain nothing (`sem_parse_us == 0`, `sem_files == 0`); trees are dropped after pass 2. New test `sem_pass_reuses_pass_one_syntax_trees`.
- Benchmark (`--release`, `--threads 1`, 5017 Kotlin files / 187901 lines from `tests/fixtures/{detekt,types,ported}`, library cache warm, median of 7 alternating runs, clean `origin/main` `c0611baf` vs branch):
  - Syntactic-only (`--only MagicNumber,WildcardImport,MaxLineLength,NestedBlockDepth,LongMethod`): main 161.1 ms, branch 164.6 ms (+2.2%, within the 5% budget; ranges 156.8–165.0 vs 158.3–172.9 ms)
  - Pass 2 active (`--only UnusedImport,UnsafeCallOnNullableType,ImplicitDefaultLocale,IgnoredReturnValue,VarCouldBeVal --classpath target/classpath.txt`): main 647.2 ms, branch 599.0 ms (−7.4%); summed `sem_parse_us` 67.0 ms → 0.0 ms. Report byte-identical to main (`cmp`).
- Verification (`RUSTFLAGS="-D warnings"`, `RUST_MIN_STACK=16777216`, `GREENLIGHT_REQUIRE_CLASSPATH=1`, jars + lint classpath): `cargo test --locked --no-fail-fast` all green (lib 215 passed / 1 ignored; `fixtures` 6, `lint_types` 2, `ported_rules`, `plugin`, etc. all ok); `cargo check --release --all-targets --locked`: 0 warnings; `git diff --check`: clean.

### Wave 5 — w5-priority2-track-mw
- Status: ready for `@verifier-3` review (branch `swarm/w5-priority2-mw`, worktree `wt-w5-priority2-mw`).
- **Deliverable 1 — Priority 2 Defensive Audit (`IconMissingDensityFolder`, `VectorPath`, `TrustAllX509TrustManager`, `MissingTranslation`):**
  - Inspected `IconDetector`, `VectorPathDetector`, `X509TrustManagerDetector`, and `TranslationDetector` in `tools.lint-checks.jar` (`lint 8.9.0`) via `javap -p -c` and generated adversarial oracle inputs via `tools/lint/oracle.sh`.
  - `IconMissingDensityFolder` (`src/rules/lint/icon.rs`): 20/20 adversarial cases (`xxxhdpi`-only, qualified/mipmap folders, dot-files/subdirs, `tools:ignore`, `lint.xml` `ignore` path/glob/regexp) matched `lint 8.9.0` with 0 code edits required.
  - `VectorPath` / `InvalidVectorPath` (`src/rules/lint/vector_path.rs`): excluded `XmlKind::Raw` from `xml_kinds()` (matching `ResourceXmlDetector.appliesTo(RAW) == false`) and reproduced Java `findNextStart` 32-bit `int` multiplication overflow (`UNIT_CMD`) on UTF-16 surrogate pairs (`emoji.xml` `😀.5`), while preserving `MAX_PATH_DATA_LENGTH = 3000` for `lint 9.6` parity (`lint 8.9.0` uses `800`). Added `tests/fixtures/lint/vector_path/adv_emoji_raw/` (3/3 findings).
  - `TrustAllX509TrustManager` (`src/rules/lint/x509_trust_manager.rs`): handled blank `;` error nodes (`{ ;; }`), `EnumEntry` subclasses with bodies, and `TypeAlias` chains in supertype resolution. Added `tests/fixtures/lint/x509_trust_manager/adv_bodies_enum_alias/` (8/8 findings; `@file:Suppress("TrustAllX509TrustManager")` stays conservatively suppressed in greenlight).
  - `MissingTranslation` (`src/rules/lint/translation.rs`): delegated `describe()` to `super::locale_folder::language_name` (removing the incomplete duplicate `LANGUAGES` table) so 3-letter ISO 639-2 codes with 2-letter equivalents (e.g., `fra` -> `"fra" (French)`) match `LocaleManager.getLanguageName`. Added `tests/fixtures/lint/translation/adv_alpha3/` (1/1 finding).
- **Deliverable 2 — `#21` `lint.xml` `<option name="..." value="..."/>` Parsing:**
  - `src/config.rs` (`parse_lint_xml`, `LintIssue::options`, `LintIssue::option`, `Config::lint_option`, preserving all PR #113 `Origin::Custom` logic) and `src/lintopts.rs` (`Effective::option`, `Effective::option_bool`, `Effective::option_int`, `Resolver::option`): parses `<option>` elements with XML entity unescaping, last-value-wins per option name, warnings for missing/empty `name`/`value`, and `lint`'s `Configuration.getOption` inheritance chain (nearest `lint.xml` -> `lintConfig` -> parent dirs; specific `<issue id>` before `<issue id="all">`).
  - Added 5 unit tests in `src/lintopts.rs` and 2 integration tests in `tests/lint_options.rs`.
- **Deliverable 3 — `#16` `.greenlight/model` Extension (`manifestPlaceholders`, `resValue`, `buildConfigField`):**
  - Extended `Model` / `Module` (`src/model/mod.rs`), `src/model/gradle.rs`, and `src/model/classpath.init.gradle` with backward-compatible v1 tab-separated records (`placeholder`, `res-value`, `build-config-field`) per scope (`defaultConfig`, `buildType:<name>`, `flavor:<name>`), `Placeholder` / `GeneratedField` structs, and `Module` accessors (`placeholder`, `placeholders_named`, `res_values_named`, `build_config_fields_named`).
  - Added unit tests in `src/model/gradle.rs`, offline Gradle init-script verification, and round-trip / legacy-v1 compatibility / `.greenlight/model` load tests appended to `tests/model_lint.rs`.
- **Deliverable 4 — `#19` + `GetLocales` Audits & Ports:**
  - Ported `GetLocales` (`Error`, `Correctness`, `default_active: true`) in `src/rules/lint/locale_folder.rs` (`Typed` + `Project`): detects `AssetManager.getLocales()` calls and `.locales` synthetic getter reads (`DotQualified`/`SafeQualified`, including subclasses via `is_subclass_of`) when `minSdk < 21` and 3+ letter language folders (`locale.language.len() >= 3`) exist. Added `tests/fixtures/lint-types/locale_folder/{get_locales,get_locales_min21}/` (7/7 findings, cold/warm cache clean).
  - Ported `VulnerableCordovaVersion` (`Warning`, Security, opt-in `default_active: false`) in `src/rules/lint/binary_checks.rs` (registered in `src/rules/lint/mod.rs`, removed from `src/rules/inventory.rs`) checking direct `assets/cordova.js*` `FileKind::Blob` files (`PLATFORM_VERSION_BUILD_LABEL`/`CORDOVA_JS_BUILD_LABEL` `< 6.1.2`). Added `tests/fixtures/lint/binary_checks/{cordova,cordova_safe}/` (1/1 finding).
  - Audited `InvalidPackage` (`InvalidPackageDetector`: `ClassScanner` on `Scope.JAVA_LIBRARY_SCOPE` only — reports on external `.jar` libraries, 0 findings on source files) and `TrulyRandom` (`SecureRandomGeneratorDetector`: `ClassScanner` on `Scope.CLASS_FILE_SCOPE` only — reports on compiled `.class` bytecode, 0 findings on source files) via `javap -p -c` and `oracle.sh`; kept both (and `Aligned16KB`) in `src/rules/inventory.rs` `NOT_PORTED`.
- **Verification (`CARGO_BUILD_JOBS=1`, `RUSTFLAGS="-D warnings"`, `RUST_MIN_STACK=16777216`, `GREENLIGHT_REQUIRE_CLASSPATH=1`):**
  - `cargo test --lib --locked`: 223 passed, 0 failed, 1 ignored (`inventory_has_no_duplicates_or_ported_rules` ok)
  - `cargo test --test fixtures --locked`: 6 passed (`ktlint`: 216/0, `detekt`: 527/0, `lint`: 1062/0, `types`: 4137 decided / 388 missed)
  - `cargo test --test lint_types --locked`: 2 passed (`193 run, 1716 findings decided, 37 left to the real tool`, 0 extra, cold/warm cache clean)
  - `cargo test --test lint_options --locked`: 3 passed (`33` matrix fixtures + `lint.xml` `<option>` chain/config tests)
  - `cargo test --test model_lint --locked`: 12 passed
  - `baseline_import`: 8 passed, `detekt_sets`: 4 passed, `ktlint_fix`: 4 passed, `parser`: 1 passed, `plugin`: 2 passed, `ported_rules`: 4 passed
  - `cargo check --release --all-targets --locked`: 0 warnings; `git diff --check`: clean.

### Wave 5 — w5-ktlint-fix
- Status: done on branch `swarm/w5-ktlint-fix` (rebased on `c0611baf`), not pushed; awaiting verifier/coordinator review.
- Fixers: **44 -> 80 / 101** standard ktlint 1.8.0 rules (counted as distinct `standard:*` ids in `src/rules/ktlint/fix*.rs`). New (36): annotation, argument-list-wrapping, binary-expression-wrapping, blank-line-before-declaration, blank-line-between-when-conditions, block-comment-initial-star-alignment, chain-method-continuation, chain-wrapping, class-signature, comment-wrapping, context-receiver-list-wrapping, context-receiver-wrapping, enum-wrapping, expression-operand-wrapping, function-expression-body, function-literal, function-return-type-spacing, function-signature, function-type-modifier-spacing, function-type-reference-spacing, if-else-bracing, if-else-wrapping, kdoc-wrapping, modifier-list-spacing, multiline-expression-wrapping, multiline-if-else, multiline-loop, no-blank-lines-in-chained-method-calls, parameter-wrapping, parameter-list-wrapping, property-wrapping, spacing-between-declarations-with-annotations, spacing-between-declarations-with-comments, statement-wrapping, string-template-indent, when-entry-bracing.
- Modules: `src/rules/ktlint/fix.rs` (driver + base fixers) plus new `fix_blank_lines.rs`, `fix_bracing.rs`, `fix_comments.rs`, `fix_signatures.rs`, `fix_spacing.rs`, `fix_wrapping.rs` (registered in `src/rules/ktlint/mod.rs`).
- Fixtures: `tests/fixtures/ktlint-fix/` 10 -> 25 cases (15 new `step5_*`/`step6_*`). Every `Expected.kt` re-verified by re-running real `ktlint-cli-1.8.0-all.jar --format` on each `Input.kt` (+ `.editorconfig`): 25/25 byte-identical.
- Verification (`CARGO_BUILD_JOBS=1`, `RUSTFLAGS="-D warnings"`, `RUST_MIN_STACK=16777216`): `cargo test --test ktlint_fix --locked` 4 passed, `25 run, 0 differ` (byte-exact + idempotent second pass = 0 edits); `cargo test --test fixtures` ktlint `216 run, 0 differ` (check mode, no regressions); `cargo check --release --all-targets --locked` clean; `git diff --check` clean.
- Remaining 21 rules have no fixer: `indent` and `condition-wrapping` (autocorrect exists in ktlint but is not yet byte-exact; deliberately not shipped), plus rules that are report-only in ktlint 1.8.0 (naming: `backing-property-naming`, `class-naming`, `enum-entry-name-case`, `function-naming`, `package-name`, `property-naming`, `filename`; `max-line-length`, `discouraged-comment-location`, `kdoc`, `mixed-condition-operators`, `no-consecutive-comments`, `no-empty-file`, `no-wildcard-imports`, `type-argument-comment`, `type-parameter-comment`, `value-argument-comment`, `value-parameter-comment`, among others).

### Wave 6 — w6-detekt-bugs-41
- Status: ready for verification on branch `swarm/w6-detekt-bugs-41` (not pushed).
- Ported all 9 feasible `#41` `potential-bugs` rules (`default_active: false`, `Severity::Error`), wired in `src/rules/detekt/mod.rs` and removed from `src/rules/inventory.rs` (`UnsafeCast` and `Deprecation` kept in `NOT_PORTED`):
  1. `src/rules/detekt/cast_nullable_to_non_nullable_type.rs`: `CastNullableToNonNullableType` (`ignorePlatformTypes: true` default; `SafeQualified` vs `UNNECESSARY_SAFE_CALL`, non-null-bounded type parameters, typealiases, smart casts; `options_never_over_report` tests `ignorePlatformTypes: false`).
  2. `src/rules/detekt/cast_to_nullable_type.rs`: `CastToNullableType` (syntactic `KtNullableType` guard, subtype check including type-parameter upper bounds and smart casts).
  3. `src/rules/detekt/else_case_instead_of_exhaustive_when.rs`: `ElseCaseInsteadOfExhaustiveWhen` (`ignoredSubjectTypes: []` default; enum, non-expect sealed class/interface, and boolean subjects including nullable, `when (val x = ...)`, and typealiases; `options_never_over_report` tests `ignoredSubjectTypes`).
  4. `src/rules/detekt/exit_outside_main.rs`: `ExitOutsideMain` (`kotlin.system.exitProcess`, `java.lang.System.exit`, `java.lang.Runtime.exit/halt` outside nearest-enclosing `main`, matching `MethodSignatureKt.isMainFunction` + `@JvmStatic`/`@kotlin.jvm.JvmStatic` in objects; unit test `nine_potential_bugs_rules_are_registered_and_opt_in`).
  5. `src/rules/detekt/ignored_java_default_method.rs`: `IgnoredJavaDefaultMethod` (delegated interfaces with Java-declared ancestors, excluding class/supertype overrides & abstract re-declarations, conservative silence on `@EnhancedNullability`-prone JDK collection/iterator/stream/optional parameter methods verified by `enhanced_jdk_interfaces_do_not_over_report`).
  6. `src/rules/detekt/null_check_on_mutable_property.rs`: `NullCheckOnMutableProperty` (source-order pre-order walk collecting `var`, primary-ctor `var`, and custom-getter `val` properties with `FqName`, flagging non-check refs inside `if (... != null)` trees).
  7. `src/rules/detekt/nullable_to_string_call.rs`: `NullableToStringCall` (`kotlin.toString` on nullable receivers incl. `with(s) { toString() }`, excluding platform types and safe calls; nullable string template entries excluding `UNNECESSARY_SAFE_CALL`).
  8. `src/rules/detekt/property_used_before_declaration.rs`: `PropertyUsedBeforeDeclaration` (named class/object member-order scan incl. transitive private-method calls from `init` and property initializers, skipping local classes/anonymous objects).
  9. `src/rules/detekt/unnecessary_not_null_check.rs`: `UnnecessaryNotNullCheck` (`kotlin.requireNotNull` / `kotlin.checkNotNull` when first arg is non-null, excluding Java platform types).
- Oracle fixtures (`tests/fixtures/types/<RuleId>/`, generated via `tools/types/oracle.sh` with `detekt-cli-2.0.0-alpha.7-all.jar`, 0 missed / 0 extra across all 9):
  - `CastNullableToNonNullableType`: 9/0/0 (`config-platform.yml`: 10/0/0)
  - `CastToNullableType`: 8/0/0
  - `ElseCaseInsteadOfExhaustiveWhen`: 11/0/0 (`config-ignored.yml`: 5/0/0)
  - `ExitOutsideMain`: 9/0/0
  - `IgnoredJavaDefaultMethod`: 12/0/0
  - `NullCheckOnMutableProperty`: 9/0/0
  - `NullableToStringCall`: 8/0/0
  - `PropertyUsedBeforeDeclaration`: 6/0/0
  - `UnnecessaryNotNullCheck`: 8/0/0
- Verification (`CARGO_BUILD_JOBS=1`, `RUSTFLAGS="-D warnings"`, `RUST_MIN_STACK=16777216`, `GREENLIGHT_REQUIRE_CLASSPATH=1`, both classpaths):
  - `cargo test --locked --no-fail-fast`: lib 220/0 (1 ignored), baseline_import 8, detekt_sets 4, fixtures 6 (`ktlint`: 216/0, `detekt`: 527/0, `lint`: 1057/0, `types`: 4217 findings decided, 388 left to real tool), ktlint_fix 4, lint_options 1, lint_types 2 (191 run, 1709 decided, 37 left to real tool), model_lint 11, parser 1, plugin 2, ported_rules 4.
  - `cargo check --release --all-targets --locked`: 0 warnings; `git diff --check`: clean.

### Wave 6 — w6-detekt-stdlib-42-44
- Status: done on branch `swarm/w6-detekt-stdlib-42-44` (based on `4773dca8`), not pushed; awaiting verifier/coordinator review.
- Ported **15** detekt type rules (**100%** of `#42` `standard-library` and **100%** of `#44` `coroutines`/`performance`; `rules --unported` `121 -> 106`):
  - `#42` (`standard-library`, 9): `CouldBeSequence` (`allowedOperations` option), `DontDowncastCollectionTypes`, `NestedScopeFunctions` (`allowedDepth` + `functions` `FunctionMatcher` options), `ReplaceSafeCallChainWithRun`, `UnnecessaryAny`, `UnnecessaryLet`, `UnnecessaryReversed`, `UseIfEmptyOrIfBlank`, `UseSumOfInsteadOfFlatMapSize`.
  - `#44` (`coroutines` + `performance`, 6): `CoroutineLaunchedInTestWithoutRunTest`, `MissingStackTraceRecoverable`, `SuspendFunInFinallySection`, `SuspendFunSwallowedCancellation`, `SuspendFunWithCoroutineScopeReceiver` (with `SuspendFunctionOnCoroutineScope` alias), `UnnecessarySubjectlessWhen`.
- Shared helpers added cleanly: `Sem::class_fq_of_ref` in `src/sem/mod.rs` (classifier FQ ignoring `*`/variance projections on typealiases like `ArrayList<*>`) and `pub(crate) fn used_as_expression` in `src/rules/detekt/unnecessary_apply.rs` (reused by `UnnecessaryLet`). Registered in `src/rules/detekt/mod.rs` and removed from `NOT_PORTED` in `src/rules/inventory.rs`.
- Fixtures: 15 new real `detekt-cli-2.0.0-alpha.7` oracle fixtures under `tests/fixtures/types/` (90 findings across default configs + 3 across `CouldBeSequence/expected-ops3.xml` and `NestedScopeFunctions/expected-depth2.xml`: **90/90** + **3/3** decided, 0 missed, 0 extra, cold/warm library cache clean).
- Verification (`RUSTFLAGS="-D warnings"`, `GREENLIGHT_REQUIRE_CLASSPATH=1`, stdlib/coroutines/lint classpaths): `--lib` 218 passed/1 ignored (including `could_be_sequence::tests::options_never_over_report`, `nested_scope_functions::tests::options_never_over_report`, `inventory`), `baseline_import` 8, `detekt_sets` 4, `fixtures` 6 (`type_fixtures_never_over_report`: 4225 decided, 390 left to real tool), `ktlint_fix` 4, `lint_options` 1, `lint_types` 2, `model_lint` 11, `parser` 1, `plugin` 2, `ported_rules` 4, `--doc` 0/0/3 ignored; `cargo check --release --all-targets --locked` clean (0 warnings); `git diff --check main` clean.

### Wave 6 — w6-detekt-style-43
- Status: pending

#### Part A — w6-style-43a
- Status: ready for `@verifier-4` review (branch `swarm/w6-style-43a`, worktree `wt-w6-style-43a`).
- Rules ported (**9**, `#43` style — all `Severity::Error`, `default_active: false`; registered in `src/rules/detekt/mod.rs` and removed from `src/rules/inventory.rs` `NOT_PORTED`; `greenlight rules --unported`: `110` total = `44` detekt [`35` type + `9` compose] + `66` lint + `0` ktlint):
  1. `ForbiddenAnnotation` (`src/rules/detekt/forbidden_annotation.rs`): checks `AnnotationEntry` type references and non-declaration expression types (skipping `ImportDirective`/`PackageDirective`/`TypeReference`/`LabelQualifier`/`ValueArgumentName`) against `annotations` (`values_with_reason`, defaults to the 6 `java.lang.*` annotations), with `options_never_over_report` unit test.
  2. `ForbiddenMethodCall` (`src/rules/detekt/forbidden_method_call.rs`): checks `Call` (including overloaded calls when all fitting candidates agree on the same forbidden method, or when `call_args::decidable` holds), `DotQualified` (Java synthetic getters and Kotlin property getters/setters respecting `FnMatcher` params), `Binary`/`Prefix`/`Postfix` operators, and `CallableRef`s against `methods` (`values_with_reason`, defaults to `print`, `println`, `BigDecimal.<init>`, `measureTimeMillis`) including overridden supertypes, with `options_never_over_report` unit test.
  3. `ForbiddenNamedParam` (`src/rules/detekt/forbidden_named_param.rs`): checks `Call`s with named value arguments via `call_args::resolve` + `match_cands` against `methods` (`values_with_reason`, default `[]`), with `options_never_over_report` unit test.
  4. `ForbiddenOptIn` (`src/rules/detekt/forbidden_opt_in.rs`): checks `@kotlin.OptIn` `AnnotationEntry` `KClass` literal simple names against `markerClasses` (`values_with_reason`, default `[]`), with `options_never_over_report` unit test.
  5. `ForbiddenSuperclass` (`src/rules/detekt/forbidden_superclass.rs`): checks non-interface `Class` and `ObjectDeclaration` direct (or implicit `kotlin.Any`) and transitive supertypes against `parentClasses` glob patterns (`values_with_reason`, default `[]`), with `options_never_over_report` unit test.
  6. `UnnecessaryCompanionObjectAccess` (`src/rules/detekt/unnecessary_companion_object_access.rs`): checks `DotQualified` and `CallableRef` companion accesses (default `Companion` or named companion) while skipping nested class/object references (except constructor calls), matching exact detekt message formatting.
  7. `UnnecessaryFullyQualifiedName` (`src/rules/detekt/unnecessary_fully_qualified_name.rs`): checks `UserType`, `ClassLiteral`, and `DotQualified` (calls, ctors, Java static fields, object/companion properties, top-level properties) with `ignoredFullyQualifiedNames` glob support and local/receiver/import/package scope collision checks, with `options_never_over_report` unit test.
  8. `UnnecessaryInnerClass` (`src/rules/detekt/unnecessary_inner_class.rs`): tracks enclosing class usage across `This`, `Call` (including `INNER` owner class constructor calls for `Cls::Proj`/`Cls::Lib`), `NameRef` (`last_owner` / locals), and `OperationRef` in post-order tree walk, staying silent on `unknown`.
  9. `UseDataClass` (`src/rules/detekt/use_data_class.rs`): checks closed concrete classes with non-private constructors, simple same-file interfaces (no `by` delegation), no logic accessors/delegates (`Soft::Get`/`Soft::Set`), `allowVars` option, and only `hashCode`/`equals`/`toString`/`copy` (matching ctor param & class return types), with `options_never_over_report` unit test.
- Detekt `2.0.0-alpha.7` oracle fixtures (`tests/fixtures/types/<Rule>/`, **0 missed, 0 extra** across all 9 default and 7 option-variant runs):
  - `ForbiddenAnnotation`: default `3 both / 0 missed / 0 extra`; `config-active.yml` `14 both / 0 missed / 0 extra`
  - `ForbiddenMethodCall`: default `12 both / 0 missed / 0 extra`; `config-active.yml` `12 both / 0 missed / 0 extra`
  - `ForbiddenNamedParam`: default `0 both / 0 missed / 0 extra`; `config-active.yml` `5 both / 0 missed / 0 extra`
  - `ForbiddenOptIn`: default `0 both / 0 missed / 0 extra`; `config-active.yml` `5 both / 0 missed / 0 extra`
  - `ForbiddenSuperclass`: default `0 both / 0 missed / 0 extra`; `config-active.yml` `8 both / 0 missed / 0 extra`
  - `UnnecessaryCompanionObjectAccess`: default `8 both / 0 missed / 0 extra`
  - `UnnecessaryFullyQualifiedName`: default `18 both / 0 missed / 0 extra`; `config-ignored.yml` `14 both / 0 missed / 0 extra`
  - `UnnecessaryInnerClass`: default `5 both / 0 missed / 0 extra`
  - `UseDataClass`: default `9 both / 0 missed / 0 extra`; `config-allow-vars.yml` `6 both / 0 missed / 0 extra`
- Verification (`CARGO_BUILD_JOBS=1`, `RUSTFLAGS="-D warnings"`, `RUST_MIN_STACK=16777216`, `GREENLIGHT_REQUIRE_CLASSPATH=1`):
  - `cargo test --locked --no-fail-fast`: all green (`lib`: 230 passed, 0 failed, 1 ignored incl. 7 `options_never_over_report` & `inventory_has_no_duplicates_or_ported_rules`; `baseline_import`: 8; `detekt_sets`: 4; `fixtures`: 6; `ktlint_fix`: 4; `lint_options`: 3; `lint_types`: 2; `model_lint`: 12; `parser`: 1; `plugin`: 2; `ported_rules`: 4; doc-tests: 3 ignored)
  - `cargo test --test fixtures --locked -- --nocapture`: 6 passed (`ktlint`: 216 run / 0 differ; `detekt`: 527 run / 0 differ; `lint`: 1062 run / 0 differ; `types`: 4192 findings decided, 388 left to the real tool, 0 over-reports)
  - `cargo check --release --all-targets --locked`: clean (0 warnings)
  - `git diff --check`: clean; zero edits outside owned files

#### Part B — w6-style-43b
- Status: ready for `@verifier-4` review (`swarm/w6-style-43b`, worktree `/home/antigravity/aglose/wt-w6-style-43b`).
- Rules ported (**9** `#43` style type rules, registered in `src/rules/detekt/mod.rs`, removed from `src/rules/inventory.rs` `NOT_PORTED`, all `default_active: false`, `Severity::Error` matching `detekt 2.0.0-alpha.7`):
  - `AvoidDollarLiteralInterpolation` (`src/rules/detekt/avoid_dollar_literal_interpolation.rs`): regular/raw/multi-dollar string templates, `'$'`/`"$"`/`"\$"` and recursive same-file final immutable `val` property resolution.
  - `CanBeNonNullable` (`src/rules/detekt/can_be_non_nullable.rs`): `PropertyCheckVisitor` (local/private/val/private-set nullable properties never initialized or assigned nullable/platform/unknown) + `ParameterCheckVisitor` (forced `!!`/`requireNotNull`/`checkNotNull`, first-stmt `if (x == null) return`, single-expr null checks, `when` subject/condition checks, `?.`/`.toString()`/`?:` tracking, conservative on `Unknown`).
  - `CollapseAnnotationUseSiteTargets` (`src/rules/detekt/collapse_annotation_use_site_targets.rs`): properties and primary-ctor `val`/`var` params (skipping delegated properties and `@JvmRecord` classes), resolving annotation `@Target`s (project & library Kotlin annotations) and matching `@property:`/`@field:`/`@get:`/`@param:`/`@setparam:` -> `@all:`.
  - `DoubleNegativeExpression` (`src/rules/detekt/double_negative_expression.rs`): outermost `Prefix(!)` / `DotQualified` / `SafeQualified` chains counting `!` and `kotlin.Boolean.not()` calls.
  - `MaxChainedCallsOnSameLine` (`src/rules/detekt/max_chained_calls_on_same_line.rs`, `maxChainedCalls: 5`): counts same-line `DotQualified`/`SafeQualified` (through unary `!`/`!!`), stopping at package/class/companion receivers and newlines (including `getReceiverEndPosition` first-`Call`-callee span).
  - `NullableBooleanCheck` (`src/rules/detekt/nullable_boolean_check.rs`, `onlyConditionals: true`): `b ?: true` / `b ?: false` on flow-typed nullable `kotlin.Boolean` (`Nn::Nullable`), scoped to `if`/`while`/`do-while`/`when` conditions when `onlyConditionals` is true.
  - `OptionalUnit` (`src/rules/detekt/optional_unit.rs`): explicit `: Unit` functions (excluding `Nothing` / generic-`T` `=` bodies via `xor`), inferred `= Unit` functions (excluding `override`), and redundant `Unit` statements in blocks (`isUsedAsExpression` + preceding `Unit` `canBeUsedAsValue`).
  - `RedundantExplicitType` (`src/rules/detekt/redundant_explicit_type.rs`): local properties with explicit non-`typealias` type matching literal (`Boolean`/`Char`/`Int`/`Long`/`Float`/`Double`/`String`, nullability-agnostic matching `KaSession.is*Type`), `NameRef`, or `Call` callee text.
  - `UnnecessaryChainedSafeCall` (`src/rules/detekt/unnecessary_chained_safe_call.rs`): `(a?.b)!!` (`SafeQualified` base of `!!`) and `kotlin.requireNotNull`/`kotlin.checkNotNull` with direct `SafeQualified` first arg.
- Oracle fixtures (`tests/fixtures/types/<RuleId>/`, generated with `detekt-cli-2.0.0-alpha.7-all.jar --analysis-mode full`, **113** default + **26** option-variant = **139** findings decided, **0** missed, **0** extra):
  - `AvoidDollarLiteralInterpolation`: `both 25 missed 0 extra 0`
  - `CanBeNonNullable`: `both 18 missed 0 extra 0`
  - `CollapseAnnotationUseSiteTargets`: `both 7 missed 0 extra 0`
  - `DoubleNegativeExpression`: `both 9 missed 0 extra 0`
  - `MaxChainedCallsOnSameLine`: `both 8 missed 0 extra 0` (default `5`), plus `config-max2.yml`/`expected-max2.xml` (`maxChainedCalls: 2`: `both 14 missed 0 extra 0` in `max_chained_calls_on_same_line::tests::options_never_over_report`)
  - `NullableBooleanCheck`: `both 7 missed 0 extra 0` (default `onlyConditionals: true`), plus `config-all.yml`/`expected-all.xml` (`onlyConditionals: false`: `both 12 missed 0 extra 0` in `nullable_boolean_check::tests::options_never_over_report`)
  - `OptionalUnit`: `both 17 missed 0 extra 0`
  - `RedundantExplicitType`: `both 14 missed 0 extra 0`
  - `UnnecessaryChainedSafeCall`: `both 8 missed 0 extra 0`

### Wave 7 — w7-custom-api-26
- Status: merged in PR #113 (`e04b30f7`).
- Added `greenlight::api` (`src/api/{mod,lint,detekt}.rs`):
  - `api::lint`: `Issue::create(...)` (+ `disabled_by_default`), `Category`, `Detector` trait (`applicable_method_names`/`visit_method_call`, `applicable_constructor_types`/`visit_constructor`, `applicable_uast_types` + `visit_class`/`visit_method`/`visit_annotation`/`visit_call_expression`, `applies_to`, `applicable_elements`/`visit_element`, `applicable_attributes`/`visit_attribute`), `JavaContext`/`XmlContext` (`report`, `location`, `name_location`, `call_location`, `value_location`, `element_location`, `is_enabled`), adapter `detector(d) -> Box<dyn LintCheck>`. Issues are `Origin::Lint` (lint.xml, `@SuppressLint`, `tools:ignore`, lint baseline import).
  - `api::detekt`: `RuleInfo::new(set, id, description)` (+ `inactive`/`severity`/`excludes`), `Rule` visitor (12 `visit_*` hooks), `RuleContext`, `Finding`, `Entity::{from, at_name}`, adapter `rule(r) -> Box<dyn KtRule>`.
  - Type queries on both contexts, three-valued over `Sem`: `resolve`, `resolves_to`, `is_subtype_of`, `class_is_subtype_of`, `annotations`, `has_annotation`, `annotation_name`. Kotlin hooks run in the second pass.
  - `Typed::callees` body moved to `lint::types::callees_of` (no behaviour change) so the API can use it from `Sem`.
- Config: `Origin::Custom` rules now read `active`/`excludes`/`includes` and options from the detekt-style config under `<set>: <id>:` (`config.rs`); built-ins unchanged.
- Plugin ABI v1 kept; optional `greenlight_plugin_v1_ext` (`PluginExtV1`): per-rule origin, XML hooks (`check_xml`), and api rules run in the host's second pass with type queries answered by the host by node byte range (`check_typed`, `QueryFn`). Plugin-side lint checks' Kotlin syntax hooks now run too. Old plugins/hosts unaffected.
- `greenlight parity --custom`: compares only non-built-in rules that are on (lint issues vs `--lint-report`, others vs `--detekt-report`); `Registry::builtin()` added.
- Examples: `examples/ported/{design_system,no_init_with_inject,semantic_colors}.rs` (+ `mod.rs`), `examples/ported_greenlight.rs`; also loaded into `examples/example_plugin.rs`. Fixture `tests/fixtures/ported` with hand-written original reports (`lint-results.xml`, `detekt-results.xml`): 9 findings, parity exact, 0 missed, 0 extra (in-process and via plugin).
- Tests: `tests/ported_rules.rs` (4), `tests/plugin.rs` +1. Docs: `docs/CUSTOM-RULES.md` section 5 (hook tables, type queries, gaps, three side-by-side translations, custom-id parity workflow) and plugin extension in section 3.
- Verification (`RUSTFLAGS="-D warnings"`, `CARGO_BUILD_JOBS=2`, `RUST_MIN_STACK=16777216`, `GREENLIGHT_REQUIRE_CLASSPATH=1`, both classpaths from `tools/ci/*classpath.sh`): `cargo test --locked --no-fail-fast` all pass — lib 214 passed/1 ignored; fixtures ktlint 216/0, detekt 527/0, lint 1057/0, types 4131 decided; lint_types 183 run, 1645 decided; plugin 2; ported_rules 4; others green. `cargo check --release --all-targets --locked` clean; `git diff --check` clean.
- Gaps (documented): Java sources; lint quick fixes, options, `applicableSuperClasses`, reference/class-file/Groovy/other-file scanners; detekt `visitElement`, autocorrect, `.kts`; package-qualified calls (`androidx.compose.material3.Text(...)`) resolve as unknown; plugins cannot run raw `sem_node`/`finish`/Gradle hooks; example originals' reports are hand-written (no jar exists).

### Wave 7 — w7-adversarial-audit
- Status: merged in PR #114 (`c0611baf`)
- Oracle: lint 9.6 (32.6.0-alpha02) command line, kotlin-stdlib 2.4.21; AARs passed as their
  `classes.jar` + `lint.jar` (`--lint-rule-jars`), which `tools/lint/oracle.sh` now does itself
  (lint 9.6's command line reads neither from an `.aar` on `--libraries`).
- Systemic finding: all 87 `expected.xml` of Waves 1–4 were written by lint 8.9.0 (K1 UAST).
  Re-run under lint 9.6, 67 matched; the rest are fixed or recorded below and in
  `docs/KNOWN-GAPS.md` (AppCompatMethod silent under 9.6's command line; three Gradle-layout
  fixtures 9.6's command line refuses).
- Audited deeply (adversarial inputs vs lint 9.6): Recycle, CommitTransaction, CommitPrefEdits,
  ApplySharedPref, Wakelock, WakelockTimeout, EnqueueWork, the shared `dataflow.rs`;
  drift-driven: DiffUtilEquals, NullSafeMutableLiveData, WrongStartDestinationType,
  UnsafeOptInUsageError/Warning, WrongThreadInterprocedural. Every other Wave 1–4 check was
  re-checked only by re-running its fixtures under lint 9.6.
- Bugs fixed:
  1. `dataflow.rs`: an expression body (`fun f() = Parcel.obtain()`, `get() = …`,
     `fun t() = fm.beginTransaction().add(…)`) was not a return, so Recycle / CommitTransaction /
     CommitPrefEdits reported values that escape (13 over-reports on one probe).
  2. ApplySharedPref: `edit().commit() as Any` / `is` (lint reports; `UBinaryExpressionWithType`
     is not a value-reading parent) was missed.
  3. Wakelock flow: lint's CFG path text differs on loops, `throw`, constructor calls, binary
     conditions, declared exception types, `?.`/`?:` and lambdas (10 wrong messages, 1 extra on
     one probe); now reported only where the path is one greenlight models exactly (narrowed).
     Also `A.or(B)` call-form flag constants are evaluated (1 miss fixed).
  4. DiffUtilEquals: `toString()`/`hashCode()` on an item were reported (lint 9.6 only checks
     `equals` calls), and `==` named the declared, not the smart-cast, type.
  5. `sem/flow.rs`: a value known not null, tested again for null (`x!!; x ?: d`,
     `if (x != null)`), lost its smart cast; NullSafeMutableLiveData over-reported after it.
  6. WrongStartDestinationType: `NavGraph.setStartDestination(Companion)` is not reported by
     lint 9.6 (dropped).
  7. UnsafeOptInUsageError/Warning: references to project Kotlin properties (`@JvmField`,
     private) are not reported by lint 9.6 (dropped).
  8. WrongThreadInterprocedural: of two entry points reaching one call site lint reports one by
     hash order; greenlight now reports neither (was: the one lint 8.9 picked).
- New fixtures (lint 9.6 `expected.xml`): `cleanup/adversarial` (29 findings),
  `cleanup/expression_bodies` (2), `wakelock/adversarial_flow` (44, 13 missed),
  `work_manager/adversarial` (10, 2 missed), `wrong_thread_interprocedural/merged_paths` (4,
  1 missed), `androidx_annotation_experimental/property_refs` (1).
  Re-recorded with lint 9.6: `diff_util/basic` (14), `androidx_lifecycle/null_safe_livedata`
  (11), `androidx_navigation/type_safe_routes` (15),
  `androidx_annotation_experimental/unsafe_opt_in` (15), `wrong_thread_interprocedural/basic`
  (6, 1 missed), `missing_class/basic` (36, 1 missed),
  `androidx_appcompat/use_support_action_bar` (20, 5 missed),
  `compose_material/conflicting_on_color` (30, 3 missed),
  `androidx_activity_fragment/unsafe_observer` (24, 1 missed).
- Gaps recorded (`docs/KNOWN-GAPS.md`): Wakelock flow paths left to lint, EnqueueWork in unused
  lambdas, merged interprocedural paths, Instantiatable on a sealed Activity, UseSupportActionBar
  after casts / in anonymous subclasses, ConflictingOnColor (3), FragmentLiveDataObserve (1), and
  the fixtures still measured only against lint 8.9.

### Wave 7 — coordinator sign-off
- **Status: DONE (`main` @ `25361694`, final docs rollup on `swarm/docs-final-signoff`).**
- **Complete Swarm PR Ledger (Waves 0–7):**
  - Wave 0–2: `#98` (`SWARM-PLAN`), `#99` (`dataflow.rs` + AndroidX/Compose AAR CI classpath + detekt oracle jar), `#100` (`#49` platform 4 checks), `#101` (`#45`/`#46` security/a11y 5 checks), `#102` (`#45`/`#46` cleanup/wakelock 6 checks), `#103` (`#45` misc 5 checks), `#104` (`#45` calls 4 checks), `#105` (Waves 0–2 docs rollup).
  - Wave 3: `#106` (`#48` Fragment 6 checks), `#107` (`#48`/`#49` Work/UIAutomator/PendingBindings 9 checks), `#108` (`#47`/`#48` Lifecycle/Nav/Experimental 9 checks), `#109` (Wave 3 docs rollup).
  - Wave 4: `#110` (`#47` Compose activity/lifecycle/material/animation 5 checks), `#111` (`#47` Compose UI/Foundation 8 checks), `#112` (`#50` Wear/NioDesugaring/LintImpl 9 checks), `#116` (`#50` Gradle/manifest/model 9 checks), `#118` (Wave 4 docs rollup).
  - Wave 5: `#117` (`#23` ktlint 1.8.0 autofixers `44 -> 80/101`, 25 byte-exact fixtures), `#119` (`#40` shared sem memo + `UnusedImport` + pass-1 syntax tree reuse: `-29%` full-corpus runtime `57.1s -> 40.6s`, `0.0ms` pass-2 parse, byte-identical across 825 rules / 272,156 findings), `#120` (Priority 2 `javap`+oracle defensive audit on `IconMissingDensityFolder`/`VectorPath`/`TrustAllX509TrustManager`/`MissingTranslation`; `#21` `lint.xml` `<option>`; `#16` backward-compatible `placeholder`/`res-value`/`build-config-field` model records; `#19`/`GetLocales` & `VulnerableCordovaVersion`).
  - Stability fix: `#122` (`src/plugin.rs` `OnceLock<Exported>` + `RwLock<Registry>` and `tests/plugin.rs` `PLUGIN_LOCK` serialization).
  - Wave 6 (`#41`–`#44` — all `42/42` feasible detekt type rules): `#121` (`#41` potential-bugs 9 rules; `0 missed / 0 extra`), `#123` (`#42` standard-library 9 + `#44` coroutines/perf 6 = 15 rules; `0 missed / 0 extra`), `#124` (`#43` style Part A 9 rules; `0 missed / 0 extra`), `#125` (`#43` style Part B 9 rules; `0 missed / 0 extra`).
  - Wave 7 worker items (landed ahead of Waves 5–6): `#113` (`#26` `greenlight::api::{lint,detekt}`, plugin ext, `greenlight parity --custom`), `#114` (adversarial audit of Waves 1–4 against lint 9.6), `#115` (Wave 4/7 intermediate rollup).
- **Final Counts on Clean `main` (`25361694`):**
  - `./target/release/greenlight rules`: **953** natively implemented rules (`574` lint, `277` detekt, `102` ktlint).
  - `./target/release/greenlight rules --unported`: **77** remaining rules (`11` detekt [`UnsafeCast` + `Deprecation` Layer-7 compiler diagnostics + `9` compose-rules placeholders], `66` Android lint [`11` claimed `compose_runtime.rs` checks + `1` `UElementAsPsi` + `9` lint-9.6-only checks + `45` hard-blocked Java/Groovy/IDE/network/Play-SDK/API-36 checks], `0` ktlint check mode).
  - **Completed checklist issues ready to close:** `#42` (24/24), `#43` (27/27), `#44` (19/19), `#26` (already closed in `#113`).
- **CI Verification on Clean `main` (`25361694`, GitHub Actions run `47755769636`, `tools/ci/test.sh` with `RUSTFLAGS="-D warnings"` and `GREENLIGHT_REQUIRE_CLASSPATH=1`):**
  - `--lib`: 238 passed, 0 failed, 1 ignored (`1.11s`)
  - `--bin greenlight`: 0 tests
  - `baseline_import`: 8 passed; `detekt_sets`: 4 passed; `fixtures`: 6 passed (`ktlint: 216 run, 0 differ`; `detekt: 527 run, 0 differ`; `lint: 1062 run, 0 differ`; `types: 4475 findings decided, 388 left to the real tool`); `ktlint_fix`: 4 passed (`25 run, 0 differ`); `lint_options`: 3 passed (`33 run, 0 differ`); `lint_types`: 2 passed (`193 run, 1716 findings decided, 37 left to the real tool`); `model_lint`: 12 passed; `parser`: 1 passed; `plugin`: 2 passed; `ported_rules`: 4 passed; `doc-tests`: 0 passed, 0 failed, 3 ignored.
  - Zero compiler warnings; zero over-reports; zero new crate dependencies.
- **External Follow-Up Handoff:**
  - External large Android project Priority 2 (`./gradlew lint` triage on the 4 Priority 2 checks) and Priority 6 (`[import] lint` config for its in-house lint jar) require access to that external repository.
  - If an offline/CI `lint 9.6` oracle jar with `ServiceLoader` metadata is later wired into `tools/ci/lint-classpath.sh`, the remaining 9 lint-9.6-only checks and `build.gradle.kts` lint-9.6 re-checks can follow up using `tools/lint/oracle.sh`.
