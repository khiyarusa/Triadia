# Stage 36 — Mobile touch controls

- Status: not started (see `PROGRESS.md` row 36).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Exported games must be playable on phones: virtual joystick, buttons, camera swipe and gestures,
configurable per game, tested on real touch layouts — not an afterthought.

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

- Touch control presets: twin-stick, joystick+buttons, tap-to-move, swipe camera
- Layout editor: drag controls, size, opacity, safe-area margins
- Haptics and multi-touch handling; pause on interruption (call, notification)
- Agent/UI guidance: warn when a game has keyboard-only actions
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Implement touch layer in the Godot template and Three.js preview emulation.
2. Map touch controls to the same input actions as keyboard/gamepad in IR.
3. Safe-area and notch handling; left-handed mirror option.
4. Test matrix: small/large phones, portrait/landscape.
5. Performance: touch layer adds negligible frame cost on weak budget.
6. fa/en labels on controls where text is used.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/godot-export.md
- Godot input actions; Android export (stage 38)
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Input action IR exists
- Android export path at least in basic form
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Every gameplay action is reachable by touch in the chosen preset
- Controls never cover critical HUD at supported aspect ratios
- Interruption pauses safely and resumes without input sticking
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random layouts keep controls inside safe area
- Touch-to-action mapping is complete for random action sets
- Stuck-input fuzz: release/cancel always clears state
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots/video on a phone-sized viewport, fa and en
- Playtest note from a real device or emulator with specs
- CI green; PROGRESS row 36
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Tiny buttons, controls under thumbs' blind spots
- Preview-only touch that differs from exported game
- Ignoring multi-touch cancel events
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
