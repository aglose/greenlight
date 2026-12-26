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

The plugin version follows the root `Cargo.toml`. The IntelliJ Plugin workflow builds a
local-install ZIP on pull requests. Signing keys are available only in the distribution job
on a release or a manual dispatch from main.

1. Add the PEM certificate chain and private key to the repository secrets
   `JETBRAINS_CERTIFICATE_CHAIN` and `JETBRAINS_PRIVATE_KEY`. For an encrypted key add
   `JETBRAINS_PRIVATE_KEY_PASSWORD`. Keep the same signing identity across updates.
2. Run the workflow on main with **Publish** off. Download the verified
   `greenlight-intellij-signed` artifact. The publisher must [submit the first signed
   ZIP](https://plugins.jetbrains.com/plugin/add) and accept the Marketplace agreement.
3. After the listing exists, set `JETBRAINS_MARKETPLACE_TOKEN` for the publisher. New GitHub
   releases sign, verify and publish the matching version. Manual publication on main also
   requires **Publish** on. Missing credentials produce a warning on an ordinary release
   and fail an explicit publication request. The workflow never publishes an unsigned ZIP.

To validate a distribution locally with the signing variables exported, run
`./distribute.sh verifyPluginSignature` in this directory.
See [JetBrains signing](https://plugins.jetbrains.com/docs/intellij/plugin-signing.html)
and [first publication](https://plugins.jetbrains.com/docs/intellij/publishing-plugin.html).
