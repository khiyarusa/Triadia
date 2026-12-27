# Stage 11 evidence — level building: snap, prefabs, grouping

Real artifact: Rust `app-shell` at `127.0.0.1:43115` (data dir
`/tmp/opencode/triadia-s11`), slice project, Svelte UI headless Chromium
(SwiftShader), pinned Godot 4.8-stable under Xvfb OpenGL3.

## What shipped

- Shared Rust snap engine (`ir::level::snap_point`) for grid, angle, vertex
  and terrain surface snapping; `POST /api/snap`; UI prefab placement calls it.
- IR prefabs (`Project.prefabs` + `Component::PrefabInstance` with
  per-property `overrides`), virtual expansion for preview/codegen/validation
  (`<instance>:<local>`, nested up to depth 8, cycles rejected), override
  apply/get/reset with type-checked fields, live prefab updates keeping
  overrides, `PREFAB_IN_USE` guard, explicit fa/en `Prefab override` Diff rows
  and prefab-change summaries with instance counts.
- Commands: createPrefabFromNodes, insertPrefabInstance, deletePrefab (broad),
  updatePrefab (broad), setPrefabOverride, clearPrefabOverride, scatterPlace
  (seeded, min-spaced via SpatialGrid, same groupTag replaces in one undo step),
  arrayDuplicate, duplicateAlongPath, mirrorDuplicate, alignNodes (world AABB
  exact), distributeNodes (even/spacing), internal prefab inverse helpers
  rejected from outside.
- 20k-instance path: SpatialGrid scatter + expanded-tree validation; debug
  bench on moz1: 20k scatter apply ~1.1–1.6 s, transform edit <1 ms, 20k
  validation ~0.45 s; Three.js instancing buckets; weak >5000 instance budget
  warning.
- Validation warnings: OVERLAPPING_COLLIDERS, FLOATING_OBJECT,
  OUT_OF_BOUNDS, PREFAB_INSTANCE_BUDGET (fa/en, capped).
- Level rail panel fa/en: prefab create/insert, instance override + reset +
  prefab colour update with inline preview Diff/Apply, seeded scatter +
  re-roll, align/distribute, array/path/mirror, folders, colour tags,
  visibility/lock sets, warnings list. Hierarchy search by name/kind/tag/
  component/asset; colour dots.
- Agent tools: place_objects, array_objects, scatter_prefabs (broad),
  align_objects, prefab_create, prefab_insert, prefab_override.
- Docs: `docs/LEVEL-BUILDING.md` + IR/Commands/Codegen notes.

## Real artifact results

- UI flow (`ui-flow.log`): created prefab from Crate 1; inserted 2 instances
  via Rust snap; previewed + applied 14-instance seeded scatter (seed 3,
  radius 7, spacing 1.5); re-roll incremented seed in one undo step and UI
  undo/redo restored exact hashes; override preview showed fa/en
  «بازنویسی پیش‌ساز» / `Prefab override` row and applied; prefab colour update
  preview showed «۱۶ نمونه‌اش به‌روز می‌شن» / updates 16 instances; grouped
  folder; colour tag; visibility set hide/show via one transaction; floating
  instance warning surfaced (FLOATING_OBJECT); console errors none.
- Agent path (`agent-path.log`): align preview Diff fa/en; agent scatter 30
  instances unconfirmed returned 409 CONFIRMATION_REQUIRED bilingual with
  unchanged hash; confirmed commit actor agent tool scatter_prefabs cost 18;
  undo restored exact pre-agent hash; audit modal screenshot shows agent tool
  (`level-agent-audit-fa/en.png`).
- Godot Play (`level-play-fa/en.png`, `godot-play-*.log`): exit 0, zero
  errors, prefab instances rendered with overrides (green pillars, red
  overridden crate), bilingual HUD.
- Tests (`tests.log`, `ui-test.log`): workspace green with
  TRIADIA_REQUIRE_GODOT=1 — IR level tests 8 incl. proptest scatter/snap
  determinism, prefab expansion/cycles/overrides, validation warnings;
  Command Bus stage11 9 incl. every inverse exact hash, prefab live update
  except override, override Diff, delete in-use guard, seeded scatter reroll
  one undo, align/distribute exact, array/path/mirror, 20k scatter bench,
  proptest undo/redo; codegen stage11 2 (deterministic output and scene
  file byte-identical to expanded entities; headless Godot instantiation);
  app-shell stage11 HTTP (/api/snap + prefab agent flow); all other suites
  green; UI check 0 errors, 22/22 vitest, build OK.
- Licence (`licence.log`): 120 crates / 96 npm, pins verified.
- Weak-profile measurements in `performance.log`/`level-bench.log`.

## Screenshots (fa/en)

`level-panel-fa/en`, `level-prefabs-fa/en`, `level-scatter-diff-fa/en`,
`level-scatter-fa/en`, `level-override-diff-fa/en`,
`level-prefab-update-diff-fa/en`, `level-updated-fa/en`,
`level-organized-fa/en`, `level-warnings-fa/en`, `level-play-fa/en`,
`level-agent-audit-fa/en`; copies in `screenshots/stage-11-*.png`.

## Known gaps

- Surface snapping in live gizmo drags uses the shared grid/angle/vertex UI
  rules; the Rust `/api/snap` endpoint handles surface and placement (UI
  prefab placement uses it); gizmo drag surface-snap toggle is not wired.
- Behaviour cards are not copied into prefab definitions (they stay on scene
  entities); nested prefabs supported in data/codegen/tests, UI creates
  single-level prefabs.
- Scatter prefabs render via Three.js instancing and Godot expanded nodes;
  per-instance MultiMesh batching for Godot scatter is stage 26 polish.

Next stage: 12.
