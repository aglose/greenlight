---
title: Custom Rules & Plugins
---

<div class="page-hero" markdown>

# Custom Rules & Plugins

<p class="lead">Most mature Android repos have custom detekt rules or internal lint checks. greenlight gives you four paths — from running your existing Kotlin detekt rules directly from source to declarative YAML packs, native Rust plugins, and unified report import.</p>

<div class="pills">
<span class="pill">Kotlin detekt from source</span>
<span class="pill">YAML rule packs</span>
<span class="pill">Rust cdylib plugins</span>
<span class="pill">Jar report import</span>
</div>

</div>

## 1. Run existing Kotlin detekt rules from source (`rule-sources`)

Point greenlight directly at your repository's custom detekt rule module(s):

```toml
# greenlight.toml
[detekt]
config = "config/detekt/detekt.yml"
rule-sources = ["build-logic/detekt-rules"]
# require-rule-sources = true      # fail (exit 2) if an active source rule cannot be admitted
# rule-sources-off = ["LegacyRule"]
```

greenlight parses your Kotlin detekt `Rule` classes (both detekt 1.x and 2.x APIs), admits every rule whose behavior it can execute identically (194 of 325 rules — 59.7%, or 94.6% of the language-only ceiling — in a 46-repository OSS corpus run automatically), and names any un-admitted rule with the exact blocking construct:

```bash
# See which source rules run and why any do not
greenlight rules --sources

# Generate a detekt YAML containing ONLY the rules left for Gradle detekt
greenlight rules --sources --not-running --format detekt-yml
```

## 2. Declarative YAML rule packs

Write project-specific Kotlin, XML, or typed rules in YAML with zero compilation and built-in test cases:

```toml
# greenlight.toml
rules = ["greenlight/rules.yml"]
```

```yaml
# greenlight/rules.yml
rules:
  - id: NoDirectSharedPrefs
    severity: error
    message: "Use EncryptedPrefs instead of getSharedPreferences."
    kotlin:
      call: getSharedPreferences
    examples:
      bad:
        - "ctx.getSharedPreferences(\"app\", 0)"
      good:
        - "EncryptedPrefs.open(ctx)"
```

Validate your pack's embedded examples in milliseconds:

```bash
greenlight test-rules greenlight/rules.yml
```

YAML packs also support typed matchers (receiver types, return types, annotations) when a `.greenlight/model` or `--classpath` is present.

## 3. Native Rust rule plugins (`cdylib`) & rule crates

For complex AST, XML, project-wide, or typed rules at full native speed:

- **Shared library plugin (`--plugin` / `plugins = [...]`):** build a Rust `cdylib` implementing greenlight's `Detector` / `Rule` API (supports per-rule phase declarations so untyped rules keep running under `--no-types`).
- **Custom binary (`greenlight::cli::run_with`):** embed greenlight as a library crate and compile your rules into one static binary.
- **Scaffold a lint port from Kotlin source:**
  ```bash
  cargo run --example lint_scaffold -- path/to/MyDetector.kt
  ```
- **Verify exact parity against your original jar:**
  ```bash
  greenlight parity . --custom --lint-report build/reports/lint-results-debug.xml
  ```

## 4. Keep existing jars in a deep CI tier (`[import]`)

For any custom `lintChecks` / `detektPlugins` jar you haven't ported yet, keep running it in a nightly or deep CI job and merge its XML report into the same greenlight baseline:

```toml
[import]
lint = ["build/reports/lint-results-debug.xml"]
detekt = ["build/reports/detekt/detekt.xml"]
ktlint = ["build/reports/ktlint/ktlint.xml"]
# required = true
```

Or pass globs on the command line:

```bash
greenlight check --imported-only --require-imports --import-lint '**/build/reports/lint-results-debug.xml'
```

See [docs/CUSTOM-RULES.md](https://github.com/aglose/greenlight/blob/main/docs/CUSTOM-RULES.md) in the repository for full YAML schema reference, plugin ABI details, and worked Rust examples.
