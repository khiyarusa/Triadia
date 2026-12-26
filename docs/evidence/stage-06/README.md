# Stage 06 evidence — Deterministic Godot codegen

Real artifact: Rust `app-shell` at `127.0.0.1:43117` (data dir
`/tmp/opencode/triadia-s06`), `codegen` crate, pinned Godot
`4.8.stable.official.6b1d9928d`.

## What shipped

- **`codegen` crate** (`lib.rs`, `godot.rs`, `gdscript.rs`): IR → Godot 4.8
  project with `project.godot` (app name, main scene, input map physical
  keycodes, preset renderer mapping, clear colour), one `scenes/*.tscn` per IR
  scene (Main root, WorldEnvironment with ProceduralSkyMaterial/Sky/
  Environment, HUD CanvasLayer, IR nodes with hierarchy, meshes, PBR
  StandardMaterial3D incl. texture ExtResource, collider shapes, physics
  bodies, lights, audio, scripts), typed GDScript templates for player
  controller / third-person camera / moving platform / collectible / goal /
  checkpoint / patrol enemy / bilingual fa-en HUD with embedded IR strings and
  bundled Vazirmatn font, `mapping.json` (entity UUID ↔ node path/type/script/
  behaviors + asset `res://assets/...` paths), generated-code header,
  LF-only text, deterministic BTree traversal/fixed float formatting.
- **Incremental codegen**: `.triadia/codegen-cache.json` keyed by
  `CODEGEN_VERSION + ir::scene_hash + asset signature`; unchanged scenes with
  existing files are skipped, changed scenes regenerate, stale scene/asset
  files cleaned, and deleting `generated/` regenerates byte-identical output.
- **Errors**: `CodegenError` fa/en with entity id + IR path + suggestion; IR
  validation errors short-circuit before writing.
- **App-shell route** `POST /api/projects/:id/codegen` (writes
  `generated/godot/`), smoke-tested; **CI job** `godot-headless` caches the
  pinned Godot binary (`scripts/fetch-godot.sh --binary-only`) and runs the
  headless codegen suite with `TRIADIA_REQUIRE_GODOT=1`.
- **Docs**: `docs/CODEGEN.md` (node mapping, resources, GDScript conventions,
  determinism rules, cache, validation, known gaps).

## Evidence artifacts

- `codegen-run1.json` / `codegen-run2.json` (`generatedHash`
  `c6f4e2893932643c…`, 13 files, main
  `res://scenes/scene_12e9758e_e6c3_5257_9e74_5b4ee7274838.tscn`).
- `golden-rerun.diff` — **empty diff** (`diff-exit=0`) between the first
  generated tree and a full delete-and-regenerate tree; hashes in
  `generated-files.sha256` (13 files).
- `codegen-run3-incremental.json` — second run with existing files:
  `regeneratedScenes=0`, `skippedScenes=1`, same `generatedHash`.
- `headless-import.log` — pinned Godot `--headless --path <gen> --import`,
  `import-exit=0`, zero `ERROR:`/`SCRIPT ERROR` lines (Vazirmatn font imported).
- `headless-scene-run.log` — pinned Godot `--headless --path <gen>
  --quit-after 20`, `run-exit=0`, zero errors/script errors.
- `tests.log` — workspace tests: codegen 9/9 (golden byte-for-byte, rerun
  empty diff, node-order invariance, incremental cache, invalid IR fa/en
  entity error, preset renderers + asset references, headless import+run),
  asset-pipeline 15/15, IR 12/12, Command Bus 20/20, agent-tools 3/3,
  app-shell smoke incl. codegen route + incremental skip.
- `licence.log` — licence policy ok (120 crates, 96 npm packages) + pins.
- Golden fixture tree: `crates/codegen/fixtures/golden_slice/` (13 files:
  `project.godot`, scene `.tscn`, 8 scripts, 2 font files, `mapping.json`).

## Real-artifact checks

- Generated `project.godot` contains input actions with physical keycodes
  (`move_forward` W/Up, `move_back` S/Down, `move_left` A/Left, `move_right`
  D/Right, `jump` Space, `run` Shift, `restart` R), renderer
  `renderer/rendering_method="mobile"` for balanced, `gl_compatibility` weak,
  `forward_plus` ultra (golden tests).
- Generated `.tscn` contains CharacterBody3D (player), Camera3D, Area3D
  collectibles/goal/checkpoint, StaticBody3D ground/ramp/stairs,
  AnimatableBody3D moving platform, RigidBody3D crates, DirectionalLight3D
  sun, WorldEnvironment, HUD, MeshInstance3D + CollisionShape3D children.
- App-shell boots clean and smoke test reopens project, runs commands/undo,
  asset routes and codegen route with green assertions.

## Known gaps (stated plainly)

- Imported glTF/GLB model assets are copied to `res://assets/<hash>.<ext>` and
  listed in mapping, but IR v1 has no model-instance component, so they are
  not auto-instanced in generated scenes yet; primitive mesh components drive
  scenes. Animation hooks/placeholder rig and full playable slice tuning are
  stage 07.
- Ramp/plane use the same box-slab approximation as Three.js preview
  (`docs/PREVIEW-PARITY.md`).
- Screenshots: no UI changed in this stage; Godot Play screenshots begin in
  stage 07/08.
