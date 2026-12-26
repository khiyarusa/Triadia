# Stage 40 — Project packaging and migration

- Status: not started (see `PROGRESS.md` row 40).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Projects must survive time: versioned project format, safe migrations between maker versions,
portable project bundles, and backups before anything risky.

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

- Project format versioning with migration chain and tests per version
- Portable bundle export/import (project + assets + licence records)
- Automatic backup before migration/update; restore UI
- Corruption detection and repair report
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Define format version in IR header; every breaking change adds a migration.
2. Golden projects from each released version migrate and open in CI.
3. Bundle includes source+licence+hash records; secrets/keys excluded by design.
4. Atomic writes: crash mid-save never destroys the last good project.
5. Downgrade honesty: newer project in older maker shows clear fa/en message.
6. Storage audit: cache vs project data separation, cleanup tool.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- Rust core serialisation; skills/validation-playtest.md
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- IR and asset records stable from earlier stages
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Any released-version project opens in current maker via migrations
- Bundle import reproduces the project hash exactly
- Failed migration leaves original untouched and backup restorable
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random IR fuzz: save/load identity
- Migration chain composition equals direct migration
- Crash-injection during save keeps a valid project
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Migration test report across golden versions
- Bundle export/import demo with hash match
- CI green; PROGRESS row 40
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Silent format breaks stranding user projects
- Bundles leaking API keys or signing keys
- Backups that are never test-restored
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
