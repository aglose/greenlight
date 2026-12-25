# Plan: Closing Parity Gaps and Exceeding Upstream (`ktlint` / `detekt` / Android `lint`)

Status: **Substantially implemented; remaining multi-session items tracked honestly below** (updated 2026-12-25 after independent Opus 5.6 + Neon completeness audit and closeout pass). Part 1 (`P1.1`–`P1.5`) shipped in PR #272 (`92a0df3c`); Part 2 (`E2.1`–`E2.6`) shipped in PR #273 (`7bdebe4e`) + Windows/macOS fixes in PR #274 (`a5f45c5b`) + agent/CI docs in PR #275 (`d3fcbd79`); audit closeout fixes landed on `pr271-closeout`.

This document consolidates the highest-leverage work needed to move `greenlight` from *"the fastest local/PR pre-filter for Kotlin"* to the **clear primary static analyzer for Kotlin and Android projects** — closing the remaining parity/adoption blockers first, then shipping capabilities upstream JVM tools cannot easily match.

Evidence basis: independent three-model evaluation (Astra, Neon, Opus 5.6) plus an independent two-model completeness audit (Opus 5.6, Neon) against live builds, held-out repositories (`Thunderbird Android`, `Pocket Casts`), `HomeSafe`, and all 549 `lint_types` oracle fixtures. Words below follow repo convention: **measured** (run live against real upstream tools), **read** (verified in code/docs), **remaining** (open multi-session work).

---

## 1. Where `greenlight` Stands Today

`greenlight` ports **1,068 rules** (637 Android `lint`, 280 `detekt` + `compose-rules`, 102 `ktlint`, and 49 opt-in `Origin::Greenlight` rules, including 18 with `Autofix::Safe` across all four sets).

| Area | Current State | Verdict |
|---|---|---|
| **Speed & memory** | **Measured** (M4 Pro, HomeSafe 1,301 `.kt`): `0.16–0.20 s` / ~50 MB vs. `ktlint 1.8.0` `9.8–10.9 s` / ~560 MB and `detekt alpha.7` `24.5–25.1 s` / 0.8–1.1 GB. Single changed file: `0.05–0.07 s`. | Clear win for `greenlight` |
| **Untyped `detekt` & `ktlint` parity** | **Measured** vs. upstream: Thunderbird (3,602 `.kt`) `17,177 / 0 / 0` detekt, `26,714 / 7 / 0` ktlint; Pocket Casts (2,566 `.kt`) `36,427 / 0 / 0` detekt, `40,432 / 11 / 0` ktlint; HomeSafe `32,441 / 0 / 0` detekt, `110 / 0 / 0` ktlint. | Clear win for `greenlight` |
| **Android `lint` & typed recall** | **Measured** on oracle fixtures (0 over-reports across all 549 `lint_types` fixtures): **97.03%** (`1,729/1,782`, 53 missed) across all 9 Compose runtime modules, **92.8%** (`323/348`) on `CompileTimeConstant`, **92.5%** (`271/293`) on `ThreadConstraint`, **92.7%** (`255/275`) on `Deprecation`. Remaining gaps: ~20 early syntactic lint batches not yet adversarially audited; broader external OSS `lintDebug` scorecard still pending. | Strong PR gate; periodic full Gradle `lint` still recommended |
| **Model & build fidelity** | Piggybacked model export (`-Dgreenlight.piggyback=true`), Isolated Projects support (`gradle.lifecycle`), per-module `ModuleScope` + `ArchiveMask`, default `debug` scoping excluding `src/release` lint findings, and KMP `expect`/`actual` source-set resolution all shipped & tested. | Major friction removed |
| **Formatting & autofix** | Single-command `greenlight fix --all` (lint + greenlight + ktlint); 11 byte-for-byte oracle-verified Android lint `autoFix()` detectors; 18 `Autofix::Safe` own rules across all 4 sets; `0.00%` converged inter-formatter churn vs. `ktlint 1.8.0 -F` (note: `48/1,301` = 3.7% one-shot formatting wrapping diffs remain vs. `ktlint -F`). | Strong unified fixer; one-shot wrapping parity open |
| **IDE, platforms & ecosystem** | Built-in `greenlight lsp` (single-file diagnostics without project-wide false positives, baseline & ktlint config support, hover, per-diagnostic `quickfix` + `source.fixAll.greenlight`, UTF-8/Windows URIs), Community/Android Studio `ExternalAnnotator` plugin scaffold under `editors/intellij/`, Windows x64 CI & releases restored, `detekt 1.23.x` inclusive threshold compatibility, `--format agent` & `greenlight mcp`. | Strong DX; native Windows arm64 & compiled `rulesrc` IR open |

---

## 2. Part 1 — Close Parity & Adoption Gaps

### P1.1 Close the top 4 semantic-resolver recall cliffs — **COMPLETE**

- [x] **Compose runtime recall ≥97%** — **97.03%** (`1,729/1,782`, misses cut from 106 to 53; 7 fixture suites at exact 100%, 0 over-reports across all 549 `lint_types` fixtures). Covers generic receivers, `super`/`super<T>` members, `Ty::Param` bounds, local/anonymous objects & classes, delegated `Unit` properties, `kotlin.Unit`, lambda/cast expected types, and annotation string escapes.
- [x] **Source `typealias` expansion for `@Composable` function types** — complete.
- [x] **Cross-declaration constant propagation** — `CompileTimeConstant` **92.8%** (`323/348`, >92% target).
- [x] **Kotlin-library `Deprecation` lookup + broader `ThreadConstraint` scopes** — `Deprecation` **92.7%** (`255/275`, >92% target), `ThreadConstraint` **92.5%** (`271/293`, >92% target), 0 over-reports.

### P1.2 Eliminate `.greenlight/model` friction and replace the union classpath — **PARTIAL (core complete)**

- [x] **Piggybacked model export** — `greenlight model --print-init-script`, `--ingest`, `--merge` (`-Dgreenlight.piggyback=true`), verified on real Gradle builds.
- [x] **Gradle Isolated Projects compatibility** — `gradle.lifecycle` hooks in `classpath.init.gradle` (0 IP violations on Gradle 9.9.3; standalone `greenlight model --isolated-projects` supported).
- [x] **Per-module / per-variant classpaths, default `src/release` lint exclusion, and KMP `expect`/`actual` resolution** — `ModuleScope` + `ArchiveMask`, default debug-variant lint scoping, `--variant` / `--build-type` warning without a model, KMP `commonMain`+platform `expect`/`actual` resolution, and unit/integration tests for both KMP and multi-variant scoping.
- [ ] **Remaining:** End-to-end Android Gradle build overhead measurement on a large multi-module Android app, and making `--isolated-projects` default on standalone `greenlight model` after broad AGP validation.

### P1.3 Make Android `lint` recall verifiable and `--lint-handoff` safe by default — **PARTIAL**

- [x] **Fail-closed parity scorecard runner** — `tools/ci/scorecard.sh` (fails non-zero on missing reports or fatal parity errors) + [`docs/SCORECARD.md`](SCORECARD.md).
- [x] **Safe-by-default `--lint-handoff`** — keeps typed checks with Gradle lint by default (`--include-typed` opt-in).
- [ ] **Remaining:** Running `scorecard.sh` on pinned commits with real `./gradlew lintDebug` reports across 3–5 external Android OSS apps per release, and completing adversarial audits on the ~20 early lint batches listed in `docs/KNOWN-GAPS.md`.

### P1.4 Reach drop-in `ktlint` formatter parity and restore Windows releases — **PARTIAL**

- [x] **Fix `greenlight fix --include` scoping** — strictly filters formatted files (never touches `.kts` outside glob).
- [x] **Restore Windows x64 builds & CI** — `x86_64-pc-windows-msvc` CI and release archives green and verified on `windows-latest`.
- [x] **Converged inter-formatter stability** — `0.00%` (`0/1,301`) files rewritten when running `greenlight fix` and `ktlint 1.8.0 -F` after convergence.
- [ ] **Remaining:** One-shot wrapping divergence vs. `ktlint 1.8.0 -F` (`48/1,301` = 3.7% on unformatted 120-col `ktlint_official` stress test); native `aarch64-pc-windows-msvc` runner build.

### P1.5 Fix high-friction configuration & CLI footguns — **COMPLETE**

- [x] **`--no-types` / `type-resolution` consistency** — `--no-types` now defaults `detekt_type_resolution` to `off` (matching plain `./gradlew detekt`) unless explicitly overridden; explicit mismatch warns even without `--stats`.
- [x] **`detekt 1.23.x` compatibility mode (`config-version = "1.23"`)** — rule sets, renamed rules/options, **and** inclusive `>= threshold` → `> allowed…` (`delta = -1`) semantics verified against `detekt-cli-1.23.8-all.jar`.
- [x] **Loud coverage boundaries & doc drift checks** — `--stats` reports skipped `.java` files and active unported lint checks; `KNOWN-GAPS.md` updated; live rule-count CI tests enforced.

---

## 3. Part 2 — Exceed Upstream Parity

### E2.1 Built-in LSP (`greenlight lsp`) + Android Studio / IntelliJ plugin — **PARTIAL (LSP complete, plugin scaffold)**

- [x] **`greenlight lsp [ROOT]` (`src/lsp.rs`)** — single-file in-memory diagnostics (skipping cross-file project checks so `UnusedResources` never false-positives), honors `greenlight.toml` baseline and `[ktlint] enabled`, UTF-8 and Windows `file:///C:/` URI decoding, `textDocument/hover`, per-diagnostic `quickfix` actions, and unified `source.fixAll.greenlight` (lint + greenlight + ktlint).
- [x] **Community & Android Studio-compatible plugin scaffold (`editors/intellij/`)** — switched to `intellijIdeaCommunity("2024.3")` and `ExternalAnnotator` (no `com.intellij.modules.ultimate` lock-out), with quick-fix intention calling `greenlight fix --all`.
- [ ] **Remaining:** Publishing the IntelliJ plugin to JetBrains Marketplace with a CI build & Android Studio verification.

### E2.2 Unified sub-second auto-fixer (`greenlight fix`) — **PARTIAL (11/27 detectors, unified CLI complete)**

- [x] **Single-command unified `greenlight fix --all`** (and combinable `--lint --greenlight`) running Android lint fixes, greenlight own-rule fixes, and ktlint formatting in one pass.
- [x] **11 byte-for-byte oracle-verified Android lint `autoFix()` detectors** (`DisableBaselineAlignment`, `UnsupportedChromeOsHardware`, `UnsupportedTvHardware`, `EllipsizeMaxLines`, `WearBackNavigation`, `RtlHardcoded`, `GridLayout`, `WrongCommentType`, `UnnecessaryArrayInit`, `AppLinkWarning`, `UnusedQuantity`) verified against `lint 9.6.0-alpha08 --apply-suggestions` (`tests/lint_fix.rs`).
- [ ] **Remaining:** Porting the remaining feasible detectors from the 27 `autoFix()` classes in `tools.lint-checks.jar`.

### E2.3 Expand `Origin::Greenlight` rules with safe autofixes — **COMPLETE**

- [x] Expanded `Origin::Greenlight` from 42 to **49 opt-in rules** (**18 with `Autofix::Safe`** across all 4 sets, including Compose `RedundantRememberUnitKey`, leaks `TryFinallyCloseToUse`, LLM/collections `MapNotNullIdentity`, plus `FilterThenCount`, `FilterThenFirst`, `FilterThenAnyNone`, `DistinctThenToSet`), with a CI test asserting every own-rule set includes at least one `Autofix::Safe` rule.

### E2.4 First-class AI coding-agent workflow (`--format agent` / `greenlight mcp`) — **COMPLETE**

- [x] Token-efficient `--format agent` output (accurate `autofix:ktlint` only for rules with a fixer, plus `autofix:lint` and `autofix:greenlight`, remediation hints, trimmed snippets, `SUMMARY`).
- [x] Zero-dependency built-in MCP server (`greenlight mcp`) exposing `greenlight_check`, `greenlight_fix` (including `all: true`), `greenlight_explain`, and `greenlight_rules` with full stderr error capture.
- [x] Drop-in agent & CI setup recipes published in [`docs/AGENTS-AND-CI.md`](AGENTS-AND-CI.md).

### E2.5 Zero-JVM custom rules that are fast and easy to write — **PARTIAL**

- [x] **Typed declarative YAML rules** (`subtype-of`, `type-is`, `resolves-to`, `receiver-subtype`, `extends`, `annotated-with`, `in-composable`) in `src/custom/mod.rs` and `greenlight test-rules`.
- [x] **Fast PSI dispatch in `src/rulesrc/psi/visit.rs`** (cached delegation tables, integer node IDs, leaf fast-path).
- [ ] **Remaining:** Compiling `src/rulesrc/` Kotlin AST rules to a bytecode IR and expanding corpus acceptance beyond 52.3% (170/325).

### E2.6 Explicit per-rule maturity tiers & `v1.0` contract — **PARTIAL (maturity & contract complete; pre-1.0 version)**

- [x] Audit-backed `maturity` (`stable` / `beta` / `unported`) exposed in `rules --json`, `rules --maturity`, and `explain`, aligned with [`docs/STABILITY.md`](STABILITY.md): non-heuristic `Origin::Greenlight` rules report `stable`, while typed upstream checks, heuristic own rules, and syntactic `lint` checks with tracked `gap-*` fixtures or `LintImpl*` checks report `beta`.
- [ ] **Remaining:** Cutting `v1.0.0` once remaining external scorecard verification and plugin CI packaging are complete.

---

## 4. Explicit Non-Goals

- **No `.java` source parser or general Groovy evaluator.** Report skipped `.java`/Groovy files loudly in `--stats` and keep upstream Gradle `lint` authoritative for mixed-Java modules.
- **No network or Play SDK Index lookups in the offline `check` hot path.**
- **No embedded JVM / arbitrary third-party `lint.jar` execution inside Rust.**
