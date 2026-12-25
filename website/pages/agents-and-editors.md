---
title: AI Agents & Editors (MCP / LSP)
---

<div class="page-hero" markdown>

# AI Agents & Editors

<p class="lead">Because greenlight runs in ~60–150 ms with zero JVM startup, AI coding agents can lint and auto-fix on every edit via the built-in MCP server or <code>--format agent</code>, and editors get instant diagnostics via <code>greenlight lsp</code>.</p>

<div class="pills">
<span class="pill">Built-in MCP (stdio)</span>
<span class="pill">--format agent</span>
<span class="pill">Built-in LSP 3.17</span>
<span class="pill">IntelliJ / Android Studio plugin</span>
</div>

</div>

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

```markdown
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
```

### Claude Code `PostToolUse` hook

Run sub-100 ms diagnostics automatically on every Kotlin or XML edit (`.claude/settings.json`):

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
