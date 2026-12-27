# Stage 13 evidence — lighting, sky, day/night

Real artifact: Rust `app-shell` at `127.0.0.1:43117`, slice project weak
preset, Svelte UI headless Chromium (SwiftShader), pinned Godot 4.8-stable
under Xvfb OpenGL3.

## What shipped

- Environment IR additive fields (skip-default so legacy fixtures stay
  byte-identical): timeOfDay, exposure, tonemap, glow enable/strength,
  clouds/stars stubs, fogHeight/fogVolumetric, lightmapMode (voxelgi/
  lightmapgi), probes[] and dayNight cycle; LightExt component (cookie/gobo
  slot stub, light layer 1..5 → light_cull_mask, shadow quality, bake mode).
- Shared sun math `ir::lighting::sun_angles/energy_scale/ambient_scale`;
  generated `sky_cycle.gd` uses identical formulas (headless Godot matches
  Rust at 0/6.5/12/18/22 h within 0.01; live directional rotation/energy/
  ambient match expected and night weak ambient >= 0.3).
- Mood presets clear_day/sunset/night/horror/underwater defined once in Rust,
  served at `/api/lighting/moods`; night readable on weak (ambient peak 0.9 ×
  0.55, moon energy 0.85 × 0.28).
- Commands applyMoodPreset, setTimeOfDay, setDayNight, add/removeLightProbe
  with exact preview/Diff/Undo; agent tools lighting_mood_preset,
  lighting_place_light, lighting_tune_exposure, lighting_interior_kit.
- Godot codegen extended WorldEnvironment (tonemap mapping/exposure/glow/fog
  height/volumetric/VoxelGI/LightmapGI), sky_cycle.gd day/night cycle with
  cloud slabs + 120-star MultiMesh, dawn/dusk signals + TRIADIA_EVENT prints
  driven by `day_night_hook` behavior cards, probes as Marker3D bake anchors,
  LightExt light_cull_mask, weak preset disables real-time shadows and emits
  BlobShadow under characters; legacy scenes keep byte-identical output.
- Validation: LIGHTING_RANGE, LIGHT_PROBE_INVALID, LIGHT_EXT_RANGE,
  DAY_NIGHT_HOOK_EVENT, OVER_BUDGET_SHADOW_LIGHTS (weak 0 / balanced 2 /
  ultra 4 shadow-casting lights budget); Three.js preview exposure/tonemap/
  sun math parity documented in PREVIEW-PARITY.md.
- Lighting rail panel fa/en: mood swatches from real env colours, time-of-day
  slider, exposure/tonemap/glow/ambient, fog controls, cloud/star toggles,
  day/night cycle form + dawn/dusk hook cards, shadow budget/warnings,
  probes/lightmap mode + bake guidance, interior light kit, selected light
  cookie/layer/shadow/bake fields.
- Docs: `docs/LIGHTING.md`, PREVIEW-PARITY stage 13 notes.

## Real artifact results

- UI flow (`ui-flow.log`): weak slice baseline; UI sunset mood applied;
  exact UI undo; time slider to 22:00 updated sun direction; probe added;
  interior light kit added (warm omni + probe + glow); dawn/dusk behavior
  cards; day/night cycle enabled; editor screenshots dawn/noon/sunset/night
  fa + night en; console errors none.
- Agent path (`agent-path.log`): mood preview Diff fa/en («محیط صحنه عوض
  می‌شه» / `Scene environment changes`), agent commit tool
  lighting_mood_preset cost 10, undo exact; agent place light+probe tool
  lighting_place_light cost 10, second undo exact; audit modal shows agent
  lighting entries (`lighting-agent-audit-fa/en.png`).
- Godot Play (`lighting-play-{dawn,noon,sunset,night}-fa.png`,
  `lighting-play-night-en.png`, logs): all exit 0 zero errors; weak night is
  readable with warm interior light and blob shadow under player; bilingual
  HUD.
- Tests (`tests.log`): workspace green with TRIADIA_REQUIRE_GODOT=1 — IR
  lighting 4 (moods bounds/night readability, deterministic sun math,
  legacy trigger + validation warnings, canonical round-trip preserving
  legacy hash), Command Bus stage13 3 (every inverse exact hash, bilingual
  errors, proptest undo/redo), codegen stage13 2 (deterministic extended
  mapping, headless Godot sun math/live energy parity + weak blob shadow),
  app-shell stage13 1 (moods/sun endpoints, HTTP mood preview/commit, agent
  light+probe audit, undo exact, tool catalogue); all earlier suites green;
  UI check 0 errors, 22/22 vitest, build OK.
- Performance (`performance.log`): mood/command/codegen/Play timings on
  moz1 software GL; `tests.log` proptest timing.
- Licence (`licence.log`): 120 crates / 96 npm, pins verified.

## Screenshots (fa/en)

`lighting-panel-fa/en`, `lighting-sunset-fa/en`,
`lighting-controls-fa/en`, `lighting-editor-{dawn,noon,sunset,night}-fa`,
`lighting-editor-night-en`, `lighting-play-{dawn,noon,sunset,night}-fa`,
`lighting-play-night-en`, `lighting-agent-audit-fa/en`; copies in
`screenshots/stage-13-*.png`.

## Known gaps

- Three.js preview approximates bloom/clouds/stars/volumetric fog and does not
  render cloud slabs/star MultiMesh; Godot Play renders the stubs. Documented
  in LIGHTING.md/PREVIEW-PARITY.md.
- Cookie/gobo is an IR/UI stub validated against assets; Godot projector
  binding is documented as stub.
- LightmapGI/VoxelGI probes are emitted as bake anchor nodes/metadata; actual
  baking happens in the Godot editor as documented.

Next stage: 14.
