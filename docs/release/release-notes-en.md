# Triadia v1.0.0 — release notes (English)

Tentative name Triadia (no suffix). Built by Amin. This release covers all 59
stages by the same maker: 3D slice/templates, behavior cards & visual graph,
safe code, materials/shaders, water/weather/day-night, destructibles/joints/
ragdolls, offline profiles/saves/achievements, accessibility, bots, golden
parity suite, security audit, gallery/onboarding, credits/licence reports,
opt-in updates, mass-testing matrix, performance pass and UI polish.

## Included artefacts (all signed:false honestly)
- Windows x86_64 exported slice game (`slice.exe`, unsigned).
- Linux x86_64 exported slice game (`slice.x86_64`, unsigned).
- Android APK test build (Debug test-signed `TEST-SIGNED`, verified by CI
  apksigner; not device-launched on moz1).
- macOS x86_64 exported slice game ZIP (codesign disabled, not notarized; built
  with pinned Godot 4.8 macOS template on Linux, not launch-tested on a Mac).
Checksums: `docs/release/SHA256SUMS-v1.0.0.txt`; manifest:
`docs/release/manifest.json` (`signed:false`).

## How to use
- Maker manual: English `docs/manual-en.md`, Persian `docs/manual-fa.md`.
- Known issues: `docs/known-issues-en.md` / `docs/known-issues-fa.md`.
- Verify downloads: compare SHA-256 with `SHA256SUMS-v1.0.0.txt`.
- Linux: `chmod +x slice.x86_64`; Windows: run `slice.exe` (SmartScreen may
  warn because unsigned); Android: `adb install` the test APK; macOS: unzip and
  run (unsigned/not notarized, may need right-click Open on macOS).

## Upgrade and rollback
Projects/saves migrate via versioned chains; backups before migration/update.
Opt-in updates verify package hash/integrity, keep previous version and support
rollback; no forced updates. Online update feed/crash upload are not active in
this release; unsigned packages are never auto-installed.

## Gates
Full CI green on the release commit/tag, golden suite hashes verified, bot
suite, license/pin scan, docs link/manifest check, mass testing matrix with
honest partial/unavailable cells (Mac/strong GPU/physical Android/manual feel).
