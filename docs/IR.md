# IR.md — Triadia intermediate representation v1

Status: **contract for all stages from 01 onward**. Written by stage 01. Any
schema change requires an ADR in `docs/DECISIONS.md`, a migrator, golden
fixtures and a version bump of `IR_SCHEMA_VERSION` (`crates/ir/src/lib.rs`).

## 1. Principles

- One IR document per project is the **single source of truth** for the editor
  preview, Godot codegen, agent tools, validation and save files.
- The IR is never written directly outside the Command Bus (stage 02+).
- Serialization is canonical: sorted object keys, fixed float precision
  (6 decimal places, `-0.0` normalised to `0.0`), LF newlines, UTF-8, no
  timestamps or absolute paths inside the document.
- Stable UUID-shaped ids survive rename, reparent and export. Node kinds never
  leak Godot node names into identity.
- Units: **metres**, **degrees**, seconds. **Y-up, right-handed, -Z forward**,
  matching Godot's coordinate system. Euler rotation order is Godot's default
  **YXZ** (`rotation_euler_deg = [x, y, z]`). Angles are converted to radians
  only inside codegen/preview math.
- Asset references inside the IR are `AssetRef { id, hash, … }` with a
  project-relative content-addressed path; raw filesystem paths are forbidden.
  Every asset must record source URL and licence; unknown licences are blocked
  by validation.

## 2. Top-level document (`Project`)

JSON field names are camelCase; Rust field names are snake_case.

| Field | Type | Notes |
|---|---|---|
| `irVersion` | integer | currently `1` (`IR_SCHEMA_VERSION`) |
| `id` | string | project id, path-safe (`[A-Za-z0-9_-]`) |
| `nameFa`, `nameEn` | string | project display names |
| `templateOrigin` | string | e.g. `blank`, `platformer-3d` |
| `createdWith` | string | product name + version (no suffix on product name) |
| `settings` | `Settings` | preset, advanced graphics, input map, audio, export presets |
| `scenes` | `Scene[]` | v1 slice ships the main scene (menu scene supported by schema) |
| `assets` | `AssetRef[]` | manifest mirror; files stored by content hash |
| `behaviors` | `BehaviorDef[]` | card instances / sentence-builder logic |
| `strings` | map `locale -> key -> text` | `fa` and `en` at minimum |
| `meta` | `Meta` | creator corner (`Amin`), licence summary, notes |

Canonicalisation sorts `scenes` by id, `nodes` by id, `rootNodeIds`, tags,
assets, behaviours and `meta.licenceSummary`, so shuffling insertion order
does not change bytes or hashes.

## 3. Scene, Node, Transform

`Scene { id, nameFa, nameEn, rootNodeIds[], nodes[], environment, spawnPoints[] }`.
`rootNodeIds` must equal the set of nodes with no `parentId`.
`spawnPoints[] = { id, nodeId, name }`, `nodeId` must resolve.

`Node { id, parentId?, name, transform, kind, components[], visible, locked, tags[] }`.

`Transform { position: [x,y,z], rotationEulerDeg: [x,y,z], scale: [x,y,z] }`,
defaults position `[0,0,0]`, rotation `[0,0,0]`, scale `[1,1,1]`.
Handedness matches Godot: Y-up, right-handed, -Z forward, Euler YXZ.

`NodeKind` v1: `group`, `mesh`, `character`, `camera`, `light`, `audio`,
`trigger`, `platform`, `collectible`, `enemy`, `prop`, `uiAnchor`, `spawn`,
`checkpoint`.

## 4. Components (`Component`, tagged by `type`)

All components are typed and closed; there are no free-form property bags
outside `BehaviorDef.params`.

- `mesh`: `{ shape: MeshShape }`. `MeshShape` is tagged by `kind`: `box{size}`,
  `sphere{radius}`, `cylinder{radius,height}`, `capsule{radius,height}`,
  `plane{size}`, `ramp{size}`, `cone{radius,height}`. Sizes in metres.
- `material`: `{ color:"#rrggbb", roughness 0..1, metalness 0..1,
  emissive:"#rrggbb", emissive_strength, texture_asset_id?, transparency 0..1,
  uv_scale > 0 }`. Texture asset ids must resolve in `assets`.
- `light`: `{ light_type: "directional"|"omni"|"spot"|"ambient", color:[r,g,b],
  intensity, range, shadows, direction:[x,y,z] degrees }`.
- `camera`: `{ fov, active, distance, height, collision, smoothing }` — third
  person camera rig parameters; `distance` and `height` in metres.
- `collider`: `{ shape: "box"|"sphere"|"capsule", size:[x,y,z], radius, height,
  trigger, layer }`. Layer names: `World`, `Player`, `Enemy`, `Trigger`,
  `Pickup` (mapped to Godot physics layers by codegen).
- `rigidBody`: `{ body_type: "static"|"dynamic"|"kinematic", mass, friction,
  gravity_scale, moving?: { to:[x,y,z], speed, pause } }`.
- `character`: `{ speed, run_speed, accel, jump_height, gravity, coyote_time,
  jump_buffer, step_offset, slope_limit_deg, camera_follow }`. Speeds in m/s,
  jump height in metres, gravity m/s², times in seconds.
- `behavior`: `{ behavior_id }` — must resolve in `Project.behaviors`.
- `audio`: `{ asset_id?, autoplay, looped, volume_db }` — asset must resolve.
- `particle`: `{ amount, lifetime, color:[r,g,b], emitting }`.

## 5. Behaviors

`BehaviorDef { id, targetNodeId, cardKind, params: object, sentenceFa, sentenceEn }`.
`targetNodeId` must resolve to a node. `sentenceFa`/`sentenceEn` are generated
from `params` for display/documentation; `params` stays the truth and is never
parsed back from the sentence. Slice card kinds: `player_move`, `collectible`,
`moving_platform`, `goal_win`, `respawn_fall`, `checkpoint`, `patrol_enemy`.

## 6. Assets

`AssetRef { id, hash, kind, path, sourceUrl, licence, licenceUrl, author,
retrievedAt, originalName, optimizedVariants[] }`; `kind` is one of `model`,
`texture`, `material`, `rig`, `animation`, `audio`, `font`. `hash` is the
SHA-256 of the stored file. `path` is project-relative inside the
content-addressed store (`assets/<hash>.<ext>`). Unknown/empty licence or
source is a validation error (`LICENCE_MISSING`, `LICENCE_UNKNOWN`); non-CC0
licences are flagged with a warning and listed in export reports.

## 7. Settings, presets and budgets

`settings.preset` is `weak` / `balanced` / `ultra` (fa: سبک / متعادل /
فوق‌العاده). `settings.advanced` holds hidden knobs (`renderScale`,
`shadowQuality`, `maxLights`, `textureMax`, `particleMultiplier`, `aaMode`).
`settings.input` maps input actions to key/button names. `settings.audio` has
master/music/sfx volumes. `settings.export` has `windows` and `android`
`ExportPreset { name, packageId, version, graphicsDefault, orientation,
embedPck, iconAssetId?, licenceReport }`.

Preset budgets (`ir::budget_for`), from `docs/05-graphics-pipeline.md`:

| Preset | Lights | Texture max | Triangles | Draw calls | Particles | Shadows | AA |
|---|---|---|---|---|---|---|---|
| weak | 4 | 512 | 250k | 120 | 500 | off | none |
| balanced | 8 | 1024 | 750k | 300 | 2000 | medium | fxaa |
| ultra | 16 | 2048 | 2.5M | 800 | 8000 | high | msaa4x |

Validation emits specific over-budget warnings with actual and allowed
numbers in fa/en.

## 8. Canonical JSON, hashing, migration

- `canonical_json(&Project)` → canonical JSON string.
- `content_hash(&Project)` → blake3 hex of canonical JSON; used by the Command
  Bus, undo equality and parser/renderer parity checks.
- `scene_hash(&Scene)` → blake3 hex of canonical scene JSON.
- `migrate_value` migrates raw JSON forward (`v0 -> v1` implemented). Newer
  versions are rejected with human fa/en messages and never rewritten.
- Golden fixtures live in `crates/ir/fixtures/`:
  - `v0_legacy.json` → `v0_legacy.migrated.json` + `v0_legacy.hash`
  - `full_scene.canonical.json` + `full_scene.hash` (every component)
  - `blank.canonical.json`
- Property tests (`crates/ir/tests/ir_tests.rs`): canonical round-trip,
  order independence, arbitrary component round-trip, arbitrary byte input
  never panics, validation failure modes all return fa/en messages.
- Fuzz target: `fuzz/fuzz_targets/parse_ir.rs` (`cargo-fuzz`).

## 9. Validation contract

`validate_project(&Project) -> Vec<ValidationIssue>` never panics. Each issue:
`{ severity: error|warning, code, nodeId?, path, messageFa, messageEn }`.
Codes include `SCHEMA_VERSION`, `DUPLICATE_NODE_ID`, `DUPLICATE_SCENE_ID`,
`DUPLICATE_ASSET_ID`, `DUPLICATE_BEHAVIOR_ID`, `DANGLING_PARENT`,
`HIERARCHY_CYCLE`, `ROOT_IDS_MISMATCH`, `NAN_TRANSFORM`, `NAN_ENVIRONMENT`,
`ZERO_SCALE`, `DANGLING_ASSET_REF`, `DANGLING_BEHAVIOR_REF`,
`DANGLING_BEHAVIOR_TARGET`, `DANGLING_SPAWN_POINT`, `LICENCE_MISSING`,
`LICENCE_UNKNOWN`, `LICENCE_NON_CC0`, `INVALID_COLOR`, `MATERIAL_RANGE`,
`LIGHT_RANGE`, `CHARACTER_RANGE`, `RIGID_BODY_MASS`, `MOVER_RANGE`,
`PARTICLE_RANGE`, `OVER_BUDGET_LIGHTS`, `OVER_BUDGET_TRIANGLES`,
`OVER_BUDGET_PARTICLES`, `MISSING_FA_STRING`, `MISSING_EN_STRING`.

## 10. Round-trip guarantees

For every valid project: `canonical_json(parse(canonical_json(p))) ==
canonical_json(p)` byte-for-byte, and save → load → save is byte-identical.
Locale switching in the UI never changes IR content.

## 11. Stage 10 terrain extension

`Scene.terrain` is an optional `Terrain` document serialized only when present
(`skip_serializing_if = "Option::is_none"`), so all earlier fixtures and
canonical hashes remain byte-identical without an IR version bump. It stores
authored resolution 16..128, world extent, height scale, three compressed
grids (`heightmap` f32, `splat` u8×layers, `holes` u8) each with a BLAKE3
content hash, 1..8 splat layers (optional CC0 texture asset id, colour,
tiling, normal detail, roughness, scatter kind), seed and scatter settings.
Validation adds `TERRAIN_RESOLUTION`, `TERRAIN_SIZE`, `TERRAIN_HEIGHT_SCALE`,
`TERRAIN_LAYERS`, `TERRAIN_LAYER_ID`, `TERRAIN_LAYER_VALUE`,
`TERRAIN_LAYER_ASSET`, `TERRAIN_CORRUPT`, `TERRAIN_SCATTER` and
`OVER_BUDGET_TERRAIN`. See `docs/TERRAIN.md`.

## 12. Stage 11 level extension

`Project.prefabs` (`PrefabDef` with fa/en names and nodes) is omitted when
empty; `Component::PrefabInstance { prefabId, overrides[] }` marks instance
group nodes. Expansion is virtual at preview/codegen/validation time
(`ir::level::expand_scene_nodes`), preserving exact expanded equality except
overrides. Validation adds `PREFAB_ID`, `PREFAB_NAME`, `PREFAB_EMPTY`,
`PREFAB_NODE_ID`, `PREFAB_PARENT`, `PREFAB_NOT_FOUND`, `PREFAB_OVERRIDE`,
`PREFAB_CYCLE`, `PREFAB_INSTANCE_BUDGET`, `OVERLAPPING_COLLIDERS`,
`FLOATING_OBJECT`, `OUT_OF_BOUNDS`.

## 13. Stage 12 material extension

`Component::MaterialExt` (optional sibling to Material) carries normal/
roughness/metallic/AO/height slots, parallaxDepth, uvOffset, triplanar, toon,
outline(+colour), materialPreset and library link/override map.
`Project.materials` stores MaterialDef/MaterialVariant (omitted when empty).
Validation adds `MATERIAL_EXT_RANGE`, `MATERIAL_OVERRIDE_FIELD`,
`MATERIAL_ID`, `MATERIAL_NAME`, `MATERIAL_PARAMS`, `MATERIAL_VARIANT_ID`,
`MATERIAL_VARIANT_VALUE`, `OVER_BUDGET_MATERIAL_TEXTURE`.
