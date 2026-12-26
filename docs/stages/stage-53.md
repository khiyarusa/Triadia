# Stage 53 — Creator corner, credits and licence report

- Status: not started (see `PROGRESS.md` row 53).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

A discreet creator corner about Amin in the maker (and optionally in exported games), plus automatic
credits and a licence report covering Godot, tools, assets and fonts — correct and complete.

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

- Creator corner: discreet, lively, fa/en, links only as Amin approves
- Credits generator for exported games from asset/tool records
- Licence report export (human-readable + machine-readable) per project
- Third-party notices bundle for maker itself (Godot MIT and all pinned tools)
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Collect licence records from stages 33/41/52 and tool pins from SOURCES.md.
2. Verify each licence text/version at build time; fail release if missing.
3. Creator corner content approved by Amin; no invented biography.
4. Exported-game credits screen template fa/en RTL-correct.
5. Attribution obligations (e.g. CC-BY) surfaced before export, not after.
6. Report diff: adding/removing asset updates report exactly.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/download-and-licence.md
- SOURCES.md as source of truth
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Asset/plugin licence records exist
- SOURCES.md pins verified at stage 00 and kept current
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Licence report lists exactly the third-party content in the build
- No asset ships without source+licence+hash record
- Creator corner matches Amin-approved content verbatim
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random install/remove sequences: report equals installed set
- Missing licence record blocks export with clear message
- Report export/import round-trip stable
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots: creator corner, credits screen fa/en
- Sample licence report committed
- CI green; PROGRESS row 53
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Credits forgotten until after release
- Invented creator details or unapproved links
- Licence report that omits fonts/templates/tools
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
