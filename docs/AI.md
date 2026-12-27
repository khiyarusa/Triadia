# AI.md — enemy AI, senses and navigation

Stage 18. Product name tentative **Triadia** (no suffix, unconfirmed).

## 1. Navigation pipeline

Navigation lives in `Project.ai.nav` (`NavMeshConfig`, skipped from
canonical JSON when default):

| Field | Meaning | Range / default |
|---|---|---|
| `agentRadius` | navmesh agent radius in metres | 0.1–5, default 0.45 |
| `agentHeight` | agent height in metres | 0.5–6, default 1.8 |
| `cellSize` | voxel/navmesh XY cell size | 0.1–2, default 0.5 |
| `cellHeight` | voxel/navmesh Y cell height | 0.05–1, default 0.25 |
| `maxClimb` | max step height | 0–2, default 0.5 |
| `timeSliceSecs` | path refresh interval / think slice | 0.05–5, default 0.35 |
| `bakeOnStart` | bake when Play starts | default `true` |
| `offMeshLinks[]` | off-mesh jump/drop link records (stub) | max 16 points per enemy; links validated finite/unique |
| `bakedSignature` | signature of the baked geometry + nav settings | empty until baked |

Baking is deterministic from level IR:

- `ir::ai::walk_boxes` extracts static collider tops in world space from the
  expanded scene (skipping characters, enemies, triggers, pickups, spawns,
  checkpoints and dynamic/kinematic rigid bodies). Rotated boxes contribute
  their true top plane (ramps connect smoothly under `maxClimb`).
- `ir::ai::bake_walk_grid` samples that height field on a bounded grid
  (at most 160×160 cells, coarsening if the scene is larger), producing a
  `WalkGrid` with walkable cells, ground heights and a BLAKE3 signature over
  boxes + nav settings. This grid drives pre-Play reachability validation and
  the editor debug overlay.
- `nav_baker.gd` (Godot autoload `NavBaker`) emits every static box collider as
  world-space triangles (all six faces, with rotation/scale), feeds them to
  `NavigationMeshSourceGeometryData3D` and runs
  `NavigationServer3D.bake_from_source_geometry_data(...)` at Play/export
  time. The resulting `NavigationMesh` is attached to a real
  `NavigationRegion3D`; paths come from `NavigationServer3D.map_get_path`.
- Geometry or nav-setting changes change the signature. `validate_ai` warns
  `AI_NAV_STALE` (bilingual) until `rebakeNav` stores the new signature; the
  AI panel shows the stale banner and a **Rebake** button. Before the first
  bake it warns `AI_NAV_NOT_BAKED`.
- Off-mesh links are recorded in IR and emitted as `NavigationLink3D` markers
  (stub): they are visible and valid, but pathfinding does not route through
  them yet (documented gap).

Reachability validation runs in Rust before Play and via
`POST /api/projects/:id/ai/reachability`:

- `AI_PATROL_OFF_NAV` / `AI_GOAL_OFF_NAV` — patrol or goal point is off the
  walkable grid (fa/en).
- `AI_UNREACHABLE` — patrol points or goal are on separate islands / blocked
  after `maxClimb` connectivity (fa/en). Play/codegen refusal surfaces these
  issues before launch.
- `AI_ENEMY_OFF_NAV` — the enemy entity itself is not on walkable ground.
- `AI_PATROL_REQUIRED` — a patroller needs at least two patrol points.

## 2. Enemy archetypes and brain

`Project.ai.enemies: Vec<EnemyAgent>` (each attaches to a `kind: enemy` node):

- **patroller** — walks between patrol points (loop or back-and-forth),
  pauses `patrolWaitSecs`, investigates suspicious spots.
- **chaser** — wider sight/faster chase, attacks in melee range.
- **guard** — holds its start/goal post with a wider sight cone and longer
  memory; scans while idle.
- **ranged** (ranged stub) — longer sight, keeps spacing and fires stub
  projectiles/attacks at `attackRange` on `attackCooldown`.

Each agent stores numbers, not code: patrol speed, chase speed, patrol loop,
wait time, senses (`sightRadius`, `sightConeDeg`, `hearingRadius`,
`memorySecs`, `reactionSecs`), difficulty (`accuracy`, `damage`,
`attackRange`, `attackCooldown`), brain primitive list (`patrol`, `search`,
`chase`, `attack`, `ranged_attack`), optional `goalPoint`, LOD distance and
separation radius. All ranges are validated in IR with bilingual `AI_*`
errors.

`enemy_ai.gd` compiles the brain as a small state machine over those
primitives (idle/patrol → suspicious → combat → returning → idle) using
NavigationServer paths, avoiding hard-coded per-enemy GDScript.

## 3. Senses, awareness and attacks

- **Sight cone**: `sightRadius` metres and `sightConeDeg` degrees around the
  enemy's forward axis, plus a raycast line-of-sight check (world + player
  layers).
- **Hearing**: `hearingRadius` metres around a moving player (noisy bodies);
  standing still is silent.
- **Memory**: `memorySecs` keeps the last seen position while the player is
  out of sight.
- **Reaction time**: suspicion fills during `reactionSecs` before combat.
- **Alert states**: `idle` (patrol/guard), `suspicious` (turns toward / moves
  to the last seen point and searches), `combat` (chases and attacks), plus
  `returning` (combat ended; walks back to the patrol route and becomes
  `idle`). Transitions print `TRIADIA_AI_STATE:<enemyId>:<old>-><new>` for
  logs/evidence; debug labels show the live state.
- **Attacks**: melee within `attackRange` or ranged stub at range;
  deterministic accuracy roll (`ai_accuracy`), cooldown, damage printed as
  `TRIADIA_AI_ATTACK` / `TRIADIA_AI_DAMAGE`; if the project has a
  `player_health` GameState variable the hit subtracts from it. Deep combat
  animation/health is stage 20+.
- **Animation hooks**: `idle` / `walk` / `run` / `alert` / `attack` states are
  exposed via `get_anim_state()` and `TRIADIA_AI_ANIM:<id>:<state>` markers
  for later animation work.

## 4. Path following, avoidance, stuck recovery and performance

- Path following: each enemy follows `NavigationServer3D.map_get_path` via
  waypoints with `path_update_secs` throttling; path queries are time-sliced
  and staggered by think intervals.
- Avoidance: nearby enemies apply separation steering and a
  `NavigationAgent3D` avoidance agent supplies safe velocities (RVO), with a
  desired-velocity fallback so movement never stalls if the map is still
  syncing.
- Stuck detection + recovery: if an enemy expects to move but displaces less
  than 20% of its step for >1.5 s, it increments `stuck_recoveries`, clears
  its path and nudges to the closest navmesh point; after three consecutive
  recoveries it repositions to its patrol start/goal. Markers:
  `TRIADIA_AI_STUCK_RECOVERED`, `TRIADIA_AI_REPOSITION`.
- LOD: enemies farther than `lodDistance` (outside combat) update at a
  quarter frequency (0.25×), reducing sense/path work.
- Budgets by preset: `BudgetFor(preset).maxEnemies` = weak 12, balanced 32,
  ultra 64. `validate_ai` warns `OVER_BUDGET_ENEMIES` when exceeded, and the
  AI panel shows current/budget counts. Nav grids are capped at 160×160
  cells. Soak evidence records weak/balanced measurements.

## 5. Difficulty as variables

Global difficulty (`Project.ai.difficulty`) maps to real GameState variables:

| Variable | Source field | Default |
|---|---|---|
| `ai_reaction_time` | `reactionSecs` | 0.45 s |
| `ai_accuracy` | `accuracy` | 0.8 |
| `ai_damage` | `damageMultiplier` | 1.0 |

`game_state.gd` registers these defaults whenever AI enemies exist (a
user-defined variable with the same name wins), so HUD widgets, cards,
`set_variable` and saves can read/tune them. `enemy_ai.gd` reads them through
`GameState.get_number()` on every reaction, accuracy roll and damage
calculation: reaction scales by `ai_reaction_time / 0.45`, accuracy by
`ai_accuracy / 0.8`, damage multiplies by `ai_damage`. `setAiDifficulty`
changes them atomically with exact inverse, Diff fa/en summary and Broad
agent confirmation (`ai_configure_difficulty`).

## 6. Cards and sentences

Enemy brains are also card/sentence configurable:

- Card type `enemy_ai_brain` (action) takes archetype/speeds/senses/difficulty
  parameters and is validated (`CARD_PARAM_*`) like every other card.
- Four sentence templates compile human fa/en sentences into `on_start` +
  `enemy_ai_brain` card stacks: `enemy_patrol`, `enemy_chaser`,
  `enemy_guard`, `enemy_ranged`. They appear automatically in the Sentences
  panel and search (Persian fuzzy search included).
- Codegen resolves enabled `enemy_ai_brain` cards onto the enemy's exported
  scene properties (`ir::ai::resolve_enemy_with_cards`), and the runtime
  `_card_ai_brain` action calls `enemy.apply_tuning(params)` so cards edited
  at runtime update the live brain too. Card-side and direct AI panel edits
  share the same IR fields.

## 7. Commands, API and agent tools

- Commands: `addEnemyAgent`, `updateEnemyAgent`, `removeEnemyAgent` (delete
  confirmation), `setNavConfig`, `rebakeNav`, `setAiDifficulty` — all exact
  inverses, validation atomic, fa/en errors.
- Agent tools (catalogued fa/en, cost, confirmation): `ai_place_enemy` (10,
  Broad), `ai_set_patrol` (10, Broad), `ai_tune_senses` (8, Broad),
  `ai_configure_nav` (8, Broad), `ai_configure_difficulty` (6, Broad),
  `ai_validate_reachability` (4, None/read-only). Agent actors always need
  explicit confirmation; cancel restores the exact pre-transaction hash.
- API: `GET /api/ai/library` (archetypes, alert states, brain primitives,
  nav ranges/defaults, difficulty variables, preset budgets),
  `GET /api/projects/:id/ai` (config, filtered issues, deterministic grid,
  optional `?debug=1` grid cells), `POST /api/projects/:id/ai/reachability`
  (signature/stale flag, walkable cells, per-enemy patrol checks, issues).
- `POST /api/projects/:id/play/start` accepts `aiDebug: true`, passing
  `--ai-debug=1` to Godot for the Play overlay.

## 8. Editor and Play debug views

- **Editor (Three.js preview)**: AI panel toggle `editor.aiDebug` draws the
  deterministic navmesh grid cells (green boundary/grid lines), each enemy's
  sense cone (coloured by archetype), hearing ring, and patrol route (yellow)
  over the live preview. Editing an enemy's senses/patrol updates the overlay
  immediately.
- **Play overlay (`--ai-debug` / `--ai-debug=1`)**: `NavBaker` draws the baked
  NavigationMesh wireframe in green plus a bilingual legend (fa/en) with
  polygon count and state counts; every `enemy_ai.gd` draws its sense cone
  (colour-coded by alert state), current path and a billboard label with
  enemy id + live alert state.
- **Demo / soak hooks** (for real-artifact evidence and CI):
  - `--ai-demo=1` (or `sequence` to auto-quit at 12.5 s): player starts
    hidden, appears in front of the first enemy at 1 s, hides again at 4.5 s;
    logs `TRIADIA_AI_DEMO:*` and enemy state transitions
    `idle→suspicious→combat→returning→idle`. `--ai-demo-speed=N` accelerates
    simulation inside fixed-fps capture runs.
  - `--ai-soak=SECONDS --ai-soak-speed=N`: parks the player away, runs all
    `enemy_ai` nodes, prints
    `TRIADIA_AI_SOAK:enemies=..:seconds=..:recoveries=..:stuck=..:moved=..:wallMs=..:budget=..:states=..`
    and `TRIADIA_AI_SOAK_OK:true|false` then quits. A permanently stuck enemy
    is one that stayed stuck >12 s; recovery/reposition prevents this.

## 9. Known gaps (honest v1 limits)

- Off-mesh links are validated/marked stubs; NavigationServer does not route
  enemies through them yet.
- Navmesh is baked for the primary scene's static collider boxes + terrain
  (terrain's own navigation region also joins the same map); multi-scene AI
  routing and moving-platform navmesh are not handled.
- Ranged attack is a stub (no projectile entity/visual); damage only reaches
  GameState `player_health` if that variable exists.
- Avoidance is separation steering + NavigationAgent3D safe velocities; full
  crowd simulation tuning is not exposed.
- Animation hooks emit state markers for stage 20; no rigged enemy animations
  yet.
- Patrol validation uses the deterministic walk grid (axis-aligned AABB tops
  with rotated top-plane heights) as a fast preview of the Recast bake; very
  irregular geometry may differ from the final Godot bake.

## 10. Evidence (stage 18)

`docs/evidence/stage-18/README.md`: real UI fa/en AI panel and editor debug
overlay screenshots, reachability validation fa/en, agent confirmation
audit/undo path, real Godot 4.8 navmesh bake + enemy state-cycle log, demo
patrol→chase→lose-player frames/log, 20-enemy 5-minute soak log, exported
Linux debug-overlay captures fa/en, weak preset budget measurement, workspace
tests.
