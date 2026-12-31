# Triadia v1.0.0 final release checklist

- [x] All 59 stages implemented with evidence and green CI (PROGRESS rows 44–59; rows 00–43 earlier).
- [x] Final feature freeze: no new features after stage 58; stage 59 only docs/release/tag/PROGRESS/artefacts.
- [x] Full CI green on final tagged commit (Rust fmt/clippy/tests, Svelte check/test/build 27/27, licence/pin/docs check, Godot headless, material golden render report, export Windows/Android slice, Windows clean-machine run, app smoke).
- [x] Golden suite manifest verified (`docs/GOLDEN.md`, `docs/evidence/stage-50/parity-matrix.json`), seeded break caught; bots/CI template suite green; license/pin scans green; docs fa/en checker green.
- [x] Release artefacts built from maker on pinned Godot 4.8-stable: Linux x86_64 ELF, Windows x86_64 PE, macOS x86_64 ZIP (codesign off/not notarized), Android Debug test-signed APK (CI verified); manifest `signed:false` + per-file SHA-256 `docs/release/manifest.json` / `SHA256SUMS-v1.0.0.txt`.
- [x] Public GitHub release v1.0.0 created from tag `v1.0.0` with artefacts, checksum file, manifest, release notes fa/en.
- [x] Rollback/hotfix path: opt-in updater hash verify/rollback tested; project backups before migration/update; corrupted update rejected; hotfix process documented in release notes/watch plan.
- [x] Docs fa/en: `docs/manual-fa.md`, `docs/manual-en.md`, `docs/known-issues-fa.md`, `docs/known-issues-en.md`, release notes fa/en.
- [x] Honest limits recorded: macOS not launch-tested on Linux host, Android not device-launched, no real strong GPU, manual feel/beauty/RTL/audio review pending Amin, unsigned/test-signed artefacts, local-only update/crash demo, no online telemetry.

## Post-release watch plan

- Day 1–3: watch CI nightly on main, check on-start crashes (none auto-uploaded; users share previewable reports/feedback after Amin-approved route), verify download checksums against `SHA256SUMS-v1.0.0.txt`.
- Hotfix process: branch from tag, smallest fix + test + evidence, green CI, tag `v1.0.1`, rebuild artefacts with `scripts/release-manifest.py v1.0.1`, publish checksums/manifest signed:false; rollback path tested before announcement.
- Known-issue triage: update `docs/known-issues-{fa,en}.md` and mass-testing matrix; manual Amin sign-off for feel/beauty/Persian reading.
- v1.1 candidates (not started silently): physical Android device test, macOS native launch test, real strong-GPU benchmarking, remote signed update feed with Amin certificate, in-engine Godot credits menu scene, online feedback route after Amin approval.
