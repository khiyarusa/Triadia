# 02 — IR & Command Bus: Triadia (tentative name, unconfirmed)

> Single IR source of truth. Human and in-tool agent mutate the game
> ONLY through Command Bus transactions: preview + Diff, per-transaction
> Undo, validation, journal. Deterministic GDScript codegen from IR.

## 1. Principles

1. **One truth:** IR document. Preview and Godot project are derived views.
2. **One mutation path:** Command Bus. UI drag, card edit, sentence builder,
   agent tool — all become commands. No side doors.
3. **Every change previewable, diffable, undoable.** No silent mutation.
4. **Contracts everywhere:** requires / ensures / errors per command & tool,
   Rattle-style, property-tested.
5. **Beginner-safe:** invalid states unrepresentable or rejected with
   human Persian explanation + suggested fix, never raw stack trace.

## 2. IR document structure

```jsonc
{
  "irVersion": 1,
  "project": { "id": "…", "nameFa": "…", "nameEn": "…",
               "templateOrigin": "platformer-3d", "createdWith": "…" },
  "settings": { "preset": "balanced", "advanced": { /* hidden knobs */ },
                "input": {}, "audio": {}, "export": {} },
  "scenes": [ Scene ],          // v1 slice: 1 main scene + menu scene
  "assets": [ AssetRef ],       // manifest mirror; files by hash
  "behaviors": [ BehaviorDef ], // card instances + sentence-builder logic
  "strings": { "fa": {}, "en": {} },
  "meta": { "creatorCorner": {}, "licenceSummary": [] }
}
```

### 2.1 Scene / Node
- `Scene { id, nameFa, nameEn, rootNodeIds[], environment, spawnPoints[] }`
- `Node { id, parentId, name, transform{pos,rotEulerDeg,scale},
  kind, components[], visible, locked, tags[] }`
- Kinds v1: `group, mesh, character, camera, light, audio, trigger,
  platform, collectible, enemy, prop, ui-anchor, spawn, checkpoint`.
  New kind = schema bump + codegen + preview + card support together.
- Transform units: meters, degrees in IR/UI (radians only inside codegen),
  Y-up, right-handed mapping to Godot documented + tested with fixture.
- Stable IDs: ULID, generated in Rust, never reused after delete
  (tombstone in journal so Undo/redo + agent refs stay unambiguous).

### 2.2 Components (attached to nodes, typed, versioned)
Core set slice: `MeshRenderer, MaterialSlot, Collider, RigidBody,
CharacterController, CameraRig, LightSource, AudioSource, Animator,
BehaviorBinding, Health, CollectibleValue, Mover (path/elevator),
Spawner, TriggerZone, BillboardLabel`.
Each component schema: fields, defaults, ranges, fa/en labels, preset
interaction, Godot mapping, preview mapping. No free-form property bags.

### 2.3 Behaviors (cards + sentences, see 03)
- `BehaviorDef { id, targetNodeId, cardKind, params{}, sentenceFa, sentenceEn }`
- Sentence is rendered FROM structured params, never parsed back as truth.
  Example fa: «وقتی بازیکن به ستاره رسید، ۱۰ امتیاز بده و ستاره غیب بشه»
- Params typed (number slider range, node ref, enum, bool, color, sound ref).
- Escape hatch: `CodeSnippet { language:"gdscript-limited", source,
  declaredInputs[], declaredOutputs[] }` — limited, validated, marked.

### 2.4 AssetRef
`{ id, hash, kind:model|texture|material|rig|animation|audio|font,
   path, sourceUrl, licence:"CC0", licenceUrl, author, retrievedAt,
   originalName, optimizedVariants[] }`
- No AssetRef without source + licence. Bundled starter assets included.
- User-imported own files: licence = `user-owned`, source = `import`,
  still recorded; agent downloads remain CC0-only (see 04).

### 2.5 Settings & presets
- `preset: weak|balanced|ultra`; `advanced` overrides hidden by default.
- Changing preset is a command (undoable, Diff shows budget impact).
- Per-target export overrides (Android weak default suggestion) stored
  separately, never silently mutate editor preset.

## 3. Schema versioning & migration

- `irVersion` integer; migrations are pure Rust functions, property-tested:
  old fixture → migrate → validate → codegen → run test.
- Forward incompatibility (newer IR in older Triadia): human message,
  read-only open attempt, never corrupt file.
- Autosave writes canonical IR + journal; crash = last committed transaction.
- Canonical serialization: sorted keys, stable float formatting,
  LF, UTF-8; hash of canonical IR identifies exact game state.

## 4. Command Bus model

### 4.1 Transaction
```
Transaction {
  id, actor: human|agent|system, labelFa, labelEn,
  commands: [Command],           // atomic: all or nothing
  preview: Diff,                 // computed before apply
  inverse: [Command],            // for Undo, computed by core
  costEstimate?,                 // agent transactions only
  confirmation: none|required|granted,
  timestamp, parentTransactionId? // agent plan grouping
}
```
- Single user gesture = single transaction (drag coalesced, slider scrub
  coalesced, agent tool call = one transaction unless tool declares batch).
- Agent plan = sequence of transactions under one plan ID; each step
  individually undoable; "Undo whole plan" also offered.
- System transactions (migration, optimization apply) labelled as such,
  still undoable where data allows, backup offered where not.

### 4.2 Command catalogue (core; extend only with contracts + tests)
Scene/node: `CreateNode, DeleteNodes, DuplicateNodes, ReparentNode,
RenameNode, SetTransform, SetVisible, SetLocked, SetTags`.
Components: `AddComponent, RemoveComponent, SetComponentField`.
Behaviors: `AddBehaviorCard, RemoveBehaviorCard, SetBehaviorParam,
SetCodeSnippet`.
Assets: `InstallAsset, RemoveAsset, AssignMaterial, SetTexture`.
World: `SetEnvironment, SetPreset, SetAdvancedGraphics, SetSpawn`.
Project: `SetProjectName, SetStrings, SetExportSettings`.
Batch helpers (agent): `CreateStructure` (expands to node commands,
still one transaction, Diff lists every node), `ScatterProps`,
`ApplyTemplateSection` — expansion visible in Diff, never opaque.

### 4.3 Preview + Diff (mandatory)
Before apply, core computes:
- Human Diff fa/en: «۳ سکو اضافه می‌شه، ۱ ستاره حذف می‌شه، نور عوض می‌شه»
- Structured Diff: added/removed/changed node IDs, field old→new,
  asset installs with source+licence, budget delta (tris/texture/lights),
  warnings (overlap, floating, over-budget, missing collider).
- Preview rendering: ghost/highlight changed nodes in Three.js preview
  for agent + broad human operations; small direct manipulation applies
  live with Undo instead of modal preview (friction budget, see 03).
- Dry-run mode: agent plan preview without applying; user can approve
  plan, approve step-by-step, or reject. Default per risk (see 04).

## 5. Contracts: requires / ensures / errors

Every command + agent tool declares, in code + docs:
```
requires: preconditions (node exists, not locked, budget headroom or warn,
          asset licence CC0 for agent install, confirmation if broad)
ensures:  postconditions (IDs stable, parent acyclic, collider present
          where physics requires, Diff accurate, inverse restores hash)
errors:   typed codes + fa/en human message + recovery suggestion
undo:     inverse construction rule; irreversible only with backup+confirm
source:   asset source+licence fields where applicable
```
Example — `DeleteNodes`:
- requires: nodes exist; if count > threshold or subtree large or
  contains spawn/hero/camera → confirmation required (broad).
- ensures: descendants deleted, behavior refs cleaned or error listed,
  asset files retained until garbage-collect command (Undo safe).
- errors: `NODE_NOT_FOUND, NODE_LOCKED, CONFIRMATION_REQUIRED,
  REFERENCED_BY_BEHAVIOR` with fa messages.
- undo: restore exact subtree + refs; canonical hash equals pre-delete.

Property tests (mandatory): apply→undo = original hash; apply→redo =
applied hash; invalid command = no state change; Diff matches actual
change; codegen deterministic after any command sequence.

## 6. Undo / Redo / Journal

- Per-transaction Undo in UI: «واگرد» with label of what will undo
  («واگرد: ساخت پل»), Redo «دوباره انجام بده». Keyboard + button + agent panel.
- History panel: list transactions actor-labelled (تو / دستیار / سیستم),
  jump-to-point = sequential undo/redo with confirmation if agent plan partial.
- Journal persisted; reopen project keeps Undo history (bounded, e.g. 200
  transactions, oldest compacted with notice).
- Delete + broad confirmation interplay: confirmation never replaces Undo;
  both required for broad delete/replace (see 04).
- Asset files: reference-counted; delete node ≠ delete file until GC,
  so Undo never needs re-download.

## 7. Validation layers

1. **Schema:** types, ranges, required fields. Reject malformed IR/commands.
2. **Semantic:** acyclic hierarchy, unique spawn/hero rules per template,
   camera exists, behavior refs resolve, collider/body pairing (06).
3. **Budget:** preset budgets warn/block per severity (05). Over-budget
   export blocked with fix suggestions + optimization tool offer.
4. **Licence:** every asset source+licence present; agent assets CC0 only.
5. **Playability:** spawn reachable check (basic), fall-out-of-world guard,
   win condition exists if template requires. Warnings, not false certainty.
Validation results: structured `{severity, code, nodeId?, messageFa,
messageEn, fixCommand?}`; one-tap fix executes as normal transaction.

## 8. Codegen mapping (IR → Godot)

- Scene → Godot scene (.tscn text, deterministic ordering by stable ID path).
- Node kinds/components → Godot nodes (Node3D, MeshInstance3D,
  CharacterBody3D, RigidBody3D, Area3D, Camera3D, lights, AudioStreamPlayer3D…).
- Behavior cards → generated GDScript functions from templates, params
  as exported vars / constants; sentence stored as comment fa/en.
- Input actions, physics layers, rendering preset → project.godot settings.
- Assets copied/linked into generated project by hash name; import
  settings deterministic per preset (texture compression etc., see 05).
- Generated header + IR hash in generated project; stale detection trivial.
- Escape-hatch snippet: inserted in marked region, linted, errors mapped
  to node/card; snippet cannot access editor/agent/filesystem beyond
  declared Godot APIs allowlist v1.

## 9. Concurrency & actor arbitration

- Single-writer core: commands serialized. Human drag during agent plan:
  agent pauses at transaction boundary, UI shows «دستیار مکث کرد چون تو
  داری ویرایش می‌کنی», resume/replan offered. Never fight over node.
- Locked nodes: agent cannot modify locked subtree without confirmation;
  human lock is respected absolutely.
- Selection/view state is UI-only, not IR, not undoable, not exported.

## 10. Errors users actually see (examples)

- `OVER_BUDGET_WEAK`: «برای گوشی ضعیف سنگینه: بافت‌ها ۲ برابر حد مجازن.
  خودکار سبکش کنم؟» [سبک کن] [جزئیات]
- `MISSING_COLLIDER`: «این سکو برخورد نداره، بازیکن ازش رد می‌شه. اضافه کنم؟»
- `LICENCE_MISSING`: «منبع/مجوز این مدل ثبت نشده، قابل خروجی نیست.»
- `CONFIRMATION_REQUIRED`: «قراره ۴۲ تا چیز حذف بشه. مطمئنی؟» [حذف کن] [نه]
Raw codes shown only in expandable details for support/debugging.

## 11. Performance of Bus itself

- Command apply < 16 ms typical (template scene), Diff incremental by node ID.
- Drag coalescing: preview locally in Three.js, commit transaction on
  release (or throttled commit with single Undo entry).
- Large scatter/structure: chunked preview, progress, cancellable before apply;
  applied transaction still atomic.
- IR size guardrails: warn at node/asset counts beyond template budgets.

## 12. Testing checklist (stage gates)

- [ ] Canonical hash stable across save/load, fa/en name edits, reordering.
- [ ] Every command: requires/ensures/errors/undo contract test.
- [ ] Property: random valid command sequences → undo-all = initial hash.
- [ ] Codegen twice byte-identical; Play run test from generated project.
- [ ] Broad delete requires confirmation + Undo restores hash.
- [ ] Agent actor cannot bypass validation/licence/budget policy.
- [ ] Migration fixture per irVersion; corrupt IR fails humanely, file untouched.
