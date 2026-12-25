# greenlight for Android Studio & IntelliJ IDEA

Thin Language Server Protocol (LSP) client plugin that spawns `greenlight lsp` over stdio for
sub-70 ms diagnostics and `Fix all auto-fixable issues with greenlight` code actions across Kotlin,
Compose, ktlint, Android lint, and `greenlight` rules.

## Prerequisites

1. Install the `greenlight` binary on your `PATH` (or configure `GREENLIGHT_BIN` in your environment).
2. Android Studio Ladybug+ or IntelliJ IDEA 2024.2+ (with the IntelliJ Platform LSP API).

## Building

```bash
cd editors/intellij
./gradlew buildPlugin
```

Install the resulting ZIP from `build/distributions/` via **Settings → Plugins → Install Plugin from Disk…**.
