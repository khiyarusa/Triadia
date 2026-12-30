# PHYSICS-FUN.md — destructibles, joints and ragdolls (stage 46)

## Single source of truth

`Project.physicsFun` (`ir::physics_fun::PhysicsFunConfig`, skip-default)
stores three authoring lists shared by the Three.js preview approximation,
Godot Play/export runtime and tests:

- `destructibles`: `id`, target `nodeId`, fracture preset (`glass`, `wood`,
  `stone`, `crate`), `health` (1..10000), `debrisPieces` (2..64),
  `debrisLifetimeSecs` (0.5..120), `fadeSecs` (0..10), `impulseThreshold`
  (0..500), `colliderSize` (0..100 m each) and optional `preCutAssetId`.
- `joints`: `id`, `kind` (`hinge`, `slider`, `rope`, `chain`), `nodeA`,
  `nodeB`, anchors, axis, limits, `maxLength` (0.1..50), `segments` (2..24),
  `stiffness` (0.05..2).
- `ragdolls`: `id`, `characterId` or scene `nodeId`, `rootBone`,
  `boneNodes` (max 32), `blendInSecs`/`blendOutSecs` (0..2), `maxAngularSpeed`
  (0.5..40), `autoOnFall`.

Validation is in Rust (`validate_physics_fun`) with translated
`PHYS_*` errors and over-budget warnings; Command Bus rejects invalid configs.

## Fracture pipeline

Fracture uses **pre-cut pieces** (Blender headless or asset-registry pre-cut
asset referenced by `preCutAssetId`), not runtime CSG — runtime CSG melts weak
CPUs and is explicitly avoided. The project asset pipeline records source,
licence and SHA-256 for any pre-cut asset; if `preCutAssetId` is set it must
exist in the project library (`PHYS_PRECUT_ASSET_MISSING`). When no pre-cut
asset is supplied, the runtime uses procedural debris pieces sized from
`colliderSize` within `debrisPieces`.

## Budgets and safety

`physics_budget(preset)`:

| Preset | Max destructibles | Max joints | Max ragdolls | Max debris | Max bodies | Solver iters | Speed cap (m/s) |
|---|---|---|---|---|---|---|---|
| weak | 8 | 12 | 2 | 32 | 64 | 4 | 18 |
| balanced | 20 | 32 | 4 | 96 | 180 | 8 | 24 |
| ultra | 48 | 64 | 8 | 256 | 420 | 12 | 32 |

`physics_cost` scores destructibles + 2×joints + 3×ragdolls + debris load
against preset budgets weak 12 / balanced 28 / ultra 60; over-budget emits
`PHYSICS_OVER_BUDGET` (codegen) or `PHYS_OVER_BUDGET` warning with specific
fa/en text shown in the panel and export log.

Safety: debris count is hard-capped per preset in Rust tests, runtime spawn
checks room, and auto-cleanup frees debris after lifetime + fade. Launch/
linear speeds are clamped (`clamp_body_speed`, Godot `_clamp_body_speed`) and
tunnelling-safe speed (`tunnelling_safe_speed`, wall thickness 0.25 m, 60 Hz
step) prevents bodies flinging through walls; ragdoll angular speed is capped.
Determinism notes: the Rust preview simulator is deterministic for a given
seed/config; Godot physics uses its own solver so playtest bots tolerate
variance; only solver count, finite-state and caps are parity contracts.

## Godot runtime (`scripts/physics_runtime.gd`)

Autoload active when config is non-empty. It finds scene nodes by mapped
names, converts destructibles to frozen `RigidBody3D` boxes with collision,
builds `HingeJoint3D` / `SliderJoint3D` / multi-segment `PinJoint3D` chains
for rope/chain, and builds ragdoll bone bodies with pin joints. `break_destructible(id)`
spawns bounded debris with velocities and lifetime metadata; `_cleanup_debris`
frees them; `set_ragdoll_active(id, active)` freezes/unfreezes bones and
starts blend weight at 0 (continuity — no pose teleport), `ragdoll_blend_at`
advances in `_physics_process`. `--physics-demo=1` breaks the first
destructible and activates the first ragdoll; `--physics-test=1` runs the
headless self-test printing `TRIADIA_PHYSICS_READY`, `TRIADIA_PHYSICS_BUDGET`
(peak debris/profiler evidence) and `TRIADIA_PHYSICS_TEST` markers.
`mapping.json.physicsFun` records config, budget, cost and sentences.

Three.js preview approximates physics in the editor canvas (static scene; no
runtime joint simulation) — honest documented gap; joint editor draws SVG
gizmos from the same IR endpoints/kinds.

## Presets, commands, HTTP, agent tools

Presets (`physics_presets`/`physics_preset_for`): `breakable_crate_wall`,
`rope_bridge`, `ragdoll_fall`, bound to current scene nodes/characters with
fa/en names/descriptions.

Command `setPhysicsFunConfig` (broad, validating, exact inverse, fa/en Diff
lines, confirmation, Undo). HTTP `GET /api/projects/{id}/physics-fun`
(report/config/presets/budget/cost/issues/sentences/safety/node names/
characters/mesh nodes); `POST .../physics-fun/preview|apply` with
`physicsFunConfig`, confirmed apply saves + audits; invalid config 422 with
translated `PHYS_*` error. Agent tools `make_destructible`, `add_joint`,
`ragdoll_setup` (edit tier, 12 tokens, Broad confirmation) return 409 with
Diff preview when unconfirmed and audit actor/tool/cost when confirmed. See
`docs/14-agent-tool-catalogue.md`.

## UI

`PhysicsFunPanel.svelte` (fa RTL / en LTR, all copy in `i18n` under `phys.*`):
ready setups, cost/budget card with warning, destructibles editor (node,
fracture type, health, debris pieces, lifetime, threshold), joints editor with
SVG gizmos and kind/A-B/length/segments/stiffness controls, ragdolls editor
(character, blend in/out, max spin, bone list), Preview/Apply/Undo, Diff,
plain sentence summary and checks. Rail tab "Physics fun" / «فیزیک».

## Tests and known gaps

Tests: `ir/tests/physics_fun_tests.rs` (presets, validation catalogue, debris
cap/speed cap/blend continuity/tunnelling clamp, save-load identity, 32-case
random joint proptest never NaN/explode), `command-bus/tests/stage46_tests.rs`
(preview/Diff/Undo/Redo/invalid, undo-all proptest),
`codegen/tests/stage46_tests.rs` (determinism/script/joints/mapping/weak
over-budget warning, real headless Godot fa/en selftest markers),
`app-shell/tests/stage46_tests.rs` (HTTP report/preview/422/apply/undo/agent
409+audit).

Known gaps: Three.js preview does not simulate physics live (static scene +
gizmo editor); rope/chain is pin-joint segmented bodies (not full rope
constraint solver); ragdoll uses simple bone boxes/pin joints (no mesh skin
deformation during ragdoll); Blender headless pre-cut generation is a
documented pipeline/asset slot, not executed on disk-tight moz1; Godot
physics solver may vary slightly between machines (determinism contract is
finite state + caps, not frame-exact poses).
