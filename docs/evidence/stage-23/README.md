# Stage 23 evidence — racing template

All artefacts were produced from the running editor/server (`app-shell` +
`ui/dist`), real Godot 4.8-stable headless/Play/export runs on moz1.

## What was built

- **IR**: skip-default `Project.racing` (`RacingConfig`) with `VehicleTuning`
  (handling presets arcade/drift/sim_lite, car/bike/kart, maxSpeed,
  acceleration, braking, steering, grip, driftGrip, boostForce, boostEnergy,
  airborneControl, resetBelowY, body/accent/wheel colours, model/audio asset
  hooks), `TrackConfig` (seed, roadWidth, bankingDeg, sampleCount, closed loop,
  terrain flatten flag, 8 closed control points, ordered checkpoints, start/
  finish sample, laps, countdown, wrong-way dot, shortcut guard), AI racers
  (skill, lineOffset, rubberBand), race flow (laps/countdown/results/ghost stub/
  difficulty variable), camera (chase/hood, distance, height, FOV, speed FOV
  kick/amount, replay stub), touch (buttons/tilt stub) and `RACE_*` validation.
- **Seeded track**: deterministic `generate_track(seed,width,banking,samples)` +
  closed Catmull-Rom `track_samples` + lateral `racing_line` offsets +
  `track_hash`; same seed/params reproduce identical IR hash.
- **One-transaction template recipe**: `applyRacingTemplate { variant:"circuit",
  seed }` expands real IR entities — 24 road segments (mesh+collider+static
  body with width/banking/tangent transform), 48 side barriers, ground slab,
  6 checkpoint/start-finish trigger gates, gantry, sun, player car
  (`CharacterBody3D` with box mesh/collider), 3 AI racer props, HUD variables/
  widgets (lap, position, speed, boost), menus/save — in one Command Bus
  transaction; Undo restores exact pre-template hash; Redo reapplies.
- **Lap proof/rules**: `simulate_lap(track, passed, stepSecs, laps)` exact
  ordered checkpoint timing, wrong-way count, shortcut rejection, fa/en
  messages; `POST /api/projects/:id/racing/validate-laps`; runtime guards
  `TRIADIA_RACE_CHECKPOINT/LAP/FINISH/RESULTS/WRONG_WAY/SHORTCUT_BLOCKED`.
- **Generated runtime**: `scripts/race_vehicle.gd` (arcade acceleration/
  braking/steering, grip/drift model, boost energy, airborne control/gravity,
  reset below Y or R/restart, touch inputs, engine hook marker) and
  `scripts/race_runtime.gd` autoload `RaceRuntime` (countdown/laps/positions,
  checkpoints/lap timing/wrong-way/shortcut guard, reset-to-track, spline AI
  racers with offsets/rubber-banding, chase/hood camera + speed FOV kick, HUD
  GameState updates, touch buttons/tilt stub, ghost/replay stubs, `--race-demo=1`
  and `--race-test=1`). `mapping.json.racing` records track hash/samples/
  checkpoints/laps/vehicle/AI/camera.
- **Template versioning**: `updateRacingTemplate` bumps version and preserves
  all scene/handling/camera edits (one undo step).
- **Commands/API/agent/UI**: `applyRacingTemplate`, `setRacingConfig`,
  `updateRacingTemplate` (atomic, exact snapshot inverses, fa/en Diff, Broad
  agent confirm/audit); `GET /api/racing/library`,
  `GET /api/projects/:id/racing`, `POST /racing/validate-laps`; Play
  `raceDemo`; agent tools `racing_generate_track` (18), `racing_place_checkpoints`
  (10), `racing_tune_handling` (10), `racing_validate_laps` (4 read-only);
  **Racing / مسابقه** rail panel fa/en RTL (seed template create, preset/kind
  chips + all handling fields, colour pickers, track width/banking/laps/
  countdown, checkpoint list, lap validation proof, AI racer skill/offset/
  rubber-band, camera/touch/ghost toggles, issues, weak perf note).
- **Exports**: `examples/export_slice` extended `race-windows` / `race-android`;
  CI export-slice builds racing Windows + APK artifacts and windows-clean-run
  executes racing exe with `--race-test=1`; local Linux exported binary smoke
  logged.
- **Docs**: `docs/RACING.md`, stage 23 catalogue amendment.

## Evidence files

- `ui-flow.log` — real UI weak slice: library (template `racing-template-v1`
  v1, 3 presets, 3 vehicle kinds); one-click circuit seed 23 `nodes 16→86`:
  6 checkpoints, 3 AI racers, 4 HUD widgets, 5 menus, 24 road segments,
  48 barriers; UI Undo exact pre-template hash +
  Redo exact; edits drift preset, maxSpeed 33, steering 2.05, laps 2, FOV kick
  16; UI lap validation result fa/en `دور کامل شد: ۲ دور، زمان آخرین دور ۶
  ثانیه` / laps 2 / last lap 6 s / wrong-way 0 / shortcuts 0; console errors
  none, expected 409/400=0.
- `racing-library.json` — `/api/racing/library` real response.
- `agent-path.log` + `racing-agent-audit-fa/en.png` — `setRacingConfig` preview
  fa/en Diff; unconfirmed agent 409 `CONFIRMATION_REQUIRED` bilingual hash
  unchanged; confirmed actor=agent tool=`racing_tune_handling` cost 10
  maxSpeed 35 steering 2.2; Undo exact; `racing_validate_laps` read-only valid
  true 2 laps 6 s hash unchanged; audit visible.
- `godot-selftest.log` / `godot-runtime.log` — real Godot 4.8 headless
  `--race-test=1`, exit 0, zero errors: vehicle markers, race READY
  (template/seed 23/samples 24/laps 2/checkpoints 6/AI 3/camera chase/FOV kick/
  touch/tilt/ghost/replay), 2 ordered laps with exact 6.000 s lap timing and
  finish/results markers, 40 wrong-way events under reverse velocity, reset
  back on track y=0.80, 3 AI racers moved, TEST_DONE.
- `godot-import.log` exit 0; `godot-play-race-fa.log` +
  `racing-play-fa-{start,turn,chase}.png` — real Xvfb Godot OpenGL3
  `--write-movie` 36 frames 1280×720 `TRIADIA_LOCALE:fa`, exit 0, zero errors
  running `--race-demo=1`; FPS camera/chase view of circuit, cars, HUD and
  checkpoints; copied to `screenshots/stage-23-*.png`.
- `export-smoke.log` — real Godot 4.8 Linux export 76,091,744 bytes exit 0 +
  exported binary headless `--race-test=1`: `TRIADIA_RACE_READY:template=
  racing-template-v1` + `TRIADIA_RACE_TEST_DONE`, exit 0, zero errors.
- UI screenshots fa/en: `racing-panel-empty-{fa,en}`, `racing-template-{fa,en}`,
  `racing-handling-fa`, `racing-validation-{fa,en}`, `racing-agent-audit-
  {fa,en}`, `racing-play-fa-{start,turn,chase}` → `screenshots/stage-23-*.png`
  (12 files).
- `performance.log` — weak host: UI template apply roundtrip 2455 ms software
  browser; codegen 58 ms (20 files); headless racing self-test wall 709 ms
  exit 0; weak Xvfb write-movie 36 frames 1280×720 10,156 ms wall; Linux
  export 7768 ms / 76.1 MB.
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets`
  green (75 test suites, 0 failed); stage 23: IR `racing_tests` 7/7, Command
  Bus `stage23_tests` 5/5, Codegen `stage23_tests` 2/2 (deterministic +
  headless Godot lap proof), app-shell `stage23_tests` 1/1 HTTP library/apply/
  agent/validate/undo; all prior suites green.
- `ui-check.log` 0 errors (96 warnings), `ui-test.log` 22/22,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK, `console.log`
  editor errors none.

## Playtest notes

- Default arcade car: max 34 m/s, accel 15, brake 24, steer 1.6, grip 7,
  drift grip 2, boost 14; 3 laps × 6 checkpoints; 3 AI racers (skill 0.78–0.90,
  offsets -2.2/0/+2.2 m, rubber-band 0.35). Drift preset lowers grip for
  slides; sim-lite is grippier/faster; bike gains top speed/steer, kart gains
  accel/steer.
- Weak preset target 30 FPS; enemy budget N/A, AI racer budget weak 4.

## Known gaps (honest)

- Vehicle physics is a custom arcade `CharacterBody3D` model rather than Godot
  `VehicleBody3D` wheel/suspension simulation; tire slip and engine audio are
  hooks/markers until licensed model/audio assets are installed.
- Track width/banking/seed regenerate scene geometry when applying the template
  from a seed; editing width/banking/laps later updates IR/runtime metadata but
  existing road collider meshes are not rebuilt (apply a seed to rebuild).
- Touch tilt is a stub flag; touch buttons are built on touchscreen devices
  (validated by config/self-test; moz1 has no touchscreen).
- Ghost/replay are stub flags/markers; AI collision avoidance is lateral line
  offset separation, not dynamic steering avoidance.
- Play demo logs show checkpoints but not a full demo lap (headless self-test
  proves 2 exact laps); local export smoke is Linux, CI covers racing Windows
  exe + Android APK export/clean-run.
- moz1 software GL/browser timings are floors.

Next: stage 24.
