# Stage 34 — Procedural generation: city, forest, rooms

- Status: not started (see `PROGRESS.md` row 34).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

One-click and agent-driven procedural generation so a beginner gets a living place instantly: city
blocks, forest, interior rooms — seeded, editable afterwards, and light enough for weak systems.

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

- Generators: city (roads, blocks, buildings), forest (trees, rocks, paths), rooms (walls, doors, furniture)
- Seed + parameter UI in fa/en; regenerate, lock parts, hand-edit after
- Agent tools: generate_city/forest/rooms with the same parameters
- Performance presets baked in (instance counts per graphics preset)
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Implement generators in Rust core emitting IR entities, not baked meshes only.
2. Use instancing/multimesh for repeated props; share materials.
3. Deterministic seeds: same seed+params = same layout, on every platform.
4. Collision and navigation data generated alongside visuals.
5. Respect weak budget: entity/triangle caps per preset with clear warnings.
6. Each generated batch is one undoable Command Bus transaction with Diff preview.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/procedural-generation.md
- skills/optimization-lod.md
- Rust core; Three.js preview; Godot Play
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- IR entities, instancing and Command Bus exist
- Stage 31 agent tools can call generators
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Generated content is fully editable entity-by-entity after generation
- Seed determinism holds across preview and export
- Caps per graphics preset are never exceeded silently
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Same seed twice yields identical scene hash
- Undo of a generation restores exact prior hash
- Entity count stays within preset cap for random parameters
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots: city, forest, room at low and high presets with FPS overlay
- Seed determinism test output in CI
- PROGRESS row 34
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Pretty but uneditable baked geometry
- Generation that melts weak GPUs/phones
- Randomness without seeds — user cannot reproduce a liked result
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
