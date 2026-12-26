# Stage 37 — Profiler and weak-system budgets

- Status: not started (see `PROGRESS.md` row 37).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Prove the maker and its games stay light: built-in profiler, per-preset budgets (triangles, draw
calls, texture memory, entities), and plain-language fixes when a scene is too heavy.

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

- Profiler overlay: FPS, frame time, draw calls, triangles, texture MB, entity count
- Budget definitions per graphics preset (weak/medium/high) with traffic lights
- One-click fixes: LOD, texture resize/compress, instancing, light limits
- Budget report in fa/en a beginner can act on
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Instrument Rust core, Three.js preview and Godot Play with the same metrics.
2. Define budgets from weak target hardware; document numbers in docs.
3. Warnings at authoring time, not only at export.
4. Auto-fix actions go through Command Bus with Diff/Undo.
5. Regression scenes: fixed benchmark projects tracked in CI.
6. Export gate: warn (not silently block) when over budget for chosen preset.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/optimization-lod.md
- skills/validation-playtest.md
- meshoptimizer; KTX; glTF Transform
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Graphics presets exist
- Benchmark scenes available
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Profiler numbers match between preview and Play within documented tolerance
- Over-budget scenes always surface a specific, actionable warning
- Auto-fixes are undoable and never delete user content silently
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random scenes: budget verdict equals independent recount
- Auto-fix then undo restores scene hash
- Benchmark regression beyond threshold fails CI
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Profiler screenshots at each preset on a heavy scene
- Budget table committed in docs with rationale
- CI green; PROGRESS row 37
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- FPS counter only, no actionable cause
- Budgets so loose weak phones still melt
- Optimisations that visibly ruin the look without telling the user
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
