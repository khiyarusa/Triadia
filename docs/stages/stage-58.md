# Stage 58 — Release candidate and fa/en documentation

- Status: not started (see `PROGRESS.md` row 58).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Freeze features, write the documentation users actually get (fa and en), and produce a release
candidate that only gets bug fixes — with the full test matrix re-run on the candidate.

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

- User docs fa/en: getting started, tutorials, agent guide, export guides, FAQ, troubleshooting
- Release candidate builds for all targets with checksums
- Feature freeze rules and RC bug triage process
- Known-issues and system-requirements pages fa/en
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Docs written from real flows; every tutorial executed step-by-step on RC.
2. Screenshots in docs from RC build, fa and en versions.
3. Licence/credits final check (stage 53); SOURCES.md pins re-verified.
4. Full matrix re-run (stage 55) on RC; failures triaged fix-or-document.
5. Migration from beta projects tested (stage 40).
6. Support/feedback route confirmed with Amin.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/godot-export.md
- skills/validation-playtest.md
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stage 57 polish approved
- Stage 54 update channel ready
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- RC differs from beta only by fixes, docs and version
- Every doc tutorial verified on the RC build
- Known issues match matrix results exactly
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Doc link/asset checker passes fa/en
- RC project migration identity for golden projects
- Checksum manifest matches artefacts
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- RC artefact list with checksums; docs index fa/en
- Matrix re-run report on RC
- PROGRESS row 58
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- New features sneaking into RC
- Docs describing planned behaviour, not shipped behaviour
- en docs polished, fa docs machine-translated leftovers
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
