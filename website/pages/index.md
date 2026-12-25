---
title: greenlight
hide:
  - navigation
  - toc
---

<div class="hero" markdown>
<div markdown>

# One fast native binary for Kotlin and Android static analysis

<p class="lead">greenlight runs detekt's rules, Android lint's checks, all 43 rules of <code>mrmans0n/compose-rules</code>, ktlint 1.8.0 (check &amp; autofix), and 49 of its own Kotlin &amp; Compose performance checks in one zero-dependency Rust binary — with one shared baseline and zero JVM startup.</p>

```bash
curl -fsSL https://github.com/aglose/greenlight/releases/latest/download/install.sh | sh
greenlight init && greenlight check
```

[Quick start](quickstart.md){ .md-button .md-button--primary }
[Rules & compose-rules](rules-and-compose.md){ .md-button }
[Parity & benchmarks](benchmarks.md){ .md-button }

<p class="hero-release">Release <a href="https://github.com/aglose/greenlight/releases/tag/v@VERSION@">v@VERSION@</a> · <a href="https://github.com/aglose/greenlight/releases">Releases</a> · <a href="https://github.com/aglose/greenlight">GitHub</a></p>

</div>
</div>

<div class="stat-strip">
<div class="stat-card">
<div class="stat-value">1,169 rules</div>
<div class="stat-label">Native Rust rules</div>
<div class="stat-note">637 Android lint · 338 detekt · 43 compose-rules · 102 ktlint · 49 own</div>
</div>
<div class="stat-card">
<div class="stat-value">160–880 ms</div>
<div class="stat-label">Full cold repo scan</div>
<div class="stat-note">1,300–3,600 Kotlin files vs. 35+ s combined cold JVMs</div>
</div>
<div class="stat-card">
<div class="stat-value">100.00%</div>
<div class="stat-label">Oracle precision</div>
<div class="stat-note">0 over-reports across Thunderbird, Pocket Casts, Element X &amp; HomeSafe</div>
</div>
<div class="stat-card">
<div class="stat-value">0.00% churn</div>
<div class="stat-label">ktlint 1.8.0 autofix</div>
<div class="stat-note">0 files modified when chained with <code>ktlint -F</code> in either direction</div>
</div>
</div>

## Why greenlight

<div class="grid cards" markdown>

-   **Exact oracle fidelity, zero over-reports**

    Every ported rule is verified against the original tool's own output (`expected.xml` fixtures and real OSS apps) down to file, line, column, and message. Where a type cannot be proven, greenlight stays silent (`Unknown`-safe) rather than breaking pull requests.

    [Parity & benchmarks →](benchmarks.md)

-   **Full `mrmans0n/compose-rules` + Compose stability**

    All **43 / 43** detekt-flavour rules of `io.nlopez.compose.rules` (0.6.0–0.6.10) — including all 9 full-analysis (`RequiresAnalysisApi`) typed rules — plus 38+ AndroidX Compose `lint.jar` checks and 15 opt-in `compose-performance` rules powered by 12-phase Compose stability inference.

    [Rules & compose-rules →](rules-and-compose.md)

-   **Unified safe autofix (`greenlight fix --all`)**

    Format Kotlin with ktlint 1.8.0 (82/101 standard fixers, `0.00%` churn), apply 21 byte-exact Android lint safe quick fixes (`--lint`), and apply 18 safe rewrites from greenlight's own rules (`--greenlight`) in a single fast pass.

    [CLI reference →](cli-reference.md)

-   **Zero extra Gradle pass in CI**

    Syntax checks run with zero JVM or Gradle. For typed rules and library `lint.jar`s, piggyback `.greenlight/model` onto your existing Gradle compile task (`--print-init-script` + `--ingest`, Gradle Isolated Projects compatible) or cache a portable library bundle via `aglose/greenlight@v0`.

    [CI, model & baselines →](ci-and-model.md)

-   **Built for AI coding agents & IDEs**

    Ships a built-in stdio MCP server (`greenlight mcp`), compact token-efficient `--format agent` output with autofix tags, a built-in LSP 3.17 server (`greenlight lsp`), and an IntelliJ / Android Studio plugin.

    [AI agents & editors →](agents-and-editors.md)

-   **Bring your own custom rules**

    Run declarative YAML rule packs (syntax & typed), load Rust `cdylib` plugins, or execute your existing Kotlin detekt custom rules directly from source (`[detekt] rule-sources`) — and import any remaining jar reports into one shared baseline.

    [Custom rules & plugins →](custom-rules.md)

</div>

## Against running detekt, Android lint, and ktlint separately

| | greenlight `v@VERSION@` | detekt + Android lint + ktlint |
|---|---|---|
| **Runtime** | Single native Rust binary, 0 crate deps | 3 separate JVM/Gradle invocations |
| **Cold scan (1,301 `.kt` files)** | **160–200 ms**, ~50 MB RSS | 35+ s combined (`ktlint` 10 s + `detekt` 25 s), 1+ GB RSS |
| **Rule families** | detekt (338) + compose-rules (43) + lint (637) + ktlint (102) + own (49) | Separate plugins, configs, and tasks |
| **Baselines** | One shared baseline (`baseline --import` migrates all 3 formats) | 3 incompatible XML baseline formats |
| **Autofix** | `fix --all` (`ktlint` + 21 Android lint + 18 own rules) | Separate formatters & `--apply-suggestions` |
| **AI & Editor protocols** | Built-in `greenlight mcp` + `greenlight lsp` + `--format agent` | External wrappers / IDE-only inspections |
| **Config migration** | Reads existing `detekt.yml`, `lint.xml`, `.editorconfig`, and `build.gradle.kts` as is | Existing configs |

## Explore the docs

- Start in two minutes with the [Quick Start](quickstart.md) or [Installation](installation.md).
- Inspect every supported family — including all 43 `mrmans0n/compose-rules` checks — in [detekt, Lint, compose-rules & ktlint](rules-and-compose.md).
- Wire up fast PR gates, piggybacked `.greenlight/model`, and safe two-tier `--lint-handoff` in [CI, Model & Baselines](ci-and-model.md).
- Connect Claude Code, Cursor, Codex, T3 Code, Neovim, or Android Studio in [AI Agents & Editors](agents-and-editors.md).
