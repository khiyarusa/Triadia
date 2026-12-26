# Stage 05 — Asset import (glTF) and CC0 registry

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
Models, textures, rigs, animations, and audio enter through one pipeline with provenance: every asset records
source and licence, CC0-first.
- Beginner-first: a first-time user reaches this stage's result without code and without their brain hanging.
- Agent parity: anything the user can do here, the in-tool agent can do visibly through the same Command Bus tools, with checklist, cost cap, and instant stop.
- Weak-device honesty: budgets for this stage are measured on the weak profile, not assumed.

## Output
- asset-pipeline crate: glTF/GLB, PNG/JPG/WebP, WAV/OGG/MP3 import with validation
- Content-addressed asset store (hash-named) inside the project, deduplicated
- Registry client for CC0 sources with search, preview thumbnails, one-click install
- Provenance record per asset: source URL, author, licence, download date, hash
- Optimization on import: mesh decimation option, texture resize/compress, audio normalize
- Updated docs for this stage plus PROGRESS.md entry with evidence links (see Acceptance evidence).
- No placeholder, mock, TODO, or 'coming soon' surface counts as output.

- Evidence artifacts for this stage under docs/evidence/ (screenshots, logs, reports), referenced from PROGRESS.md.
- Renameable product-name constant only: tentative Triadia (no suffix) is unconfirmed, so no hard-coded branding in strings, icons, or export metadata.

## Exact work
1. glTF import: meshes, PBR materials, skeletons, animations, morph targets mapped to IR components.
2. Validation: missing textures, non-manifold warnings, scale/unit sanity (cm vs m auto-detect + confirm).
3. Texture pipeline: sRGB vs linear tagging, mipmaps, max-size by graphics preset, KTX2/Basis where supported.
4. Registry abstraction: multiple CC0 sources behind one search API; offline cache of metadata + thumbnails.
5. Licence gate: non-CC0/unknown licence assets are flagged in UI and in export report; never silently shipped.
6. Agent asset tools share this pipeline: search, download, install, optimize — all via Command Bus with provenance.
7. Thumbnail generation for models/materials/audio waveforms, cached by content hash.
8. Import is a transaction: failed import leaves project untouched; undo removes installed asset cleanly.
9. Weak-device budgets: per-asset and per-scene triangle/texture budgets with fa/en warnings.
10. Export report lists every asset with licence — the user can prove what shipped.
11. docs/ASSETS.md: supported formats, budgets, licence policy, registry sources.
12. Test corpus: CC0 model with rig+animation, PBR texture set, audio file, broken glTF that must fail cleanly.

## Skill/tools
- gltf crate parsing + validation
- KTX2/Basis texture compression
- Content-addressed storage design
- CC0 registry APIs (e.g. Poly Haven-style sources)
- Rust core + Svelte/TypeScript UI; Three.js only for editing preview, Godot 4.8-stable for Play/export truth.
- Command Bus transactions for every mutation; agent tools registered with fa/en names, cost estimate, and confirmation class.

- proptest-style property tests + golden files for this stage's data/output shapes.
- Screenshot capture from the real running artifact (editor/Play/export), never mockups or design renders.

## Requires/Ensures contracts
- Requires: all previous stages' acceptance evidence is green (pushed commit + green CI + PROGRESS); stage 05 does not start on a red base.
- Requires: IR schema version current; any schema change in this stage ships a migrator + golden files.
- Requires: every new asset/tool records source + licence; CC0 preferred, unknown licence flagged, never silent.
- Ensures: Every asset in a project has a provenance record; an asset without source+licence cannot pass the export gate unflagged.
- Ensures: every mutation is a Command Bus transaction — preview/Diff before broad or destructive changes, Undo restores the exact prior scene hash.
- Ensures: agent actions here are visible live (checklist), cost-capped, instantly stoppable, and delete/broad actions need user confirmation.
- Ensures: fa and en strings complete, human Persian (ZWNJ-correct), RTL layout verified; creator corner (Amin) untouched.
- Ensures: failure is atomic — a failed operation/import/export leaves the project at its prior hash with a fa/en explanation.
- Ensures: weak/balanced/ultra presets and hidden advanced settings stay consistent; weak-device budget for this stage is measured.

- Requires: agent tools for this stage are catalogued (name fa/en, inputs, cost estimate, confirmation class) before implementation.
- Ensures: no direct IR writes outside the Command Bus anywhere in this stage's code paths, UI or agent.
- Ensures: performance on the weak profile is measured and recorded; regressions beyond budget block acceptance.

## Property-based tests
- Invariant property: Every asset in a project has a provenance record; an asset without source+licence cannot pass the export gate unflagged.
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
- Stage-specific evidence: Import screenshots + provenance panel + export licence report sample.
- Screenshots from the real artifact (editor and, where relevant, Godot Play/exported build), fa and en where UI changed.
- Boot/export check where relevant: app boots clean; Play/export paths touched by this stage run standalone.
- Agent-path proof: the in-tool agent performs this stage's headline action visibly via Command Bus, with Diff + Undo shown.

- Weak-profile measurement (fps/frame time or operation timing) recorded in PROGRESS, not just a claim.
- Licence/provenance report regenerated and checked for anything this stage added (assets, fonts, libraries).

## Pitfalls
- Assets copied in with no licence record — legal risk at publish time.
- Unit/scale chaos: 100x giants or invisible models.
- Textures tagged sRGB/linear wrongly, washing out materials.
- Downloads that bypass Command Bus, so undo/agent-stop cannot revert them.
- Importing 8K textures by default and destroying weak-device performance.
- Reporting done from CI green alone without looking at the real artifact/screenshots as Amin would.
- Letting scope creep pull later-stage features in early, or quietly dropping locked constraints (engine, IR, Command Bus, fa/en, budgets).
- Hard-coding the unconfirmed Triadia name (or adding a suffix) into branding, paths, or export metadata.
- English-first copy with Persian translated afterwards; fa is a first-class authoring locale here.
