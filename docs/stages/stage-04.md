# Stage 04 — Three.js preview: gizmos and selection

Locked stack: Godot 4.8-stable (MIT) is the engine — never build an engine from scratch. Rust heavy core,
Svelte/TypeScript UI, Three.js editing preview, Godot for real Play/export. One IR is the single source of
truth; codegen is deterministic GDScript. Every mutation goes through the Command Bus (transactions,
preview/Diff, Undo). The in-tool agent uses the user's own API key, acts visibly with a live checklist, cost
cap, instant stop, and confirmation for delete/broad changes; it has MANY tools (procedural generation, CC0
download/install of models/textures/rigs/animations/audio, optimization, validation) and every asset records
source + licence. Behavior cards + Persian sentence builder author logic. Graphics: weak / balanced / ultra
presets with hidden advanced settings, weak-device budget enforced. fa/en with human Persian, creator corner:
Amin. Tentative name Triadia (no suffix) is unconfirmed — do not hard-code branding beyond a renameable
constant.

## Goal
The editing preview renders the IR faithfully enough to build levels confidently, with pro gizmos and
selection, while Godot remains the truth for Play.
- Beginner-first: a first-time user reaches this stage's result without code and without their brain hanging.
- Agent parity: anything the user can do here, the in-tool agent can do visibly through the same Command Bus tools, with checklist, cost cap, and instant stop.
- Weak-device honesty: budgets for this stage are measured on the weak profile, not assumed.

## Output
- Three.js viewport rendering IR scenes: meshes, materials (PBR approx), lights, sky colour
- Transform gizmos: move/rotate/scale, local/world, snap increments, axis constraints
- Selection: click, box-select, hierarchy sync, multi-select, focus (F), isolate
- Camera: orbit/pan/zoom, orthographic views (top/front/side), saved viewpoints
- Preview parity notes: what Three.js approximates vs Godot truth, documented per feature
- Updated docs for this stage plus PROGRESS.md entry with evidence links (see Acceptance evidence).
- No placeholder, mock, TODO, or 'coming soon' surface counts as output.

- Evidence artifacts for this stage under docs/evidence/ (screenshots, logs, reports), referenced from PROGRESS.md.
- Renameable product-name constant only: tentative Triadia (no suffix) is unconfirmed, so no hard-coded branding in strings, icons, or export metadata.

## Exact work
1. Scene sync: IR -> Three.js incremental updates driven by Command Bus events, no full rebuild per edit.
2. Gizmo drags emit coalesced commands (one undo step) with live numeric readout in metres/degrees.
3. Snapping: grid, angle, vertex/edge snap toggles with visible snap indicators.
4. Selection outline + bounding box; multi-select pivot at centroid with per-object offsets preserved.
5. Material preview uses the same PBR parameters codegen emits; no separate preview-only material model.
6. Lighting preview approximates Godot: directional + ambient/hemisphere + shadows toggle by graphics preset.
7. Frame budget: 60fps editing on balanced preset with 5k entities via instancing for repeated meshes.
8. Picking via GPU id buffer or BVH raycast; hover highlight without selection change.
9. Viewport overlays: grid, axis compass, entity count, draw calls, weak-device budget meter.
10. Screenshot-from-viewport command used later for parity checks against Godot captures.
11. Fallback: WebGL unavailable -> clear fa/en error with guidance, never a black canvas.
12. docs/PREVIEW-PARITY.md listing known approximations and their Godot-truth behaviour.

## Skill/tools
- Three.js instancing + BVH picking
- TransformControls-style gizmo math in Rust/TS boundary
- Incremental scene-graph sync
- GPU tier detection for preset defaults
- Rust core + Svelte/TypeScript UI; Three.js only for editing preview, Godot 4.8-stable for Play/export truth.
- Command Bus transactions for every mutation; agent tools registered with fa/en names, cost estimate, and confirmation class.

- proptest-style property tests + golden files for this stage's data/output shapes.
- Screenshot capture from the real running artifact (editor/Play/export), never mockups or design renders.

## Requires/Ensures contracts
- Requires: all previous stages' acceptance evidence is green (pushed commit + green CI + PROGRESS); stage 04 does not start on a red base.
- Requires: IR schema version current; any schema change in this stage ships a migrator + golden files.
- Requires: every new asset/tool records source + licence; CC0 preferred, unknown licence flagged, never silent.
- Ensures: Preview state is a pure function of IR: reloading the scene reproduces identical viewport state; gizmo edits round-trip through commands only.
- Ensures: every mutation is a Command Bus transaction — preview/Diff before broad or destructive changes, Undo restores the exact prior scene hash.
- Ensures: agent actions here are visible live (checklist), cost-capped, instantly stoppable, and delete/broad actions need user confirmation.
- Ensures: fa and en strings complete, human Persian (ZWNJ-correct), RTL layout verified; creator corner (Amin) untouched.
- Ensures: failure is atomic — a failed operation/import/export leaves the project at its prior hash with a fa/en explanation.
- Ensures: weak/balanced/ultra presets and hidden advanced settings stay consistent; weak-device budget for this stage is measured.

- Requires: agent tools for this stage are catalogued (name fa/en, inputs, cost estimate, confirmation class) before implementation.
- Ensures: no direct IR writes outside the Command Bus anywhere in this stage's code paths, UI or agent.
- Ensures: performance on the weak profile is measured and recorded; regressions beyond budget block acceptance.

## Property-based tests
- Invariant property: Preview state is a pure function of IR: reloading the scene reproduces identical viewport state; gizmo edits round-trip through commands only.
- Undo property: random command sequences from this stage, fully undone, restore the initial scene hash; redo reapplies it.
- Determinism property: same IR + seed inputs produce byte-identical codegen/output across repeated runs.
- Round-trip property: save -> load -> save is byte-identical for projects exercising this stage's features.
- Robustness property: fuzzed/corrupt inputs for this stage error in fa/en, never panic, hang, or corrupt the project.
- Locale property: every user-visible string added here resolves in fa and en; RTL mirroring changes no IR state.
- Budget property: generated stress scenes for this stage stay within weak-preset budgets or produce explicit warnings.

- Confirmation property: delete/broad agent or user actions in this stage never execute without the confirmation step.
- Stop property: cancelling an in-flight agent transaction for this stage restores the exact pre-transaction hash.

## Acceptance evidence
- Pushed commit(s) for this stage on the project repo; stage is not done on local-only work.
- Green CI on that commit (lint, unit/property tests, licence scan, build) — link recorded in PROGRESS.md.
- PROGRESS.md entry: what was built, evidence links, known gaps stated plainly, next stage named.
- Stage-specific evidence: Viewport screenshots: gizmos, multi-select, ortho views, budget meter visible.
- Screenshots from the real artifact (editor and, where relevant, Godot Play/exported build), fa and en where UI changed.
- Boot/export check where relevant: app boots clean; Play/export paths touched by this stage run standalone.
- Agent-path proof: the in-tool agent performs this stage's headline action visibly via Command Bus, with Diff + Undo shown.

- Weak-profile measurement (fps/frame time or operation timing) recorded in PROGRESS, not just a claim.
- Licence/provenance report regenerated and checked for anything this stage added (assets, fonts, libraries).

## Pitfalls
- Preview-only state that codegen never sees (WYSIWYG lies).
- Gizmo drags flooding undo history with hundreds of steps.
- Full scene rebuild per keystroke killing weak devices.
- Selection that desyncs between hierarchy and viewport.
- Pretending preview equals Play; parity gaps must be documented, not hidden.
- Reporting done from CI green alone without looking at the real artifact/screenshots as Amin would.
- Letting scope creep pull later-stage features in early, or quietly dropping locked constraints (engine, IR, Command Bus, fa/en, budgets).
- Hard-coding the unconfirmed Triadia name (or adding a suffix) into branding, paths, or export metadata.
- English-first copy with Persian translated afterwards; fa is a first-class authoring locale here.
