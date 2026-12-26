# Skill — Godot export

- File: `skills/godot-export.md` (relative to repo root).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).

## When to use

Android APK/AAB (38), PC installers (39), templates, signing, renderer choice and export parity.

Also use it whenever a stage doc names this skill, and stop to re-read it before improvising a different method.

## Procedure

1. Pin Godot 4.8-stable and export templates; verify hashes; ~1.3 GB disk pre-check.
2. Android: JDK 17, SDK API 36, build-tools 36.1.0 (verify at stage 00).
3. APK installable is the criterion; AAB optional for stores.
4. Renderer per preset: Forward+ capable PC, Mobile/Compatibility weak/Android.
5. Signing keys user-owned; never stored in project, logs or bundles.
6. Smoke-test exports on clean emulator/VM; publish checksums.
7. Keep every mutation on the Command Bus with preview, Diff and Undo; record source, licence and hash for anything downloaded or installed.
8. Check the result in the real artefact (preview, Godot Play and export where relevant), fa RTL and en LTR, weak and strong presets.
9. Update `PROGRESS.md` evidence and `SOURCES.md` pins in the same commit as the work.

## Tools (pinned; verify version + licence at stage 00)

- Godot 4.8-stable (MIT)
- Android SDK/JDK 17
- FFmpeg only if media packaging needs it
- Full pinned set to verify at stage 00: Godot, Three.js, Blender headless, glTF Transform, meshoptimizer, Draco, KTX, FFmpeg.
- Record exact version, licence and source URL for each tool actually used in `SOURCES.md`; never silently upgrade mid-stage.
- Godot is MIT and is the engine/export runtime — not built from scratch. Heavy logic stays in Rust; Svelte/TypeScript is UI only.

## Pitfalls

- Silent toolchain version drift
- Keystore loss without backup warning
- Builds that only run on the developer machine
- Inventing assets/data where procedural or licensed sources are required.
- English-only copy, broken RTL shaping, or AI-sounding text.
- Claiming done from commits/CI alone without checking the running product.

## Evidence

- Screenshots/video of the real artefact in fa and en, weak and strong presets where relevant.
- Test output (property/golden/bot) linked from the `PROGRESS.md` row.
- Stage done only when: pushed commit + green CI + `PROGRESS.md` evidence.

