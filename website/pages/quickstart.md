---
title: Quick Start
---

<div class="page-hero" markdown>

# Quick Start

<p class="lead">Start in one Android repository with your existing <code>detekt.yml</code>, <code>lint.xml</code>, <code>.editorconfig</code>, and baselines. Use local checks while you edit and compare results with your existing CI jobs before retiring any checks.</p>

<div class="pills">
<span class="pill">Reads existing configs</span>
<span class="pill">Imports existing baselines</span>
<span class="pill">Zero build-file edits</span>
</div>

</div>

## 1. Install greenlight

=== "macOS / Linux"

    ```bash
    curl -fsSL https://github.com/aglose/greenlight/releases/latest/download/install.sh | sh
    ```

=== "Homebrew (macOS)"

    ```bash
    brew tap aglose/tap && brew trust aglose/tap && brew install --cask greenlight
    ```

=== "Windows (x64 & native Arm64)"

    ```powershell
    irm https://github.com/aglose/greenlight/releases/latest/download/install.ps1 | iex
    ```

=== "Cargo"

    ```bash
    cargo binstall --git https://github.com/aglose/greenlight greenlight
    # or build from source (Rust 1.88+):
    cargo install --git https://github.com/aglose/greenlight
    ```

See [Installation](installation.md) for pinned release URLs, musl static builds, and SHA-256 provenance verification.

## 2. Generate `greenlight.toml`

Run `greenlight init` at the root of your repository:

```bash
greenlight init
```

`init` inspects your Gradle scripts, version catalogs, `detekt.yml`, `lint.xml`, `.editorconfig`, and manifests to generate a commented starter `greenlight.toml` (without overwriting an existing one; pass `--force` to regenerate). It automatically detects:

- Your `detekt.yml`, detekt release (`2.0.0-alpha.7`, `2.0.0-alpha.5`, or `1.23`), `buildUponDefaultConfig`, and `compose-rules-version`
- Whether your build runs detekt with type resolution (`type-resolution = "off"` vs `"full"`)
- Your `lint.xml`, `minSdk`, and per-module convention plugin options (`[[lint.modules]]`)
- Whether ktlint is enabled (`[ktlint] enabled = true`) and its exclusions
- Any existing detekt, lint, or ktlint baselines — printing the exact `baseline --import` command

## 3. Take over existing baselines (optional)

If your repo already has detekt, Android lint, or ktlint baselines, import them into one shared `greenlight-baseline.txt` so adopting greenlight produces zero new noise:

```bash
greenlight baseline --import '**/*baseline.xml'
```

Entries for rules that are not enabled or require a deeper pass are preserved in a `#pending` section — nothing is lost.

## 4. Run your first check

```bash
# Check the whole repository (exit 0 clean, 1 new error, 2 config/I/O error)
greenlight check

# Check only files changed on your branch
greenlight check --changed-since origin/main

# Syntax-only fast pass (no type rules, no libraries read)
greenlight check --no-types --stats
```

For feedback after every Kotlin edit, use the [focused agent setup](agents-and-editors.md#after-edit).
Project-wide rules can still read other files when you pass a single path. Keep the full
configuration for [CI](ci-and-model.md).

## 5. Enable typed rules & library `lint.jar`s (optional)

For rules that resolve library types (including the 9 typed `compose-rules` checks, typed detekt/lint checks, greenlight's own rules, and module-scoped AndroidX/Compose `lint.jar` checks), generate `.greenlight/model` once:

```bash
greenlight model
greenlight check --require-model --stats
```

Subsequent `greenlight check` runs read `.greenlight/model` directly with zero Gradle or JVM startup. Refresh only changed modules with `greenlight model --only-stale`, or piggyback model export onto your existing CI compile job with zero extra Gradle pass (see [CI, Model & Baselines](ci-and-model.md)).

## 6. Auto-fix formatting, lint, and own-rule findings

```bash
# Preview what ktlint's fixers would change
greenlight fix --dry-run

# Apply ktlint formatting, 21 Android lint safe quick fixes, and 18 own-rule safe fixes in one pass
greenlight fix --all --changed-since origin/main
```

## 7. Wire up pre-commit & GitHub Actions

=== "GitHub Actions"

    ```yaml
    steps:
      - uses: actions/checkout@v4
      - uses: aglose/greenlight@v0    # runs newest v0.x; pin @v@VERSION@ to freeze
    ```

=== "pre-commit"

    ```yaml
    # .pre-commit-config.yaml
    repos:
      - repo: https://github.com/aglose/greenlight
        rev: v@VERSION@
        hooks:
          - id: greenlight-check
          - id: greenlight-fix
    ```

=== "Claude Code / MCP"

    ```bash
    claude mcp add greenlight -- greenlight mcp
    ```
