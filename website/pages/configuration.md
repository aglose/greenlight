---
title: Configuration (greenlight.toml)
---

<div class="page-hero" markdown>

# Configuration (`greenlight.toml`)

<p class="lead">greenlight reads your existing <code>detekt.yml</code>, <code>lint.xml</code>, <code>.editorconfig</code>, and module <code>build.gradle.kts</code> files directly. <code>greenlight.toml</code> ties them together at the repository root — and <code>greenlight init</code> writes a commented starter automatically.</p>

<div class="pills">
<span class="pill">Zero config duplication</span>
<span class="pill">Per-module overrides</span>
<span class="pill">v1.0 stability contract</span>
</div>

</div>

## Full `greenlight.toml` example

```toml
# Scope by directory (not extension) so Android lint also sees drawables, resources, and Gradle scripts.
include = ["*/src/**"]
exclude = ["**/generated/**"]              # build output (`app/build/`) is never read
baseline = "greenlight-baseline.txt"
rules = ["greenlight/rules.yml"]           # custom YAML rule packs

[detekt]
config = "config/detekt/detekt.yml"        # or a list of files merged in order (later wins)
build-upon-default-config = true
config-version = "2.0.0-alpha.7"           # "2.0.0-alpha.7", "2.0.0-alpha.5", or "1.23"
type-resolution = "off"                    # "full" (default), "auto", or "off" (plain `./gradlew detekt`)
compose-rules-version = "0.6.10"           # 0.6.0–0.6.10 (auto-detected from model/init if omitted)
rule-sources = ["build-logic/detekt-rules"]
# require-rule-sources = true
# rule-sources-off = ["SomeRuleId"]

[[detekt.sets]]
include = ["**/*.gradle.kts"]
config = "config/detekt/detekt-kts.yml"
# inherit = true                           # layer over main detekt config instead of replacing

[lint]
config = "lint.xml"
min-sdk = 24
warnings-as-errors = false
# ignore-warnings = false
# check-all-warnings = false
# disable = ["Typos"]
# enable = ["LogConditional"]
# informational = ["StringFormatMatches"]
# warning = ["AppCompatCustomView"]
# error = ["MissingTranslation"]
# fatal = []
# ignore-test-sources = true
# ignore-test-fixtures-sources = true
# check-test-sources = false
# abort-on-error = true
# baseline = "app/lint-baseline.xml"
# gradle = true                            # set false to ignore module build.gradle.kts lint {} blocks

[[lint.modules]]
path = ["app", "feature/*", ":core:ui"]
min-sdk = 26
disable = ["GradleDependency"]

[ktlint]
enabled = true                             # honors each file's .editorconfig
exclude = ["**/org/vendored/**"]

[import]
lint = ["build/reports/lint-results-debug.xml"]
# detekt = ["build/reports/detekt/detekt.xml"]
# ktlint = ["build/reports/ktlint/ktlint.xml"]
# required = true

[types]
# classpath = ["build/classpath.txt"]      # default: .greenlight/model
# cache = false                            # or a custom cache directory
# enabled = false                          # same as --no-types
# require-model = true                     # same as --require-model

[model]
stale = "hold"                             # "hold" (default), "drop", or "fail"
# libraries = ".greenlight/libraries"      # portable library bundle directory
# variant = "debug"
# build-type = "debug"

[greenlight.algorithms]
enabled = true
# [greenlight.algorithms.RegexInLoop]
# enabled = true                           # heuristic rules run only when explicitly named
```

## Lint option precedence

Matches AGP 9.6 `./gradlew lint` exactly:

1. `lint.xml` `ignore` turns an issue off.
2. Otherwise `disable` turns it off unless named in a severity list (`informational`, `warning`, `error`, `fatal`).
3. Severity comes from `lint.xml`, else the severity list, else the issue's own default.
4. `ignore-warnings` drops warnings; `warnings-as-errors` promotes remaining warnings to errors (except ones `lint.xml` explicitly configured).
5. `check` exits `1` only on unbaselined errors (including `fatal`), unless `abort-on-error = false`.

Per-module precedence (highest to lowest): `.greenlight/model` (evaluated Gradle `lint { }`) → literal `build.gradle.kts` `lint { }` → `[[lint.modules]]` → `[lint]`.

## Exit status

| Code | Meaning |
|---|---|
| `0` | Clean: no new failing finding (or `--exit-zero` given) |
| `1` | Findings: new unbaselined error; `fix --dry-run` would modify files; `--strict` found stale baseline entries; `parity` differences; `test-rules` / `parse-check` failure |
| `2` | Usage, configuration, model (`--require-model`), or I/O error (even with `--exit-zero`) |

## JSON output (`--format json`)

```json
[
  {
    "rule": "EmptyFunctionBlock",
    "origin": "detekt",
    "file": "app/src/main/kotlin/A.kt",
    "line": 3,
    "col": 10,
    "severity": "error",
    "message": "This empty block of code can be removed."
  }
]
```

| Field | Values |
|---|---|
| `rule` | Rule ID (detekt name, lint issue ID, ktlint ID, custom/own ID) |
| `origin` | `detekt`, `lint`, `ktlint`, `custom`, or `greenlight` |
| `file` | Path relative to project root with `/` separators |
| `line`, `col` | 1-based (`0` for file/folder-level findings) |
| `severity` | `error`, `warning`, or `note` |
| `message` | Exact upstream or rule message |

Findings from `Origin::Greenlight` also include `fix` (structured safe/suggested edits) and `remediation` (`how_to_fix`, `explain` command, `@Suppress` ids).

## `v1.0` stability contract

Within a major version, greenlight guarantees backward compatibility for:

1. Configuration (`greenlight.toml`, `.editorconfig`, `detekt.yml` 1.23.x / 2.0.0-alpha.x, `lint.xml`)
2. Baselines (fingerprint format, `#pending`, `@lint`/`@detekt`/`@ktlint` markers)
3. Output & protocol surfaces (`text`, `github`, `json`, `sarif`, `agent`, `greenlight mcp`, `greenlight lsp`)
4. Public Rust library modules (`api`, `cli`, `java`, `kotlin`, `plugin`, `rules`, `xml`)
