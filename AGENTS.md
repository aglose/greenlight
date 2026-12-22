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
- Don't add parsing of project `.java` files or Groovy build scripts (`build.gradle`). They are out of scope and left to Android lint: scope the work to Kotlin and the Kotlin DSL, and record the gap in `docs/KNOWN-GAPS.md`. Library `.class` and `.jmod` files are read through the classpath resolver.

## Working in this repository

- Local `main` is often far behind. Run `git fetch` and branch from `origin/main`, in a worktree when the checkout has uncommitted work.
- Do what was asked. If you notice other work worth doing, list it at the end and leave it alone.

## Documentation

Read the one that fits the task. Several are long, so search them instead of reading them whole.

- `docs/PORTING.md`: porting a detekt rule; the tree and the rule interface. Read it before the next two.
- `docs/PORTING-LINT.md`: porting an Android lint check
- `docs/PORTING-TYPES.md`: rules that need resolved types or the classpath
- `docs/OWN-RULES.md`: greenlight's own rules (no upstream tool): configuration, quality bar, writing one
- `docs/CUSTOM-RULES.md`: custom rule packs and plugins
- `docs/RULESRC.md`: running a project's detekt rules from their Kotlin source (`src/rulesrc/`)
- `docs/KNOWN-GAPS.md`: where greenlight differs from the real tools; update it when a change opens or closes a gap
- `docs/PLAN.md`: porting status and design by track
- `docs/RELEASING.md`: releases, driven by `tools/release/release.sh`

The other `docs/*-PLAN.md` files are records of past work. Check their claims against the code.
