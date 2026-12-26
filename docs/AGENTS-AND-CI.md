# Using `greenlight` with AI Coding Agents & CI Recipes

Run greenlight locally after an edit, then check the branch with the same project configuration
in CI. The analyzer uses deterministic rules without LLM calls. An agent can consume the results
over stdio or the CLI. Your agent’s own inference time and costs are separate.

This guide gives copy-pasteable setups for:

1. [Connecting AI coding agents via MCP (`greenlight mcp`)](#1-mcp-server-setup-greenlight-mcp)
2. [CLI edit–fix–verify loop (`--format agent`) & repo `AGENTS.md` snippet](#2-cli-agent-loop---format-agent--agentsmd-snippet)
3. [Claude Code automatic post-edit hook](#3-claude-code-posttooluse-hook)
4. [Editor & IDE integration (`greenlight lsp` + IntelliJ / Android Studio)](#4-editor--ide-integration-greenlight-lsp)
5. [CI recipes (GitHub Actions, piggybacked Gradle model, two-tier lint handoff, agent bot, shadow rollout, GitLab CI)](#5-ci-recipes)

---

## 1. MCP Server Setup (`greenlight mcp`)

`greenlight mcp` runs a built-in JSON-RPC 2.0 Model Context Protocol server over stdio (supporting
both newline-delimited and `Content-Length`-framed messages). It executes in-process with no
subprocess or JVM startup and exposes four tools:

| MCP Tool | What it does |
|---|---|
| `greenlight_check` | Checks a repo or file list (`path`, `paths`, `changed_since`, `staged`, `only`, `only_set`, `ktlint`, `no_types`, `no_baseline`, `format`: defaults to `agent`) |
| `greenlight_fix` | Applies safe `ktlint`, Android `lint` (`lint: true`), or `greenlight` (`greenlight: true`) auto-fixes (`dry_run`, `only`, `include`, `exclude`) |
| `greenlight_explain` | Returns a rule's origin, maturity tier (`stable` / `beta`), typing requirement, and remediation JSON |
| `greenlight_rules` | Lists rules filtered by `maturity` (`stable` / `beta`) or `unported: true` |

Install `greenlight` first (macOS/Linux: `curl -fsSL https://github.com/aglose/greenlight/releases/latest/download/install.sh | sh`, Homebrew: `brew install --cask aglose/tap/greenlight`, or Windows: `irm https://github.com/aglose/greenlight/releases/latest/download/install.ps1 | iex`).

### Claude Code

```bash
claude mcp add greenlight -- greenlight mcp
```

Or check `.mcp.json` into your repository so every teammate's Claude Code session picks it up:

```json
{
  "mcpServers": {
    "greenlight": {
      "command": "greenlight",
      "args": ["mcp"]
    }
  }
}
```

### Cursor

Add to `.cursor/mcp.json` (project-wide) or `~/.cursor/mcp.json`:

```json
{
  "mcpServers": {
    "greenlight": {
      "command": "greenlight",
      "args": ["mcp"]
    }
  }
}
```

### OpenAI Codex CLI

Add to `~/.codex/config.toml`:

```toml
[mcp_servers.greenlight]
command = "greenlight"
args = ["mcp"]
```

### T3 Code / Antigravity / Generic MCP Clients

Register a stdio MCP server with command `greenlight` and args `["mcp"]`. No environment variables
or tokens are required.

---

## 2. CLI Agent Loop (`--format agent`) & `AGENTS.md` Snippet

For Kotlin feedback after each edit, keep the project's detekt settings in a separate
`greenlight-agent.toml` and disable Android lint with `enabled = false` under `[lint]` in
that copy. Set `FILE` to the edited Kotlin path and run from the repository root.

```bash
greenlight check "$FILE" --config greenlight-agent.toml --no-types --ktlint --format agent
```

This [focused setup](../website/pages/agents-and-editors.md) measured 24.4 ms p95 for
50 single-file checks in a [synthetic 400-module app](../website/pages/benchmarks.md).
With project-wide Android lint enabled, p95 was 501.8 ms. These are CLI times on a
12-core M4 Pro, excluding inference. Keep the original configuration for XML and CI,
including typed checks for leaks and performance. Use `--stats` to see the analysis scope.

When an agent invokes `greenlight` from the shell instead of MCP, pass `--format agent`. It groups
findings by file, deduplicates repeats, prints the trimmed source line, marks autofixable issues
(`autofix:ktlint`, `autofix:lint`, `autofix:greenlight`), includes 1-line remediation for
`greenlight` rules, and ends with a single parseable `SUMMARY:` line:

```text
app/src/main/kotlin/Home.kt
  L14:9 [error EmptyFunctionBlock] This empty block of code can be removed.
    > fun unused() {}
  L22:21 [error standard:no-semi autofix:ktlint] Unnecessary semicolon
    > val count = 1;
SUMMARY: 2 findings (2 errors, 0 warnings, 1 autofixable) across 1 files
```

### Drop-in snippet for your repository's `AGENTS.md` / `CLAUDE.md`

Paste this into any Kotlin or Android repository's `AGENTS.md` or `CLAUDE.md`:

````markdown
## Static analysis & formatting (`greenlight`)

After editing `.kt`, `.kts`, or Android XML files, run `greenlight` before finishing:

1. Auto-fix safe formatting, lint, and Kotlin issues on your changed files in one command:
   ```bash
   greenlight fix --all --changed-since origin/main
   ```
   (Or run `greenlight fix`, `greenlight fix --lint`, and `greenlight fix --greenlight` separately.)
2. Verify zero new findings with compact agent output:
   ```bash
   greenlight check --changed-since origin/main --format agent
   ```
3. If a rule is unfamiliar, inspect its maturity tier and remediation:
   ```bash
   greenlight explain <RuleId>
   ```
4. If MCP is configured, prefer calling `greenlight_fix` and `greenlight_check` directly.
````

---

## 3. Claude Code `PostToolUse` Hook

Request syntax diagnostics every time Claude Code edits a Kotlin or XML file by
adding this to `.claude/settings.json`:

```json
{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Edit|Write|MultiEdit",
        "hooks": [
          {
            "type": "command",
            "command": "jq -r '.tool_input.file_path // empty' | grep -E '\\.(kt|kts|xml)$' | xargs -r -I{} greenlight check --no-types --format agent --exit-zero {}"
          }
        ]
      }
    ]
  }
}
```

Removing `--no-types` enables deeper checks when a model is available. Measure the extra time
before enabling them on every edit. Project-wide rules can still read other files in either mode.

---

## 4. Editor & IDE Integration (`greenlight lsp`)

`greenlight lsp [ROOT]` serves incremental in-memory diagnostics and `source.fixAll.greenlight`
code actions over LSP 3.17 stdio:

- **Android Studio / IntelliJ IDEA**: build and install the thin LSP client plugin in
  [`editors/intellij/`](../editors/intellij/README.md) (`./gradlew buildPlugin`).
- **Neovim (`nvim-lspconfig` / built-in `vim.lsp.config`)**:
  ```lua
  vim.lsp.config('greenlight', {
    cmd = { 'greenlight', 'lsp' },
    filetypes = { 'kotlin', 'xml' },
    root_markers = { 'greenlight.toml', 'settings.gradle.kts', 'settings.gradle', '.git' },
  })
  vim.lsp.enable('greenlight')
  ```
- **Helix (`languages.toml`)**:
  ```toml
  [language-server.greenlight]
  command = "greenlight"
  args = ["lsp"]
  ```

---

## 5. CI Recipes

### Recipe A: Fast PR Gate (Zero-JVM)

Replaces slow `ktlintCheck` + untyped `detekt` + syntactic Android `lint` on pull requests with
GitHub diff annotations and formatting verification:

```yaml
name: Static Analysis (greenlight)
on:
  pull_request:
  push:
    branches: [main]

jobs:
  greenlight:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - uses: actions/checkout@v4
      - uses: aglose/greenlight@v0   # pin @v0.6.2 for an immutable version
        with:
          args: check --no-types --ktlint --stats
      - name: Verify formatting
        run: greenlight fix --dry-run
```

### Recipe B: Piggybacked `.greenlight/model` + Typed PR Gate (Zero Extra Gradle Pass)

Instead of running a separate `greenlight model` Gradle invocation, piggyback model export onto the
Gradle compilation job your CI already runs. Works with **Gradle Isolated Projects** enabled
(`gradle.lifecycle.beforeProject`/`afterProject`, 0 IP violations) with [separate timings for export and ingestion](SCORECARD.md):

```yaml
name: Build & Typed greenlight
on: [pull_request]

jobs:
  build-and-check:
    runs-on: ubuntu-latest
    timeout-minutes: 25
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-java@v4
        with:
          distribution: temurin
          java-version: 21
      - uses: gradle/actions/setup-gradle@v4

      # Install greenlight on PATH (without running check yet)
      - uses: aglose/greenlight@v0
        with:
          args: ""

      # Export the piggyback init script and attach it to your normal compile/build task
      - name: Compile Kotlin + export greenlight model sidecar
        run: |
          greenlight model --print-init-script > /tmp/greenlight.init.gradle
          ./gradlew compileDebugKotlin \
            --init-script /tmp/greenlight.init.gradle \
            -Dgreenlight.outDir="$RUNNER_TEMP/gl-model" \
            -Dgreenlight.piggyback=true

      # Ingest the exported records into .greenlight/model (no JVM)
      - name: Ingest model & run typed greenlight check
        run: |
          greenlight model --ingest "$RUNNER_TEMP/gl-model"
          greenlight check --require-model --variant debug --ktlint --stats
```

> If your CI compiles modules across matrix shards, collect each shard's `gl-model` directory and
> combine them with `greenlight model --merge dir1 dir2 ...` before running `check`.

### Recipe C: Two-Tier CI (Fast PR Gate + Safe `--lint-handoff` Deep Gradle Lint, One Baseline)

`greenlight rules --lint-handoff` **defaults to keeping typed checks with Gradle `lint`** so two-tier
CI never silently drops findings where `greenlight` stays silent on `Unknown`. Both jobs gate
against the same `greenlight-baseline.txt`:

```yaml
name: Two-Tier Lint
on:
  pull_request:
  schedule:
    - cron: "0 6 * * *"   # full nightly sweep on main

jobs:
  fast-gate:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - uses: actions/checkout@v4
      - uses: aglose/greenlight@v0
        with:
          args: check --no-types --ktlint

  deep-lint:
    runs-on: ubuntu-latest
    timeout-minutes: 30
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-java@v4
        with:
          distribution: temurin
          java-version: 21
      - uses: gradle/actions/setup-gradle@v4
      - uses: aglose/greenlight@v0
        with:
          args: ""
      - name: Generate safe lint handoff init script
        run: greenlight rules --lint-handoff --output /tmp/lint-handoff.init.gradle
      - name: Run remaining Android lint checks in Gradle
        run: ./gradlew lintDebug -I /tmp/lint-handoff.init.gradle
      - name: Gate Gradle lint report against the shared greenlight baseline
        run: |
          greenlight check \
            --imported-only \
            --require-imports \
            --import-lint '**/build/reports/lint-results-debug.xml'
```

> On nightly/release runs, omit `-I /tmp/lint-handoff.init.gradle` to run 100% full upstream Gradle
> `lintDebug` as your release authority while still gating against the shared baseline.

### Recipe D: Autonomous Agent / Autofix Bot Workflow

Give a CI coding-agent step (Claude Code Action, Codex Action, or a custom bot) compact
token-efficient diagnostics and SARIF upload:

```yaml
name: Agent Lint & Autofix
on: [pull_request]

jobs:
  agent-check:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      security-events: write
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: aglose/greenlight@v0
        id: gl
        with:
          args: check --changed-since origin/${{ github.base_ref }} --no-untracked --format agent --exit-zero
      - name: Save compact agent report & SARIF
        run: |
          greenlight check --changed-since origin/${{ github.base_ref }} --no-untracked \
            --format agent --output "$RUNNER_TEMP/agent-findings.txt" --exit-zero
          greenlight check --changed-since origin/${{ github.base_ref }} --no-untracked \
            --format sarif --output greenlight.sarif --exit-zero
          cat "$RUNNER_TEMP/agent-findings.txt"
      - uses: github/codeql-action/upload-sarif@v3
        with:
          sarif_file: greenlight.sarif
          category: greenlight
```

### Recipe E: Shadow-Mode Parity Validation Before Cutover

Compare `greenlight` against your existing `detekt`, `ktlint`, and `lint` CI reports in shadow mode
(failing only on unexpected drift, ignoring baselined findings):

```yaml
      - name: Shadow parity check
        run: |
          greenlight parity . \
            --detekt-report '**/build/reports/detekt/*.xml' \
            --ktlint-report '**/build/reports/ktlint/**/*.xml' \
            --lint-report '**/build/reports/lint-results-debug.xml' \
            --baseline greenlight-baseline.txt \
            --json --output parity-scorecard.json
```

See also [`tools/ci/scorecard.sh`](../tools/ci/scorecard.sh) and [`docs/SCORECARD.md`](SCORECARD.md).

### Recipe F: GitLab CI

```yaml
greenlight:
  image: debian:bookworm-slim
  stage: test
  before_script:
    - apt-get update -qq && apt-get install -y -qq curl ca-certificates git
    - curl -fsSL https://github.com/aglose/greenlight/releases/download/v0.6.2/install.sh | sh
    - export PATH="$HOME/.local/bin:$PATH"
  script:
    - greenlight check --no-types --ktlint --format text --stats
    - greenlight fix --dry-run
```
