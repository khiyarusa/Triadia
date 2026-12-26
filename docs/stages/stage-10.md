# Stage 10 — Terrain sculpt and paint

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
Heightmap terrain with sculpt/paint tools that feel like play-dough, previewed live and exported faithfully to
Godot.
- Beginner-first: a first-time user reaches this stage's result without code and without their brain hanging.
- Agent parity: anything the user can do here, the in-tool agent can do visibly through the same Command Bus tools, with checklist, cost cap, and instant stop.
- Weak-device honesty: budgets for this stage are measured on the weak profile, not assumed.

## Output
- Terrain entity: heightmap, splat layers (up to 8), holes, resolution presets by budget
- Sculpt brushes: raise/lower/smooth/flatten/ramp with falloff, strength, symmetry stub
- Paint brushes: layer blending, texture tiling per layer, normal detail
- Scatter hook: paint-driven grass/rock density data (rendering deepened in stage 26)
- Terrain collision + navigation bake data generated for Godot
- Updated docs for this stage plus PROGRESS.md entry with evidence links (see Acceptance evidence).
- No placeholder, mock, TODO, or 'coming soon' surface counts as output.

- Evidence artifacts for this stage under docs/evidence/ (screenshots, logs, reports), referenced from PROGRESS.md.
- Renameable product-name constant only: tentative Triadia (no suffix) is unconfirmed, so no hard-coded branding in strings, icons, or export metadata.

## Exact work
1. Heightmap stored as compressed asset with content hash; edits are coalesced commands.
2. Brush engine in Rust core (fast, deterministic); Three.js preview updates dirty tiles only.
3. Splat map painting with per-layer PBR sets from the asset registry (CC0 ground textures).
4. Terrain LOD/clipmap settings mapped to graphics presets; weak preset reduces resolution safely.
5. Flatten-for-building tool: stamp flat pads under structures with blend radius.
6. Erosion/noise generators as agent tools + UI presets (hills, canyon, island) with seeds.
7. Undo for sculpt strokes is stroke-granular and memory-bounded (tile deltas, not full copies).
8. Godot side: terrain mesh/heightmap collision generated deterministically from IR data.
9. Budget meter: terrain triangles/texture memory vs weak-device budget, fa/en warnings.
10. Height/slope-based auto-paint rules (rock on steep, sand near water level) as one-click + agent tool.
11. docs/TERRAIN.md: data model, brush math, budgets, Godot mapping.
12. Evidence: sculpted+painted terrain screenshots editor vs Play parity.

## Skill/tools
- Heightmap brush math + tile dirty tracking
- Splat-map PBR blending
- Godot heightmap collision
- Seeded procedural generation
- Rust core + Svelte/TypeScript UI; Three.js only for editing preview, Godot 4.8-stable for Play/export truth.
- Command Bus transactions for every mutation; agent tools registered with fa/en names, cost estimate, and confirmation class.

- proptest-style property tests + golden files for this stage's data/output shapes.
- Screenshot capture from the real running artifact (editor/Play/export), never mockups or design renders.

## Requires/Ensures contracts
- Requires: all previous stages' acceptance evidence is green (pushed commit + green CI + PROGRESS); stage 10 does not start on a red base.
- Requires: Amin's recorded screenshot approval at the stage 09 HARD STOP. No approval, no stage 10.
- Requires: IR schema version current; any schema change in this stage ships a migrator + golden files.
- Requires: every new asset/tool records source + licence; CC0 preferred, unknown licence flagged, never silent.
- Ensures: Terrain edits are deterministic from stroke data + seed; undo restores exact prior heightmap hash; collision matches visual surface within tolerance.
- Ensures: every mutation is a Command Bus transaction — preview/Diff before broad or destructive changes, Undo restores the exact prior scene hash.
- Ensures: agent actions here are visible live (checklist), cost-capped, instantly stoppable, and delete/broad actions need user confirmation.
- Ensures: fa and en strings complete, human Persian (ZWNJ-correct), RTL layout verified; creator corner (Amin) untouched.
- Ensures: failure is atomic — a failed operation/import/export leaves the project at its prior hash with a fa/en explanation.
- Ensures: weak/balanced/ultra presets and hidden advanced settings stay consistent; weak-device budget for this stage is measured.

- Requires: agent tools for this stage are catalogued (name fa/en, inputs, cost estimate, confirmation class) before implementation.
- Ensures: no direct IR writes outside the Command Bus anywhere in this stage's code paths, UI or agent.
- Ensures: performance on the weak profile is measured and recorded; regressions beyond budget block acceptance.

## Property-based tests
- Invariant property: Terrain edits are deterministic from stroke data + seed; undo restores exact prior heightmap hash; collision matches visual surface within tolerance.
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
- Stage-specific evidence: Terrain screenshots (editor/Play) + undo hash test in evidence.
- Screenshots from the real artifact (editor and, where relevant, Godot Play/exported build), fa and en where UI changed.
- Boot/export check where relevant: app boots clean; Play/export paths touched by this stage run standalone.
- Agent-path proof: the in-tool agent performs this stage's headline action visibly via Command Bus, with Diff + Undo shown.

- Weak-profile measurement (fps/frame time or operation timing) recorded in PROGRESS, not just a claim.
- Licence/provenance report regenerated and checked for anything this stage added (assets, fonts, libraries).

## Pitfalls
- Full-heightmap copies per brush dab exploding memory/undo.
- Preview terrain smoother than Godot collision — floating/sinking characters.
- Paint layers without PBR sets looking flat and cartoonish.
- Terrain resolution defaults that kill weak devices.
- Noise generation without seeds — irreproducible levels.
- Reporting done from CI green alone without looking at the real artifact/screenshots as Amin would.
- Letting scope creep pull later-stage features in early, or quietly dropping locked constraints (engine, IR, Command Bus, fa/en, budgets).
- Hard-coding the unconfirmed Triadia name (or adding a suffix) into branding, paths, or export metadata.
- English-first copy with Persian translated afterwards; fa is a first-class authoring locale here.
