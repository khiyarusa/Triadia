# Stage 36 evidence — mobile touch controls

All artefacts come from the running editor/server (`app-shell` + `ui/dist`),
real Command Bus layout apply/Undo, real Godot 4.8 headless touch selftests
and real Godot Play frames under Xvfb at phone-sized viewports.

## What was built

- **IR `ir::touch`**: `TouchConfig` stored in `Project.touch` (skip-default):
  ude 4 presets (twin_stick, joystick_buttons, tap_to_move, swipe_camera),
  controls (`joystick|look_pad|button|tap_zone|swipe_zone`) mapped to the same
  input action names as keyboard/gamepad, labels fa/en, normalised x/y, size
  48–180 px, opacity, haptics, visible, orientation, left-handed mirror,
  safe-margin + notch reserve, control scale, swipe/tap camera sensitivity and
  deadzone, pause-on-interruption. `build_touch_preset` covers every gameplay
  action (input map keys + active systems/cards) with extra buttons up to 16.
- **Safe area/HUD/matrix**: `clamp_controls` keeps all controls inside
  safe-area + notch bounds and below the top HUD band on 5 phone sizes
  (320×568, 390×844, 430×932, 844×390, 932×430); `overlapping_controls`,
  `touch_matrix`, validation errors/warnings `TOUCH_*` including
  `TOUCH_KEYBOARD_ONLY`; `TouchInputState` multi-touch release/cancel/
  interrupt/resume model + haptic counter.
- **Command Bus/API/UI**: `setTouchConfig` command with exact inverse;
  `GET /api/projects/:id/touch` and `POST /api/projects/:id/touch/preview`;
  Touch panel («لمسی» / Touch) with preset cards, orientation/phone matrix,
  draggable phone-frame preview clamped to safe area/HUD, per-control editor,
  haptics/left-handed/swipe/tap/pause controls, coverage + keyboard-only
  warnings and Apply (Undo-able).
- **Godot runtime**: `scripts/touch_runtime.gd` autoload `TouchRuntime` +
  `mapping.json.touch`, builds CanvasLayer controls, handles multi-touch
  press/drag/release, joystick deadzone, swipe look, haptics
  (`Input.vibrate_handheld`), clears inputs on release/cancel and pauses/
  resumes on application focus/interruption; `--touch-test=1` headless
  selftest; `--touch-demo=1` forced overlay for desktop/CI Play capture.

## Evidence files

- `ui-flow.log`, `console.log`: slice project actions jump + move_* +
  restart + run; panel fa RTL loaded 5 controls / 5 matrix rows / 4 presets;
  twin-stick preview controls move_joystick/look_pad/btn_jump/btn_restart/
  btn_run with 0 unsafe matrix rows and no layout issues; dragged joystick;
  left-handed mirror; tap-to-move `tap_zone/swipe_zone/btn_*`; applied
  joystick_buttons hash `d46760e26b34→c08f09861140`; hiding jump showed
  «عمل «jump» فقط با کیبورد/دسته‌ست…» `TOUCH_KEYBOARD_ONLY` warning; console
  errors 0.
- `phone-playtest.log`: API Undo restored hash; preview matrix for all 4
  presets: safe=true, hudOverlap=false, minSize=56 px, 5 cases,
  uncovered=0; Godot headless `--touch-test=1` exit 0 errors=false ready/map/
  multi/release/interrupt/safe/done all true; Godot Play phone viewports:
  portrait fa 390×844, landscape fa 844×390, portrait en 390×844, landscape
  en 844×390 — 6 frames each, actual PNG dimensions match, exit 0, zero
  errors, `TRIADIA_TOUCH_READY` present.
- `godot-touch-selftest.log`, `godot-import.log`,
  `godot-phone-{portrait,landscape}-{fa,en}.log`: raw logs and markers.
- `screenshots/stage-36-*.png` (13 files): `panel-{fa,en}`,
  `twin-stick-{fa,en}`, `left-handed-fa`, `tap-to-move-{fa,en}`,
  `keyboard-only-warning-{fa,en}`, `phone-{portrait,landscape}-{fa,en}`
  (copied in evidence).
- `tests.log`: `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green 121 ok result lines 0 failed: IR `touch_tests`
  preset coverage/matrix safe/no overlap/left-hand mirror/keyboard-only
  warning, touch state release/cancel/interrupt/haptics, proptest random
  layouts clamp safe + random action sets covered + stuck-input fuzz; Command
  Bus `stage36_tests` setTouchConfig undo/redo/save-load + proptest undo
  exact; Codegen `stage36_tests` deterministic mapping/runtime script +
  headless Godot touch test markers; App-shell `stage36_tests` HTTP
  GET/preview/presets/matrix/keyboard-only warning/Command Bus apply/Undo;
  all prior suites green.
- `ui-check.log` 0 errors (138 warnings), `ui-test.log` 26/26,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK.

## Playtest note (specs)

- Host: moz1 Linux x86_64 container, no physical touchscreen and no Android
  emulator/device installed. Godot Play was run under `xvfb-run` with
  OpenGL3 (`llvmpipe`/software) at phone viewports 390×844 and 844×390
  (landscape 844×390: controls remain below HUD band, min 56 px); headless
  selftest covers multi-touch, release, cancellation, interruption pause/
  resume and safe area. Phone Play captures used copies of the generated
  project with viewport width/height set to the phone size in `project.godot`
  (the default generated viewport is 1280×720); real Android orientation/
  APK on device/emulator belongs to stage 38 and CI Android export jobs.

## Known gaps

- No physical device/emulator available on moz1; physical multi-touch,
  haptics motor and call/notification interruption are verified by the
  Godot headless selftest and the deterministic input-state model, not by
  real hardware.
- The Godot touch overlay is a CanvasLayer drawn by a autoload script with
  primitive Button/Panel controls (no custom icons/assets); joystick drag is
  threshold-based directional actions rather than analog axes.
- Three.js preview emulation is the Touch panel phone-frame overlay sharing
  the same normalised layout/labels; the main 3D viewport does not render a
  live touch overlay.
- Phone Play captures edit viewport size in a capture-only copy of
  `project.godot`; the exported project still uses the default 720p window
  until stage 38 Android orientation/display settings.
