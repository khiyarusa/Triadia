# Stage 31 — Agent scene tools and vision screenshot loop

- Status: not started (see `PROGRESS.md` row 31).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Give the agent many precise scene tools (place, move, rotate, scale, material, light, camera,
terrain, spawn) plus a vision loop: render a screenshot, look at it, compare with the goal, and fix
— visibly, on the live map/canvas.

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

- Typed tool registry with JSON schemas, fa/en descriptions and examples
- Scene tools operating only through the Command Bus (preview/Diff/Undo)
- Screenshot capture from Three.js preview and Godot Play at fixed viewpoints
- Vision loop: capture, critique checklist, corrective commands, re-capture, stop rules
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Define each tool schema with units (metres, degrees), ranges and error codes.
2. Implement tools in Rust core; UI and agent call the identical command path.
3. Add viewpoint presets (top, front, player-eye, orbit) for repeatable screenshots.
4. Implement the loop with max iterations, budget cap and user-visible progress.
5. Record every tool call, screenshot hash and decision in the audit log (stage 32).
6. Golden-scene test: agent builds a small room from a text brief within budget.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/agent-tool-design.md
- skills/validation-playtest.md
- Three.js preview; Godot Play for final view
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stage 30 plan/checklist approved-flow exists
- Preview renders the IR scene deterministically
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Every tool call is previewable, diffable and undoable
- Vision loop always terminates (iteration + cost caps)
- Screenshots correspond to the IR state they claim to show
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random tool sequences then undo-all returns the initial scene hash
- Out-of-range arguments are rejected, never clamped silently
- Same IR + viewpoint yields pixel-stable screenshot (tolerance documented)
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Before/after screenshots of an agent-built scene from a text brief
- Tool registry listing with schemas in repo docs
- CI green; PROGRESS row 31
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Agent inventing assets/data instead of procedural or licensed sources
- Vision loop thrashing or spending without caps
- Tools bypassing the Command Bus for speed
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
