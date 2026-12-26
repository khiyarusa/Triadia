# Stage 51 — Security hardening

- Status: not started (see `PROGRESS.md` row 51).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Harden the whole product: agent/tool sandboxing review, download integrity, plugin permissions,
export safety, secret handling, and dependency/licence audit — before beta users arrive.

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

- Threat model document updated; attack-surface inventory
- Dependency audit: versions pinned, licences verified, vulnerabilities triaged
- Download/install integrity: hash/signature checks everywhere (assets, templates, plugins)
- Secret handling audit: keys in secure storage only, never in project/logs/bundles
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Fuzz IR parsers, bundle import, plugin API and dialogue/graph loaders.
2. Path traversal checks on every archive extraction (assets, templates, bundles).
3. Agent prompt-injection defences: tool results are data, confirmations for gated actions.
4. Update mechanism design review (stage 54) with signature verification.
5. Exported game safety: save/profile parsing fuzzed.
6. fa/en security messages that explain without scaring or leaking internals.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/download-and-licence.md
- skills/agent-tool-design.md
- Rust core audits
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stages 32, 41, 47, 50 complete
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- No known critical/high issue open without documented mitigation
- Malicious bundle/plugin/asset cannot escape sandbox or write outside project
- Secrets never appear in logs, bundles, audit or crash reports
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Archive fuzz: no path escape in random entries
- Parser fuzz: no crash/hang beyond limits
- Hash-chain audit tamper detection (stage 32) still holds
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Security report committed (no secrets, no exploit details that endanger users)
- Fuzz corpus + CI results
- PROGRESS row 51
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Security theatre: checklists without fuzzing
- Logging secrets while debugging
- Delaying hardening until after public release
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
