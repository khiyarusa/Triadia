# Stage 45 evidence — water and weather

Real-artifact evidence from moz1 (2026-12-30): running Svelte UI + app-shell
HTTP server + real Godot 4.8 Play (Xvfb OpenGL3 llvmpipe) + real Linux export.

## Logs

- `ui-flow.log` — Playwright UI flow project `proj-4e7696b2` fa RTL + en LTR:
  Environment panel 5 presets / water / weather / day-night sections; lake at
  noon preview Diff fa/en with cost «۵ / ۹ · low · balanced» + sentence fa/en;
  Apply hash `568dbb186dc5→c6bfae658d83`; Undo restored exact hash; weak rain
  storm cost «۴ / ۵ · medium · weak» particles 180 with FPS chip (۱۱ FPS) and
  3 schedule phases; snow weak, fog weak, sunset lake ultra, rain ultra fa/en
  screenshots; 0 console errors.
- `environment-api.log` — GET report (5 presets, 3 water presets, 4 weather
  kinds, renderer mobile, snow 2 phases), weak/ultra applies, agent
  `add_water` unconfirmed 409 tool/cost 12 hash unchanged, confirmed audit
  actor=agent tool=add_water cost=12, agent `set_time` confirmed audit hour=20,
  catalogue lists `set_weather`, `set_time`, `add_water`.
- `godot-play-fa.log`, `godot-play-en.log`, `performance.log` — real Godot
  Play write-movie of generated project with rain storm + ocean water:
  24 frames 1280×720 10 FPS, exit 0, zero script/shader errors,
  `TRIADIA_ENVIRONMENT_READY:water=true:preset=ocean:phases=3:lightning=true…`
  in both locales; fa 22.6 s / en 19.6 s wall.
- `export-smoke.log` — real Linux export artifact `build.x86_64`
  76,035,160 bytes sha256 `66363ff54e27…` unsigned; exported binary headless
  `--environment-test=1` exit 0 in fa and en:
  `TRIADIA_ENVIRONMENT_READY…` and
  `TRIADIA_ENVIRONMENT_TEST:water=true:buoyancy=true:phases=true:weather=rain:state=true:audio=true:within=true:ok=true`.
- `tests.log` — `TRIADIA_GODOT_BIN=… TRIADIA_REQUIRE_GODOT=1 cargo test
  --workspace --all-targets -- --test-threads=1` green 149 result lines 0
  failed: IR `environment_tests` 5 (presets, validation, budgets/weak fallback,
  save-load identity, random schedule particle budget proptest), Command Bus
  `stage45_tests` 2 (preview/Diff/Undo/Redo/invalid, undo-all proptest),
  Codegen `stage45_tests` 2 (determinism/shader/mapping/scene/weak fallback,
  real headless Godot fa/en selftest markers), app-shell `stage45_tests` 1
  (HTTP report/preview/422/apply/undo/weak fallback/agent 409+audit/day-night);
  all prior suites green.
- `ui-check.log` (0 errors, 170 warnings), `ui-test.log` 26/26, `ui-build.log`
  OK, `licence.log` 121 crates / 96 npm + pins OK (no new external pin; audio
  loops are procedural noise synthesised in-engine, no downloaded asset).

## Screenshots (`screenshots/stage-45-*.png`, 16)

- `env-empty-fa.png`, `env-empty-en.png` — Environment panel fa RTL / en LTR
- `env-lake-noon-fa.png`, `env-lake-noon-en.png` — lake at noon preview fa/en
- `env-lake-sunset-ultra-fa.png`, `env-lake-sunset-ultra-en.png` — ocean sunset on strong preset
- `env-rain-weak-fa.png`, `env-rain-weak-en.png` — rain storm on weak preset + FPS HUD chip
- `env-snow-weak-fa.png`, `env-snow-weak-en.png` — snow on weak preset
- `env-fog-weak-fa.png`, `env-fog-weak-en.png` — fog on weak preset
- `env-rain-ultra-fa.png`, `env-rain-ultra-en.png` — rain storm on ultra preset
- `env-play-fa-1.png`, `env-play-en-1.png` — real Godot Play frames (water + rain runtime)

## Self-review notes

- fa RTL labels/switches fit the narrow drawer (2-column grid collapses to 1
  column under 520 px); no overflow or hard-coded copy; all strings in i18n
  under `env.*` with fa/en parity.
- Weak rain shows cost within budget 4/5 and the FPS chip; weak lake ocean
  fallback warning is exercised in API tests, and UI shows cost/warning card
  in the same place.
