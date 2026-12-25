# Plan: Closing Parity Gaps and Exceeding Upstream (`ktlint` / `detekt` / Android `lint`)

Status: **proposed** (2026-12-24). Written against `origin/main` at `v0.6.2` (`5ac7819b`).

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

- [ ] **Generic receiver substitution** — resolves member calls on generic receivers (`T : CoroutineScope`) and generic `retain` keys; largest single driver of the 166 missed Compose runtime findings (`compose_retain` alone accounts for 59/308 misses).
- [ ] **Source `typealias` expansion for `@Composable` function types** — eliminates `in_composition` false negatives when lambdas are typed via project typealiases.
- [ ] **Cross-declaration constant propagation** — closes the `CompileTimeConstant` recall gap (`270/338` = 80%) and improves `WrongSdkInt` / `InlinedApi` constant folding.
- [ ] **Kotlin-library `Deprecation` lookup + broader `ThreadConstraint` scopes** — raises `Deprecation` (`209/275` = 76%) and `ThreadConstraint` (`228/281` = 81%, adding property/constructor/branch sites).

**Done when:** Compose runtime fixture recall rises from 90% to ≥97%, and `CompileTimeConstant`, `ThreadConstraint`, and `Deprecation` each exceed 92% with 0 over-reports.

### P1.2 Eliminate `.greenlight/model` friction and replace the union classpath

- [ ] **Piggybacked model export (zero extra Gradle invocation)** — ship an opt-in Gradle plugin / `--print-init-script` + `greenlight model --ingest` path that records module classpaths, manifests, and effective DSL options as a cheap side-effect of normal `./gradlew compileDebugKotlin` / `assembleDebug` builds, avoiding a second 3–8 minute Gradle configuration pass on large monorepos.
- [ ] **Gradle Isolated Projects compatibility** — remove cross-project configuration reads from `src/model/classpath.init.gradle` so `greenlight model` does not disable Isolated Projects.
- [ ] **Per-module / per-variant classpaths and source-set filtering** — scope type resolution per module/source set instead of a single project-wide union classpath, and honor active variant source sets (do not scan `src/release` when checking `debug`). Resolves cross-module symbol leaks and KMP `expect`/`actual` `Unknown` collapses.

**Done when:** CI pipelines that already compile Kotlin generate/refresh `.greenlight/model` with <10 s incremental overhead, and KMP + multi-variant fixtures resolve per-module without cross-target `Unknown` regressions.

### P1.3 Make Android `lint` recall verifiable and `--lint-handoff` safe by default

- [ ] **Automated public OSS parity & performance scorecard** — add a reproducible harness (run per release) measuring exact precision, recall, wall time, and peak RAM against `./gradlew lintDebug`, `detektMain`, and `ktlintCheck` across 3–5 public OSS Android repositories (e.g., Now in Android, Thunderbird Android, Pocket Casts, Element X) and publish the table in `docs/`.
- [ ] **Safe-by-default `--lint-handoff`** — change `greenlight rules --lint-handoff` to default to `--keep-typed` (or only disable checks in Gradle `lint` that meet a ≥99% proven recall threshold) so two-tier CI cannot silently drop findings that `greenlight` skips on `Unknown`.
- [ ] **Complete adversarial audits on remaining early lint batches** — work through the un-audited batches listed in `docs/KNOWN-GAPS.md` (`lint-kt-01..05`, `08`, `09`, `11..15`; `lint-xml-1..4`; `lint-gradle`; layout/drawable/library batches) and retire stale `lint 8.9`-only fixtures onto `lint 9.6`.

**Done when:** Every release publishes a held-out OSS lint/detekt/ktlint scorecard, `--lint-handoff` never drops findings on `Unknown` by default, and the "Reviews not done" list in `docs/KNOWN-GAPS.md` is empty.

### P1.4 Reach drop-in `ktlint` formatter parity and restore Windows releases

- [ ] **Fix `greenlight fix --include` scoping** — ensure `fix --include '**/src/**/*.kt'` never modifies `.kts` files outside the requested glob.
- [ ] **Close remaining wrapping divergences vs. `ktlint -F`** — systematically diff and fix the argument-list and call-chain wrapping discrepancies observed in stress testing (`48/1,139` changed `.kt` files = 4.2% under `ktlint_official` at 120 columns; `21/15,053` on an adopter monorepo) so teams can replace `ktlint -F` / Spotless cleanly without formatter churn.
- [ ] **Restore Windows x64/arm64 builds** — re-enable Windows CI and release artifacts (paused since `v0.3.0`) so mixed-OS teams are unblocked.

**Done when:** Held-out `ktlint_official` 120-column stress tests show <0.1% diff (excluding intentional `ktlint -F` syntax-corruption guards), `fix --include` honors globs strictly, and Windows binaries ship on every release.

### P1.5 Fix high-friction configuration & CLI footguns

- [ ] **`--no-types` / `type-resolution` consistency** — align `check --no-types` with `[detekt] type-resolution = "off"` (or warn loudly on mismatch) so users do not hit unexpected extra findings (e.g., 77 extra `LongParameterList` findings on HomeSafe).
- [ ] **`detekt 1.23.x` compatibility mode (`config-version = "1.23"`)** — map moved/renamed rule IDs and `1.23.x` defaults so production teams still on `detekt 1.x` can adopt `greenlight` without migrating to `detekt 2.0-alpha` first.
- [ ] **Loud coverage boundaries + zero doc drift** — report skipped `.java` file counts and active unported rules explicitly in `--stats`, and verify/generate doc inventory counts from `greenlight rules --json` in CI.

**Done when:** `greenlight check --no-types` matches plain `./gradlew detekt` with 0 extra findings, `detekt 1.23.x` configs load cleanly, and CI fails if doc rule counts drift from `greenlight rules --json`.

---

## 3. Part 2 — Exceed Upstream Parity (Make `greenlight` Strictly Better)

Closing parity makes `greenlight` a safe replacement; these six investments make it **objectively superior to running the upstream tools**, even on teams whose CI is already tolerable.

### E2.1 Built-in LSP (`greenlight lsp`) + thin Android Studio / IntelliJ plugin

- [ ] Add a `greenlight lsp` subcommand in the existing zero-dependency binary serving incremental file diagnostics (<70 ms turnaround) and LSP code actions backed by `greenlight fix`.
- [ ] Ship a minimal IntelliJ / Android Studio plugin that spawns `greenlight lsp` (no JVM linter plugins, no IDE freeze, unified squiggles + `Alt+Enter` quick-fixes for `ktlint`, `detekt`, `compose-rules`, `lint`, and `greenlight`'s own rules).

**Why this exceeds upstream:** Developers get sub-100 ms editor feedback across all four rule families with one consistent config and baseline, without running three heavy JVM inspection engines inside the IDE.

### E2.2 Unified sub-second auto-fixer (`greenlight fix`)

- [ ] Port the remaining **~26 upstream Android `lint` `autoFix()` detectors** into `src/lintfix.rs` (currently 1 of ~27: `DisableBaselineAlignment`), alongside `ktlint` formatting and `greenlight`'s own fixes.

**Why this exceeds upstream:** One sub-second command (`greenlight fix`) formats Kotlin, applies Android `lint` auto-fixes, and fixes Compose/collection performance issues simultaneously — something `ktlint`, `detekt`, and `./gradlew lint --apply-suggestions` cannot do together.

### E2.3 Expand `Origin::Greenlight` rules with safe autofixes

- [ ] Grow the 42 opt-in rules (`compose-performance`, `leaks`, `collections`, `algorithms`) around high-signal Android/Kotlin pain points upstream tools are slow to cover: Compose stability & recomposition traps, coroutine structured-concurrency leaks, unnecessary allocations in hot paths, and common LLM-generated Kotlin anti-patterns.
- [ ] Require every new rule to ship with either a safe `--greenlight` autofix or a structured machine-applicable patch.

**Why this exceeds upstream:** Gives teams a compelling reason to run `greenlight` *even if* their upstream CI is already fast.

### E2.4 First-class AI coding-agent workflow (`--format agent` / `greenlight mcp`)

- [ ] Add a token-efficient `--format agent` output (and optional `greenlight mcp` mode) emitting compact, deduplicated diagnostics with line context, remediation instructions, and exact fix applicability in <200 ms.

**Why this exceeds upstream:** Coding agents run edit-verify loops 20–50× per task. A 25–50 s Gradle/JVM check breaks agent iteration; a 150 ms zero-dep check lets agents self-correct style, detekt, compose, and lint violations on every edit.

### E2.5 Zero-JVM custom rules that are fast and easy to write

- [ ] **Typed declarative YAML rules** — extend `greenlight/rules.yml` with simple typed predicates (e.g., forbidden call on receiver subtype, required annotation on subclasses, forbidden import/property type) so ~80% of real-world custom detekt/lint rules take 5 lines of YAML instead of Kotlin or Rust.
- [ ] **Compile/optimize `src/rulesrc/`** — replace slow AST interpretation (measured at ~78 s on 38 rules / 1,273 files) with a compiled bytecode/dispatch IR and expand accepted detekt rule coverage beyond the current 52% corpus acceptance rate.

**Why this exceeds upstream:** Teams write and execute custom org rules in milliseconds without maintaining custom Gradle plugin JARs or fighting K2/UAST API churn on every AGP/detekt upgrade.

### E2.6 Explicit per-rule maturity tiers & a `v1.0` contract for the proven core

- [ ] Expose `maturity` (`stable` / `beta`) per rule in `greenlight rules --json` and `greenlight explain` based on oracle parity and adversarial review status.
- [ ] Cut a **`v1.0`** stability contract for the proven core (`ktlint`, untyped `detekt`, `compose-rules`, `greenlight.toml`, baseline format, JSON/SARIF output) while keeping Android `lint` and typed rules clearly labeled as recall climbs.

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
