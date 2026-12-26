# Stage 55 — Mass testing matrix

- Status: not started (see `PROGRESS.md` row 55).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Test like users will break it: a broad matrix of devices, GPUs, OS versions, languages, project
types and agent tasks, with results recorded honestly — including failures.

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

- Matrix definition: OS, GPU tiers, Android devices, fa/en, presets, project archetypes
- Automated runs: golden, bot, export, migration, agent-task suites per cell
- Manual checklist for what automation cannot judge (feel, beauty, RTL reading)
- Results dashboard/report committed; known-issues list fa/en
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Prioritise weak hardware cells; they are the promise, not an edge case.
2. Agent task suite: fixed briefs scored by screenshot + checklist completion.
3. Export matrix: APK install/launch, PC builds launch, save/load.
4. Soak test: long session memory/leak watch on maker and exported game.
5. Accessibility flows re-run (stage 48) on matrix subset.
6. Failures become issues with repro seeds/screenshots, not anecdotes.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/validation-playtest.md
- Stages 37, 49, 50 suites
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Beta build from stage 54
- Testing suites from stages 49-50
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Every matrix cell has a recorded pass/fail, none silently skipped
- Known issues list matches actual failures
- Weak-tier cells pass budgets or have explicit waivers by Amin
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Matrix report completeness check in CI
- Seeded failure is reported, not hidden
- Re-running a cell reproduces verdict from seeds
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Matrix report with device/OS list and verdicts
- Known-issues fa/en draft
- PROGRESS row 55
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Testing only on the developer's strong machine
- Green matrix by quietly dropping failing cells
- Manual feel/beauty checks skipped for automation only
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
