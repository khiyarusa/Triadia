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

## Canvas

Stage 03 ships a dependency-free isometric/top 2D canvas preview that draws
the active scene purely from IR nodes (mesh size, material colour, visibility,
lock state, selection, hover, drag preview with 0.5 m grid / 0.1 m with Alt,
labels with metre readout, axes, entity count). It is the stage 03 shell
canvas; stage 04 replaces/extends this with the Three.js renderer and
transform gizmos. Pointer drag previews locally and emits a single
`setTransform` command on release, so one drag = one Undo step.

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
