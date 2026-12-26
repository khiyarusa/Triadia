# Stage 09 — Windows export, test APK, HARD screenshot stop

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
Real deliverables: a Windows build and a test Android APK from the slice — then a hard stop: Amin reviews
screenshots before stage 10 begins.
- Beginner-first: a first-time user reaches this stage's result without code and without their brain hanging.
- Agent parity: anything the user can do here, the in-tool agent can do visibly through the same Command Bus tools, with checklist, cost cap, and instant stop.
- Weak-device honesty: budgets for this stage are measured on the weak profile, not assumed.

## Output
- One-click Windows export: .exe + data, icon, version info, unsigned-build honesty note
- Android test APK: signed debug/test build, installable, touch controls stub working
- Export presets stored in IR (name, icon, version, graphics default, licence report)
- Export pipeline logs fa/en, failure guidance (missing templates, SDK) without dead ends
- Screenshot pack for Amin: editor, Play, Windows build, APK on device/emulator, fa/en
- Updated docs for this stage plus PROGRESS.md entry with evidence links (see Acceptance evidence).
- No placeholder, mock, TODO, or 'coming soon' surface counts as output.

- Evidence artifacts for this stage under docs/evidence/ (screenshots, logs, reports), referenced from PROGRESS.md.
- Renameable product-name constant only: tentative Triadia (no suffix) is unconfirmed, so no hard-coded branding in strings, icons, or export metadata.

## Exact work
1. Export via pinned Godot templates only; template version mismatch is a hard, explained error.
2. Windows: embed PCK option, icon from project, version from IR, output folder layout documented.
3. Android: export preset with package id, min SDK, orientation, touch input enabled; test signing clearly labelled.
4. Licence report generated into every export folder (assets + engine + fonts).
5. Export is a Command Bus-adjacent job: cancellable, logged, never mutates IR.
6. Clean-machine test: exported Windows build runs without editor/Godot installed.
7. APK installs and reaches slice gameplay; performance captured on a weak profile.
8. Build size report: what dominates (textures/models/audio) with optimization hints.
9. docs/EXPORT.md: presets, signing honesty (unsigned Windows, test APK), store path later.
10. HARD STOP: package screenshots + short fa summary for Amin; do not start stage 10 until he approves.
11. If Amin rejects visuals/feel, fix within stages 00-09 scope and re-present; no silent progression.
12. PROGRESS records the approval (or rejection + fixes) verbatim with date.

## Skill/tools
- Godot export presets + templates
- Android SDK/NDK test signing
- Windows packaging + icon/version resources
- Screenshot evidence packaging
- Rust core + Svelte/TypeScript UI; Three.js only for editing preview, Godot 4.8-stable for Play/export truth.
- Command Bus transactions for every mutation; agent tools registered with fa/en names, cost estimate, and confirmation class.

- proptest-style property tests + golden files for this stage's data/output shapes.
- Screenshot capture from the real running artifact (editor/Play/export), never mockups or design renders.

## Requires/Ensures contracts
- Requires: all previous stages' acceptance evidence is green (pushed commit + green CI + PROGRESS); stage 09 does not start on a red base.
- Requires: IR schema version current; any schema change in this stage ships a migrator + golden files.
- Requires: every new asset/tool records source + licence; CC0 preferred, unknown licence flagged, never silent.
- Ensures: Exported builds run standalone from IR alone; stage 10 does not start without Amin's recorded screenshot approval.
- Ensures: every mutation is a Command Bus transaction — preview/Diff before broad or destructive changes, Undo restores the exact prior scene hash.
- Ensures: agent actions here are visible live (checklist), cost-capped, instantly stoppable, and delete/broad actions need user confirmation.
- Ensures: fa and en strings complete, human Persian (ZWNJ-correct), RTL layout verified; creator corner (Amin) untouched.
- Ensures: failure is atomic — a failed operation/import/export leaves the project at its prior hash with a fa/en explanation.
- Ensures: weak/balanced/ultra presets and hidden advanced settings stay consistent; weak-device budget for this stage is measured.

- Requires: agent tools for this stage are catalogued (name fa/en, inputs, cost estimate, confirmation class) before implementation.
- Ensures: no direct IR writes outside the Command Bus anywhere in this stage's code paths, UI or agent.
- Ensures: performance on the weak profile is measured and recorded; regressions beyond budget block acceptance.

## Property-based tests
- Invariant property: Exported builds run standalone from IR alone; stage 10 does not start without Amin's recorded screenshot approval.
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
- Stage-specific evidence: Screenshot pack + export logs + Amin approval recorded in PROGRESS (hard gate).
- Screenshots from the real artifact (editor and, where relevant, Godot Play/exported build), fa and en where UI changed.
- Boot/export check where relevant: app boots clean; Play/export paths touched by this stage run standalone.
- HARD STOP: screenshot pack presented to Amin and his approval/rejection recorded verbatim before stage 10 starts.
- Agent-path proof: the in-tool agent performs this stage's headline action visibly via Command Bus, with Diff + Undo shown.

- Weak-profile measurement (fps/frame time or operation timing) recorded in PROGRESS, not just a claim.
- Licence/provenance report regenerated and checked for anything this stage added (assets, fonts, libraries).

## Pitfalls
- Calling an unsigned/test build 'release-ready'.
- Export that works only on the dev machine (missing DLLs/templates).
- Skipping the screenshot gate because CI is green — Amin's eye is the gate.
- APK that installs but cannot be played with touch.
- Licence report missing from the shipped folder.
- Reporting done from CI green alone without looking at the real artifact/screenshots as Amin would.
- Letting scope creep pull later-stage features in early, or quietly dropping locked constraints (engine, IR, Command Bus, fa/en, budgets).
- Hard-coding the unconfirmed Triadia name (or adding a suffix) into branding, paths, or export metadata.
- English-first copy with Persian translated afterwards; fa is a first-class authoring locale here.
