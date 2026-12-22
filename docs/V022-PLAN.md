# v0.2.2 Plan: Cold Typed-Check Performance, Model Build Scripts & Monorepo Parity

> **Historical record:** v0.2.2 shipped.

Actionable plan closing the remaining gaps observed after `v0.2.1` (`faa6d20d`).

---

## Batch 1 — 25× Cold Typed-Check Speedup, Model `detektBuildScripts` & `Material2`

Highest-impact performance and correctness fixes for model-backed Detekt/Lint runs.

- [x] **1.1 Single-pass batch `annotated_names` pre-scan (`src/classpath/annotations.rs`, `src/classpath/cached.rs`, `src/rules/mod.rs`, `src/engine.rs`)**
  - Currently, 25 typed lint checks call `cx.may_be_annotated(name, ANNOTATIONS)` / `cp.annotated_names(wanted)` independently. On a cold library cache, each call runs `Jars::annotated_names`, decompressing every `.class` entry across all ~600–760 JARs/AARs (~880 MB × 25 ≈ 22,000 MB inflated, ~24–41 s cold).
  - Added `LintCheck::wanted_annotations(&self)` (wired on all 23 annotation-checking lint checks) and `Classpath::prefetch_annotated_names(&self, sets: &[&[&str]])` / `Jars::annotated_names_batch(sets)` so all uncached active checks' annotation sets are collected in **one** decompression pass over `.class` entries and external annotation zips, populating the exact same `lib_cache` keys.
  - Added unit test `prefetch_annotated_names_matches_individual_and_inflates_once` in `src/classpath/ann_tests.rs`.

- [x] **1.2 Fix model-synthesized `detektBuildScripts` scope and `buildUponDefaultConfig` (`src/model/classpath.init.gradle`, `src/engine.rs`)**
  - In `src/model/classpath.init.gradle`, when a Detekt build-script task has empty `includes`, inspects `task.source` filenames (e.g. `setSource(files("build.gradle.kts"))`) and emits `detekt-include` for them so the model records `build.gradle.kts`-only scope faithfully.
  - In `src/engine.rs`:
    - Keeps model-synthesized `detektBuildScripts` sets off `settings.gradle.kts` unless explicitly included (never widens a root `detektBuildScripts` task with empty `includes` to `**/*.gradle.kts`).
    - Defaults `DetektSet.defaults` for synthesized build-script tasks to `dm.build_upon_default_config.or(Some(false))` so a registered `detektBuildScripts` task that leaves `buildUponDefaultConfig` unset does not inherit the main run's `build-upon-default-config = true`.
  - Added regression test `model_detekt_build_scripts_skips_settings_and_defaults_budc_false` in `tests/model_lint.rs`.

- [x] **1.3 Implement compose-rules `Material2` (`Material2Check`) (`src/rules/detekt/compose_material2.rs`, `src/rules/detekt/mod.rs`)**
  - Ported `io.nlopez.compose.rules`'s `Material2` rule (including `allowedFromM2` allowlist, built-in `androidx.compose.material.icons` exclusion, and `default_active: false`), flagging `androidx.compose.material.*` imports and outermost dot-qualified usages not covered by `allowedFromM2`.
  - Added unit tests covering imports, aliased imports, dot-qualified calls/references, `allowedFromM2`, `androidx.compose.material.icons.*`, and `androidx.compose.material3.*`.

---

## Batch 2 — Strict TOML, Unknown-`minSdk` Consistency & Remaining `greenlight init` Fixes

Eliminates the remaining hand edits after `greenlight init` and tightens config parsing.

- [x] **2.1 Refuse duplicate keys in `greenlight.toml` (`src/config.rs`)**
  - Tracked seen keys per table and per `[[detekt.sets]]` table in `Config::load` and returned an error with file and line numbers when a key is duplicated, per the TOML specification.
- [x] **2.2 Consistent unknown-`minSdk` handling across `minSdk`-gated lint checks (`src/rules/lint/vector_path.rs`, `src/rules/lint/vector_drawable_compat.rs`)**
  - Made `InvalidVectorPath`, `VectorPath`, and `VectorDrawableCompat` respect `min_sdk_known` and per-module `min_sdk` (matching `RtlCompat` and `ConvertToWebp`) so omitting global `min-sdk` when modules disagree does not fall back to `minSdk = 1` and over-report.
- [x] **2.3 Close the remaining 3 `greenlight init` hand fixes (`src/init.rs`, `src/init/typed.rs`)**
  - Emitted `build-upon-default-config = false` on registered `detektBuildScripts` `[[detekt.sets]]` under Detekt 2.x as well as 1.x when the task does not explicitly set `buildUponDefaultConfig = true`.
  - Excluded `com.android.test` modules (direct or via convention plugin) when plain `detekt` is disabled and no test detekt task runs, matching Detekt's AGP integration.
  - Filtered `plugin_self` from `custom_source`/`elsewhere`, ignored non-code resource `srcDir` receivers (`res`, `assets`, `jniLibs`, `aidl`, `shaders`, `renderscript`, `resources`), and decoupled `DETEKT_TEST_SETS` from `custom_source` so excludes emit actively across sibling composites.

---

## Batch 3 — Typed-Rule Over-Report Audit, All-Rules `greenlight fix` Completeness & `v0.2.2` Release

Closes remaining typed detekt/lint disagreements and improves all-rules `ktlint -F` parity.

- [x] **3.1 Audit typed detekt & lint over-reports (`src/rules/detekt/double_mutability_for_collection.rs`, `src/rules/detekt/no_name_shadowing.rs`, `src/rules/lint/api.rs`, `src/rules/lint/private_resource.rs`, `src/rules/lint/resource_type.rs`)**
  - Tracked `flex_mut` on mutability-flexible Java collections (`(Mutable)List<T>`, `(Mutable)Set<T>`, `(Mutable)Map<K, V>`, etc.) across `java_sig.rs`, `kotlin_metadata.rs`, `store.rs` (cache format bumped to 5), and `sem`, keeping `DoubleMutabilityForCollection` silent on Java-origin flexible collections even when annotated `@NonNull`/`@Nullable` or followed by `!!`.
  - Fixed `NoNameShadowing` over-reports on function type parameter labels (`(x: T) -> Unit`), non-local member properties, anonymous `object : ...` literals inside `object`/`companion object` methods, and qualified/named-arg `it` references.
  - Deferred `NewApi`, `InlinedApi`, and `UnusedAttribute` to `finish()` so they use per-module `minSdk` from `.greenlight/model` (staying silent in Gradle modules with unknown `minSdk`), suppress `desugar_jdk_libs` APIs (`java.time.*`, `java.util.stream.*`, `java.util.function.*`, `java.util.Optional*`, etc.) when core library desugaring is enabled, and avoid API 35 Kotlin stdlib overlap false positives.
  - Required `R.txt` in `PrivateResource`'s `LibVisibility::is_private`, normalized dotted resource names, skipped XML refs to deliberate `tools:override="true"` overrides, and hardened `ResourceAsColor`'s `parse_r_ref_type` AST check.
- [x] **3.2 Improve all-rules `greenlight fix` parity with `ktlint -F` (`src/rules/ktlint/fix.rs`, `src/rules/ktlint/fix_signatures.rs`)**
  - Fixed `fix_no_empty_first_line_in_method_block` to cover all non-`ClassBody` `{` blocks inside functions (`if`, `when`, lambdas, etc.), matching the check rule.
  - Removed the single-line-only restriction in `fix_function_signature`'s `fun_fix_body_expr` so multiline expression bodies are wrapped when required.
  - Increased `fix_source`'s pass cap to 32, added hash-based cycle detection, and ran a final `fix_indent` pass when convergence stops early so indentation is never left broken.
- [x] **3.3 Release `v0.2.2` (`Cargo.toml`, `Cargo.lock`)**
  - Bumped version to `0.2.2` and ready to tag and publish once Batch 3 merges.
