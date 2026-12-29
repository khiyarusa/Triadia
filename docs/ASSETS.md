# ASSETS.md — asset import, content-addressed store, provenance and CC0 registry

Stage 05 implements the single asset pipeline in the Rust `asset-pipeline`
crate. Every asset enters the project through the core, is stored by content
hash under `assets/`, gets a provenance record in `assets.manifest.json`, and
is installed into IR through the Command Bus (`installAsset`, one transaction,
preview/Diff/Undo). Svelte only presents the UI; Three.js preview and Godot
codegen read the same IR `AssetRef` records.

## Supported formats and validation

| Kind | Formats | Validation / inspection |
|---|---|---|
| Model | `.gltf` (JSON, embedded or data-URI buffers), `.glb` | glTF 2.0 header/version, chunk/declared-length checks, meshes, primitive POSITION/indices accessors, PBR materials, skins/joints, animation clips + durations, morph targets, bounds/unit guess, missing external textures warning, non-manifold edges + degenerate triangle warnings, unsafe path refusal, external buffer refusal (must be packed/embedded). Broken files fail cleanly in fa/en. |
| Texture / material | PNG, JPG/JPEG, WebP | signature + header dimensions/bit depth, sRGB vs linear tagging from map name (`albedo`/`color` → sRGB; `normal`, `roughness`, `metalness`, `_ao`, `occlusion`, `height`, `displace`, `_arm` → linear), mipmap flag, PNG downscale via triangle filter (64–2048 px on request), 16384 px sanity cap. |
| Audio | WAV (PCM 8/16-bit), OGG, MP3 | RIFF/WAVE chunks, channels, sample rate, bits, exact duration and peak for WAV; OGG/MP3 header validation (duration unknown in this slice, warned honestly); optional peak-normalisation to 0.9 full scale for WAV. |
| Archive | ZIP bundles (ambientCG material sets) | Stored/deflate only, rejects encrypted entries, path traversal and bomb/size cap; extracts PNG map set sorted deterministically, picks the color/albedo map as primary and keeps the other maps as component files. |

Optimisation on import (slice): texture downscale/compress (PNG) and WAV
peak normalisation are implemented and the original bytes are kept as a
content-addressed component file with `optimizedVariants` recorded. Mesh
decimation is **not** in the slice; meshes are validated against per-asset /
per-scene triangle budgets and oversized assets get explicit fa/en warnings.
Full mesh decimation/LOD lands with the optimisation stages (37/56) and is
listed as a known gap in PROGRESS.

## Content-addressed store and provenance

Project folder layout (created by the core):

```
<project>.triadia/
  assets/<sha256>.<ext>          content-addressed deduplicated asset files
  thumbnails/<sha256>.png        deterministic 128×128 PNG thumbnails
  assets.manifest.json           IR AssetRefs + extended provenance records
```

Each installed asset records in `assets.manifest.json` (and the IR `AssetRef`):
asset id, display/original name, kind, source, source URL, author, licence,
licence URL, licence evidence, retrieved/imported date, SHA-256, original and
optimised bytes, triangles, texture width/height/format/colour space/maps,
audio duration/sample rate, rig bones/animations/morph targets, thumbnail
path, component files, optimised variants, fa/en warnings, attribution and
verification state. `ProjectStore.save` re-syncs the manifest with the IR
asset list so Undo/remove drops records cleanly while keeping existing
records intact.

Thumbnails are generated deterministically from bytes + content hash: textures
are resized to 128×128, WAV audio draws its waveform, models draw an
isometric box from their bounds, and JPG/WebP have a hash-palette fallback
(no JPEG decoder in the slice). Cached by content hash in `thumbnails/`.

## Licence policy

Policy is centralised in `ir::licence` and enforced in IR validation, the
asset pipeline and the registry:

- **CC0 / public domain** — preferred; no attribution required, source and
  author still recorded.
- **CC BY / MIT / Apache / BSD / OFL** — allowed with attribution recorded in
  the report.
- **User-supplied** — recorded as “user-supplied, rights asserted by user”
  with a one-time rights reminder in the import UI.
- **Blocked by default** — empty/unknown/unlicensed, All Rights Reserved,
  non-commercial (NC), no-derivatives (ND), share-alike (SA), GPL/proprietary,
  personal/editorial/watermark wording. Blocked assets fail validation with
  `LICENCE_UNKNOWN` fa/en and cannot be installed or exported.

The licence report (`/api/projects/:id/licence-report?format=txt|json`, UI
buttons in Assets) lists every asset with source URL, author, licence,
evidence, date, SHA-256, size, triangles, variants, attribution and the
engine/font licences (Godot 4.8-stable MIT, Vazirmatn OFL-1.1). Any missing
record or blocked licence marks the report `blocked` and `export_gate` refuses
export.

## CC0 registry

Two approved CC0 sources behind one search API (Rust
`RegistryClient`, UI Assets → CC0 registry):

- **Poly Haven** — 1K PNG textures from the public API; 8 curated real items
  in `crates/asset-pipeline/fixtures/registry_snapshot.json` (metadata, URLs
  and sizes captured verbatim 2026-12-26).
- **ambientCG** — 1K PNG PBR material bundles (ZIP); 8 curated real items in
  the snapshot.
- **Kenney** — listed as an approved source; the site returns HTTP 403 to
  automated fetches (checked 2026-12-26), so slice installs are browse-and-link
  only rather than scraping.

Search is offline-first: the bundled snapshot is always available; cached
snapshot files in the app data `cache/registry/` are merged in; thumbnails are
downloaded once and cached in `cache/registry_thumbs/` (offline afterwards).
Downloads are HTTPS-only, host-allowlisted (`dl.polyhaven.org`,
`cdn.polyhaven.com`, `ambientcg.com`, `acg-media.struffelproductions.com`),
size-capped (100 MB per asset, 200 MB request) and always confirmation-gated:
the API returns `409 CONFIRMATION_REQUIRED` with source/licence/size/author/
destination until the caller sends `confirmed: true`; the UI shows a confirm
modal with the same fields before installing.

## Budgets per preset

| Preset | Max scene triangles | Max asset triangles | Max texture side | Max asset bytes |
|---|---|---|---|---|
| weak | 250,000 | 40,000 | 512 | 16 MB |
| balanced | 750,000 | 150,000 | 1024 | 64 MB |
| ultra | 2,500,000 | 500,000 | 2048 | 256 MB |

The Assets panel shows the active preset's limits and lists every asset over
budget or missing a record with fa/en messages (`budget_issues` in
`asset-pipeline`). Import options can downscale PNG textures to 512/1024/2048
to stay inside the active preset.

## Agent tools

`agent-tools` now carries the bilingual tool catalogue with inputs, outputs,
token-cost estimates, confirmation classes and caps. Stage 05 tools:
`search_assets` (read-only, no confirmation, source/kind filters enforced,
max 50), `download_install_asset` (download confirmation always, 100 MB/asset,
26 token estimate), `import_asset` (rights acknowledgement required),
`optimize_asset`, `query_scene`, `validate_project`. User text (including
prompt-injection attempts) is treated strictly as search data and cannot
change filters or trigger tools. Asset downloads/installs use the same
pipeline and Command Bus as the UI; the evidence agent path shows the confirm
gate, applied Diff, audit entry and UI Undo restoring the exact hash.

## Failure atomicity

Import/install validates and prepares bytes in memory first; content files
are written atomically (temp + rename, deduplicated by SHA-256) and the
provenance record is written before the Command Bus commit. If the commit
fails, the record is restored/removed and only files created by this call are
deleted, leaving the project hash and manifest unchanged. Failed imports
return bilingual guidance (e.g. `GLTF_BAD_ACCESSOR`) and never touch IR.

## Stage 33 — asset library and CC0 browser

- **Catalogue**: `crates/asset-pipeline/fixtures/registry_snapshot.json`
  (verified 2026-12-29) now holds 24 real entries: the 8 Poly Haven textures,
  8 ambientCG material bundles, 6 Poly Haven 1K glTF models (ArmChair_01,
  barrel_03, stone_fire_pit, shrub_sorrel_01, painted_wooden_table,
  CheeseBox_01 with per-file URLs/sizes/SHA-256) and 2 OpenGameArt audio
  clips (`coin_drop.wav` CC0, `Distant tolling bell_3.mp3` CC BY 3.0 with
  credit obligation). Every new entry has a real page URL, licence evidence
  date and SHA-256; no invented assets.
- **Sources**: `/api/registry/sources` returns 6 curated sources with
  `obligationsFa/En`, `nonCc0` and `browseOnly` flags (Poly Haven, ambientCG,
  OpenGameArt; Kenney, Quaternius and Sketchfab as browse-and-link only).
- **Search**: `RegistryClient::search_filtered` filters by query/source/kind/
  style/licence/size; Persian synonyms (چوب، صندلی، سکه، صدا، سنگ، آجر، …)
  match the English catalogue. UI exposes source/kind/style/licence/size
  selects and Persian hint text.
- **Preview**: `GET /api/registry/preview?id=` returns asset metadata,
  licence class, fa/en obligations, attribution, source obligations and
  offline availability, cached as JSON in `cache/previews/`; thumbnails are
  cached in `cache/registry_thumbs/`; audio previews stream from
  `GET /api/registry/audio-preview?id=` and are cached once with checksum
  verification in `cache/registry_audio/`. UI preview modal shows a large
  image or audio player, obligations, attribution, tags, checksum, source
  link and offline note.
- **Install**: `POST /api/projects/:id/assets/install` requires confirmation
  (409 `CONFIRMATION_REQUIRED` with source/licence/obligations/attribution/
  size/expected SHA-256/companion file count). `download_registry_payload`
  downloads with curl `-C -` resumable `.part` files, enforces the 100 MB
  per-asset / 200 MB request cap, verifies SHA-256 (mismatch returns
  `DOWNLOAD_HASH_MISMATCH` and deletes the corrupted file), embeds glTF
  bundles into one self-contained glTF via data URIs, then runs the normal
  import/normalise/provenance pipeline and Command Bus `installAsset`.
  Unknown licences are blocked with `REGISTRY_LICENCE_BLOCKED`. The installed
  card offers “Place texture in scene” (Command Bus `createNode` with material
  texture reference) and the licence report lists the installed set.
- **Agent tools**: `search_assets` (read-only, source/kind/style/licence/size
  filters), `preview_asset` (read-only, obligations/attribution/offline),
  `install_asset` and `download_install_asset` (Download confirmation class,
  tier `download_install`, unknown licence blocked). Catalogue docs updated
  in docs/14 and docs/15.
