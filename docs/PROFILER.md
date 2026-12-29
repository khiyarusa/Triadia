# PROFILER.md — profiler, preset budgets and weak-system fixes (stage 37)

Stage 37 makes performance visible and actionable in one place. Rust core
(`ir::profiler`), the Three.js preview (`SceneCanvas` + `ProfilerOverlay`) and
Godot Play (`live_tweaks.gd` perf overlay) report the same metric set:

**FPS · frame time (ms) · draw calls · triangles · texture MB · entity count**
(+ instance count in the panel).

## Budget table (locked here, rationale)

| Metric | Weak (low-end phone / old iGPU) | Balanced (mid phone / PC) | Ultra (flagship / strong PC) |
|---|---|---|---|
| Triangles / scene | 250,000 | 750,000 | 2,500,000 |
| Draw calls / frame | 120 | 300 | 800 |
| Texture memory | 4 MB | 32 MB | 128 MB |
| Entities / scene | 300 | 900 | 2,500 |
| Lights / shadow lights | 4 / 0 | 8 / 2 | 16 / 4 |
| Live particles | 250 effective (500 × 0.5) | 2,000 | 8,000 |
| Target FPS | 30 | 60 | 60 |

The first six rows come from `ir::graphics::effective_budget` /
`effective_graphics` and `ir::profiler::{entity_limit, material_texture_budget}`.
Rationale: weak targets 720p-class mobile GPUs with forward-compatible
renderer (no shadows, 4 lights, 512 px textures); balanced targets mid-range
phones/laptops (2 shadow casters, 1024 px textures, FXAA); ultra targets
desktops/flagships (MSAA, 2048 px textures, full shadows). Full engine preset
table lives in docs/GRAPHICS.md.

## Traffic lights and report

`ir::profiler::analyze_profiler(project, scene_id, target_preset, runtime)`
returns `ProfilerReport`:
- `recount` — independent scene recount (`recount_scene`: visible entities,
  mesh triangles + terrain, draw calls = non-instanced meshes×2 + instanced
  groups, material + terrain texture bytes, lights/shadows/particles/meshes/
  materials/instancedGroups).
- `rows` — one `BudgetRow` per metric with actual/limit/unit/percent/status:
  **green ≤ 80%**, **amber 80–100%**, **red > 100%** (runtime FPS row is
  inverted: green ≥ target, amber ≥ 80% target, red below). Each row carries
  plain fa/en guidance.
- `overall` (`green`/`amber`/`red`) and `within_budget` (no red).
- `runtime` + `runtimeComparison` when runtime metrics are supplied; rows add
  `runtimeFps` and `runtimeFrameMs`.
- `fixes` — one-click `ProfilerFix` list with kind
  `light_limits | lod | texture_resize | instancing`, labels fa/en, node ids
  and Command Bus JSON commands.
- `benchmark` — deterministic signature `{sceneId, preset, entities,
  triangles, drawCalls, textureBytes, instancedGroups, sceneHash}`.

Authoring warnings: existing `OVER_BUDGET_*` validation warnings from stage 14
plus `PROFILE_ENTITIES_OVER` and `PROFILE_TEXTURE_OVER` from
`validate_profiler` (warnings only, never silent blocks). Export keeps the
licence/provenance gate; budget overages are warnings shown in UI and logs.

## One-click fixes (all undoable)

- **LOD / decimation**: terrain resolution reduction (from graphics audit)
  and sphere/capsule → cylinder simplification via Command Bus
  `setComponentField` on `mesh.shape`; particle amount scaling uses
  `setComponentField`.
- **Light limits**: disable extra lights (`setVisible`), turn off extra
  shadow casters (`setComponentField` light.shadows).
- **Texture resize**: listed per textured node with the preset pixel cap;
  applied through the existing material downscale flow (`POST
  /api/projects/:id/materials/downscale`, which installs a resized
  content-addressed texture and updates material slots through Command Bus,
  Undo-able). If already within cap it reports `already_within_preset_cap`.
- **Instancing**: repeated identical mesh+material nodes (≥3) get a
  deterministic `instanced:<hash>` tag through Command Bus `setTags`. Godot
  codegen groups tagged nodes into `mapping.json.procgen.groups` and emits
  `ProcGenRuntime` MultiMeshInstance3D instances; individual nodes stay in IR
  but hidden in the scene. Recount treats an instanced group as one draw call
  instead of 2 per mesh, so draw calls drop after the fix.

`POST /api/projects/:id/profiler/fix/apply {sceneId, targetPreset, fixId}`
applies one fix as a single Command Bus transaction (Diff + Undo); Undo
restores the exact prior hash.

## APIs and UI

- `GET /api/projects/:id/profiler?sceneId=&targetPreset=&source=&fps=&
  frameMs=&drawCalls=&triangles=&entities=&textureBytes=` → report, issues,
  entity limits, runtime tolerance constants.
- `POST /api/projects/:id/profiler/fix/apply` → apply one non-texture fix.
- `POST /api/projects/:id/profiler/compare {preview, play}` → documented
  preview-vs-Play agreement check (`compare_samples`).
- `Profiler` / «پروفایلر» panel: live metrics, traffic-light rows with fa/en
  guidance, target preset selector, overlay toggle, one-click fix buttons,
  authoring warnings and downloadable benchmark signature.
- `ProfilerOverlay`: compact top-left overlay with status dot, FPS, frame ms,
  draw calls, triangles, texture MB and entities; visible in editor preview.
- Godot Play (`--perf-overlay=1`): prints `TRIADIA_PERF:fps=..:frame_ms=..:
  draw_calls=..:triangles=..:texture_mb=..:entities=..:mem_mb=..` and shows a
  matching label.

## Preview vs Play tolerance

`compare_samples(preview, play)` uses documented tolerances: triangles 50%,
draw calls 50%, texture memory 60% after allowing +10 MB Godot engine/UI
texture baseline (`PLAY_TEXTURE_OVERHEAD_BYTES`), entities 50% after allowing
+120 engine nodes (`PLAY_ENTITY_OVERHEAD`). On moz1's heavy slice scene the
real preview vs Play comparison measured triangle delta 43.3%, draw-call
delta 36.5%, texture delta 0% (within engine baseline), entities 0% — within
tolerance.

## Regression scenes in CI

`crates/ir/tests/profiler_tests.rs` locks fixed benchmarks tracked by
`cargo test` in CI: the slice project under weak preset (≤80 entities,
≤20,000 triangles, ≤120 draw calls) and procedural city seed 42 size 72 m
density 1.0 on weak (≤120 entities, ≤100,000 triangles, ≤250 draw calls),
plus deterministic benchmark signature checks.
