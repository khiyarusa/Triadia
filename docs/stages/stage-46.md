# Stage 46 — Destructibles, joints and ragdoll

- Status: not started (see `PROGRESS.md` row 46).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Physics fun with control: breakable props, joints (hinges, ropes, chains), and ragdoll characters —
authored visually, budgeted for weak systems, deterministic enough to playtest.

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

- Destructible authoring: fracture presets, health, debris lifetime
- Joint editor: hinge, slider, rope/chain with visual gizmos
- Ragdoll wizard from rigged character; blend animation to ragdoll
- Physics budget meter; sleep/island management for performance
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Use Godot physics; mirror essential state in IR for preview approximation.
2. Fracture via pre-cut pieces (Blender headless pipeline) not runtime CSG by default.
3. Determinism notes: what is/n't reproducible; playtest bots tolerate variance.
4. Debris caps per preset; auto-cleanup with fade.
5. Agent tools: make_destructible, add_joint, ragdoll_setup with Diff.
6. Safety: physics explosions cannot fling player through walls (tunnelling checks).
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/rigging-animation.md
- skills/optimization-lod.md
- Blender headless (pinned, licence-checked)
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Physics, rigging/animation from earlier stages
- Stage 37 budgets
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Destructibles/joints/ragdoll work in Play and export, preview approximates honestly
- Physics cost stays within preset budget or warns specifically
- Undo restores pre-destruction authoring state
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random joint setups never NaN/explode to infinity
- Debris count never exceeds cap
- Ragdoll blend in/out preserves character position continuity
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Video/GIF: breakable crate wall, rope bridge, ragdoll fall
- Profiler evidence during destruction peak
- CI green; PROGRESS row 46
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Runtime fracture melting weak CPUs
- Ragdolls as comedy spaghetti with no limits
- Physics differing wildly between Play and export
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
