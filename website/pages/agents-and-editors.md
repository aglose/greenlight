---
title: AI Agents & Editors (MCP / LSP)
---

<div class="page-hero" markdown>

# AI Agents & Editors

<p class="lead">Check the file a developer or coding agent just edited. greenlight runs local rules and returns diagnostics through the CLI, MCP, or LSP. The checks need no LLM or hosted service. Your agent’s own model calls are separate.</p>

<div class="pills">
<span class="pill">Built-in MCP (stdio)</span>
<span class="pill">--format agent</span>
<span class="pill">Built-in LSP 3.17</span>
<span class="pill">IntelliJ / Android Studio plugin</span>
</div>

</div>

## Check one Kotlin file after an edit { #after-edit }

The local CLI step ran in **under 200 ms in all 50 trials** on our
[400-module benchmark](benchmarks.md#agent-loop). Its p95 was 24.4 ms, compared with
501.8 ms when project-wide Android lint was enabled. This measures the check alone.
The analyzer sends no request to an LLM. An agent that reads its output may send that
output to its own provider.

For a focused Kotlin loop, save a separate `greenlight-agent.toml` alongside your normal
configuration. Keep your detekt settings, including your Compose rules, and set
`enabled = false` under `[lint]` **in the agent copy only**. The benchmark project uses
this configuration. Adapt the paths and compose-rules version to your app.

```toml
[detekt]
config = "config/detekt/detekt.yml"
build-upon-default-config = true
compose-rules-version = "0.6.10"
include = ["**/src/**"]
exclude = ["**/build/**", "**/generated/**", "**/gen/**"]

[lint]
enabled = false
```

```bash
greenlight check "$FILE" --config greenlight-agent.toml --no-types --ktlint --format agent
```

Set `FILE` to the edited Kotlin path before running the command. Add `--stats` to see
whether other files were analyzed. This profile skips Android lint and all type-dependent checks, including
greenlight’s own performance rules. Use the normal project configuration for XML,
branch checks and CI. Keep shared settings in sync when updating the agent copy.

```bash
greenlight check --changed-since origin/main --format agent
```

## Built-in MCP server (`greenlight mcp`)

`greenlight mcp` runs an in-process JSON-RPC 2.0 Model Context Protocol server over stdio (supporting both newline-delimited and `Content-Length`-framed messages) with four tools:

| MCP Tool | What it does |
|---|---|
| `greenlight_check` | Checks a repo or targeted files (`path`, `paths`, `changed_since`, `staged`, `only`, `only_set`, `ktlint`, `no_types`, `no_baseline`, `format` defaults to `agent`) |
| `greenlight_fix` | Applies safe `ktlint`, Android `lint` (`lint: true`), or `greenlight` (`greenlight: true`) auto-fixes (`dry_run`, `only`, `include`, `exclude`) |
| `greenlight_explain` | Returns a rule's origin, maturity tier (`stable` / `beta`), typing requirement, and structured remediation |
| `greenlight_rules` | Lists rules filtered by `maturity` (`stable` / `beta`) or `unported: true` |

### Client configuration

=== "Claude Code"

    ```bash
    claude mcp add greenlight -- greenlight mcp
    ```

    Or check `.mcp.json` into the repo root:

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

=== "Cursor"

    Add to `.cursor/mcp.json` or `~/.cursor/mcp.json`:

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

=== "OpenAI Codex CLI"

    Add to `~/.codex/config.toml`:

    ```toml
    [mcp_servers.greenlight]
    command = "greenlight"
    args = ["mcp"]
    ```

=== "T3 Code / Antigravity"

    Register a stdio MCP server with command `greenlight` and args `["mcp"]`. No environment variables or tokens required.

---

## Compact agent output (`--format agent`)

Designed for minimal token overhead in shell-driven agent loops. Groups findings by file, deduplicates repeats, prints trimmed source snippets, tags autofixable issues (`autofix:ktlint`, `autofix:lint`, `autofix:greenlight`), includes 1-line remediation for own rules, and ends with a single parseable `SUMMARY:` line:

```text
app/src/main/kotlin/Home.kt
  L14:9 [error EmptyFunctionBlock] This empty block of code can be removed.
    > fun unused() {}
  L22:21 [error standard:no-semi autofix:ktlint] Unnecessary semicolon
    > val count = 1;
SUMMARY: 2 findings (2 errors, 0 warnings, 1 autofixable) across 1 files
```

### Drop-in `AGENTS.md` / `CLAUDE.md` snippet

````markdown
## Static analysis & formatting (`greenlight`)

After editing `.kt`, `.kts`, or Android XML files, run `greenlight` before finishing:

1. Auto-fix safe formatting, lint, and Kotlin issues on your changed files:
   ```bash
   greenlight fix --all --changed-since origin/main
   ```
2. Verify zero new findings with compact agent output:
   ```bash
   greenlight check --changed-since origin/main --format agent
   ```
3. Inspect unfamiliar rules:
   ```bash
   greenlight explain <RuleId>
   ```
4. If MCP is configured, prefer calling `greenlight_fix` and `greenlight_check` directly.
````

### Claude Code `PostToolUse` hook

This hook uses the normal project configuration for Kotlin and XML. It can run project-wide checks even with `--no-types`. Add it to `.claude/settings.json`.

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

---

## Editors & IDEs (`greenlight lsp`)

`greenlight lsp [ROOT]` serves incremental in-memory diagnostics and `source.fixAll.greenlight` code actions over LSP 3.17 stdio.

=== "Android Studio / IntelliJ IDEA"

    Build and install the thin LSP client plugin from [`editors/intellij/`](https://github.com/aglose/greenlight/tree/main/editors/intellij):

    ```bash
    cd editors/intellij && ./gradlew buildPlugin
    ```

=== "Neovim"

    ```lua
    vim.lsp.config('greenlight', {
      cmd = { 'greenlight', 'lsp' },
      filetypes = { 'kotlin', 'xml' },
      root_markers = { 'greenlight.toml', 'settings.gradle.kts', 'settings.gradle', '.git' },
    })
    vim.lsp.enable('greenlight')
    ```

=== "Helix"

    ```toml
    # languages.toml
    [language-server.greenlight]
    command = "greenlight"
    args = ["lsp"]
    ```
