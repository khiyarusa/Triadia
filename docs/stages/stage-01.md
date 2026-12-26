# Stage 01 — IR schema and versioning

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
One intermediate representation is the single source of truth for editor preview, Godot codegen, agent tools,
and save files — versioned from the first commit.
- Beginner-first: a first-time user reaches this stage's result without code and without their brain hanging.
- Agent parity: anything the user can do here, the in-tool agent can do visibly through the same Command Bus tools, with checklist, cost cap, and instant stop.
- Weak-device honesty: budgets for this stage are measured on the weak profile, not assumed.

## Output
- ir crate: Project, Scene, Entity, Component, AssetRef, Material, Behavior, Variable, Timeline types
- Schema version constant + migration chain (vN -> vN+1) with golden-file tests
- Canonical JSON serialization (sorted keys, stable float formatting) for diffing and hashing
- Validation pass returning human fa/en errors with entity paths, never panics
- docs/IR.md: every type, field, unit (metres, degrees), and coordinate convention (Y-up, -Z forward)
- Updated docs for this stage plus PROGRESS.md entry with evidence links (see Acceptance evidence).
- No placeholder, mock, TODO, or 'coming soon' surface counts as output.

- Evidence artifacts for this stage under docs/evidence/ (screenshots, logs, reports), referenced from PROGRESS.md.
- Renameable product-name constant only: tentative Triadia (no suffix) is unconfirmed, so no hard-coded branding in strings, icons, or export metadata.

## Exact work
1. Define core types with serde; every entity has a stable UUID that survives rename, reparent, and export.
2. Define Transform (position/rotation quaternion/scale) with documented handedness matching Godot exactly.
3. Define AssetRef as content hash + registry id, never a raw filesystem path inside the IR.
4. Define component set v1: Mesh, Material, Light, Camera, Collider, RigidBody, Character, Behavior, Audio, Particle.
5. Canonical serialization: BTreeMap ordering, fixed float precision, no HashMap iteration leaks.
6. Content hash of a scene (blake3) used by Command Bus, parity checks, and agent Diff previews.
7. Migration framework: each version bump ships a migrator + before/after golden files.
8. Validation: dangling AssetRefs, duplicate UUIDs, NaN transforms, cycles in hierarchy — all reported, none panicking.
9. Property generators (proptest strategies) for arbitrary valid projects, reused by every later stage.
10. Fuzz target for the IR parser: arbitrary bytes must error cleanly, never crash or hang.
11. docs/IR.md written as the contract other stages code against; changes require an ADR.
12. Round-trip test corpus: hand-written scenes covering every component, committed as fixtures.

## Skill/tools
- serde + canonical JSON discipline
- proptest strategies for IR generation
- blake3 content hashing
- cargo-fuzz for parser robustness
- Rust core + Svelte/TypeScript UI; Three.js only for editing preview, Godot 4.8-stable for Play/export truth.
- Command Bus transactions for every mutation; agent tools registered with fa/en names, cost estimate, and confirmation class.

- proptest-style property tests + golden files for this stage's data/output shapes.
- Screenshot capture from the real running artifact (editor/Play/export), never mockups or design renders.

## Requires/Ensures contracts
- Requires: all previous stages' acceptance evidence is green (pushed commit + green CI + PROGRESS); stage 01 does not start on a red base.
- Requires: IR schema version current; any schema change in this stage ships a migrator + golden files.
- Requires: every new asset/tool records source + licence; CC0 preferred, unknown licence flagged, never silent.
- Ensures: serialize(parse(x)) is byte-identical to canonical(x) for every valid project; migration is lossless or explicitly reported.
- Ensures: every mutation is a Command Bus transaction — preview/Diff before broad or destructive changes, Undo restores the exact prior scene hash.
- Ensures: agent actions here are visible live (checklist), cost-capped, instantly stoppable, and delete/broad actions need user confirmation.
- Ensures: fa and en strings complete, human Persian (ZWNJ-correct), RTL layout verified; creator corner (Amin) untouched.
- Ensures: failure is atomic — a failed operation/import/export leaves the project at its prior hash with a fa/en explanation.
- Ensures: weak/balanced/ultra presets and hidden advanced settings stay consistent; weak-device budget for this stage is measured.

- Requires: agent tools for this stage are catalogued (name fa/en, inputs, cost estimate, confirmation class) before implementation.
- Ensures: no direct IR writes outside the Command Bus anywhere in this stage's code paths, UI or agent.
- Ensures: performance on the weak profile is measured and recorded; regressions beyond budget block acceptance.

## Property-based tests
- Invariant property: serialize(parse(x)) is byte-identical to canonical(x) for every valid project; migration is lossless or explicitly reported.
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
- Stage-specific evidence: Golden-file diffs and round-trip test output linked in PROGRESS.
- Screenshots from the real artifact (editor and, where relevant, Godot Play/exported build), fa and en where UI changed.
- Boot/export check where relevant: app boots clean; Play/export paths touched by this stage run standalone.
- Agent-path proof: the in-tool agent performs this stage's headline action visibly via Command Bus, with Diff + Undo shown.

- Weak-profile measurement (fps/frame time or operation timing) recorded in PROGRESS, not just a claim.
- Licence/provenance report regenerated and checked for anything this stage added (assets, fonts, libraries).

## Pitfalls
- Two sources of truth (editor state vs save format) drifting apart.
- Float formatting differences breaking hashes and Diff previews.
- Paths instead of content hashes — projects break when folders move.
- Schema changes without migrators, orphaning early user projects.
- Godot node names leaking into IR identity; renames must not break references.
- Reporting done from CI green alone without looking at the real artifact/screenshots as Amin would.
- Letting scope creep pull later-stage features in early, or quietly dropping locked constraints (engine, IR, Command Bus, fa/en, budgets).
- Hard-coding the unconfirmed Triadia name (or adding a suffix) into branding, paths, or export metadata.
- English-first copy with Persian translated afterwards; fa is a first-class authoring locale here.
