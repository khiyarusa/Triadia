# Stage 38 — Android APK/AAB export and signing wizard

- Status: not started (see `PROGRESS.md` row 38).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

A guided wizard that takes a beginner from project to an installable Android APK (and AAB for
stores): JDK/SDK checks, keystore creation, signing, and honest error messages in fa/en.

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

- Wizard: environment check, app identity, icon, permissions, build, sign, verify
- Pinned toolchain: JDK 17, Android SDK API 36, build-tools 36.1.0 (verify at stage 00)
- Keystore generation/storage guidance; never upload or log secrets
- APK installable criterion; AAB optional for store submission
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Detect/install guidance for JDK 17 and SDK components; verify versions exactly.
2. Godot export templates handling (~1.3 GB) with disk-space pre-check and resume.
3. Renderer choice per preset: Mobile/Compatibility guidance for weak phones.
4. Permissions minimisation: only what the game uses, explained in fa/en.
5. Sign, align, verify APK; smoke-install on emulator/device when available.
6. Failure catalogue: common errors mapped to plain fa/en fixes.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/godot-export.md
- Godot 4.8-stable export docs (SOURCES.md)
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Godot export pipeline and touch controls (stage 36) exist
- Stage 37 budgets pass or warn acknowledged
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Produced APK installs and launches on a clean emulator/device
- Signing key is user-owned; maker never stores it in the project or cloud
- Wizard never claims success without verify step passing
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random project metadata yields valid manifest/package id
- Corrupted template download is detected by hash and re-fetched
- Permission set equals features used, no extras
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- APK artifact + install/launch screenshot or emulator log
- Wizard screenshots fa/en including an error state
- CI green; PROGRESS row 38
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Assuming templates/SDK already present; silent version drift
- Keystore loss with no backup warning
- AAB-only output a beginner cannot install — APK is the criterion
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
