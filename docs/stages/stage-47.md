# Stage 47 — Profiles, saves and achievements (offline)

- Status: not started (see `PROGRESS.md` row 47).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Player-facing completeness without servers: local profiles, multiple save slots, settings, and
achievements — all offline, exportable, and privacy-respecting.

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

- Profile system: name, avatar, settings per profile
- Save slots with thumbnails, timestamps, corruption recovery
- Achievement definitions in maker; unlock UI in exported games
- Export/import profile+achievements as a file; no account required
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Define save IR schema with versioning/migration (stage 40 rules).
2. Atomic save writes; backup slot rotation.
3. Achievement triggers via behaviour IR events (stage 42).
4. fa/en UI in maker and exported game templates.
5. Privacy: no telemetry by default; any future online feature is opt-in and separate.
6. Agent tools: add_achievement, test_unlock in Play.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- Rust core storage; Godot user:// paths in export
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stage 40 packaging/migration
- Behaviour events (stage 42)
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Saves survive maker/game updates via migration
- Corrupted save recovers from backup with clear fa/en message
- Achievements unlock exactly once per profile
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random save fuzz: load never crashes, recovers or reports
- Achievement trigger fuzz: no double-unlock
- Profile export/import identity
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Screenshots: profiles, save slots, achievement toast fa/en
- Corruption-recovery test output
- CI green; PROGRESS row 47
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Cloud/account requirements creeping into an offline feature
- Saves tied to one machine path
- Achievements that unlock in editor but not export
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
