# Skill — Download and licence

- File: `skills/download-and-licence.md` (relative to repo root).
- Product: Amin's 3D game maker, tentative name Triadia (no suffix, unconfirmed).

## When to use

Any download/install of assets, templates, plugins, fonts or tools; CC0 browsing (stage 33); licence
records and reports (stage 53).

Also use it whenever a stage doc names this skill, and stop to re-read it before improvising a different method.

## Procedure

1. Check source terms and licence before adding a source; prefer CC0.
2. Show size, licence and obligations before download; confirm per stage 32 tiers.
3. Download with resume and size caps; verify hash before install.
4. Record source, licence and hash for every installed item.
5. Extract archives with path-traversal protection.
6. Update credits/licence report in the same transaction.
7. Keep every mutation on the Command Bus with preview, Diff and Undo; record source, licence and hash for anything downloaded or installed.
8. Check the result in the real artefact (preview, Godot Play and export where relevant), fa RTL and en LTR, weak and strong presets.
9. Update `PROGRESS.md` evidence and `SOURCES.md` pins in the same commit as the work.

## Tools (pinned; verify version + licence at stage 00)

- Pinned source registry in SOURCES.md
- Hash verification (SHA-256) in Rust core
- Godot export templates (~1.3 GB) handled with disk pre-check
- Full pinned set to verify at stage 00: Godot, Three.js, Blender headless, glTF Transform, meshoptimizer, Draco, KTX, FFmpeg.
- Record exact version, licence and source URL for each tool actually used in `SOURCES.md`; never silently upgrade mid-stage.
- Godot is MIT and is the engine/export runtime — not built from scratch. Heavy logic stays in Rust; Svelte/TypeScript is UI only.

## Pitfalls

- Unknown-licence assets installed silently
- Hotlinking or scraping against source terms
- Secrets/keys recorded alongside licence data
- Inventing assets/data where procedural or licensed sources are required.
- English-only copy, broken RTL shaping, or AI-sounding text.
- Claiming done from commits/CI alone without checking the running product.

## Evidence

- Screenshots/video of the real artefact in fa and en, weak and strong presets where relevant.
- Test output (property/golden/bot) linked from the `PROGRESS.md` row.
- Stage done only when: pushed commit + green CI + `PROGRESS.md` evidence.

