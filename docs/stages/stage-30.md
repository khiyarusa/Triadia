# Stage 30 — Agent chat, plan and checklist

- Status: not started (see `PROGRESS.md` row 30).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Give the in-tool AI agent a visible, beginner-safe home: chat in Persian or English, a readable plan
before it acts, and a live checklist the user can pause, edit or cancel. The agent never silently
mutates the scene.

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

- Agent panel (chat, plan card, checklist, pause/cancel) in fa/en with RTL mirroring
- Plan schema: goal, steps, tools per step, estimated cost/time, risk flags
- Checklist state machine persisted in the project (pending/running/done/failed/skipped)
- Chat history stored locally per project; export/delete controls
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Design plan/checklist schemas in the single IR; version them and add migrations.
2. Build chat UI: streaming text, step cards, tool-call chips, approve/edit/reject per plan.
3. Wire plan approval to the Command Bus: no step runs before explicit approval.
4. Implement pause, resume, cancel and retry-from-step without losing completed steps.
5. Localise every string fa/en; test RTL layout, numbers and mixed-direction text.
6. Add empty, offline, no-key and rate-limited states with plain-language recovery.
7. Persist transcript + checklist; restore exactly after restart or crash.
8. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
9. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
10. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/agent-tool-design.md
- Svelte/TS UI; Rust core owns plan state
- Command Bus preview/Diff/Undo (earlier stage)
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- A project with a valid IR scene is open
- Command Bus can preview, diff, apply and undo a command batch
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- No scene mutation occurs before plan approval
- Every checklist step maps to zero or more undoable commands
- Cancelling leaves the scene at the last approved checkpoint
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- For any plan, approve-then-cancel at step k leaves exactly steps <k applied
- Serialise/restore of checklist is identity for all states
- fa and en render the same step count and order
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots: fa RTL and en LTR panel, plan card, mid-run checklist
- Video/GIF of approve, pause, cancel, undo in one session
- CI green; PROGRESS row 30 with commit hash
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Chat that acts without a plan; hidden tool calls
- Checklist drifting from real command state
- English-only strings or broken RTL bidi in tool names
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
