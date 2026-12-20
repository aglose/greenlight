# AGENTS.md

`greenlight` is a single, zero-dependency Rust crate (`edition = "2021"`) implementing detekt's rules, Android lint's checks, compose-rules, and ktlint in one fast static-analysis binary.

## Build and test

- **Full CI suite** (matches `.github/workflows/ci.yml`):
  ```bash
  [ -f "$HOME/.local/share/dittomark-env.sh" ] && source "$HOME/.local/share/dittomark-env.sh"
  tools/ci/test.sh
  ```
  This compiles with `RUSTFLAGS="-D warnings"`, fetches/verifies the classpath jars (`tools/ci/classpath.sh` and `tools/ci/lint-classpath.sh` when `ANDROID_HOME` has `platforms/android-35/android.jar`), and runs `cargo test --locked --no-fail-fast`.
- **Fast iteration**:
  ```bash
  cargo test <filter>
  cargo test --test <integration_test_name>
  ```
- **Check rule coverage**:
  ```bash
  cargo run --release -- rules --unported
  ```

## Engineering constraints

- **Zero crate dependencies**: Do not add dependencies to `[dependencies]` in `Cargo.toml`.
- **Warnings are errors**: CI builds with `RUSTFLAGS="-D warnings"`. Ensure all code and tests compile cleanly with zero warnings.
- **Exact parity / fidelity**: Every ported rule must match the original tool's file, line, column, and message. Fixtures in `tests/fixtures/` carry the real tool's `expected.xml` — never over-report compared to the original tool.
- **No `.java` source parsing**: Parsing project `.java` files is out of scope; library `.class` / `.jmod` files are read via the classpath resolver.

## Key documentation

- `docs/PLAN.md` — current priorities, roadmap, and rule porting status
- `docs/PORTING.md` — porting detekt rules
- `docs/PORTING-LINT.md` — porting Android lint checks
- `docs/PORTING-TYPES.md` — rules that require resolved types / classpath
- `docs/KNOWN-GAPS.md` — tracked fidelity gaps
- `docs/CUSTOM-RULES.md` — custom rule packs and plugins
- `docs/OWN-RULES.md` — greenlight's own rules (no upstream tool): configuration, quality bar, writing one
