# Stage 43 — Code escape hatch

- Status: not started (see `PROGRESS.md` row 43).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

For users who outgrow blocks: a real code editor (GDScript and/or Rust/WASM modules as decided) with
autocomplete, errors in plain language, and safe interop with visual scripting — optional, never
required.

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

- Code editor: syntax highlight, autocomplete, inline errors fa/en
- Interop: code calls graph actions; graph calls code functions
- Template code snippets with explanations, agent can draft code with Diff
- Sandbox/limits for user code in Play; export parity
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Decide language surface at stage start; document why in docs.
2. Language server or lightweight completion pinned and licence-checked.
3. Error translation layer: compiler errors mapped to beginner fa/en hints.
4. Code stored in project with version history; agent edits are Diff/Undo.
5. Security: code cannot access maker internals beyond declared API (stage 41 rules).
6. Parity tests: same behaviour via graph and code yields same Play result.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/agent-tool-design.md
- Godot GDScript; Rust core API
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stage 42 behaviour IR
- Stage 41 sandbox rules
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- A game with zero code remains fully supported
- Code errors never crash the maker; Play stops with a clear message
- Agent-written code requires Diff approval like any command
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Fuzzed code cannot escape API sandbox
- Graph/code parity on generated behaviours
- Save/load of code projects is identity
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Editor screenshots fa/en with a translated error
- Demo: graph + code hybrid game in Play and export
- CI green; PROGRESS row 43
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Code path becoming required for basic things
- Raw compiler errors dumped on beginners
- Code that behaves differently after export
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
