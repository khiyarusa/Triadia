# TOOLCHAIN.md — exact pinned versions

Verified 2026-12-26 on moz1 (Debian userland, 2 vCPU, 2 GB RAM).

| Component | Pin | Where pinned | Notes |
|---|---|---|---|
| Rust | 1.92.0 (2025-12-08) | `rust-toolchain.toml` | components rustfmt, clippy |
| Cargo edition | 2021 | workspace `Cargo.toml` | lockfile committed |
| Bun | 1.5.0 | `.bun-version`, `ui/package.json` `packageManager` | UI install/build/test |
| Node.js | 26.15.1 | `.nvmrc` | fallback runtime, MIT |
| Godot | 4.8-stable (`4.8.stable.official.6b1d9928d`) | `docs/pins.json`, `scripts/fetch-godot.sh` | MIT; SHA-256 verified |
| Export templates | 4.8-stable | `scripts/fetch-godot.sh` | 1,351,038,273 bytes, SHA-256 verified |
| Svelte | 5.63.0 | `ui/package.json` + `ui/bun.lock` | MIT |
| Vite | 8.4.6 | `ui/package.json` + `ui/bun.lock` | MIT |
| TypeScript | 7.1.2 | `ui/package.json` + `ui/bun.lock` | Apache-2.0 |
| Vitest | 5.1.2 | `ui/package.json` + `ui/bun.lock` | MIT |
| svelte-check | 4.8.2 | `ui/package.json` + `ui/bun.lock` | MIT |
| Three.js | 0.188.0 | `ui/package.json` + `ui/bun.lock` | MIT, preview only |
| playwright-core | 1.66.1 | `ui/package.json` + `ui/bun.lock` | Apache-2.0, screenshot harness |
| Vazirmatn | v33.003 | `ui/public/fonts/` + `docs/pins.json` | OFL-1.1, local files only |
| JDK | 17 LTS | CI runner | Android export on GitHub Actions |
| Android SDK | API 36, build-tools 36.1.0 | CI runner | verified in Google repo XML |

## Host notes

- moz1 has no JDK/Android SDK and tight RAM; Android export runs in CI.
- Godot is installed into the per-user cache by `scripts/fetch-godot.sh`
  (never committed to git).
- If a pin changes, update `docs/pins.json`, `SOURCES.md`, `LICENSES.md` and
  re-run verification in one reviewed commit.
