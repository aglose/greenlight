---
title: CLI Reference
---

<div class="page-hero" markdown>

# CLI Reference

<p class="lead">Every subcommand takes <code>--help</code> (e.g. <code>greenlight check --help</code>, <code>greenlight fix --help</code>, <code>greenlight model --help</code>).</p>

<div class="pills">
<span class="pill">v@VERSION@</span>
<span class="pill">Targeted diff checks</span>
<span class="pill">Unified autofix</span>
</div>

</div>

## Commands

| Command | Summary |
|---|---|
| `greenlight init [ROOT] [--force]` | Generate a starter `greenlight.toml` from existing detekt, lint, ktlint, and Gradle configs |
| `greenlight check [ROOT\|PATH...] [options]` | Run enabled checks and exit `1` on new unbaselined errors |
| `greenlight fix [ROOT\|PATH...] [options]` | Apply ktlint formatting, Android lint quick fixes (`--lint`), own-rule safe fixes (`--greenlight`), or all (`--all`) |
| `greenlight baseline [ROOT] [options]` | Write, `--import`, `--prune`, or `--update` the shared baseline |
| `greenlight rules [options]` | Inspect implemented rules, `--unported`, `--maturity`, `--sources`, `--json`, or `--lint-handoff` |
| `greenlight explain RULE [--json]` | Show a rule's origin, set, default, maturity, typing requirement, and remediation |
| `greenlight model [ROOT] [options]` | Export/ingest Gradle compile classpaths, module `lint.jar`s, and options into `.greenlight/model` |
| `greenlight parity [ROOT] [options]` | Compare greenlight against upstream detekt, lint, and ktlint XML/SARIF reports |
| `greenlight mcp` | Start the built-in MCP JSON-RPC 2.0 stdio server |
| `greenlight lsp [ROOT]` | Start the built-in LSP 3.17 stdio server |
| `greenlight test-rules PACK...` | Run embedded `good`/`bad` examples in YAML rule packs |
| `greenlight parse-check PATH...` | Parse Kotlin files and report syntax errors |
| `greenlight dump FILE [--leaves\|--psi]` | Inspect the Kotlin syntax tree, ktlint leaves, or PSI view |
| `greenlight --version` | Print version, commit, and target triple |

---

## `greenlight check`

```bash
greenlight check                                      # whole project
greenlight check app/src/main/kotlin/Foo.kt           # specific file(s)
greenlight check --changed-since origin/main          # changed & untracked files
greenlight check --changed-since origin/main --no-untracked
greenlight check --staged                             # git index changes
git diff --name-only main | greenlight check --files-from -
```

### Common options

| Flag | Description |
|---|---|
| `--config FILE` | Path to `greenlight.toml` (default: `ROOT/greenlight.toml`) |
| `--detekt-config FILE` | Detekt YAML (comma/semicolon-separated list merged in order) |
| `--all-rules` / `--no-default-config` | Match detekt's `--all-rules` or disable default config base |
| `--detekt-type-resolution full\|auto\|off` | Control whether `RequiresAnalysisApi` detekt & compose-rules run |
| `--ktlint` | Enable ktlint 1.8.0 rules using `.editorconfig` |
| `--only RULE[,RULE]` / `--only-set SET` | Run only specific rules or rule sets (e.g. `--only-set Compose`) |
| `--include GLOB` / `--exclude GLOB` | Restrict or skip file globs (repeatable) |
| `--no-types` | Disable all typed rules and skip library reading |
| `--require-model` | Exit `2` if `.greenlight/model` is missing, stale, or incomplete |
| `--stale-model hold\|drop\|fail` | Policy when build files changed since `.greenlight/model` |
| `--libraries DIR` | Read model libraries exclusively from a portable bundle |
| `--variant NAME` / `--build-type NAME` | Active Android variant / build type for source-set filtering |
| `--baseline FILE` / `--no-baseline` / `--strict` | Baseline control (`--strict` fails on stale baseline entries) |
| `--format text\|github\|json\|sarif\|agent` | Output format (defaults to `github` when `GITHUB_ACTIONS` is set) |
| `--output FILE` | Write report to `FILE` instead of stdout |
| `--exit-zero` | Report findings and exit `0` (errors still exit `2`) |
| `--import-lint\|detekt\|ktlint GLOB` | Merge upstream XML/SARIF reports (repeatable) |
| `--imported-only` / `--require-imports` | Gate exclusively on imported reports against the shared baseline |
| `--stats` / `--quiet` | Print phase/rule timing breakdown to stderr, or silence non-report output |

---

## `greenlight fix`

```bash
greenlight fix [ROOT|PATH...]             # ktlint 1.8.0 standard autofixers (82/101 rules)
greenlight fix --dry-run                  # exit 1 if any file would change
greenlight fix --lint [ROOT|PATH...]      # 21 byte-exact Android lint safe quick fixes (19 detectors)
greenlight fix --greenlight [ROOT|PATH...]# 18 safe fixes of enabled greenlight own rules
greenlight fix --all [ROOT|PATH...]       # --lint + --greenlight + ktlint formatting in one pass
```

Supports `--changed-since`, `--staged`, `--files-from`, `--include`, `--exclude`, `--only RULE[,RULE]` (single fixer mode), `--baseline`, `--no-baseline`, `--dry-run`, `--exit-zero`, `--stats`, and `--quiet`.

---

## `greenlight model`

```bash
greenlight model [ROOT]                   # run ./gradlew and write .greenlight/model
greenlight model --only-stale             # re-resolve only modules affected by build-file edits
greenlight model --bundle DIR             # export model + portable library bundle for CI caching
greenlight model --print-key              # print semantic build-file hash for cache keys
greenlight model --print-init-script      # emit Gradle init script for piggybacked CI runs
greenlight model --ingest DIR             # ingest piggybacked model records into .greenlight/model
greenlight model --merge DIR1 DIR2 ...    # merge sharded piggybacked records
greenlight model --lint-jars              # inspect AAR and custom lint.jar issue coverage
```

---

## `greenlight baseline`

```bash
greenlight baseline [ROOT] --baseline greenlight-baseline.txt
greenlight baseline --import '**/*baseline.xml'
greenlight baseline --prune               # remove only stale entries
greenlight baseline --update path/to/File.kt
```

---

## `greenlight rules` & `greenlight explain`

```bash
greenlight rules                          # full rule inventory
greenlight rules --unported               # remaining unported rules + reason
greenlight rules --maturity stable        # filter by stable or beta
greenlight rules --sources                # custom Kotlin detekt rules admission status
greenlight rules --sources --not-running --format detekt-yml
greenlight rules --lint-handoff --output greenlight-lint.init.gradle
greenlight rules --json
greenlight explain ModifierMissing [--json]
```
