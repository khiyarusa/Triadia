# Skill — Model import

- File: `skills/model-import.md` (relative to repo root).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).

## When to use

Importing 3D models (glTF/GLB first) from library, disk or agent install; normalising scale, origin,
materials and LODs.

Also use it whenever a stage doc names this skill, and stop to re-read it before improvising a different method.

## Procedure

1. Accept glTF/GLB as primary; convert others via Blender headless where pinned.
2. Normalise units to metres, origin to ground centre, forward axis documented.
3. Validate meshes: degenerate triangles, normals, UVs, material slots.
4. Generate LODs and collision proxies; compress with meshoptimizer/Draco as pinned.
5. Convert textures to KTX with correct colour space.
6. Preview in Three.js and verify identical placement in Godot Play.
7. Keep every mutation on the Command Bus with preview, Diff and Undo; record source, licence and hash for anything downloaded or installed.
8. Check the result in the real artefact (preview, Godot Play and export where relevant), fa RTL and en LTR, weak and strong presets.
9. Update `PROGRESS.md` evidence and `SOURCES.md` pins in the same commit as the work.

## Tools (pinned; verify version + licence at stage 00)

- glTF Transform
- meshoptimizer
- Draco
- KTX
- Blender headless
- Full pinned set to verify at stage 00: Godot, Three.js, Blender headless, glTF Transform, meshoptimizer, Draco, KTX, FFmpeg.
- Record exact version, licence and source URL for each tool actually used in `SOURCES.md`; never silently upgrade mid-stage.
- Godot is MIT and is the engine/export runtime — not built from scratch. Heavy logic stays in Rust; Svelte/TypeScript is UI only.

## Pitfalls

- Wrong scale/origin flooding scenes
- Texture colour-space errors (washed/dark models)
- Import that works in preview but not export
- Inventing assets/data where procedural or licensed sources are required.
- English-only copy, broken RTL shaping, or AI-sounding text.
- Claiming done from commits/CI alone without checking the running product.

## Evidence

- Screenshots/video of the real artefact in fa and en, weak and strong presets where relevant.
- Test output (property/golden/bot) linked from the `PROGRESS.md` row.
- Stage done only when: pushed commit + green CI + `PROGRESS.md` evidence.

