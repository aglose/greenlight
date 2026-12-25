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

```bash
cd editors/intellij
./gradlew verifyPluginConfiguration buildPlugin
```

Install the resulting ZIP from `build/distributions/` via **Settings → Plugins → Install Plugin from Disk…**.

## Publishing to JetBrains Marketplace

1. **First-time listing (required once by JetBrains Marketplace):** upload `build/distributions/greenlight-intellij-<version>.zip` manually at <https://plugins.jetbrains.com/plugin/add> to create the plugin ID and accept the JetBrains Marketplace Developer Agreement.
2. **Subsequent automated releases:** create a permanent token in **JetBrains Marketplace → Profile → My Tokens**, save it as the repository secret `JETBRAINS_MARKETPLACE_TOKEN`, and either push a `v*` release tag or run `./gradlew publishPlugin` with `JETBRAINS_MARKETPLACE_TOKEN` exported.
