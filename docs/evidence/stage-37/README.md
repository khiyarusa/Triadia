# Stage 37 evidence — profiler and weak-system budgets

All artefacts come from the running editor/server (`app-shell` + `ui/dist`),
real Command Bus fixes/Undo, real Three.js viewport stats and real Godot 4.8
Play under Xvfb with the extended perf overlay.

## What was built

- **IR `ir::profiler`**: `ProfilerRuntime` metrics (fps/frameMs/drawCalls/
  triangles/textureBytes/entities), independent `recount_scene`, budget rows
  with green ≤80% / amber ≤100% / red >100% traffic lights, overall status,
  authoring warnings `PROFILE_ENTITIES_OVER` / `PROFILE_TEXTURE_OVER`,
  deterministic benchmark signature (`sceneHash`, counts), and runtime
  comparison `compare_samples` with documented tolerance 50% triangles, 50%
  draw calls, 60% texture (after +10 MB engine texture baseline), 50% entities
  (after +120 engine nodes).
- **One-click fixes** in `ProfilerReport.fixes`: light limits (disable extra
  lights / cap shadows), LOD (sphere/capsule → cylinder via Command Bus
  `setComponentField` on `mesh.shape`; terrain decimation/particles from
  graphics audit), texture resize (preset cap per textured node, applied
  through the existing material downscale Command Bus flow) and instancing
  (repeated identical mesh+material nodes tagged `instanced:<hash>` through
  `setTags`; Godot codegen groups tagged nodes into `ProcGenRuntime`
  MultiMesh, recount counts the group as one draw call).
- **APIs**: `GET /api/projects/:id/profiler?...`, `POST
  /api/projects/:id/profiler/fix/apply`, `POST /api/projects/:id/profiler/compare`.
- **UI**: `Profiler` / «پروفایلر» panel with live preview metrics, target
  preset selector, overlay toggle, traffic-light rows with fa/en guidance,
  one-click fix buttons, authoring warnings and JSON benchmark download;
  `ProfilerOverlay` top-left overlay showing FPS, frame ms, draw calls,
  triangles, texture MB and entities; SceneCanvas stats extended with frameMs.
- **Godot Play**: `live_tweaks.gd` perf overlay extended to
  `TRIADIA_PERF:fps=..:frame_ms=..:draw_calls=..:triangles=..:texture_mb=..:entities=..:mem_mb=..`
  with matching label (golden slice updated for this overlay change only).
- **Docs**: `docs/PROFILER.md` budget table/rationale, tolerance, CI
  regression scenes; docs/PLAY.md perf line updated.

## Evidence files

- `ui-flow.log`, `console.log`: heavy slice (6 repeated boxes + LOD sphere +
  6 lights + textured box, 30 nodes) weak report rows `triangles 4480/250000
  green, drawCalls 44/120 green, textureMb 1/4 green, entities 30/300 green,
  lights 7/4 red, shadowLights 1/0 red, particles 0/250 green`; 13 fixes
  (light_limits, texture_resize, lod, instancing); UI panel fa/en 9 rows /
  13 fixes / overall red; overlay weak fa text «پروفایلر FPS ۲ زمان فریم (ms)
  ۴۱۰.۱ درخواست رسم ۶۱ مثلث‌ها ۸۸۱۶ حافظهٔ بافت (MB) ۱ موجودیت‌ها ۳۰»; overlays
  at weak/balanced/ultra presets fa + weak en; UI instancing fix drawCalls
  44→33 instancedGroups=1 hash `798ad7401788→3634a41aaa46`; LOD fix
  triangles 4480→3648; console errors 0.
- `profiler-path.log`: instancing Undo hashRestored=true; LOD undo implicit;
  synthetic matching withinTolerance=true / far withinTolerance=false
  fpsStatus=red; texture fix endpoint node=tex-box status=200 (fixture already
  within cap → updatedSlots=0 resized=0, honest); Godot Play perf overlay fa
  `TRIADIA_PERF:fps=3:frame_ms=333.3:draw_calls=96:triangles=15556:texture_mb=9.9:entities=105:mem_mb=62.1`
  en `...triangles=15540...mem_mb=61.3`, 45 frames exit 0 zero script errors;
  real preview-vs-play comparison via `/profiler/compare`: withinTolerance=True
  trianglesDelta=43.3% drawCallsDelta=36.5% textureDelta=0.0% entities 0%
  (within documented tolerances).
- `screenshots/stage-37-*.png` (10 files): `panel-{fa,en}`,
  `overlay-weak-{fa,en}`, `overlay-balanced-fa`, `overlay-ultra-fa`,
  `fix-instancing-fa`, `fix-lod-fa`, `godot-perf-{fa,en}` (copied in evidence).
- `tests.log`: `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green 124 ok result lines 0 failed: IR
  `profiler_tests` rows match independent recount/traffic lights, one-click
  fixes for light/LOD/texture/instancing and instanced draw-call drop,
  runtime tolerance/authoring warnings/benchmark signature, CI regression
  scenes thresholds; Codegen `stage37_tests` instancing fix tags compile to
  MultiMesh mapping; App-shell `stage37_tests` HTTP report/runtime rows/fix
  apply+undo/lod apply+undo/texture endpoint guard; golden slice updated and
  green; all prior suites green.
- `ui-check.log` 0 errors (139 warnings), `ui-test.log` 26/26,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK.

## Known gaps

- Godot runtime primitive/texture/node counters include engine overhead and
  render passes; comparison uses documented relative tolerances plus absolute
  engine baselines (+10 MB textures, +120 nodes), and moz1 software GL numbers
  are floors, not target-device FPS.
- Texture resize fix uses the existing material downscale endpoint; the test
  fixture texture was already inside the weak 512 px cap so the click reported
  no resized asset — oversized texture fixture behaviour is covered by the
  existing material optimization tests.
- LOD simplification only covers sphere/capsule primitives (plus terrain and
  particles); imported mesh LOD chains via meshoptimizer remain a later
  optimization pass.
- Instancing fix groups identical primitive mesh+material nodes (≥3) via
  tags; arbitrary imported models are not auto-instanced.
- In-game Play overlay shows live metrics at 1 Hz and prints on the same
  interval; frame-time is derived from FPS in software GL.
