# AGENTS.md — working rules in this repo

Applies to the building agent and any other agent working here. The pointer
prompt is `MASTER-PROMPT.md`; stage docs live in `docs/stages/`, skills in
`skills/`, pins/licences in `SOURCES.md` (all relative to repo root).

## Locked rules (verbatim)

- Godot (MIT) is the engine/export runtime — not built from scratch.
- Rust core; Svelte/TypeScript UI only.
- Three.js preview plus Godot Play/export; one single IR is the source of truth.
- All mutations go through the Command Bus with preview, Diff and Undo.
- The in-tool agent has many tools: procedural generation, download of CC0/licensed assets, and install — tier-gated and confirmed where required.
- Every downloaded/installed item records source, licence and hash.
- Graphics presets exist and weak-system budgets are respected.
- Persian (fa, RTL) and English (en, LTR) throughout maker and exported games.
- Tentative name: Triadia, no suffix, unconfirmed — never add a suffix such as Studio.

## Working rules

- Work the lowest-numbered unfinished stage in `docs/stages/` unless Amin
  orders otherwise; read the stage doc and its named `skills/` files first.
- Stages 00–09 are a hard stop for Amin's visual approval before 10+.
- Done = pushed commit + green CI + `PROGRESS.md` evidence from the real
  artefact. Never claim done from your own say-so or commits alone.
- Red CI means fix-first in the same run; read the actual failure log.
- All scene mutations through the Command Bus (preview/Diff/Undo); the
  single IR is the only source of truth for preview, Play and export.
- Heavy logic in Rust; Svelte/TypeScript is UI only. No slow-language creep.
- Every download/install records source, licence and hash; unknown-licence
  content is blocked by default. Never invent assets/data.
- fa (RTL) and en (LTR) for all user-visible text; check shaping/bidi in
  screenshots. Copy must not read as AI-written; no placeholder text.
- Canvas-first UI: near-full-page workspace, narrow bars, lively menus.
- Weak-preset budgets respected; warn specifically when over budget.
- No secrets in repo, logs, project bundles or audit records.
- Current setup until Amin says otherwise: DeepSeek High, no subagents,
  server moz1.
