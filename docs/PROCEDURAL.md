# PROCEDURAL.md — seeded procedural generation (stage 34)

Stage 34 adds deterministic generators in the Rust core for three editable
places: **city**, **forest** and **room**. Every generated object is a normal
IR node with `Mesh`/`Material`/`Collider`/`RigidBody`/`Light` components,
grouped under a root `Group` node and tagged `procgen`, `procgen:<type>`,
`proc_batch:<batchId>`. Users can hand-edit any entity afterwards; nothing is
baked-only geometry.

## Parameters and validation

`ir::procedural::ProcParams` (all validated; invalid values rejected
bilingually, never silently clamped):

| Field | Range | Used by |
|---|---|---|
| `seed` | 0..999999999 integer | all |
| `size` | 12..200 m | city, forest (area extent) |
| `density` | 0.1..1.0 | all |
| `floors` | 1..8 | city (building height) |
| `width` / `depth` | 4..40 m | room |
| `height` | 2.2..6.0 m | room |

Parameters irrelevant to the chosen generator are normalised to defaults
before hashing/generation, so a forest generated after a city does not depend
on hidden city fields.

## Generators

- **City**: ground slab with collider, road grid sized from density, building
  boxes with distinct roof slabs, colliders and rigid bodies, street-lamp
  poles (instanced) and up to 4 omni street lights.
- **Forest**: grass ground with collider, central path, deterministic trees
  (trunk cylinder + cone canopy, collider on trunk), rocks (sphere with
  collider); repeated tree/rock props carry `proc_instance` and are recorded
  as `ProcInstanceGroup`s for multimesh rendering.
- **Room**: floor/ceiling, three solid walls plus a front wall split around a
  seed-placed doorway, door lintel + mat, furniture grid (table, chair, shelf,
  bed, rug with colliders) and 1–2 ceiling omni lights.

All generators use a local splitmix64 RNG seeded from `seed`; same
seed + params + preset => byte-identical nodes/batches on every platform.

## Presets, caps and instancing

`preset_caps(preset)` limits each batch:

| Preset | max nodes | max instanced props | max estimated triangles |
|---|---|---|---|
| weak | 70 | 45 | 60,000 |
| balanced | 180 | 120 | 180,000 |
| ultra | 450 | 320 | 500,000 |

The builder stops at the cap, records a bilingual `warningsFa/En` line and
`PROCGEN_CAPPED` validation warnings; validation errors `PROCGEN_BUDGET` if a
batch ever exceeds its preset cap. `ProcBatch` stores `stats` (nodes,
instanced, buildings, trees, rocks, furniture, estimated triangles) and
`instanceGroups` (shape, size, colour, transforms).

Godot codegen writes `mapping.json.procgen` and `scripts/procgen_runtime.gd`
autoload `ProcGenRuntime`: it creates real `MultiMeshInstance3D` nodes from
the instance groups at runtime. The corresponding editable scene nodes tagged
`proc_instance` are emitted `visible = false` (colliders still active), so IR
editing and instanced rendering coexist. `--procgen-test=1` prints
`TRIADIA_PROC_READY ...` and `TRIADIA_PROC_DONE` for headless checks.

## Commands, locking and Undo

All mutations go through the Command Bus:

- `generateProc { generator, seed, params, replaceUnlocked }` — broad change
  (requires confirmation). With `replaceUnlocked` (default true) removes
  earlier **unlocked** batches of the same generator and inserts the new one;
  locked batches are preserved. Batch/node ids are deterministic, and batches
  are canonically sorted for hashing, so repeating the same seed/params yields
  the same project hash.
- `setProcBatchLocked { batchId, locked }` — lock/unlock a batch.
- `deleteProcBatch { batchId }` — delete an unlocked batch and its nodes
  (locked batches refuse with `PROCGEN_BATCH_LOCKED`).
- `restoreProcGenSnapshot` (internal inverse) restores scene + procedural
  config exactly, so Undo of any command restores the prior hash.

`Project.procedural` (`ProcGenConfig { batches }`) is skip-default so older
projects stay byte-identical. Validation checks duplicate batch ids, generator
names, seed range, params, root/node references, preset caps and warnings.

## UI and agent tools

The `Procedural` / «رویه‌ای» rail panel (fa RTL + en LTR) has type tabs
(city/forest/room), seed and parameter fields, replace-unlocked checkbox,
active preset cap line, Generate button (Confirm dialog shows Diff summary),
batch list with lock/unlock, regenerate (seed+1) and delete actions, stats,
instance-group count and cap warnings. The viewport FPS chip is visible in
screenshots.

Agent scene tools `generate_city`, `generate_forest`, `generate_rooms`
(confirmation `broad`, destructive permission tier, 12 tokens, same
parameters, replaceUnlocked default true) are exposed in both the scene tool
registry (`/api/projects/:id/agent/tools`) and agent catalogue
(`/api/agent/tools`), and validate arguments strictly in Rust.
