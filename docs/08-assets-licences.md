# 08 — Assets, Sources and Licences

Status: locked policy for documentation lock. Product name is tentative:
**Triadia** (no suffix, unconfirmed). Nothing in this document authorises
downloading, importing or redistributing an asset whose licence has not been
recorded and verified for that exact asset.

## 1. Purpose

Triadia lets a beginner build a real 3D game without modelling, texturing,
rigging or composing everything by hand. It therefore depends on ready-made
assets and ready-made tools. That dependence is only safe if every asset and
every tool has a known source, a known licence, a recorded version and a
reproducible provenance trail. This document is the single licence policy for
the whole product: the in-tool agent, the asset browser, importers, exporters
and the building agent all obey it, and no stage may weaken it silently.

## 2. Non-negotiable principles

1. **Legal sources only.** No pirated, ripped, leaked or "free download"
   copies of commercial game assets, ever. No asset from a game the user does
   not own rights to. No circumvention of paywalls, DRM or site terms.
2. **Per-asset verification.** A site being generally permissive never
   licences a specific file. The licence is checked for the exact asset, at
   download time, and recorded.
3. **No record, no asset.** If source, URL, licence, date, hash, size,
   polygon count or LOD data cannot be recorded, the asset is not installed.
4. **Attribution is data, not decoration.** Where a licence requires credit,
   the credit travels with the project and into every export automatically.
5. **The user is never asked to judge a licence.** The tool decides from its
   allow-list; ambiguous cases are refused with a plain Persian/English
   explanation, not presented as a legal question to a beginner.
6. **Licences are checked again at export.** Export re-validates every asset
   in the project against its record before producing Android or PC builds.
7. **Offline honesty.** A project must remain openable and exportable offline
   once its assets are installed; licence records are stored inside the
   project, not fetched at export time.

## 3. Approved asset sources

Only the following sources may be searched, downloaded from or bundled.
Anything else requires a documentation amendment approved before use.

| Source | What it may supply | Licence posture | Required check |
|---|---|---|---|
| Poly Haven | HDRIs, textures, models | CC0 | Confirm CC0 statement on the asset page at download time |
| ambientCG | PBR materials, textures, some models | CC0 | Confirm CC0 statement on the asset page at download time |
| Kenney | Low-poly models, sprites, audio, UI | CC0 | Confirm the pack is a Kenney CC0 pack, not a third-party re-upload |
| Quaternius | Low-poly animated models and packs | Per-pack licence | Read the licence file/page for that exact pack; record it verbatim |
| OpenGameArt | Mixed community assets | Mixed | Only items explicitly marked CC0 or a licence on the compatible list |
| Sketchfab | Community 3D models | Mixed | CC0 filter on, then per-model licence check on the model page |

### 3.1 Poly Haven

- Treated as a CC0 source for HDRIs, textures and models, but the CC0 claim
  is still captured from the asset page into the record; "the site is CC0"
  alone is not a record.
- Preferred for sky/HDRI environments and high-quality PBR textures, with
  resolution chosen against the weak-device budget (see §9).
- Record the exact resolution variant downloaded; a 4K and a 1K variant are
  different assets with different hashes and sizes.

### 3.2 ambientCG

- Treated as a CC0 source for PBR material sets.
- A material set is recorded as one asset with its component maps listed
  (colour, normal, roughness, ambient occlusion, displacement where present).
- Displacement maps are not applied as real displacement on weak devices;
  they may be baked to normal detail during optimisation.

### 3.3 Kenney

- Treated as a CC0 source for low-poly models, audio and UI elements.
- Only official Kenney distribution points count. A "Kenney pack" re-uploaded
  to an unrelated site is not a Kenney asset and is refused.
- Kenney assets are the default first suggestion for beginners because their
  style is consistent, their polygon counts are low and their licences are
  uniform — but the per-pack record is still written.

### 3.4 Quaternius

- **Per-pack licence check is mandatory.** Quaternius packs do not all share
  one licence posture in the way this product may assume; each pack's own
  licence text governs.
- The exact licence name and, where the pack ships a licence file, a copy or
  hash of that file is stored in the asset record.
- If a pack's licence is missing, ambiguous, non-commercial-only, or
  forbids redistribution in a form the export needs, the pack is refused.
- Animated Quaternius characters are a primary source of ready rigs and
  animations, so rig and animation data are recorded per model (§7).

### 3.5 OpenGameArt

- OpenGameArt is a mixed-licence archive. **Only** items explicitly marked
  CC0, or marked with a licence on the compatible list in §5, may be used.
- The licence shown on the item page at download time is captured; a later
  change on the site does not retroactively change the record, but a
  re-download creates a new record.
- Items with "see description for licence", unclear authorship, or licences
  requiring share-alike on the whole game are refused by default (§5.2).

### 3.6 Sketchfab

- Sketchfab search inside Triadia runs **only** with the CC0 filter applied.
- The filter is necessary but not sufficient: the model's own page licence
  is checked per model before download, because filters can be wrong and
  models can be re-licensed or removed.
- Models that are downloadable only through a route that bypasses Sketchfab's
  own download mechanism are refused.
- Author name and model URL are always recorded even under CC0, so a later
  dispute can be traced.

### 3.7 User-supplied assets

- The user may import their own glTF, OBJ or FBX files, textures and audio.
  Triadia records them as "user-supplied, rights asserted by user" with hash,
  size and import date, and shows a one-time plain-language reminder that
  they may only use material they have rights to.
- User-supplied assets are never uploaded anywhere by Triadia, never added
  to a shared catalogue, and never re-licensed by the tool.
- If a user-supplied file's embedded metadata names a known commercial game
  or a ripped-asset origin, import warns clearly; the tool does not silently
  launder obviously ripped content.

## 4. The asset record

Every installed asset — downloaded, bundled or user-supplied — has exactly
one record, stored inside the project and mirrored in the asset library.
Required fields:

| Field | Meaning |
|---|---|
| Asset ID | Stable internal identifier, never reused |
| Display name | Human name in fa/en where available |
| Kind | Model, texture set, HDRI, audio, animation, rig, material, font, UI |
| Source | One of the approved sources, or "user-supplied", or "procedural" |
| Source URL | Exact page URL the asset came from |
| Author | As stated at the source, where stated |
| Licence | Exact licence name, e.g. CC0 1.0 Universal |
| Licence evidence | Captured licence statement or licence-file hash |
| Download date | Date the asset was fetched or imported |
| File hash | SHA-256 of the installed file set |
| Size | Bytes on disk as installed, and bytes after optimisation |
| Polygons | Triangle count at LOD0, where applicable |
| LOD data | Triangle counts and switch distances for each generated LOD |
| Texture data | Resolutions and formats of each map, where applicable |
| Rig/animation data | Bone count, clip names and durations, where applicable |
| Attribution text | Exact credit line required, or "none required" |
| Verification state | Verified, refused, or needs re-check, with reason |

Rules:

- A record with any required field missing blocks export until repaired or
  the asset is removed; the export report names the asset and the field.
- Hash mismatch on project open means the file changed outside Triadia; the
  asset is quarantined (shown, not exported) until the user re-imports or
  restores it. The tool never silently re-hashes and trusts a changed file.
- Records survive Undo, project copy and export; deleting an asset from a
  scene does not delete its record while any scene still references it.

## 5. Licence compatibility

### 5.1 Compatible by default

- **CC0 1.0 Universal** — preferred; no attribution legally required, but
  source and author are still recorded.
- **MIT / Apache-2.0 / BSD-style permissive licences** — for tools and code
  assets; attribution and licence text ship in the export's credits.
- **CC BY** — allowed only where the exact version is recorded and the
  attribution pipeline (§6) can carry the credit into the export.
- Public-domain dedications equivalent to CC0, verified per asset.

### 5.2 Refused by default

- Non-commercial licences (CC BY-NC and kin): Triadia users may sell games.
- No-derivatives licences (CC BY-ND): optimisation, LOD generation and
  re-texturing are derivatives.
- Share-alike licences that would force the whole game open (CC BY-SA on
  assets, GPL on assets), unless a future amendment deliberately supports
  them with full user disclosure. Tool licences are judged separately (§8).
- "Free for personal use", "free with credit on my page only", editorial-only,
  watermarked, or licence-unknown material.
- Anything whose licence cannot be read at download time.

### 5.3 Ambiguity rule

If two statements about the same asset disagree (page vs. bundled file,
filter vs. model page), the stricter statement governs and the asset is
refused until a human-verified record resolves it. The agent never guesses
the permissive reading.

## 6. Attribution pipeline

- Every record's attribution text is collected automatically at export into
  a credits screen/file inside the game and a plain-text credits file beside
  the build.
- The beginner never types credits by hand; if a credit is missing, that is
  a tool bug, not a user task.
- Credits are localised in fa/en chrome, but author names and licence names
  are never translated or altered.
- The project view shows a "Licences" panel listing every asset, source and
  licence, so the user can always answer "am I allowed to sell this?" with
  a plain yes and the evidence behind it.

## 7. Rigs, animations and audio specifics

- A ready rig is recorded with its source model; retargeting an animation
  onto a different rig does not change either asset's licence record.
- Animation clips extracted from a model keep the model's licence and are
  listed by name and duration in the record.
- Audio from Kenney or OpenGameArt follows the same per-item rule; a sound
  pack's licence covers only the files in that pack.
- Procedurally generated assets (terrain, buildings, trees, roads, materials
  made inside Triadia) are recorded as "procedural, generated in Triadia"
  with their seed and parameters, so they are reproducible and clearly owned
  by the user.

## 8. Tool licences (summary)

Full pinning procedure is in `15-asset-sources-and-tools.md`. Summary of
licence names the project is confident of, each still verified at doc lock
(stage 00) before first use:

- Godot Engine — MIT. Exported games may be sold; Godot credit is included
  in credits as good practice.
- Three.js — MIT (preview renderer only; not shipped in exported games).
- Svelte — MIT; TypeScript — Apache-2.0.
- Rust toolchain and standard library — MIT/Apache-2.0 dual.
- Blender — GPL; used headless as an external tool, never linked into or
  shipped inside Triadia or exported games.
- glTF Transform — MIT. meshoptimizer — MIT. Draco — Apache-2.0.
- KTX / KTX-Software — Apache-2.0 (verify exact component licences).
- FFmpeg — LGPL/GPL depending on build configuration; only a verified
  LGPL-compatible configuration may ship, otherwise FFmpeg is an external
  optional tool and exports must work without it.

Any tool whose verified licence conflicts with selling Triadia or games made
with it is replaced before the stage that needs it, not worked around.

## 9. Size and performance budgets tied to licences

Licence-clean does not mean device-clean. Every asset is also judged against
the weak-device budget before install:

- Texture resolution caps per graphics tier (weak / balanced / ultra, plus
  advanced overrides); oversized textures are downscaled copies, originals
  kept in the library, record updated with both sizes.
- Polygon budget warnings at install time, with one-click LOD generation
  and decimation offered through the Command Bus (preview + Diff, Undo).
- HDRI size caps; a sky that costs more memory than the level is refused on
  the weak tier with a smaller variant suggested.
- Total project asset size is always visible; export reports size per asset
  so a beginner can find what made the APK/IPA-sized build heavy.

## 10. Agent rules

- The in-tool agent may only search the approved sources, only with the
  filters this document mandates, and must show source + licence in every
  download confirmation (see `14-agent-tool-catalogue.md`).
- Downloads are confirmation-gated, size-capped and recorded before install;
  the agent never downloads in the background without the user's approval.
- The agent never suggests a source outside the allow-list, even if the user
  asks for a famous character, car, building or song by name. It explains
  plainly and offers a legal alternative in the same style.
- The agent never strips watermarks, credits or licence files.

## 11. Verification duties per stage

- Stage 00 (doc lock): verify every source's current licence posture and
  every tool version/licence in `15-asset-sources-and-tools.md`; record date
  and evidence in the repo. Do not invent versions that cannot be verified.
- Slice stages 00–09: only assets needed for the third-person platformer
  slice, each with a complete record; screenshot gate includes the Licences
  panel.
- Every stage that adds a source, kind or licence: amend this document first,
  then implement; tests in `10-testing-contracts.md` cover refusal paths.
- Release stages: re-verify a sample of records against live source pages
  and re-check tool licences against shipped binaries.

## 12. Failure and refusal behaviour

- Refusal messages are short, plain, fa/en, and say what to do instead:
  pick another asset, import your own, or generate procedurally.
- A refused asset leaves no partial files, no record marked verified, and no
  scene change; the attempt is logged in project history.
- If a source site is unreachable, search degrades to the local library and
  procedural generation; the tool never falls back to an unapproved mirror.

## 13. Open questions for doc lock

- Exact CC BY versions, if any, to admit beyond CC0 for OpenGameArt items.
- Whether Sketchfab CC0 download requires account/API terms that change the
  integration shape; verify terms at stage 00 before building the client.
- Font licensing for bundled fa/en fonts (must be verified per font file).
- Whether any Quaternius pack needed for the slice carries conditions that
  require a different default character source.
