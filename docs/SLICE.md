# SLICE.md — stage 07 playable third-person slice

The vertical slice is the `slice-v1` IR template compiled by deterministic
`codegen` into a real Godot 4.8 project. Everything in the playable level is
authored in IR (nodes, components, environment, behavior cards) and every
mutation still goes through the Command Bus; no hand-written Godot scene edits
are needed.

## What the slice is

From `crates/ir/src/templates.rs` (`slice_project`), 16 entities:

- **Ground** (40×1×40 m static box), **Ramp** (4×0.35×6 m slab rotated 18°),
  three **Steps** (stairs at x=-5, 0.5 m rises), two **Crates**
  (dynamic 1×1×1 m RigidBody3D, mass 5, friction 0.6).
- **Moving platform** (`AnimatableBody3D`, kinematic mover from (8,1.6,4) to
  (8,1.6,-3), speed 2 m/s, pause 1 s, oscillates).
- **Player** (`CharacterBody3D` + capsule mesh/collider + `character`
  component + behavior cards `player_move`, `respawn_fall`, `spawn-start`).
- **Third-person camera** (`Camera3D` + camera component distance 5.5, height
  2.2, collision on, smoothing 8, fov 60).
- Three **Stars** (`Area3D` collectibles, value 1 each, layer Pickup, mask
  Player), **Checkpoint** (`Area3D` sphere trigger radius 0.9), **Goal flag**
  (`Area3D` box trigger at (0,1.2,-16)), **Sun** (DirectionalLight3D with
  shadows).
- Environment sky preset `sunset` (colors/ambient/fog from IR), 8 behavior
  cards, fa/en game strings (`hud.score`, `hud.controls`, `hud.win`, …),
  default input map.

## Controller (parameters live in IR, emitted as GDScript exports)

`player_controller.gd` (CharacterBody3D):

| Parameter | IR value | Behaviour | Measured in playthrough |
|---|---|---|---|
| `walk_speed` | 4.5 m/s | horizontal acceleration toward target velocity | **4.50 m/s** over 60 physics frames |
| `run_speed` | 7.0 m/s | while `run` (Shift / gamepad X) held | input map available |
| `acceleration` | 18 m/s² | `move_toward` velocity blending | accel ramp |
| `jump_height` | 1.6 m | jump velocity `sqrt(2·gravity·jump_height)` | **1.667 m** apex (60 Hz discrete) |
| `gravity` | 20 m/s² | vertical acceleration when airborne | measured in jump apex |
| `coyote_time` | 0.12 s | grace after leaving floor | timer in `_physics_process` |
| `jump_buffer` | 0.12 s | pre-land jump input buffered | timer in `_physics_process` |
| `step_offset` | 0.35 m | `_try_step_up`: test-move up + across + down to walkable floor | implemented, `floor_snap_length` set |
| `slope_limit_deg` | 45° | `floor_max_angle = deg_to_rad(...)` and step-down normal check | ramp walkable |
| `fall_y` | -8 m | below death plane → `respawn()` to last checkpoint/start | **verified** (teleported y=-20, respawned at checkpoint z=-8) |
| `push_force` | 40 | slide collision with RigidBody3D applies central impulse | **crate moved 0.110 m** in 70 frames |

- **Respawn/checkpoint**: checkpoint `body_entered` calls
  `player.set_checkpoint(global_position + (0,1,0))`; fall below `fall_y`
  resets position and velocity.
- **Pushable crates**: player slide collisions apply continuous impulse to
  dynamic `RigidBody3D` crates; crates collide with world and each other.
- **Animation hooks (placeholder rig)**: controller computes state `idle` /
  `walk` / `run` / `jump` from floor contact + horizontal speed + run action;
  emits `TRIADIA_ANIM:<state>` on transitions and bobs the placeholder mesh
  (walk/run sine, jump lift). Exposed via `get_anim_state()`. Full rig/animation
  state machine belongs to later rigging stages.

## Camera

`third_person_camera.gd` (Camera3D): follows player group, orbit right-drag
(mouse motion yaw/pitch, pitch clamped), `distance`/`height`/`smoothing`
exponential follow, **collision avoidance** via `PhysicsRayQueryParameters3D`
from focus to desired position excluding the player RID, pulls in 0.4 m from
hit; `aim_offset` + `set_aim_offset()` stub; `is_active`/current. Camera
auto-groups `camera` for player input-relative movement.

## Physics layers (fa/en names in generated `project.godot`)

| Bit | English | Persian | Used by |
|---|---|---|---|
| 1 | World | جهان | ground/ramp/stairs/crates static+dynamic, platform |
| 2 | Player | بازیکن | CharacterBody3D player |
| 4 | Enemy | دشمن | reserved for enemy bodies |
| 8 | Trigger | محرک | goal/checkpoint trigger areas |
| 16 | Pickup | جمع‌کردنی | collectible stars |

Named in `[layer_names]` as `World — جهان`, `Player — بازیکن`,
`Enemy — دشمن`, `Trigger — محرک`, `Pickup — جمع‌کردنی`. Area triggers detect
Player via `collision_mask = 2`; player collides with World (`mask=1`).

## Input map and rebinding model

`project.settings.input` (IR, `BTreeMap<String, Vec<String>>`) is the rebinding
data model; codegen emits Godot `[input]` actions with physical keycodes and
gamepad events:

- `move_forward`: W / Up + joypad axis Y -1 + D-pad up
- `move_back`: S / Down + joypad axis Y +1 + D-pad down
- `move_left`: A / Left + joypad axis X -1 + D-pad left
- `move_right`: D / Right + joypad axis X +1 + D-pad right
- `jump`: Space + joypad A (button 0)
- `run`: Shift + joypad X (button 2)
- `restart`: R

**Touch joystick stub**: when `DisplayServer.is_touchscreen_available()` or
`OS.has_feature("mobile")`, the HUD builds an on-screen `TouchStickStub`
control with ◀ ▶ ▼ move buttons and ▲ jump button that press/release the same
input actions. Full mobile touch controls/gestures are stage 36.

## Slice behaviors via cards

Codegen maps behavior cards to scripts/exported values: `player_move` (player
controller + parameters), `respawn_fall` (`fall_y`), `moving_platform` (mover
target/speed/pause → `moving_platform.gd`), `collectible` (value → area score +
`queue_free`), `goal_win` (`goal_trigger.gd` → HUD win), `checkpoint`
(`checkpoint.gd`), `patrol_enemy` (`patrol_enemy.gd`). Collectible adds score
to HUD and prints `TRIADIA_SCORE:n`; goal prints `TRIADIA_WIN`.

## HUD and bilingual export

`hud.gd` embeds IR fa/en strings (defaults merged), picks `fa` when Godot locale
starts with `fa` else `en` (`--language fa|en`), uses bundled Vazirmatn font
(OFL copied into generated project), RTL layout direction + Persian digits in
fa, shows title/score/controls, checkpoint toast, win banner; prints
`TRIADIA_LOCALE:<fa|en>` for evidence.

## Automated playthrough (input replay)

`scripts/godot-playthrough.gd` (run with pinned Godot `--headless --fixed-fps
60 --path <generated> --script ...`) drives real input actions only:
measures jump apex and walk speed, collects the ground star (score 0→1), pushes
a crate, moves the platform, activates the checkpoint, teleports below the
death plane to verify respawn, then walks to the goal trigger and verifies HUD
win. Latest run (`docs/evidence/stage-07/playthrough*.log`):

- balanced: exit 0, WIN at frame 776 (12.93 s simulated), jump **1.667 m**,
  speed **4.50 m/s**, score 1, crate moved 0.110 m, platform moved 2.333 m,
  checkpoint spawn z=-8.00, respawn y=0.80 z=-8.00.
- weak preset: identical 776-frame playthrough, wall **609 ms** on moz1
  2 vCPU/2 GB headless (0.78 ms wall/physics frame including engine overhead).
- Xvfb OpenGL3 software llvmpipe rendered run (weak preset, 120 fixed frames):
  wall 29,492 ms (245.8 ms/frame including startup on this GPU-less host) —
  honest software floor, not a hardware-GPU budget claim.

## What the slice deliberately does not do

- No imported glTF/model-component instancing in generated scenes yet (IR v1
  has no model-instance component; assets are copied/mapped for later).
- No enemy AI waves, audio assets in the slice level, rigged animation clips,
  save/profiles, menus/level select, or full mobile touch controls (later
  stages 35–48/36).
- Play/parity harness with editor-vs-Godot screenshots and export packaging
  are stages 08–09.
