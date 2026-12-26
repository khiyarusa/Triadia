# Stage 33 — Asset library and CC0 browser

- Status: not started (see `PROGRESS.md` row 33).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

A built-in library browser where beginners find, preview and install free assets (models, textures,
sounds) with licence clarity, and the agent can do the same through tools — every install records
source, licence and hash.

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

- Library UI: search, filters (type, style, licence, size), 3D/audio preview
- Curated CC0-first sources list; non-CC0 clearly labelled with obligations
- One-click install into project with source+licence+hash record
- Agent tools: search_assets, preview_asset, install_asset (tier-gated)
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Define source registry format; pin source URLs and licence texts in SOURCES.md style.
2. Implement download with resume, checksum verification and size caps.
3. Normalise installed assets through model-import pipeline (glTF, scale, origin).
4. Show attribution requirements before install; block unknown-licence assets by default.
5. Cache previews; work offline with already-installed assets.
6. fa/en UI; Persian search synonyms for common asset terms.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/download-and-licence.md
- skills/model-import.md
- glTF Transform; KTX for textures
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stage 32 tiers/confirmation/audit exist
- Import pipeline from earlier stages works
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Every installed asset has source, licence and hash recorded
- Unknown-licence assets cannot be installed silently
- Installed asset appears identically in preview and Godot Play
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Install then remove returns project to prior hash (except audit)
- Corrupted download (hash mismatch) is rejected and cleaned
- Licence report (stage 53) lists exactly the installed set
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots: browse, preview, licence dialog, installed asset in scene
- Sample licence records in a test project
- CI green; PROGRESS row 33
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Scraping sources against their terms; hotlinking instead of downloading
- Huge downloads on weak connections without size warning
- Assets with wrong scale/origin flooding the scene
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
