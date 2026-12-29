# Stage 33 evidence — asset library and CC0 browser

All artefacts come from the running editor/server (`app-shell` + `ui/dist`) on
moz1 with real registry downloads (Poly Haven glTF bundle + texture,
OpenGameArt audio), real Command Bus installs and the project licence report.
OpenGame GUI (https://opengame.io/gui) was browsed as a UI layout/density
reference only before designing the browser/preview/obligations modal; no
pictures were copied or shipped and final UI art is original.

## What was built

- **Curated catalogue and sources**: `registry_snapshot.json` verified
  2026-12-29 holds 24 real assets (8 Poly Haven textures, 8 ambientCG
  material bundles, 6 Poly Haven 1K glTF models with every companion file's
  URL/size/SHA-256, and 2 OpenGameArt audio clips: CC0 `coin_drop.wav` and
  CC-BY 3.0 `Distant tolling bell_3.mp3`). Six sources returned by
  `/api/registry/sources` carry fa/en obligations, `nonCc0` and `browseOnly`
  flags; unknown-licence assets are blocked before install.
- **Search/filters**: Rust `RegistryClient::search_filtered` by
  query/source/kind/style/licence/size with Persian synonyms (چوب، صندلی،
  سکه، صدا، سنگ، آجر، …); UI select filters and a Persian hint line.
- **Preview and offline cache**: `/api/registry/preview` returns licence
  class, fa/en obligations, attribution, source obligations and offline
  availability and caches preview JSON under `cache/previews/`; thumbnails
  are cached; `/api/registry/audio-preview` caches audio once with SHA-256
  verification and works offline afterwards. UI preview modal shows a large
  image or an audio player, obligations, attribution, tags, checksum and
  source link.
- **Resumable, verified downloads**: curl `-C -` `.part` downloads with
  size caps, per-file SHA-256 verification (mismatch returns
  `DOWNLOAD_HASH_MISMATCH` and deletes the corrupt file), glTF bundle
  embedding into one self-contained glTF, then the normal model/texture/audio
  import/normalise/provenance pipeline and Command Bus `installAsset`.
  Install confirmation shows source/licence/obligations/attribution/size/
  expected hash/companion file count. Installed cards offer “Place texture in
  scene”; licence report lists exactly the installed set.
- **Agent tools**: `search_assets` (new filters), `preview_asset` (read-only),
  `install_asset` plus compatibility `download_install_asset` (Download
  confirmation class, `download_install` tier, unknown licence blocked).
  Docs updated: `docs/ASSETS.md`, `docs/14-agent-tool-catalogue.md`,
  `docs/15-asset-sources-and-tools.md`, `SOURCES.md`.

## Evidence files

- `ui-flow.log`, `console.log`: weak slice in fa/en — registry tab 24 cards;
  Persian search «چوب» returned 5 wood matches in RTL UI; filter audio +
  attribution + small returned the CC-BY bell with “Attribution required”
  badge; sources list showed obligations; model preview modal + licence
  dialog (obligations/attribution/checksum) in fa/en; real ArmChair_01
  glTF-bundle install recorded `asset-4c3b122c28cc`, Poly Haven,
  CC0 1.0 Universal, glTF, 5626 triangles, 0.85×1.06×0.77 m; real asphalt
  texture install `asset-2aaa24b429b3`, 2,337,475 bytes; placed via Command
  Bus as `asset-tex-…` with `material.textureAssetId` (nodes 16→17); audio
  preview endpoint 200, 249,942 bytes, SHA-256 matches recorded
  `2965ecdd…`, cached; 3 assets installed; licence report lists exactly the
  3 installed assets, `blocked=false`; console errors 0, expected blocked 0.
- `agent-path.log`: unconfirmed install 409 `CONFIRMATION_REQUIRED` with
  source/licence/obligations/attribution/expected SHA-256/details; confirmed
  agent install 200 `checksumVerified=true`, `checkedFiles=1`, record source
  OpenGameArt, licence CC0, hash `2965ecdd…`; catalogue exposes
  `search_assets` 10 read, `preview_asset` 4 read, `install_asset` 26
  download_install; preview cache file present.
- `licence-report.json`: real project licence report JSON for the 3 assets.
- `screenshots/stage-33-*.png` (13 files): `browse-{fa,browse-persian-fa,en}`,
  `filter-non-cc0-en`, `sources-fa`, `preview-{fa,en}`,
  `licence-dialog-{fa,en}`, `installed-in-scene-{fa,en}`,
  `installed-list-fa`, `audio-preview-fa` (copied in `docs/evidence/stage-33/`).
- `tests.log`: `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green (109 ok result lines, 0 failed): new
  asset-pipeline stage33 filters/synonyms/obligations/checksum-cleanup/
  glTF-embed/offline-audio test; command-bus stage33 install→remove prior
  hash, undo-all exact, save/load identity, proptest install/remove undo+redo;
  app-shell stage33 HTTP search/filters/sources/preview-cache/obligations/
  unknown-licence 422/confirmation gate/catalogue; all prior suites green.
- `ui-check.log` 0 errors (119 warnings), `ui-test.log` 26/26,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins verified.

## Known gaps

- Model preview uses the source's cached 3D thumbnail render plus metadata;
  interactive turntable preview of the downloaded mesh is not built (the
  installed model is validated/recorded and placed via character system in
  later stages).
- Existing 16 stage-05 texture/material entries have no recorded upstream
  SHA-256 (hash of downloaded bytes is still recorded on install); all new
  model/audio entries verify recorded SHA-256.
- Kenney, Quaternius and Sketchfab remain browse-and-link only (no automatic
  download); OpenGameArt entries are curated per-item and audio-only in this
  catalogue.
- "Place texture in scene" applies texture/material assets to a preview box;
  audio/model placement uses their own systems in later stages.
