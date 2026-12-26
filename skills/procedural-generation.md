# Skill — Procedural generation

- File: `skills/procedural-generation.md` (relative to repo root).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).

## When to use

Generating cities, forests, rooms, terrain, props or levels from seeds and parameters, by UI or
agent tool (stage 34 and any generator work).

Also use it whenever a stage doc names this skill, and stop to re-read it before improvising a different method.

## Procedure

1. Define parameters, ranges, seed handling and preset caps before coding.
2. Generate into IR entities (editable), never only baked meshes.
3. Use instancing/multimesh and shared materials for repeats.
4. Generate collision/navigation alongside visuals.
5. Wrap each generation as one Command Bus transaction with Diff preview.
6. Verify determinism: same seed+params, same scene hash, preview and export.
7. Keep every mutation on the Command Bus with preview, Diff and Undo; record source, licence and hash for anything downloaded or installed.
8. Check the result in the real artefact (preview, Godot Play and export where relevant), fa RTL and en LTR, weak and strong presets.
9. Update `PROGRESS.md` evidence and `SOURCES.md` pins in the same commit as the work.

## Tools (pinned; verify version + licence at stage 00)

- Rust core generators
- Three.js preview / Godot Play
- meshoptimizer for generated mesh cleanup where needed
- Full pinned set to verify at stage 00: Godot, Three.js, Blender headless, glTF Transform, meshoptimizer, Draco, KTX, FFmpeg.
- Record exact version, licence and source URL for each tool actually used in `SOURCES.md`; never silently upgrade mid-stage.
- Godot is MIT and is the engine/export runtime — not built from scratch. Heavy logic stays in Rust; Svelte/TypeScript is UI only.

## Pitfalls

- Non-deterministic output users cannot reproduce
- Uneditable baked results
- Entity/triangle explosion on weak presets
- Inventing assets/data where procedural or licensed sources are required.
- English-only copy, broken RTL shaping, or AI-sounding text.
- Claiming done from commits/CI alone without checking the running product.

## Evidence

- Screenshots/video of the real artefact in fa and en, weak and strong presets where relevant.
- Test output (property/golden/bot) linked from the `PROGRESS.md` row.
- Stage done only when: pushed commit + green CI + `PROGRESS.md` evidence.

