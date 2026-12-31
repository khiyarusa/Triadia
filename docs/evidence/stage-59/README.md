# Stage 59 evidence — Version 1.0 release

- Tag: `v1.0.0` on final green-CI commit of main (see PROGRESS row 59).
- Public GitHub release: `v1.0.0` with assets `slice-linux.zip`, `slice-windows.zip`, `slice-android.zip`, `slice-macos.zip` + `SHA256SUMS-v1.0.0.txt` + `manifest.json` + `release-notes-{fa,en}.md` (all artefacts `signed:false` honestly; Android Debug TEST-SIGNED).
- Manifest/checksums: `docs/release/manifest.json` (239,051,839 bytes across 4 targets, 48 files, per-file SHA-256), `docs/release/SHA256SUMS-v1.0.0.txt`; verified by `scripts/docs-check.py` and SHA check before upload.
- Final gate checklist and post-release watch/hotfix plan: `docs/release/final-gates.md`.
- Announcement/notes fa/en: `docs/release/release-notes-fa.md`, `docs/release/release-notes-en.md`; manuals and known issues fa/en.
- Artifact smoke: Linux exported binary launched headless in earlier evidence + checksum verified; Windows clean-machine CI job green; Android APK verified by CI apksigner/aapt2; macOS ZIP built with pinned Godot 4.8 macOS template (not launch-tested on Linux — known issue).
- Update beta→v1 migration: versioned save/profile/IR migration suites green; updater rollback exact state hash tested; no forced updates.
- PROGRESS complete rows 00–59 (row 59 cites tag, release artefacts and final CI).
