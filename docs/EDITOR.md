# EDITOR.md — Stage 03 editor shell

The editor is the real Svelte 5 UI served by the Rust app-shell. Every edit
is sent through the HTTP Command Bus routes (`preview`/`commands`/`undo`/
`redo`); the UI never writes IR files directly.

## Layout law (implemented)

- Window: top bar 46 px, status bar 30 px, two 48 px icon rails
  (`rail-hierarchy` on the inline-start side, `rail-tools` on inline-end),
  and a full-bleed stage containing the canvas.
- At 1280×720 the canvas element measures 1184×644 px = **92.5% width ×
  89.4% height**, measured from the running app (see
  `docs/evidence/stage-03/layout-metrics.log`).
- Hierarchies and inspector/assets/behaviors are floating collapsible drawers
  over the canvas so opening them never shrinks the canvas below the budget.
  Collapsing either rail leaves only its 48 px icon strip.
- RTL mirroring uses logical CSS (`inset-inline-start/end`, logical padding,
  `dir` on the shell) and `flex-direction` direction-awareness; the canvas
  drawing coordinates and numeric readouts stay LTR-correct.

## Home and project picker

- Recent projects list (updated time, node count, preset) with click-to-open.
- New-project form with Persian/English names and two templates backed by
  the Rust core: `blank` and the playable `slice-v1` demo (ground, ramp,
  stairs, crates, moving platform, stars, checkpoint, goal, player, camera,
  sun, behavior cards).
- Discreet creator corner (Amin) opens the about card.
- Lively gradient background, real HTML/CSS only; weak mode disables blur
  and animations.

## Panels and inspector

- **Hierarchy**: search, inline rename (double-click / F2), visibility and
  lock toggles, drag-reparent, duplicate/delete toolbar, add-entity menu.
  All mutations go through Command Bus commands.
- **Inspector**: one generic renderer driven by `ui/src/lib/schemas.ts`
  (`componentSchemas`, `defaultComponent`, `meshShapeDefault`). Covers all
  ten v1 components and every mesh shape; fields are camelCase IR field
  names. Transform fields, tags, rename, add/remove component are all
  commands; numeric edits create one transaction each.
- **Assets**: installed asset list with kind, licence, source URL and
  SHA-256 hash provenance (empty state teaches in fa/en).
- **Behaviors**: add/remove behavior cards (player move, collectible,
  patrol enemy, moving platform, goal win, respawn, checkpoint); sentences
  are rendered from structured card params in fa/en.
- **Audit trail** modal shows actor, label, command kinds and before/after
  hashes from the persisted audit log.

## Canvas (stage 04 Three.js viewport)

Stage 04 replaces the stage 03 2D shell canvas with the Three.js 0.188 editing
viewport (`ui/src/lib/viewport-three.ts` + `preview-scene.ts` +
`viewport-math.ts`). The shell layout is unchanged: the canvas still fills the
stage (`.canvas-wrap canvas`, 1184×644 px at 1280×720) under the floating
drawers.

- **Rendering**: IR descriptors (`buildPreviewDescriptor`) are synced
  incrementally by entity id — geometry/material caches, per-node transforms,
  lights, sky gradient, fog and PBR `MeshStandardMaterial` params from the IR
  material component. Repeated identical meshes (≥16) are rendered with one
  `InstancedMesh` bucket; picking uses a BVH over world-space AABBs.
- **Gizmos**: `TransformControls` move/rotate/scale with world/local space,
  grid/angle snapping (0.25/0.5/1 m, 5/15/30/45°), vertex/edge snap, Alt for
  free movement, X/Y/Z axis constraint. Multi-select pivots at the centroid
  and applies one world delta to every selected node, preserving offsets.
  One drag is one Command Bus transaction (`applyTransformBatch`) and one
  Undo step; Esc cancels a drag; live numeric readout shows metres/degrees.
- **Selection**: click (Ctrl/Cmd-click additive), Ctrl-drag box-select,
  hover outline, selection bounding boxes, hierarchy sync, F focus, Home frame
  all, isolate selection.
- **Camera**: orbit/pan/zoom, perspective + orthographic top/front/side
  views, saved viewpoints per project in `localStorage`.
- **Overlays**: grid, origin axes, SVG axis compass, entity count, live draw
  calls/FPS, preset budget meter (triangles/lights/draw calls) with fa/en
  over-budget warning, snap indicator pill.
- **Capture**: Screenshot button / `viewportBridge.capture(clean)` renders a
  clean PNG from the real canvas for parity work.
- **WebGL fallback**: if WebGL is unavailable the canvas is replaced with a
  clear fa/en guidance card (never a black canvas).
- **Shortcuts updated**: Q/W/E/R select/move/rotate/scale, F focus, Home
  frame all, X/Y/Z axis constraint, Alt free drag, Esc cancels drag first.
- **Parity**: approximations vs Godot truth are documented in
  `docs/PREVIEW-PARITY.md`. Stage 04 evidence and screenshots live in
  `docs/evidence/stage-04/`.

## Assets panel (stage 05)

The right drawer Assets tab now has three sub-tabs: **Installed** (provenance
cards with thumbnail, licence badge, source URL, author, SHA-256, size,
triangle/rig/map details, fa/en warnings, remove with confirmation, plus
Licence report txt/json downloads), **CC0 registry** (search/filter across
Poly Haven and ambientCG with cached thumbnails, one-click Install after a
confirmation modal showing source, author, licence, size and destination) and
**Import file** (local glTF/GLB, image or audio with rights reminder, licence
choice, texture max-size and WAV normalisation options; failures show inline
fa/en errors). Preset budget limits and over-budget warnings appear above the
installed list. Details are documented in `docs/ASSETS.md`.

## Keyboard shortcuts

`?` or `F1` opens the bilingual shortcut overlay. Implemented:
`Ctrl/⌘+Z` undo, `Ctrl/⌘+Shift+Z` / `Ctrl/⌘+Y` redo, `Ctrl/⌘+D` duplicate,
`Delete`/`Backspace` delete (broad deletes open the confirmation modal with
Diff summary because the bus returns `CONFIRMATION_REQUIRED`), `Esc` cancels
drag/selection/closes dialogs, `F2` rename in hierarchy.

## Layout persistence and reset

Layout (`leftOpen`, `rightOpen`, `rightTab`) is stored per project in
`localStorage` under `triadia.layout.<projectId>`; theme under
`triadia.theme`; locale under `triadia.locale`. The status bar has
`Reset layout` (`common.resetLayout`).

## Weak-device mode

Weak UI is enabled automatically for low-core/low-memory devices (or via
`?weak=1` / the status bar checkbox). `data-weak="1"` removes backdrop blur,
shadows on drawers and all transitions/animations; `prefers-reduced-motion`
is respected too. Shell interactive time on moz1 is measured in
`docs/evidence/stage-03/performance.log` (budget < 2 s).

## i18n and themes

- Persian (`fa`, RTL) and English (`en`, LTR) dictionaries live in
  `ui/src/lib/i18n.svelte.ts`; `missingKeys()` is asserted by
  `ui/src/lib/i18n.test.ts` in CI. Persian copy is written as Persian first
  (informal, ZWNJ-correct: «جایگاه و اندازه», «برگردون», «توی بودجه»).
- Numbers localize to Persian digits in fa via `localizedNumber`; paths,
  hashes and technical values use `.num` (LTR isolated).
- Light and dark themes use CSS custom properties in `ui/src/app.css`.

## Testing needed for changes

- `bun run check` (svelte-check), `bun run test` (locale parity + schema
  tests), `bun run build` in `ui/`.
- `cargo test --workspace --all-targets` — includes the slice template
  validity/determinism test in `crates/ir` and the app-shell smoke test that
  creates a slice project through HTTP, runs user + agent Command Bus
  transactions, and verifies audit/undo.
- Real-artifact screenshot capture: `scripts/capture-stage03.mjs`.
