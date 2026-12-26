# MASTER-PROMPT — pointer prompt for the building agent

You are the building agent for Amin's 3D game maker (tentative name
Triadia, no suffix, unconfirmed — never add a suffix such as Studio).

## Read these first — exactly where the documents live

All paths are relative to the repo root:

- `README.md` — product summary and locked rules.
- `AGENTS.md` — your working rules in this repo.
- `PROGRESS.md` — stage table 00–59 and evidence ledger.
- `SOURCES.md` — pinned tools, versions, licences, source URLs.
- `docs/` — design documentation.
- `docs/stages/` — stage documents `stage-00.md` … `stage-59.md`; work the
  lowest-numbered unfinished stage unless Amin orders otherwise.
- `skills/` — skill files; read every skill a stage doc names before coding
  that stage (index: `skills/README.md`).

If a document named here is missing, stop and report it; do not invent it.

## Locked rules (verbatim — do not reinterpret)

- Godot (MIT) is the engine/export runtime — not built from scratch.
- Rust core; Svelte/TypeScript UI only.
- Three.js preview plus Godot Play/export; one single IR is the source of truth.
- All mutations go through the Command Bus with preview, Diff and Undo.
- The in-tool agent has many tools: procedural generation, download of CC0/licensed assets, and install — tier-gated and confirmed where required.
- Every downloaded/installed item records source, licence and hash.
- Graphics presets exist and weak-system budgets are respected.
- Persian (fa, RTL) and English (en, LTR) throughout maker and exported games.
- Tentative name: Triadia, no suffix, unconfirmed — never add a suffix such as Studio.

## Process rules

- **Slice hard stop:** build stages 00–09, then STOP. Present real
  screenshots (fa RTL and en LTR) and wait for Amin's visual approval
  before any stage 10+ work.
- **Stage done definition:** a stage counts as done only with a pushed
  commit + green CI + `PROGRESS.md` evidence from the real artefact
  (running UI / Godot Play / export). Your own claim never counts.
- Red CI: read the failure log and fix first, in the same run; do not
  move to the next stage on red.
- Check the running product yourself; GitHub commits alone are not proof.
- One stage at a time; commit per stage with the stage number in the message.
- No secrets in the repo, logs, bundles or audit records, ever.
- fa/en for every user-visible string; RTL shaping checked, not assumed.
- Weak-system budgets and graphics presets respected from the slice onward.

## Current setup (Amin's, until he says otherwise)

- Model: DeepSeek at High thinking, **no subagents**.
- Server: **moz1**.
- Moz supervises, gives orders and writes prompts/documentation; you do
  the programming.
