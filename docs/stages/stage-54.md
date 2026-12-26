# Stage 54 — Beta programme and auto-update

- Status: not started (see `PROGRESS.md` row 54).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Ship a beta safely: signed updates with rollback, staged rollout, crash reporting with consent, and
a feedback channel — without forcing updates or breaking projects.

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

- Auto-update: check, download, verify signature/hash, install, rollback on failure
- Beta channel opt-in; stable channel default; changelog fa/en
- Crash reports: opt-in, scrubbed of secrets/project content, user-previewable
- Feedback link/form routing to Amin-approved destination
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Update packages signed; verification before install (stage 51 design).
2. Project backup before first run of a new version (stage 40).
3. Staged rollout percentages and halt switch.
4. Offline behaviour: maker fully usable without network/account.
5. Update failure catalogue with plain fa/en recovery.
6. Version skew: beta project opened in stable handled by migration rules.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/godot-export.md for build packaging
- Rust core updater
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stage 40 migration/backup; stage 51 security
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Failed update leaves previous working version intact
- No update installs without signature verification
- Crash report contains no secrets or project files
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Corrupted update package always rejected
- Rollback restores exact previous version hash
- Opt-out stops all network checks
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Update/rollback demo log and screenshots fa/en
- Changelog sample in both languages
- CI green; PROGRESS row 54
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Forced updates breaking projects mid-work
- Unsigned update channel
- Crash reports silently uploading user content
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
