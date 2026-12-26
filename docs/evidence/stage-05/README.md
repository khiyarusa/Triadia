# Stage 05 evidence — Asset import (glTF) and CC0 registry

Real artifact: Rust `app-shell` serving the Svelte 5 `ui/dist` build, driven by
`scripts/capture-stage05.mjs` in headless Chromium (1280×720) against a freshly
created `slice-v1` project. All screenshots/logs here come from that run.

## What shipped

- **`asset-pipeline` crate** with glTF 2.0 JSON/GLB inspection (meshes,
  PBR materials, skins/bones, animation clips+durations, morph targets,
  bounds/unit guess, missing-texture + non-manifold/degenerate warnings,
  unsafe-path/external-buffer refusal), texture header inspection + sRGB/linear
  tags + PNG resize, WAV/OGG/MP3 inspection + WAV peak normalisation, safe ZIP
  reader for ambientCG material bundles (path-traversal/bomb/accepted-method
  checks), SHA-256 content-addressed deduplicated store, deterministic
  thumbnails (texture resize / audio waveform / model box), provenance records
  in `assets.manifest.json`, preset budget checks/warnings, deterministic
  licence report + export gate, and a two-source CC0 registry (Poly Haven +
  ambientCG snapshot captured verbatim 2026-12-26, offline cache merge,
  allowlisted HTTPS downloads).
- **Central licence policy** in `ir::licence` applied by IR validation,
  pipeline and registry: CC0 preferred, permissive attribution allowed+flagged,
  user-supplied recorded, NC/ND/SA/unknown/empty blocked fa/en.
- **App-shell routes**: registry search/sources/thumb (cached), project asset
  import/install/details/thumb, licence report txt/json, agent tool catalogue.
  Download/install is confirmation-gated (`409 CONFIRMATION_REQUIRED` with
  source, licence, size, author, destination), atomic on failure, and commits
  `installAsset` through the Command Bus (one Undo step).
- **Assets panel UI** (fa/en, RTL verified in screenshots): Installed (provenance
  cards, thumbnails, licence/shape/rig/map info, warnings, budget box, remove
  confirm, licence report downloads), CC0 registry (search/filter across both
  sources, real cached thumbnails, confirm modal before install), Import file
  (rights reminder, licence choice, texture max-size, WAV normalise, inline
  bilingual errors).
- **Agent tools catalogue** in `agent-tools` with fa/en names, inputs, cost
  estimates, confirmation classes and caps (`search_assets`,
  `download_install_asset`, `import_asset`, `optimize_asset`, etc.).
- **Docs/tests**: `docs/ASSETS.md`, `docs/EDITOR.md`, updated `SOURCES.md`,
  test corpus in `crates/asset-pipeline/fixtures/` (rigged+animated glTF,
  missing-texture glTF, broken accessor/truncated GLB, PBR PNG set, WAV tone,
  broken WAV, ZIP bundle/traversal ZIP, curated real registry snapshot).

## Real-artifact flow (`ui-flow.log`)

- Assets panel registry showed 16 real CC0 items (Poly Haven + ambientCG) with
  cached thumbnails; search “brick” returned 1; fa/en screenshots captured.
- One-click install confirmation modal showed source, licence, size,
  destination; confirm installed `Brick Wall 001` via Command Bus
  (assets 0→1, undoDepth +1); provenance card shown in fa/en.
- Local glTF import: `rigged_anim.gltf` → rig bones=2, animation `Walk`,
  morph targets=1, triangles=1, SHA-256 `6d48a7e3bd9f…`.
- Local audio import: `tone.wav` → duration 0.25 s, sample rate 22050,
  variant `normalized`.
- ambientCG material bundle install (`Facade 023 A`): 13 maps recorded,
  PNG resized to 512×512 (`568,825 → 296,381` bytes) with original kept.
- Broken glTF failed cleanly in en/fa (“A primitive references a POSITION
  accessor that does not exist.” / «یکی از primitiveها به accessor ناموجود
  اشاره میکنه.») and the exact IR hash was unchanged.
- Licence report downloaded from real UI (`licence-report.txt` 2691 chars,
  4 assets, CC0, Godot 4.8-stable, Vazirmatn, `Export gate: clear`;
  `licence-report.json` also saved). Manifest sample:
  `assets.manifest.sample.json`.
- UI Undo removed the last installed material bundle cleanly: assets 4→3,
  manifest records 3, earlier asset set restored.
- Agent path (`agent-path.log`): HTTP install without confirmation returned
  `409 CONFIRMATION_REQUIRED` with fa/en text/source/licence/size; confirmed
  install as `actor=agent`, tool `download_install_asset`, cost 24, Command Bus
  Diff fa/en (`دارایی «metal_plate_diff_1k.png» با مجوز CC0 1.0 Universal
  اضافه میشه` / `Asset "metal_plate_diff_1k.png" installs with licence CC0 1.0
  Universal`), audit entry visible in UI modal, texture resized to 512×512;
  UI Undo restored the exact pre-agent hash and manifest records (3).
- Console: 0 unexpected errors; two expected 422 responses from the intentional
  broken-glTF import tests (`console.log`).

## Weak-profile measurements (moz1 2 vCPU / 2 GB, `performance.log`)

- Registry search API 3.2 ms; asset details 2.9 ms; PNG 256→128 resize import
  252.7 ms (182,667 → 14,649 bytes).
- Real UI timings on weak=1: project load + assets panel 4,626 ms (includes
  software WebGL scene + panel); glTF rig import UI 5,487 ms; registry
  download+install UI 12,381 ms (2.3 MB PNG download + resize + hash +
  thumbnail + manifest). All operations finished inside the 200 MB/100 MB caps.
- Preset budget limits tested in `tests.log` (weak 512 px / 40k asset tris,
  balanced 1024 px / 150k, ultra 2048 px / 500k; oversize warnings fa/en).

## Tests and checks

- `tests.log`: 15/15 asset-pipeline tests (glTF rig/anim/morph/missing
  texture/broken files/GLB, texture tags+resize, audio normalise, ZIP safe +
  traversal, content-addressed dedupe/thumbnails, provenance+cleanup, licence
  policy, registry search/cache/URL allowlist/caps, budgets/report/export gate,
  manifest byte round-trip, model/audio prepare; proptest fuzz bytes +
  licences), 3/3 agent-tools (catalogue bilingual/cost/confirmation, search
  filter injection + caps, install/import/optimize range validation),
  12/12 IR tests (incl. licence gate), 20/20 Command Bus tests, app-shell smoke
  extended with registry search, download-confirmation gate, glTF import,
  provenance manifest, licence report, failed-import atomicity and asset Undo.
- `ui-test.log`: 22/22 vitest (locale parity for all new strings, schemas,
  viewport). `ui-check.log` 0 errors; `ui-build.log` production build.
- `licence.log`: licence policy ok (120 crates, 96 npm packages; regenerated
  `LICENSES.md` for sha2/digest/base64/flate2) + Vazirmatn hashes + pins verified.

## Screenshots (fa + en)

- `registry-fa.png`, `registry-en.png` — real CC0 registry with thumbnails
- `confirm-install-fa.png` — confirmation modal with source/licence/size
- `installed-provenance-fa.png`, `installed-provenance-en.png` — provenance panel
- `import-gltf-provenance-fa.png` — rigged/animated glTF provenance
- `material-bundle-provenance-fa.png` — ambientCG material maps + resize
- `import-error-en.png`, `import-error-fa.png` — broken glTF clean failure
- `agent-installed-fa.png`, `agent-audit-fa.png`, `weak-assets-fa.png`
- Key shots copied to top-level `screenshots/stage-05-*.png`.

## Known gaps (stated plainly)

- Mesh decimation on import is not implemented in the slice; meshes are
  validated against budgets and over-budget assets produce explicit fa/en
  warnings. Full decimation/LOD belongs to stages 37/56.
- Texture resize currently supports PNG only (JPG/WebP are validated/tagged
  and pass through with a bilingual warning); KTX2/Basis compression is not
  available in the slice toolchain.
- OGG/MP3 duration is not parsed from headers (warned honestly); WAV has exact
  duration/peak/normalisation.
- Kenney returned HTTP 403 to automated fetches on 2026-12-26; listed as
  approved browse-and-link source, while Poly Haven and ambientCG are fully
  searchable + one-click installable from the committed real snapshot.
