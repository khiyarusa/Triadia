# Stage 59 — Version 1.0 release

- Status: not started (see `PROGRESS.md` row 59).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Ship v1: signed, checksummed release builds, announcement materials in fa/en, update channel
promotion, and a post-release watch plan — only when every gate is green and Amin approves.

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

- v1.0 builds: maker installers, export templates verified, checksums published
- Release notes fa/en, known issues, system requirements
- Stable update channel promoted from RC (stage 54)
- Post-release watch: crash/feedback triage rota and hotfix process
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Final gate checklist: CI, matrix, goldens, bots, licence report, security sign-off.
2. Tag release in repo; artefacts built from tag, reproducible where feasible.
3. Verify downloads/installs from clean machines/VMs per target.
4. Announcement copy approved by Amin; creator corner/credits final.
5. Backup of release artefacts and signing material per Amin's instructions (no secrets in repo).
6. Retrospective notes and v1.1 candidate list filed, not started silently.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/godot-export.md
- skills/download-and-licence.md
- Stages 51, 55, 58 gates
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stage 58 RC approved by Amin
- All release gates green
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Released artefacts hash-match the approved RC plus version stamp only
- Users can update beta/RC to v1 without project loss
- Rollback/hotfix path tested before announcement
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Clean-install smoke test per target passes
- Update beta-to-v1 migration identity
- Checksum verification of published artefacts
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Release checklist signed off in PROGRESS row 59 with tag + hashes
- Announcement fa/en drafts approved
- Final CI + matrix reports linked
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Releasing on agent claim without artefact verification
- Announcement before downloads verified
- No hotfix/rollback plan for day-one issues
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
