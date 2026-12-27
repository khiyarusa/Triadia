# TERRAIN — heightmap sculpt and paint (stage 10)

Terrain is an optional `scene.terrain` document in the single IR. The editor
preview, Godot Play, collision, navigation and scatter all derive from that
one document; nothing is edited outside the Command Bus.

## Data model

`Terrain` (camelCase JSON under `scenes[].terrain`, omitted when absent so
earlier canonical hashes stay byte-identical):

- `resolution` — square sample count per side, 16..128, authored default 64.
- `size: [x, z]` — world extent in metres, centred on the scene origin.
- `heightScale` — normalised height -1..1 maps to ± `heightScale` metres.
- `heightmap` — compressed asset: `EncodedGrid` `{ encoding: "f32le-zlib-b64",
  width, height, channels: 1, data, hash }`. `data` is base64 of zlib-
  compressed little-endian f32 heights; `hash` is BLAKE3 of the raw payload.
  Corrupt or hash-mismatched grids fail validation with fa/en `TERRAIN_CORRUPT`.
- `splat` — compressed u8 grid, channels = number of layers, weights 0..255
  interleaved per cell, normalised so each cell sums to 255.
- `holes` — compressed u8 0/1 grid per sample; any triangle touching a hole is
  removed from the mesh, collision and navigation.
- `layers` — 1..8 `TerrainLayer` entries: id, fa/en name, optional
  `textureAssetId` from the installed CC0 asset library, tint/base colour,
  `tiling`, `normalDetail` 0..1, `roughness` 0..1, `scatterKind`
  (`grass`, `rock`, `sand` or empty).
- `seed` and `scatter { enabled, grassDensity, rockDensity, seed }`.

## Brush math (Rust core, deterministic)

Sample spacing `dx = size.x / (resolution - 1)`, `dz = size.y / (resolution - 1)`.
A dab has world centre `[x, z]`, radius 0.05..64 m, strength 0..2, falloff
0..1 and `mirrorX`. Weight for a sample at distance `d`:

```
t = d / radius                 (mirrorX takes min for centre and -centre.x)
w = (1 - t²)^(1 + 3·falloff)   for t < 1, else 0
```

- **raise / lower**: `h = clamp(h ± strength·w, -1, 1)` per dab.
- **smooth**: `h += (avg3x3(h) - h) · clamp(strength·w, 0, 1)` using the
  pre-dab snapshot so result is order-stable.
- **flatten**: `h += (target - h) · clamp(strength·w, 0, 1)`.
- **ramp**: projects each sample onto segment start→end, blends towards the
  linearly interpolated height with `falloff_weight(dist/width) · strength`.
- **paint**: per cell, target weight 1 (or 0 when erasing); `new = old +
  (target - old)·alpha` with `alpha = clamp(w·strength·opacity, 0, 1)`;
  other layers renormalise proportionally (or fall back to the first layer).
- **holes**: samples with `w >= 0.5` are marked/cut or filled.
- **flatten pad**: core disc `d <= radius` fully flat, smoothstep blend ring
  out to `radius + blendRadius`. When a node is given, its world x/z and
  height position the pad.

Height edits are quantised to f32 and re-encoded; identical strokes on
identical data produce byte-identical IR hashes. Stroke undo is coalesced by
the Command Bus (`coalesceKey`), one drag = one undo step. Sculpt/paint/hole
inverse commands carry only dirty 8×8 tiles (`TerrainRestoreGrid`,
base64 raw f32/u8 tile payloads), never a full grid copy. History keeps
compressed terrain payloads and is capped at 64 entries.

## Generators, auto-paint and scatter

- Seeded value-noise fBm generators: `hills`, `canyon` (meandering wall
  profile), `island` (radial falloff). Optional deterministic thermal erosion
  passes (talus 0.055, rate 0.22, up to 64 passes). Same seed + params =
  same height hash.
- Auto-paint: slope from height gradient in metres; `slope >= threshold` →
  rock layer, `height <= waterLevel` → sand, otherwise grass. One click or
  agent tool, broad confirmation inside the same Command Bus transaction.
- Scatter hook: deterministic cell sampling `hash(cell, seed) < weight ×
  density × 0.5` for layers whose `scatterKind` matches `grass` or `rock`;
  points sit at the sampled surface height. Rendering of scattered meshes is
  deepened in stage 26; stage 10 exposes `scatter_points()` in Godot and the
  counts in the panel.

## Commands (all through the Command Bus)

`createTerrain`, `deleteTerrain` (broad), `terrainSculpt`, `terrainPaint`,
`terrainHoleBrush`, `terrainFlattenPad`, `terrainGenerate` (broad),
`terrainSetLayers`, `terrainAutoPaint` (broad), `terrainSetResolution`
(broad), `terrainSetScatter`; internal inverses `restoreTerrain` and
`terrainRestoreGrid` are rejected from UI/agent callers.

## Presets and budgets

| Preset | Effective cap | Max triangles | Max terrain texture memory |
|---|---|---|---|
| weak | 32 samples | 4,096 | 4 MB |
| balanced | 64 samples | 10,000 | 32 MB |
| ultra | 128 samples | 40,000 | 128 MB |

Authored resolution is preserved; weak/balanced render, collision, navigation
and export at the capped effective resolution (heights resampled
deterministically, splat/holes nearest sampled). Texture memory estimates
256/512/1024-side layers × 4 bytes per layer at weak/balanced/ultra. Over-
budget terrain emits explicit fa/en `OVER_BUDGET_TERRAIN` validation warnings
and panel warnings instead of silent downgrade.

## Godot mapping

Codegen attaches `scripts/terrain.gd` to a `TerrainGround` StaticBody3D when a
scene has terrain. The `.tscn` carries base64 raw heights, splat and holes
at the preset's effective resolution plus layer colours, tiling, roughness,
normal detail, texture paths and scatter settings. On `_ready()`:

- builds an `ArrayMesh` (skipping hole triangles) with smooth normals and
  `UV` grid coordinates; a `ShaderMaterial` blends up to 8 albedo textures
  using two RGBA splat textures (layers 0–3 and 4–7), applies per-layer tiling,
  roughness, and a normal-detail roughness modulation;
- creates a `ConcavePolygonShape3D` from the exact same mesh faces, so
  collision matches the visual surface (verified face-for-face in the
  headless Godot test);
- builds a `NavigationRegion3D` whose `NavigationMesh` polygons are the
  walkable triangles (normal Y ≥ cos 45°) excluding holes;
- exposes `height_at(x, z)`, `scatter_points(kind, limit)` and
  `scatter_summary()`.

`mapping.json` includes a `terrain` block per scene with authored/effective
resolution, triangle count, height hash and layer texture paths.

## Evidence and verification

- Rust: `crates/ir/tests/terrain_tests.rs` (compressed grids, brush math,
  paint normalisation, layers, flatten pad, generators/erosion, auto-paint,
  scatter, preset budgets, resample, proptest determinism),
  `crates/command-bus/tests/stage10_tests.rs` (every inverse exact-hash,
  tile-delta inverses, coalesced strokes, confirmations, corrupt tiles,
  proptest undo/redo), `crates/codegen/tests/stage10_tests.rs` (determinism,
  preset caps, headless Godot mesh/collision/nav/scatter checks) and
  `crates/app-shell/tests/stage10_tests.rs` (HTTP route, preview/diff, agent
  confirmation, undo exact hash, tool catalogue).
