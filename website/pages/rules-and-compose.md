---
title: detekt, Lint, compose-rules & ktlint
---

<div class="page-hero" markdown>

# Rules & Coverage

<p class="lead">greenlight implements <strong>1,169 rules</strong> across five rule families in one Rust pass — including <strong>43 / 43</strong> detekt rules of <a href="https://github.com/mrmans0n/compose-rules"><code>mrmans0n/compose-rules</code></a>, <strong>0 unported</strong> detekt or ktlint rules, and <strong>637</strong> Android lint checks.</p>

<div class="pills">
<span class="pill">1,169 implemented</span>
<span class="pill">43 / 43 compose-rules</span>
<span class="pill">637 Android lint</span>
<span class="pill">102 / 102 ktlint 1.8.0</span>
<span class="pill">49 own rules</span>
</div>

</div>

## Overview by family

| Family | Implemented | Unported | Maturity | Autofix |
|---|---:|---:|---|---|
| **Android lint** (`9.6`) | **637** | 30 *(network / Play SDK / Groovy / Java / jar-only)* | 350 `stable`, 287 `beta` | `fix --lint` (**21** issues / 19 detectors) |
| **detekt** (`1.23` / `2.0.0-alpha.5` / `alpha.7`) | **338** *(237 core + 101 ktlint wrapper)* | **0** | 240 `stable`, 98 `beta` | via `fix` (`ktlint` rules) |
| **compose-rules** (`0.6.0–0.6.10`, detekt) | **43** *(34 syntactic + 9 typed)* | **0** | 34 `stable`, 9 `beta` | — |
| **ktlint** (`1.8.0`) | **102** | **0** | 102 `stable` | `fix` (**82 / 101** standard rules, 0.00% churn) |
| **greenlight own rules** | **49** *(4 sets)* | — | 35 `stable`, 14 `beta` | `fix --greenlight` (**18** safe fixes) |

Inspect the live catalog at any time with:

```bash
greenlight rules                    # all rules and implementation status
greenlight rules --maturity stable  # filter by maturity tier (stable or beta)
greenlight rules --unported         # the 30 unported Android lint issues + exact reason for each
greenlight rules --json             # machine-readable catalog
greenlight explain ModifierMissing  # origin, set, default, maturity, typing & remediation
```

---

## `mrmans0n/compose-rules` (43 / 43 detekt rules)

greenlight builds in the complete **detekt flavour** of [`mrmans0n/compose-rules`](https://github.com/mrmans0n/compose-rules) (`io.nlopez.compose.rules`, releases **0.6.0–0.6.10**, default `0.6.10`) with no plugin jar needed.

### Activation & configuration

- **Automatic activation:** runs whenever your `detekt.yml` contains a `Compose:` section (matching how detekt only activates the plugin when configured), or explicitly with `--only-set Compose` / `--only <RuleId>`.
- **Full YAML option support:** reads all upstream options (`contentEmitters`, `contentEmittersDenylist`, `allowedComposableFunctionNames`, `allowedComposeUnstableCollections`, `allowedFromM2`, `allowList`, etc.).
- **Release tracking (`0.6.0–0.6.10`):** set `[detekt] compose-rules-version = "0.6.2"` in `greenlight.toml`, or let `greenlight init` / `greenlight model` auto-detect it from your version catalog or `detektPlugins` dependency.
- **Typed rules (`RequiresAnalysisApi`):** the 9 typed rules automatically activate when `.greenlight/model` or `--classpath` is available (and `[detekt] type-resolution` is not `"off"`). In `--no-types` / light mode they stay silent, matching `./gradlew detekt`.

```yaml
# detekt.yml
Compose:
  active: true
  ModifierMissing:
    active: true
  Material2:
    active: true
    allowedFromM2: ['TopAppBar']
  CompositionLocalAllowlist:
    active: true
    allowedCompositionLocals: 'LocalTheme,LocalAnalytics'
```

### All 43 implemented `compose-rules` checks

#### Syntactic rules (34 rules — `stable`, zero classpath needed)

| Rule | Default | Rule | Default |
|---|---|---|---|
| `ComposableAnnotationNaming` | on | `ModifierNaming` | on |
| `ComposableNaming` | on | `ModifierNotUsedAtRoot` | on |
| `ComposableNestingDepth` | off | `ModifierReused` | on |
| `ComposableParamOrder` | on | `ModifierWithoutDefault` | on |
| `CompositionLocalAllowlist` | on | `MultipleEmitters` | on |
| `CompositionLocalNaming` | on | `MutableParams` | on |
| `ContentEmitterReturningValues` | on | `MutableStateAutoboxing` | on |
| `ContentSlotReused` | on | `MutableStateParam` | on |
| `ContentTrailingLambda` | on | `ParameterNaming` | on |
| `DefaultsVisibility` | on | `PreviewAnnotationNaming` | on |
| `LambdaParameterEventTrailing` | on | `PreviewNaming` | off |
| `LambdaParameterInRestartableEffect` | on | `PreviewPublic` | on |
| `Material2` | off | `RememberContentMissing` | on |
| `ModifierClickableOrder` | on | `RememberMissing` | on |
| `ModifierComposed` | on | `StateParam` | on |
| `ModifierMissing` | on | `UnstableCollections` | off |
| `ViewModelForwarding` | on | `ViewModelInjection` | on |

#### Full-analysis / typed rules (9 rules — `beta`, requires `.greenlight/model` or `--classpath`)

| Rule | Default | What it checks |
|---|---|---|
| `ConditionHoist` | on | Conditions inside composables that can be hoisted out |
| `InvalidReadOnlyComposable` | on | `@ReadOnlyComposable` functions that call non-read-only composables |
| `MissingNonRestartableComposable` | on | Simple delegating composables that should carry `@NonRestartableComposable` |
| `MissingReadOnlyComposable` | on | Composable functions that only invoke read-only composables |
| `ModifierShouldBeForwardedToEveryBranch` | on | `Modifier` parameter not forwarded across every emitting branch |
| `StaleRememberUpdatedStateInRemember` | on | Stale `rememberUpdatedState` captured inside `remember` |
| `UnnecessaryComposable` | on | `@Composable` annotation on functions that do not invoke composables |
| `UnnecessaryLaunchedEffect` | on | `LaunchedEffect` blocks that don't actually require coroutine launching |
| `VarsWithoutStateBacking` | on | Mutable `var` declarations inside composables not backed by Compose `State` |

!!! note "ktlint flavour (`ktlint:compose:*`)"
    Only the **detekt flavour** (`Compose:` rule set) is ported natively. `ktlint_compose_*` `.editorconfig` properties and `ktlint:compose:*` rules are not ported — however, `@Suppress("ktlint:compose:...")` is accepted without false positives by `internal:ktlint-suppression`, and external ktlint reports can be merged via `[import] ktlint`.

### Additional Compose coverage in greenlight

Beyond `mrmans0n/compose-rules`, greenlight covers two more layers of Jetpack Compose analysis out of the box:

1. **AndroidX Compose `lint.jar` checks (38+ checks):** Compose runtime (`CoroutineCreationDuringComposition`, `UnrememberedState`, `MutableCollectionMutableState`, `AutoboxingStateValueProperty`, `RememberInComposition`, `FrequentlyChangingValue`, `OpaqueUnitKey`, `ProduceStateDoesNotAssignValue`, `StateFlowValueCalledInComposition`, `FlowOperatorInvokedInComposition`, `Retain*`), UI, Foundation, Material, Activity, and Animation checks — automatically scoped per module to the exact `lint.jar`s present in `.greenlight/model`.
2. **greenlight's own `compose-performance` set (15 rules):** Deep stability and performance rules built on a native 12-phase Compose stability inference engine (see [greenlight's Own Rules](own-rules.md)).

---

## detekt (338 rules — 0 unported)

- **237 core rules** across all detekt rule sets (`comments`, `complexity`, `coroutines`, `empty-blocks`, `exceptions`, `naming`, `performance`, `potential-bugs`, `style`), including every typed rule (`Deprecation`, `UnsafeCast`, `UnusedPrivateProperty`, `ForbiddenMethodCall`, `HasPlatformType`, `UnsafeCallOnNullableType`, etc.).
- **101 `ktlint` wrapper rules** configured under `ktlint:` in `detekt.yml`.
- **Multi-version config compatibility:** supports `config-version = "2.0.0-alpha.7"` (default), `"2.0.0-alpha.5"`, and `"1.23"` (detekt 1.23.x compatibility).
- **Multiple configs per repo (`[[detekt.sets]]`):** run separate detekt configs for `*.gradle.kts` build scripts, tests, and main sources in one command.

---

## Android lint (637 checks + 21 safe quick fixes)

- Covers Kotlin, XML layouts/resources/manifests, drawables/icons/WebP headers, ProGuard, `.properties`, Gradle scripts (`build.gradle.kts`, version catalogs), and library AAR `lint.jar` detectors (AndroidX Fragment, Lifecycle, WorkManager, Navigation, Compose, Glance, Wear, Timber, Coil, etc.).
- Honors `lint.xml`, `<option>` overrides, `<ignore regexp>`, module `build.gradle.kts` `lint { }` blocks, convention plugins via `.greenlight/model`, and `[[lint.modules]]`.
- **21 byte-exact safe quick fixes (`greenlight fix --lint`)** across 19 detectors, matching `lint --apply-suggestions`:
  `AppCompatCustomView`, `AppLinkWarning`, `DisableBaselineAlignment`, `EllipsizeMaxLines`, `GradleDeprecated`, `GradleDeprecatedConfiguration`, `GridLayout`, `InnerclassSeparator`, `InvalidVectorPath`, `ParcelCreator`, `RelativeClassResolution`, `RtlHardcoded` (redundant), `ShiftFlags`, `TrimLambda`, `UnnecessaryArrayInit`, `UnsupportedChromeOsHardware`, `UnsupportedTvHardware`, `UnusedQuantity`, `UseRequiresApi`, `WearBackNavigation`, and `WrongCommentType`.
- **30 unported issues** are strictly those that cannot run offline on Kotlin/XML source alone (network/Maven metadata checks, Google Play SDK Index, Groovy-only scripts, Java-only checks, `.jar`/`.class` bytecode-only checks, or upstream silent checks). Pair with `greenlight rules --lint-handoff` for two-tier CI.

---

## ktlint 1.8.0 (102 rules + 82 autofixers)

- **102 / 102** rules ported (`stable`), honoring `.editorconfig` (`ktlint_code_style` for `ktlint_official`, `intellij_idea`, `android_studio`, per-rule flags, `max_line_length`, `indent_size`, `ij_kotlin_*`, formatter tags, and `@Suppress("ktlint:...")`).
- **82 / 101** standard autofixers implemented (`greenlight fix`) — covering every rule ktlint 1.8.0 itself autofixes (the remaining 19 are report-only or no-ops in ktlint 1.8.0).
- **0.00% inter-formatter churn** against `ktlint 1.8.0 -F` across 1,301 Kotlin files in both directions.

---

## Maturity tiers (`stable` vs. `beta`)

Every rule carries an explicit maturity tier in `greenlight rules --json` and `greenlight explain <RULE>`:

| Tier | Scope | Guarantee |
|---|---|---|
| **`stable`** | All 102 `ktlint` rules & fixers; all untyped `detekt` & `compose-rules` checks; syntactic Android `lint` checks without `gap-*` fixtures; non-heuristic `Origin::Greenlight` rules; custom YAML packs & plugins | Exact oracle parity (0 over-reports on all fixtures; ≥99.9% held-out OSS parity). Ready as primary local, PR, and CI gate. |
| **`beta`** | Typed `detekt` & `compose-rules` checks (`requires_types = true`); typed Android/Compose `lint` checks; syntactic `lint` checks with tracked `gap-*` fixtures; heuristic `Origin::Greenlight` rules | Strictly conservative (`Unknown`-silent: 0 over-reports on oracle fixtures), while recall climbs toward 100%. Pair with periodic full Gradle `lint` (`--lint-handoff` keeps typed lint checks with Gradle by default). |
