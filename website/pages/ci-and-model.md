---
title: CI, Model & Baselines
---

<div class="page-hero" markdown>

# CI, Model & Baselines

<p class="lead">Give Android developers feedback while the build runs. Start local syntax checks on checkout, reuse library types from the compile job, and bring deeper lint findings into the same baseline.</p>

<div class="pills">
<span class="pill">aglose/greenlight@v0</span>
<span class="pill">Isolated Projects compatible</span>
<span class="pill">Two-tier --lint-handoff</span>
<span class="pill">One shared baseline</span>
</div>

</div>

## Roll out across a large Android app

1. Start in parallel with existing checks. Compare reports with [greenlight parity](benchmarks.md)
   on representative modules and review differences before making a check required.
2. Import existing baselines so teams can fix new problems without first clearing years of findings.
3. Move verified checks into the fast job. Keep checks with coverage gaps in the upstream job
   and import its report. Use `--keep ID,...` with `--lint-handoff` to retain specific lint checks.
4. Track time to first finding, total runner minutes and missed findings separately. A faster
   lint step only shortens the overall build when other jobs aren’t still holding up the merge.

## GitHub Action (`aglose/greenlight@v0`)

The official [GitHub Marketplace action](https://github.com/marketplace?type=actions&query=greenlight) downloads the runner's native binary (Linux x64/arm64, macOS arm64/x64, Windows x64/native Arm64), verifies `checksums.txt`, puts `greenlight` on `PATH`, and emits PR diff annotations automatically.

### Run syntax checks as soon as the checkout is ready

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
      - uses: aglose/greenlight@v0   # pin @v@VERSION@ for an immutable version
        with:
          args: check --no-types --ktlint --stats
      - name: Verify formatting
        run: greenlight fix --dry-run
```

### Typed PR Gate with cached library bundle (`model: true`)

```yaml
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-java@v4
        with:
          distribution: temurin
          java-version: 21
      - uses: aglose/greenlight@v0
        with:
          model: true
```

On cache hits (all source-only PRs), the action restores `.greenlight/model` and its portable library bundle without starting Gradle, then runs `check --require-model --libraries DIR`.

### Action inputs & outputs

| Input | Default | Purpose |
|---|---|---|
| `version` | Action tag | Release tag (`v@VERSION@`), or `latest`. |
| `args` | `check` | Arguments for `greenlight`. Set `""` to install only. |
| `working-directory` | `.` | Project root relative to workspace. |
| `cache` | `true` | Cache the library type index (`GREENLIGHT_CACHE_DIR`) when `.greenlight/model` exists. |
| `cache-key-prefix` | `greenlight` | Prefix for cache keys. |
| `model` | `false` | Build/cache `.greenlight/model` + portable library bundle and run with `--require-model`. |
| `model-args` | | Extra arguments for `greenlight model` (e.g. `--no-tests`, `--variant debug`). |
| `sarif-file` | | Emit SARIF to this file instead of PR annotations (for GitHub Code Scanning). |
| `token` | `github.token` | Token for fetching private-fork releases. |
| `repository` | `aglose/greenlight` | Release repository. |

Outputs: `binary-path`, `version`, `findings-count`, `sarif-file`.

---

## Piggybacked `.greenlight/model` (Zero Extra Gradle Pass)

Export library types during a compile job your CI already runs. The [22-module benchmark](benchmarks.md) measures the first export, warm builds and ingestion separately. The example uses Gradle 9.x Isolated Projects.

```yaml
      - uses: aglose/greenlight@v0
        with:
          args: ""

      - name: Compile Kotlin + export greenlight model sidecar
        run: |
          greenlight model --print-init-script > /tmp/greenlight.init.gradle
          ./gradlew compileDebugKotlin \
            --init-script /tmp/greenlight.init.gradle \
            -Dgreenlight.outDir="$RUNNER_TEMP/gl-model" \
            -Dgreenlight.piggyback=true

      - name: Ingest model & run typed greenlight check
        run: |
          greenlight model --ingest "$RUNNER_TEMP/gl-model"
          greenlight check --require-model --variant debug --ktlint --stats
```

For matrix-sharded builds, combine shard outputs with `greenlight model --merge dir1 dir2 ...` before running `check`.

### Portable model & stale-model policy

`.greenlight/model` stores portable placeholders (`$GRADLE_USER_HOME`, `$ANDROID_HOME`, `$JAVA_HOME`, `$ROOT`), module-scoped library classpaths (`ModuleScope` + `ArchiveMask`), per-module `lint.jar` issue lists, effective Gradle `lint { }` options, and the detected `compose-rules` release.

- Refresh only affected modules after a build-file edit: `greenlight model --only-stale`
- Print the semantic cache key (comments/whitespace/daemon settings ignored): `greenlight model --print-key`
- Inspect library & custom `lint.jar`s: `greenlight model --lint-jars`
- Configure staleness behavior via `[model] stale = "hold" | "drop" | "fail"` (`hold` is default: holds typed rules in changed modules while keeping the rest of the model live).

---

## Two-Tier CI (`--lint-handoff`, One Shared Baseline)

`greenlight rules --lint-handoff` writes a Gradle init script that disables the checks greenlight runs natively while **keeping typed checks and unported checks with Gradle `lint`** by default (so recall never silently drops). Both jobs gate against the exact same `greenlight-baseline.txt`:

```yaml
  fast-gate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: aglose/greenlight@v0
        with:
          args: check --no-types --ktlint

  deep-lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-java@v4
        with: { distribution: temurin, java-version: 21 }
      - uses: gradle/actions/setup-gradle@v4
      - uses: aglose/greenlight@v0
        with: { args: "" }
      - run: greenlight rules --lint-handoff --output /tmp/lint-handoff.init.gradle
      - run: ./gradlew lintDebug -I /tmp/lint-handoff.init.gradle
      - run: |
          greenlight check \
            --imported-only \
            --require-imports \
            --import-lint '**/build/reports/lint-results-debug.xml'
```

---

## Taking Over Existing Baselines

Migrate detekt, Android lint, and ktlint XML baselines in one command:

```bash
greenlight baseline --baseline greenlight-baseline.txt --import '**/*baseline.xml'
```

- **detekt**: matched by rule, file name, and detekt entity signature (supports 1.x, 2.0.0-alpha.5, and 2.0.0-alpha.7 signatures).
- **Android lint**: matched by issue ID, file, and normalized message (`errorLine1` tie-break).
- **ktlint**: matched by file, line, column, and rule ID.
- **Unrun / deep-tier entries**: preserved in `#pending` or marked `@lint` / `@detekt` / `@ktlint` so fast-tier runs never discard them.
- **Incremental maintenance**:
  - `greenlight baseline --prune` — drops only stale entries whose findings are gone (never adds new ones)
  - `greenlight baseline --update path/to/File.kt` — refreshes entries only for targeted files

---

## GitLab CI

```yaml
greenlight:
  image: debian:bookworm-slim
  stage: test
  before_script:
    - apt-get update -qq && apt-get install -y -qq curl ca-certificates git
    - curl -fsSL https://github.com/aglose/greenlight/releases/download/v@VERSION@/install.sh | sh
    - export PATH="$HOME/.local/bin:$PATH"
  script:
    - greenlight check --no-types --ktlint --format text --stats
    - greenlight fix --dry-run
```
