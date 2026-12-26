# Skill — Materials and textures

- File: `skills/materials-textures.md` (relative to repo root).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).

## When to use

Material/shader graph (stage 44), water/weather surfaces (45), texture pipeline and preset
fallbacks.

Also use it whenever a stage doc names this skill, and stop to re-read it before improvising a different method.

## Procedure

1. Author materials in material IR; compile to Godot shader and Three.js material.
2. Textures via KTX; document sRGB vs linear per slot.
3. Cost-meter every material against stage 37 budgets.
4. Provide Compatibility-renderer fallbacks with honest warnings.
5. Golden-render fixed scenes preview vs Play.
6. fa/en node names and sentence summaries.
7. Keep every mutation on the Command Bus with preview, Diff and Undo; record source, licence and hash for anything downloaded or installed.
8. Check the result in the real artefact (preview, Godot Play and export where relevant), fa RTL and en LTR, weak and strong presets.
9. Update `PROGRESS.md` evidence and `SOURCES.md` pins in the same commit as the work.

## Tools (pinned; verify version + licence at stage 00)

- KTX
- Three.js
- Godot shaders (Forward+/Mobile/Compatibility)
- Full pinned set to verify at stage 00: Godot, Three.js, Blender headless, glTF Transform, meshoptimizer, Draco, KTX, FFmpeg.
- Record exact version, licence and source URL for each tool actually used in `SOURCES.md`; never silently upgrade mid-stage.
- Godot is MIT and is the engine/export runtime — not built from scratch. Heavy logic stays in Rust; Svelte/TypeScript is UI only.

## Pitfalls

- Preview-only beauty absent in export
- Raw shader errors shown to beginners
- Materials destroying weak-GPU frame rate silently
- Inventing assets/data where procedural or licensed sources are required.
- English-only copy, broken RTL shaping, or AI-sounding text.
- Claiming done from commits/CI alone without checking the running product.

## Evidence

- Screenshots/video of the real artefact in fa and en, weak and strong presets where relevant.
- Test output (property/golden/bot) linked from the `PROGRESS.md` row.
- Stage done only when: pushed commit + green CI + `PROGRESS.md` evidence.

