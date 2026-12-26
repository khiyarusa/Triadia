# Stage 44 — Shader and material graph

- Status: not started (see `PROGRESS.md` row 44).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

A material/shader graph with live preview so beginners make surfaces glow, ripple and shine by
connecting nodes — compiling to Godot shaders and Three.js preview with honest parity notes.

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

- Node graph: colour, texture, normal, roughness, emission, fresnel, noise, time
- Live preview on sphere/model in Three.js; Godot Play parity check
- Preset library: metal, glass, lava, hologram, toon, water-ish
- Agent tools: create/adjust material from description with screenshot loop
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Define material IR; compile to Godot shader + Three.js material from one source.
2. Texture inputs via KTX pipeline; sRGB/linear correctness documented.
3. Performance cost meter per material linked to budgets (stage 37).
4. Fallbacks for Compatibility renderer; warn when effect needs Forward+/Mobile.
5. fa/en node names; sentence summary of material like stage 42.
6. Golden renders: fixed scene/material set compared preview vs Play.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/materials-textures.md
- KTX; Three.js; Godot shaders
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Material system and preview exist
- Stage 37 profiler
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Material looks materially the same in preview, Play and export (tolerance documented)
- Over-budget materials warn before export
- Presets work on weak preset or degrade gracefully
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random graphs compile or fail with clear node-level error
- Golden render diff within tolerance
- Undo/redo of graph edits restores material hash
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots: graph + preview + Play side by side, fa/en
- Golden render report in CI
- PROGRESS row 44
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Preview-only beauty that vanishes in export
- Shader compile errors shown as raw logs
- Materials that destroy weak-GPU frame rate silently
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
