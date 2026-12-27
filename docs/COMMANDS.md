# Command Bus contract (stage 02)

Every IR mutation — human editor action or in-tool agent tool — goes through
`command_bus::CommandBus`. No other code path writes the IR directly (the
HTTP `/save` endpoint is closed and returns `USE_COMMAND_BUS`).

## Transactions

- `bus.begin(actor)` returns a `Transaction` with a clone of the current IR.
- `txn.stage(cmd)` (or `txn.stage_batch(commands)`) applies commands to the
  staged copy, computes the inverse from pre-state, validates, and returns a
  structured `Diff`. On error the staged state rolls back to before the
  command/batch.
- `txn.preview()` returns `{ diff, confirmation, warnings, beforeHash,
  afterHash }` without changing the session.
- `txn.commit(&mut bus, confirmed)` checks confirmation, stale base hash,
  validation, writes the audit record first, then atomically swaps the IR,
  pushes one history entry and clears redo. A failed commit leaves the
  session hash unchanged.
- `txn.cancel()` / `txn.rollback()` discards the transaction; the session
  stays at the exact pre-transaction hash (instant-stop hook).
- One writer at a time: a transaction staged against an older hash is rejected
  with `STALE_TRANSACTION` (fa/en), so UI/agent edits cannot silently clobber.

## Commands, inverses and confirmation classes

Confirmation classes: `direct` (normal edit), `confirm` (broad/destructive;
`is_confirmation_worthy` returns true and commit requires `confirmed: true`).

| Command | Effect | Inverse (computed at apply time) | Class |
|---|---|---|---|
| `createNode` | Adds entity to scene, maintains root ids | `deleteNodes(id)` | direct |
| `deleteNodes` | Removes entities + descendants, spawns, targeting behaviors and behavior components | `restoreNodes` (full removed nodes, spawns, behaviors, components at original indexes) | confirm if ≥3 nodes, a character/spawn/checkpoint/camera, or subtree ≥3 |
| `duplicateNodes` | Deterministic copies via `stable_id(namespace, id)` | `deleteNodes(new ids)` | direct |
| `reparentNode` | Changes parent, cycle-checked, updates root ids | `reparentNode(old parent)` | direct |
| `renameNode` | Sets display name | `renameNode(old name)` | direct |
| `setTransform` | Sets position/rotation/scale | `setTransform(old transform)` | direct |
| `setVisible` / `setLocked` | Toggles flags | old bool | direct |
| `setTags` | Replaces tags | old tags | direct |
| `addComponent` | Inserts component (optional index) | `removeComponentAt(index)` | direct |
| `removeComponent` | Removes component of type | `addComponent(old component, old index)` | direct |
| `setComponentField` | Sets typed field on component | `setComponentAtIndex(old component)` | direct |
| `addBehaviorCard` / `setBehaviorCard` | Adds/replaces behavior definition | remove / previous definition | direct |
| `removeBehaviorCard` | Removes definition | `addBehaviorCard(old def)` | direct |
| `installAsset` / `removeAsset` | Adds/removes provenance record | remove / old record | direct |
| `setTexture` | Sets material texture asset id | old texture id | direct |
| `setEnvironment` | Replaces scene environment | old environment | direct |
| `setPreset` | weak / balanced / ultra | old preset | direct |
| `setAdvancedGraphics` | Hidden advanced values | old values | direct |
| `setProjectName` | fa/en project title | old titles | direct |
| `setStrings` | Replaces locale string map | old map or `removeLocale` | direct |
| `setExportSettings` | Windows/Android export presets | old export settings | direct |
| `setSceneName` | fa/en scene title | old titles | direct |
| `setSpawnPoints` | Replaces spawn list | old list | direct |
| `setInputMap` | Replaces input action bindings | old map | direct |
| `setAudioSettings` | Replaces audio volumes | old settings | direct |
| `replaceScene` | Replaces whole scene (`scene.id` must match) | replace with old scene | **confirm** |
| `bulkRematerial` | Bulk changes color/roughness/metalness | `restoreComponents` (old material per node) | **confirm** |
| `restoreNodes`, `restoreComponents`, `setComponentAtIndex`, `removeLocale`, `removeComponentAt` | Internal inverse helpers | n/a | rejected from UI/agent (`INTERNAL_COMMAND`) |

## Diff preview

`Diff` (`command_bus::diff`) contains before/after hashes, changed flag,
added/removed entities, field changes (old/new JSON + fa/en labels),
added/removed behaviors/assets, budget deltas, validation warnings, human
fa/en summary and sentence lists. The UI renders the same structure in both
languages; raw JSON is never shown as the primary diff.

## Undo, redo and coalescing

- Session-only bounded stacks (default depth cap 64). Undo restores the exact
  `before` snapshot; redo restores the exact `after` snapshot — hash equality
  is asserted by tests.
- Continuous gestures call `txn.set_coalesce_key(Some("drag:<node>"))`; commits
  with the same key merge into the previous history entry so one drag is one
  undo step.
- A new commit clears the redo stack.

## Audit log

Each commit and undo/redo appends a JSON-lines record to
`<project>/.triadia/audit.jsonl` (written atomically before state swap):
`id`, `transactionId`, `timestampMs`, `actorKind` (`user`/`agent`/`system`),
`tool`, `labelFa`/`labelEn`, `commandKinds`, `tokenCost`, `reversible`,
`beforeHash`, `afterHash`, `parentTransactionId`. The log contains no secrets
and is loaded on session start. If writing the audit record fails, the commit
is rejected and the IR is untouched.

## HTTP surface (app-shell)

- `POST /api/projects/:id/commands/preview` `{ commands: [...] }` → `{ preview }`
- `POST /api/projects/:id/commands` `{ commands, confirmed, actor, coalesceKey }`
  → `{ outcome, history, hash }`; `409` on confirmation/stale, `422` on validation.
- `POST /api/projects/:id/undo` / `redo` → `{ project, history, hash, audit }`
- `GET /api/projects/:id` → `{ project, issues, history, audit, hash }`
- `POST /api/projects/:id/save` is closed with `405 USE_COMMAND_BUS`.

## Weak-profile benchmark

`crates/command-bus/tests/bus_tests.rs::ten_thousand_commands_apply_and_undo_hash`
stages, commits, and undoes 10,000 `setTransform` commands on a blank-project
box scene. Measured on moz1 (weak host, debug test build): ~0.05 s for the
batch apply+commit+undo (asserted under 20 s); see
`docs/evidence/stage-02/tests.log`.

## Stage 10 terrain commands

- `createTerrain { sceneId?, resolution, size, heightScale, seed }` → inverse
  restores `terrain: null`.
- `deleteTerrain { sceneId? }` — broad, requires confirmation.
- `terrainSculpt { sceneId?, stroke{ mode, dabs[], flattenHeight?, ramp? } }`
  raise/lower/smooth/flatten/ramp; inverse is `terrainRestoreGrid` with dirty
  8×8 height tiles only.
- `terrainPaint { sceneId?, stroke{ layer, dabs[], erase, opacity } }` —
  inverse carries only dirty splat tiles.
- `terrainHoleBrush { sceneId?, dabs[], hole }` — inverse carries hole tiles.
- `terrainFlattenPad { sceneId?, center?, radius, blendRadius,
  targetHeight?, nodeId? }` — inverse carries dirty height tiles.
- `terrainGenerate { sceneId?, preset, seed, amplitude, erosionPasses }` —
  broad, requires confirmation.
- `terrainSetLayers { sceneId?, layers }` — 1..8 unique layers; weights
  preserved by id.
- `terrainAutoPaint { sceneId?, slopeThresholdDeg, waterLevel }` — broad.
- `terrainSetResolution { sceneId?, resolution }` — broad, resamples.
- `terrainSetScatter { sceneId?, scatter }`.
- Internal only: `restoreTerrain`, `terrainRestoreGrid` (rejected from
  UI/agent with `INTERNAL_COMMAND`).

`GET /api/projects/:id/terrain?sceneId=...` returns decoded base64 grids,
layers, preset budget, budget warnings and scatter preview counts for the
running Three.js preview and panel.

## Stage 11 level commands

`createPrefabFromNodes`, `insertPrefabInstance`, `deletePrefab` (broad),
`updatePrefab` (broad), `setPrefabOverride`, `clearPrefabOverride`,
`scatterPlace` (broad at count ≥12; same `groupTag` replaces), `arrayDuplicate`,
`duplicateAlongPath`, `mirrorDuplicate` (broad over 20 new entities),
`alignNodes`, `distributeNodes`; internal `removePrefabDef`/`restorePrefabDef`
are rejected from outside. `POST /api/snap` exposes the shared Rust snap engine.

## Stage 12 material commands

`applyMaterialPreset` (broad >20), `copyMaterial` (broad >20),
`setMaterialOverride`, `resetMaterialOverrides`, `createMaterialDef`,
`updateMaterialDef` (broad), `deleteMaterialDef` (broad, `MATERIAL_IN_USE`),
`applyMaterialDef`; internal `restoreNodeComponents`/`removeMaterialDef`/
`restoreMaterialDef` rejected from outside. HTTP:`GET /api/materials/presets`,
`POST /api/projects/:id/materials/extract`, `POST /api/projects/:id/materials/downscale`.


## Stage 14 commands — graphics presets and hidden advanced knobs

- `setPreset { preset }` — switches preset and syncs `settings.advanced` to
  that preset's defaults; inverse restores both preset and advanced exactly.
  Scene IR hash is invariant.
- `setPresetKeepAdvanced { preset }` — switches preset without discarding
  custom advanced knobs (used by the explicit keep-or-reset dialog); inverse
  restores prior preset.
- `setAdvancedGraphics { advanced }` — full replace of advanced knobs;
  validated by `ADVANCED_GRAPHICS_RANGE` (atomic rejection), exact inverse.
- `resetAdvancedGraphics {}` — resets advanced knobs to the active preset
  defaults; exact inverse.

Agent actors need explicit confirmation (`CONFIRMATION_REQUIRED` fa/en) for
these global graphics transactions; human edits remain one Undo step. Diff
shows preset + advanced field changes and human fa/en summaries.


## Stage 15 commands — behavior card stacks

- `insertCardRecipe { recipeId, targetNodeId, seed? }` — deterministic starter
  recipe stack; inverse removes the new stack.
- `addCard { behaviorId, card, index? }` / `removeCard { behaviorId, cardId }` /
  `removeCardFromStack { behaviorId, cardId, }` / `updateCard { behaviorId, card }`
  / `reorderCards { behaviorId, cardIds }`
- `setCardEnabled { behaviorId, cardId, enabled }`,
  `setCardBreakpoint { behaviorId, cardId, breakpoint }`
- `setBehaviorRuntime { behaviorId, enabled?, once?, cooldownSecs?, priority? }`

All have exact pre-state inverses; card errors are fa/en validation issues
(`CARD_*`). Card deletion commands are confirmation-worthy for users; for agent
actors, composing/editing/removing stacks and inserting recipes require
`CONFIRMATION_REQUIRED` confirmation. Preview Diff reports card stack changes.


## Stage 16 commands — sentence builder

- `insertSentence { templateId, slots, seed? }` — compiles a typed sentence
  template into real cards + `sentenceFa/sentenceEn`; inverse removes the
  behavior. Slot errors (`SLOT_*` / `SENTENCE_TEMPLATE_UNKNOWN`) are bilingual
  and atomic.
- `setSentence { behaviorId, templateId, slots }` — rewrites an existing stack
  from a sentence template preserving behavior id; inverse exact restore.
- `restoreBehaviorExact { behavior }` — internal-only (rejected from users and
  agents) used as the inverse of granular card edits so sentence text and card
  state restore byte-exactly.

Granular card edits sync matching sentence templates automatically. Agent
actors need confirmation for `insertSentence` / `setSentence`
(`sentences_compose`); preview Diff includes the readable sentence.


## Stage 17 commands — variables, HUD, menus, save config

- `addVariable { variable }`, `updateVariable { variable }`,
  `removeVariable { variable_id }` (delete confirmation; the inverse of add).
- `setHudConfig { hud }`, `setMenus { menus }`, `setSaveConfig { save }` —
  full IR config replace with exact inverse and fa/en validation.

Agent actors need Broad confirmation for all six commands (`state_*` tools);
preview Diff includes variables/HUD/menus/save human summaries.


## Stage 18 commands — enemy AI and navigation

- `addEnemyAgent { enemy }`, `updateEnemyAgent { enemy }`,
  `removeEnemyAgent { enemyId }` (delete confirmation; inverse of add).
- `setNavConfig { nav }` — full `NavMeshConfig` replace (radius/height/cell/
  climb/time-slice/off-mesh links/baked signature), exact inverse.
- `rebakeNav { sceneId? }` — computes the deterministic navmesh signature and
  stores `bakedSignature`; inverse restores prior nav config. Geometry changes
  make it stale (`AI_NAV_STALE` warning) until rebaked.
- `setAiDifficulty { difficulty }` — global reaction/accuracy/damage knobs
  exposed as GameState variables `ai_reaction_time`, `ai_accuracy`,
  `ai_damage`; exact inverse.

All AI validation errors (`AI_*` / `OVER_BUDGET_ENEMIES`) are bilingual and
atomic. Agent actors need Broad confirmation for every mutating AI command
(`ai_place_enemy`, `ai_set_patrol`, `ai_tune_senses`, `ai_configure_nav`,
`ai_configure_difficulty`); `ai_validate_reachability` is read-only. Diff
reports enemies/nav/difficulty changes in fa/en human summaries.


## Stage 19 commands — combat, health, weapons

- `setCombatConfig { combat }` — replaces the full `Project.combat` config
  (health, damage types, resistances, weapons, default weapon, feedback,
  death/loot, pickups, friendly fire) with exact inverse, atomic validation
  (`COMBAT_*` fa/en) and readable fa/en Diff summary. Agent actors need Broad
  confirmation (`combat_equip_preset`, `combat_tune_weapon`,
  `combat_configure_health_feedback`); `combat_simulate_dps` is read-only.
- `on_damaged` trigger + `mitigate_damage` action cards are validated by the
  card stack validator and apply through `CardStacks.notify_damaged()`.
