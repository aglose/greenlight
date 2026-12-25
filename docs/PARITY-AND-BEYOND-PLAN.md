# Plan: Closing Parity Gaps and Exceeding Upstream (`ktlint` / `detekt` / Android `lint`)

Status: **All actionable plan items shipped; only long-horizon ecosystem milestones remain open** (updated 2026-12-25 after Waves 1–5 completion). Part 1 (`P1.1`–`P1.5`) shipped in PR #272 (`92a0df3c`); Part 2 (`E2.1`–`E2.6`) shipped in PR #273 (`7bdebe4e`) + Windows/macOS fixes in PR #274 (`a5f45c5b`) + agent/CI docs in PR #275 (`d3fcbd79`); audit closeout landed in PR #276 (`7702cb44`); Waves 1–5 closed native Windows ARM64, IntelliJ CI wrapper, `compileJava`/Isolated Projects piggyback (PR #277), 21/19-detector lint auto-fixers (PR #278), `ktlint` one-shot wrapping convergence (PR #279), `rulesrc` 59.7% corpus acceptance (PR #280), docs site (PR #281), and release-binary Android `lintDebug` scorecard + adversarial audits.

This document consolidates the highest-leverage work needed to move `greenlight` from *"the fastest local/PR pre-filter for Kotlin"* to the **clear primary static analyzer for Kotlin and Android projects** — closing the remaining parity/adoption blockers first, then shipping capabilities upstream JVM tools cannot easily match.

Evidence basis: independent three-model evaluation (Astra, Neon, Opus 5.6) plus an independent two-model completeness audit (Opus 5.6, Neon) against live builds, held-out repositories (`Thunderbird Android`, `Pocket Casts`, `Element X Android`), `HomeSafe` (`6f32fc3b`), all 549 `lint_types` oracle fixtures, and the 46-repository `detekt` custom-rule corpus. Words below follow repo convention: **measured** (run live against real upstream tools), **read** (verified in code/docs), **remaining** (open long-horizon work).

---

## 1. Where `greenlight` Stands Today

`greenlight` ports **1,169 rules** (637 Android `lint`, 338 `detekt` incl. 101 ktlint wrappers, 43/43 `compose-rules`, 102 `ktlint`, and 49 opt-in `Origin::Greenlight` rules, including 18 with `Autofix::Safe` across all four sets).

| Area | Current State | Verdict |
|---|---|---|
| **Speed & memory** | **Measured** (M4 Pro, HomeSafe `6f32fc3b`, release binary): `0.16–0.20 s` / ~50 MB (untyped) and `478 ms` / 277 MB (full typed Android `lintDebug` vs. `160 s` Gradle `lintDebug` — **335x faster**); single changed file `0.05–0.07 s`. | Clear win for `greenlight` |
| **Untyped `detekt` & `ktlint` parity** | **Measured** vs. upstream: Thunderbird (3,602 `.kt`) `17,177 / 0 / 0` detekt, `26,714 / 7 / 0` ktlint; Pocket Casts (2,566 `.kt`) `36,427 / 0 / 0` detekt, `40,432 / 11 / 0` ktlint; HomeSafe `32,441 / 0 / 0` detekt, `110 / 0 / 0` ktlint. | Clear win for `greenlight` |
| **Android `lint` & typed recall** | **Measured** on real `lintDebug` reports (release binary): HomeSafe `:androidApp` **96.45%** (`163/169`, 0 extra, 18/21 rules exact); Element X `:features:messages:impl` **100%** (`68/68`, `3.07 s`) & `:libraries:designsystem` **100%** (`10/10`, `3.15 s`). Oracle fixtures (0 over-reports across all 549 `lint_types` fixtures): **97.03%** (`1,729/1,782`) Compose runtime, **92.8%** `CompileTimeConstant`, **92.5%** `ThreadConstraint`, **92.7%** `Deprecation`. | Strong PR gate; periodic full Gradle `lint` still recommended |
| **Model & build fidelity** | Piggybacked model export (`-Dgreenlight.piggyback=true`, capturing Kotlin & `compileJava`), Gradle 9.9.3 Isolated Projects verified (`+7.11 s` first run / `0.73 s` warm on 22-module Android app, `0` IP violations), per-module `ModuleScope` + `ArchiveMask`, default `debug` scoping excluding `src/release` lint findings, and KMP `expect`/`actual` source-set resolution all shipped & tested. | Major friction removed |
| **Formatting & autofix** | Single-command `greenlight fix --all` (lint + greenlight + ktlint); **21** byte-for-byte oracle-verified Android lint auto-fixable issues across **19/27** `autoFix()` detectors; 18 `Autofix::Safe` own rules; **0** auto-correctable `ktlint 1.8.0` violations on one-shot formatting (vs. 3 left by `ktlint -F`) and `0.00%` (`0/1,301`) follow-up `ktlint -F` churn. | Clear win for `greenlight` |
| **IDE, platforms & ecosystem** | Built-in `greenlight lsp`, Community/Android Studio `ExternalAnnotator` plugin (`editors/intellij/`) with Gradle 8.11.1 wrapper & CI build workflow, Windows **x64 & native ARM64** CI/releases, `detekt 1.23.x` inclusive threshold compatibility, `--format agent`, `greenlight mcp`, `rulesrc` admitting **194/325 (59.7%, 94.6% of language ceiling)** custom Kotlin detekt rules, and published docs site. | Strong DX; Marketplace publish & v1.0 cut open |

---

## 2. Part 1 — Close Parity & Adoption Gaps

### P1.1 Close the top 4 semantic-resolver recall cliffs — **COMPLETE**

- [x] **Compose runtime recall ≥97%** — **97.03%** (`1,729/1,782`, misses cut from 106 to 53; 7 fixture suites at exact 100%, 0 over-reports across all 549 `lint_types` fixtures). Covers generic receivers, `super`/`super<T>` members, `Ty::Param` bounds, local/anonymous objects & classes, delegated `Unit` properties, `kotlin.Unit`, lambda/cast expected types, and annotation string escapes.
- [x] **Source `typealias` expansion for `@Composable` function types** — complete.
- [x] **Cross-declaration constant propagation** — `CompileTimeConstant` **92.8%** (`323/348`, >92% target).
- [x] **Kotlin-library `Deprecation` lookup + broader `ThreadConstraint` scopes** — `Deprecation` **92.7%** (`255/275`, >92% target), `ThreadConstraint` **92.5%** (`271/293`, >92% target), 0 over-reports.

### P1.2 Eliminate `.greenlight/model` friction and replace the union classpath — **COMPLETE**

- [x] **Piggybacked model export** — `greenlight model --print-init-script`, `--ingest`, `--merge` (`-Dgreenlight.piggyback=true`), capturing both Kotlin and `compileJava`/`compileTestJava` classpaths, verified end-to-end in `tests/model_gradle.rs`.
- [x] **Gradle Isolated Projects compatibility** — `gradle.lifecycle` hooks + `gradle.startParameter.isolatedProjects` detection in `classpath.init.gradle` (0 IP violations on Gradle 9.9.3; tested with `--isolated-projects` in `tests/model_gradle.rs`).
- [x] **Real 22-module Android Gradle build overhead measured** — `:androidApp:compileDebugKotlin` on HomeSafe (`6f32fc3b`, Gradle 9.9.3 + Isolated Projects): `8.26 s` first piggyback (`+7.11 s` overhead, meeting `<10 s` target), `0.73 s` warm (Configuration Cache hit, `~0 s` overhead), `81.5 ms` ingest across 17 modules / 16 Android / 87 compile classpaths / 282 libraries, `0` IP violations.
- [x] **Per-module / per-variant classpaths, default `src/release` lint exclusion, and KMP `expect`/`actual` resolution** — `ModuleScope` + `ArchiveMask`, default debug-variant lint scoping, `--variant` / `--build-type` warning without a model, KMP `commonMain`+platform `expect`/`actual` resolution, and unit/integration tests for both KMP and multi-variant scoping.

### P1.3 Make Android `lint` recall verifiable and `--lint-handoff` safe by default — **SUBSTANTIALLY COMPLETE (ongoing audits)**

- [x] **Fail-closed parity scorecard runner & pinned release-binary scorecard** — `tools/ci/scorecard.sh` + [`docs/SCORECARD.md`](SCORECARD.md) + `website/pages/benchmarks.md`, with release-binary `lintDebug` parity on pinned HomeSafe (`6f32fc3b`: `163/169`, `96.45%` recall, `0` extra, `478 ms`) and Element X (`79b83b25`: `68/68` & `10/10`, `100%` recall, `0` extra, `3.07–3.15 s`).
- [x] **Safe-by-default `--lint-handoff`** — keeps typed checks with Gradle lint by default (`--include-typed` opt-in).
- [x] **Adversarial audits initiated** — `lint-typography-encoding` and `lint-layout-perf` adversarially audited against real Android SDK `lint 9.6.0-alpha08` (42/42 exact, 3 committed `adv_*` fixtures).
- [ ] **Ongoing:** Continuing adversarial audits on the remaining ~18 early lint batches listed in `docs/KNOWN-GAPS.md` and adding additional JDK 21 OSS repos to `docs/SCORECARD.md` on future releases.

### P1.4 Reach drop-in `ktlint` formatter parity and restore Windows releases — **COMPLETE**

- [x] **Fix `greenlight fix --include` scoping** — strictly filters formatted files (never touches `.kts` outside glob).
- [x] **Restore Windows x64 & native Windows ARM64 releases** — `x86_64-pc-windows-msvc` and native `aarch64-pc-windows-msvc` (`windows-11-arm`) CI/release archives, `scripts/install.ps1`, `action.yml`, and `Cargo.toml` binstall all green (PR #277).
- [x] **One-shot wrapping convergence & inter-formatter stability** — adding `"standard:wrapping"` to `MULTI_STEP` (PR #279) eliminated 14/17 inner-call over-wrapping cases, leaving **0** auto-correctable `ktlint 1.8.0` violations (vs. 3 left by `ktlint -F`), 10 fewer non-autocorrectable line-length/wrapping violations, and **`0.00%` (`0/1,301`)** follow-up `ktlint -F` churn.

### P1.5 Fix high-friction configuration & CLI footguns — **COMPLETE**

- [x] **`--no-types` / `type-resolution` consistency** — `--no-types` defaults `detekt_type_resolution` to `off` (matching plain `./gradlew detekt`) unless explicitly overridden; explicit mismatch warns even without `--stats`.
- [x] **`detekt 1.23.x` compatibility mode (`config-version = "1.23"`)** — rule sets, renamed rules/options, and inclusive `>= threshold` → `> allowed…` (`delta = -1`) semantics verified against `detekt-cli-1.23.8-all.jar`.
- [x] **Loud coverage boundaries & doc drift checks** — `--stats` reports skipped `.java` files and active unported lint checks; `KNOWN-GAPS.md` updated; live rule-count CI tests enforced.

---

## 3. Part 2 — Exceed Upstream Parity

### E2.1 Built-in LSP (`greenlight lsp`) + Android Studio / IntelliJ plugin — **SUBSTANTIALLY COMPLETE (Marketplace publish open)**

- [x] **`greenlight lsp [ROOT]` (`src/lsp.rs`)** — single-file in-memory diagnostics (skipping cross-file project checks so `UnusedResources` never false-positives), honors `greenlight.toml` baseline and `[ktlint] enabled`, UTF-8 and Windows `file:///C:/` URI decoding, `textDocument/hover`, per-diagnostic `quickfix` actions, and unified `source.fixAll.greenlight` (lint + greenlight + ktlint).
- [x] **Community & Android Studio-compatible plugin (`editors/intellij/`) with Gradle 8.11.1 wrapper & CI build** — `intellijIdeaCommunity("2024.3")` + `ExternalAnnotator`, quick-fix intention calling `greenlight fix --all`, and `.github/workflows/intellij-plugin.yml` (`buildPlugin` + `verifyPluginConfiguration` green in PR #277).
- [ ] **Remaining:** Publishing the signed plugin artifact to JetBrains Marketplace (requires Marketplace token/listing).

### E2.2 Unified sub-second auto-fixer (`greenlight fix`) — **COMPLETE (all feasible lint 9.6 detectors)**

- [x] **Single-command unified `greenlight fix --all`** (and combinable `--lint --greenlight`) running Android lint fixes, greenlight own-rule fixes, and ktlint formatting in one pass.
- [x] **21 Android lint auto-fixable issues across 19 of lint 9.6's 27 `autoFix()` detectors** (PR #278), verified byte-for-byte against `lint 9.6.0-alpha08 --apply-suggestions` (`18 cases, 22 files edited, 0 differ` in `tests/lint_fix.rs` plus `build.gradle.kts` end-to-end tests). Remaining 8 detectors require project-wide symbol resolution, AGP version-catalog/SDK lookups, Java bytecode/type edits, or multi-choice prompts that are unsafe without interactive confirmation.

### E2.3 Expand `Origin::Greenlight` rules with safe autofixes — **COMPLETE**

- [x] Expanded `Origin::Greenlight` from 42 to **49 opt-in rules** (**18 with `Autofix::Safe`** across all 4 sets, including Compose `RedundantRememberUnitKey`, leaks `TryFinallyCloseToUse`, LLM/collections `MapNotNullIdentity`, plus `FilterThenCount`, `FilterThenFirst`, `FilterThenAnyNone`, `DistinctThenToSet`), with a CI test asserting every own-rule set includes at least one `Autofix::Safe` rule.

### E2.4 First-class AI coding-agent workflow (`--format agent` / `greenlight mcp`) — **COMPLETE**

- [x] Token-efficient `--format agent` output (accurate `autofix:ktlint` only for rules with a fixer, plus `autofix:lint` and `autofix:greenlight`, remediation hints, trimmed snippets, `SUMMARY`).
- [x] Zero-dependency built-in MCP server (`greenlight mcp`) exposing `greenlight_check`, `greenlight_fix` (including `all: true`), `greenlight_explain`, and `greenlight_rules` with full stderr error capture.
- [x] Drop-in agent & CI setup recipes published in [`docs/AGENTS-AND-CI.md`](AGENTS-AND-CI.md) and the docs site (`website/pages/agents-and-editors.md`).

### E2.5 Zero-JVM custom rules that are fast and easy to write — **SUBSTANTIALLY COMPLETE**

- [x] **Typed declarative YAML rules** (`subtype-of`, `type-is`, `resolves-to`, `receiver-subtype`, `extends`, `annotated-with`, `in-composable`) in `src/custom/mod.rs` and `greenlight test-rules`.
- [x] **Fast PSI dispatch & expanded `rulesrc` corpus acceptance (59.7%, 94.6% of language ceiling)** — `src/rulesrc/psi/visit.rs` fast dispatch plus expanded PSI/`psiUtil`, `ASTNode`, `VirtualFile`, `AnnotationUseSiteTarget`, `CallableId`/`ClassId`, and detekt 1.x `config(default) { transform }` support (PR #280), raising corpus acceptance from **170/325 (52.3%) → 194/325 (59.7%)** and cutting `unknown-member` refusals from 68 to 12.
- [ ] **Long-horizon:** Compiling `src/rulesrc/` Kotlin AST rules to a dedicated bytecode IR if interpreter latency ever becomes a bottleneck on large custom-rule packs.

### E2.6 Explicit per-rule maturity tiers & `v1.0` contract — **READY FOR `v1.0` CUT**

- [x] Audit-backed `maturity` (`stable` / `beta` / `unported`) exposed in `rules --json`, `rules --maturity`, and `explain`, aligned with [`docs/STABILITY.md`](STABILITY.md): non-heuristic `Origin::Greenlight` rules report `stable`, while typed upstream checks, heuristic own rules, and syntactic `lint` checks with tracked `gap-*` fixtures or `LintImpl*` checks report `beta`.
- [ ] **Remaining:** Tagging `v1.0.0` once ready to freeze the CLI/config compatibility contract (`docs/STABILITY.md`).

---

## 4. Explicit Non-Goals

- **No `.java` source parser or general Groovy evaluator.** Report skipped `.java`/Groovy files loudly in `--stats` and keep upstream Gradle `lint` authoritative for mixed-Java modules.
- **No network or Play SDK Index lookups in the offline `check` hot path.**
- **No embedded JVM / arbitrary third-party `lint.jar` execution inside Rust.**
