# 15 — Asset Sources and Ready Tools: Pins and Verification

Status: pinning register. Product name tentative: **Triadia** (no suffix,
unconfirmed). Rule of this document: **do not invent exact versions that
cannot be verified.** Where a version is recorded below it comes from the
documentation brief; stage 00 verifies it against the official source and
corrects this register before doc lock. Licence names given are those the
project is confident of; each is still marked verify.

## 1. Pin-at-stage-00 verification procedure

Stage 00 is not complete until every row in §3 and §4 has evidence:

1. Open the official source (project site, official repository releases, or
   official documentation) — never a mirror, blog or package aggregator
   summary alone.
2. Record: exact version string, release date, licence name, licence text
   location, download URL, file size, and SHA-256 of the downloaded
   artefact where one is fetched.
3. For tools with platform variants, record each variant Triadia will ship
   or invoke (Windows/Linux/macOS, Android templates) separately.
4. Check compatibility constraints between rows (engine vs. templates,
   engine vs. JDK/SDK, library vs. engine version) and record the matrix.
5. If reality contradicts this document, amend this document first, note
   the correction in PROGRESS, then build against the corrected pin.
6. Store evidence in the repo (pins file plus licence texts or links with
   access dates). Secrets never appear in evidence.
7. Re-run the same procedure for every pin bump, however small; a patch
   bump is still a new binary and a new licence check.

Verification states used below: **recorded** (from brief, awaiting stage 00
evidence), **verify** (must be confirmed at stage 00), **pinned** (evidence
stored, hash recorded). Nothing is "pinned" until stage 00 evidence exists.

## 2. Asset sources register

Policy detail lives in `08-assets-licences.md`; this is the register the
stage 00 check works through.

| Source | Supplies | Licence posture | State |
|---|---|---|---|
| Poly Haven | HDRI, textures, models | CC0, confirm per asset page | verify |
| ambientCG | PBR material sets | CC0, confirm per asset page | verify |
| Kenney | Low-poly models, audio, UI | CC0, official distribution only | verify; 403 on automated fetch, browse-and-link only |
| Quaternius | Animated low-poly packs | Per-pack licence, read each pack | verify per pack |
| OpenGameArt | Mixed community assets | Only explicit CC0/compatible items | verified per item 2026-12-29 (CC0 WAV + CC BY 3.0 MP3 registered) |
| Sketchfab | Community models | CC0 filter + per-model check | verify per model |

Stage 00 checks per source:

- Current licence statement location and wording; capture date.
- Download mechanism and terms: account required? API available? Rate
  limits? Redistribution terms for bundled starter content?
- Whether search can be filtered by licence server-side (mandatory for
  Sketchfab CC0; preferred everywhere).
- File formats offered (glTF preferred; OBJ/FBX accepted via import path).
- Attribution requirements in practice, not only in licence name.
- For Quaternius: licence of each pack the slice/templates intend to use,
  recorded pack by pack; no blanket assumption.
- For Sketchfab: whether CC0 download terms permit Triadia's integration
  shape at all; if terms forbid it, Sketchfab becomes browse-and-link only
  or is removed by amendment.

Per-asset records at runtime still capture source, URL, licence, date,
hash, size, polygons and LOD for every installed asset; this register does
not replace those records.

## 3. Engine and export toolchain

### 3.1 Godot Engine

- Recorded pin: **Godot 4.8-stable, released 2026-12-10**.
- Licence: **MIT** (confident; verify licence text at stage 00).
- Role: Play runtime and Android/PC export runtime. Not built from
  scratch; Triadia never forks the engine without an amendment.
- Export templates: approximately **1.3 GB** full set (recorded; verify
  exact size per target subset). Templates must match engine version
  exactly; hash-verified after download and before export.
- Stage 00 evidence: official release page, licence text, template sizes
  and hashes, supported export targets from each host OS.

### 3.2 Android toolchain

- Recorded requirements: **JDK 17** and **Android SDK API 36** platform/
  build tools for the pinned Godot version (verify against Godot's Android
  export documentation for that exact version).
- Licences: JDK distribution licence depends on the chosen distribution —
  record the exact distribution and its licence at stage 00; Android SDK
  components carry Google SDK terms — record what Triadia downloads, what
  the user accepts, and never redistribute SDK components inside Triadia
  or exported games beyond what terms permit.
- Signing: user keystore, local only (see `11-security.md` §6).

### 3.3 Host build tools

- Rust toolchain: version pinned at stage 00 to a verified stable;
  licence MIT/Apache-2.0 dual (confident; verify).
- Node.js / package manager for Svelte/TypeScript UI build: exact versions
  pinned at stage 00; licences recorded per package in the lockfile audit.
- Svelte: MIT (confident; verify). TypeScript: Apache-2.0 (confident;
  verify). Three.js: MIT (confident; verify), preview only.

## 4. Ready tools register

Each tool is used as-is, pinned, and replaceable. Triadia's own logic lives
in the Rust core; these tools do bounded jobs behind catalogue tools.

| Tool | Job in Triadia | Licence (confident, verify) | Integration rule |
|---|---|---|---|
| Three.js | Editor 3D preview | MIT | Bundled library; preview only, not in exports |
| Blender (headless) | Mesh repair, conversion, baking where needed | GPL | External process only; never linked/shipped in Triadia or games |
| glTF Transform | glTF optimisation, inspection, compression steps | MIT | Library/CLI pinned; outputs validated |
| meshoptimizer | Mesh simplification/optimisation, glTF compression | MIT | Library pinned; error bounds tested |
| Draco | Geometry compression where beneficial | Apache-2.0 | Optional per asset; decode cost vs. size judged |
| KTX / KTX-Software | GPU texture compression (KTX2/Basis) | Apache-2.0, verify components | Pinned; per-tier texture pipeline |
| FFmpeg | Audio/video conversion where needed | LGPL/GPL by build config | Only verified LGPL-compatible config may ship; else external optional |
| FreeCAD + freecad-mcp | Parametric hard-surface models (buildings, weapons, vehicles, bridges, furniture) generated by in-tool agent tools | LGPL-2.1-or-later (FreeCAD); freecad-mcp licence to verify at pin | External process only (`freecadcmd` headless + Python API), never linked/shipped; approved 2026-12-28; execution only on CI / Amin's PC / roomy server, not installed on moz1 |

Per-tool stage 00 checks:

- Exact version and official download location; hash of artefact.
- Licence text captured; for FFmpeg, the exact build configuration and
  which codecs are enabled, because configuration decides LGPL vs. GPL.
- For Blender: confirm headless invocation terms and that no Triadia code
  links Blender internals; input/output files only.
- For KTX: licence of each component actually used (library, tools,
  Basis transcoder) recorded separately.
- For FreeCAD + freecad-mcp (approved 2026-12-28): pin exact FreeCAD and
  freecad-mcp versions and verify the LGPL-2.1-or-later text and freecad-mcp
  licence before first execution; headless invocation must use `freecadcmd`
  and the Python API only; outputs OBJ/STL/glTF enter the asset registry with
  version, SHA-256 hash and LGPL licence recorded, generator script kept in
  the repo, decimate/UV via Blender headless, weak-system budgets respected.
  Organic/character models are not FreeCAD work. Never install FreeCAD on
  moz1; execution host must be pinned in the run evidence.
- Platform availability for Windows/Linux/macOS hosts; a tool missing on
  a host degrades to a documented alternative, never a silent skip.
- Size of each tool as shipped/downloaded, counted in first-run download
  honesty (see export doc §3, §8).

## 5. Dependency policy beyond named tools

- Rust crates and npm packages: lockfiles committed, licence audit in CI,
  new dependency requires licence check and size/performance justification.
- No dependency with non-commercial, no-derivatives or unknown licence.
- Copyleft dependencies only as external processes (Blender pattern) or
  not at all, unless an amendment deliberately accepts the obligations.
- Dependency updates follow §1 step 7: evidence, tests, parity, then pin.

## 6. Fonts and bundled starter content

- Bundled fa/en fonts: exact font files recorded with licence per file
  (verify at stage 00); only licences permitting embedding in Triadia and
  exported games are admitted.
- Starter scenes/templates: every bundled asset has a complete record
  (source, URL, licence, date, hash, size, polygons, LOD) before the stage
  that bundles it is complete.
- Icons/UI artwork: same rule; no stock asset without a record.

## 7. What stage 00 must hand back

- This register with every row moved from recorded/verify to pinned, or
  corrected with the reason stated.
- A pins file in the repo: name, version, licence, URL, size, hash,
  access date for every tool and template set.
- Compatibility matrix: Godot ↔ templates ↔ JDK/SDK; Three.js ↔ preview;
  conversion tools ↔ glTF version.
- List of anything that could not be verified, with the fallback chosen.
  Unverified items block the stages that need them, not the whole project.

## 8. Ongoing duties

- Band gates re-check source postures and tool licences for anything new
  added in that band.
- Release band: full audit of shipped binaries against this register and
  bundled assets against their records.
- A source or tool whose terms change adversely is suspended by update;
  existing verified asset records remain valid evidence for assets already
  downloaded under the old terms, and users are told plainly.

## 9. Worked verification record (shape only)

Each pinned row is recorded in the repo pins file with these fields;
values below are placeholders showing shape, not verified facts:

| Field | Example shape |
|---|---|
| Name | Godot Engine |
| Version | exact string from official release page |
| Licence | licence name plus where the text was read |
| Source URL | official download page, copied verbatim |
| Artefact | file name, size in bytes, SHA-256 |
| Access date | date the evidence was captured |
| Verified by | stage and evidence reference in PROGRESS |
| Compatibility | rows it was checked against |
| Notes | constraints, variants, or fallback chosen |

Rules for the record itself:

- One row per artefact variant; a Windows editor build and Android export
  templates are different rows with different hashes.
- Licence evidence is a captured text or a dated link to the official
  licence page; a search-result snippet is not evidence.
- Hash is computed on the downloaded artefact, not copied from a forum,
  wiki or third-party mirror.
- If an official hash is published, both hashes are recorded and must
  match; a mismatch stops the pin until explained.
- Corrections keep history: the old row is marked superseded with reason,
  never silently overwritten, so a later audit can see what changed.
- The pins file contains no secrets, no account names and no private
  paths; it is safe to commit and to show users.
- Export and first-run setup read the pins file, so what the tool
  downloads is exactly what this register verified — no second list.

## Stage 33 register update (2026-12-29)

- OpenGameArt is enabled for the registry allow-list with per-item licence
  checks: `opengameart:coin_drop` (CC0 1.0 Universal, Vinrax) and
  `opengameart:distant_tolling_bell` (CC BY 3.0, Fun Gi Development,
  attribution required). Only items whose own page states CC0 or CC BY are
  listed; no scraping or hotlinking.
- Poly Haven glTF 1K models registered (6 entries) with every companion file
  (`.bin` + textures) URL, byte size and SHA-256 from the official files API
  and CDN; Triadia downloads and embeds them into one glTF before the normal
  model-import pipeline (scale/origin/material validation).
- FreeCAD/freecad-mcp register entries from stage 28 remain unchanged: not
  installed on moz1, execution only in CI/Amin's PC/roomy server, LGPL
  recorded for generated assets, script kept in repo, organic/character
  models excluded.
