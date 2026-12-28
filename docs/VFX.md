# Particles and VFX (stage 26)

Stage 26 adds budgeted juice on top of the shared IR: emitter parameters map
deterministically to Godot `GPUParticles3D` / `CPUParticles3D`, ten presets,
trails/ribbons, decal stub, weather tied to environment and gameplay hooks,
and accessibility flash caps.

## IR (`Project.vfx`, skip-default when empty)

- `VfxEmitter`: preset, optional attached node id, position, emitter shape
  (`point`/`sphere`/`box`/`cone`/`ring`) with shape size/radius, amount
  (1–2000), lifetime (0.05–20 s), rate, velocity, spread (0–180°), gravity,
  start/end colours, simple size curve (`start`, `end`, easing
  linear/ease_in/ease_out/ease_in_out), alpha start/end, size start,
  emissive/additive flags, sub-emitter stub flag, collision flag + cost label,
  `gpu`/`cpu` mode, deterministic seed, trail link, decal stub, flash
  intensity (0–1), enabled/one-shot. No graph editor: beginners edit start/end
  and easing presets.
- `VfxTrail`: width start/end, lifetime, colours, ribbon flag, optional node.
- `VfxDecal`: optional project-asset texture (source/licence required; unknown
  ids rejected), size, lifetime, max count, stub flag. Rendering is a stub
  marker/decal placeholder in Play; no fake texture is invented.
- `WeatherConfig`: enabled, kind clear/rain/snow/fog, density 0–1, wind, fog
  density 0–0.2, splash collision, gameplay hooks (`wet_ground`, `rain_splash`,
  `reduced_traction`, `cold_damage`, `visibility_fog`, `audio_rain`) and
  optional project audio asset. Weather is tied to environment fog and emits/
  reads hooks; runtime spawns a weather particle volume and marks combined
  day/night state.
- `VfxAccessibility`: flashing enabled toggle, flash intensity cap 0–1,
  reduce-motion flag, keep-gameplay-visible flag (must be true when emitters
  exist).

## Godot parameter mapping (`docs/VFX.md` table in `/api/vfx/library`)

| IR field | Godot mapping |
|---|---|
| amount/lifetime/oneShot/seed | `GPUParticles3D.amount/lifetime/one_shot/explosiveness/preprocess`; `CPUParticles3D` equivalents |
| shape/shapeSize/radius | `ParticleProcessMaterial.emission_shape` (`POINT/SPHERE/BOX/DIRECTED_POINTS/RING`), `emission_box_extents`, `emission_sphere_radius`, `emission_ring_*` |
| velocity/spreadDeg/gravity | `ParticleProcessMaterial.direction`, `spread`, `gravity`, `initial_velocity_min/max` |
| sizeCurve/alpha | `scale_min/max` from start/end curve; colour alpha ramp |
| colorStart/colorEnd | `ParticleProcessMaterial.color` + `GradientTexture1D` `color_ramp` |
| emissive/additive | `StandardMaterial3D` unshaded, billboard where needed, `BLEND_MODE_ADD` for additive, vertex colour as albedo |
| collision | `GPUParticles3D.collision_base_size` + `GPUParticlesCollisionBox3D` child; cost label `2` tracked in budget |
| mode | `GPUParticles3D` for `gpu`, `CPUParticles3D` for `cpu` (snow/dust use CPU) |
| trail/decal | ribbon mesh strip for trails; decal stub marker/placeholder only |

The editor panel's preset thumbnails are live CSS animations (not videos) and
are labelled as approximations; Godot Play/export is the truth.

## Presets (10)

fire, smoke, sparks, magic, rain, snow, dust, explosion, heal, confetti — each
with bilingual names, default amount/lifetime/rate/shape/mode/colours/flash,
additive/collision flags and collision cost where applicable. Requested default
amounts total 640 particles for the board; weather rain at density 0.7 requests
210. `/api/vfx/library` returns the full preset catalogue, budgets, shapes,
easings, weather kinds/hooks and mapping table.

## Budgets and capping

| Preset | Max particles | Max emitters | Max trails | Max weather particles | Max collision emitters | Max additive layers |
|---|---|---|---|---|---|---|
| weak | 260 | 10 | 4 | 180 | 1 | 2 |
| balanced | 900 | 18 | 8 | 500 | 2 | 4 |
| ultra | 3000 | 32 | 16 | 1400 | 4 | 16 |

`enforce_vfx_budget` deterministically disables extra emitters, scales enabled
emitter counts proportionally into the particle budget then trims the
remainder, clamps collision emitters and additive/overdraw layers, truncates
trails and caps weather particles (`min(round(density×300), weather cap)`).
The generated runtime receives the capped copy; stats expose requested vs
capped counts and applied caps. Weak board: requested 640 (plus UI edits), capped
252–256/260, weather 180/180; ultra: capped 640/3000, weather 210/1400.
Validation emits fa/en warnings `VFX_OVER_BUDGET` and `VFX_OVERDRAW`, plus
`VFX_COLLISION_COST` for collision particles on weak, and errors for invalid
ranges/colours/shapes/nodes/weather/hooks/decal licences/occlusion.

## Accessibility

`effective_flash` returns `min(flashIntensity, cap)` (times 0.5 if reduce
motion), or 0 when flashing is disabled. Runtime creates per-emitter
`OmniLight3D` pulses at `applied × 2` energy and never exceeds the cap
(`TRIADIA_VFX_TEST_FLASH:enabled=true:cap=...:applied=...:ok=true`). Disabling
flashing turns all pulses off without hiding gameplay; validation forbids
`keepGameplayVisible=false` when emitters exist (`VFX_OCCLUSION`).

## Template: VFX board (`applyVfxTemplate { variant:"board", seed }`)

One Command Bus transaction builds a real showcase scene: stage ground,
backdrop, night moon light, ten pedestals each hosting one preset, plus VFX
config with trail, decal stub, rainy weather (density 0.7, fog 0.03, splash
collision, gameplay hooks) and night environment (time 21:00, fog, stars, mild
glow). Undo restores exact prior hash; redo reapplies; `setVfxConfig` exact
snapshot inverse; `updateVfxTemplate` preserves edits.

## API, agent tools and UI

- `GET /api/vfx/library`, `GET /api/projects/:id/vfx`,
  `POST /api/projects/:id/vfx/budget-check`.
- Agent tools: `vfx_apply_board` (16, Broad), `vfx_apply_preset` (10, Broad),
  `vfx_tune_curves` (8, Broad), `vfx_place_weather` (8, Broad),
  `vfx_budget_check` (4, read-only, None).
- Editor panel **VFX / جلوه‌ها** fa/en RTL: template create/update, budget
  check with requested/capped/caps, live preset preview grid with add/select,
  emitter editor (amount/lifetime/shape/mode/easing/curve/flash/colours/
  additive/collision/sub-emitter), trails/decal max, weather kind/density/
  wind/fog/splash/hooks/night button, accessibility toggles/cap, validation
  list.

## Generated runtime and tests

`scripts/vfx_runtime.gd` (autoload `VfxRuntime`) builds the particle nodes,
weather volume, trails, decal stub, flash-clamped lights and overview camera
from IR; `--vfx-test=1` verifies counts vs budget, all 10 presets compiled,
collision node/cost, weather+night combined with hooks, trails/decals stub,
flash cap and done. `--vfx-demo=1` drives real Play captures (weak and ultra).

## Known gaps (honest)

- Decals are a stub marker/placeholder; no decal texture is generated or
  downloaded, and rendering decals needs a licensed project texture.
- Sub-emitters are a documented stub flag; real child sub-emitter spawning is
  not implemented yet.
- Trails are simplified ribbon mesh strips, not history-sampled trails; weapon/
  vehicle trail attachment uses node positions when provided.
- Weather audio is an asset hook only (no built-in sound); weather gameplay
  hooks are metadata + splash collision, not full gameplay effect simulation
  (stage 45 water/weather deepens this).
- Flash pulses are static/simple lights rather than animated strobing curves;
  the cap is still enforced exactly.
