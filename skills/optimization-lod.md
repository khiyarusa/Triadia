# Skill — Optimization and LOD

- File: `skills/optimization-lod.md` (relative to repo root).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).

## When to use

Profiler budgets (37), LOD/instancing, texture/mesh compression, weak-system performance passes
(56).

Also use it whenever a stage doc names this skill, and stop to re-read it before improvising a different method.

## Procedure

1. Measure first with stage 37 profiler; optimise the measured bottleneck.
2. LOD chains via meshoptimizer simplification with error thresholds.
3. Instance repeated props; share materials; cap lights per preset.
4. KTX texture compression and resize per preset.
5. Auto-fixes only via Command Bus Diff/Undo, never silent deletion.
6. Benchmark regression gates in CI.
7. Keep every mutation on the Command Bus with preview, Diff and Undo; record source, licence and hash for anything downloaded or installed.
8. Check the result in the real artefact (preview, Godot Play and export where relevant), fa RTL and en LTR, weak and strong presets.
9. Update `PROGRESS.md` evidence and `SOURCES.md` pins in the same commit as the work.

## Tools (pinned; verify version + licence at stage 00)

- meshoptimizer
- Draco
- KTX
- glTF Transform
- Full pinned set to verify at stage 00: Godot, Three.js, Blender headless, glTF Transform, meshoptimizer, Draco, KTX, FFmpeg.
- Record exact version, licence and source URL for each tool actually used in `SOURCES.md`; never silently upgrade mid-stage.
- Godot is MIT and is the engine/export runtime — not built from scratch. Heavy logic stays in Rust; Svelte/TypeScript is UI only.

## Pitfalls

- Optimising without measuring
- LOD pop-in/ruined silhouettes without telling the user
- Budgets so loose weak phones still melt
- Inventing assets/data where procedural or licensed sources are required.
- English-only copy, broken RTL shaping, or AI-sounding text.
- Claiming done from commits/CI alone without checking the running product.

## Evidence

- Screenshots/video of the real artefact in fa and en, weak and strong presets where relevant.
- Test output (property/golden/bot) linked from the `PROGRESS.md` row.
- Stage done only when: pushed commit + green CI + `PROGRESS.md` evidence.

