# Stage 10 evidence — terrain sculpt and paint

Real artifact: Rust `app-shell` at `127.0.0.1:43114` (data dir
`/tmp/opencode/triadia-s10`), slice project `proj-…` on weak preset, Svelte UI
in headless Chromium (SwiftShader WebGL), pinned Godot
`4.8.stable.official.6b1d9928d` under Xvfb OpenGL3.

## What shipped

- IR `Scene.terrain` (`crates/ir/src/terrain.rs`): id, authored resolution
  16..128, extent, height scale, compressed zlib+base64 heightmap (f32,
  BLAKE3 content hash), splat (u8×layers normalised per cell), hole mask
  (u8), 1..8 layers (CC0 texture asset id, colour, tiling, normal detail,
  roughness, scatter kind), seed and scatter settings. Omitted when absent so
  previous canonical hashes/fixtures stay identical. Validation codes for
  corrupt grids, layer/asset refs and preset budget warnings.
- Deterministic Rust brush engine: raise/lower/smooth/flatten/ramp with
  falloff, strength, mirror-X symmetry; paint add/erase with renormalisation;
  hole brush; flatten-for-building pads (centre or entity with blend ring);
  seeded hills/canyon/island generators with deterministic thermal erosion;
  slope/height auto-paint; deterministic grass/rock scatter hook; resolution
  resample; layer reordering by id; preset budget meter with fa/en warnings.
- Command Bus: `createTerrain`, `deleteTerrain` (broad), `terrainSculpt`,
  `terrainPaint`, `terrainHoleBrush`, `terrainFlattenPad`, `terrainGenerate`
  (broad), `terrainSetLayers`, `terrainAutoPaint` (broad),
  `terrainSetResolution` (broad), `terrainSetScatter`; internal tile-delta
  inverses (`restoreTerrain`, `terrainRestoreGrid`) rejected from UI/agent.
  Sculpt/paint/hole/pad inverses carry only dirty 8×8 tiles; strokes coalesce
  to one undo entry; every inverse restores the exact prior project hash.
- Agent tools catalogued fa/en with costs/confirmation classes:
  `terrain_create`, `terrain_generate` (broad), `terrain_sculpt`,
  `terrain_paint`, `terrain_flatten_pad`, `terrain_auto_paint` (broad),
  `terrain_set_layers`.
- Three.js editor preview: terrain rendered in dirty 8×8-sample tiles (only
  changed tiles rebuilt), live palette-blended layers, brush ring cursor,
  raycast brush strokes sent with a stroke coalesce key, holes respected.
- Terrain rail panel fa/en: create, budget/texture-memory/scatter/hash
  readouts, brush tools and controls, ramp, paint layers, hole brush, flatten
  pad, layer editor with installed CC0 textures, generator/erosion, auto-paint,
  scatter, resample/delete; confirmation modal for broad actions.
- Godot codegen: `scripts/terrain.gd` on a `TerrainGround` StaticBody3D with
  packed effective-resolution data, `ArrayMesh` + 8-layer splat
  `ShaderMaterial` (albedo textures/tiling/roughness/normal detail),
  exact-match `ConcavePolygonShape3D` collision, walkable `NavigationMesh`
  polygons excluding holes, `height_at()`, `scatter_points()`/summary;
  `mapping.json` terrain block; weak caps 128→32, balanced→64, ultra→128.
- API: `GET /api/projects/:id/terrain?sceneId=…` decoded grids, layers,
  budget, warnings, scatter preview.
- Docs: `docs/TERRAIN.md`, plus IR/Commands/Codegen notes.

## Real artifact results

- UI flow (`ui-flow.log`): created terrain via UI on weak preset (authored 64
  -> effective 32), generated hills seed 21 amplitude 0.8 erosion 2 through
  the confirmation modal, auto-painted from slope/height, sculpted with a
  real pointer drag (one coalesced undo entry; UI undo restored exact
  pre-stroke hash, UI redo restored exact post-stroke hash), painted rock
  layer with a real drag (splat hash changed, scatter rock count rose), stamped
  a flatten pad, edited layer section, flattened a pad under Player.
- Editor console: no errors; 2 expected HTTP 409 confirmation challenges.
- Agent path (`agent-path.log`): `terrainAutoPaint` preview showed fa/en Diff
  («رنگ و لایه‌های زمین تغییر می‌کنن» / `Terrain paint and layers change`);
  unconfirmed agent commit returned 409 `CONFIRMATION_REQUIRED` with fa/en
  copy and hash unchanged; confirmed commit with actor agent tool
  `terrain_auto_paint` cost 10 recorded in the audit modal (`terrain-agent-audit-fa/en.png`)
  and undo restored the exact pre-agent hash.
- Godot Play (`terrain-play-fa/en.png`, `godot-play-*.log`): exit 0, zero
  errors, 1280×720 real rendered terrain with slice scene and bilingual HUD;
  numeric parity (`terrain-parity.log`): headless test mesh faces 7911 ==
  collision faces 7911 == mapping triangles; nav polygons 7911 (non-zero);
  `height_at(0,0)=3.271 m` matches the IR sculpt; rock scatter points 102
  with painted layer; `scatter_summary` grass=512.
- Weak-profile timing (`performance.log`): UI create terrain 5.4 s incl.
  SwiftShader render; sculpt drag stroke 16.7 s wall on moz1 software GL
  (multi-dab coalesced); codegen 27–30 ms; Godot Play capture 14.6 s fa /
  13.3 s en incl. startup; weak terrain 1922/4096 triangles.
- Tests (`tests.log`, `ui-test.log`): full workspace green with
  `TRIADIA_REQUIRE_GODOT=1` — IR 12 + terrain 9 + stage10 ir 6, Command Bus
  20 + stage10 8 (inverse exact hash, tile-delta inverses, coalesced strokes,
  broad confirmations, corrupt tiles, proptest undo/redo), codegen 9 + stage07 2 + stage08 1 + stage09 2 + stage10 2 (determinism, preset caps, headless
  Godot runtime), asset-pipeline 15, agent-tools 3, app-shell 23 lib + route
  tests incl. stage10 HTTP (decoded route, preview diff, agent confirmation,
  undo exact hash, tool catalogue); UI check 0 errors, 22/22 vitest, build OK.
- Licence (`licence.log`): 120 crates / 96 npm packages, pins verified.

## Screenshots (fa/en)

`terrain-create-fa/en`, `terrain-editor-fa/en`, `terrain-confirm-fa`,
`terrain-generated-fa/en`, `terrain-sculpt-fa/en`, `terrain-paint-fa/en`,
`terrain-pad-fa/en`, `terrain-layers-fa/en`, `terrain-play-fa/en`,
`terrain-agent-audit-fa/en`; copies under `screenshots/stage-10-*.png`.

## Known gaps / honest notes

- Scatter hook renders data/points and Godot `scatter_points()`; actual
  scattered grass/rock mesh rendering is deepened in stage 26 as planned.
- Three.js preview blends layer colours (and per-layer normal/roughness data
  carried in IR); Godot Play shader applies per-layer albedo textures, tiling,
  roughness and normal-detail modulation.
- UI Play screenshots have no external CC0 ground texture installed in this
  project (flat-colour PBR tint); texture asset references are supported and
  validated when present in the project library.
- No GPU on moz1; weak-profile measurement is software SwiftShader/llvmpipe.

Next stage: 11.
