# Stage 32 — Agent safety, cost, confirmation and audit

- Status: not started (see `PROGRESS.md` row 32).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Make agent power safe and predictable: permission tiers, cost budgets, confirmations for destructive
or paid actions, and a complete audit trail the user can read, export and roll back from.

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

- Permission tiers (read, edit, download/install, destructive, spend) with defaults
- Per-project and per-session cost/token/time budgets with hard stops
- Confirmation dialogs in fa/en showing Diff, cost and licence impact
- Append-only audit log with rollback-to-entry
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Classify every tool (stage 31) and download/install action into a tier.
2. Enforce budgets in Rust core, not UI; warn at 50/80/100 percent.
3. Require confirmation for destructive, paid, network and licence-changing actions.
4. Write audit entries: who/what/when, command Diff, cost, source+licence+hash.
5. Implement rollback to any audit checkpoint via inverse commands.
6. Add kill switch: stop agent, revoke session permissions instantly.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/agent-tool-design.md
- skills/download-and-licence.md
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stages 30-31 agent and tools exist
- Audit storage is inside the project folder
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- No tier-gated action runs without its confirmation
- Budget hard stop cannot be exceeded by one large call (pre-check)
- Audit log is append-only; tampering is detected by hash chain
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random action sequences never exceed budget or skip confirmation
- Rollback to entry k reproduces scene hash at k
- Hash chain verification fails on any edited entry
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots of confirmation + budget warning in fa/en
- Audit export sample with rollback demo
- CI green; PROGRESS row 32
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Confirmations so frequent users approve blindly — batch low-risk steps
- Costs shown after spending instead of before
- Audit log containing secrets/API keys — never log them
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
