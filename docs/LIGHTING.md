# LIGHTING — sun, sky, mood, day/night (stage 13)

## Environment IR (1:1 with Godot WorldEnvironment)

Existing `Environment` fields (sky colours, ambient, fog, sun colour/energy/
direction) are unchanged; stage 13 adds optional fields serialized only when
non-default so earlier canonical fixtures stay byte-identical:

| IR field | Godot Environment / Sky | Preview (Three.js) |
|---|---|---|
| skyTopColor / skyBottomColor / groundColor | ProceduralSkyMaterial sky_top/horizon/ground | sky shader uniforms, background, hemisphere ground |
| ambientColor / effective ambient energy | ambient_light_color / ambient_light_energy | hemisphere light colour/intensity |
| sunColor / sunEnergy * energyScale(hour) | DirectionalLight colour/energy | directional sun colour/intensity |
| sunDirectionDeg (from `sun_angles(hour)`) | DirectionalLight rotation | sun rotation |
| fogEnabled/color/density | fog_enabled, fog_light_color, fog_density | FogExp2 |
| fogHeight / fogVolumetric | fog_height/fog_height_density, volumetric_fog_enabled + volumetric_fog_density | (documented gap; fog density/exposure approximate) |
| tonemap (linear/reinhard/filmic/aces) | tonemap_mode 0/1/2/3 | ACESFilmic exposure (`toneMappingExposure`) |
| exposure | tonemap_exposure | renderer.toneMappingExposure |
| glowEnabled/glowStrength | glow_enabled, glow_intensity | (preview omits bloom; documented tolerance) |
| clouds / stars | generated `sky_cycle.gd` stubs: cloud slabs + 120-star MultiMesh at night | flags carried; preview sky colours approximate |
| lightmapMode (voxelgi/lightmapgi) | VoxelGI / LightmapGI node + sdfgi_enabled for voxelgi | n/a |
| probes[] | Marker3D `LightProbe_<id>_<i>` with probe_kind/range metadata | n/a |
| dayNight { enabled,durationSecs,startHour,dawnHour,duskHour,loops } | exported to `sky_cycle.gd` | static hour from timeOfDay |

Default time is 12:00; legacy environments (no stage-13 fields) skip the
cycle script and extended properties so existing golden output is unchanged.

## Sun math (shared preview/Play)

`ir::lighting::sun_angles(hour)`: `h = hour mod 24`, day phase
`(h-6)/12*pi`; elevation `sin(phase)*70°` by day, `28° + |sin|*38°` moon arc by
night; azimuth `(h/24)*360-180°`; DirectionalLight rotation
`[-elevation, azimuth, 0]`. `energy_scale(h)` = day `clamp(0.35+0.65*sin,
0.35,1)` else `0.28+0.12*max(sin,0)`; `ambient_scale(h)` =
`0.55+0.45*max(sin,0)`. The generated `sky_cycle.gd` implements identical
formulas (`sun_angles_at`, `energy_scale_at`, `ambient_scale_at`) and the
headless Godot test compares all hours against Rust within 0.01.

## Mood presets

`clear_day`, `sunset`, `night`, `horror`, `underwater` are defined once in
Rust (`mood_environment`) and served by `GET /api/lighting/moods`; the UI
swatches draw from the real sky colours. Night keeps weak-device readability:
ambient peak 0.9 × 0.55 ≥ 0.49 and moon energy 0.85 × 0.28 ≈ 0.24.

## Shadows, budget and weak fallback

Shadow-casting light budget: weak 0, balanced 2, ultra 4; exceeding emits
`OVER_BUDGET_SHADOW_LIGHTS` fa/en. Weak preset disables real-time shadow maps
on lights and emits a `BlobShadow` flattened cylinder under characters.
`shadow_quality_for_preset`: weak blob, balanced pcf, ultra soft.

## Lights detail and interior kit

`Component::LightExt` (optional) stores cookie/gobo texture asset id (stub
validated against library), `lightLayer` 1..5 (codegen maps to
`light_cull_mask`), `shadowQuality`, `bakeMode`. Interior kit = warm omni
light + `LightProbe` + glow via one Command Bus transaction; bake guidance
fa/en in the Lighting panel (VoxelGI for fast dynamic-ish, LightmapGI for
static interiors; probes become Marker3D bake anchors).
Day/night gameplay hooks: behavior card `day_night_hook` with params
`event: dawn|dusk`; generated sky cycle emits `dawn`/`dusk` signals and prints
`TRIADIA_EVENT:dawn|dusk` when hook cards exist.

## Commands / agent tools

`applyMoodPreset`, `setTimeOfDay`, `setDayNight`, `addLightProbe`,
`removeLightProbe` (all Command Bus, preview/Diff/Undo exact). Agent tools:
`lighting_mood_preset`, `lighting_place_light`, `lighting_tune_exposure`,
`lighting_interior_kit`.
