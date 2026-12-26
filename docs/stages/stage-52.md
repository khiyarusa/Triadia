# Stage 52 — Onboarding and sample gallery

- Status: not started (see `PROGRESS.md` row 52).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

First five minutes decide everything: guided onboarding in fa/en, sample projects to remix, and
templates that show what is possible — lively, not a dry manual.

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

- Onboarding flow: make a tiny game in minutes, skippable, resumable
- Sample gallery: several complete mini-games (platformer, racer, puzzle, story) with licences
- Remix flow: open sample as my project with assets/licences intact
- Contextual tips tied to what the user is doing; agent offers help, never nags
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Samples built with the maker itself; bot-tested (stage 49) and golden-tested (stage 50).
2. Each sample teaches one system (dialogue, weather, destructibles, touch).
3. fa/en text and RTL layouts reviewed by reading, not just rendering.
4. Weak-preset performance verified for every sample.
5. Creator corner present discreetly (stage 53).
6. Onboarding analytics: none by default; local completion state only.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/validation-playtest.md
- All prior feature stages as sample material
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Core maker complete enough to build samples with it
- Stages 49-50 testing
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- New user reaches a playable result in onboarding without external help
- Every sample opens, plays and exports on weak preset
- Remix preserves licence records
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Sample projects pass bot + golden suites in CI
- Onboarding state resume identity
- Missing-translation report empty for onboarding/gallery
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots/video of onboarding fa and en
- Gallery screenshots with sample list and licences
- CI green; PROGRESS row 52
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Samples made by hand outside the maker that users cannot reproduce
- Onboarding as a wall of text
- Samples that melt weak systems
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
