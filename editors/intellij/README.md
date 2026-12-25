# greenlight for Android Studio & IntelliJ IDEA

IntelliJ Platform plugin scaffold using `ExternalAnnotator` (no Ultimate-only LSP API dependency)
so it installs on **Android Studio**, **IntelliJ IDEA Community**, and **IntelliJ IDEA Ultimate**.
It runs `greenlight check --format json --no-types` on the active Kotlin/XML file and provides a
quick-fix intention calling `greenlight fix --all`.

For LSP-native editors (Neovim, VS Code, Zed, Helix, or IntelliJ IDEA 2026.2+ with the open LSP
client API), connect directly to `greenlight lsp` over stdio — see
[`docs/AGENTS-AND-CI.md`](../../docs/AGENTS-AND-CI.md).

## Prerequisites

1. Install the `greenlight` binary on your `PATH` (or configure `GREENLIGHT_BIN` in your environment).
2. Android Studio Ladybug+ or IntelliJ IDEA 2024.3+ (Community or Ultimate).

## Building

Requires Gradle 8.10+ on your `PATH` (or run `gradle wrapper` once to generate `./gradlew`):

```bash
cd editors/intellij
gradle buildPlugin
```

Install the resulting ZIP from `build/distributions/` via **Settings → Plugins → Install Plugin from Disk…**.
