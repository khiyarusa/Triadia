# Stage 04 evidence — Three.js preview: gizmos and selection

Real app: Rust `app-shell` serving the Svelte 5 `ui/dist` build, driven by
`scripts/capture-stage04.mjs` in headless Chromium (1280×720, SwiftShader
WebGL) against a freshly created `slice-v1` project. All screenshots/logs in
this folder come from that running artifact; no mockups or design renders.

## What shipped

- **Three.js viewport** (`ui/src/lib/viewport-three.ts`, `preview-scene.ts`,
  `viewport-math.ts`, rebuilt `SceneCanvas.svelte`): IR descriptors rendered
  incrementally by node id with geometry/material caches, PBR
  `MeshStandardMaterial` from IR material components, directional sun +
  hemisphere + bounded node lights, gradient sky, fog, theme-aware grid,
  origin axes, shadows by graphics preset.
- **Gizmos & selection**: `TransformControls` move/rotate/scale, world/local
  space, grid/angle snap (0.25/0.5/1 m, 5/15/30/45°), vertex/edge snap, Alt
  free drag, X/Y/Z axis constraint, live numeric readout in metres/degrees;
  click + Ctrl-click, Ctrl-drag box-select, hover outline, selection bounding
  boxes, multi-select centroid pivot with per-node offsets preserved, isolate,
  F focus, Home frame all. One drag commits one batched Command Bus
  transaction (`applyTransformBatch`) = one Undo step; Esc cancels a drag.
- **Camera**: orbit/pan/zoom + orthographic top/front/side views + saved
  viewpoints per project (`localStorage`).
- **Overlays**: SVG axis compass, entity count, live draw calls/FPS, preset
  budget meter (triangles/lights/draw calls) with fa/en over-budget warning,
  snap pill.
- **Capture & fallback**: Screenshot button downloads a real PNG from the
  viewport; `viewportBridge.capture(clean)` hides helpers for parity captures;
  WebGL absence shows a clear fa/en guidance card, never a black canvas.
- **Parity**: `docs/PREVIEW-PARITY.md` lists approximations vs Godot 4.8;
  `docs/EDITOR.md` and `docs/DECISIONS.md` (ADR-0006) updated.

## Real-artifact flow (`ui-flow.log`, `viewport-metrics.log`)

- Created slice project via UI; WebGL canvas sampled 117 distinct colour
  buckets, mean luminance 136, variance 397 (not black).
- fa → en locale switch left IR hash unchanged (`dc5117a02fef`).
- Orthographic top/front/side views active from UI; saved viewpoint «نمای ۱»
  restored perspective.
- Box-select Ctrl-drag selected 9 entities in one gesture.
- Multi-select 3 stars: readout shows 3 selected; screenshot has bounding
  boxes + centroid pivot gizmo.
- **Real gizmo drag**: axis X handle at screen (754,353); live readout while
  dragging was `live=true` («۳ انتخاب‌شده … ۳.۵۰ · ۱.۹۳ · -۲.۱۳ متر»); one
  transaction (`undoDepth +1`), audit `commandKinds =
  ["setTransform","setTransform","setTransform"]`, all 3 nodes moved by the
  same world delta `[1.333,0,0]` (offsets preserved); UI Undo restored the
  exact pre-drag hash.
- Isolate toggle screenshot captured; Screenshot command downloaded
  `viewport-capture.png` (326,386 bytes, PNG magic verified).
- WebGL fallback fa/en text captured (`webgl-fallback-fa.png`,
  `webgl-fallback-en.png`) with no canvas errors.
- Agent path (`agent-path.log`): HTTP Command Bus preview Diff fa/en
  («مکان «Star 2» عوض می‌شه» / `Position of "Star 2" changes`), commit as
  actor `agent`, tool `transform_entity`, cost 42; reloaded UI readout shows
  new position `۸.۵۰ · ۳.۳۰ · -۱`; audit modal shows دستیار; UI Undo restored
  the exact pre-agent hash.
- Console errors: none (`console.log`).

## Weak-profile measurements (moz1 2 vCPU / 2 GB)

- `performance.log`: weak UI on slice — 17 frames/2 s in headless SwiftShader,
  avg 121.6 ms (8.2 fps), p95 133.4 ms; `data-weak=1`, drawer blur `none`.
  This is the software-renderer floor on moz1 (no GPU), recorded honestly.
- `performance-bench.log` (`scripts/bench-stage04.ts`, 5,000 entities):
  IR→descriptor avg 20.97 ms, instance bucket plan avg 9.77 ms, world matrix
  pass avg 11.48 ms, single-node gizmo delta avg 8.80 ms; 5,000 identical
  meshes collapse to **1 InstancedMesh batch**.
- `performance-stress.log` + `stress-5000-fa.png`: real 5,000-entity project
  through the app renders **4–5 draw calls / 1 instanced batch / 60k
  triangles**, HUD budget meter visible and within balanced budget. Honest
  gap: moz1 software WebGL FPS at 5k entities is 2.2–5.9 fps; a hardware GPU
  balanced-60fps measurement is not possible on this server and is not
  claimed.

## Tests and checks

- `ui-test.log`: 22/22 vitest tests (locale parity 3, schema 3, viewport
  math/preview 16: snapping, axis constraints, YXZ transform round-trip,
  multi-select world delta/offsets/centroid rotation/parent-child, BVH
  picking, snap candidates, bounds transform, descriptor determinism,
  environment mapping, 5k instancing plan, preset budgets).
- `ui-check.log`: svelte-check 0 errors.
- `ui-build.log`: production build succeeds.
- `licence.log`: licence policy ok (113 crates, 96 npm packages) and pins
  verified (Vazirmatn hashes + pins file).

## Screenshots (fa + en)

- `editor-fa-persp.png`, `editor-en-persp.png` (3D viewport + HUD budget
  meter, both locales)
- `ortho-top-fa.png`, `ortho-front-en.png` (orthographic views, fa/en)
- `multi-select-fa.png` (3-node selection, bounding boxes, centroid pivot)
- `gizmo-drag-fa.png` (post-drag live gizmo + readout)
- `isolate-fa.png`, `editor-fa-weak.png`, `agent-transform-fa.png`,
  `agent-audit-fa.png`, `stress-5000-fa.png`, `stress-5000-weak-fa.png`
- `webgl-fallback-fa.png`, `webgl-fallback-en.png`
- Key shots copied to top-level `screenshots/stage-04-*.png` for Amin.

## Known gaps (stated plainly)

- Preview is static IR: physics/behavior/animation playback is not simulated
  until Play (stages 07–08); colliders/behaviors are IR data only.
- Texture binding for `textureAssetId` lands with the stage 05 asset pipeline;
  material PBR params already match IR.
- Plane thin-slab clamp and tone mapping/light energy scaling are documented
  approximations in `docs/PREVIEW-PARITY.md`.
- Hardware-GPU 60 fps at 5k on balanced could not be measured on moz1 (no
  GPU); instancing collapse and CPU timings are measured instead.
- Panel drag-to-redock remains deferred from stage 03.
