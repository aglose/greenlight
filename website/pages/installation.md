---
title: Installation
---

<div class="page-hero" markdown>

# Installation

<p class="lead">Prebuilt zero-dependency binaries ship on every <a href="https://github.com/aglose/greenlight/releases">GitHub release</a> for macOS, Linux (glibc &amp; musl), and Windows (x64 &amp; native Arm64), complete with <code>checksums.txt</code> and GitHub build provenance attestations.</p>

<div class="pills">
<span class="pill">v@VERSION@</span>
<span class="pill">SHA-256 verified</span>
<span class="pill">No JVM required</span>
</div>

</div>

## Supported platforms

| Platform | Architectures | Archive | Plugin (`cdylib`) support |
|---|---|---|---|
| **macOS** | `aarch64-apple-darwin`, `x86_64-apple-darwin` | `.tar.gz` | Yes |
| **Linux (glibc 2.28+)** | `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` | `.tar.gz` | Yes |
| **Linux (static musl)** | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | `.tar.gz` | No (static binary) |
| **Windows** | `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc` (native Arm64) | `.zip` | Yes |

## Shell installers (recommended)

The installers detect your OS and architecture, verify the downloaded archive against `checksums.txt`, and require only `curl`/`wget` (macOS/Linux) or PowerShell (Windows).

### macOS & Linux

```bash
# Latest release -> ~/.local/bin/greenlight
curl -fsSL https://github.com/aglose/greenlight/releases/latest/download/install.sh | sh

# Pin a specific release (recommended for reproducible CI)
curl -fsSL https://github.com/aglose/greenlight/releases/download/v@VERSION@/install.sh | sh

# Custom install directory
curl -fsSL https://github.com/aglose/greenlight/releases/download/v@VERSION@/install.sh | GREENLIGHT_INSTALL_DIR=/usr/local/bin sh

# Force static musl build on Alpine / older Linux
curl -fsSL https://github.com/aglose/greenlight/releases/download/v@VERSION@/install.sh | GREENLIGHT_LIBC=musl sh
```

### Windows (PowerShell)

Installs to `%LOCALAPPDATA%\Programs\greenlight\bin` and adds it to your user `PATH` (set `GREENLIGHT_NO_MODIFY_PATH=1` to leave `PATH` unchanged):

```powershell
irm https://github.com/aglose/greenlight/releases/latest/download/install.ps1 | iex
```

## Homebrew (macOS)

```bash
brew tap aglose/tap && brew trust aglose/tap && brew install --cask greenlight
```

## Cargo

```bash
# Download the prebuilt release binary via cargo-binstall
cargo binstall --git https://github.com/aglose/greenlight greenlight

# Build from source (requires Rust 1.88 or newer; zero external crate dependencies)
cargo install --git https://github.com/aglose/greenlight
```

## GitHub Actions

Use the official marketplace action (`aglose/greenlight@v0` or pinned `@v@VERSION@`), which downloads and verifies the runner's native binary directly from release assets and adds it to `PATH`:

```yaml
- uses: aglose/greenlight@v0
  with:
    args: check --no-types --ktlint
```

Pass `args: ""` to install `greenlight` on `PATH` without running `check` yet (useful before piggybacked `greenlight model` or `greenlight rules --lint-handoff`).

## Verify provenance attestation

Every release artifact is signed with GitHub build provenance attestations:

```bash
gh attestation verify greenlight-aarch64-apple-darwin.tar.gz --repo aglose/greenlight
```

Verify your installation:

```bash
greenlight --version
```
