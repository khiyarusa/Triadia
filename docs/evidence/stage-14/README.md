# Stage 14 evidence — graphics presets: weak / balanced / ultra + hidden advanced

Real artifact: Rust `app-shell` at `127.0.0.1:43118` (data dir
`/tmp/opencode/triadia-s14`), slice project, Svelte UI headless Chromium
(SwiftShader), pinned Godot 4.8-stable under Xvfb OpenGL3 (llvmpipe software
floor: host has 2 vCPU / ~1.9 GB RAM and no GPU), plus a real Godot 4.8 Linux
export captured with `--write-movie`.

## What shipped

- Preset data in `crates/ir/src/graphics.rs`: `PresetProfile`, full
  `GraphicsPresetDef`, `effective_graphics`/`effective_budget`, advanced
  overrides in `Settings.advanced` (new fields skip-default so legacy
  canonical hashes stay identical), device probe + `suggest_preset` rules,
  scene budget audit and concrete Command Bus fixes.
- Commands `setPreset` (syncs advanced defaults), `setPresetKeepAdvanced`,
  `setAdvancedGraphics`, `resetAdvancedGraphics` with exact inverses, preview
  Diff (fa/en), Undo/Redo and agent Broad confirmation for global graphics
  changes.
- Validation: `ADVANCED_GRAPHICS_RANGE`, `ADVANCED_OVER_PRESET_BUDGET`,
  `OVER_BUDGET_DRAW_CALLS`, `OVER_BUDGET_TEXTURES` plus existing light /
  shadow / triangle / particle / terrain / material texture budgets; specific
  numbers in fa/en.
- Server routes: `GET /api/graphics/presets`, `GET /api/graphics/detect`,
  `GET /api/projects/:id/graphics`, `POST /api/projects/:id/graphics/audit`,
  `POST /api/projects/:id/graphics/optimize`,
  `POST /api/projects/:id/graphics/optimize/apply` (agent unconfirmed 409
  with bilingual message + preview details; atomic save; undo exact).
- Agent tools: `graphics_set_preset`, `graphics_tune_advanced`,
  `graphics_optimize_budget`, `graphics_detect_device` (fa/en names, costs,
  Broad/None confirmation classes).
- Godot codegen: `project.godot` renderer method, render scale, MSAA/FXAA,
  directional shadow atlas size/soft-shadow quality/max distance,
  anisotropic level, max_fps, physics tick; generated bilingual
  `scripts/settings_menu.gd` autoload (Esc) with quality selector, dynamic
  resolution, fullscreen, audio sliders, live runtime apply, restart-required
  note and dynamic-resolution loop; deterministic output; golden fixtures
  updated.
- Graphics rail panel fa/en: preset cards with summaries, on-device
  suggestion banner with reason + apply/keep, budget bars and live warnings,
  optimization proposal preview Diff + apply (Undo in top bar), hidden
  advanced panel with every knob, Custom badge, reset-to-preset, keep-or-reset
  dialog on preset switch, in-game menu and Android battery notes.
- Docs: `docs/GRAPHICS.md`.

## Real artifact results

- UI flow (`ui-flow.log`): real device detected as 2 cores / 1911 MB / no GPU
  → weak suggestion; suggestion applied; scene IR identical; editor weak /
  balanced / ultra captures fa + ultra en; advanced renderScale edited to 0.7
  (custom badge true, scene IR identical); modal keep-or-reset switched
  balanced keeping 0.7; reset restored balanced defaults; stress scene (4
  extra shadow lights + 251 particles) showed OVER_BUDGET_LIGHTS,
  OVER_BUDGET_SHADOW_LIGHTS, OVER_BUDGET_PARTICLES; optimization preview Diff
  shown; applied hid extra light, capped shadows, reduced particles to 250;
  UI undo restored exact pre-optimization hash; console errors none, expected
  409 = 0.
- Agent path (`agent-path.log`): preset preview Diff fa/en; unconfirmed agent
  `graphics_set_preset` 409 bilingual hash unchanged; confirmed actor agent
  cost 8; undo exact; `/graphics/optimize` audit 3 codes + 7 fixes + preview
  Diff; unconfirmed `graphics_optimize_budget` 409 with fixCount=7 and
  bilingual message; confirmed actor agent cost 14 applied 7 fixes; post
  audit issues=0; undo exact; audit log contains both agent tools.
- Godot Play (`fps.log`, `godot-play-*-fa.log`, `graphics-play-*-fa.png`):
  same slice scene weak/balanced/ultra exit 0 zero errors; real software-GL
  fps 12.5 (dynamic render scale 0.85→0.55) / 5.1 / 4.0 at 1280×720, draw
  calls 21, memory ~60.7 MB — honest GPU-less floor, directional scaling
  proven, 30 FPS on physical weak hardware not verifiable here.
- Settings menu (`godot-settings-*.log`, `graphics-settings-play-fa/en.png`):
  real generated game fa (weak, dynamic resolution logs scale 0.80→0.55) and
  en (live `--settings-switch-to=balanced` logs
  `TRIADIA_SETTINGS:preset=balanced:scale=1.0:target=60:shadow=2048:msaa=fxaa`
  + `TRIADIA_SETTINGS_RESTART_REQUIRED:true`).
- Exported Linux build (`export-linux.log`, `export-settings-*.log`,
  `graphics-settings-export-fa/en.png`): Godot CLI export of generated
  project 75,973,992 bytes, captured via real `--write-movie` PNG frames; fa
  shows weak settings + dynamic resolution; en shows live weak→balanced
  switch; exit 0, zero errors.
- `presets.json`: real `/api/graphics/presets` snapshot including device,
  suggestion and three profiles.

## Screenshots (fa/en)

`graphics-panel-fa/en`, `graphics-weak-applied-fa`,
`graphics-editor-{weak,balanced,ultra}-fa`, `graphics-editor-ultra-en`,
`graphics-advanced-fa/en`, `graphics-custom-fa`, `graphics-switch-custom-fa`,
`graphics-reset-fa`, `graphics-budget-over-fa/en`,
`graphics-optimize-preview-fa`, `graphics-optimized-fa`,
`graphics-play-{weak,balanced,ultra}-fa`,
`graphics-settings-play-fa/en`, `graphics-settings-export-fa/en`,
`graphics-agent-audit-fa/en`; copies in `screenshots/stage-14-*.png`.

## Known gaps

- Weak 30 FPS target could not be hardware-verified on this GPU-less host;
  real software-GL measurement is 12.5 FPS with dynamic resolution active
  (0.85→0.55). Tracked for physical low-end hardware testing (stage 55).
- Renderer backend switch in Play requires restart (documented in menu note
  and `docs/GRAPHICS.md`); render scale, AA, shadow atlas, physics and audio
  switch live.
- Texture compression/decimation of individual asset files is guidance to the
  existing Materials downscale action, not an automatic IR command; scene
  optimization fixes cover lights, shadow casters, particles and terrain.
- Linux export in evidence used pinned Godot CLI to produce a real exported
  build; product PC export UI remains stage 39.
