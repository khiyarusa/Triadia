# SOURCES.md — pinned tools, versions, licences

Verified at stage 00 on **2026-12-26** against official sources (release pages,
npm registry, licence texts). Machine-readable evidence lives in
`docs/pins.json`. A pin change is its own reviewed commit with a licence
re-check; never silently upgrade mid-stage.

## Engine

- **Godot 4.8-stable**, released **2026-12-10**. Licence: **MIT**
  (`LICENSE.txt` from the `4.8-stable` tag verified: Copyright (c) 2014-present
  Godot Engine contributors; Copyright (c) 2007-2014 Juan Linietsky, Ariel
  Manzur; MIT permission text). Godot is the engine/export runtime — not built
  from scratch.
  - Verified `--version` output: `4.8.stable.official.6b1d9928d`
  - Linux x86_64 binary zip: `Godot_v4.8-stable_linux.x86_64.zip`, 66,987,858
    bytes, SHA-256 `df6cc1aa1dab73ae61bfe9607a4cbcd8e9d8312f1c2792bc7234c2c3bb3b8893`
  - Export templates: `Godot_v4.8-stable_export_templates.tpz`, 1,351,038,273
    bytes (~1.3 GB), SHA-256 `b8469c093e25fab3b78c8e3e12474cd962550116ba363eac7bb83adc9c730c78`
  - Fetch script: `scripts/fetch-godot.sh` (never fetches `latest`, resumes,
    checks SHA-256 before unpacking, disk-space pre-check for templates).
  - What's new: https://godotlearning.com/blog/godot-4-8-whats-new
  - Android export: https://docs.godotengine.org/en/stable/tutorials/export/exporting_for_android.html
  - Renderers: https://docs.godotengine.org/en/latest/tutorials/rendering/renderers.html
- Renderers: **Forward+** (capable PCs), **Mobile**, **Compatibility**
  (weak systems / Android fallback). Graphics presets map onto these;
  documented in `docs/GRAPHICS-PRESETS.md` (added with preset mapping).

## Android toolchain (verified stage 00)

- JDK **17** (Eclipse Temurin 17 LTS on CI runner; `java` is not installed on
  moz1 — heavy Android build runs on GitHub Actions).
- Android SDK API **36** and build-tools **36.1.0**: both verified present in
  Google's official repository manifest `repository2-3.xml` on 2026-12-26.
- APK installable is the export criterion; AAB optional for stores.
- Signing keys are user-owned; debug/test APK only in the slice; never stored
  in repo/project/logs/bundles.

## Tools pinned (verified at stage 00)

| Tool | Role | Version | Licence | Source |
|---|---|---|---|---|
| Godot | Engine, Play, export | 4.8-stable (2026-12-10) | MIT | github.com/godotengine/godot/releases/tag/4.8-stable |
| Three.js | In-editor 3D preview | 0.188.0 | MIT | npmjs.com/package/three/v/0.188.0 |
| Blender (headless) | External model conversion only | 5.3.1 | GPL-3.0-or-later (external process only, never linked/shipped) | github.com/blender/blender/releases/tag/v5.3.1 |
| glTF Transform | glTF optimisation/inspection | 4.5.1 | MIT | npmjs.com/package/@gltf-transform/cli/v/4.5.1 |
| meshoptimizer | Mesh simplification/LOD | 1.3.0 | MIT | github.com/zeux/meshoptimizer/releases/tag/v1.3 |
| Draco | Mesh compression | 1.5.9 | Apache-2.0 | github.com/google/draco/releases/tag/1.5.9 |
| KTX-Software | Texture compression (KTX2/Basis) | 4.4.2 | Apache-2.0 | github.com/KhronosGroup/KTX-Software/releases/tag/v4.4.2 |
| FFmpeg | Optional external media conversion | 9.1 | LGPL-2.1-or-later / GPL-2.0-or-later by build config | ffmpeg.org/releases/ |
| Rust | Core toolchain | 1.92.0 (pinned `rust-toolchain.toml`) | MIT OR Apache-2.0 | rust-lang.org |
| Bun | UI package manager/build | 1.5.0 | MIT | bun.sh |
| Node.js | Pinned JS fallback | 26.15.1 (`.nvmrc`) | MIT | nodejs.org |
| Vazirmatn | Bundled fa/en font | v33.003 | OFL-1.1 | github.com/rastikerdar/vazirmatn/releases/tag/v33.003 |

Font files are bundled locally in `ui/public/fonts/` with `OFL.txt`;
SHA-256 values are recorded in `docs/pins.json` and checked by
`scripts/verify-pins.py`. No web-font fetch at runtime.

## Asset sources (verified 2026-12-26)

- **Poly Haven** — CC0, confirmed on https://polyhaven.com/license (API asset
  list returned 522 models). Approved for registry metadata and CC0 assets.
- **ambientCG** — CC0, confirmed on https://ambientcg.com/license.
- **Kenney** — CC0, confirmed on https://kenney.nl/support; official
  distribution only.
- **Quaternius** — per-pack licence; site refers to CC0 packs, read each pack
  before install.
- **OpenGameArt** — mixed; only explicit CC0/compatible items, per-item check.
- **Sketchfab** — CC0 filter + per-model download terms
  (https://sketchfab.com/features/download); account/download terms apply.
  Slice: browse-and-link only, not enabled for agent downloads.

Stage 05/33 registry snapshot: `crates/asset-pipeline/fixtures/registry_snapshot.json`
(verified 2026-12-29) holds 24 curated real assets: 8 Poly Haven 1K PNG
textures, 8 ambientCG 1K PNG material bundles, 6 Poly Haven 1K glTF models
(ArmChair_01, barrel_03, stone_fire_pit, shrub_sorrel_01,
painted_wooden_table, CheeseBox_01) and 2 OpenGameArt audio clips
(`opengameart:coin_drop` WAV, CC0 1.0 Universal, author Vinrax; SHA-256
`2965ecdd82bfefca244eab761597d9409b8ec8dcac18345c125e98b4abf5e21f`; and
`opengameart:distant_tolling_bell` MP3, CC BY 3.0, author Fun Gi Development,
attribution required; SHA-256
`da37d964e854feda996db614fb37eb505a5f67c194668e7b013b068ee644980c`).
OpenGameArt pages were checked per item on 2026-12-29 (CC0/CC BY only, no
scraping; `opengameart.org` added to the download allow-list). Kenney returned
HTTP 403 to automated fetches on 2026-12-26 and stays browse-and-link only.
Model entries record every companion file URL, size and SHA-256; the app
assembles the glTF locally from the official Poly Haven CDN files.

Every downloaded/installed asset records source URL, author, licence,
download date and SHA-256 in the project's `assets.manifest.json` and licence
report. Unknown-licence content is blocked by default.

## Dependency policy

Lockfiles (`Cargo.lock`, `ui/bun.lock`) are committed. `scripts/licence-scan.py`
generates `LICENSES.md` and fails CI on unknown or copyleft-linked licences.
