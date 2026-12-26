# Stage 45 — Water and weather

- Status: not started (see `PROGRESS.md` row 45).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Living environments: water surfaces with reflections/refraction options per preset,
rain/snow/fog/wind, day-night cycle — beautiful on strong systems, still smooth on weak ones.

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

- Water: plane/lake/ocean presets, shore foam, buoyancy hook for gameplay
- Weather system: rain, snow, fog, wind, lightning; schedules and triggers
- Day-night cycle with sun/moon, sky colours, lamp auto-on
- Agent tools: set_weather, set_time, add_water with screenshot verification
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Implement in Godot template + Three.js preview approximation with parity notes.
2. Preset scaling: particles/reflections off or reduced on weak budget.
3. Gameplay hooks: wet/slippery, visibility, sound triggers via behaviour IR.
4. Audio: rain/wind loops with licence-recorded sources or procedural.
5. Profiler integration: weather cost shown per preset (stage 37).
6. fa/en controls with plain names (باران، مه، برف).
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/materials-textures.md
- skills/optimization-lod.md
- FFmpeg for audio loop prep if needed
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stage 44 materials; lighting/sky from earlier stages
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Weather/water degrade gracefully to weak preset without breaking gameplay
- Day-night state saves/loads and exports identically
- Agent-set weather is visible in screenshot loop verification
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random weather schedules never exceed particle budget
- Save/load preserves time/weather state
- Export parity scene renders within tolerance
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots: lake at noon/sunset, rain, snow, fog at low/high presets
- FPS overlay evidence on weak preset
- CI green; PROGRESS row 45
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Showcase water that only runs on strong GPUs
- Weather as pure decoration breaking visibility/gameplay
- Preview weather absent in exported game
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
