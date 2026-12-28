# Stage 21 evidence — character import and rigging

All artefacts were produced from the running editor/server (`app-shell` +
`ui/dist`), the real Godot 4.8-stable engine and the original CC0 test fixtures
in `crates/asset-pipeline/fixtures/` on moz1. No mockups or invented downloaded
characters.

## What was built

- **IR**: skip-default `Project.characters` (`CharacterConfig`) with character
  definitions (procedural/imported, preset, outfit style + prefab id, source
  asset, rig profile, proportions, colours, fitted capsule, expression,
  measurements) and reusable `CharacterRigProfile` bone maps/metrics.
- **Creator-lite**: three procedural presets (`hero`, `enemy`, `npc`) built as
  real IR entities — character `CharacterBody3D` node with fitted capsule
  collider/controller + `Outfit` prefab-instance child referencing 13-part
  `outfit-adventurer` / `outfit-guard` / `outfit-casual` prefabs; colours are
  prefab material overrides; swapping outfits really swaps the prefab instance.
- **Capsule/camera fit**: `fit_capsule(height, shoulder)` derives radius from
  shoulder width, height from rig height, cameraHeight = height × 0.82 and
  footOffset = 0.02 m; procedural edits refit automatically, imported rigs use
  the measured height from the glTF bounds/manifest.
- **Import wizard**: real glTF/GLB scale suggestion (cm/tiny), facing
  correction, skeleton presence, normalized skin weights
  (`WEIGHTS_0` sum ≈ 1; provenance records `weightsNormalized` +
  `weightedVertices`), animation clip reporting, fitted capsule and error
  gating. `POST /api/projects/:id/characters/rig-check` + UI wizard fa/en.
- **Validation gate**: `CHAR_*` fa/en errors/warnings, budget warnings and
  `play/start` block with `CHARACTER_GATE` on character errors; missing clips
  flagged.
- **Budgets/report**: weak 32 bones/6,000 tris, balanced 64/12,000, ultra
  128/25,000 per character + animated-character caps 6/16/32;
  `GET /api/projects/:id/characters/budget-report`.
- **Command Bus**: `setCharacterConfig`, `createCharacter`, `updateCharacter`
  (syncs mesh/collider/material/outfit prefab overrides), `deleteCharacter` —
  atomic, validation-gated, exact inverses, fa/en Diff, Broad/Delete agent
  confirmation + audit; Undo/Redo exact hashes.
- **Codegen/runtime**: deterministic `scripts/character_runtime.gd` autoload
  `CharacterRuntime` + `mapping.json.characters`; imported models are instanced
  as `PackedScene` child `Model` with scale/facing while the capsule proxy mesh
  is skipped in Godot; procedural outfits expand as real mesh parts;
  `TRIADIA_CHARACTER*` markers, budget markers, expression stub markers and
  `--character-test=1` headless check.
- **Agent tools**: `character_search_cc0`, `character_install_cc0`,
  `character_rig_check`, `character_create_procedural`,
  `character_assemble_outfit`, `character_set_colourway` catalogued.
- **UI**: Characters / شخصیت‌ها rail panel fa/en RTL: preset create, character
  list/editor, outfit chips, colourways + six colour pickers, seven proportion
  sliders, expression selector, measurement cards, import wizard with check
  report, SVG skeleton overlay + bone-map editor + reusable profile save,
  weak-budget report, validation gate list.
- **Docs**: `docs/CHARACTERS.md`, stage 21 catalogue amendment, fixture
  `rigged_box.gltf` (original CC0 test fixture) + fixtures README entry.

## Evidence files

- `ui-flow.log` — real UI flow on a weak slice project: character library
  (3 presets/3 outfits/6 expressions/3 budgets/2 rig templates); procedural
  hero created (4,268 tris, capsule 1.8 m, camera 1.476 m); outfit guard,
  ember colourway, happy expression and height 2.06 m edit with capsule/camera
  refit; UI undo exact pre-edit hash + redo; original CC0 rigged box fixture
  imported with provenance (2 bones, 12 triangles, normalized weights, `Idle`
  animation); API + UI rig check all 8 checks true; wizard created imported
  character (capsule 1.8 m) and reusable profile saved (`mixamo_to_godot` 18,
  `godot_humanoid` 18); console errors none, expected 409/400=0.
- `character-library.json` — `/api/characters/library` real response.
- `rig-check.json` — real `/characters/rig-check` response with scale/facing/
  skeleton/weights/budget/clips/boneMap checks and fitted capsule.
- `character-budget-report.json` — weak preset report: max 32 bones / 6,000
  tris per character, 2 characters, 4,280 total tris, 0 over budget; missing
  clip warnings listed fa/en.
- `agent-path.log` — `updateCharacter` preview fa/en Diff; unconfirmed agent 409
  `CONFIRMATION_REQUIRED` bilingual hash unchanged; confirmed agent cost 8
  audit (`character_set_colourway`, accent `#00e5ff`, expression `surprised`);
  Undo exact restored hash; `character_rig_check` read-only hash unchanged;
  audit visible. Screens: `characters-agent-audit-fa/en.png`.
- `godot-selftest.log` / `godot-runtime.log` — real Godot 4.8 headless
  `--character-test=1`, exit 0, zero errors: `TRIADIA_CHARACTER` markers for
  procedural hero (outfit guard, happy, capsule 0.25/2.06, camera 1.69, 4268
  tris) and imported box (2 bones, 12 tris, weights true), weak budget markers
  0/32 and 2/32 bones, 4268/6000 and 12/6000 tris, all 12 expression stub
  switches (`neutral…scared`) and `TRIADIA_CHARACTER_TEST_DONE`.
- `godot-import.log` — headless import of generated project (exit 0).
- `godot-play-characters-fa.log` + `characters-play-fa.png` /
  `characters-play-fa-2.png` — real Xvfb Godot OpenGL3 `--write-movie`
  (36 frames, 1280×720, `TRIADIA_LOCALE:fa`, exit 0, zero errors) showing the
  slice level with the procedural hero and imported model; copied to
  `screenshots/stage-21-play-fa*.png`.
- UI screenshots fa/en: `characters-panel-empty-{fa,en}`,
  `characters-editor-{fa,en}`, `characters-wizard-{fa,en}`,
  `characters-skeleton-profile-fa`, `characters-agent-audit-{fa,en}`,
  `characters-play-fa*.png`; copied to `screenshots/stage-21-*.png` (11 files).
- `performance.log` — weak host: UI create procedural hero roundtrip 1102 ms
  (software browser), codegen 90 ms (19 files, hash `b8e3375e6227`), headless
  Godot character runtime wall 11222 ms incl. startup/import-time engine init
  (exit 0).
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets`
  green (67 test suites, 0 failed); stage 21: IR `characters_tests` 6/6,
  Command Bus `stage21_tests` 7/7, Codegen `stage21_tests` 2/2 (incl. headless
  Godot markers/expression stub), app-shell `stage21_tests` 1/1 (HTTP import +
  rig-check + agent confirm/audit/undo); all prior suites green; asset-pipeline
  weights assertions added.
- `ui-check.log` 0 errors (92 warnings), `ui-test.log` 22/22,
  `ui-build.log` OK, `licence.log` 120 crates / 96 npm policy OK + pins
  verified, `console.log` editor errors none.

## Known gaps (honest)

- Auto-rig is a stub: simple procedural capsule/blob characters with prefab
  outfit parts; arbitrary meshes cannot be auto-boned.
- Face/expression is a stored IR state plus runtime eye-shape stub; full
  blendshapes/texture swaps belong to dialogue stages 24/35.
- Imported glTF/GLB models are instanced/skinned in Godot Play; the Three.js
  editor preview shows the fitted capsule proxy and does not decode model
  meshes itself.
- CC0 character search/install reuses the approved registry snapshot/tooling;
  no third-party character pack is bundled in evidence — `rigged_box.gltf` is
  an original CC0 Triadia test fixture.
- Weight validation checks presence and sum-to-one; weight painting/influence
  optimisation and garment skinning/cloth are out of scope. Outfit parts are
  rigid prefab meshes.
- moz1 software GL/browser timings are floors.

Next: stage 22.
