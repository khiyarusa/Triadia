# Stage 50 — Screenshot parity and golden tests (full)

- Status: not started (see `PROGRESS.md` row 50).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Lock in visual truth: a full golden-screenshot suite comparing Three.js preview, Godot Play and
exported builds across presets and languages, so 'looks right' is measured, not hoped.

Locked rules that bind this stage (verbatim, see `MASTER-PROMPT.md`):
- Godot (MIT) is the engine/export runtime — not built from scratch.
- Rust core; Svelte/TypeScript UI only.
- Three.js preview plus Godot Play/export; one single IR is the source of truth.
- All mutations go through the Command Bus with preview, Diff and Undo.
- The in-tool agent has many tools: procedural generation, download of CC0/licensed assets, and install — tier-gated and confirmed where required.
- Every downloaded/installed item records source, licence and hash.
- Graphics presets exist and weak-system budgets are respected.
- Persian (fa, RTL) and English (en, LTR) throughout maker and exported games.
- Tentative name: Triadia, no suffix, unconfirmed — never add a suffix such as Studio.

## Output

- Golden scene set: materials, water/weather, dialogue RTL, touch UI, agent-built scene
- Parity matrix: preview vs Play vs export, weak/medium/high, fa/en
- Diff tooling with tolerance rules and human review flow for intentional changes
- CI gate with artefact screenshots on failure
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Fixed cameras, seeds, time-of-day and animation frames for determinism.
2. Perceptual diff thresholds documented; text/RTL regions stricter.
3. Golden update requires explicit approval commit, never auto-blessed in CI.
4. Cover stages 44-49 features plus core slice scenes.
5. Storage discipline: goldens compressed, sizes tracked.
6. Failure report shows side-by-side and diff heatmap in fa/en summary.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/validation-playtest.md
- Three.js; Godot headless rendering; FFmpeg if frame extraction needed
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stages 44-49 features; stage 31 screenshot loop
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Intentional visual change cannot merge without golden review
- Preview/Play/export parity measured for every golden scene
- RTL/fa goldens included, not only en
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Same scene rendered twice diffs below noise floor
- Seeded visual break (moved light) is caught
- Golden manifest hash matches committed images
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Parity report with side-by-sides committed as CI artefact
- Example caught-regression demonstration
- CI green; PROGRESS row 50
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Goldens auto-updated until they mean nothing
- Only testing the strongest preset/language
- Flaky goldens ignored instead of made deterministic
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
