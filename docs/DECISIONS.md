# DECISIONS.md — architecture decision log (ADR)

## ADR-0001 — Locked stack accepted (stage 00)

Accepted Amin's locked constraints verbatim: Godot 4.8-stable (MIT) is the
engine/export runtime and is never rebuilt from scratch; heavy logic lives in
Rust; Svelte/TypeScript is UI only; Three.js is the editing preview and Godot
is Play/export truth; one IR is the single source of truth; all mutations go
through the Command Bus with preview, Diff and Undo; agent tools are
tier-gated and confirmed where required; every downloaded/installed item
records source, licence and hash; graphics presets respect weak-system
budgets; fa (RTL) and en (LTR) exist throughout maker and exported games; the
name Triadia is tentative, has no suffix, and is a renameable constant
(`PRODUCT_NAME` in the Rust core, mirrored in the UI from `/api/health`).

## ADR-0002 — Desktop shell: Rust local server + system browser (stage 00)

Decision: the app shell is a small Rust binary that serves the bundled Svelte
UI on `127.0.0.1` and owns the core API, projects, Godot process control and
exports. The user opens it in the system browser; the window chrome is minimal.

Reasons:
- Weak-system budget: no Chromium/Electron runtime shipped; idle shell RAM is
  a few MB plus the browser tab the user already has. Zero WebView/GTK system
  dependencies to break on Linux/Windows hosts.
- The same Rust binary packages cleanly as a Windows artifact (zip with
  `ui/dist`) and runs on moz1 without a display for smoke tests.
- Typed IPC between UI and core stays a stable local HTTP/JSON contract; the
  Svelte UI never touches the filesystem or spawns processes.

Consequences: Play opens a separate Godot window (matches the locked rule
that Godot's viewport is not embedded in v1). Screenshot capture uses the UI
in headless Chrome against the same local server, so evidence comes from the
real artifact.

## ADR-0003 — Canonical IR JSON (stage 01)

Accepted. Canonical JSON uses sorted keys, fixed 6-decimal float formatting,
normalised `-0.0`, sorted semantically unordered collections, and LF; blake3
content hashes identify project/scene state. `serde_json` enables the
`float_roundtrip` feature so parse → serialize is bit-exact. Full contract in
`docs/IR.md`; golden fixtures in `crates/ir/fixtures/`.

## ADR-0004 — Commit/screenshot evidence layout (stage 00)

Every stage writes evidence under `docs/evidence/stage-XX/` and links it from
`PROGRESS.md`. Final slice screenshots are also copied to top-level
`screenshots/` for Amin's visual approval gate. Logs never contain secrets;
the logger redacts token-shaped strings and secret-named fields by
construction.

## ADR-0005 — Editor shell layout and stage-03 canvas (stage 03)

Decision: the editor is a full-viewport CSS grid/flex shell with narrow 48 px
icon rails, a 46 px top bar, a 30 px status strip and floating collapsible
drawers over the canvas. The canvas fills the stage (1184×644 px at 1280×720,
92.5% × 89.4%), so panels never shrink it below the canvas-first budget.
Panels are schema-driven (one inspector renderer for all v1 components) and
layout is persisted per project in `localStorage`. Stage 03 canvas preview is
a lightweight IR-driven isometric/top 2D renderer; stage 04 introduces the
Three.js viewport and gizmos while keeping this shell and layout contract.
RTL uses logical CSS properties and dir-aware flex; numbers use LTR-isolated
`.num` or localized Persian digits. Weak mode drops blur/transitions via
`data-weak="1"`.

## ADR-0006 — Three.js viewport, incremental sync and gizmo transactions (stage 04)

Decision: stage 04 replaces the stage 03 2D canvas with a Three.js 0.188
viewport driven by a pure IR descriptor (`preview-scene.ts`) and pure math
(`viewport-math.ts`). The scene syncs incrementally by node id; repeated
identical meshes collapse into `InstancedMesh` buckets; picking uses a BVH over
world AABBs rather than a GPU id buffer (same result, no extra render pass).
`TransformControls` drags compute a world delta around the multi-select
centroid via `applyWorldDelta` and commit every selected node's final
`setTransform` in one Command Bus transaction (`applyTransformBatch`) — one
drag = one Diff = one Undo. Orthographic top/front/side views and saved
viewpoints are editor-only camera state, never written to IR; `capture(clean)`
provides the parity screenshot surface; WebGL absence shows a fa/en guidance
card. Known approximations to Godot are tracked in `docs/PREVIEW-PARITY.md`.
