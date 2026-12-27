# Stage 18 evidence — enemy AI and navigation

Real artifact: Rust `app-shell` at `127.0.0.1:43122` (data dir
`/tmp/opencode/triadia-s18`), slice project, Svelte UI in headless Chromium
(SwiftShader), pinned Godot 4.8-stable headless and a real exported Godot 4.8
Linux build (`76,026,584` bytes embedded PCK) captured under Xvfb via
`--write-movie` PNG frames.

## What shipped

- IR `Project.ai` (`AiConfig`, `NavMeshConfig`, `EnemyAgent`, `EnemySenses`,
  `EnemyDifficulty`, `OffMeshLink`, `AiDifficulty`, skip-default): four
  archetypes (patroller, chaser, guard, ranged stub), patrol routes/goals,
  senses in metres/degrees, per-enemy + global difficulty, brain primitives,
  LOD/separation, nav settings and baked signature. Bilingual `AI_*`
  validation including patrol/goal off-navmesh and unreachable errors,
  stale-bake warnings, enemy budget warnings by preset (weak 12 / balanced
  32 / ultra 64).
- Deterministic Rust walk-grid navmesh (`walk_boxes` with rotated top planes,
  `bake_walk_grid`, 160×160 cell cap, BLAKE3 signature, BFS reachability,
  deterministic patrol-trace simulation) validated before Play; real Godot
  Recast bake in generated `nav_baker.gd` from world-space static collider
  triangles (`NavigationServer3D.bake_from_source_geometry_data` +
  `NavigationRegion3D` + `NavigationLink3D` stubs) with `NavBaker` autoload.
- Generated `enemy_ai.gd`: sight cone + ray LOS, moving-player hearing,
  memory, reaction, alert states idle/suspicious/combat/returning, navmesh
  path following with time-sliced updates, separation + `NavigationAgent3D`
  avoidance, stuck detection/recovery/reposition, animation hooks,
  attack/ranged-stub markers, difficulty variable reads, live
  `apply_tuning` for cards/sentences.
- Difficulty knobs exposed as GameState variables `ai_reaction_time`,
  `ai_accuracy`, `ai_damage` (defaults from `Project.ai.difficulty`, user
  variables with those names win) so HUD/cards/save can read and tune them.
- Card type `enemy_ai_brain` + four sentence templates (`enemy_patrol`,
  `enemy_chaser`, `enemy_guard`, `enemy_ranged`) compile fa/en sentences into
  card stacks, resolved into enemy scene props at codegen and applied live by
  `CardStacks` (`_card_ai_brain` -> `apply_tuning`).
- Commands `addEnemyAgent`, `updateEnemyAgent`, `removeEnemyAgent` (delete
  confirmation), `setNavConfig`, `rebakeNav`, `setAiDifficulty` — exact
  inverses, atomic validation, readable fa/en Diff; agent Broad confirmation
  + audit + undo/cancel exact.
- API `/api/ai/library`, `GET /api/projects/:id/ai` (+ `?debug=1` grid),
  `POST /api/projects/:id/ai/reachability`; agent tools `ai_place_enemy`,
  `ai_set_patrol`, `ai_tune_senses`, `ai_configure_nav`,
  `ai_configure_difficulty`, `ai_validate_reachability`; Play accepts
  `aiDebug`.
- New AI rail panel fa/en: archetype picker, place on selected/new enemy
  entity, per-enemy tuning (speed/chase/wait, senses, accuracy/damage/range/
  cooldown), patrol route from selected entity, goal point, loop, global
  difficulty variables, off-mesh stub links, navmesh settings + Rebake +
  reachability check + stale banner, debug toggle, filtered issues list.
  Editor preview debug overlay draws navmesh boundary/grid cells, sense
  cones, hearing rings and patrol routes. Play overlay draws baked navmesh
  wireframe + per-enemy cones/paths/bilingual legend/state labels.
- Docs `docs/AI.md`, `docs/COMMANDS.md`, `docs/CODEGEN.md`,
  `docs/14-agent-tool-catalogue.md`.

## Real artifact results

- UI flow (`ui-flow.log`): library 4 archetypes / 3 alert states / 3
  difficulty variables / weak budget 12; AI panel fa/en; UI added chaser
  enemy node (17 nodes) through Command Bus; sightRadius 15→18 committed,
  topbar Undo exact (value 15) and Redo exact (hash matches); global accuracy
  → 0.65 committed; off-mesh stub link added; Rebake nav stored signature
  `b45e746675d1`; reachability panel `6400 (80×80)` + «نقشهٔ مسیر با هندسهٔ
  صحنه می‌خونه»; stale prompt after moving ground shows fa/en warning
  «هندسهٔ صحنه عوض شده — قبل از اجرا نقشهٔ مسیر رو دوباره بپز. / Level
  geometry changed since the last navmesh bake; rebake the navmesh.» and
  validation issue visible; undo ground move restores baked hash; UI console
  errors none.
- Agent path (`agent-path.log`): each of `ai_place_enemy` (10),
  `ai_tune_senses` (8), `ai_configure_nav` (8), `ai_configure_difficulty` (6)
  returned 409 `CONFIRMATION_REQUIRED` bilingual with unchanged hash when
  unconfirmed; confirmed writes audit actor=agent + tool + token cost +
  expected IR change; Undo exact for every step; sentence `enemy_chaser`
  compiled to `on_start/enemy_ai_brain` fa/en sentence and undid exact;
  reachability read-only ok/6400/1 enemy/stale false; audit history lists all
  agent tools; off-navmesh patrol rejected 422 bilingual hash unchanged.
- Real Godot runtime (`godot-runtime.log`, `demo-headless.log`,
  `demo-sequence.log`): headless demo exit 0, `TRIADIA_NAV_BAKED:polygons=2:
  links=1:enemies=1:budget=32`; state cycle
  `idle->suspicious -> suspicious->combat -> combat->returning` with
  `TRIADIA_AI_ATTACK`/`DAMAGE`/`ANIM` markers. Raw headless runs only report
  TTF loader lines because the font is not imported in `--script` mode; the
  exported build has zero errors/warnings.
- Exported Linux build (`export-linux.log`, `export-demo-fa.log`,
  `export-debug-en.log`): `76,026,584` byte real Godot 4.8 export; fa demo 26
  fixed-fps frames capture patrol (idle legend), chase (`enemy… · combat`
  label, attack/run state), lose (`combat->returning`), idle frames; fa/en
  debug captures show navmesh wireframe, sense cone, attack line, bot labels
  and bilingual legend (`AI Debug — navmesh: 2 polys | idle: 0 | suspicious:
  0 | combat: 1 | returning: 0` / fa equivalent).
- 20-enemy soak (`soak-20x300.log`): real headless Godot 4.8 run on balanced
  preset, `TRIADIA_AI_SOAK:enemies=20:seconds=300.0:recoveries=82:stuck=0:
  moved=2907.2:wallMs=14858:budget=32` and `TRIADIA_AI_SOAK_OK:true` —
  zero permanently stuck over 5 simulated minutes; recovery/reposition
  handled every temporary wedge. 82 recoveries reflect 20 crowded agents on
  the 40×40 slice; permanent-stuck definition is >12 s continuous stuck.
- Weak preset AI budget (`weak-budget.log`, `weak-budget-preview.json`):
  12-enemy weak scene ran `TRIADIA_AI_SOAK:enemies=12:seconds=60.2:
  recoveries=1:stuck=0:moved=932.3:wallMs=5885:budget=12` with
  `TRIADIA_AI_SOAK_OK:true`; previewing a 13th enemy returned
  `OVER_BUDGET_ENEMIES` warning (bilingual) without mutating the project.
- Timings (`performance.log`, weak host): `/api/ai/library` 1.7–2.9 ms;
  reachability empty slice 2.8 ms, 20 enemies 13.9 ms; codegen 78 ms;
  Linux export 24.5 s; 20-enemy 300 s soak wall 14.9 s at speed 20 (15.8 s
  process wall); weak 12-enemy 60 s soak wall 5.9 s at speed 10; exported
  capture 4.1–10.9 s per run.
- Tests and policy: `tests.log` (workspace green with
  `TRIADIA_REQUIRE_GODOT=1`: IR AI 8 incl. deterministic nav/reachability,
  bilingual validation, difficulty variables, golden slice contract,
  deterministic patrol trace proptest; Command Bus stage18 4 incl. exact
  inverses, atomic rejects, agent confirm/audit/cancel/undo, random ops
  undo/redo proptest; codegen stage18 4 incl. deterministic generation,
  difficulty vars + sentence card tuning into scene props, headless Godot
  enemy state cycle and 20-enemy soak + demo; app-shell stage18 HTTP
  library/navmesh/reachability/stale/commands/agent/audit/codegen; all prior
  suites), `ui-check.log` 0 errors, `ui-test.log` 22/22, `ui-build.log` OK,
  `licence.log` 120 crates + 96 npm policy OK, `pins.log` verified.
- Screenshots fa/en (copies in `screenshots/stage-18-*.png`):
  `ai-panel-fa/en`, `ai-enemy-fa/en`, `ai-difficulty-fa`, `ai-nav-fa/en`,
  `ai-debug-editor-fa/en` (Three.js navmesh grid + cones/rings/patrol),
  `ai-stale-fa/en`, `ai-issues-fa`, `ai-demo-patrol/chase/lost/idle-fa`,
  `ai-debug-play-fa/en` (exported Godot Play overlay).

## Known gaps

- Off-mesh links are validated/recorded and emitted as NavigationLink3D
  markers but pathfinding does not route through them yet (stub).
- Navmesh covers the primary scene's static box colliders + terrain region;
  multi-scene AI routing, rotated non-box colliders and moving-platform
  navmesh are not handled.
- Ranged attack is a stub (attack marker + damage roll, no projectile
  entity/visual); damage only decrements GameState `player_health` when that
  variable exists.
- Avoidance is separation steering + NavigationAgent3D safe velocity, not a
  fully tuned crowd simulation.
- Animation hooks emit state markers for stage 20; no rigged enemy animation
  clips yet.
- Patrol validation uses the deterministic Rust walk grid as a fast preview;
  very irregular geometry may differ slightly from Godot's Recast bake.
