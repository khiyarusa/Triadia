# Stage 00 — Skeleton, CI, pinned Godot and templates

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
A runnable empty editor shell on a reproducible foundation, with every external binary pinned, licensed, and
verifiable before any feature work begins.
- Beginner-first: a first-time user reaches this stage's result without code and without their brain hanging.
- Agent parity: anything the user can do here, the in-tool agent can do visibly through the same Command Bus tools, with checklist, cost cap, and instant stop.
- Weak-device honesty: budgets for this stage are measured on the weak profile, not assumed.

## Output
- Cargo workspace: ir, command-bus, codegen, asset-pipeline, agent-tools, app-shell crates
- Svelte/TypeScript editor app that boots to a branded empty state (fa/en toggle present)
- Pinned Godot 4.8-stable binary + export templates, checksum-verified at install and in CI
- LICENSES.md inventory for Godot (MIT), Three.js, Rust crates, npm packages, fonts, icons
- CI pipeline: fmt, clippy, cargo test, svelte-check, vitest, licence scan, Windows build artifact
- Updated docs for this stage plus PROGRESS.md entry with evidence links (see Acceptance evidence).
- No placeholder, mock, TODO, or 'coming soon' surface counts as output.

- Evidence artifacts for this stage under docs/evidence/ (screenshots, logs, reports), referenced from PROGRESS.md.
- Renameable product-name constant only: tentative Triadia (no suffix) is unconfirmed, so no hard-coded branding in strings, icons, or export metadata.

## Exact work
1. Create the Cargo workspace with the crate boundaries above; no crate may depend upward (UI never reaches into codegen internals).
2. Pin Rust toolchain via rust-toolchain.toml and Node via .nvmrc/volta; record exact versions in docs/TOOLCHAIN.md.
3. Vendor a download script for Godot 4.8-stable + export templates that verifies SHA-256 before unpacking; never fetch 'latest'.
4. Write LICENSES.md generation from cargo-deny / license-checker output; CI fails on unknown or copyleft-incompatible licences.
5. Set up GitHub Actions: lint, unit tests, licence scan, Windows artifact build, cache keyed on lockfiles.
6. Scaffold Svelte app with fa (RTL) and en (LTR) i18n plumbing, Vazirmatn font bundled locally, no web-font fetch at runtime.
7. Add the discreet creator corner (Amin) component, present from day one, fa/en, no AI-sounding copy.
8. Add PROGRESS.md, docs/DECISIONS.md (ADR log), and the stage-evidence folder convention docs/evidence/stage-XX/.
9. Add crash-safe app data dirs (projects, cache, logs) with versioned layout and a first-run migration stub.
10. Add structured logging (tracing) with a user-visible log viewer stub and redaction of API keys by construction.
11. Add a headless smoke test: app boots, creates a blank project, saves, reopens, exits 0.
12. Tag the skeleton commit; record Godot version string output in PROGRESS as pinning evidence.

## Skill/tools
- cargo-deny / cargo-about for licence inventory
- GitHub Actions matrix + artifact upload
- SHA-256 verification in the fetch script
- SvelteKit/Vite scaffolding with RTL-aware CSS logical properties
- Rust core + Svelte/TypeScript UI; Three.js only for editing preview, Godot 4.8-stable for Play/export truth.
- Command Bus transactions for every mutation; agent tools registered with fa/en names, cost estimate, and confirmation class.

- proptest-style property tests + golden files for this stage's data/output shapes.
- Screenshot capture from the real running artifact (editor/Play/export), never mockups or design renders.

## Requires/Ensures contracts
- Requires: empty repository, pinned toolchain decisions recorded, Amin's locked constraints above acknowledged in docs/DECISIONS.md.
- Requires: IR schema version current; any schema change in this stage ships a migrator + golden files.
- Requires: every new asset/tool records source + licence; CC0 preferred, unknown licence flagged, never silent.
- Ensures: Re-running setup on a clean machine yields byte-identical pinned binaries (checksum match) or a hard failure, never a silent substitution.
- Ensures: every mutation is a Command Bus transaction — preview/Diff before broad or destructive changes, Undo restores the exact prior scene hash.
- Ensures: agent actions here are visible live (checklist), cost-capped, instantly stoppable, and delete/broad actions need user confirmation.
- Ensures: fa and en strings complete, human Persian (ZWNJ-correct), RTL layout verified; creator corner (Amin) untouched.
- Ensures: failure is atomic — a failed operation/import/export leaves the project at its prior hash with a fa/en explanation.
- Ensures: weak/balanced/ultra presets and hidden advanced settings stay consistent; weak-device budget for this stage is measured.

- Requires: agent tools for this stage are catalogued (name fa/en, inputs, cost estimate, confirmation class) before implementation.
- Ensures: no direct IR writes outside the Command Bus anywhere in this stage's code paths, UI or agent.
- Ensures: performance on the weak profile is measured and recorded; regressions beyond budget block acceptance.

## Property-based tests
- Invariant property: Re-running setup on a clean machine yields byte-identical pinned binaries (checksum match) or a hard failure, never a silent substitution.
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
- Stage-specific evidence: CI run URL + Windows artifact name + Godot --version output pasted into PROGRESS.
- Screenshots from the real artifact (editor and, where relevant, Godot Play/exported build), fa and en where UI changed.
- Boot/export check where relevant: app boots clean; Play/export paths touched by this stage run standalone.
- Agent-path proof: the in-tool agent performs this stage's headline action visibly via Command Bus, with Diff + Undo shown.

- Weak-profile measurement (fps/frame time or operation timing) recorded in PROGRESS, not just a claim.
- Licence/provenance report regenerated and checked for anything this stage added (assets, fonts, libraries).

## Pitfalls
- Fetching Godot 'latest' or an unpinned template — breaks reproducibility and export parity later.
- Letting npm/cargo licences go unrecorded until release, when a copyleft surprise blocks shipping.
- Building an engine from scratch 'for control' — explicitly forbidden; Godot is the engine.
- Web fonts or CDN assets that fail offline in Iran.
- CI that only builds, never boots the app — a green pipeline over a dead shell.
- Reporting done from CI green alone without looking at the real artifact/screenshots as Amin would.
- Letting scope creep pull later-stage features in early, or quietly dropping locked constraints (engine, IR, Command Bus, fa/en, budgets).
- Hard-coding the unconfirmed Triadia name (or adding a suffix) into branding, paths, or export metadata.
- English-first copy with Persian translated afterwards; fa is a first-class authoring locale here.
