# Stability & Maturity Contract (`v1.0` Core vs. `beta` Typed & Known-Gap Checks)

`greenlight` exposes an explicit `maturity` tier for every rule (`greenlight rules --json`,
`greenlight rules --maturity stable|beta`, and `greenlight explain <RULE>`).

## Maturity Tiers

| Tier | Scope | Guarantee |
|---|---|---|
| **`stable`** | • All 102 `ktlint` rules & fixers<br>• All untyped `detekt` & `compose-rules` checks<br>• Syntactic Android `lint` checks with no `gap-*` fixtures<br>• Non-heuristic `Origin::Greenlight` rules<br>• Custom YAML packs & plugins | Exact oracle parity (0 over-reports on all fixtures; ≥99.9% held-out OSS parity on `detekt`/`ktlint`). Safe to use as the primary local, PR, and CI gate. |
| **`beta`** | • Typed `detekt` & `compose-rules` checks (`requires_types = true`)<br>• Typed Android/Compose `lint` checks (`requires_types = true`)<br>• Syntactic Android `lint` checks with tracked `gap-*` fixtures, `LintImpl*` checks, optional source parsers, offline snapshots or partial binary inputs<br>• Heuristic `Origin::Greenlight` rules | Strictly conservative (`Unknown`-silent: 0 over-reports on oracle fixtures), while recall continues climbing toward 100%. Recommended for fast PR feedback paired with periodic full Gradle `lint` (enforced by default in `greenlight rules --lint-handoff`). |

## `v1.0` Stable Surface Contract

Within a major version (`v1.x`), `greenlight` guarantees backward compatibility for:

1. **Configuration**: `greenlight.toml`, `.editorconfig`, `detekt.yml` (`1.23.x` and `2.0.0-alpha.x`), and `lint.xml`.
2. **Baselines**: `.greenlight/baseline` format, fingerprint stability, and `[import]` markers.
3. **Output formats**: `text`, `github`, `json`, `sarif`, and `agent` (`--format agent`), plus the `greenlight mcp` and `greenlight lsp` protocol surfaces.
4. **Rust library API**: the documented public modules in `src/lib.rs` (`api`, `cli`, `java`, `kotlin`, `plugin`, `rules`, `xml`).
