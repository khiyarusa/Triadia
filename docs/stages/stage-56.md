# Stage 56 — Rust performance pass

- Status: not started (see `PROGRESS.md` row 56).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Make the core fast where it matters: profile Rust hot paths (IR, generators, import, agent tools,
save/load), optimise with benchmarks, and keep the UI from ever feeling heavy on weak systems.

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

- Benchmark suite: project open/save, generation, import, search, agent tool latency
- Optimisations landed with before/after numbers
- Memory budget for maker on weak systems; leak fixes
- Startup time target and measurement
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Profile first; optimise measured hot spots, not guesses.
2. Parallelise import/generation where safe; cancellation stays responsive.
3. Cache discipline: bounded caches with eviction, disk cache cleanup.
4. Avoid slow-language creep: heavy logic stays Rust, Svelte/TS is UI only.
5. Regression gates: benchmark thresholds in CI with tolerance.
6. Weak-system verification on throttled CPU/RAM profile.
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- Rust core; skills/optimization-lod.md
- Benchmark harness pinned at stage start
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- Stage 55 matrix identifies real bottlenecks
- Profiler (stage 37)
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- No benchmark regresses beyond tolerance without waiver
- Maker stays within memory/startup budgets on weak profile
- Optimisations change no behaviour (golden/bot suites green)
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Random project fuzz: optimised paths equal reference results
- Cache eviction keeps memory under cap
- Cancellation during heavy ops leaves valid state
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Benchmark report before/after committed
- Weak-profile session recording/notes
- CI green; PROGRESS row 56
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Optimising without measuring
- Trading correctness/determinism for speed
- Letting core logic drift into TypeScript for convenience
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
