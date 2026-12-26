# Stage 49 — Automated playtest bots

- Status: not started (see `PROGRESS.md` row 49).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Bots that play the game so beginners find broken levels before friends do: navigation bots, random-
input fuzzers, and goal-seeking testers with readable reports and replays.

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

- Bot types: wander/explore, goal-seek, random-input fuzzer, regression replay
- Report: stuck points, unreachable areas, deaths, soft-locks, FPS dips with screenshots
- Deterministic seeds and replay files
- Agent integration: agent runs bots, reads report, proposes fixes via Diff
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Bots drive real input actions in Godot Play headless where possible.
2. Navigation mesh usage; fallback exploration when no navmesh.
3. Soft-lock detection: no progress + no death for T seconds.
4. Report in fa/en plain language with map markers.
5. CI mode: template games bot-tested on every change.
6. Budget: bot runs time-boxed; weak-system FPS recorded separately.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/validation-playtest.md
- Godot headless; Rust core orchestration
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Play mode, navigation, stage 37 profiler
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Bot findings reproduce from seed+replay
- Report markers point at real scene locations
- Bots never modify the project; fixes go through Command Bus
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Seeded bot run twice yields same findings
- Injected soft-lock in test level is detected
- Replay of recorded inputs reaches same end state (within physics tolerance)
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Bot report sample with screenshots and map markers
- CI bot run on template games
- PROGRESS row 49
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Bots that only work in the editor, not exported builds
- Reports full of jargon no beginner can act on
- Non-deterministic findings nobody can reproduce
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
