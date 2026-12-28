# AGENTS.md

`greenlight` is one zero-dependency Rust crate that runs detekt's rules, Android lint's checks, compose-rules, ktlint and its own rules in a single static-analysis binary.

## Build and test

- While you work, run the tests for what you changed: `cargo test <filter>`, or `cargo test --test <integration_test_name>`. A rule's own fixture is the quickest check of a rule.
- Once at the end, run what CI runs:
  ```bash
  [ -f "$HOME/.local/share/dittomark-env.sh" ] && source "$HOME/.local/share/dittomark-env.sh"
  tools/ci/test.sh
  ```
  It needs a JDK 21 (`JAVA_HOME`). Without `ANDROID_HOME` holding `platforms/android-35`, it skips the lint-type fixtures, so say so when you report the result.
- Don't re-run passing tests or benchmark unless the change is about speed or the user asks. Check as much as you need for a parser, resolver (`src/sem/`) or engine change, because those reach every rule.
- `cargo run --release -- rules --unported` lists what is not ported, with reasons.

## Constraints

- Add nothing to `[dependencies]` in `Cargo.toml`: the whole tool is this crate, on purpose.
- Code and tests compile without warnings, because CI builds with `RUSTFLAGS="-D warnings"`, also on the `rust-version` in `Cargo.toml`.
- A ported rule reports what the original tool reports: same file, line, column and message, quirks included. Where greenlight can't be sure, it stays silent. A miss is still caught by the real tool, but an extra finding fails someone's build for nothing.
- `expected.xml` under `tests/fixtures/` is the real tool's own report. Regenerate it with that tool and never edit it to make a test pass, or the test proves nothing.
- Parse Java sources and Groovy build scripts only for explicitly selected checks or configured editor snapshots. Blanket settings must leave these parsers off. Use offline inputs for network-dependent checks.
- Keep the nine typed Compose checks and `Deprecation` opt-in. Run `cargo test --test optional_detekt` when changing activation.

## Working in this repository

- Local `main` is often far behind. Run `git fetch` and branch from `origin/main`, in a worktree when the checkout has uncommitted work.
- Do what was asked. If you notice other work worth doing, list it at the end and leave it alone.

## Documentation

Read the one that fits the task. Several are long, so search them instead of reading them whole.

- `docs/AGENTS-AND-CI.md`: setting up `greenlight` with AI coding agents (`greenlight mcp`, `--format agent`, hooks, `AGENTS.md` snippet, `greenlight lsp`) and copy-pasteable CI recipes (fast PR gate, piggybacked Gradle model, safe `--lint-handoff`, shadow parity, GitLab CI)
- `docs/STABILITY.md`: `stable` vs. `beta` rule maturity tiers and the `v1.0` core contract
- `docs/SCORECARD.md`: reproducible OSS parity, speed, peak-RSS, formatter-churn, and Gradle Isolated Projects benchmarks (`tools/ci/scorecard.sh`)
- `docs/PORTING.md`: porting a detekt rule; the tree and the rule interface. Read it before the next two.
- `docs/PORTING-LINT.md`: porting an Android lint check
- `docs/PORTING-TYPES.md`: rules that need resolved types or the classpath
- `docs/OWN-RULES.md`: greenlight's own rules (no upstream tool): configuration, quality bar, writing one
- `docs/CUSTOM-RULES.md`: custom rule packs (including typed declarative YAML predicates) and plugins
- `docs/RULESRC.md`: running a project's detekt rules from their Kotlin source (`src/rulesrc/`)
- `docs/KNOWN-GAPS.md`: where greenlight differs from the real tools; update it when a change opens or closes a gap
- `docs/PLAN.md`: porting status and design by track
- `docs/PARITY-AND-BEYOND-PLAN.md`: parity and exceed-upstream roadmap (`P1.1`–`P1.5`, `E2.1`–`E2.6`)
- `docs/RELEASING.md`: releases, driven by `tools/release/release.sh`

Key new surfaces added in `v0.6.2`:
- `src/mcp.rs` + `src/json.rs`: zero-dependency MCP JSON-RPC 2.0 stdio server (`greenlight mcp`)
- `src/lsp.rs` + `editors/intellij/`: zero-dependency LSP 3.17 stdio server (`greenlight lsp`) and thin IntelliJ / Android Studio plugin
- `src/lintfix.rs`: byte-for-byte oracle-verified Android `lint --apply-suggestions` auto-fixes (9 XML/Kotlin detectors; `tests/lint_fix.rs`)
- `src/report.rs`: `--format agent` compact output for AI coding agents

The other `docs/*-PLAN.md` files are records of past work. Check their claims against the code.
