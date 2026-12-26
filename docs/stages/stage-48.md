# Stage 48 — Accessibility

- Status: not started (see `PROGRESS.md` row 48).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Make the maker and its games usable by more people: remappable controls, subtitles, colour-blind-
safe options, scalable UI, reduced motion/flash, and screen-reader-friendly maker UI where feasible.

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

- Maker accessibility: keyboard navigation, focus visibility, UI scaling, contrast
- Game options template: remap, subtitles, colour filters, shake/flash reduction
- Accessibility checker: contrast, text size, flashing, subtitle coverage
- fa/en accessibility settings with plain descriptions
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Audit maker UI against keyboard-only and 200 percent zoom flows.
2. Subtitle system tied to dialogue (stage 35) with size/background options.
3. Colour-blind simulation preview for scenes and UI.
4. Photosensitivity guard: flash rate limits in effects/weather (stage 45).
5. Remapping stored per profile (stage 47), touch alternatives (stage 36).
6. Document honest limits (e.g. screen reader in exported 3D) in docs.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- Svelte/TS UI semantics; skills/validation-playtest.md
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stages 35-36, 47 features exist to make accessible
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Core maker flows completable keyboard-only
- Exported game options work without maker present
- Checker flags seeded violations in test scenes
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random UI themes: contrast checker verdict matches computed ratios
- Remap fuzz: no action left unbound without warning
- Flash limiter caps rate for random effect parameters
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Keyboard-only walkthrough video/notes; checker report sample
- Screenshots: subtitles, remap, colour filter fa/en
- CI green; PROGRESS row 48
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Accessibility as a settings page that changes nothing
- Subtitles missing for non-dialogue audio cues
- Claiming support that was never tested with real flows
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
