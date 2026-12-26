# SOURCES.md — pinned tools, versions, licences

Verify every pin (exact version + licence) at stage 00 and record the
verified values here before building on them. A pin change is its own
reviewed commit with a licence re-check; never silently upgrade mid-stage.

## Engine

- **Godot 4.8-stable**, released **2026-12-10**. Licence: MIT.
  Godot is the engine/export runtime — not built from scratch.
  - What's new: https://godotlearning.com/blog/godot-4-8-whats-new
  - Android export: https://docs.godotengine.org/en/stable/tutorials/export/exporting_for_android.html
  - Renderers: https://docs.godotengine.org/en/latest/tutorials/rendering/renderers.html
- Renderers: **Forward+** (capable PCs), **Mobile**, **Compatibility**
  (weak systems / Android fallback). Graphics presets map onto these;
  document the mapping in `docs/` at the preset stage.
- Export templates: ~**1.3 GB** download; disk-space pre-check, resume and
  hash verification required before export stages (38–39).

## Android toolchain (verify at stage 00)

- JDK **17**.
- Android SDK API **36**.
- Android build-tools **36.1.0**.
- APK installable is the export criterion; AAB is optional for stores.
- Signing keys are user-owned; never stored in repo/project/logs/bundles.

## Tools to pin and licence-check at stage 00

| Tool | Role | Version (verify) | Licence (verify) |
|---|---|---|---|
| Godot | Engine, Play, export | 4.8-stable (2026-12-10) | MIT |
| Three.js | In-editor 3D preview | pin at stage 00 | verify at stage 00 |
| Blender (headless) | Model conversion/fracture/rig fixes | pin at stage 00 | verify at stage 00 |
| glTF Transform | glTF optimisation/inspection | pin at stage 00 | verify at stage 00 |
| meshoptimizer | Mesh simplification/compression, LOD | pin at stage 00 | verify at stage 00 |
| Draco | Mesh compression | pin at stage 00 | verify at stage 00 |
| KTX | Texture compression (KTX2/Basis) | pin at stage 00 | verify at stage 00 |
| FFmpeg | Media conversion/frame extraction | pin at stage 00 | verify at stage 00 |

## Asset sources

- CC0-first. Every installed asset/plugin/font records source, licence
  and hash in the project; the licence report (stage 53) is generated
  from those records. Unknown-licence content is blocked by default.
- Add each approved source here with its terms/licence URL before the
  library stage (33) ships it.
