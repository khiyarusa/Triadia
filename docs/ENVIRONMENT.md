# ENVIRONMENT.md — water, weather and day-night (stage 45)

## Single source of truth

Live environments live in the existing single IR and are shared by Three.js
preview, Godot Play and export:

- `Project.environmentDynamics` (`ir::environment::EnvironmentDynamics`,
  skip-default): water surface (`water`) and weather schedule + lightning
  (`schedule`).
- `Project.vfx.weather` (stage 26) keeps the current weather state (kind
  clear/rain/snow/fog, density, wind, fog density, splash collision, gameplay
  hooks, optional audio asset).
- Scene `Environment` keeps `timeOfDay`, sky colours and `dayNight`
  (`DayNightCycle`), now extended with moon light, automatic lamp switch-on
  and day/night/dusk sky colours.

## Water

`WaterConfig`: enabled, preset (`plane` / `lake` / `ocean`), level, size
(1..400 m), position, wave height (0..2), wave speed (0..8), reflection
(`none` / `probe` / `screen`), refraction, shore foam, buoyancy flag, shallow/
deep/foam colours. Validation emits translated `ENV_WATER_*` errors.

Rust `compile_water_shader` compiles one Godot spatial shader
(`shaders/water.gdshader`): vertex sine/cosine waves, depth-tinted albedo,
roughness/metalness, optional screen-texture refraction and fresnel reflection,
shore foam edge, translucent alpha. On the weak preset reflections/refraction
fall back to simple transparency/colour and no `hint_screen_texture` is used,
with an explicit fa/en warning. Codegen `environment_runtime.gd` spawns the
`WaterSurface` MeshInstance3D and exposes `water_height_at` and
`buoyancy_probe` (submerged depth, buoyancy flag); nodes in group `buoyant`
float at the water surface. The Three.js preview draws the same plane size/
level/colour/opacity with animated bobbing.

## Weather and schedules

`WeatherSchedule` holds up to 12 ordered `WeatherPhase` entries (`id`,
`atSecs`, kind clear/rain/snow/fog, density, fog density, wind, duration),
looped flag, lightning flag and interval (1..60 s). Validation `ENV_SCHEDULE_*`
and `ENV_LIGHTNING_*` errors/warnings are translated fa/en. Worst-case
particles use `schedule_weather_particles`, clamped to the stage-26
`vfx_budget(preset).max_weather_particles` (weak 180, balanced 500, ultra
1400).

Godot `environment_runtime.gd` builds rain/snow GPUParticles3D once, switches
emitting/amount per schedule phase, adjusts scene fog on fog/rain phases,
drives a reduced-intensity lightning flash light (accessibility-safe cap) and
creates procedural rain/wind `AudioStreamWAV` noise loops in-engine — no
downloaded audio asset, so licence is procedural and no hash record is needed.
Gameplay hooks (wet ground, reduced traction, rain splash, visibility fog,
audio rain) stay in `vfx.weather.gameplayHooks` and are validated by stage 26.
The Three.js preview approximates weather with capped rain/snow points and fog.

## Day-night cycle

`DayNightCycle` adds `moon_enabled`, `auto_lamps`, `sky_top_day`,
`sky_top_night`, `sky_horizon_dusk`. `scripts/sky_cycle.gd` keeps the existing
sun math/signals and also:

- adds a dim blue moon DirectionalLight3D opposite the sun at night;
- stores every OmniLight3D/SpotLight3D base energy and scales it down by day
  and up at night when `auto_lamps` is on;
- interpolates the sky material top/horizon colours between day, night and
  dawn/dusk.

Runtime state (`elapsed`, phase index, weather, lightning timer, flash) offers
`get_state`/`set_state` for save round-trips; the IR project save/load round
trip is identity (tested).

## Cost meter and budgets

`environment_cost` scores water waves/reflection/refraction/foam, schedule
phases, weather particles and lightning against preset budgets weak 5,
balanced 9, ultra 14. Levels low/medium/high; over-budget emits
`ENVIRONMENT_OVER_BUDGET` with a specific fa/en message; weak fallback emits
`ENVIRONMENT_COMPAT_FALLBACK`. The UI cost card shows score/budget/level,
particle count, effective reflection and warning fa/en, and export codegen
warnings carry the same text.

## Presets, commands, HTTP and agent tools

Five ready scenes (`environment_presets`): `lake_noon`, `ocean_sunset`,
`rain_storm`, `snow_day`, `fog_morning` with fa/en names/descriptions.

Command `setEnvironmentConfig` is a broad validating Command Bus command with
exact inverse, fa/en Diff lines, confirmation and Undo. Existing commands
`setVfxConfig`, `setTimeOfDay`, `setDayNight` handle weather state and time.

HTTP: `GET /api/projects/{id}/environment` (config, weather, day-night,
presets, limits, cost, issues, sentences, audio notes); `POST .../environment/
preview` and `POST .../environment/apply` accept `environmentConfig`,
`weather`, `timeOfDay`, `dayNight`, with confirmation, Diff preview and
translated 422 errors; apply saves and audits the batch. Agent calls are gated
to edit tier (12 tokens) and unconfirmed requests return 409 with the Diff
preview.

Agent tools: `set_weather`, `set_time`, `add_water` (edit tier, Broad
confirmation, `setEnvironmentConfig`/`setVfxConfig`/`setTimeOfDay`/
`setDayNight`, pair with the screenshot loop). See
`docs/14-agent-tool-catalogue.md`.

## UI

`EnvironmentPanel.svelte` (fa RTL / en LTR, all copy in `i18n` under `env.*`):
quick scenes, live cost card with warning, water controls, weather controls +
phase list/add/remove, day-night hour/cycle/moon/auto-lamp controls, Preview/
Apply/Undo, Diff, fa/en sentence summaries and checks. The rail tab is
"Environment" / «محیط».

## Tests and known gaps

Tests: `ir/tests/environment_tests.rs` (presets, validation, weak fallback,
cost, save/load identity, random schedule particle budget proptest),
`command-bus/tests/stage45_tests.rs` (preview/Diff/Undo/Redo/invalid,
undo-all proptest), `codegen/tests/stage45_tests.rs` (determinism, shader,
mapping, scene props, weak fallback, real headless Godot fa/en selftest),
`app-shell/tests/stage45_tests.rs` (HTTP report/preview/422/apply/undo/weak
fallback/agent 409+audit).

Known gaps: Three.js preview approximates water waves with a flat animated
plane and weather with points (not full shader/raster parity); screen-space
reflections/refraction are simplified on weak; lightning is a light flash, not
a sky bolt mesh; procedural audio loops are mono noise beds, not recorded
rain/wind samples; buoyancy is a vertical float probe hook, not full fluid
simulation.
