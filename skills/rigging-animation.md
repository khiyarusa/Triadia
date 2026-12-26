# Skill — Rigging and animation

- File: `skills/rigging-animation.md` (relative to repo root).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).

## When to use

Character rigs, skinning, animation clips, retargeting, ragdoll setup (stage 46) and animation state
machines.

Also use it whenever a stage doc names this skill, and stop to re-read it before improvising a different method.

## Procedure

1. Validate skeleton naming/retarget map on import; report mismatches plainly.
2. Normalise clip frame rate, root motion and looping flags in IR.
3. Blend trees/state machines authored visually, compiled to Godot.
4. Ragdoll wizard derives bodies/joints from rig with limits.
5. Budget bone counts and per-frame cost per preset.
6. Golden poses/frames compared preview vs Play.
7. Keep every mutation on the Command Bus with preview, Diff and Undo; record source, licence and hash for anything downloaded or installed.
8. Check the result in the real artefact (preview, Godot Play and export where relevant), fa RTL and en LTR, weak and strong presets.
9. Update `PROGRESS.md` evidence and `SOURCES.md` pins in the same commit as the work.

## Tools (pinned; verify version + licence at stage 00)

- Blender headless for fixes/conversion
- glTF Transform
- Godot AnimationTree
- Full pinned set to verify at stage 00: Godot, Three.js, Blender headless, glTF Transform, meshoptimizer, Draco, KTX, FFmpeg.
- Record exact version, licence and source URL for each tool actually used in `SOURCES.md`; never silently upgrade mid-stage.
- Godot is MIT and is the engine/export runtime — not built from scratch. Heavy logic stays in Rust; Svelte/TypeScript is UI only.

## Pitfalls

- Retargeting that silently twists limbs
- Root-motion double movement
- Ragdoll without joint limits (spaghetti)
- Inventing assets/data where procedural or licensed sources are required.
- English-only copy, broken RTL shaping, or AI-sounding text.
- Claiming done from commits/CI alone without checking the running product.

## Evidence

- Screenshots/video of the real artefact in fa and en, weak and strong presets where relevant.
- Test output (property/golden/bot) linked from the `PROGRESS.md` row.
- Stage done only when: pushed commit + green CI + `PROGRESS.md` evidence.

