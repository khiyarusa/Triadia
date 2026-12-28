# Platformer deep (stage 25)

Stage 25 turns the vertical-slice controller into a platformer kit: tuned
movement feel, dynamic platforms with exact carrying, hazards with damage and
respawn, collectibles with grading, three editable levels, reachability
validation and speedrun/level-flow hooks.

## Movement model (`platformer.movement`)

- Feel presets: `tight` (run 7.4, jump height 3.0 m, gravity 26, coyote 0.12 s,
  buffer 0.12 s), `floaty` (run 6.4, jump 3.3 m, gravity 16, coyote/buffer
  0.16 s, air control 0.8) and `classic` (run 7.0, jump 2.8 m, gravity 22,
  accel/decel 36). All parameters are editable in the panel: walk/run speed,
  accel/decel, jump height, gravity, coyote time, jump buffer, variable jump
  and cut multiplier, wall slide/wall jump height+push, dash stub/speed/
  distance, air control, max fall speed.
- `platformer_player.gd` integrates these at fixed 60 Hz with horizontal
  accel/decel, air-control scaling, coyote+buffer jump, early release cut,
  wall slide and wall jump, dash stub burst/cooldown, and floor snapping.
- `simulate_jump` in Rust mirrors the same 60 Hz semi-implicit step loop and
  returns jump velocity, air time, max height and flat distance. The Godot
  self-test calls `platformer_player.simulate_jump_arc()` and compares against
  the IR constants (`TRIADIA_PF_TEST_JUMP:...:within=true`); reachability
  validation uses the same numbers (`margin 0.92` distance, `0.9` height), so
  validation cannot drift from the controller.

## Platform types and path editor

- `moving`, `falling`, `rotating`, `bounce`, `conveyor` with per-platform
  `axis`, `moveDistance`, `speed`, `pauseSecs`, optional `path` points (loop
  flag), `fallDelay`/`respawnSecs`, `rotateSpeedDeg`, `bouncePower`,
  `conveyorSpeed` and `carryPlayer`.
- Runtime stepping moves moving platforms along the path/axis triangle wave;
  falling platforms trigger under the player for `fallDelay`, drop and respawn;
  bounce launches the player with `bouncePower`; conveyor shifts the player by
  `conveyorSpeed`; rotating platforms spin at `rotateSpeedDeg`.
- Carrying rule: a standing player receives the exact platform displacement
  each step (`TRIADIA_PF_TEST_CARRY:...:drift=0.00000:ok=true`). Rust
  `simulate_platform_carry` assigns the exact offset and property tests prove
  zero drift across random paths. Godot's `AnimatableBody3D.sync_to_physics`
  is disabled for runtime-driven platforms so visual and collision transforms
  move immediately.
- UI path editor: semicolon-separated `x,y,z` points per platform, edit speed/
  move distance, one-click add point; validated 0–60 m distance, 0.1–30 speed,
  0–360° rotation, etc.

## Hazards, checkpoints, lives and respawn

- Hazard kinds `spikes`, `lava`, `water`, `crusher`, `laser` with damage
  (1–100), respawn flag, knockback, width/height, active/period seconds.
  Crushers drop on a cycle, lasers toggle, pools are trigger volumes.
- `_hit_hazard` applies invulnerability frames, decreases lives by
  `max(1, round(damage/20))`, resets to max lives on zero, and respawns at the
  last checkpoint or start (`TRIADIA_PF_HAZARD`, `TRIADIA_PF_RESPAWN`). Falling
  below `y < -14` counts as a 20-damage hazard. Checkpoints record the respawn
  position (`TRIADIA_PF_CHECKPOINT`). Lives/checkpoint state is stored in
  GameState variables and SaveSystem slots; SaveSystem's load hook calls
  `sync_from_state` (`TRIADIA_PF_TEST_SAVE:ok=true`).

## Collectibles and grading (`platformer.economy`)

- Collectible kinds `coin`, `star`, `secret` with value; picking up increments
  `pf_coins`/`pf_stars`/`pf_secrets` and emits `TRIADIA_PF_COLLECT`.
- Values: coin/star/secret multipliers and grade thresholds S/A/B/C
  (descending, 0–100 percentage). Level score = counts×values + speed bonus
  (`(par - time)/par × 20` when under par), clamped to 100%; grade emitted at
  `TRIADIA_PF_LEVEL_COMPLETE`. `simulate_grade` in Rust matches the runtime
  thresholds and is covered by tests.

## Level flow and camera

- Level pack: ordered levels with fa/en names, difficulty, seed, par time,
  optional time limit, unlock-after reference, start/goal node, checkpoint
  nodes, gaps, platforms, hazards and collectibles. Validation rejects
  duplicate ids/orders, missing nodes, bad unlock references, missing
  platforms/hazards/collectibles and `PF_UNREACHABLE_GAP` when
  `gapX > distance×0.92` or `riseY > height×0.9`.
- Flow config: world map stub, level select, speedrun mode/timer, ghost stub
  that reuses the racing ghost data model, max lives, respawn delay, target
  time. Runtime builds a world map overlay (`L`/Y or demo) listing levels with
  locked/unlocked states, selects levels hiding other tracks, tracks timer and
  unlocks the next level on completion. `TRIADIA_PF_TEST_FLOW` proves unlock +
  select; `TRIADIA_PF_TEST_PLATFORMS:kinds=5` proves all platform kinds act.
- Side-follow camera: distance, height, lookahead, dead-zone X/Y, vertical
  catch-up speed, smoothing and FOV. Runtime only moves the camera when the
  player leaves the dead zone, adds velocity lookahead and catches vertical
  movement (`TRIADIA_PF_TEST_CAMERA`).

## Template: 3-level pack (`applyPlatformerTemplate`)

- Variant `level-pack`, seed recorded. One Command Bus transaction replaces
  the scene with three side-by-side editable tracks (90 m apart) and copies
  movement/camera/economy/flow/touch config; Undo restores the exact prior
  hash and Redo reapplies it. `setPlatformerConfig` has exact snapshot inverse;
  `updatePlatformerTemplate` bumps version preserving edits.
- Level 1 “Calm hill”: 3 platforms, gaps 3.8 m/rise 0.4 m, 1 moving platform,
  spikes, 1 checkpoint, 3 coins + 1 star, par 24 s.
- Level 2 “Wind bridges”: 4 platforms, gaps 4.8/0.9, moving + falling, spikes
  + water, 1 checkpoint, 4 coins + 1 star + 1 secret, par 32 s.
- Level 3 “Fire tower”: 5 platforms, gaps 5.6/1.2, moving + falling + bounce +
  conveyor + rotating bonus platform, spikes + lava + crusher + laser, 2
  checkpoints, 5 coins + 2 stars + 1 secret, par 42 s, 90 s limit, dense flag
  for weak budget checking (<=180 nodes; template has 60 nodes). All gaps are
  reachable under all three feel presets.

## Generated Play and touch controls

`platformer_player.gd` and `platformer_runtime.gd` (autoload
`PlatformerRuntime`) are generated deterministically from IR. Touch layer
builds left/right/jump/dash buttons for touchscreens (or `--pf-force-touch=1`
in tests/self-test) and pushes input into the player
(`TRIADIA_PF_TEST_TOUCH:left=true:right=true:jump=true:dash=true:ok=true`).
Android APK export is built by CI; moz1 has no touchscreen device so device
touch was verified through the runtime layer/self-test and CI APK build, not a
physical hand test.

`--pf-test=1` proves: measured jump arc vs expected, all 9 gaps reachable,
moving-platform carry zero drift, checkpoint+hazard+respawn, economy/grade,
unlock+level select+speedrun/ghost reuse, all 5 platform kinds moving, camera
lookahead/dead-zone/catch-up, touch buttons, save/load roundtrip and done.
`--pf-demo=1` drives the real Play captures across all three levels plus the
world map in fa and en.

## Validation codes

`PF_TEMPLATE_VERSION`, `PF_PLAYER`, `PF_MOVEMENT_RANGE`, `PF_CAMERA_RANGE`,
`PF_ECONOMY_RANGE`, `PF_FLOW_RANGE`, `PF_LEVELS`, `PF_LEVEL`,
`PF_LEVEL_RANGE`, `PF_LEVEL_NODE`, `PF_CHECKPOINT`, `PF_UNLOCK`, `PF_GAP`,
`PF_UNREACHABLE_GAP`, `PF_PLATFORM`, `PF_HAZARD`, `PF_COLLECTIBLE`,
`PF_TRANSLATION`, `PF_BUDGET`.

## Known gaps (honest)

- Touch controls are verified by the generated touch layer/self-test and CI
  Android APK build; no physical Android device/touchscreen is attached to
  moz1, so real-device feel is unmeasured.
- World map is a level-select overlay stub, not a traversable overworld; ghost
  is a stub flag that reuses the racing ghost model name/fields, with no
  recorded replay playback yet (stage 49 bots/ghost work continues later).
- Falling platform physics is a scripted drop/respawn, not rigid-body debris;
  dash is a burst stub without i-frames.
- Performance on moz1 software GL/Xvfb is a weak floor; weak preset budget
  warning covers node counts >180 for dense levels.
