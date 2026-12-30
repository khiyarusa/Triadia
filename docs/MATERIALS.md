# MATERIALS — PBR materials (stage 12)

> Stage 44 adds the node-based material/shader graph on top of this PBR
> material model. See `docs/SHADER-GRAPH.md`.

## IR model

Existing `Component::Material` keeps its stage-01 fields (albedo colour, roughness,
metalness, emission colour/strength, albedo texture slot, transparency, UV
scale). Stage 12 adds an optional sibling `Component::MaterialExt` so earlier
canonical hashes/fixtures stay byte-identical:

- texture slots (linear unless noted): normal, roughness, metallic, AO, height
  (albedo slot lives on Material and is sRGB);
- `parallaxDepth` 0..0.1 (height/parallax stub), `uvOffset` [x,y],
  `triplanar`, `toon`, `outline`, `outlineColor`, `materialPreset`;
- library link `materialId`, `materialVariant`, `materialOverrides` map.

`Project.materials` (`MaterialDef { id, nameFa, nameEn, params: MaterialParams,
variants: MaterialVariant[] }`) stores reusable materials and named variants
with parameter overrides; omitted when empty. Bus commands keep linked node
`Material`/`MaterialExt` fields synchronised to the resolved base+variant+
instance overrides, so preview and codegen read the same inline parameters.

## Godot StandardMaterial3D mapping (1:1)

| IR | StandardMaterial3D |
|---|---|
| color, transparency | `albedo_color = Color(r,g,b,1-transparency)` + `transparency = 1` when > 0 |
| textureAssetId (sRGB) | `albedo_texture = ExtResource` |
| roughness / metalness | `roughness`, `metallic` |
| emissive + emissiveStrength | `emission_enabled`, `emission`, `emission_energy_multiplier` |
| normalTextureAssetId | `normal_enabled = true`, `normal_texture` |
| roughnessTextureAssetId | `roughness_texture` |
| metallicTextureAssetId | `metallic_texture` |
| aoTextureAssetId | `ao_enabled = true`, `ao_texture` |
| heightTextureAssetId + parallaxDepth | `heightmap_enabled = true`, `heightmap_texture`, `heightmap_scale`, deep parallax when > 0.002 |
| uvScale | `uv1_scale = Vector3(uvScale, uvScale, 1)` |
| uvOffset | `uv1_offset = Vector3(x, y, 0)` |
| triplanar | `uv1_triplanar = true`, `uv1_triplanar_sharpness = 4.0` |
| toon | `diffuse_mode = 3` (Godot toon diffuse) |
| outline + outlineColor | `next_pass` StandardMaterial3D: unshaded outline colour, `grow = true`, `grow_amount = 0.04`, `cull_mode = 1` |

Colour space discipline: albedo slot is sRGB; normal/roughness/metallic/AO/
height slots are linear and asset provenance records colour space at import.
Validation checks dangling texture refs, ranges, hex colours, preset names,
variant/override keys and `OVER_BUDGET_MATERIAL_TEXTURE` per preset (weak 4 MB
/ balanced 16 MB / ultra 64 MB, 512/1024/2048 side cap).

## Preset library

`metal`, `wood`, `stone`, `plastic`, `glass`, `emissive`, `toon` are defined
once in Rust (`ir::materials::preset_params`) and served by
`GET /api/materials/presets`. The panel swatches are drawn from those exact
parameters (albedo/metalness/roughness/emission), not fake images; defaults use
high-contrast hues plus shape/roughness cues for colour-blind safety. The
editor also renders a live Three.js preview sphere from the same values.

## Library, variants, overrides

- `applyMaterialPreset { nodeIds, preset }` replaces Material + MaterialExt
  values (clears library link).
- `createMaterialDef` / `updateMaterialDef` (broad, updates linked entities
  live keeping per-instance and variant overrides) / `deleteMaterialDef`
  (broad, refuses `MATERIAL_IN_USE`).
- `applyMaterialDef { nodeIds, materialId, variant? }` links nodes to a
  library base/variant; `setMaterialOverride { nodeId, field, value }` stores
  a per-instance override and updates fields; `resetMaterialOverrides`
  restores base+variant.
- `copyMaterial { fromNodeId, toNodeIds }` copies Material + MaterialExt/link.
- `/materials/extract` reads the first material of a text glTF asset (colour
  from baseColorFactor, metallicFactor, roughnessFactor, emissiveFactor,
  optional KHR_materials_emissive_strength, alpha→transparency) into the
  chosen entity through `setComponentField` commands (agent tool
  `material_extract`).
- `/materials/downscale { nodeId }` optimises PNG texture slots to the preset
  cap (512/1024/2048), records new provenance/manifest entries with source,
  licence and hash, installs them and swaps the slots through one Command Bus
  transaction (undo restores exact prior hash).

## Agent tools

`material_preset`, `material_create`, `material_apply`, `material_override`,
`material_copy`, `material_extract` — typed inputs, fa/en copy, costs and
confirmation classes (broad > 20 entities).

## Tests

`crates/ir/tests/material_tests.rs`, `crates/command-bus/tests/stage12_tests.rs`,
`crates/codegen/tests/stage12_tests.rs` (deterministic tscn, property mapping,
real Godot headless load checks), `crates/app-shell/tests/stage12_tests.rs`
(presets, preset preview/undo, glTF extraction, one-click downscale, agent
tool catalogue).
