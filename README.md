# greenlight

**One local static analyzer for enterprise Android teams.** Catch lint issues, code smells, leaks, and
performance problems in large Kotlin apps before CI starts. greenlight brings Android lint,
detekt, compose-rules, ktlint, and 52 opt-in checks into one Rust binary. Its built-in rules run
on your machine or CI runner without an LLM, a cloud service, or per-check API fees.

- **In an agent loop**, all 50 [focused one-file checks](https://greenlight-lint.web.app/agents-and-editors/#after-edit)
  finished **under 200 ms** on a synthetic 400-module Android app. The 95th percentile was
  24.4 ms with Android lint off and 501.8 ms with it on. Both timings exclude type checks and inference.
- **In CI**, run native checks while Gradle builds. Import deeper reports into one baseline
  so teams see only new issues. On HomeSafe, detekt and ktlint checks together took **160–200 ms**
  across 1,301 Kotlin files. Both benchmarks used a 12-core Apple M4 Pro.

[Explore greenlight](https://greenlight-lint.web.app/) ·
[See the measurements](https://greenlight-lint.web.app/benchmarks/) ·
[Plan a CI rollout](https://greenlight-lint.web.app/ci-and-model/) ·
[Roadmap](https://greenlight-lint.web.app/roadmap/)

## Quickstart

> greenlight was called dittomark until v0.1.3. It still reads a `dittomark.toml` and loads
> plugins built for dittomark; rename the file to `greenlight.toml` when convenient.

**Install** (one command; details and other ways: [Install](#install)):

```bash
curl -fsSL https://github.com/aglose/greenlight/releases/latest/download/install.sh | sh   # macOS, Linux
```

**Set it up** in an existing Kotlin/Android repository, at its root:

```bash
greenlight init                                 # writes greenlight.toml from the repository's detekt YAML,
                                               # lint.xml, .editorconfig and minSdk (never overwrites one)
greenlight baseline --import '**/*baseline.xml' # takes over detekt's, lint's and ktlint's baselines
                                               # (init prints the exact command for the ones it found)
greenlight model                                # optional: the libraries, for the rules that need types
```

**Check:**

```bash
greenlight check                                # the whole project: exit 1 on a new error, 2 on a failure
greenlight check --changed-since origin/main    # only the files this branch changed
```

**Before each commit**, with [pre-commit](https://pre-commit.com) (see [Pre-commit](#pre-commit)):

```yaml
repos:
  - repo: https://github.com/aglose/greenlight
    rev: v0.6.2
    hooks:
      - id: greenlight-check
```

**On pull requests**, with the [GitHub Action](#github-action) (annotations on the diff, caching):

```yaml
      - uses: actions/checkout@v4
      - uses: aglose/greenlight@v0    # runs the newest v0.x release; pin @v0.6.2 to stay on one
```

**With AI coding agents** (Claude Code, Cursor, Codex, T3 Code — see [docs/AGENTS-AND-CI.md](docs/AGENTS-AND-CI.md)):

```bash
greenlight mcp                                  # built-in MCP server (check, fix, explain, rules)
greenlight check --staged --format agent        # compact, token-efficient output with snippets & autofix tags
greenlight lsp                                  # built-in LSP server for Android Studio / IntelliJ / Neovim
```

The rest of this README: [Install](#install), [Use](#use) (`greenlight.toml`, targeted runs, exit
status, JSON, `--format agent`), [AI Agents & Editors](#ai-agents-and-editors),
[compose-rules](#compose-rules), [Library types](#library-types),
[Taking over existing baselines](#taking-over-existing-baselines), [GitHub Action](#github-action),
[Tests](#tests) and [Docs](#docs).

## What it is

Use the same configuration from an Android Studio edit to a pull request. Import existing
baselines so a new team can start by fixing only new findings. Add project-specific checks in
[shared rule packs](docs/CUSTOM-RULES.md) and preview safe changes with `greenlight fix --all --dry-run`.

The zero-dependency Rust engine parses Kotlin and XML locally and distributes files across
cores. Syntax checks need no Gradle build, JVM, daemon, or source cache. Checks that need
library types can reuse a model exported by an existing Gradle job. Their cost depends on
the project, the active checks, and whether the library index is warm.

Ported rules are tested against upstream reports for the same file, line, column, and message.
When a type can’t be resolved, greenlight stays silent. Before retiring a CI task, compare
[coverage on your app](docs/SCORECARD.md) and keep the original tools running for gaps.
Import their reports into the same baseline.

That deep tier can be its own CI job next to the fast `greenlight check`: `greenlight rules
--lint-handoff` writes a Gradle init script that makes lint skip the checks greenlight runs (only
those the lint of the Android Gradle plugin each module applies knows, AGP 8.13 to 9.6), and
`greenlight check --imported-only --require-imports --import-lint 'REPORT'` gates the report against
the same baseline. The recipe, with the YAML for both jobs, is "Two jobs, one baseline" in
[docs/CUSTOM-RULES.md](docs/CUSTOM-RULES.md#two-jobs-one-baseline).

> Status: 1,172 rules implemented across five rule families (see `greenlight rules` and
> [docs/SCORECARD.md](docs/SCORECARD.md) for measured OSS parity, and
> [docs/TRYING-IT-OUT.md](docs/TRYING-IT-OUT.md) for running it on another repository).

| Family | Rules | Autofix | Notes |
|---|---:|---|---|
| **Android lint** (`9.6`) | 666 | `fix --lint` (21 issues / 19 detectors) | Kotlin, XML, Gradle, and library `lint.jar` checks (Compose, AndroidX, Timber, …); 350 `stable`, 316 `beta` |
| **detekt** (`1.23` / `2.0.0-alpha.5` / `alpha.7`) | 338 | — | 237 core rules (0 unported, including typed rules) + 101 `ktlint` wrapper rules |
| **compose-rules** (`0.6.0–0.6.10`) | 43 / 43 | — | All 34 syntactic + all 9 typed (`RequiresAnalysisApi`) rules of [mrmans0n/compose-rules](https://github.com/mrmans0n/compose-rules) (detekt flavour) |
| **ktlint** (`1.8.0`) | 102 / 102 | `fix` (82 / 101 standard rules) | All 102 `stable`; 0.00% inter-formatter churn against `ktlint 1.8.0 -F` |
| **greenlight own rules** | 52 | `fix --greenlight` (18 safe fixes) | Opt-in `algorithms`, `collections`, `compose-performance` (12-phase stability inference), and `leaks` |

## Install

Every [release](https://github.com/aglose/greenlight/releases) carries the installers, the
prebuilt binaries, `checksums.txt` and a build provenance attestation
(`gh attestation verify FILE --repo aglose/greenlight`). The installers pick the binary for the
machine, check its SHA-256 before installing anything, and need nothing but `curl` (or `wget`) on
macOS and Linux, or PowerShell on Windows:

```bash
# macOS or Linux, x86_64 or arm64: installs to ~/.local/bin
curl -fsSL https://github.com/aglose/greenlight/releases/latest/download/install.sh | sh
# one release, for reproducible CI: that release's own copy of the installer
curl -fsSL https://github.com/aglose/greenlight/releases/download/v0.6.2/install.sh | sh
# another directory: ... | GREENLIGHT_INSTALL_DIR=/usr/local/bin sh
```

```powershell
# Windows (x64 and native Arm64): installs to %LOCALAPPDATA%\Programs\greenlight\bin and
# adds it to your PATH (GREENLIGHT_NO_MODIFY_PATH=1 to leave PATH alone)
irm https://github.com/aglose/greenlight/releases/latest/download/install.ps1 | iex
```

Other ways:

```bash
brew tap aglose/tap && brew trust aglose/tap && brew install --cask greenlight   # Homebrew (macOS)
cargo binstall --git https://github.com/aglose/greenlight greenlight   # the release binary, with cargo
cargo install --git https://github.com/aglose/greenlight               # from source (Rust 1.88 or newer)
```

On Linux the installer picks the glibc build (glibc 2.28 or newer; it can load rule plugins) or,
on Alpine and older systems, the static musl build (`GREENLIGHT_LIBC=musl` to choose it; it cannot
load plugins). In GitHub Actions, use the [GitHub Action](#github-action) instead: it installs and
caches the binary for you.

## Use

```bash
cargo build --release
./target/release/greenlight init PROJECT_DIR                  # a starter greenlight.toml (--force replaces one)
./target/release/greenlight check PROJECT_DIR                 # findings not in the baseline; exit 1 if any
./target/release/greenlight baseline PROJECT_DIR --baseline greenlight-baseline.txt
./target/release/greenlight rules                             # every rule, and whether it is implemented
./target/release/greenlight rules --json                      # the same as JSON (origin, set, default, maturity, needs types)
./target/release/greenlight rules --maturity stable           # filter by maturity tier: stable or beta (docs/STABILITY.md)
./target/release/greenlight rules --sources                   # your own detekt rules, from source: which run, which do not, and why
./target/release/greenlight rules --sources --not-running --format detekt-yml   # the detekt run for the rest
./target/release/greenlight explain NewApi                    # one rule: origin, rule set, maturity, default, needs types
./target/release/greenlight check PROJECT_DIR --no-types      # syntax only: no type rules, no libraries read
./target/release/greenlight check PROJECT_DIR --format agent  # compact, token-efficient output for AI coding agents
./target/release/greenlight fix PROJECT_DIR --dry-run         # files ktlint's fixers would change (--include/--exclude supported)
./target/release/greenlight fix --lint PROJECT_DIR            # 21 oracle-verified Android lint safe quick fixes across 19 detectors
./target/release/greenlight fix --greenlight PROJECT_DIR      # 18 safe fixes of greenlight's own rules (when on)
./target/release/greenlight fix --all PROJECT_DIR             # run --lint, --greenlight, and ktlint formatting in one command
./target/release/greenlight mcp                               # built-in MCP JSON-RPC 2.0 server over stdio
./target/release/greenlight lsp [PROJECT_DIR]                 # built-in LSP 3.17 server over stdio
./target/release/greenlight --version                         # greenlight 0.6.2 (<commit> <target>)
```

Every command takes `--help` (`greenlight check --help`, or `greenlight help check`).

Configuration lives in `greenlight.toml` at the project root. `greenlight init` writes a first one
from what the repository already has, with a comment on each choice: the detekt YAML a build script
passes to detekt (else one where it is usually kept: `config/detekt/detekt.yml`, `detekt.yml`,
`tools/detekt/*.yml`, ...), the detekt release its build names, and `buildUponDefaultConfig` as the
build (or a convention plugin) sets it (`false`, detekt's default, when it does not);
`[detekt] include = ["**/src/**"]` when a module or a convention plugin applies detekt's Gradle
plugin, which checks source sets and not build scripts; `[detekt] exclude` and `[ktlint] exclude`
from what the build excludes from every Detekt task (`withType<Detekt> { exclude("…") }`) and from
ktlint (its `filter { exclude("…") }`), anchored at the source directories Gradle matches them in
(left commented out when only some modules, or a condition, get them);
a top-level `exclude` for build logic (an included build of convention plugins, `buildSrc`) whose
own build applies none of the tools, when nothing at the root reaches it either (spotless over
`**`, a Detekt task over the project, ktlint's or detekt's command line in CI);
`[detekt] type-resolution = "off"` unless something runs detekt with type resolution: a
compilation's or a variant's task (`detektMain`, `detektDebug`, `detektMainJvm`, ...) that CI, a git
hook, a script or a task runner runs or one of the build's tasks depends on, or a Detekt task the
build gives a classpath and runs so (or every one: `withType<Detekt>`); plain `detekt` runs without
it, and skips every rule detekt marks as needing it; a
`lint.xml` that would not otherwise be read (one in the directory of a module with a
`build.gradle.kts`, or one such a script names as `lintConfig`, is read without a key; those of a
Groovy `build.gradle` build are not); `[ktlint] enabled = true` when the build runs ktlint on every
module (a ktlint, kotlinter or spotless ktlint plugin, or `ktlint_*` properties in `.editorconfig`;
the modules are listed when only some do); `minSdk` from the build scripts, the manifests or the
version catalog, when they agree (with none of those, the build logic's, when every line that sets
it agrees); and an existing greenlight baseline. It lists the detekt, lint and
ktlint baselines it found with the `greenlight baseline --import ...` command that takes them over,
loads the file it wrote to prove it valid, and exits 2 without touching an existing
`greenlight.toml` unless given `--force` (which keeps the baseline the old file named). A full one
looks like this:

```toml
# Scope by directory (not by file extension) so lint also sees drawables, resource folders, and Gradle scripts.
include = ["*/src/**"]
exclude = ["**/generated/**"]             # build output (`app/build/`) is never read
baseline = "greenlight-baseline.txt"
rules = ["greenlight/rules.yml"]          # custom rule packs

[detekt]
config = "config/detekt/detekt.yml"   # the project's existing detekt configuration, read as is
# config = ["../detekt.yml", "detekt.yml"]   # or several, merged in order: later files win
build-upon-default-config = true
config-version = "2.0.0-alpha.7"      # "2.0.0-alpha.7", "2.0.0-alpha.5", or "1.23" (detekt 1.23.x compat)
type-resolution = "off"               # as `./gradlew detekt`: no rule detekt runs only with type resolution
                                      # (default "full": as detektMain; "auto": only with a model or classpath;
                                      # also --detekt-type-resolution full|auto|off)
rule-sources = ["tests/detekt-rules"] # the project's own detekt rule modules, read from source and run
                                      # when greenlight can match them exactly (docs/CUSTOM-RULES.md,
                                      # "[detekt] rule-sources")
# require-rule-sources = true         # exit 2 when an active source rule does not run (it is left to detekt)
# rule-sources-off = ["SomeRuleId"]   # source rules to keep out of greenlight
compose-rules-version = "0.6.2"       # the compose-rules release the build adds to detekt (default: the
                                      # model's detektPlugins, else 0.6.10, the newest greenlight follows)

[lint]
config = "lint.xml"                   # the project's existing lint.xml
min-sdk = 24

[[lint.modules]]                      # some modules' settings, where their build scripts do not state them
path = ["app", ":feature:home"]       # (a convention plugin does): directories (globs too) or Gradle paths
min-sdk = 26                          # under what the module's own script and the model say
disable = ["GradleDependency"]        # and the other [lint] options, and `config` (a lintConfig)

[ktlint]
enabled = true                        # ktlint's rules, each file as its .editorconfig says
exclude = ["**/org/vendored/**"]      # as the ktlint plugin's filter { exclude(...) }; [detekt] and
                                      # [lint] take include and exclude too, for their own rules

[import]                              # findings of the real tools, for checks that need types
lint = ["build/reports/lint-results-debug.xml"]   # literal paths; the --import-* flags take globs
# required = true                     # a named report that is missing is an error, not skipped

[types]                               # experimental: the detekt rules that need resolved types
# classpath = ["build/classpath.txt"] # the jars the code compiles against, by hand (default: the model, see below)
# cache = false                       # or a directory; see below
# enabled = false                     # turn the rules that need types off (as --no-types does)
# require-model = true                # fail when .greenlight/model is missing, out of date or incomplete (--require-model)

[model]
# stale = "hold"                      # what an out-of-date model does: "hold", "drop" or "fail" (--stale-model)

[greenlight.algorithms]               # greenlight's own rules, off unless a table turns them on
enabled = true                        # a set: its rules that are not heuristic (docs/OWN-RULES.md)
# [greenlight.algorithms.RegexInLoop] # one rule: a heuristic one runs only when named
# enabled = true
# [greenlight]                        # the family: enabled = false turns every own rule off;
# exclude = ["**/generated/**"]       # include / exclude for all of them
```

With a classpath (the model's, or one named by hand; see Library types below), what a run reads
from the libraries is kept in one file per classpath in the user's cache directory (`~/Library/Caches/greenlight`, `$XDG_CACHE_HOME/greenlight` or
`~/.cache/greenlight`, `%LOCALAPPDATA%\greenlight`), so that the next run opens none of them. The
file is used only for the same archives, unchanged, and the same greenlight code: it is keyed on the
version, the commit, a hash of the sources the binary was built from and the store's format, not on
the executable's modification time, so a reinstalled binary of the same code keeps its warm cache
(Element X: 2.9 s warm, 9.2 s cold). The findings are the same with it and without. `GREENLIGHT_CACHE_DIR` or `[types] cache` name another
directory (on CI, one that is cached between jobs); `--no-cache` or `cache = false` keep nothing.
Nothing of the sources is kept.

### Checking some files: paths, changes, pre-commit

```bash
greenlight check app/src/main/kotlin/Foo.kt lib/Bar.kt   # only these files' findings
greenlight check --changed-since origin/main             # files changed since a commit, and untracked ones
greenlight check --changed-since origin/main --no-untracked   # on CI: only what git tracks
greenlight check --staged                                # files staged for the next commit
git diff --name-only main | greenlight check --files-from -
greenlight fix --staged                                  # format the staged Kotlin files
```

- **The root.** With paths, `--changed-since`, `--staged` or `--files-from`, the project root is the
  nearest directory above the paths (above the current directory, with no path) that has
  `greenlight.toml`, `settings.gradle(.kts)` or `.git`; `--root DIR` names it instead. One directory
  alone, without `--root`, is still the root as before (`greenlight check PROJECT_DIR` checks the
  whole project); to check one directory of a project, give `--root`:
  `greenlight check --root . app/`.
- **The files.** `--changed-since REF` takes `git diff --name-only --diff-filter=ACMR REF` (the
  working tree against REF, staged or not) and the untracked files git does not ignore
  (`--no-untracked` leaves those out, and spares git the walk of the working tree that finds them).
  git is asked about the root only: in a monorepo, the rest of the repository is not walked.
  `git diff` compares with REF itself: for "what this branch changed", pass the merge base,
  `--changed-since "$(git merge-base origin/main HEAD)"`. `--staged` takes the index's changes
  against HEAD (or REF), read from the working tree. Deleted files are never checked; renamed ones
  under their new name. With paths too, the changed files under those paths. Outside a git
  repository, or with a REF that is not a commit, the run fails with exit 2. `--files-from FILE`
  (`-`: standard input) takes one path a line, relative to the current directory; paths that do
  not exist or are outside the root are skipped. No file to check is a clean run (exit 0) with an
  empty report.
- **The findings are exactly the full run's in those files.** Rules that look across files (the
  rules that need types, whose resolver reads every file's declarations, and lint's project checks)
  need the whole project, so the whole project is analysed and only the targeted files' findings
  are reported; of the other files, only what those findings may depend on is worked out (their
  declarations, the rules that need types, and lint's project checks' facts). When no such rule is
  on at all (detekt's and ktlint's per-file rules, lint's per-file checks; `--no-types` and no
  project check), only the targeted source files are read. Directory discovery and configuration still
  take time on large projects. `--stats` says which it did, and where the time went: the setup (configuration, plugins and rule
  packs, the model read, the engine, the classpath), the first pass, the second (the rules that
  need types), the conclusion, the project checks, each `[[detekt.sets]]` run, and the 15 rules
  that took most of it.
- **The baseline.** Entries for files the run does not report on are neither matched nor counted
  as gone, so `--strict` never fails because of them. `greenlight baseline` always takes the whole
  project.

#### Pre-commit

[pre-commit](https://pre-commit.com) hooks run the `greenlight` on your `PATH` (`language: system`;
install it with Homebrew or `scripts/install.sh`):

```yaml
# .pre-commit-config.yaml
repos:
  - repo: https://github.com/aglose/greenlight
    rev: v0.6.2
    hooks:
      - id: greenlight-check   # greenlight check on the files being committed
      - id: greenlight-fix     # greenlight fix on the Kotlin files being committed
```

pre-commit passes the staged files' names (with unstaged changes stashed, so what is checked is
what is committed). `greenlight-fix` failing means it changed files: look, `git add` them and commit
again. Without pre-commit, a plain `.git/hooks/pre-commit` can run `greenlight check --staged`.

### Exit status

| Code | Meaning |
|---|---|
| `0` | Clean: no new failing finding, or `--exit-zero` was given |
| `1` | Findings: a new error-severity finding the baseline doesn't hold (warnings and informational findings are reported but, as in lint, do not fail the run); `fix --dry-run` would change files; `--strict` with baseline entries no longer found; `parity` differences; `test-rules` / `parse-check` failures |
| `2` | Usage, configuration, model (`--require-model`) or I/O error, with `--exit-zero` too |

`--exit-zero` reports the findings and exits 0: for a shadow-mode CI rollout, or an agent that only
wants the report.

### JSON output

`check --format json` prints one array, one object per new finding, in file order:

```json
[
{"rule":"EmptyFunctionBlock","origin":"detekt","file":"app/src/main/kotlin/A.kt","line":3,"col":10,"severity":"error","message":"This empty block of code can be removed."}
]
```

| Field | |
|---|---|
| `rule` | The rule's id (detekt's rule name, lint's issue id, ktlint's rule id) |
| `origin` | `detekt`, `lint`, `ktlint`, `custom` or `greenlight` |
| `file` | The path, relative to the project root, with `/` |
| `line`, `col` | 1-based; `0` for a finding about a whole file or folder |
| `severity` | `error`, `warning` or `note` |
| `message` | The original tool's message |

A finding of one of greenlight's own rules has two more fields: `fix` (`null`, or the edits that
fix it: `{"autofix":"safe","edits":[{"start":{"line","col"},"end":{"line","col"},"old","new"}]}`)
and `remediation` (`how_to_fix`, the `explain` command for more, the `@Suppress` that silences it);
see [docs/OWN-RULES.md](docs/OWN-RULES.md).

Fields may be added; none is renamed or removed without a note here. `rules --json` and
`explain RULE --json` describe rules the same way: `id`, `origin`, `set`, `implemented`,
`default_active`, `severity`, `requires_types` (`null` for a rule not implemented), `aliases` (other
names `@Suppress` accepts), `default_excludes` (the paths it skips by default), and `maturity`
(`stable` or `beta`; see [docs/STABILITY.md](docs/STABILITY.md)). The rules'
options are not listed yet.

### AI Agents and Editors

- **Built-in MCP server (`greenlight mcp`)**: exposes `greenlight_check`, `greenlight_fix`,
  `greenlight_explain`, and `greenlight_rules` over JSON-RPC 2.0 stdio with zero JVM startup.
  Configure in Claude Code with `claude mcp add greenlight -- greenlight mcp`, or see copy-pasteable
  configs for Cursor, Codex, T3 Code, Claude Code `PostToolUse` hooks, `AGENTS.md` snippets, and CI
  workflows in [docs/AGENTS-AND-CI.md](docs/AGENTS-AND-CI.md).
- **Compact agent output (`--format agent`)**: groups findings by file, deduplicates repeats, prints
  trimmed source snippets, tags autofixable findings (`autofix:ktlint`, `autofix:lint`,
  `autofix:greenlight`), includes 1-line remediation, and finishes with a parseable `SUMMARY:` line.
- **Built-in LSP (`greenlight lsp [ROOT]`)**: serves incremental in-memory diagnostics and
  `source.fixAll.greenlight` code actions over LSP 3.17 stdio, with a thin IntelliJ / Android Studio
  plugin under [editors/intellij/](editors/intellij/README.md).

### compose-rules

greenlight builds in the detekt flavour of
[mrmans0n/compose-rules](https://github.com/mrmans0n/compose-rules) (`io.nlopez.compose.rules`,
releases **0.6.0–0.6.10**, default `0.6.10`) with no plugin jar required:

- **All 43 of 43 rules implemented:** all 34 syntax-based rules (no classpath required; `stable`)
  plus all **9 full-analysis (`RequiresAnalysisApi`) typed rules** (`ConditionHoist`,
  `InvalidReadOnlyComposable`, `MissingNonRestartableComposable`, `MissingReadOnlyComposable`,
  `ModifierShouldBeForwardedToEveryBranch`, `StaleRememberUpdatedStateInRemember`,
  `UnnecessaryComposable`, `UnnecessaryLaunchedEffect`, `VarsWithoutStateBacking`) backed by
  greenlight's type resolver (`greenlight model` or `--classpath`).
- **Activation & options:** the 34 syntax rules run automatically whenever your detekt YAML has a `Compose:` section
  (or via `--only-set Compose` / `--only <RuleId>`), honoring all upstream rule options
  (`contentEmitters`, `contentEmittersDenylist`, `allowedComposableFunctionNames`,
  `allowedFromM2`, etc.).
- **Version selection:** set `[detekt] compose-rules-version = "0.6.2"` (or let `greenlight init`
  and `greenlight model` detect it from your version catalog / `detektPlugins`).
- **ktlint flavour:** only the detekt `Compose:` rule set is ported (`ktlint:compose:*` /
  `ktlint_compose_*` in `.editorconfig` are not ported). `@Suppress("ktlint:compose:...")` is
  accepted without false positives, and external ktlint reports can be imported via `[import] ktlint`.
- **Beyond compose-rules:** greenlight also ports AndroidX Compose `lint.jar` runtime/UI/Foundation/Material/Animation checks natively (scoped per module by the model's `lint.jar`s) and adds 15 opt-in `compose-performance` rules with 12-phase Compose stability inference ([docs/OWN-RULES.md](docs/OWN-RULES.md)).

### Optional detekt checks

Ten full-analysis checks require explicit opt-in. Enabling the whole rule set
or all rules leaves them off. Try one with
`greenlight check . --only UnnecessaryComposable` or enable individual rules
in your detekt YAML. Keep just the entries you want.

```yaml
Compose:
  ConditionHoist:
    active: true
  InvalidReadOnlyComposable:
    active: true
  MissingNonRestartableComposable:
    active: true
  MissingReadOnlyComposable:
    active: true
  ModifierShouldBeForwardedToEveryBranch:
    active: true
  StaleRememberUpdatedStateInRemember:
    active: true
  UnnecessaryComposable:
    active: true
  UnnecessaryLaunchedEffect:
    active: true
  VarsWithoutStateBacking:
    active: true
potential-bugs:
  Deprecation:
    active: true
```

Provide the project's classpath or model to resolve dependencies. With
`[detekt] type-resolution = "auto"` these checks require one of those inputs.
`--no-types` and `type-resolution = "off"` disable them. See
[known gaps](docs/KNOWN-GAPS.md) for cases the resolver skips.

### greenlight's own rules

Rules no upstream tool has, in four sets: `leaks`, `collections`, `algorithms` and
`compose-performance` (52 rules; the list is in [docs/OWN-RULES.md](docs/OWN-RULES.md) and in
`greenlight rules`).
They are off until `greenlight.toml` turns a set (`[greenlight.<set>] enabled = true`) or a rule
(`[greenlight.<set>.<Rule>] enabled = true`) on; a heuristic rule runs only when named. Each says
why and how to fix it (`greenlight explain RULE`); `greenlight fix --greenlight` applies the fixes
that are safe. `@Suppress("Rule")`, `"greenlight:Rule"`, the set's name or `"all"` silence them;
the baseline holds them as any finding. See [docs/OWN-RULES.md](docs/OWN-RULES.md).

### A separate detekt configuration for some files

Projects often run detekt more than once, each run over its own files with its own configuration:
one for the sources, another with laxer rules for the Gradle build scripts. `[[detekt.sets]]` says
that in one greenlight run. Each table names globs and the detekt configuration files, merged in
order as `config` does, for the files they match:

```toml
[detekt]
config = "config/detekt/detekt.yml"     # the main configuration: every file no set takes

[[detekt.sets]]
include = ["**/*.gradle.kts"]           # Gradle build scripts
config = "config/detekt/detekt-kts.yml" # or a list: several files, merged in order

[[detekt.sets]]
include = ["**/src/test/**"]
config = ["config/detekt/detekt.yml", "config/detekt/detekt-test.yml"]
build-upon-default-config = false       # default: the main setting
# inherit = true                        # see below
```

A set is a detekt run of its own, as the real tool's second run is:

- **Which set a file is in.** The first set (in the order written) one of whose `include` globs
  matches the file takes it, and no other set does. The main run checks the files no set takes,
  except Gradle build scripts once a set's `include` names them (a glob ending in `.gradle.kts`):
  a script no set takes (the root `build.gradle.kts` and `settings.gradle.kts` under
  `include = ["*/**/build.gradle.kts"]`) is left unchecked, as a build whose `detekt` tasks
  cover only source sets and module scripts leaves it.
  First match wins so that a narrow set written before a broad one overrides it, and because the
  order a person reads the file in is the order greenlight applies it. A set that takes no file (no
  match, or the earlier sets took everything it matches) is an error, as is one with no `include`
  or a `config` that does not exist.
- **Replacing, not layering.** The real tool's runs share nothing, so a set's configuration is its
  own files alone, not the main one with changes. `inherit = true` makes the main configuration
  (as `--detekt-config` leaves it) the base the set's files are merged over. A set without `config`
  runs detekt's default configuration. `build-upon-default-config` is the main run's unless the set
  says otherwise; `all-rules`, `config-version` and `--only` are the main run's, and a set cannot
  change them.
- **`include` and `exclude`** at the top (and `--include`, `--exclude`) narrow every run: a file
  they leave out is in no set. `[detekt] include` and `exclude` belong to the main run only; a
  set's file set is its own `include`. `--detekt-config` replaces the main configuration only; the
  sets keep theirs. Lint, ktlint and custom rules or plugins are not detekt runs: they see every
  file as before, and only the main run has them.
- **What looks across files.** In detekt only the rules that resolve types do (the second pass,
  which knows what every file of the run declares). Each run's second pass knows the files of its
  own run: a declaration in a file a set took does not change how the main run's files resolve,
  nor the reverse. Rules that read one file at a time are unaffected.
- A run with no `[[detekt.sets]]` is exactly as before, and as fast.

On GitHub Actions, findings are reported as annotations on the pull request's diff (see
[GitHub Action](#github-action) below).

### lint's options

Which lint findings are reported, with which severity, and whether the run fails, are decided as
`./gradlew lint` decides them with the same options. They are read from the `lint { }` block of each
module's `build.gradle.kts` (the literal statements of it: `warningsAsErrors = true`,
`disable += setOf("A", "B")`, `error.add("C")`, `baseline = file("lint-baseline.xml")`, the old
`lintOptions { isWarningsAsErrors = true }` too) and from the `[lint]` keys of `greenlight.toml`, which
apply to every module and sit under each module's own:

```toml
[lint]
warnings-as-errors = true            # warnings are errors (informational findings stay what they are)
ignore-warnings = true
check-all-warnings = false           # also run the issues that are off by default
check-only = ["HardcodedText"]
disable = ["Typos"]                  # enable / disable: the last statement wins in a build script
enable = ["LogConditional"]
informational = ["StringFormatMatches"]   # reported, never fail (lint shows them as hints)
warning = ["AppCompatCustomView"]
error = ["MissingTranslation"]
fatal = []
ignore-test-sources = true           # no findings in src/test, src/androidTest, ...
ignore-test-fixtures-sources = true  # ... or in src/testFixtures
check-test-sources = false           # (existing) test sources get only the issues that look at tests
abort-on-error = true                # false: the run passes whatever lint found
baseline = "app/lint-baseline.xml"   # lint's own baseline: the findings it names are dropped
config = "lint.xml"                  # (existing) a lint.xml for every module
check-dependencies = false           # read for the Gradle form only, see below
check-release-builds = false         # no effect: it only decides whether assembleRelease runs lint
gradle = false                       # do not read the build scripts for these options
```

Precedence, as lint has it for one issue: `lint.xml` saying `ignore` turns it off; otherwise `disable`
turns it off unless a severity list names it; its severity is `lint.xml`'s, else its list's, else its
own, and any of the three turns on an issue that is off by default (as `enable` and
`check-all-warnings` do). `ignore-warnings` then drops warnings, and `warnings-as-errors` makes the
rest errors, except one `lint.xml` stated. `check` exits 1 when a new finding is an error (lint's
fatal counts), never for a warning or an informational finding, and never when `abort-on-error` is
false for the module: such an error is reported as a warning, in every format, so the reports agree
with the exit code. `--only` runs the issues it names even where these options turn them off, at the
severity they give them (`warnings-as-errors`, the lists, `lint.xml`) and with `abort-on-error`. A `lint.xml` is looked for in each module's directory and above it, the nearest
first, then the module's `lintConfig`. A module with `checkDependencies = true` analyses the modules
it depends on (`project(":x")`, `projects.x`) in its own run: its flags, `lint.xml` and baseline apply
to their files. The matrix behind this was measured with AGP 9.6.0-alpha02 (`tests/fixtures/lint/gradle_options`).

What is out of reach without a model: an option set in a convention plugin, `buildSrc`, a
`subprojects { }` block, a Groovy script, or from a variable (`checkDependencies = isApp`) is not seen;
greenlight warns about the last. The model (`greenlight model`) carries every module's options as
Gradle evaluated them. Without one, state them in greenlight.toml: under `[lint]` for every module,
or per module in `[[lint.modules]]` tables, as a convention plugin applied to some modules sets them:

```toml
[[lint.modules]]
path = ["app", "feature/*", ":core:ui"]   # module directories (globs too, `.` the root) or Gradle paths
min-sdk = 26                              # the module's minSdk (and target-sdk), for NewApi, InlinedApi,
                                          # UnusedAttribute, RtlCompat and the other checks that compare with it
disable = ["GradleDependency"]            # any [lint] option; `config` is a lintConfig, `baseline` the module's
```

The first table that names a module is its. Its values sit under what the module's own build script
says and under the model, and over `[lint]` (with `[lint] gradle = false`, which reads no module's
options, only a table's SDK levels are used). `greenlight init` writes these tables from the convention
plugins each module applies, when they set different levels or options for different modules. When
some Android modules' minSdk is known from nowhere, the checks that compare with it report nothing
there, and `check` says so once (`note: minSdk is not known for 3 Android modules ...`).
`check-only` and `check-dependencies` are read from the build scripts per module; under `[lint]` the
latter has no effect.

### Optional lint inputs

Java lint checks run only when named. To enable all six, add these IDs to the
existing `[lint]` section of `greenlight.toml`. Use `--only NoHardKeywords` to try one.
A blanket `check-all-warnings` leaves Java analysis off.

```toml
[lint]
enable = ["FindViewByIdCast", "KotlinPropertyAccess", "LambdaLast", "LintImplUseKotlin", "NoHardKeywords", "NotificationTrampoline"]
```

Groovy checks also require explicit selection. Add `AccidentalOctal`, `GradleGetter`,
`NotInterpolated` or the legacy `GradleIdeError` to the same list.
`InvalidPackage` reads local library jars and Android SDK data. Set `sdk-home`
and `compile-sdk` to select the platform. `TrulyRandom` requires compiled classes.

For checks that need external state, set `config = "lint.xml"` under `[lint]`
and supply issue options in that file. For example, to check app links offline,
also add `AppLinksAutoVerify` to `enable` and provide a [response snapshot](tests/fixtures/lint/app_links_auto_verify/basic_statuses/assetlinks-responses.json).
Keys are origins or full assetlinks URLs. Omitted hosts produce no findings.

```xml
<lint>
    <issue id="AppLinksAutoVerify">
        <option name="responses" value="assetlinks-responses.json"/>
    </issue>
</lint>
```

The [Gradle example](tests/fixtures/lint/gradle_context/studio-kts/lint.xml) shows four independent inputs.

| Check | Options |
|---|---|
| `DevModeObsolete` | Set `client` to `studio` or `cli`. |
| `EditedTargetSdkVersion` | Set `file` to the project-relative script path and `previousTargetSdkVersion` to its prior value. |
| `R8GradualApi` | Set `highlightGradualR8Api` to `true` when the model flag is on. Optionally restrict it to one `file`. |
| `ExpiringTargetSdkVersion` | Set `beforeDeadline` to `true` only to reproduce the period before the August 2023 deadline. |

Two historical IDs also require explicit selection. `GradleIdeError` checks
Groovy package properties as AGP 0.12.0 did. `PlaySdkIndexGenericIssues` uses
lint 8.2.2's combined advisory for blocking critical and outdated SDK versions
against the bundled snapshot. Ordinary runs keep lint 9.6's individual advisories.

### Library types

A few rules need to know what the project's libraries declare. Gradle says which those are, once:

```bash
./target/release/greenlight model PROJECT_DIR                 # runs ./gradlew; writes .greenlight/model
```

`check` then reads that file, without Gradle or a JVM. To avoid running a separate Gradle
invocation in CI, piggyback model export onto your existing `./gradlew compileDebugKotlin` /
`assembleDebug` build using `greenlight model --print-init-script` (`-Dgreenlight.piggyback=true`,
**Gradle Isolated Projects compatible**) and ingest the exported records in milliseconds via
`greenlight model --ingest DIR` (or `--merge` across CI shards; see
[docs/AGENTS-AND-CI.md](docs/AGENTS-AND-CI.md#recipe-b-piggybacked-greenlightmodel--typed-pr-gate-zero-extra-gradle-pass)).
Run `model` again when the build files change,
or `model --only-stale`, which resolves again only the modules a change to their own build files
concerns (that module, the modules under it and those that depend on it) and merges them into the
model on disk. When a file every module depends on changed, the model is older than per-file hashes,
or a changed directory has no module in the model, it resolves every module and says why; on a model
that is not out of date it exits 0 and does nothing.
When Gradle cannot resolve something, `model` still writes what it could and exits 1: a
configuration that fails costs only that configuration's records (the module's other classpaths,
lint options and source sets are kept), a module whose task never ran or wrote nothing is named as
missing, and the summary lists the incomplete modules with what failed and the root cause of each
(the model's `failed` records keep the whole chain of causes), and which of them have no lint.jars
recorded. `check`, `parity` and `rules --lint-handoff` then name those modules in their warning, and
`--require-model` fails on such a model.
What `check` does with a model older than the build files is `--stale-model` (`[model] stale`;
`[types] stale-model` and the names `partial` and `ignore` are still read; `hold`, `drop`, `fail` and
the `[model]` table are the 0.3.0 spelling):

- `hold` (the default). When only some modules' own files changed (their `build.gradle(.kts)`,
  `gradle.properties` or lockfile), the model is kept: in those modules, the modules under them
  and every module that depends on one of them (through its tests too), the rules that need types
  or read the model (and the lint checks that read the libraries) are not judged, their baseline
  entries are held, and a warning names the modules and suggests `greenlight model --only-stale`,
  which resolves only those modules again and keeps the rest of the model. When a file every module may depend on
  changed (the settings, a version catalog, the root's script or `gradle.properties`, a script
  plugin, the wrapper, build logic in `buildSrc` or an included build, or a module script that
  configures other projects: `allprojects`, `project(":x") { }`), the run fails with exit 2 and
  prints the `greenlight model` command that brings it up to date. A run in which no rule needs
  the model goes on with a warning either way.
- `drop`: what releases before 0.2.4 did: the model is not read, with a warning, and the rules
  that need library types find less. A gate can pass where it would fail with the model.
- `fail`: any change fails the run (exit 2).

`baseline` refuses to rewrite a baseline that holds findings of rules withheld this way.
Whether a model is out of date goes by what the build files say, not by their bytes: comments and
layout in Kotlin scripts and build-logic sources, the order and comments of a version catalog,
the daemon's settings in `gradle.properties` (`org.gradle.jvmargs` but its `-D` properties,
parallelism, caching, the console), the wrapper's checksum, a `*.gradle(.kts)` script no build file
applies and the build files of directories the settings do not include change nothing.
`model --print-key` prints that key, for a CI cache.
Two switches make the choice of model explicit: `--require-model` (`[types] require-model = true`)
exits 2 when the model is missing, unreadable or out of date (also for some modules only), or
incomplete (libraries it names are not on disk, or not in the `--libraries` bundle, or Gradle could
not resolve something when it was made, so that `greenlight model` exited 1; the message gives how
many, what Gradle could not resolve, and what fixes it), for a CI gate that wants the type rules whole;
`--no-types` (`[types] enabled = false`) turns every rule that needs types off and never reads the
libraries, for a fast syntax-only gate (`--stats` then says `type rules: off`). Whether a rule needs
types is decided under its configuration (`ForbiddenMethodCall` does with methods to forbid, as it
has by default; `ForbiddenSuperclass` only with parent classes to forbid), in `[[detekt.sets]]` runs
too. A lint check with a part that needs types (or that reads the `--classpath` libraries) is off
whole, so nothing reports from half its evidence (a plugin that says which phases serve each of its
rules is judged rule by rule: docs/CUSTOM-RULES.md, "Per-rule phases"); the baseline entries of those
rules are held, not reported gone, and `baseline` refuses to rewrite a baseline that holds some (in a
`[[detekt.sets]]` run's files, as that run decides). `greenlight explain RULE` says whether a rule
needs types under its default configuration (a check reading the `--classpath` libraries among them).
The file holds paths into the Gradle cache, the SDK, the JDK and the project; it is not committed.
They are written portably: a path under the Gradle user home, the Android SDK, `JAVA_HOME` or the
project's root starts with `$GRADLE_USER_HOME`, `$ANDROID_HOME`, `$JAVA_HOME` or `$ROOT` (the first
of these it is under), and is read under the reading machine's own directory, so CI can cache the
model (keyed on the build files) and restore it on a runner whose home, SDK, JDK or checkout is
elsewhere, or a laptop can use one CI made:

| Placeholder | Read from | When unset |
|---|---|---|
| `$GRADLE_USER_HOME` | `GRADLE_USER_HOME` | `~/.gradle` |
| `$ANDROID_HOME` | `ANDROID_HOME`, else `ANDROID_SDK_ROOT` | Android Studio's SDK: `~/Library/Android/sdk`, `~/Android/Sdk`, `%LOCALAPPDATA%\Android\Sdk` |
| `$JAVA_HOME` | `JAVA_HOME` | the writer's; else `check` warns that the variable is not set |
| `$ROOT` | the project's root (`files("libs/x.jar")`) | - |

A relative variable (`GRADLE_USER_HOME=.gradle`) is taken from the directory `model` or `check` runs
in. The model also records the writer's directories: a file that is not under the reader's
directory is looked for under the writer's, so a model still reads on the machine that made it when
a hook or an IDE runs `check` without the shell's variables. It records the JDK's release too: a
`$JAVA_HOME` that now points at a JDK of another feature release (`jenv`, `sdkman`, a CI matrix) is
not used while Gradle's JDK is still there, and when it is the only one `check` says the two differ
and leaves `java.base` out. Windows paths match whatever their case and separators. Whether a model
is out of date depends only on the build files (their names relative to the root, and what they
say), never on where they or the caches are, so a moved model is not judged stale. The
libraries themselves must be on the reading machine (`check` warns of those that are not, and
treats their types as unknown). Models written before this (format version 1, absolute paths) still
read. `--java-home DIR` picks Gradle's JDK, and arguments after `--` go to Gradle. `--no-tests` leaves
the test classpaths out (faster; the rules that need types then know less of what only tests use),
and `model` ends with how long Gradle took to start, to configure the build (and greenlight's part of
that), and to resolve the classpaths.
The format is described in [src/model/mod.rs](src/model/mod.rs). `--classpath FILE` or
`[types] classpath` name the libraries by hand instead.

A library bundle carries the libraries with the model, for a CI cache or another machine.
`greenlight model --bundle DIR` makes the model, then copies every library file it names into `DIR`
under its placeholder (`DIR/GRADLE_USER_HOME/caches/…`, `DIR/ANDROID_HOME/platforms/…`,
`DIR/JAVA_HOME/jmods/java.base.jmod` with the JDK's `release`; a file already there with the same
size is kept). `check --libraries DIR` (`[model] libraries = "DIR"`, relative to the root) then reads
the model's libraries from the bundle, wherever it is, and from nowhere else: a file the bundle
lacks is not looked for in this machine's caches or the writer's, so a bundle that is missing or
incomplete is reported (and fails `--require-model`) instead of being made up for on the machine
that wrote it. The project's own files (`$ROOT`) come with the checkout; a library outside the Gradle
user home, the SDK and `JAVA_HOME` is left out of the bundle, with a warning.

Library lint checks. Libraries ship lint checks in their AARs (`lint.jar`: Compose, AndroidX,
Timber, ...); greenlight has ported most of them, and the model records which `lint.jar`s each module
has. `greenlight model --lint-jars` lists them, and for each the issue ids read from its classes,
grouped as ported, ported but needing types (the model), and not ported; then the lint checks the
build adds itself (`lintChecks` / `lintPublish`: a project of its own, whose ids are read from its
sources, a published jar, or a local one such as `files('libs/checks.jar')`, each jar with its path
and registries, and "its issues are unknown" where none of its ids could be read), which greenlight
does not run (`[import] lint` takes their findings, and `check` says so once). As lint does, a library's check reports only in a module one of whose
`lint.jar`s has its issue: `NonObservableLocale`, for one, is in Compose UI's from 1.11 on, and a
module on Compose UI 1.10 gets none. (A model written before greenlight 0.2.4 does not say which
module has which `lint.jar`: every library check then runs everywhere, as before.)

The model also records the detekt plugins the build adds: compose-rules' release sets `[detekt]
compose-rules-version` unless greenlight.toml says it.

The modules of included builds are in the model as the root build's are: `includeBuild(...)`, a
plugin build's (`pluginManagement { includeBuild(...) }`), and those an included build includes.
A module that builds Gradle plugins (`java-gradle-plugin`, `kotlin-dsl`) brings the build's own
libraries (AGP, KGP, …): where the other modules have one of them too, the rules see it at the
other modules' versions only, not at the plugin build's.

Module-scoped library classpaths (`ModuleScope` + `ArchiveMask`) and active variant / build-type
filtering (`--variant`, `--build-type`) are enforced when the model records per-module classpaths.
Not in the model yet: the classpath of `buildSrc`, merged manifests and compiler plugins.

### Taking over existing baselines

```bash
./target/release/greenlight baseline PROJECT_DIR --baseline greenlight-baseline.txt --import '**/*baseline.xml'
```

reads detekt's `detekt-baseline.xml`, lint's `lint-baseline.xml` and ktlint's `ktlint-baseline.xml`
(one per module; the pattern is a path or a glob over the project root, and may repeat; the kind is
told by what is inside, not by the name) and writes the findings they hold into greenlight's baseline,
so that adopting greenlight changes nothing about what is suppressed. Run it with the configuration
greenlight will run with (`--detekt-config`, `--all-rules`, ...); ktlint's rules are switched on when a
ktlint baseline is among the files. Each entry is matched to greenlight's findings the way its tool
matches its own:

- **detekt**: an entry is `Rule:File.kt:signature`. A finding is held when its rule, its file's *name*
  and its entity's signature (detekt's own: the declaration's header, a class's name, type
  parameters and supertypes, an expression's text, with the names of the classes around it) are the
  entry's, within the module the baseline sits in (the nearest directory with a `build.gradle[.kts]`).
  Findings that share a signature share an entry, and all of them are held.
- **lint**: an entry is an issue id, a message and a file, and the line is not looked at. The entry
  holds one finding of that id and message in that file, wherever it is now; if several could be
  held, the one on the line that reads like the entry's `errorLine1` is.
- **ktlint**: an entry is a file, a line, a column and a rule; it holds the findings there.

Entries for rules that greenlight does not run (not ported, or off in this configuration) are not
lost: they are kept in the baseline as they are, in a `#pending` section at its end, and hold the
findings of those rules, each tool's way, as soon as the rules run. `greenlight baseline` without
`--import` keeps them while the rule still does not run. The report (printed, or written by
`--output FILE`) counts the entries read, matched, kept and matched nothing, and gives a reason for
each kept entry (not ported, off in this configuration, needs types, Java source, or already held by
the module's own lint baseline, which every run reads and which is therefore not copied) and for each
entry that matched nothing (file gone, file out of scope, the rule needs the libraries' types and the
run has none, code changed, a different signature or message, or greenlight misses it), with what
greenlight reports in a file of that name. A lint baseline written by an app that checks its
dependencies (`checkDependencies = true`, `dependencies="true"` in the file) names a dependency's
files by their path in that module; those entries hold the findings of the modules the app depends
on. Importing again adds to the baseline file; delete it to start afresh.

**Entries that came from a report.** A finding taken from a real tool's report (`--import-lint`,
`--import-detekt`, `--import-ktlint`, `[import]`) is written after a marker on its rule's line:

```
src/main/java/a/Foo.kt
  DefaultLocale 11aa22bb @lint 9d01ce45
  GuardedBy @lint 1033cc4f
```

The fingerprints after `@lint`, `@detekt` or `@ktlint` came from that tool's report. The header is
still `# greenlight baseline v1`, and matching ignores the marker. A run that read no report of that
tool holds such an entry (neither matched nor counted as gone, not failed by `--strict`), and
`baseline`, `--prune` and `--update` keep it, so a job that runs greenlight alone cannot drop what a
job with the reports accepted. A baseline written by 0.3.0 or earlier has no markers: write it once
with the reports. See "Two jobs, one baseline" in [docs/CUSTOM-RULES.md](docs/CUSTOM-RULES.md#two-jobs-one-baseline).

## GitHub Action

```yaml
jobs:
  greenlight:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - uses: actions/checkout@v7
      - uses: aglose/greenlight@v0      # or a release, @v0.6.2, to stay on it
```

The action is on [GitHub Marketplace](https://github.com/marketplace?type=actions&query=greenlight).
It runs the release it is pinned to: `@v0.6.2` runs v0.6.2, `@v0` the newest v0.x release (the
`v0` tag moves with each release), and any other ref (a branch, a commit) the latest release, unless
`version` says otherwise.

The action downloads the release's binary for the runner (Linux x64 and arm64, glibc or musl,
macOS arm64 and x64, Windows x64 and native Arm64), checks it against the
release's `checksums.txt`, puts it on `PATH` and runs `greenlight check` in `working-directory`. The
step fails when the check does (exit 1: a new error; 2: greenlight could not run). Findings are
annotations on the pull request's diff, named relative to the repository root even when
`working-directory` is a subdirectory of it (give the project root as `working-directory`, not as a
path in `args`: annotation paths are corrected for the first only).

| Input | Default | |
|---|---|---|
| `version` | the action's tag | A release tag (`v0.6.2`; `0.6.2` is read as that), or `latest`, resolved through the API on every run. Empty: the release the action is pinned to (`@v0.6.2`; `@v0` is the newest v0.x), else `latest`. |
| `args` | `check` | `greenlight`'s arguments, split as the shell splits them. Empty: only install it. |
| `working-directory` | `.` | The project root, relative to the workspace. |
| `token` | `github.token` | The token releases are read with. The default reads this public repository; pass another for a fork's private releases or a separate rate limit. |
| `repository` | `aglose/greenlight` | Where releases are downloaded from. |
| `cache` | `true` | Keep the library type index (`GREENLIGHT_CACHE_DIR`) between runs with `actions/cache`, when the working directory has a `.greenlight/model`. |
| `cache-key-prefix` | `greenlight` | The start of every cache key the action saves. |
| `model` | `false` | Check with library types: keep `.greenlight/model` and its library bundle with `actions/cache`, keyed on build inputs, model arguments, target and release; on a miss make both (`greenlight model . --bundle DIR`, which runs the Gradle wrapper: set up a JDK first); run `check` with `--require-model --libraries DIR`. |
| `model-args` | | More arguments for `greenlight model` (`--no-tests`, `-- --offline`). |
| `sarif-file` | | Write the findings as SARIF to this file (relative to the workspace) instead of annotations: adds `--format sarif --output FILE`. |

| Output | |
|---|---|
| `binary-path` | The binary's absolute path, for later steps (it is on `PATH` too). |
| `version` | The release that ran (what `latest` resolved to). |
| `findings-count` | How many new findings (not in the baseline) the run reported: counted in the SARIF report when the action wrote one, else read from greenlight's summary on standard error, else counted in the report on standard output. Empty when it cannot be told (`args` empty or not a check, `--output` with `--quiet`, exit 2). |
| `sarif-file` | The SARIF report's absolute path, when `sarif-file` is set. |

The binary is not cached: it is fetched from the release's own download URLs (no API call, and with
a pinned version none at all; a private repository's releases go through the API with `token`),
which is quicker than a cache restore, and is fetched once per job when the action runs twice. With
`cache: true` and a `.greenlight/model` in `working-directory` (an earlier step ran `greenlight model`
or restored one), `GREENLIGHT_CACHE_DIR`, the libraries' type index (see `[types]`), is kept with
`actions/cache@v6`, keyed `greenlight-libs-TARGET-VERSION-HASH`, where HASH is of the model; a key
with another HASH of the same release is restored when there is no exact one. Without a model
greenlight reads no library, so there is nothing to keep and no cache step runs.
`GREENLIGHT_CACHE_DIR` stays set for the rest of the job, and takes precedence over `[types] cache`
in `greenlight.toml`.

With library types (the rules that need them, and the library lint checks the model records):

```yaml
    steps:
      - uses: actions/checkout@v7
      - uses: actions/setup-java@v5     # `greenlight model` runs the Gradle wrapper on a cache miss
        with:
          distribution: temurin
          java-version: 21
      - uses: aglose/greenlight@v0
        with:
          model: true
```

The model and its libraries share a cache entry keyed by the runner target, resolved Greenlight
release, `greenlight model --print-key` (build files) and a SHA-256 digest of the literal
`model-args` input, including Gradle arguments after `--`. Changing a variant or adding
`--no-tests` gets a separate entry. Source-only changes reuse the bundle without starting Gradle.
For shell expressions such as `--variant "$FLAVOR"`, the action skips the model cache. Use
`--variant ${{ matrix.variant }}` to pass the resolved value. Change `cache-key-prefix` to
force a refresh for external inputs such as a changed JDK or a mutable dependency.

The bundle is read from where
the cache restores it, whatever the runner's Gradle cache holds, and `check` runs with
`--require-model`: a model that cannot be made, one made while Gradle could not resolve a
dependency, or a bundle that lacks a library, fails the step (exit 2) instead of passing with
library types unknown.

Code Scanning, with the findings kept in the repository's Security tab instead of annotations:

```yaml
    permissions:
      contents: read
      security-events: write
    steps:
      - uses: actions/checkout@v7
      - uses: aglose/greenlight@v0
        id: greenlight
        with:
          sarif-file: greenlight.sarif
        continue-on-error: true    # upload the report even when the check fails
      - uses: github/codeql-action/upload-sarif@v3
        with:
          sarif_file: greenlight.sarif
          category: greenlight
      - if: steps.greenlight.outcome == 'failure'
        run: exit 1
```

A later step can run the binary again (`greenlight fix --dry-run`, `greenlight baseline`), or read
`steps.greenlight.outputs.findings-count`; a step after a failed check needs `if: always()` (or the
check `continue-on-error: true`). `.github/workflows/action-test.yml` exercises the action on each
kind of runner (run it by hand once a release exists).

## Tests

`tools/ci/test.sh` runs what CI runs (`.github/workflows/ci.yml` calls it): a build with
warnings as errors, then every test binary, without stopping at the first failure. It has four
parts; `--part` picks one: `unit` (the library's unit tests), `lint` (`tests/lint_*.rs`), `gradle`
(`tests/model_gradle.rs`, for which `GREENLIGHT_TEST_GRADLE` names a Gradle launcher) and `suite`
(the rest of `tests/`). Two more run only when picked: `docs` (the API docs, broken links as errors)
and `msrv` (everything compiles with the oldest Rust the crate supports). With `--together`, as in
CI, the parts run side by side. All but `unit`, `docs` and `msrv` build with
`opt-level = 1`. CI runs all six on x86_64 Linux; `unit`, `lint` and `suite` also run on arm64 Linux and x86_64
Windows on `main`. The type
fixtures (`tests/fixtures/types/`) read three libraries they were recorded with: kotlin-stdlib,
kotlinx-coroutines and the JDK's `java.base.jmod`. `tools/ci/classpath.sh` fetches the two jars from
Maven Central, checks them against the SHA-256 sums in `tools/ci/classpath.sha256` (a mismatch stops
it), keeps them in `target/ci-libs`, and writes the list `GREENLIGHT_TEST_CLASSPATH` names; the JDK is
the one in `JAVA_HOME` (CI uses Temurin 21.0.6+7). Under `tools/ci/test.sh`, and wherever `CI` is set,
a missing classpath fails those tests; a plain `cargo test` without `GREENLIGHT_TEST_CLASSPATH` skips
them and prints why. Tests that need an Android SDK or a Gradle cache skip the same way.

## Docs

- [Roadmap](website/pages/roadmap.md) for proposed features, new rules, and performance criteria
- [docs/AGENTS-AND-CI.md](docs/AGENTS-AND-CI.md): setting up `greenlight` with AI coding agents (MCP configs for Claude Code, Cursor, Codex, T3 Code; `AGENTS.md` snippet; Claude Code `PostToolUse` hook; LSP) and copy-pasteable CI recipes (fast PR gate, piggybacked Gradle model, safe two-tier lint handoff, agent autofix bot, shadow parity, GitLab CI)
- [docs/STABILITY.md](docs/STABILITY.md): per-rule maturity tiers (`stable` vs. `beta`) and the `v1.0` stability contract for the proven core
- [docs/SCORECARD.md](docs/SCORECARD.md): reproducible OSS parity, speed, peak-RSS, formatter-churn, and Isolated Projects benchmark scorecard (`tools/ci/scorecard.sh`)
- [docs/CUSTOM-RULES.md](docs/CUSTOM-RULES.md): your own rules (syntax & typed declarative YAML rule packs, Rust rule crates, plugins, your detekt rules read from their Kotlin source: 170 of the 325 rules of a 46-repository corpus run), scaffolding a lint detector port from its Kotlin source (`cargo run --example lint_scaffold`), and keeping detekt and lint jars
- [docs/OWN-RULES.md](docs/OWN-RULES.md): greenlight's own rules (52 rules, 18 with `Autofix::Safe` across all 4 sets): configuration, fixes, the JSON for agents, and writing one
- [editors/intellij/README.md](editors/intellij/README.md): thin Android Studio / IntelliJ IDEA LSP plugin powered by `greenlight lsp`
- [docs/PORTING.md](docs/PORTING.md): the Kotlin tree, and porting a detekt rule
- [docs/PORTING-LINT.md](docs/PORTING-LINT.md): porting an Android lint detector
- [docs/TRYING-IT-OUT.md](docs/TRYING-IT-OUT.md): checklist for trying greenlight on another repository
- [docs/PARITY-AND-BEYOND-PLAN.md](docs/PARITY-AND-BEYOND-PLAN.md): parity and exceed-upstream implementation roadmap and status
- [Documentation site](https://greenlight-lint.web.app/) ([website/](website/mkdocs.yml), built with `scripts/docs-site.py`)
