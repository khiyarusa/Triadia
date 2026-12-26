# Stage 07 evidence — Third-person controller, camera, physics slice game

Real artifact: Rust `app-shell` at `127.0.0.1:43119` (data dir
`/tmp/opencode/triadia-s07b`), pinned Godot `4.8.stable.official.6b1d9928d`,
slice project `proj-071fa8cf` generated through `codegen`; Godot Play rendered
in Xvfb + OpenGL3 (llvmpipe software GL); editor screenshots from the running
Svelte app in headless Chromium.

## What shipped

- **Slice built entirely from IR + codegen** (`slice-v1` template): ground,
  ramp, stairs, crates, moving platform, 3 stars, checkpoint, goal, player,
  third-person camera, sun, 8 behavior cards, fa/en strings.
- **Controller** (`player_controller.gd`): walk/run, acceleration, jump with
  coyote time + jump buffer, gravity tuned from IR, slope limit + floor snap,
  step-up test-move (`step_offset`), fall respawn to last checkpoint, crate
  push impulses (`push_force`), animation state hooks (`idle`/`walk`/`run`/
  `jump`, placeholder bob, `TRIADIA_ANIM` log + `get_anim_state()`).
- **Camera** (`third_person_camera.gd`): orbit right-drag, collision ray
  avoidance excluding player, smooth exponential follow, distance/height/fov
  from IR, `aim_offset` + `set_aim_offset` stub, active flag.
- **Physics**: CharacterBody3D, StaticBody3D, RigidBody3D crates, Animatable
  moving platform, Area3D triggers/pickups; bilingual physics layer names in
  project.godot (`World — جهان`, `Player — بازیکن`, `Enemy — دشمن`,
  `Trigger — محرک`, `Pickup — جمع‌کردنی`) mapped to bits 1–5.
- **Behaviors via cards**: `player_move`, `respawn_fall`, `moving_platform`,
  `collectible` (score + queue_free), `goal_win` (HUD win state), `checkpoint`
  (respawn update), `patrol_enemy`.
- **HUD + localisation**: embedded IR fa/en strings, locale detection
  (`TRIADIA_LOCALE`), Vazirmatn font copied to generated project, RTL layout
  and Persian digits in fa, score/controls/checkpoint toast/win banner;
  `TRIADIA_SCORE`/`TRIADIA_WIN` markers.
- **Input map**: WASD/arrows + gamepad axis/D-pad/buttons serialized in
  project.godot; `settings.input` is the rebinding data model; on-screen
  `TouchStickStub` buttons appear on touchscreen/mobile (full touch = stage 36).
- **Playthrough driver** `scripts/godot-playthrough.gd` (real input actions)
  and **Godot capture** `scripts/godot-capture.gd`; docs `docs/SLICE.md`,
  `docs/CODEGEN.md` updated; tests `codegen/tests/stage07_tests.rs`.

## Evidence artifacts

- `playthrough.log` (balanced preset): exit 0, `TRIADIA_PLAYTEST_WIN
  frames=776 seconds=12.93`, jump height **1.667 m** (IR 1.6), walk speed
  **4.50 m/s** (IR 4.5), star score 0→1, crate pushed **0.110 m**, moving
  platform moved 2.333 m, checkpoint spawn z=-8.00, fall respawn y=0.80
  z=-8.00, animation states idle/walk/jump logged, goal won, zero script errors.
- `playthrough-weak.log` + `performance.log`: same 776-frame playthrough on
  weak preset wall **609 ms** on moz1 2 vCPU/2 GB headless (0.78 ms
  wall/physics-frame incl. engine overhead); rendered weak-preset run under
  Xvfb OpenGL3 software llvmpipe 120 fixed frames wall 29,492 ms (245.8
  ms/frame incl. startup — honest GPU-less software floor, not a hardware-GPU
  claim).
- `headless-import.log`: `godot --headless --import` exit 0, zero errors.
- Editor-vs-Godot Play screenshot pairs (1280×720):
  - `editor-fa.png` / `godot-play-fa.png` (`TRIADIA_LOCALE:fa`, Persian HUD)
  - `editor-en.png` / `godot-play-en.png` (`TRIADIA_LOCALE:en`, English HUD)
  - `godot-play-fa.log` / `godot-play-en.log` capture logs (exit 0, PNG
    magic/bytes 141,567 / 142,831).
- `editor-flow.log` + `console.log`: slice project created, codegen balanced
  `ce45fdf6bcb3`, weak regenerate `f9286b3f4cd2` (scene skipped, project.godot
  updated), editor console errors none.
- `agent-path.log`: agent Command Bus preview Diff fa/en for preset change
  («کیفیت گرافیک از سبک به متعادل عوض میشه» / `Graphics preset changes from
  weak to balanced`), commit actor `agent`, tool `tune_slice_preset`, cost 12,
  audit entry, Undo restored the exact pre-transaction hash.
- `tests.log`: codegen 9/9 (determinism/golden/cache/headless import+run),
  stage07 2/2 (input map rebinding + gamepad + layers + scripts; headless
  playthrough reaches goal with measured params/score/push/respawn, weak
  preset), asset-pipeline 15/15, IR 12/12, Command Bus 20/20, agent-tools 3/3,
  app-shell smoke.
- `licence.log`: licence policy ok (120 crates, 96 npm packages) + pins.
- Key screenshots copied to `screenshots/stage-07-*.png`.

## Known gaps (stated plainly)

- Stairs in the template rise 0.5 m per step while slice `step_offset` is
  0.35 m, so the stair block requires jumping; step-up logic itself is
  implemented with `step_offset` and tested for compile/behaviour in codegen
  tests, but no automated stair-walk test was added.
- Placeholder animation rig only (mesh bob + state names); real rigs/clips/
  AnimationTree are later-stage work.
- Touch controls are a working on-screen button stub, not a full mobile
  joystick/gesture system (stage 36).
- Rendering on moz1 is software OpenGL under Xvfb (no GPU); weak-profile
  render timing is reported as the software floor; hardware-GPU capture is not
  possible on this server.
- Editor and Godot Play screenshots are the same slice start moment from two
  renderers; repeatable camera-matched parity harness is stage 08.
