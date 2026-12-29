# Stage 34 evidence — procedural generation: city, forest, rooms

All artefacts come from the running editor/server (`app-shell` + `ui/dist`) on
moz1 with real Command Bus generate/confirm transactions, real Three.js
viewport FPS overlay, and real Godot 4.8 headless multimesh self-test.

## What was built

- **Rust generators** (`crates/ir/src/procedural.rs`): deterministic
  splitmix64 city (ground, road grid, buildings with roofs/colliders, street
  lamps + omni lights), forest (grass ground/collider, path, trees with
  trunk+canopy/collider, rocks) and room (floor/ceiling, walls with seed
  doorway + lintel/mat, furniture grid with colliders, ceiling lights).
  Every item is a normal editable IR node grouped under a root `Group`.
- **Seeds, params, caps**: validated `ProcParams` (strict bilingual errors,
  irrelevant params normalised per generator); preset caps weak 70/45/60k,
  balanced 180/120/180k, ultra 450/320/500k nodes/instances/triangles with
  bilingual cap warnings and `PROCGEN_BUDGET` validation error.
- **Instancing**: repeated props tagged `proc_instance` plus
  `ProcInstanceGroup` metadata; Godot codegen emits `mapping.json.procgen`
  and autoload `scripts/procgen_runtime.gd` creating real
  `MultiMeshInstance3D` nodes; corresponding scene nodes stay hidden but
  keep colliders; `--procgen-test=1` headless marker.
- **Command Bus**: `generateProc` (broad confirmation), `setProcBatchLocked`,
  `deleteProcBatch` (refuses locked), internal `restoreProcGenSnapshot`
  inverse; locked batches survive regeneration; canonical batch sorting makes
  repeating same seed/params yield identical project hash.
- **UI** (`ProcgenPanel.svelte`, fa RTL + en LTR): type tabs, seed/params,
  replace-unlocked toggle, active preset cap note, confirm dialog with Diff,
  batch cards with lock/unlock, regenerate, delete, stats and warnings.
- **Agent tools**: scene + catalogue `generate_city`, `generate_forest`,
  `generate_rooms` (Broad, destructive tier, 12 tokens, same parameters,
  preview/Diff/Undo); docs updated in `docs/PROCEDURAL.md` and docs/14.

## Evidence files

- `ui-flow.log`, `console.log`: weak project (cap 70/45/60000) city seed 42
  nodes 54/instanced 5/1180 tris, forest seed 7 nodes 18/16/5208 tris (6
  trees, 4 rocks), room seed 3 nodes 20 (9 furniture); lock city batch then
  regenerate forest seed 8 kept locked city and replaced unlocked forest
  (batches 3); delete unlocked forest + API undo restored exact hash; ultra
  project city seed 42 nodes 116/5 instanced/1924 tris (49 buildings), forest
  seed 7 nodes 50/48 instanced/10488 tris (21 trees, 6 rocks), room seed 3
  nodes 22/11 furniture; viewport FPS chip real values (weak 5/2 FPS, ultra
  2/1/0 FPS software swiftshader); console errors 0 (expected 409 before
  confirm = 8).
- `determinism.log`: repeated ultra forest seed 7 apply hash `f7f426b0b4ab`
  unchanged; fresh project city seed 42 same batch stats (`cd596f8c…`);
  preview read-only hash unchanged; unconfirmed 409 `CONFIRMATION_REQUIRED`;
  destructive tier off -> 403 `TIER_DENIED`; weak caps verified.
- `agent-path.log`: same API preview/confirm/tier/cap evidence from the
  running server.
- `screenshots/stage-34-*.png` (21 files): panel empty fa, confirm dialogs,
  city/forest/room at weak and ultra in fa RTL and en LTR, forest-regenerate
  confirm, locked panel (copied in `docs/evidence/stage-34/`).
- `tests.log`: `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green (113 ok result lines, 0 failed): IR
  `procedural_tests` determinism/editable/caps/validation + proptest random
  params in preset caps; Command Bus `stage34_tests` confirm gate, Undo/Redo
  exact, same-seed hash, lock preserve, locked delete refusal, repeat-order
  hash, proptest sequences Undo/Redo; Codegen `stage34_tests` deterministic
  mapping/MultiMesh script/hidden instance nodes + headless Godot
  `TRIADIA_PROC_READY ... batches=2` / `TRIADIA_PROC_DONE`; App-shell
  `stage34_tests` HTTP scene tools/catalogue/preview/confirm/weak caps/Undo/
  tier deny; all prior suites green.
- `ui-check.log` 0 errors (122 warnings), `ui-test.log` 26/26,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK.

## Known gaps

- Generated buildings/rooms are primitive-box constructs (no facade windows
  or doors that open); forest path is a straight strip, not a spline.
- Single-room generator only (no multi-room floor plans); furniture is boxes.
- `MultiMeshInstance3D` is built at runtime by `procgen_runtime.gd` from
  mapping metadata rather than exported as a baked .tres; individual
  `proc_instance` nodes stay hidden in Godot but editable in IR.
- moz1 software GL/SwiftShader FPS numbers are floors; real GPU targets are
  higher. Godot Play screenshot frames were not captured for stage 34; the
  real Godot headless selftest + deterministic codegen + UI viewport cover
  the artefact.
