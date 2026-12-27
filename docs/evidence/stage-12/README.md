# Stage 12 evidence — PBR materials

Real artifact: Rust `app-shell` at `127.0.0.1:43116` (data dir
`/tmp/opencode/triadia-s12`), slice project on weak preset, Svelte UI in
headless Chromium (SwiftShader), pinned Godot 4.8-stable under Xvfb OpenGL3.

## What shipped

- IR `Component::MaterialExt` (normal/roughness/metallic/AO/height slots,
  parallaxDepth, uvOffset, triplanar, toon, outline(+colour), materialPreset,
  library link/overrides) + `Project.materials` MaterialDef/MaterialVariant;
  omitted when absent so earlier canonical hashes/fixtures stay identical.
- Rust preset library (metal/wood/stone/plastic/glass/emissive/toon) served
  by `GET /api/materials/presets`; panel swatches drawn from the same params;
  colour-blind-safe high-contrast defaults.
- Commands: applyMaterialPreset (broad >20), copyMaterial (broad >20),
  setMaterialOverride, resetMaterialOverrides, createMaterialDef,
  updateMaterialDef (broad, live updates linked entities preserving overrides),
  deleteMaterialDef (broad, MATERIAL_IN_USE), applyMaterialDef; internal
  restoreNodeComponents/removeMaterialDef/restoreMaterialDef rejected.
- `/materials/extract` reads first material of text glTF (baseColorFactor,
  metallicFactor, roughnessFactor, emissiveFactor, emissive strength, alpha)
  into IR via Command Bus fields; `/materials/downscale` PNG-optimises slots to
  preset cap (512/1024/2048) with new provenance/manifest entries and one
  Command Bus swap.
- Validation: MaterialExt range/ref/override checks, material def/variant
  checks, OVER_BUDGET_MATERIAL_TEXTURE per preset; colour-space tag rules
  (albedo sRGB, other slots linear).
- Godot codegen StandardMaterial3D 1:1 mapping (albedo, roughness, metallic,
  emission, normal/roughness/metallic/AO/height textures, UV scale/offset,
  triplanar, toon diffuse_mode, outline next_pass); deterministic output.
- Material rail panel fa/en: Three.js live preview sphere from real params,
  preset swatches, PBR sliders, UV/triplanar/parallax/toon/outline, 6 texture
  slots with installed CC0 assets, budget + one-click downscale, library
  create/apply/update/reset overrides, copy/paste, model extraction,
  confirmation modal for broad library updates.
- Agent tools: material_preset, material_create, material_apply,
  material_override, material_copy, material_extract.
- Docs: `docs/MATERIALS.md` + IR/Commands/Codegen notes.

## Real artifact results

- UI flow (`ui-flow.log`): material board (metal/wood/glass/emissive spheres)
  built via Command Bus; material panel fa/en + 3D editor board captured;
  roughness edit through UI + exact undo/redo hashes; preset click + exact
  undo; library material created from selected (`Steel`), applied to Glass;
  per-instance override roughness=0.9 on Metal; base update confirmation modal
  shown and applied (linked Glass refreshed, Metal override kept); glTF
  material extracted through panel into Wood sphere (#ff8040, metallic 0.3,
  roughness 0.7); console errors none + 1 expected 409 confirmation.
- Agent path (`agent-path.log`): unconfirmed agent `updateMaterialDef`
  returned 409 CONFIRMATION_REQUIRED bilingual with unchanged hash; confirmed
  commit actor agent tool material_apply cost 12; Diff showed linked entities
  and material base update; agent `/materials/extract` actor agent tool
  material_extract cost 12; undo(s) restored exact pre-agent hash; audit modal
  shows material agent action (`material-agent-audit-fa/en.png`).
- Godot Play (`material-play-fa/en.png`, `godot-play-*.log`): exit 0, zero
  errors, 1280x720 real render of metal/wood/glass/emissive board with fa/en
  HUD; numeric parity in `tests.log` codegen stage12: StandardMaterial3D
  loaded in Godot reports roughness=0.330, metallic=0.920, triplanar=true,
  outline next_pass present, heightmap texture present.
- Tests (tests.log): workspace green with TRIADIA_REQUIRE_GODOT=1 — IR
  material 5 (presets distinct/bounded, params roundtrip, variants/overrides,
  validation/budget, proptest), Command Bus stage12 4 (every inverse exact
  hash, override/copy/preset/library, live update keeping overrides, broad
  confirmation, internal rejects, proptest undo/redo), codegen stage12 2
  (deterministic + exact StandardMaterial props + headless Godot property
  checks), app-shell stage12 1 (presets endpoint, preset preview/undo, glTF
  extract with agent audit + undo, 700px PNG downscale to 512 with exact undo,
  agent tool catalogue); all earlier suites green; UI check 0 errors, 22/22
  vitest, build OK.
- Weak-profile timing (`performance.log`): panel roughness roundtrip 2.1 s
  and override roundtrip 2.4 s on moz1 SwiftShader/UI; codegen 24 ms; Godot
  Play capture 11.4 s fa / 9.7 s en; weak texture budget cap 4 MB / 512 px
  enforced and downscale tested.
- Licence (`licence.log`): 120 crates / 96 npm packages, pins verified.

## Screenshots (fa/en)

`material-panel-fa/en`, `material-board-editor-fa/en`,
`material-edited-fa`, `material-update-confirm-fa`,
`material-library-fa/en`, `material-extracted-fa/en`,
`material-board-final-fa/en`, `material-play-fa/en`,
`material-agent-audit-fa/en`; copies in `screenshots/stage-12-*.png`.

## Known gaps

- Three.js editor preview mirrors colour/roughness/metalness/emission/
  transparency and toon/transparency flags for in-scene editing but does not
  sample albedo/normal/ORM texture files; Godot codegen binds all six texture
  slots, UV offset/triplanar, toon and outline exactly (documented in
  MATERIALS.md).
- Height/parallax is supported as a Godot heightmap stub (Godot warns when
  combined with triplanar, expected engine behaviour).
- glTF extraction supports text glTF first material, not binary GLB embedded
  materials.

Next stage: 13.
