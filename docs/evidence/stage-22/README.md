# Stage 22 evidence — first-person (FPS) template

Produced from the running editor/server (`app-shell` + `ui/dist`), real Godot
4.8-stable headless/Play/export runs and the original CC0 fixtures on moz1.

## What was built

- **IR**: skip-default `Project.fps` (`FpsConfig`) with template id/version/
  variant/player, controller settings (sensitivity, FOV, invert-Y, head-bob +
  amount, sprint multiplier, crouch/stand height, lean stub, footstep hooks,
  controller + touch support), viewmodel (sway, ADS stub/FOV, muzzle flash,
  reload hooks, offset), crosshair (dot/cross/ring/none, size, gap, hex
  colour, opacity, hit marker), waves/range settings and bilingual tutorial
  cards. Validation `FPS_*` fa/en including `FPS_ENEMY_BUDGET`.
- **One-transaction template recipe**: `applyFpsTemplate { variant }` expands
  ordinary IR entities/config in a single Command Bus transaction; Undo
  restores the exact pre-template project hash and Redo reapplies it.
  - `waves`: 24×24 warehouse (floor, 4 walls, roof beams, 4 cover crates,
    2 pillars, sun + 2 warm omni lights = 3), FPS player capsule/controller,
    3 combat pickups (health/ammo/rifle), 4 enemy spawn points, 4 AI enemies
    (2 chaser + 2 guard, 60 HP / 6 damage), 4 HUD widgets (health bar, ammo,
    score, wave), default menus/settings/save, starter combat weapons, starter
    animation graph, 3 lights and 6 tutorial cards.
  - `range`: same warehouse/pickups/HUD/menus with 5 static targets and 0 AI
    enemies.
- **Template versioning**: `updateFpsTemplate` bumps `templateVersion` and
  only appends missing tutorial cards; never overwrites scene nodes, controller
  values, crosshair or wave settings. One undo step.
- **Tutorial cards**: `tut-controller`, `tut-viewmodel`, `tut-waves`,
  `tut-pickups`, `tut-hud`, `tut-accessibility` in fa/en; clicking a card
  selects its target entity in the scene.
- **Generated runtime** `scripts/fps_runtime.gd` autoload `FpsRuntime` +
  `mapping.json.fps`: first-person Camera3D, mouse look with sensitivity/
  invert-Y, FOV, right-stick controller look, touch right-half look + touch
  buttons, crouch capsule/eye height, sprint multiplier, toggleable head-bob,
  footstep hooks, procedural gun viewmodel with sway/ADS FOV/muzzle flash/
  reload hooks, CanvasLayer crosshair drawing/hit marker, markers and hooks
  `--fps-test=1` / `--fps-demo=1`. Combat runtime from stage 19 supplies
  firing/ammo/health/feedback; stage 17 supplies HUD/menus/save; stage 18
  supplies enemy brains/nav config; stage 20 supplies player animation graph.
- **Commands/API/agent/UI**: `setFpsConfig`, `applyFpsTemplate`,
  `updateFpsTemplate` (atomic, exact inverses, fa/en Diff, Broad agent
  confirmation/audit); `GET /api/fps/library`,
  `GET /api/projects/:id/fps`, Play `fpsDemo`; agent tools
  `fps_create_template` (18), `fps_configure_controller` (8),
  `fps_configure_viewmodel` (8), `fps_update_template` (6); **FPS / اول‌شخص**
  rail panel fa/en RTL with template create/variant cards, version update,
  controller/viewmodel/crosshair/waves editors, tutorial cards, issues and
  weak-target note.
- **Exports**: `examples/export_slice` extended for `fps-windows` /
  `fps-android`; CI export-slice builds FPS Windows + APK artifacts and
  windows-clean-run executes the exported FPS exe with `--fps-test=1`
  (markers + zero errors). Local real Linux exported build smoke also logged.
- **Docs**: `docs/TEMPLATES.md`, stage 22 catalogue amendment.

## Evidence files

- `ui-flow.log` — real UI on weak slice: library (template v1, 2 variants,
  6 tutorial cards); one-click waves template `nodes 16→30`, 4 enemies,
  3 pickups, 4 HUD widgets, 5 menus, 6 tutorial cards, 3 lights; UI Undo
  restored exact pre-template hash and Redo exact post-template hash; UI edits
  sensitivity 2.25, FOV 88, invert-Y true, sway 0.7, crosshair ring; tutorial
  card click selected target; template v0→1 update preserved all edits and
  restored missing tutorial card; range variant applied (0 AI enemies, 5
  targets); console errors none, expected 409/400=0.
- `fps-library.json` — `/api/fps/library` real response.
- `range-template.json` — range variant summary (31 nodes, 0 enemies,
  5 targets).
- `agent-path.log` + `fps-agent-audit-fa/en.png` — `setFpsConfig` preview
  fa/en Diff; unconfirmed agent 409 `CONFIRMATION_REQUIRED` bilingual hash
  unchanged; confirmed actor=agent tool=`fps_configure_viewmodel` cost 8
  sensitivity=2.5 crosshair=dot; Undo exact hash; audit visible.
- `godot-selftest.log` / `godot-runtime.log` — real Godot 4.8 headless
  `--fps-test=1`, exit 0, zero errors: READY (variant waves, sensitivity 1,
  FOV 75, invert false, head-bob, sprint 1.45, crouch 0.95, controller/touch),
  viewmodel markers (sway 0.35, ADS 52, muzzle/reload), crosshair cross, mode
  waves (4/wave, 3 waves, targets 5, goal 12), tutorial cards 6, look changed
  yaw+pitch, ADS active, muzzle visible, reload active, crouch height switch
  1.90→0.95, crosshair cycle dot/cross/ring/none, sensitivity/FOV/invert
  setters, touch/controller markers, `TRIADIA_FPS_TEST_DONE`.
- `godot-import.log` exit 0; `godot-play-fps-fa.log` + `fps-play-fa-idle/fire/
  crouch.png` — real Xvfb Godot OpenGL3 `--write-movie` (36 frames 1280×720,
  `TRIADIA_LOCALE:fa`, exit 0, zero errors) running `--fps-demo=1`: FPS
  camera/viewmodel/crosshair/arena/HUD visible, muzzle flash, reload and
  crouch markers; copied to `screenshots/stage-22-*.png`.
- `export-smoke.log` — Godot 4.8 Linux export release (76,131,328 bytes,
  exit 0) and headless run of the exported binary with `--fps-test=1`:
  `TRIADIA_FPS_READY:template=fps-template-v1` + `TRIADIA_FPS_TEST_DONE`,
  exit 0, zero errors. CI adds FPS Windows clean run + Android APK artifact.
- UI screenshots fa/en: `fps-panel-empty-{fa,en}`, `fps-template-{fa,en}`,
  `fps-controller-fa`, `fps-tutorials-fa`, `fps-agent-audit-{fa,en}`,
  `fps-play-fa-{idle,fire,crouch}` → `screenshots/stage-22-*.png` (11 files).
- `performance.log` — weak host: UI waves template apply roundtrip 3712 ms
  software browser; codegen 44 ms (23 files); headless FPS self-test wall
  974 ms exit 0; weak Xvfb write-movie 36 frames 1280×720 10,561 ms wall
  (software GL); Linux export 37,429 ms / 76.1 MB.
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets`
  green (71 test suites, 0 failed); stage 22: IR `fps_tests` 6/6, Command Bus
  `stage22_tests` 6/6, Codegen `stage22_tests` 2/2 (deterministic + headless
  Godot self-test), app-shell `stage22_tests` 1/1 HTTP library/apply/agent/
  versioning/undo; all prior suites green.
- `ui-check.log` 0 errors (93 warnings), `ui-test.log` 22/22,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK, `console.log`
  editor errors none.

## Playtest / balance notes

- 100 HP + 25 starting armor, pistol 12-round magazine + rifle/ammo/health
  pickups; enemies 60 HP with 6 damage; 4 enemies in 24×24 arena with cover;
  score goal 12 across 3 waves; range mode has 5 targets / score goal 5.
- Pickups are placed in the open between cover blocks; the rifle pickup sits
  behind the centre pillar so players move through the arena.

## Known gaps (honest)

- Navigation bake on the warehouse template reports `TRIADIA_NAV_BAKED:
  polygons=0` in headless/Play on moz1; enemies/brains spawn and are ready but
  pathfinding on this box-walled arena is not confirmed. Enemy direct sight/
  attack still works only where navigation would route; this needs a navmesh
  recipe follow-up.
- Wave/range progression is runtime marker/score-driven over stages 18/19
  systems; there is no dedicated wave-spawner scene manager or win banner yet.
- Lean is a config/flag stub; ADS is FOV/viewmodel position stub; gun model is
  a simple procedural mesh replaceable by an asset; touch buttons build on
  touchscreen devices only (tested via config/self-test, no physical
  touchscreen on moz1).
- Windows/Android FPS export smoke is wired in CI export-slice +
  windows-clean-run; local evidence is the Linux exported binary smoke.
- moz1 software GL/browser timings are floors.

Next: stage 23.
