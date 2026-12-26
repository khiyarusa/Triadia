# Stage 57 — UI polish: lively, spacious, beginner-first

- Status: not started (see `PROGRESS.md` row 57).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).
- Read first: `README.md`, `AGENTS.md`, `SOURCES.md`, and the skill files named below.
- Slice rule: stages 00–09 are a hard stop for Amin's visual approval before stage 10+ work.
- Beginner test: a first-time user must understand this stage's UI without programming knowledge; if their brain hangs, simplify.

## Goal

Final visual pass to Amin's bar: lively animated menus, near-full-page canvas with narrow bars,
spacious tidy pages, no AI-sounding copy, no text-rendering bugs — in fa RTL and en LTR.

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

- Polished main menu, editor chrome, agent panel, gallery, wizards
- Motion design: purposeful animation, reduced-motion respect (stage 48)
- Copy pass fa/en: human, plain, no filler claims
- Icon/illustration set with licences recorded
- Updated `PROGRESS.md` row with commit hash, CI link/result and evidence links.
- fa/en strings for every new user-visible text; no hard-coded UI copy.

## Exact work

1. Canvas-first layout audit: workspace dominates, bars narrow (VS Code-like).
2. Screenshot review of every screen fa/en at weak/strong sizes; fix crowding.
3. Text audit: shaping, bidi, overflow, vertical-text bugs, number formats.
4. Loading/empty/error states designed, not default.
5. Creator corner discreet and lively (stage 53).
6. Performance: UI animation cost measured on weak profile (stage 56).
7. Run the full test suite, golden/bot suites where affected, and fix red CI in the same run before claiming progress.
8. Self-review screenshots in fa RTL and en LTR at weak and strong presets; fix crowding, shaping and overflow before reporting.
9. Update docs touched by this stage and record any new pin/licence in `SOURCES.md`.

## Skill / tools

- Svelte/TS UI; skills/validation-playtest.md for screenshot review
- Tool versions and licences are pinned and verified at stage 00 (see `SOURCES.md` and `skills/README.md`); do not silently upgrade.
- Heavy logic stays in the Rust core; Svelte/TypeScript is presentation and interaction only.

## Requires / Ensures

Requires (Rattle-style contracts; assert in code/tests):
- All feature stages present; stage 48 accessibility
- Project opens with a valid single-IR scene; Command Bus preview/Diff/Undo available.

Ensures:
- Every screen reviewed in fa and en screenshots before sign-off
- Canvas area meets documented minimum share of editor window
- No AI-sounding or placeholder copy remains
- No regression in earlier stages: CI, goldens and bot suites stay green.
- Weak-preset budget respected or an explicit, specific warning is shown.

## Property tests

- Layout fuzz across window sizes: no overlap/clipping of critical controls
- String-length fuzz: longest fa/en strings fit or truncate gracefully
- Reduced-motion mode disables non-essential animation
- Undo-all after any sequence of this stage's commands restores the initial scene hash.
- Save/load round-trip of projects using this stage's features is identity.
- fa/en parity: same controls, counts and outcomes in both languages.

## Acceptance evidence

- Full screenshot set fa/en for Amin's visual approval
- Before/after comparisons for major screens
- CI green; PROGRESS row 57
- Evidence is of the real artefact (running UI/Play/export), not only documents or green CI.
- Stage is done only when: pushed commit + green CI + `PROGRESS.md` evidence. Agent claim alone never counts.

## Pitfalls

- Polish that shrinks the canvas or crowds bars
- Pretty en, broken fa RTL
- Animation that makes weak systems stutter
- Inventing assets/data where procedural generation or licensed sources are required.
- Reporting done from GitHub commits alone without checking the running product.
- Adding a name suffix, English-only copy, or AI-sounding text.
