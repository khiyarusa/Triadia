# ACCESSIBILITY.md — accessibility (stage 48)

## Scope and IR (`Project.accessibility`, skip-default)

`ir::accessibility::AccessibilityConfig` is the single source of truth for
maker and game accessibility options:

- Maker UI: `uiScale` 0.8..1.6, `highContrast`, `focusRing`, `minFontPx`
  11..32, `uiBackground`, `uiText`, `uiAccent` (hex colours, WCAG contrast).
- Exported game: `subtitles`, `subtitleSize` small/medium/large,
  `subtitleBackground` 0..1, `speakerNames`, `colorFilter` off/deuteranopia/
  protanopia/tritanopia, `reduceMotion`, `flashRateHz` <= 3 (photosensitivity
  guard), `flashIntensityCap` 0..1, `keyboardRemaps` per action,
  `touchAlternatives` per action, `subtitleCues` (id/kind/key/fa/en text).
- Integration with stage 47: profile `settings.reducedMotion`,
  `subtitles`, `colorFilter` and `keybinds` override/augment the project config
  through `effective_keybinds`, `effective_color_filter`,
  `effective_reduce_motion`; remaps are stored per profile and exported.
- Integration with stage 36 touch: `touchAlternatives` notes/options per action
  are authored next to remaps and reported in the checker.

Validation `validate_accessibility` emits translated `A11Y_*` errors/warnings:
scale/font/colour/subtitle/flash ranges, low contrast, duplicate remaps,
unbound actions (warning), missing subtitle cue text, subtitle coverage gaps.
Command Bus `SetAccessibilityConfig` is broad, validating, exact inverse,
fa/en Diff lines, confirmation and Undo.

## Checker and contrast math

`contrast_ratio(fg, bg)` implements WCAG relative luminance; normal text
minimum 4.5:1 (black/white = 21.0). `accessibility_checker` returns 7 rows with
status ok/warn/fail: contrast, text/subtitle size, flash protection, subtitle
coverage, remappable controls, UI scale and motion/colour filter. Seeded
violations (low contrast, 12 Hz flash, huge scale, bad filter, missing cues)
are flagged with specific fa/en messages; property tests verify the contrast
verdict always matches the computed ratio and the flash limiter caps random
effect parameters (`safe_flash_rate_hz` <= 3 Hz normally, <= 1 Hz with reduced
motion; `safe_flash_intensity` halves with reduced motion).

## Subtitles and cues

`subtitle_coverage` counts dialogue lines (stage 35 `adventure.dialogues`) with
fa+en text and configured audio/SFX cues; missing weather audio hooks
(e.g. `audio_rain`) are flagged. Default cues cover rain, wind, lightning,
win and jump. Exported runtime `show_dialogue(speakerFa, speakerEn, lineFa,
lineEn)` / `show_cue(key)` / `show_subtitle(text)` render a bottom subtitle
panel with Vazirmatn font, size small/medium/large (14/18/24 px), configurable
background opacity and optional speaker names; `--a11y-demo=1` cycles cues for
visual Play capture and `--a11y-test=1` runs the headless selftest.

## Colour filters, remaps, flash guard

Godot `accessibility_runtime.gd`: full-screen `ColorRect` `hint_screen_texture`
shader applying colour matrix rows for deuteranopia/protanopia/tritanopia
(`set_color_filter`); `_apply_remaps` rewrites `InputMap` actions from profile
keybinds/keyboardRemaps (adds missing actions, physical key mapping);
`flash_scale()`/`shake_scale()` + `flash_rate_cap()` enforce the flash guard;
EnvironmentRuntime lightning flash is multiplied by the active accessibility
`flash_scale`, and VFX flash intensity uses stage-26 caps. `mapping.json.
accessibility` records config/checker/contrast/flash cap/runtime file.

## Maker UI

`AccessibilityPanel.svelte` (fa RTL / en LTR, copy under `a11y.*`): presets
`standard`, `photosensitive`, `low_vision`, `colorblind_deutan`; maker UI
section with live scale (applies real `zoom` + `--a11y-zoom` so the canvas
reflows without horizontal overflow at 160%), high contrast CSS palette, focus
ring toggle, colours and min font; game options (subtitles, speaker names,
reduced motion, subtitle size/background, colour filter, flash rate/intensity);
remap + touch-alternative table for all 9 actions; subtitle cue editor;
live checker rows + contrast pill; Preview/Apply/Undo, Diff, issues and honest
limits note. Colour filter is applied live to the Three.js canvas via an SVG
`feColorMatrix` filter (`canvas.dataset.a11yFilter`). Keyboard focus has a
visible 2 px outline; the panel logs the last focused control. Rail tab
"Accessibility" / «دسترس‌پذیری».

API: `GET /api/projects/{id}/accessibility` (report/config/presets/actions/
keybinds/checker/coverage/contrast/limits); `POST .../accessibility/preview|
apply` (`accessibilityConfig`, 422 translated errors, confirmed apply saves +
audits); agent unconfirmed calls return 409 tool `set_accessibility` cost 8;
read-only agent tool `accessibility_check` (4 tokens) reports checker/issues/
coverage.

## Honest limits

Screen-reader support is best-effort in the maker UI (semantic buttons,
labels, aria attributes, focus order) and limited inside the exported 3D
scene: 3D gameplay itself is not described by a screen reader. Core maker
flows were exercised keyboard-only (18 Tab stops all visible with 2 px focus
outline) and at 160% UI scale with no horizontal overflow; 200% total zoom was
checked via the scale control (max 1.6 = 160%). Subtitles cover dialogue lines
and authored audio cues, not arbitrary world sounds. Colour filters are
simulation/assist matrices, not a substitute for per-asset palette design; they
do not reduce flash brightness by themselves (the flash guard handles that).
`prefers-reduced-motion` CSS also disables maker animations natively.

## Tests

`ir/tests/accessibility_tests.rs` (5: presets/contrast/checker/validation,
coverage/save-load/flash caps, random theme contrast proptest, flash limiter
proptest, remap fuzz no-unbound-without-warning), `command-bus/tests/
stage48_tests.rs` (2 incl undo-all proptest), `codegen/tests/stage48_tests.rs`
(2 incl real headless Godot fa/en selftest markers fontSize=24/ok=true),
`app-shell/tests/stage48_tests.rs` (HTTP report/preview/422/apply/undo/agent
gate/catalogue). Evidence: `docs/evidence/stage-48/` (keyboard walkthrough,
checker report, real UI + Godot Play + export screenshots/logs).
