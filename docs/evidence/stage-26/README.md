# Stage 26 evidence — particles and VFX

All artefacts were produced from the running editor/server (`app-shell` +
`ui/dist`), real Godot 4.8-stable headless/Play/export runs on moz1.

## What was built

- **IR**: skip-default `Project.vfx` (`VfxConfig`) with `VfxEmitter` (preset,
  optional node, position, shape point/sphere/box/cone/ring + size/radius,
  amount, lifetime, rate, velocity, spread, gravity, start/end colours, simple
  size curve start/end + easing linear/ease_in/ease_out/ease_in_out, alpha,
  size start, emissive/additive, sub-emitter stub, collision + cost label,
  gpu/cpu mode, seed, trail link, decal stub, flash intensity, enabled/
  one-shot), `VfxTrail` (width start/end, lifetime, colours, ribbon, node),
  `VfxDecal` (optional project-asset texture with licence check, size,
  lifetime, max count, stub), `WeatherConfig` (clear/rain/snow/fog, density,
  wind, fog density, splash collision, gameplay hooks, optional project audio)
  and `VfxAccessibility` (flashing toggle, intensity cap, reduce motion, keep
  gameplay visible). Canonicalization sorts emitters/trails/decals.
- **Presets/budgets**: 10 presets (`fire`, `smoke`, `sparks`, `magic`, `rain`,
  `snow`, `dust`, `explosion`, `heal`, `confetti`) with fa/en names and
  deterministic parameters; Godot mapping table for GPUParticles3D/
  CPUParticles3D; `enforce_vfx_budget` deterministically caps emitters,
  particles, collision emitters, additive/overdraw layers, trails and weather
  particles to weak 260/900/3000 budgets (and 10/18/32 emitters, 180/500/1400
  weather, 1/2/4 collision, 2/4/16 additive); `vfx_stats` reports requested vs
  capped with caps applied; `effective_flash` clamps flash to the accessibility
  cap (halves for reduce motion, zero when disabled).
- **Validation**: `VFX_TEMPLATE_VERSION`, `VFX_EMITTER`, `VFX_EMITTER_NODE`,
  `VFX_TRAIL`, `VFX_DECAL`, `VFX_DECAL_LICENCE`, `VFX_WEATHER`,
  `VFX_WEATHER_AUDIO`, `VFX_ACCESSIBILITY`, `VFX_OCCLUSION`, `VFX_FLASH_CAP`,
  `VFX_COLLISION_COST`, `VFX_OVER_BUDGET`, `VFX_OVERDRAW` (fa/en).
- **One-transaction VFX board**: `applyVfxTemplate { variant:"board", seed }`
  builds a real 13-node showcase scene (ground, backdrop, moon light, 10
  pedestals), 10 emitter configs, 1 ribbon trail, 1 decal stub, rainy weather
  (density 0.7, fog 0.03, splash collision, hooks) and night environment
  (21:00, fog, stars, glow). Undo restores exact prior hash; Redo reapplies;
  `setVfxConfig` snapshot inverse; `updateVfxTemplate` preserves edits.
- **Generated runtime**: `scripts/vfx_runtime.gd` autoload `VfxRuntime`
  creates real `GPUParticles3D` (8) and `CPUParticles3D` (2: snow/dust) with
  ParticleProcessMaterial/CPUParticles3D mapping, meshes, additive/alpha
  materials, colour ramps, collision boxes (`GPUParticlesCollisionBox3D` for
  sparks + weather splash), weather rain volume, ribbon trail mesh, decal stub
  marker, flash-clamped `OmniLight3D` pulses, overview camera and
  `--vfx-test=1` / `--vfx-demo=1`.
- **API/agent/UI**: `GET /api/vfx/library`, `GET /api/projects/:id/vfx`,
  `POST /api/projects/:id/vfx/budget-check`; agent tools `vfx_apply_board`
  (16, Broad), `vfx_apply_preset` (10, Broad), `vfx_tune_curves` (8, Broad),
  `vfx_place_weather` (8, Broad), `vfx_budget_check` (4, read-only); **VFX /
  جلوه‌ها** rail panel fa/en RTL with template, budget check, 10 live CSS
  preset previews (no videos), per-emitter/curve/flash editor, trails/decal
  max, weather kind/density/fog/wind/splash/hooks/night, accessibility toggles
  and VFX issue list.
- **Exports/CI**: `export_slice` adds `vfx-windows/android/linux`; CI
  export-slice builds VFX Windows + Android APK artifacts and windows-clean-run
  runs the exported Windows exe with `--vfx-test=1`.
- **Docs**: `docs/VFX.md`, agent catalogue stage 26 amendment.

## Evidence files

- `ui-flow.log` — real UI weak slice: library template v1, 10 presets, weak
  budget 260 / ultra 3000, 8 mapping rows; board create `nodes 16→13`, 10
  emitters/all 10 presets, 1 trail, 1 decal, rain 0.7, hour 21, fog true; UI
  Undo exact pre-template hash + Redo exact; budget check fa/en `256/260
  particles (requested 640), weather 180, 10 emitters, within=true; caps
  overdraw + particles 640>260`; 10 live CSS preview cards (no video), fire
  selected; emitter fire amount 80→95, sizeCurve end 1.5, easing ease_in_out,
  flash 0.5; weather density 0.8, fog 0.04, flash cap 0.25; flash toggle
  off→applied 0, on→applied 0.25; night hour 21; console errors none,
  expected 409/400=0.
- `vfx-library.json` — `/api/vfx/library` real response (10 presets, budgets,
  shapes/easings/modes/weather kinds+hooks, 8-row Godot mapping table).
- `agent-path.log` + `vfx-agent-audit-fa/en.png` — `setVfxConfig` preview
  fa/en Diff (version 1, 10 emitters, 658 particles, rain); unconfirmed agent
  409 `CONFIRMATION_REQUIRED` bilingual hash unchanged; confirmed
  actor=agent tool=`vfx_tune_curves` cost=8 amount 98 flashCap 0.2; Undo
  exact; `vfx_budget_check` read-only preset weak requested 655 capped 252 /
  max 260 weather 180 within true hash unchanged; audit visible.
- `godot-selftest-weak.log` / `godot-runtime.log` — real Godot 4.8 headless
  `--vfx-test=1 --language fa --skip-menu=1` (after UI edits cap 0.25): READY
  `template=vfx-board-v1:version=1:preset=weak:emitters=10:particles=252:
  weather=rain:weatherParticles=180:trails=1:decals=1:collision=2:locale=fa:
  rtl=true`; BUDGET requested 655 capped 252 max 260 maxWeather 180
  within=true caps overdraw|particles; counts 10 emitters/252 particles/8 gpu+
  2 cpu within+ok; presets 10 unique 10 compiled ok; collision emitters 2
  cost 2 enabled ok; weather kind rain 180 splash fog 0.04 hour 21 combined
  hooks wet_ground,rain_splash,visibility_fog ok; trails 1 ribbon decals 1
  stub ok; flash enabled cap 0.25 applied 0.250 lights 6 ok; TEST_DONE.
- `godot-import-weak.log` / `godot-import-ultra.log` exit 0;
  `godot-play-vfx-{weak,ultra}-{fa,en}.log` + `vfx-play-{weak,ultra}-{fa,en}.png`
  — real Xvfb Godot OpenGL3 `--write-movie` 36 frames 1280×720 per preset and
  locale with `--skip-menu=1 --vfx-demo=1`: board scene with particles/rain/
  night; weak READY particles 252/weather 180, ultra READY particles 655/
  weather 240; exit 0 zero errors; copied to `screenshots/stage-26-*.png`.
- `export-smoke.log` — real Godot 4.8 Linux export 76,017,736 bytes exit 0 +
  exported binary headless `--vfx-test=1 --language fa --skip-menu=1`: READY +
  counts within/ok + TEST_DONE, exit 0, zero errors.
- UI screenshots fa/en: `vfx-panel-empty-{fa,en}`, `vfx-template-{fa,en}`,
  `vfx-budget-{fa,en}`, `vfx-presets-{fa,en}`, `vfx-emitters-{fa,en}`,
  `vfx-weather-{fa,en}`, `vfx-agent-audit-{fa,en}`, Play weak/ultra fa+en →
  `screenshots/stage-26-*.png` (18 files).
- `performance.log` — weak host: UI VFX template apply 2,771 ms software
  browser; codegen weak 44 ms (19 files) / ultra 140 ms; headless weak
  self-test 1,067 ms exit 0; weak Xvfb write-movie 36 frames 1280×720
  30,712 ms (fa) / 19,180 ms (en); ultra 43,018 ms (fa) / 36,722 ms (en);
  Linux export 17,427 ms / 76.02 MB.
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets`
  green (87 suites, 0 failed); stage 26: IR `vfx_tests` 5/5 incl. proptest
  budget caps + flash cap + weather hooks, Command Bus `stage26_tests` 5/5
  incl. proptest undo/redo, Codegen `stage26_tests` 3/3 (deterministic +
  headless weak fa budget/weather/flash + headless ultra en full counts),
  app-shell `stage26_tests` 1/1 HTTP library/apply/agent/budget/invalid/
  undo; all prior suites green including golden codegen unchanged.
- `ui-check.log` 0 errors (106 warnings), `ui-test.log` 22/22,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK,
  `console.log` editor errors none.

## Playtest notes

- Weak board after UI edits requests 655 emitter particles + 240 weather at
  density 0.8; weak caps to 252/260 and 180/180 weather, ultra keeps 655/3000
  and 240/1400. Screenshots show visibly denser/brighter ultra particles vs
  dimmer weak board. Flash cap 0.25 clamps all 6 flash lights; toggling
  flashing off yields applied 0.
- Weather + night combined: scene environment hour 21.0, fog enabled 0.04
  runtime weather fog, stars/glow; hooks wet_ground, rain_splash,
  visibility_fog; splash collision box attached to rain volume.

## Known gaps (honest)

- Decals are a stub placeholder; sub-emitters are a stub flag; no generated/
  downloaded decal textures (asset licence required to use real textures).
- Trails are simplified ribbon mesh strips, not history-sampled trails.
- Weather audio is an asset hook only; weather gameplay hooks are metadata +
  splash collision, not full simulation (stage 45 deepens water/weather).
- Flash pulses are simple clamped lights, not animated strobe curves.
- moz1 software GL/Xvfb timings (13k–43k ms for 36 frames) are perf floors,
  not GPU measurements.

Next: stage 27.
