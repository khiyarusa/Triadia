# Stage 25 evidence — platformer deep

All artefacts were produced from the running editor/server (`app-shell` +
`ui/dist`), real Godot 4.8-stable headless/Play/export runs on moz1.

## What was built

- **IR**: skip-default `Project.platformer` with movement feel presets
  (`tight`/`floaty`/`classic`), full tuning (walk/run/accel/decel/jump height/
  gravity/coyote/buffer/variable jump cut/wall slide+jump/dash stub/air
  control/max fall), side-follow camera (lookahead, dead zones, vertical
  catch-up, smoothing, FOV), 3-level pack (level names/order/difficulty/seed/
  par/time-limit/unlock-after/start/goal/checkpoints/gaps/platforms/hazards/
  collectibles/dense flag), economy (coin/star/secret values + S/A/B/C grade
  thresholds), flow (world map stub, level select, speedrun/ghost stub reusing
  racing model, lives, respawn delay) and touch controls. Canonicalization
  sorts levels and all nested lists.
- **Simulation/validation**: `simulate_jump` mirrors the controller's 60 Hz
  semi-implicit step; `simulate_platform_carry` proves exact zero drift;
  `simulate_grade` matches runtime grading; `reachability_report` checks all
  gaps with 0.92 distance/0.9 height margin. Validation flags template
  version, player node, movement/camera/economy/flow ranges, level ids/order/
  names/par/limits, missing start/goal/checkpoint/platform/hazard/collectible
  nodes, bad unlock references, unreachable gaps (`PF_UNREACHABLE_GAP`),
  translation gaps and weak dense budget (>180 nodes).
- **One-transaction template**: `applyPlatformerTemplate { variant:
  "level-pack", seed }` builds 60 real IR nodes covering 3 side-by-side tracks
  (16→60 nodes from slice): 3/4/5 segments with 2/3/4 gaps (3.8/4.8/5.6 m),
  8 dynamic platforms covering all 5 kinds (moving, falling, rotating, bounce,
  conveyor), 10 hazards covering spikes/lava/water/crusher/laser, 17
  collectibles (coins/stars/secrets), 4 checkpoints, starts/goals, player,
  sun, HUD (coins/stars/lives/time), menus and save. Undo restores exact prior
  hash; Redo reapplies; `setPlatformerConfig` snapshot inverse;
  `updatePlatformerTemplate` preserves edits.
- **Generated runtime**: `scripts/platformer_player.gd` (fixed 60 Hz
  controller, feel constants, `simulate_jump_arc` measurement, touch input)
  and `scripts/platformer_runtime.gd` autoload `PlatformerRuntime` (platform
  stepping/carry, hazards/crusher/laser cycles, checkpoints/lives/respawn,
  collectibles/economy/grades, 3-level selection + world map overlay/unlock,
  speedrun timer/ghost stub, side-follow camera, touch layer, save sync via
  GameState/SaveSystem, `--pf-test=1` and `--pf-demo=1`).
- **API/agent/UI**: `GET /api/platformer/library`,
  `GET /api/projects/:id/platformer`,
  `POST /api/projects/:id/platformer/validate-reachability`; agent tools
  `platformer_generate_levels` (16, Broad), `platformer_tune_movement` (8,
  Broad), `platformer_place_hazards` (10, Broad), `platformer_configure_flow`
  (8, Broad), `platformer_validate_reachability` (4, read-only); **Platformer
  / پلتفرمر** rail panel fa/en RTL with template, reachability report,
  feel presets + movement/camera fields, level selector, platform escape with
  path editor + add point, hazard damage/period, economy/flow/speedrun/touch
  toggles and PF issues.
- **Exports/CI**: `export_slice` adds `platformer-windows/android/linux`; CI
  export-slice builds platformer Windows + Android APK artifacts and
  windows-clean-run executes the exported Windows exe with `--pf-test=1
  --pf-force-touch=1`.
- **Docs**: `docs/PLATFORMER.md`, agent catalogue stage 25 amendment.

## Evidence files

- `ui-flow.log` — real UI weak slice: library template v1, 3 feel presets,
  5 platform/hazard kinds; one-click pack `nodes 16→60`, 3 levels, 8
  platforms, 10 hazards, 17 collectibles, 4 checkpoints; UI Undo exact
  pre-template hash + Redo exact; reachability report fa/en valid (height
  2.90 m, distance 7.03 m, air 0.90 s; 2/3/4 gaps OK); floaty preset,
  runSpeed 6.6, jumpHeight 3.4, coyote 0.17, buffer 0.18, camera lookahead
  3.2; parTime 26, platform speed 1.9, path points 3→4 via path editor,
  hazard damage 30; maxLives 5, coinValue 12, gradeS 85, speedrun toggled
  off→on verified; console errors none, expected 409/400=0.
- `platformer-library.json` — `/api/platformer/library` real response.
- `agent-path.log` + `platformer-agent-audit-fa/en.png` —
  `setPlatformerConfig` preview fa/en Diff; unconfirmed agent 409
  `CONFIRMATION_REQUIRED` bilingual hash unchanged; confirmed actor=agent
  tool=`platformer_tune_movement` cost=8 runSpeed 6.8/lives 4; Undo exact;
  `platformer_validate_reachability` read-only valid true jumpHeight 3.313 /
  jumpDistance 8.58 m / 9 gaps hash unchanged; audit visible.
- `godot-selftest.log` / `godot-runtime.log` — real Godot 4.8 headless
  `--pf-test=1 --pf-force-touch=1 --language fa --skip-menu=1`, exit 0, zero
  errors: READY template v1 levels 3 feel floaty jumpHeight 3.31 distance 8.58
  lives 5 reachable true speedrun true ghostStub true ghostReuseRacing true
  touch true locale fa rtl true; measured jump 3.313/8.580 matches expected
  within true; reach gaps 9 valid true; carry steps 180 drift 0.00000 ok true;
  checkpoint hazardLives 5→3 respawnedAtCheckpoint true ok true; economy
  coins 3 stars 1 score 105 grade S ok true; flow unlocked 3 selected 3
  completed 2 speedrun/ghost reuse ok true; all 5 platform kinds moved ok
  true; camera lookahead/dead-zone/catch-up ok true; touch 4 buttons ok true;
  save roundtrip ok true lives 2 unlocked 2 coins 1 bestTime 17.5; TEST_DONE.
- `godot-import.log` exit 0; `godot-play-platformer-{fa,en}.log` +
  `platformer-play-{fa,en}-{level1,level2,level3,worldmap}.png` — real Xvfb
  Godot OpenGL3 `--write-movie` 54 frames 1280×720 per locale with
  `--language fa/en --skip-menu=1 --pf-demo=1`: three editable levels +
  world-map/level-select overlay; exit 0 zero errors, 3 level markers and
  world map marker; copied to `screenshots/stage-25-*.png`.
- `export-smoke.log` — real Godot 4.8 Linux export 76,089,928 bytes exit 0 +
  exported binary headless `--pf-test=1 --pf-force-touch=1 --language fa
  --skip-menu=1`: READY + CARRY ok + SAVE ok + TEST_DONE, exit 0, zero errors.
- UI screenshots fa/en: `platformer-panel-empty-{fa,en}`,
  `platformer-template-{fa,en}`, `platformer-reachability-{fa,en}`,
  `platformer-movement-{fa,en}`, `platformer-levels-{fa,en}`,
  `platformer-flow-{fa,en}`, `platformer-agent-audit-{fa,en}`, Play
  level1/level2/level3/worldmap fa+en → `screenshots/stage-25-*.png`
  (22 files).
- `performance.log` — weak host: UI template apply 2,620 ms software browser;
  codegen 40 ms (20 files); headless self-test 1,162 ms exit 0; weak Xvfb
  write-movie 54 frames 1280×720 12,749 ms (fa) / 13,288 ms (en); Linux
  export 7,512 ms / 76.09 MB.
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets`
  green (83 suites, 0 failed); stage 25: IR `platformer_tests` 5/5 incl.
  proptest carry zero drift, Command Bus `stage25_tests` 5/5 incl. proptest
  undo/redo, Codegen `stage25_tests` 3/3 (deterministic + headless fa RTL
  self-test + headless en LTR floaty), app-shell `stage25_tests` 1/1 HTTP
  library/apply/agent/reachability/invalid-gap/undo; all prior suites green
  incl. golden codegen unchanged.
- `ui-check.log` 0 errors (102 warnings), `ui-test.log` 22/22,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK,
  `console.log` editor errors none.

## Playtest notes

- Default tight jump: velocity ~12.49 m/s, air ~0.95 s, measured max height
  2.896 m, flat distance 7.030 m; all pack gaps/rises (max 5.6 m/1.2 m) fit
  with margin. Floaty: 3.31 m/8.58 m; classic remains above pack gaps.
- Carrying rule adds exact platform delta to standing player; Rust property
  test proves drift 0.0 and Godot 180-step test logs drift 0.00000.
- Level 1/2/3 smoke flow: 1 checkpoint+spikes, 2 platforms+water, 5 platform
  kinds+4 hazard kinds+2 checkpoints; world map lists 3 levels with lock
  markers based on `pf_unlocked`.

## Known gaps (honest)

- Touch controls are verified through the generated layer/self-test
  (`--pf-force-touch=1`) and CI Android APK build; moz1 has no physical
  touchscreen/Android device, so real-device touch feel is unmeasured.
- World map is a level-select overlay stub, not a traversable overworld;
  ghost is a stub flag reusing the racing ghost data model fields with no
  replay playback yet.
- Falling platforms are scripted drops/respawns, not rigid-body debris; dash
  is a burst stub without i-frames.
- Software GL/Xvfb timing on moz1 is a weak floor, not a GPU measurement.

Next: stage 26.
