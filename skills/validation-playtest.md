# Skill — Validation and playtest

- File: `skills/validation-playtest.md` (relative to repo root).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).

## When to use

Automated playtest bots (49), golden screenshots (50), matrix testing (55), and verifying any
stage's real artefact before calling it done.

Also use it whenever a stage doc names this skill, and stop to re-read it before improvising a different method.

## Procedure

1. Fixed seeds, cameras, time and animation frames for determinism.
2. Bots drive real input actions; findings reproduce from seed+replay.
3. Golden diffs with documented tolerances; updates need explicit approval.
4. Check fa RTL and en LTR, weak and strong presets.
5. Verify exported builds, not only editor/Play.
6. Report failures honestly with screenshots; never drop failing cells.
7. Keep every mutation on the Command Bus with preview, Diff and Undo; record source, licence and hash for anything downloaded or installed.
8. Check the result in the real artefact (preview, Godot Play and export where relevant), fa RTL and en LTR, weak and strong presets.
9. Update `PROGRESS.md` evidence and `SOURCES.md` pins in the same commit as the work.

## Tools (pinned; verify version + licence at stage 00)

- Godot headless
- Three.js preview capture
- FFmpeg for frame extraction where needed
- Full pinned set to verify at stage 00: Godot, Three.js, Blender headless, glTF Transform, meshoptimizer, Draco, KTX, FFmpeg.
- Record exact version, licence and source URL for each tool actually used in `SOURCES.md`; never silently upgrade mid-stage.
- Godot is MIT and is the engine/export runtime — not built from scratch. Heavy logic stays in Rust; Svelte/TypeScript is UI only.

## Pitfalls

- Goldens auto-blessed until meaningless
- Testing only the strongest preset/language
- Claiming done from CI/commits without running the product
- Inventing assets/data where procedural or licensed sources are required.
- English-only copy, broken RTL shaping, or AI-sounding text.
- Claiming done from commits/CI alone without checking the running product.

## Evidence

- Screenshots/video of the real artefact in fa and en, weak and strong presets where relevant.
- Test output (property/golden/bot) linked from the `PROGRESS.md` row.
- Stage done only when: pushed commit + green CI + `PROGRESS.md` evidence.

