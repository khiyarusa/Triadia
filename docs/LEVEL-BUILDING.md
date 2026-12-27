# LEVEL-BUILDING — snap, prefabs, grouping (stage 11)

## Snap engine

`ir::level::snap_point` is the single Rust implementation used by placement,
agent tools and the `POST /api/snap` endpoint; the editor gizmo applies the
same grid/angle/vertex rules live:

- Grid: `round(v / step) * step` per axis, step 0.05..10 m, optional toggle.
- Angle: yaw snapped to `round(deg / step) * step` (5/15/30/45°).
- Vertex: nearest candidate within 0.35 m threshold; guide emitted.
- Surface: `y` set to terrain height at `(x, z)` via terrain samples.
- Request `{ point, grid, angleStep, mode, gridEnabled, surface, candidates,
  vertexThreshold, terrainPoints }` → `{ result: { point, angleDeg,
  snappedTo, guides } }`; malformed input returns bilingual `SNAP_INVALID`.

## Prefabs and overrides

- `PrefabDef { id, nameFa, nameEn, nodes }` lives in `project.prefabs`
  (omitted when empty so earlier hashes/fixtures stay byte-identical).
- Instance nodes are Group entities with component
  `prefabInstance { prefabId, overrides[] }`. Their transform places the
  group; prefab nodes become virtual children `<instance>:<local>`
  (nested: `<outer>:<inner>:<local>`) via `expand_scene_nodes`.
- Override model: `PrefabOverride { nodeId (prefab-local), field, value }`.
  Supported paths: name, visible, locked, tags, transform.position /
  rotationEulerDeg / scale, material.color/emissive/roughness/metalness/
  emissiveStrength/transparency/uvScale, mesh.size/radius/height,
  collider.size/radius/height, light.intensity/color/energy/range. Values are
  type-checked with bilingual `PREFAB_OVERRIDE` errors.
- Editing a prefab (`updatePrefab`) updates every instance live; overrides
  survive. Diff reports the prefab change with instance count and explicit
  `prefabOverride:<node>:<field>` field rows labelled «بازنویسی پیش‌ساز» /
  `Prefab override`, including reset-to-prefab (new value null).
- `deletePrefab` is broad (confirmation) and refuses with `PREFAB_IN_USE`
  while instances or nested references remain. Nested prefab cycles are
  rejected (`PREFAB_CYCLE`) in validation and expansion depth cap 8.
- Create prefab from selection strips behavior cards (they stay on scene
  entities); codegen, preview, validation and budget counts use the exact
  expanded entity tree, so instance output equals expanded entities.

## Arrays, mirror, align, distribute

- `arrayDuplicate` offsets copies by `copies × offset`; `duplicateAlongPath`
  places copies at path points preserving selection centroid offsets;
  `mirrorDuplicate` reflects position across an axis plane and flips the two
  other rotation axes. Broad threshold: over 20 new entities.
- `alignNodes` uses world-space AABBs from mesh/collider bounds and YXZ
  rotation: min/max/center per axis aligns exactly to the selection bound.
- `distributeNodes` sorts by world centre on the axis; `even` keeps first/last
  and spaces middles evenly, `spacing` keeps first and places the rest at a
  fixed spacing. All inverses restore exact transforms/hashes.

## Seeded scatter and spatial index

`scatterPlace { prefabId, count 1..20000, center, radius, seed, minSpacing,
scaleMin/Max, randomRotation, groupTag }` uses a deterministic splitmix64
stream + `SpatialGrid` min-distance rejection; terrain scenes set y to
terrain height. Same seed reproduces identical nodes/hash; sending the same
`groupTag` replaces the group atomically, so re-roll is one undo step.
`SpatialGrid` and world-bounds selection keep 20k-instance operations bounded
(debug bench on moz1: 20k scatter apply ~1.1–1.6 s, single transform edit
<1 ms, 20k validation ~0.45 s; Three.js instanced buckets from stage 04
keep 20k preview draw calls low).

## Organisation and validation

Folders are Group entities (`groupNodes` via createNode+reparent batch in one
transaction), colour tags are `color:<name>` tags, visibility/lock sets are
bulk `setVisible`/`setLocked` transactions over nodes carrying a set tag;
hierarchy search matches name, kind, tags and component/asset JSON. Level
validation warnings (fa/en, capped, expanded-tree aware):
`OVERLAPPING_COLLIDERS`, `FLOATING_OBJECT` (terrain scenes >4 m above
surface), `OUT_OF_BOUNDS` (beyond terrain +2 m) and
`PREFAB_INSTANCE_BUDGET` (>5000 instances on weak).

## Agent tools

`place_objects`, `array_objects`, `scatter_prefabs` (broad), `align_objects`,
`prefab_create`, `prefab_insert`, `prefab_override` — catalogue with fa/en
names, typed inputs, cost estimates and confirmation classes; all go through
the same Command Bus preview/Diff/Undo.
