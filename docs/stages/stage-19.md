# Stage 19 — Combat, health, weapons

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
Satisfying combat basics: health, damage types, melee and ranged weapons, hit feedback — all card/sentence
tunable.
- Beginner-first: a first-time user reaches this stage's result without code and without their brain hanging.
- Agent parity: anything the user can do here, the in-tool agent can do visibly through the same Command Bus tools, with checklist, cost cap, and instant stop.
- Weak-device honesty: budgets for this stage are measured on the weak profile, not assumed.

## Output
- Health/armor system: damage types, resistances, regeneration, death/respawn hooks
- Weapons: melee swing, hitscan gun, projectile, bow stub; ammo/reload, spread, recoil data
- Hit feedback: hitstop stub, camera shake, damage numbers, hit flash, sound hooks
- Enemy combat integration: attack ranges, cooldowns, telegraphs
- Pickups: health, ammo, weapon swap; inventory-lite hooks for stage 24
- Updated docs for this stage plus PROGRESS.md entry with evidence links (see Acceptance evidence).
- No placeholder, mock, TODO, or 'coming soon' surface counts as output.

- Evidence artifacts for this stage under docs/evidence/ (screenshots, logs, reports), referenced from PROGRESS.md.
- Renameable product-name constant only: tentative Triadia (no suffix) is unconfirmed, so no hard-coded branding in strings, icons, or export metadata.

## Exact work
1. Damage pipeline as data: source, type, amount, crit chance — cards can intercept (on damaged).
2. Weapon IR component with tuned presets (pistol, rifle, sword, bow) and CC0 model/audio hooks.
3. Hit detection: raycast vs projectile rules, friendly-fire toggle, physics-layer correctness.
4. Feedback budget: particles/shake scaled by graphics preset, accessibility toggle for shake/flash.
5. Agent combat tools: equip archetypes, balance numbers, simulate DPS table.
6. Balance sheet view: DPS/time-to-kill table generated from weapon/enemy data.
7. Death handling: ragdoll stub or animation, loot drop table hook, respawn rules.
8. docs/COMBAT.md: damage model, weapon catalogue, feedback rules.
9. Evidence: combat arena screenshots + DPS table + Play clip frames.
10. Controller + mouse/keyboard + touch fire controls verified.
11. Weak-preset combat scene fps captured.
12. No gore defaults: family-friendly hit feedback, optional intensity setting.

## Skill/tools
- Hitscan/projectile ballistics basics
- Damage-type system design
- Game-feel feedback techniques
- Balance simulation tables
- Rust core + Svelte/TypeScript UI; Three.js only for editing preview, Godot 4.8-stable for Play/export truth.
- Command Bus transactions for every mutation; agent tools registered with fa/en names, cost estimate, and confirmation class.

- proptest-style property tests + golden files for this stage's data/output shapes.
- Screenshot capture from the real running artifact (editor/Play/export), never mockups or design renders.

## Requires/Ensures contracts
- Requires: all previous stages' acceptance evidence is green (pushed commit + green CI + PROGRESS); stage 19 does not start on a red base.
- Requires: IR schema version current; any schema change in this stage ships a migrator + golden files.
- Requires: every new asset/tool records source + licence; CC0 preferred, unknown licence flagged, never silent.
- Ensures: Damage math matches the balance sheet exactly in simulation tests; weapon presets behave identically in preview stats and Play.
- Ensures: every mutation is a Command Bus transaction — preview/Diff before broad or destructive changes, Undo restores the exact prior scene hash.
- Ensures: agent actions here are visible live (checklist), cost-capped, instantly stoppable, and delete/broad actions need user confirmation.
- Ensures: fa and en strings complete, human Persian (ZWNJ-correct), RTL layout verified; creator corner (Amin) untouched.
- Ensures: failure is atomic — a failed operation/import/export leaves the project at its prior hash with a fa/en explanation.
- Ensures: weak/balanced/ultra presets and hidden advanced settings stay consistent; weak-device budget for this stage is measured.

- Requires: agent tools for this stage are catalogued (name fa/en, inputs, cost estimate, confirmation class) before implementation.
- Ensures: no direct IR writes outside the Command Bus anywhere in this stage's code paths, UI or agent.
- Ensures: performance on the weak profile is measured and recorded; regressions beyond budget block acceptance.

## Property-based tests
- Invariant property: Damage math matches the balance sheet exactly in simulation tests; weapon presets behave identically in preview stats and Play.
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
- Stage-specific evidence: Arena screenshots + DPS table + fps capture.
- Screenshots from the real artifact (editor and, where relevant, Godot Play/exported build), fa and en where UI changed.
- Boot/export check where relevant: app boots clean; Play/export paths touched by this stage run standalone.
- Agent-path proof: the in-tool agent performs this stage's headline action visibly via Command Bus, with Diff + Undo shown.

- Weak-profile measurement (fps/frame time or operation timing) recorded in PROGRESS, not just a claim.
- Licence/provenance report regenerated and checked for anything this stage added (assets, fonts, libraries).

## Pitfalls
- Weapons that feel like pea-shooters (no feedback).
- Damage numbers in code, invisible to balancing.
- Hit detection through walls / friendly-fire surprises.
- Shake/flash with no accessibility off-switch.
- Combat that only works for FPS, breaking third-person.
- Reporting done from CI green alone without looking at the real artifact/screenshots as Amin would.
- Letting scope creep pull later-stage features in early, or quietly dropping locked constraints (engine, IR, Command Bus, fa/en, budgets).
- Hard-coding the unconfirmed Triadia name (or adding a suffix) into branding, paths, or export metadata.
- English-first copy with Persian translated afterwards; fa is a first-class authoring locale here.
