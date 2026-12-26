# Stage 35 — Dialogue and localisation with RTL

- Status: not started (see `PROGRESS.md` row 35).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

A dialogue editor beginners understand (nodes, choices, conditions) plus full fa/en localisation for
the maker and for exported games, with correct RTL text shaping everywhere.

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

- Dialogue graph editor: lines, choices, conditions, variables, portraits
- String table system: keys, fa/en columns, missing-translation report
- RTL-correct rendering in editor, preview, Godot Play and exports
- Export/import translation files (CSV/JSON) for translators
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Define dialogue IR nodes; compile to Godot resources at export.
2. Implement text shaping checks: Arabic-script joining, bidi, numerals, punctuation.
3. Variable/condition system shared with visual scripting (stage 42) IR.
4. Live preview of dialogue in both languages and directions.
5. Missing/overflow detection: long German-style strings, tiny boxes.
6. Font pipeline: bundled fa-capable font with licence recorded.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- Svelte/TS graph UI; Rust core validation
- Godot export (skills/godot-export.md)
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- IR and export pipeline exist
- fa/en UI localisation framework from earlier stages
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Every user-visible string in an exported game can be localised
- RTL dialogue renders shaped and ordered correctly in Play and export
- Dialogue graph validation catches dead ends and missing targets
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Round-trip string table export/import is identity
- Random dialogue graphs: validator finds all unreachable nodes
- fa/en switch changes no gameplay state
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots: dialogue editor fa RTL, in-game dialogue fa and en
- Missing-translation report sample
- CI green; PROGRESS row 35
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Vertical letter-under-letter text bugs; unshaped Arabic script
- Hard-coded strings in templates
- Dialogue that only works in the editor, not the export
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
