# Stage 58 evidence — release candidate and fa/en documentation

## Artifacts

- `docs/manual-en.md`, `docs/manual-fa.md` — getting started, 3 executed tutorials (coin/win, stormy lake, in-tool agent), export guides Windows/Linux/Android/macOS honest limit, FAQ/troubleshooting, system requirements.
- `docs/release/release-notes-en.md`, `docs/release/release-notes-fa.md` — v1.0.0 announcement drafts fa/en (tentative Triadia no suffix, Amin, signed:false honesty, upgrade/rollback notes).
- `docs/release/manifest.json` + `docs/release/SHA256SUMS-v1.0.0.txt` — real RC artefact list with per-file bytes/SHA-256, `signed:false`, 4 targets (all exported from the same current Slice export project):
  - linux: `linux/slice.x86_64` 76,011,584 bytes sha256 `dddae547ac798d94…` — Linux x86_64 exported slice game (ELF64, unsigned)
  - windows: `windows/slice.exe` 104,600,384 bytes sha256 `6c147c9783cdc7f4…` — Windows x86_64 exported slice game (PE32+, unsigned)
  - android: `android/slice-test.apk` 27,638,632 bytes sha256 `e24c2ea822f34cf4…` — Android APK test build (Debug test-signed, verified by CI apksigner)
  - macos: `macos/slice-macos.zip` 30,493,666 bytes sha256 `51e789a7d7d4a08f…` — macOS x86_64 exported slice game ZIP (codesign disabled, not notarized; not launch-tested on Linux)
  - totals: 4 targets, 48 files, 239,051,839 bytes.
- Linux ELF64 `slice.x86_64` 76,011,584 bytes; Windows PE `slice.exe` 104,600,384 bytes (real maker exports on moz1); macOS ZIP 30 MB built with pinned Godot 4.8 macOS template (codesign disabled/not notarized, not launch-tested on Mac); Android APK from green CI `triadia-slice-android` artifact (Debug test-signed, apksigner verified, not device-launched). No secrets/keys; UNSIGNED/TEST-SIGNED notes present.
- `scripts/docs-check.py` — docs fa/en link/asset/manifest checker run locally and in CI licence job: `docs ok: 6 required files, fa/en manuals, links, manifest signed:false`.
- RC matrix: stage 55 `docs/evidence/stage-55/matrix.json` reused (13 cells 10 pass/1 partial/2 not_available, known issues fa/en match), migration golden suites and full CI run on this commit re-run automated matrix subset; no new failures.
- Full CI green on RC commit (run linked in PROGRESS row 58) including Rust fmt/clippy/tests, Svelte check/test/build 27/27, licence/pin/docs check, Godot headless, material golden render report, export slice Windows/Android, windows clean-run, app smoke.

## Honest notes
- Docs describe shipped behaviour; macOS build/launch and physical Android device remain known issues; update feed/crash upload local-only; manual beauty/feel/Persian reading sign-off pending Amin.
- Artifacts are not committed to git (239 MB); they live under `dist/release/v1.0.0/` locally and are attached to the public GitHub release v1.0.0 with checksums/manifest.
