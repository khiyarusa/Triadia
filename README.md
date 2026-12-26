# Triadia (tentative name, no suffix, unconfirmed) — 3D game maker

Amin's 3D game maker: a beginner-first tool where someone with no programming
knowledge builds real 3D games, by hand and with an in-tool AI agent working
visibly on the live canvas — deep and professional underneath, light enough
for weak systems, in Persian (fa, RTL) and English (en, LTR).

## Locked rules

- Godot (MIT) is the engine/export runtime — not built from scratch.
- Rust core; Svelte/TypeScript UI only.
- Three.js preview plus Godot Play/export; one single IR is the source of truth.
- All mutations go through the Command Bus with preview, Diff and Undo.
- The in-tool agent has many tools: procedural generation, download of CC0/licensed assets, and install — tier-gated and confirmed where required.
- Every downloaded/installed item records source, licence and hash.
- Graphics presets exist and weak-system budgets are respected.
- Persian (fa, RTL) and English (en, LTR) throughout maker and exported games.
- Tentative name: Triadia, no suffix, unconfirmed — never add a suffix such as Studio.

## Where things live (relative to repo root)

- `README.md` — this file.
- `MASTER-PROMPT.md` — pointer prompt for the building agent.
- `AGENTS.md` — working rules for any agent in this repo.
- `PROGRESS.md` — stage table 00–59; the evidence ledger.
- `SOURCES.md` — pinned tools, versions, licences and source URLs.
- `docs/` — design documentation.
- `docs/stages/` — stage documents `stage-00.md` … `stage-59.md`.
- `skills/` — reusable skill files (see `skills/README.md`).

## How work proceeds

1. Stages 00–09 are the vertical slice and a **hard stop**: after stage 09,
   stop and wait for Amin's visual approval of real screenshots before 10+.
2. Then stages in order, one at a time, unless Amin orders otherwise.
3. A stage is done only with a pushed commit + green CI + `PROGRESS.md`
   evidence from the real artefact. Agent claims never count alone.

## Current setup (Amin's, until he says otherwise)

- Building agent: DeepSeek at High thinking, no subagents.
- Server: moz1.
- Moz supervises and writes prompts/docs; the building agent does the coding.
