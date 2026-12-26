# Stage 02 — Command Bus: transactions, undo, preview/Diff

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
Every mutation — human click or agent tool call — flows through one transactional Command Bus with preview,
Diff, undo/redo, and atomic failure.
- Beginner-first: a first-time user reaches this stage's result without code and without their brain hanging.
- Agent parity: anything the user can do here, the in-tool agent can do visibly through the same Command Bus tools, with checklist, cost cap, and instant stop.
- Weak-device honesty: budgets for this stage are measured on the weak profile, not assumed.

## Output
- command-bus crate: Command enum covering all IR mutations, each with inverse
- Transaction API: begin, stage commands, preview Diff, commit or rollback atomically
- Undo/redo stack with grouping (one drag = one undo step) and depth cap
- Diff renderer data: added/removed/changed entities and fields, fa/en labels
- Audit log: who (user/agent), what, when, cost (agent), reversible flag
- Updated docs for this stage plus PROGRESS.md entry with evidence links (see Acceptance evidence).
- No placeholder, mock, TODO, or 'coming soon' surface counts as output.

- Evidence artifacts for this stage under docs/evidence/ (screenshots, logs, reports), referenced from PROGRESS.md.
- Renameable product-name constant only: tentative Triadia (no suffix) is unconfirmed, so no hard-coded branding in strings, icons, or export metadata.

## Exact work
1. Define Command as a closed enum; no direct IR mutation API is exposed outside the bus.
2. Each command computes its inverse at apply time from pre-state, not from assumptions.
3. Transactions stage on a cloned IR; commit swaps atomically; any error rolls back everything.
4. Preview returns a structured Diff (entities/fields) the UI renders before the user confirms.
5. Undo/redo across transactions, with coalescing rules for continuous gestures (move, sculpt, paint).
6. Broad/destructive commands (delete many, replace scene, bulk re-material) are flagged requires_confirmation.
7. Agent commands carry actor + tool name + token cost into the audit log; user commands carry actor=user.
8. Instant-stop hook: cancelling an in-flight agent transaction leaves IR exactly at pre-transaction hash.
9. Persistence: undo history is session-only; audit log persists in the project folder.
10. Concurrency rule: one writer at a time; UI edits during agent transaction queue or reject with fa/en message.
11. Benchmark: 10k commands apply+undo within budget on a weak-device profile.
12. docs/COMMANDS.md cataloguing every command, its inverse, and confirmation class.

## Skill/tools
- Command/inverse design in Rust
- Structured diffing over canonical IR
- Coalescing continuous gestures
- Audit-log design with cost attribution
- Rust core + Svelte/TypeScript UI; Three.js only for editing preview, Godot 4.8-stable for Play/export truth.
- Command Bus transactions for every mutation; agent tools registered with fa/en names, cost estimate, and confirmation class.

- proptest-style property tests + golden files for this stage's data/output shapes.
- Screenshot capture from the real running artifact (editor/Play/export), never mockups or design renders.

## Requires/Ensures contracts
- Requires: all previous stages' acceptance evidence is green (pushed commit + green CI + PROGRESS); stage 02 does not start on a red base.
- Requires: IR schema version current; any schema change in this stage ships a migrator + golden files.
- Requires: every new asset/tool records source + licence; CC0 preferred, unknown licence flagged, never silent.
- Ensures: apply(cmd) then apply(inverse(cmd)) restores the exact pre-command scene hash; a failed transaction changes nothing.
- Ensures: every mutation is a Command Bus transaction — preview/Diff before broad or destructive changes, Undo restores the exact prior scene hash.
- Ensures: agent actions here are visible live (checklist), cost-capped, instantly stoppable, and delete/broad actions need user confirmation.
- Ensures: fa and en strings complete, human Persian (ZWNJ-correct), RTL layout verified; creator corner (Amin) untouched.
- Ensures: failure is atomic — a failed operation/import/export leaves the project at its prior hash with a fa/en explanation.
- Ensures: weak/balanced/ultra presets and hidden advanced settings stay consistent; weak-device budget for this stage is measured.

- Requires: agent tools for this stage are catalogued (name fa/en, inputs, cost estimate, confirmation class) before implementation.
- Ensures: no direct IR writes outside the Command Bus anywhere in this stage's code paths, UI or agent.
- Ensures: performance on the weak profile is measured and recorded; regressions beyond budget block acceptance.

## Property-based tests
- Invariant property: apply(cmd) then apply(inverse(cmd)) restores the exact pre-command scene hash; a failed transaction changes nothing.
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
- Stage-specific evidence: Hash-equality undo test output and a Diff screenshot (fa + en) in evidence.
- Screenshots from the real artifact (editor and, where relevant, Godot Play/exported build), fa and en where UI changed.
- Boot/export check where relevant: app boots clean; Play/export paths touched by this stage run standalone.
- Agent-path proof: the in-tool agent performs this stage's headline action visibly via Command Bus, with Diff + Undo shown.

- Weak-profile measurement (fps/frame time or operation timing) recorded in PROGRESS, not just a claim.
- Licence/provenance report regenerated and checked for anything this stage added (assets, fonts, libraries).

## Pitfalls
- Agent writing IR directly, bypassing undo and confirmation.
- Undo that restores 'approximately' — hash must match exactly.
- Confirmation dialogs for trivial edits (annoyance) or none for bulk deletes (danger).
- Diffs that show raw JSON instead of human fa/en entity/field changes.
- Unbounded undo history eating RAM on weak devices.
- Reporting done from CI green alone without looking at the real artifact/screenshots as Amin would.
- Letting scope creep pull later-stage features in early, or quietly dropping locked constraints (engine, IR, Command Bus, fa/en, budgets).
- Hard-coding the unconfirmed Triadia name (or adding a suffix) into branding, paths, or export metadata.
- English-first copy with Persian translated afterwards; fa is a first-class authoring locale here.
