# GRAPHICS.md — presets, hidden advanced knobs, budgets and in-game settings

Stage 14. Product name tentative **Triadia** (no suffix, unconfirmed).

## 1. One source of truth

Preset data lives in Rust at `crates/ir/src/graphics.rs`:
`preset_def(preset)`, `advanced_for_preset(preset)`, `effective_graphics(preset,
advanced)` and `effective_budget(preset, advanced)`. The editor panel,
`/api/graphics/*`, the agent optimization tool, the generated `project.godot`
and the generated in-game settings menu all read the same table. Switching
preset never touches scene IR: `scene_hash(scene)` stays byte-identical; only
`Project.settings.preset` and `Project.settings.advanced` change.

## 2. Preset table (locked for stage 14)

| Knob | Weak «سبک» | Balanced «متعادل» | Ultra «فوق‌العاده» |
|---|---|---|---|
| Target | low-end phone / old integrated PC | mid phone / normal PC | strong PC / flagship |
| Godot renderer | `gl_compatibility` | `mobile` | `forward_plus` |
| Render scale | 0.85 | 1.0 | 1.0 |
| Dynamic resolution | on (target 30 fps) | off | off |
| FPS target (`run/max_fps`) | 30 | 60 | 60 |
| Shadows | low / blob fallback | medium directional | high |
| Shadow distance | 20 m | 45 m | 80 m |
| Dynamic lights / shadow casters | 4 / 0 | 8 / 2 | 16 / 4 |
| Texture cap (hero) | 512 (1024) px | 1024 (2048) px | 2048 (4096) px |
| Texture compression | ETC2/ASTC | ASTC/S3TC | BC7/ASTC |
| Anti-alias | none | FXAA | MSAA 4x |
| Mesh budget / scene | 250,000 tris | 750,000 tris | 2,500,000 tris |
| Draw calls | 120 | 300 | 800 |
| Particles (effective) | 250 (0.5 × 500) | 2,000 | 8,000 |
| Effects | cheap | standard | full |
| LOD far (near/mid derived) | 60 m | 100 m | 180 m |
| Physics tick | 60 Hz | 60 Hz | 60 Hz |
| Texture maps cap | 24 | 48 | 96 |

`project.godot` emits renderer method, `scaling_3d/scale`, MSAA/FXAA project
settings, directional shadow atlas size/soft-shadow quality/max distance,
anisotropic level, `run/max_fps`, `physics/common/physics_ticks_per_second`
and the `SettingsMenu` autoload.

## 3. Hidden advanced panel

All knobs are collapsed under **Advanced settings** by default. Each knob maps
1:1 to `Settings.advanced` and is edited through the Command Bus
(`setAdvancedGraphics`) with preview, Diff and Undo; `resetAdvancedGraphics`
restores the active preset defaults. A `Custom` badge marks deviations.

Editable knobs: render scale (0.5–1.5), FPS target (15–240), shadow quality
(blob/low/medium/high), shadow distance (5–200 m), light cap (1–32), texture
cap (256–4096, power of two), particle multiplier (0.1–4), AA mode
(none/fxaa/msaa2x/msaa4x), LOD far (10–1000 m), physics tick (30–240 Hz),
effects level (cheap/standard/full) and dynamic resolution (boolean).

Preset switching resets advanced knobs to the new preset unless the user picks
**Keep my custom settings** in the explicit keep-or-reset dialog, which issues
`setPresetKeepAdvanced` and preserves the custom knobs. Invalid values are
rejected atomically with `ADVANCED_GRAPHICS_RANGE` in fa/en.

## 4. Auto-detect rules

`GET /api/graphics/presets` and `/api/graphics/detect` call
`ir::graphics::probe_device()` (Linux `/proc/meminfo`, CPU count, DRM `/sys`
vendor/driver; tests and users can override with `TRIADIA_DEVICE_RAM_MB`,
`TRIADIA_DEVICE_CORES`, `TRIADIA_DEVICE_GPU`, `TRIADIA_DEVICE_MOBILE`).
`classify_gpu` treats SwiftShader, llvmpipe, software, simple-framebuffer,
virtio/QEMU/VMware as `software`; Intel/UHD/Mali/Adreno as `integrated`;
NVIDIA/GeForce/RTX/Radeon RX/Apple M as `discrete`.

- **Weak**: ≤ 2 cores, ≤ 4 GB RAM, software GPU, or mobile with ≤ 3 GB RAM.
- **Ultra**: desktop, ≥ 8 cores, ≥ 16 GB RAM, discrete GPU.
- **Balanced**: everything else.
- The suggestion is shown once with its fa/en reason and real RAM/cores/GPU;
  the user can apply it or keep the current preset. It is never a silent
  change and never changes an export target by itself.

Android battery/thermal note (fa/en in panel and API): Balanced is the phone
default; Weak is suggested on phones with 3 GB RAM or less to keep battery
and heat under control.

## 5. Budgets and optimization

Validation warns with specific numbers (fa/en) for `OVER_BUDGET_LIGHTS`,
`OVER_BUDGET_SHADOW_LIGHTS`, `OVER_BUDGET_TRIANGLES`, `OVER_BUDGET_PARTICLES`,
`OVER_BUDGET_DRAW_CALLS`, `OVER_BUDGET_TEXTURES`,
`OVER_BUDGET_MATERIAL_TEXTURE`, `OVER_BUDGET_TERRAIN` and
`ADVANCED_OVER_PRESET_BUDGET`. The Graphics panel shows a live bar per budget
and lists audit issues from `POST /api/projects/:id/graphics/audit`.

`POST /api/projects/:id/graphics/optimize` runs
`ir::graphics::analyze_scene_budget` and returns concrete Command Bus fixes:
disable overflow lights (`setVisible:false`), cap extra shadow casters
(`shadows:false`), scale down particle counts (`amount`), decimate over-budget
terrain (`terrainSetResolution`). The panel previews the Command Bus Diff
before applying; undo restores the exact pre-optimization project hash.
Texture compression guidance points at the existing Materials panel downscale
action (it cannot be a pure IR command because it writes a new physical asset
with provenance).

Agent tools (catalogued in `crates/agent-tools` with fa/en names, cost and
confirmation class):

- `graphics_set_preset` (8 tokens, Broad — agent changes need confirmation)
- `graphics_tune_advanced` (8 tokens, Broad)
- `graphics_optimize_budget` (14 tokens, Broad — apply endpoint requires
  confirmation for agent actors and returns the preview Diff summary)
- `graphics_detect_device` (2 tokens, None)

Read-only tool and user edits go through the Command Bus; no direct IR write
exists. Agent `setPreset`/`setAdvancedGraphics`/`setPresetKeepAdvanced`/
`resetAdvancedGraphics` transactions require explicit confirmation; the
human path is one Undo step.

## 6. In-game settings menu (generated)

`scripts/settings_menu.gd` is generated deterministically from the preset
table with embedded fa/en strings (Vazirmatn), added as the `SettingsMenu`
autoload (`CanvasLayer`). Players press `Esc` to open it; it offers:

- quality buttons Weak / Balanced / Ultra with the preset summary;
- dynamic-resolution toggle for weak devices;
- fullscreen toggle;
- Master / Music / SFX volume sliders;
- a restart note explaining renderer limits.

Runtime switching applies immediately where Godot 4.8 allows: viewport
`scaling_3d_scale`, MSAA/FXAA, directional shadow atlas size,
`Engine.physics_ticks_per_second`, `Engine.max_fps` and audio bus volumes.
The **renderer backend** (`gl_compatibility` / `mobile` / `forward_plus`)
requires restarting the game; the menu prints
`TRIADIA_SETTINGS_RESTART_REQUIRED:true` and shows the fa/en note.

Dynamic resolution measures real frame time in 0.5 s windows and lowers
`scaling_3d_scale` down to 0.55 until the target FPS is reached, raising it
again up to the preset base scale when there is headroom. Every change logs
`TRIADIA_DYN_RES:scale=…:fps=…`.

## 7. Preview and Play parity

The Three.js editor preview already keys shadows/shadow-map size/render scale/
light cap/target FPS off the selected preset (`qualityForPreset`), so weak
shows the honest weak look early. Godot Play and export read the same IR
preset/advanced values via deterministic codegen. Evidence for stage 14
includes identical-scene weak/balanced/ultra Godot Play captures and the
in-game settings menu from the generated project and from a real exported
Linux build.

## 8. Measured evidence (moz1, 2 vCPU / ~1.9 GB RAM, no GPU)

The host has no DRM renderer; Godot runs on Mesa llvmpipe software OpenGL
under Xvfb (the software floor documented in stages 07/08/09). Real captures
(`docs/evidence/stage-14/fps.log`):

| Preset | Avg frame | FPS | Render scale | Draw calls |
|---|---|---|---|---|
| Weak | 79.8 ms | 12.5 | 0.55 (dynamic from 0.85) | 21 |
| Balanced | 196.9 ms | 5.1 | 1.00 | 21 |
| Ultra | 247.7 ms | 4.0 | 1.00 | 21 |

These are real, GPU-less numbers: they prove the presets scale the same scene
in the right direction (weak is ~2.5× faster than balanced and dynamic
resolution visibly drops 0.85 → 0.55), but they do **not** demonstrate the
30 FPS target on physical low-end integrated graphics, which is not available
in this environment. That remains an honestly recorded verification gap for
hardware testing (mass testing matrix, stage 55). Headless gameplay/logic
cost on the weak preset remains sub-millisecond per physics frame from stage
07. Exported Linux settings captures (`exported-linux settings/fa|en`) are
from a real Godot 4.8 Linux export of the generated project (`--write-movie`
frames) and exit 0 with zero script errors; the fa capture logs dynamic
resolution, the en capture logs a live weak → balanced switch without
restart and the restart-required note.
