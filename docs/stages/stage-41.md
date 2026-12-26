# Stage 41 — Plugin sandbox

- Status: not started (see `PROGRESS.md` row 41).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Let advanced users and the agent add plugins (new tools, generators, panels) without endangering the
project: sandboxed execution, declared permissions, and reviewable installs.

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

- Plugin manifest: id, version, permissions, entry points, licence
- Sandbox runtime with CPU/memory/time limits and no ambient file/network access
- Permission prompts in fa/en; per-plugin revoke
- Plugin registry in project; agent-proposed plugins require confirmation (stage 32)
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Choose sandbox tech at stage start; document threat model in docs.
2. Plugins act only through Command Bus and declared tool APIs.
3. Resource limits enforced in Rust core; runaway plugin killed safely.
4. Signature/hash recording like assets (source+licence+hash).
5. Example plugins: a generator, an exporter tweak, a panel.
6. Crash isolation: plugin failure never corrupts scene or maker.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- skills/agent-tool-design.md
- Rust core sandboxing
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stage 32 permissions/audit; Command Bus stable
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Plugin cannot access files/network beyond declared permissions
- Every plugin scene change is Diff/Undo/audit visible
- Disabling a plugin leaves project openable
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Fuzzed plugin API calls cannot escape permission set
- Kill-switch stops plugin within time limit
- Project without plugin still opens with clear missing-plugin notice
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Example plugins running; permission prompt screenshots fa/en
- Sandbox escape test results in CI
- PROGRESS row 41
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Plugins as unsandboxed native code by default
- Permission lists so broad they mean nothing
- Agent installing plugins without user confirmation
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
