# Stage 44 evidence — shader and material graph

Real-artifact evidence from moz1 (2026-12-30): running Svelte UI + app-shell
HTTP server + real Godot 4.8 Play (Xvfb OpenGL3 llvmpipe) + real Linux export.

## Logs

- `ui-flow.log` — full Playwright UI flow (fa RTL + en LTR): project
  `proj-7b7729e0`, 6 templates, 12-node catalog, live preview sphere, lava
  preview cost/sentence/diff fa+en, typed pin refusal `float → color` keeps
  edges at 6, Apply hash `ee901db598d1→4d75be0c832a`, edit colour preview +
  Apply + Undo restores exact hash, weak glass Compatibility warning fa/en,
  ultra lava cost within budget, golden render parity verdict
  `within_documented_parity` mean 33.7% (limit 64%), 0 console errors.
- `material-api.log` — HTTP contract: GET report (templates 6, catalog 12,
  limits 32/64, renderer mobile, 14 mesh nodes, sRGB note), lava preview diff
  + spatial shader + cost 8/9 medium + 1 noise layer + fa/en sentences, hash
  unchanged; invalid pin 422 `MATERIAL_GRAPH_BAD_EDGE` fa/en hint; apply 409
  unconfirmed then 200 with `setMaterialGraphConfig` audit; Undo restores
  hash; weak glass `compatibilityFallback=true` with fa/en warning and no
  `hint_screen_texture`; agent `material_graph_write` unconfirmed 409 tool/
  cost 12 with Diff preview, confirmed audit actor=agent, catalogue lists
  `material_graph_read` + `material_graph_write`.
- `golden-render-report.json` — fixed lava preset material golden render:
  real Three.js editor canvas 1145×644 vs real Godot capture 640×360,
  sampled 160×90, mean difference 0.3366 (limit 0.64), 61.1% over 25%
  threshold, verdict `within_documented_parity` with fa/en summaries.
  Reproduced in CI by `scripts/ci-golden-render.mjs` (job
  `material-golden`, artifact `material-golden-render-report`).
- `godot-play-fa.log`, `godot-play-en.log`, `performance.log` — real Godot
  Play write-movie of the generated project with assigned lava shader:
  24 frames 1280×720 10 FPS, exit 0, zero script errors, zero shader errors,
  `TRIADIA_LOCALE:fa/en`, fa 25.9 s / en 25.1 s wall.
- `export-smoke.log` — real Linux export artifact `build.x86_64`
  76,015,552 bytes 8 files (CREDITS/LICENCE-REPORT/README-en/README-fa/
  UNSIGNED/build/export.log/licence-report.json) sha256
  `9e7cd618912220d2f957a3e65fcb8d136191b70a3fd1f005a19248f92dedc0ba`
  unsigned; exported binary launched headless fa with locale/settings markers.
- `tests.log` — `TRIADIA_GODOT_BIN=… TRIADIA_REQUIRE_GODOT=1 cargo test
  --workspace --all-targets -- --test-threads=1` green, 145 test result
  lines, 0 failed, including IR `shader_graph_tests` (templates compile,
  validation/cycles/pins/colors/assets/assignments, texture sRGB uniforms,
  save-load identity, 32-case random-graph proptest), Command Bus
  `stage44_tests` (preview/Diff/Undo/Redo, invalid rejected, proptest
  undo-all), Codegen `stage44_tests` (deterministic shader/mapping/scene,
  weak glass fallback, real headless Godot loads shader without shader
  errors), app-shell `stage44_tests` (HTTP report/preview/422/apply/undo/
  weak fallback/agent 409+audit); all prior suites green.
- `ui-check.log` (0 errors, 169 warnings), `ui-test.log`, `ui-build.log`,
  `licence.log` (121 crates / 96 npm + pins OK, no new external pin).

## Screenshots (`screenshots/stage-44-*.png`, 14)

- `mat-empty-fa.png`, `mat-empty-en.png` — empty material panel, fa RTL / en LTR
- `mat-lava-preview-fa.png`, `mat-lava-preview-en.png` — live preview + cost + sentences
- `mat-pin-reject-fa.png` — typed pin mismatch refusal (fa)
- `mat-graph-lava-fa.png`, `mat-graph-lava-en.png` — applied graph editor fa/en
- `mat-glass-weak-fa.png`, `mat-glass-weak-en.png` — weak preset glass fallback warning
- `mat-sidebyside-ultra-fa.png`, `mat-sidebyside-ultra-en.png` — graph + preview + viewport
- `mat-expanded-ultra-fa.png` — expanded editor on ultra
- `mat-play-fa-1.png`, `mat-play-en-1.png` — real Godot Play frames of assigned lava shader

Also `material-graph-demo.gif` (3 real UI frames) and `gif-frames/`.
