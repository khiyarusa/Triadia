# Stage 46 evidence — destructibles, joints and ragdolls

Real-artifact evidence from moz1 (2026-12-30): running Svelte UI + app-shell
HTTP server + real Godot 4.8 Play (Xvfb OpenGL3 llvmpipe) + real Linux export.

## Logs

- `ui-flow.log` — Playwright UI flow project `proj-6ae948ae`, Physics panel
  fa RTL / en LTR: 3 presets; crate wall preview Diff fa/en, cost «۶ / ۲۸ ·
  low · balanced», Apply hash `1719e3cf5aa9→46a74fb0d411`, Undo restored exact
  hash; rope bridge shows gizmo=1 joint row=1 with Diff «مفصل‌ها عوض شدن (۱
  مفصل)»; ragdoll row=1 with Diff; weak combined cost «۲۱ / ۱۲ · high · weak»
  with specific over-budget warning fa/en and FPS chip; ultra combined cost
  «۲۱ / ۶۰ · low · ultra»; 0 console errors.
- `physics-api.log` — GET report 3 presets/4 fracture types/4 joint kinds/
  maxDebris 96/maxSpeed 24; weak combined apply 21/12 within=false warning;
  ultra combined apply 21/60 within=true hash `b53e0075ca15`; agent
  `ragdoll_setup` unconfirmed 409 tool/cost 12 hash unchanged, confirmed audit
  actor=agent tool=ragdoll_setup cost=12; catalogue lists `make_destructible`,
  `add_joint`, `ragdoll_setup`.
- `godot-play-fa.log`, `godot-play-en.log`, `performance.log` — real Godot
  Play write-movie with `--physics-demo=1` (break crate + ragdoll): 30 frames
  1280×720 10 FPS fa/en exit 0, zero script errors, `TRIADIA_PHYSICS_READY`
  in both; `physics-demo.gif` (4 real Play frames, 138,286 bytes).
- `godot-physics-test.log`, `performance.log` — headless Godot selftest
  printing `TRIADIA_PHYSICS_BUDGET:peakDebris=6:maxDebris=256:spawned=6:
  maxSpeed=32.00:within=true` (profiler evidence during destruction peak) and
  `TRIADIA_PHYSICS_TEST:debris=true:cleanup=true:joints=true:ragdoll=true:
  blendStart=0.00:finite=true:ok=true`.
- `export-smoke.log` — real Linux export `build.x86_64` 76,030,936 bytes
  sha256 `f20817c07b6c…` unsigned; exported binary headless
  `--physics-test=1` fa/en exit 0 with READY/BUDGET/TEST markers `ok=true`.
- `tests.log` — `TRIADIA_GODOT_BIN=… TRIADIA_REQUIRE_GODOT=1 cargo test
  --workspace --all-targets -- --test-threads=1` green incl. IR
  `physics_fun_tests` 5 (presets, validation, debris/speed caps/blend
  continuity/tunnelling, save-load identity, 32-case random joint proptest),
  Command Bus `stage46_tests` 2 (preview/Diff/Undo/Redo/invalid, undo-all
  proptest), Codegen `stage46_tests` 2 (determinism/script/mapping/weak
  over-budget warning, real headless Godot fa/en selftest), app-shell
  `stage46_tests` 1 (HTTP report/preview/422/apply/undo/agent 409+audit).
- `ui-check.log`, `ui-test.log`, `ui-build.log`, `licence.log` — 0 type errors,
  26/26 UI tests, build OK, 121 crates / 96 npm + pins OK (no new pin/dep).

## Screenshots (`screenshots/stage-46-*.png`, 16)

- `phys-empty-fa.png`, `phys-empty-en.png` — Physics panel fa/en
- `phys-crates-preview-fa.png`, `phys-crates-preview-en.png` — crate wall preview + cost
- `phys-rope-bridge-fa.png`, `phys-rope-bridge-en.png` — joint editor with SVG gizmo
- `phys-ragdoll-fa.png`, `phys-ragdoll-en.png` — ragdoll setup fa/en
- `phys-weak-overbudget-fa.png`, `phys-weak-overbudget-en.png` — weak preset over-budget warning
- `phys-ultra-fa.png`, `phys-ultra-en.png` — ultra combined within budget
- `phys-play-fa-1.png`, `phys-play-fa-2.png`, `phys-play-en-1.png`,
  `phys-play-en-2.png` — real Godot Play demo frames (debris + ragdoll)

## Self-review notes

- All copy fa/en in i18n under `phys.*`; RTL grid collapses at narrow widths;
  numeric fields and lists fit the drawer without overflow.
- Profiler evidence covers destruction peak (peakDebris 6 / cap 256 on ultra;
  weak combined warning 21/12 shown in cost card) and FPS chip is captured in
  weak/ultra screenshots.
