# TOUCH.md — mobile touch controls (stage 36)

Stage 36 adds a unified, configurable touch layer stored in the single IR
(`Project.touch`, skip-default so older projects stay byte-identical) and
shared by the editor layout preview and the generated Godot runtime.

## IR: `ir::touch`

- **Presets**: `twin_stick`, `joystick_buttons`, `tap_to_move`, `swipe_camera`
  (`touch_presets()` has fa/en names/descriptions). `build_touch_preset(project,
  preset, orientation, left_handed)` builds controls in Rust, covers every
  action in `gameplay_actions(project)` (input map keys + combat/fps/racing/
  platformer/adventure/card actions) and adds buttons for any extra action up
  to `TOUCH_MAX_CONTROLS = 16`.
- **Controls**: `TouchControl { id, kind (joystick|look_pad|button|tap_zone|
  swipe_zone), actions (same names as keyboard/gamepad input map),
  labelFa/En, x/y normalised 0..1, size 48..180 px, opacity, haptic, visible }`.
  `TouchConfig` adds preset, orientation auto/portrait/landscape, left-handed
  mirror, safe margin 0..80 px, control scale 0.7..1.6, opacity 0.2..1,
  haptics, swipe camera/sensitivity/deadzone, tap-to-move and
  pause-on-interruption.
- **Safe area, notch and HUD**: `effective_safe_inset` adds notch reserve
  (24 px portrait / 28 px landscape) to the safe margin; `hud_band_px` defines
  the top HUD keep-out band (13% portrait / 14% landscape);
  `clamp_controls` shrinks oversized controls if needed and keeps every
  visible control inside safe bounds and below the HUD; `control_inside_safe`,
  `overlapping_controls`, `touch_matrix` cover the 5-phone matrix: small
  portrait 320×568, phone portrait 390×844, large portrait 430×932, phone
  landscape 844×390, large landscape 932×430.
- **Validation**: `validate_touch` errors for unknown preset/orientation,
  out-of-range params/control size/position/opacity, duplicate ids, empty
  actions, cap exceeded; warnings `TOUCH_SAFE_AREA` (safe area/HUD),
  `TOUCH_TINY` (<48 px), `TOUCH_OVERLAP` (crowding) and `TOUCH_KEYBOARD_ONLY`
  for every gameplay action with no touch control (UI guidance too).
- **Input state**: `TouchInputState` models multi-touch pointer→control/actions,
  release, control cancel, clear-all, interrupt (clears + pauses) and resume
  (never resurrects input); `haptic_events` counts opt-in vibration presses.
- **Commands**: `setTouchConfig { touch }` on the Command Bus with exact
  inverse; UI previews use read-only endpoints `/api/projects/:id/touch`
  (presets, actions, guidance, matrix, issues) and `POST
  /api/projects/:id/touch/preview` (Rust-built preset/config validation).

## UI: Touch panel («لمسی» / Touch)

Preset cards (fa/en), orientation, phone-size selector, safe margin, control
scale, opacity, camera sensitivity/deadzone, left-handed mirror, haptics,
swipe/tap/pause toggles, a phone-frame live preview with draggable controls
(clamped to safe area and below the HUD band), safe-area/HUD overlays,
per-control size/opacity/fa/en labels/haptic/visible editor, 5-phone matrix
table with safe/HUD/min-size verdicts, coverage count, keyboard-only action
guidance and warnings; Apply layout goes through `setTouchConfig` (Undo).
The phone-frame overlay emulates the Three.js preview layout with the same
normalised coordinates and labels as the Godot runtime.

## Godot runtime

Codegen emits `scripts/touch_runtime.gd` autoload `TouchRuntime` when touch is
active and writes `mapping.json.touch` (config, controls, required/covered/
uncovered actions, matrix). The script builds a CanvasLayer overlay with
Buttons/Panels styled per kind, positions via the same safe-area/HUD math,
handles `InputEventScreenTouch/Drag` multi-touch with pointer maps, joystick
axis thresholds from `deadzone`, look/swipe zone updates, haptics via
`Input.vibrate_handheld`, and `_clear_all/_recompute_actions` so release,
cancel and focus/notification interruption never leave actions stuck.
`_notification` pauses the tree on APPLICATION_PAUSED/FOCUS_OUT and resumes
on focus in with cleared input. `--touch-demo=1` forces the overlay visible on
desktop/CI for phone-sized screenshots; `--touch-test=1` headlessly verifies
input map, multi-touch release, interrupt/resume idle, safe-area layout,
haptic enable and prints `TRIADIA_TOUCH_READY`/`TRIADIA_TOUCH_TEST_*`/
`TRIADIA_TOUCH_TEST_DONE`.
