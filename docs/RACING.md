# RACING.md — racing template, vehicle handling, spline track and lap rules (stage 23)

Product name tentative **Triadia** (no suffix, unconfirmed).

## 1. IR model (`Project.racing`)

Skip-default `RacingConfig` stores template id/version/variant/player entity,
`vehicle` (`VehicleTuning`), `track` (`TrackConfig`), `aiRacers`, `race`,
`camera` and `touch`.

- **Vehicle tuning**: preset `arcade` | `drift` | `sim_lite`, kind `car` |
  `bike` | `kart`, maxSpeed, acceleration, braking, steering, grip, driftGrip,
  boostForce, boostEnergy, airborneControl, resetBelowY, body/accent/wheel
  colours, optional model/engine-audio asset hooks (must exist in project).
- **Track**: seed, roadWidth, bankingDeg, sampleCount, closedLoop,
  flattenTerrain flag, 8 closed control points, checkpoint list
  (`id`, `sampleIndex`, `radius`), startFinishSample, laps, countdown, wrong-way
  dot threshold, shortcut guard ratio.
- **AI racers**: id, fa/en names, scene entity, kind, skill, lateral
  lineOffset, rubberBand, colour. 3 racers by default (weak budget warning at
  >4).
- **Race flow**: laps, countdown, results screen flag, ghost stub flag,
  difficulty variable name (`ai_difficulty`).
- **Camera**: chase/hood mode, distance, height, base FOV, speed FOV kick +
  amount, replay stub.
- **Touch**: touch buttons + tilt-steering stub flags.

Validation `RACE_*` (fa/en): `RACE_TEMPLATE_VERSION`, `RACE_PLAYER`,
`RACE_VEHICLE_RANGE`, `RACE_VEHICLE_ASSET`, `RACE_TRACK_WIDTH`,
`RACE_TRACK_POINTS`, `RACE_TRACK_CLOSED`, `RACE_CHECKPOINTS`,
`RACE_CHECKPOINT_ORDER`, `RACE_START_FINISH`, `RACE_FLOW_RANGE`,
`RACE_GUARDS`, `RACE_AI_RACER`, warning `RACE_AI_BUDGET`, `RACE_CAMERA_RANGE`,
warning `RACE_LAPS_MISMATCH`.

## 2. Seeded spline track and checkpoints

`generate_track(seed, roadWidth, bankingDeg, sampleCount)` deterministically
builds 8 control points using splitmix64, closed Catmull-Rom samples
(`track_samples`), 6 evenly spaced checkpoint sample indices and a stable
`track_hash`. The same seed and parameters always reproduce byte-identical
track IR. `racing_line(track, offset)` offsets the centre line laterally by an
AI racer's `lineOffset`.

`build_racing_template` expands the recipe into ordinary IR entities: 24 road
segment platform nodes (width/banking/tangent transform, mesh + box collider +
static body), 48 side barriers, ground slab, checkpoint/start-finish trigger
gates, start gantry, sun light, player car (`Character` + box mesh/collider),
3 AI racer props, HUD variables/widgets (lap, position, speed, boost), menus
(save/settings) and `racing` config. All parts remain editable/deletable IR.

## 3. Lap/checkpoint simulation and wrong-way/shortcut rules

`simulate_lap(track, passed, stepSecs, laps)` starts just after the start line
(expected order begins at checkpoint 1, wraps to checkpoint 0 to complete a
lap). It counts exact laps, rejects skipped checkpoints as shortcuts
(`shortcutRejected`), counts backwards checkpoint steps as `wrongWayEvents`,
and returns exact `lapTimeSecs`/`totalTimeSecs` plus fa/en verdicts.

`POST /api/projects/:id/racing/validate-laps` exposes the simulation with an
optional `passed` sequence (default synthetic ordered proof), `laps` and
`stepSecs`; it is read-only and returns `trackIssues`/`trackHash`.

## 4. Generated runtime

- `scripts/race_vehicle.gd` (attached to the player `CharacterBody3D`):
  arcade acceleration/braking/steering, forward/lateral velocity grip model,
  reduced `driftGrip` while drifting (Space), boost energy (Shift) with extra
  target speed, reduced airborne control + gravity, reset-to-track when falling
  below `resetBelowY` or pressing R/restart, touch throttle/steer/boost/drift
  setters, engine-audio hook marker, `TRIADIA_RACE_VEHICLE` marker.
- `scripts/race_runtime.gd` autoload `RaceRuntime`: race countdown/laps/
  positions, checkpoint order/wrong-way/shortcut guard markers
  (`TRIADIA_RACE_CHECKPOINT/LAP/FINISH/RESULTS/WRONG_WAY/SHORTCUT_BLOCKED`),
  reset-to-track (`TRIADIA_RACE_RESET`), AI racers moving on the spline racing
  line with offsets and rubber-banding, chase/hood camera with speed FOV kick,
  race HUD variables into `GameState`, touch buttons (gas/brake/left/right/
  boost/drift/reset) when a touchscreen is present, tilt/replay/ghost stubs,
  `--race-demo=1` motion for Play captures and `--race-test=1` deterministic
  self-test (3 ordered laps, wrong-way events, reset, AI update).
- `mapping.json.racing` records seed, trackHash, sample count, checkpoint
  indices, laps, vehicle tuning, AI racer node paths, camera/touch settings.

## 5. Commands, API, agent tools, UI

- Commands: `applyRacingTemplate { variant, seed? }`, `setRacingConfig`,
  `updateRacingTemplate` (atomic, exact snapshot inverses, fa/en Diff, Broad
  agent confirm/audit). Template apply is one transaction; Undo restores exact
  pre-template hash; version update bumps version without overwriting edits.
- API: `GET /api/racing/library`, `GET /api/projects/:id/racing`,
  `POST /api/projects/:id/racing/validate-laps`; Play `raceDemo` →
  `--race-demo=1`.
- Agent tools: `racing_generate_track` (18, Broad),
  `racing_place_checkpoints` (10, Broad), `racing_tune_handling` (10, Broad),
  `racing_validate_laps` (4, read-only).
- UI: **Racing / مسابقه** rail panel fa/en RTL with seed/template create,
  handling preset/kind chips + numeric sliders for all tuning values, colour
  pickers, track width/banking/laps/countdown, checkpoint list, lap validation
  proof, AI racer skill/offset/rubber-band, camera/touch/ghost toggles and
  validation issues.

## 6. Known gaps (honest)

- Vehicle physics is a custom arcade `CharacterBody3D` model, not Godot
  `VehicleBody3D` wheel/suspension simulation; tire slip/engine audio are hooks
  only until licensed audio/model assets are installed.
- Track width/banking/seed are applied to scene geometry when the template is
  created from that seed; editing width/banking later updates IR/runtime
  metadata without rebuilding existing road collider meshes (apply a new seed
  from the panel to regenerate geometry).
- Touch tilt is a stub flag; touch buttons are built on touchscreen devices
  (validated by config/self-test on moz1 which has no touchscreen).
- Ghost/replay are stub flags/markers; AI collision avoidance is separation by
  lateral line offsets rather than dynamic avoidance.
- CI exports slice/FPS/racing Windows+APK artifacts and runs their clean-run
  self-tests; local evidence also includes an exported Linux racing binary
  smoke test.
