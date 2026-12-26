# Stage 39 — PC export and installers

- Status: not started (see `PROGRESS.md` row 39).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Export finished games for Windows and Linux (and macOS if feasible) as ready-to-share builds with
installers, icons and version info — no command line for the user.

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

- Export targets: Windows, Linux; macOS evaluated and documented honestly
- Installer/zip options, icon, product name, version stamping
- Renderer guidance: Forward+ for capable PCs, Compatibility fallback
- Share sheet: file sizes, checksums, what to send friends
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Pin Godot export templates per platform; verify hashes (SOURCES.md).
2. Package game data correctly; test on clean VM/container where possible.
3. Antivirus/SmartScreen honesty: unsigned builds explained, signing optional path.
4. Save-data location per OS; migration-safe (stage 40).
5. fa/en installer text; RTL installer only if toolkit truly supports it.
6. Build matrix in CI for template projects.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/godot-export.md
- Godot 4.8-stable; FFmpeg only if media packaging needs it
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Export pipeline and stage 38 wizard patterns exist
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Exported build launches on a clean system without the maker installed
- Version/icon/name in the build match project settings
- Checksums published alongside artifacts
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random metadata round-trips into build info
- Missing template/platform fails with a clear fa/en message
- Save/load works in exported build, not only Play
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Artifact list with sizes/checksums; launch screenshot per OS available
- Export dialog screenshots fa/en
- CI green; PROGRESS row 39
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Builds that only run on the developer's machine
- Claiming macOS support without notarisation reality
- Huge uncompressed downloads with no size warning
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
