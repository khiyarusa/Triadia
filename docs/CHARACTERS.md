# CHARACTERS.md — character import, rigs and creator-lite (stage 21)

Product name tentative **Triadia** (no suffix, unconfirmed).

## 1. IR model (`Project.characters`)

`Project.characters` (`CharacterConfig`, omitted from canonical JSON when empty so
earlier fixtures keep identical hashes):

- `characters: Vec<CharacterDef>` — `id`, fa/en names, `nodeId`, `kind`
  (`procedural` | `imported`), `preset` (`hero` | `enemy` | `npc`), `colorway`,
  `outfitStyle` (`adventurer` | `guard` | `casual`) + `outfitPrefabId`,
  optional `sourceAssetId` for imported models, `rigProfileId`, proportions
  (height, shoulders, torso, head, arms, legs, belly), colours (skin, primary,
  secondary, accent, hair, eyes), `capsule` (radius, height, cameraHeight,
  footOffset), `expression` and `measurements` (height, triangles, bones,
  weightsNormalized, facingDeg, scaleFactor, testAnimation, weightedVertices).
- `rigProfiles: Vec<CharacterRigProfile>` — reusable bone maps plus measured
  height, bone/triangle counts, weight-normalisation flag, facing correction and
  scale ratio. Built-in templates mirror the stage 20 Mixamo/Godot humanoid
  maps and can be saved as project profiles from the panel.

Capsule/camera/foot values are derived from measured height and shoulder width
(`fit_capsule`): radius = clamp(shoulder × 0.6, 0.18–0.6 m) capped below half
the height, height = rig height, cameraHeight = height × 0.82, footOffset =
0.02 m. Imported characters carry the measured values from the rig check;
procedural characters are refitted automatically whenever proportions change.

## 2. Procedural characters and creator-lite outfits

`createCharacter` for `kind: procedural` creates real IR entities:

- a `Character` scene node with capsule mesh proxy, fitted capsule collider,
  `Character` controller component and skin material; and
- a child `Outfit` prefab-instance node referencing a real `PrefabDef`
  (`outfit-adventurer`, `outfit-guard`, `outfit-casual`), with 13 part nodes
  each (torso, belt, sleeves, legs, boots, head, hair, eyes, style accessory).
  Per-character colours are stored as `PrefabInstance` material overrides, so
  swapping an outfit swaps the prefab reference (`updateCharacter`) while all
  parts remain editable IR entities and expand in the Three.js preview and in
  generated Godot scenes.

Presets (`hero`, `enemy`, `npc`) provide proportions, colourways and outfit
defaults. The panel exposes colourway chips, per-colour pickers, proportion
sliders and an outfit picker; every edit is one `updateCharacter` Command Bus
transaction with exact undo. An expression selector stores the dialogue-ready
face/expression state (`neutral`, `happy`, `sad`, `angry`, `surprised`,
`scared`); the generated `CharacterRuntime` applies an eye-shape stub and emits
`TRIADIA_CHARACTER_EXPRESSION`, while full blendshape/texture swap is a
documented dialogue-stage stub.

## 3. Import wizard (glTF/GLB)

Import assets through the existing Assets panel (rights acknowledgement,
provenance/hash/licence enforcement, content-addressed store). The Characters
panel wizard then runs real checks against the stored manifest/glTF inspection:

1. **Scale** — compares the model's measured height/unit guess with the chosen
   scale factor and suggests `0.01` for centimetre models or `100` for tiny
   models.
2. **Facing** — validates 0/90/180/270° facing correction applied to the
   instanced model in Godot.
3. **Skeleton check** — requires a glTF skin/bones and checks `WEIGHTS_0`
   normalization (each vertex's weights sum to 1 within 0.05; normalized
   integer weights supported). `inspect_gltf`/provenance records store
   `weightsNormalized`, `weightedVertices` and the warning
   `WEIGHTS_NOT_NORMALIZED`/`WEIGHTS_MISSING`.
4. **Capsule fit** — shows the fitted capsule and camera height derived from
   the measured model height.
5. **Test animation** — reports imported animation clip names; missing clips
   are flagged.

`POST /api/projects/:id/characters/rig-check` returns the fa/en checks, fixes,
capsule suggestion and preset budgets. The wizard creates an imported character
definition with `createCharacter` once checks are error-free. In generated
Godot scenes the imported `.gltf`/`.glb` asset is instanced as a `PackedScene`
child named `Model` with the scale/facing transform while the capsule mesh proxy
is only used for the Three.js editor preview; collision remains the fitted
capsule.

## 4. Validation gate and budgets

Validation issues (fa/en): `CHAR_ID`, `CHAR_NAME`, `CHAR_KIND`, `CHAR_NODE`,
`CHAR_DUPLICATE_NODE`, `CHAR_SOURCE_ASSET`, `CHAR_WEIGHTS_UNNORMALIZED`,
`CHAR_RIG_PROFILE`, `CHAR_RIG_BONES`, `CHAR_CAPSULE_RANGE`,
`CHAR_PROPORTIONS_RANGE`, `CHAR_COLOUR`, `CHAR_EXPRESSION`, `CHAR_OUTFIT`,
warnings `CHAR_BONE_BUDGET`, `CHAR_TRIANGLE_BUDGET`, `CHAR_CLIPS_MISSING`,
`CHAR_TEST_ANIMATION`.

Per-character budgets (also in `GET /api/characters/library` and
`GET /api/projects/:id/characters/budget-report`):

| Preset | Max bones | Max triangles | Max animated characters |
|---|---|---|---|
| weak | 32 | 6,000 | 6 |
| balanced | 64 | 12,000 | 16 |
| ultra | 128 | 25,000 | 32 |

Errors (`CHAR_*` severity error) block `play/start` with a bilingual
`CHARACTER_GATE` response; missing clips and budget overruns are flagged in the
panel, validation issues and `TRIADIA_CHARACTER_BUDGET` runtime log lines.

## 5. Commands, API, agent tools and UI

- Command Bus: `setCharacterConfig`, `createCharacter`, `updateCharacter`,
  `deleteCharacter` (atomic, validation-gated, exact inverses; agent actors
  require Broad/Delete confirmation and audit tool + token cost; preview Diff
  fa/en; Undo restores exact hash).
- API: `GET /api/characters/library`, `GET /api/projects/:id/characters`,
  `POST /api/projects/:id/characters/rig-check`,
  `GET /api/projects/:id/characters/budget-report`.
- Agent tools: `character_search_cc0` (6, read-only),
  `character_install_cc0` (12, Download confirm), `character_rig_check` (4,
  read-only), `character_create_procedural` (12, Broad),
  `character_assemble_outfit` (10, Broad), `character_set_colourway` (8, Broad).
  Catalogue amended in `docs/14-agent-tool-catalogue.md`.
- UI: **Characters / شخصیت‌ها** rail panel with preset create buttons, character
  list/editor, outfit chips, colourways/colour pickers, proportion sliders,
  expression selector, measurement cards, glTF import wizard, SVG skeleton
  overlay + bone-map editor with reusable profile save, budget report and
  validation gate list.

## 6. Known gaps (honest)

- Auto-rig is a stub: simple procedural characters are capsule/blob figures with
  prefab outfit parts; no automatic bone generation for arbitrary meshes.
- The face/expression feature is a stored state + runtime eye-shape stub, not
  full blendshapes/texture swapping (dialogue stages 24/35).
- Imported glTF models are instanced in Godot Play; the Three.js editor preview
  shows the capsule proxy and does not decode/skin the model mesh.
- CC0 character search/install uses the existing approved-source registry
  snapshot/tooling; no new third-party character pack is bundled in evidence
  (the rigged box fixture is an original CC0 test fixture).
- Skin weight validation checks sum-to-one and presence; influence-count
  optimisation/weight-painting tools are not included.
- Outfit parts are rigid prefab meshes (no cloth simulation or skinned garment
  binding); skeleton behaviour follows the generated player controller.

Next: stage 22.
