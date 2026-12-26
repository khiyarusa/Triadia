# Stage 42 — Visual scripting graph

- Status: not started (see `PROGRESS.md` row 42).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Behaviour without code: an event/action graph (when player touches coin, add score, play sound) that
beginners read like sentences, compiling to the same IR the agent and code path use.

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

- Node graph editor: events, conditions, actions, variables, timers
- Sentence view: graph also readable as fa/en plain sentences
- Live debug: highlight firing nodes during Play
- Agent can read/write graph via tools with Diff preview
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Define behaviour IR shared with dialogue (stage 35) and code escape hatch (stage 43).
2. Compile graph to Godot scripts/resources at export; parity tests Play vs export.
3. Type-safe pins; invalid connections impossible, not just warned.
4. Undo/redo, copy/paste subgraphs, reusable behaviour templates.
5. Performance guard: per-frame node budget with profiler link (stage 37).
6. fa/en node names and sentence generation, RTL graph layout option.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- Svelte/TS graph UI; Rust core validation
- skills/validation-playtest.md
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- IR entities/events exist
- Play mode with debug channel
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Graph behaviour identical in preview, Play and export
- Every graph is explainable as sentences in fa and en
- Invalid graphs cannot be saved as runnable
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random graphs: compiler never crashes; validator catches type errors
- Graph-to-sentence-to-graph round-trip preserves semantics
- Undo-all after graph edits restores hash
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots: graph + sentence view fa/en, debug highlight in Play
- Template behaviours demo video/GIF
- CI green; PROGRESS row 42
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Spaghetti graphs with no sentence view
- Graph that works in editor but compiles differently on export
- Nodes named in programmer jargon only
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
