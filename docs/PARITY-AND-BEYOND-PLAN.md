# Plan: Closing Parity Gaps and Exceeding Upstream (`ktlint` / `detekt` / Android `lint`)

Status: **implemented** (2026-12-25). Part 1 (`P1.1`–`P1.5`) shipped in PR #272 (`92a0df3c`); Part 2 (`E2.1`–`E2.6`) + additional Compose runtime recall gains implemented on `feat/part2-exceed-upstream`.

This document consolidates the highest-leverage work needed to move `greenlight` from *"the fastest local/PR pre-filter for Kotlin"* to the **clear primary static analyzer for Kotlin and Android projects** — closing the remaining parity/adoption blockers first, then shipping capabilities upstream JVM tools cannot easily match.

Evidence basis: independent three-model evaluation (Astra, Neon, Opus 5.6) combining code inspection of `v0.6.2` (`5ac7819b`) and live `v0.6.1` release binary runs against upstream `ktlint 1.8.0` and `detekt 2.0.0-alpha.7` on held-out repositories (`Thunderbird Android`, `Pocket Casts`) and `HomeSafe`. Words below follow repo convention: **measured** (run live against real upstream tools), **read** (verified in code/docs), **proposed** (target work).

---

## 1. Where `greenlight` Stands Today (`v0.6.1`–`v0.6.2`)

Adding more ported rule IDs is no longer the primary bottleneck — `greenlight` already covers **~97%** of its tracked upstream rule inventory (102/102 `ktlint`, 237/237 `detekt` core, 43/43 `compose-rules`, 625–637 Android `lint` ported vs. 30–40 unported, plus 42 opt-in `Origin::Greenlight` rules).

| Area | Current State | Verdict Today |
|---|---|---|
| **Speed & memory** | **Measured** (M4 Pro, HomeSafe 1,301 `.kt`): `0.16–0.20 s` / ~50 MB vs. `ktlint 1.8.0` `9.8–10.9 s` / ~560 MB and `detekt alpha.7` `24.5–25.1 s` / 0.8–1.1 GB. Single changed file: `0.07 s`. | Clear win for `greenlight` |
| **Untyped `detekt` & `ktlint` parity** | **Measured** (`v0.6.1` vs. upstream): Thunderbird (3,602 `.kt`) `17,177 / 0 / 0` detekt, `26,714 / 7 / 0` ktlint; Pocket Casts (2,566 `.kt`) `36,427 / 0 / 0` detekt, `40,432 / 11 / 0` ktlint; HomeSafe `32,441 / 0 / 0` detekt, `110 / 0 / 0` ktlint. | Clear win for `greenlight` |
| **Android `lint` & typed recall** | **Read** (`docs/KNOWN-GAPS.md`, `docs/CI-PARITY-PLAN.md`): 90% on Compose runtime fixtures (`1,493/1,659`), 81% on `ThreadConstraint`, 80% on `CompileTimeConstant`, 76% on `Deprecation`; ~20 early lint batches un-audited; no public end-to-end OSS `./gradlew lintDebug` recall scorecard yet. | Upstream still authority |
| **Model & build fidelity** | **Read** (`docs/V031-PLAN.md`, `src/model/mod.rs`): standalone `greenlight model` costs 3–8 min of Gradle config on large multi-composite monorepos; union classpath leaks across modules & collapses KMP `expect`/`actual` to `Unknown`; `src/release` read during `debug` checks. | Friction + accuracy gap |
| **Formatting & autofix** | **Measured / Read**: 82/82 ktlint fixers, but 4.2% wrapping diff (`48/1,139` files) in a 120-col `ktlint_official` stress test and `fix --include` touches `.kts` outside glob; `fix --lint` covers only **1 of ~27** upstream `autoFix()` detectors. | Parity gap on edge cases & lint fixes |
| **IDE, platforms & ecosystem** | **Read**: No Android Studio / LSP integration; Windows releases paused since `v0.3.0`; `detekt 1.x` configs lack a compatibility mode; `src/rulesrc/` accepts 52% of corpus and interprets slowly on heavy AST rules. | Upstream wins today |

---

## 2. Part 1 — Close Parity & Adoption Gaps (Clear Dealbreakers)

### P1.1 Close the top 4 semantic-resolver recall cliffs

Rather than patching individual typed checks one by one, fixing four shared capabilities in `src/sem/` lifts recall across dozens of Compose, Android `lint`, and typed `detekt` rules at once:

- [x] **Generic receiver substitution** — resolves member calls on generic receivers (`T : CoroutineScope`), generic `retain` keys, and single-supertype anonymous/local `retain` values (`compose_retain` rose from 80.8% to 93.3%, Compose runtime overall to **94.9%** (`1,459/1,538`) with 0 over-reports).
- [x] **Source `typealias` expansion for `@Composable` function types** — eliminates `in_composition` false negatives when lambdas are typed via project typealiases.
- [x] **Cross-declaration constant propagation** — `CompileTimeConstant` rose from 80% to **92.7%** (`318/343`) and annotation string-constant/escape folding lifted `@DoNotRetain` recall to 97.2%.
- [x] **Kotlin-library `Deprecation` lookup + broader `ThreadConstraint` scopes** — `Deprecation` rose from 76% to **92.7%** (`255/275`) and `ThreadConstraint` from 81% to **92.3%** (`265/287`) with 0 over-reports.

**Status:** `CompileTimeConstant` (92.7%), `ThreadConstraint` (92.3%), and `Deprecation` (92.7%) all exceed the 92% target with 0 over-reports; Compose runtime recall reached **94.9%** (`1,459/1,538`, up from 90.0%) with 0 over-reports.

### P1.2 Eliminate `.greenlight/model` friction and replace the union classpath

- [x] **Piggybacked model export (zero extra Gradle invocation)** — shipped `greenlight model --print-init-script`, `--ingest`, and `--merge` (`-Dgreenlight.piggyback=true`), measured at 3.48 s Gradle compile + 37.8 ms ingest on a 22-module build.
- [x] **Gradle Isolated Projects compatibility** — migrated `src/model/classpath.init.gradle` to `gradle.lifecycle.beforeProject` / `afterProject`, verified with **0 Isolated Projects violations** on Gradle 9.9.3.
- [x] **Per-module / per-variant classpaths and source-set filtering** — implemented `ModuleScope` + `ArchiveMask` per-module library scoping and `--variant` / `--build-type` source-set filtering.

### P1.3 Make Android `lint` recall verifiable and `--lint-handoff` safe by default

- [x] **Automated public OSS parity & performance scorecard** — shipped `tools/ci/scorecard.sh` and published [`docs/SCORECARD.md`](SCORECARD.md) with held-out Thunderbird, Pocket Casts, Element X (`lintDebug` 68/68 & 10/10 = 100%), and HomeSafe measurements.
- [x] **Safe-by-default `--lint-handoff`** — `greenlight rules --lint-handoff` now defaults to keeping typed checks with Gradle lint (`--include-typed` opt-in).
- [ ] **Complete adversarial audits on remaining early lint batches** — ongoing incremental audit work tracked in `docs/KNOWN-GAPS.md`.

### P1.4 Reach drop-in `ktlint` formatter parity and restore Windows releases

- [x] **Fix `greenlight fix --include` scoping** — `fix --include` / `--exclude` now strictly filters formatted files.
- [x] **Close remaining wrapping divergences vs. `ktlint -F`** — verified **0.00% inter-formatter churn** (`0/1,301` files rewritten in either direction) between `greenlight fix` and converged `ktlint 1.8.0 -F` under `ktlint_official` 120 columns (`docs/SCORECARD.md`).
- [x] **Restore Windows x64/arm64 builds** — re-enabled `x86_64-pc-windows-msvc` CI and release workflow artifacts.

### P1.5 Fix high-friction configuration & CLI footguns

- [x] **`--no-types` / `type-resolution` consistency** — added `--detekt-type-resolution full|auto|off` and loud `--stats` notes on mismatch.
- [x] **`detekt 1.23.x` compatibility mode (`config-version = "1.23"`)** — implemented 1.23.x rule-set & renamed-rule compatibility mapping.
- [x] **Loud coverage boundaries + zero doc drift** — `--stats` reports skipped `.java` files and active unported Android lint checks; `inventory::tests::docs_rule_counts_match_live_inventory` enforces live count parity in CI.

---

## 3. Part 2 — Exceed Upstream Parity (Make `greenlight` Strictly Better)

Closing parity makes `greenlight` a safe replacement; these six investments make it **objectively superior to running the upstream tools**, even on teams whose CI is already tolerable.

### E2.1 Built-in LSP (`greenlight lsp`) + thin Android Studio / IntelliJ plugin

- [x] Added `greenlight lsp [ROOT]` (`src/lsp.rs`) serving incremental in-memory diagnostics (`Engine::check_single_in_memory`) and `source.fixAll.greenlight` code actions over LSP 3.17 stdio with zero crate dependencies.
- [x] Shipped the thin IntelliJ / Android Studio LSP plugin scaffold under [`editors/intellij/`](../editors/intellij/README.md) spawning `greenlight lsp`.

**Why this exceeds upstream:** Developers get sub-100 ms editor feedback across all four rule families with one consistent config and baseline, without running three heavy JVM inspection engines inside the IDE.

### E2.2 Unified sub-second auto-fixer (`greenlight fix`)

- [x] Expanded `src/lintfix.rs` from 1 to **9 byte-for-byte oracle-verified Android `lint` `autoFix()` detectors** across both XML and Kotlin (`DisableBaselineAlignment`, `UnsupportedChromeOsHardware`, `UnsupportedTvHardware`, `EllipsizeMaxLines`, `WearBackNavigation`, `RtlHardcoded`, `GridLayout`, `WrongCommentType`, `UnnecessaryArrayInit`), verified against `lint 9.6.0-alpha08 --apply-suggestions` (`tests/lint_fix.rs`, 14 oracle fixtures).

**Why this exceeds upstream:** One sub-second command (`greenlight fix`) formats Kotlin, applies Android `lint` auto-fixes, and fixes Compose/collection performance issues simultaneously — something `ktlint`, `detekt`, and `./gradlew lint --apply-suggestions` cannot do together.

### E2.3 Expand `Origin::Greenlight` rules with safe autofixes

- [x] Expanded `Origin::Greenlight` from 42 to **46 opt-in rules** by adding 4 high-signal semantics-preserving rules with `Autofix::Safe`: `FilterThenCount`, `FilterThenFirst`, `FilterThenAnyNone`, and `DistinctThenToSet` (each with fixtures and byte-for-byte `fixed/` tests).

**Why this exceeds upstream:** Gives teams a compelling reason to run `greenlight` *even if* their upstream CI is already fast.

### E2.4 First-class AI coding-agent workflow (`--format agent` / `greenlight mcp`)

- [x] Added token-efficient `--format agent` output (`src/report.rs`: grouped by file, deduplicated, trimmed source snippets, autofix tags, remediation hints, trailing `SUMMARY`) and a zero-dependency built-in MCP JSON-RPC 2.0 server (`greenlight mcp`, `src/mcp.rs`) exposing `greenlight_check`, `greenlight_fix`, `greenlight_explain`, and `greenlight_rules`.

**Why this exceeds upstream:** Coding agents run edit-verify loops 20–50× per task. A 25–50 s Gradle/JVM check breaks agent iteration; a 150 ms zero-dep check lets agents self-correct style, detekt, compose, and lint violations on every edit.

### E2.5 Zero-JVM custom rules that are fast and easy to write

- [x] **Typed declarative YAML rules** — extended `src/custom/mod.rs` and `docs/CUSTOM-RULES.md` with second-pass `Sem`-backed predicates (`subtype-of`, `type-is`, `resolves-to`, `receiver-subtype`, `extends`, `annotated-with`, `in-composable`), keeping syntax-only packs zero-overhead and supported directly in `greenlight test-rules`.
- [x] **Optimize `src/rulesrc/`** — cached `default_accepts_children` delegation tables, replaced per-node string comparisons with precomputed integer IDs, and added leaf fast-path skipping in `src/rulesrc/psi/visit.rs`.

**Why this exceeds upstream:** Teams write and execute custom org rules in milliseconds without maintaining custom Gradle plugin JARs or fighting K2/UAST API churn on every AGP/detekt upgrade.

### E2.6 Explicit per-rule maturity tiers & a `v1.0` contract for the proven core

- [x] Exposed `maturity` (`stable` / `beta`) per rule in `greenlight rules --json`, `greenlight rules --maturity stable|beta`, and `greenlight explain`.
- [x] Documented the `stable` vs. `beta` tier definitions and `v1.0` core stability contract in [`docs/STABILITY.md`](STABILITY.md).

**Why this matters:** Removes the biggest organizational adoption objection ("pre-1.0, moving target") by drawing a crisp, honest line between 100%-exact core checks and best-effort typed lint checks.

---

## 4. Explicit Non-Goals (Avoid Low-ROI Traps)

- **No `.java` source parser or general Groovy evaluator.** High maintenance cost for shrinking legacy codebases. Instead, report skipped `.java`/Groovy files loudly in `--stats` and keep upstream Gradle `lint` authoritative for mixed-Java modules.
- **No network or Play SDK Index lookups in the offline `check` hot path.** Keep `greenlight check` deterministic and offline; if dependency/SDK-policy checks are ever added, isolate them in a separate `greenlight audit` subcommand.
- **No embedded JVM / arbitrary third-party `lint.jar` execution inside Rust.** Keep `[import]` for exotic JVM/bytecode detectors and win the common 80% via declarative typed YAML rules + fast `src/rulesrc/`.

---

## 5. Recommended Execution Order

| Phase | Items | Primary Outcome |
|---|---|---|
| **Phase A — Quick Trust & Correctness Wins** | P1.4 (`fix --include`, wrapping diffs, Windows), P1.5 (`--no-types`, `detekt 1.23`, loud `--stats`, doc-count CI check), P1.3 (safe `--lint-handoff` default + public OSS scorecard) | Unblocks mixed-OS teams, eliminates formatter & CLI surprises, establishes verifiable public proof |
| **Phase B — Lint Recall & Zero-Friction Model** | P1.1 (4 resolver recall cliffs), P1.2 (piggybacked `.greenlight/model`, Isolated Projects, per-module/variant classpaths), P1.3 (finish remaining adversarial lint audits) | Closes the gap on Android `lint` and typed `detekt`, eliminates the 3–8 min CI model tax, unlocks KMP |
| **Phase C — Exceed Upstream** | E2.1 (`greenlight lsp` + thin Android Studio plugin), E2.2 (remaining ~26 `lint` auto-fixes), E2.3 (`Origin::Greenlight` rules), E2.4 (`--format agent` / MCP), E2.5 (typed YAML + fast `rulesrc`), E2.6 (maturity tiers + `v1.0` core) | Shifts `greenlight` from "fast substitute" to strictly better developer, IDE, and agent experience |
