# Adventure: dialogue, quests and inventory (stage 24)

Stage 24 turns Triadia into a story-game maker without code. Authors write
fa-first dialogue, attach English parallel text, chain quests and define items
with CC0 icon provenance; Play runs the same IR through generated GDScript and
saving keeps quest/dialogue/inventory state exact.

## Dialogue semantics (`adventure.dialogues[]`)

- A `DialogueTree` belongs to an NPC node (`npcNodeId`) and starts at
  `startLineId`. Lines hold bilingual `speakerFa/En`, `textFa/En`, optional
  portrait/voice asset ids, `voiceStub`, per-line `textSpeed` (5–200 chars/s),
  cutscene-lite `cameraMove`/`timelineCue` hooks (stage 28 timeline), reusable
  `conditions` and `effects`, plus either `nextLineId`, `choices` or `ending`.
- Authoring is fa-first: every visible string must have both `fa` and `en`.
  `missing_translations` reports exact paths; validation flags them as
  `ADVENTURE_TRANSLATION` until complete. Persian strings use ZWNJ where
  needed and the generated UI switches Godot `layout_direction` to RTL.
- Choices (`DialogueChoice`) have bilingual text, optional `once`, conditions
  and effects, and a required continuation. A line with no continuation and
  no `ending`, an unreachable ending, or a choice pointing at a missing line is
  a `ADVENTURE_SOFTLOCK` / `ADVENTURE_CHOICE_TARGET` error; cycles that cannot
  reach an ending also fail. Play adds `TRIADIA_ADVENTURE_SOFTLOCK_GUARD`.
- Conditions reuse the stage 17 game variables only: `== != > >= < <= has`
  over variables from `stateUi.variables`. Effects reuse the same variables,
  items and quests: `setVar`, `addVar`, `giveItem`, `takeItem`, `startQuest`,
  `setQuestStage`, `advanceQuest`, `addReputation`, `cameraMove`. There is no
  separate scripting language; unknown targets are rejected with fa/en errors.
- Playback: typewriter at `accessibility.textSpeedCharsPerSec` (per-line
  override), skip/instant with Tab, Enter/E to advance, gamepad A, a bounded
  backlog (10–200), and clickable/controller-navigable choices.

## Quest model (`adventure.quests[]`)

- A quest has a giver node, starting stage and ordered stages. Each stage has
  objectives (`talk`, `fetch`, `return`, `reach`, `custom`) with bilingual text,
  count, optional marker node/radius, optional flag, a `nextStageId` and
  rewards (effects). Terminal stage without `nextStageId` completes the quest.
- Validation: empty/duplicate ids, unknown start/next stages, empty objectives,
  missing fetch items (`ADVENTURE_QUEST_MISSING_ITEM`), missing NPC/marker nodes
  (`ADVENTURE_QUEST_MISSING_NPC`), stages unreachable from start
  (`ADVENTURE_QUEST_UNREACHABLE`, warning) and non-repeatable cycles are
  flagged in fa/en. `simulate_quest` proves the chain completes.
- Runtime: `npc` prompts appear inside `facingRange`, face the player when
  talking, expose schedule stub times and a reputation variable hook; quest
  markers/objectives update the HUD and journal (J), and rewards run through
  the shared effect interpreter. `TRIADIA_ADVENTURE_QUEST_STAGE/COMPLETED`
  markers prove transitions.

## Inventory rules (`adventure.items[]`, `adventure.inventory`)

- Items define bilingual names/descriptions, glyph icon, stackable/max stack
  (1–999), weight, usable flag/use effects, optional equip slot
  (`weapon/armor/trinket`) and tags.
- Icons come from the approved CC0 registry subset (`polyhaven:metal_plate`,
  `brown_planks_05`, `brick_wall_001`, `aerial_beach_01`) or project assets.
  Every item records source URL, licence, licence URL, author and blake3 hash;
  unknown ids are `ADVENTURE_ICON_LICENCE` errors and are never guessed.
  `/api/adventure/library` returns the real registry records.
- Inventory UI config: grid/list, 1–8 columns, 1–64 slots, weight limit,
  show-weight, RTL mirroring in fa, controller and touch navigation. Play
  renders the grid/list inside a CanvasLayer with Vazirmatn, mirrors it for
  Persian, tracks weight/stack limits, uses items (bread +20 health, herb +5),
  equips trinkets and logs card markers. Weak preset warns above 20 items,
  6 quests or 8 dialogues.

## Accessibility and cutscene-lite

- Text speed presets slow/normal/fast/instant (22/42/66/200 chars/s), custom
  5–200 cps, subtitle scale 0.75–2, skip, fast-forward, auto-advance option and
  backlog size. Generated Play prints an accessibility marker and enforces
  skip/backlog limits.
- Dialogue lines can carry `cameraMove` and `timelineCue`; `cutsceneHooks`
  link a dialogue line to a camera move and hold duration, validated for
  existing line/tree and non-empty move. Stage 24 emits
  `TRIADIA_ADVENTURE_CAMERA_HOOK`; the full timeline ships in stage 28.

## Save integration

`AdventureRuntime` stores inventory counts, equipment, active quest id/stage in
GameState variables (`adv_inv_*`, `adv_equip_*`, `adv_quest_id`,
`adv_quest_stage`) alongside ordinary variables. SaveSystem captures them in
save slots; loading calls `apply_state` → `sync_from_state` so dialogue, quest
and inventory state match byte-for-byte after load. The headless self-test
mutates state after saving, loads the slot and asserts the snapshot equality
(`TRIADIA_ADVENTURE_TEST_SAVE:ok=true`).

## Template and commands

- `applyAdventureTemplate { variant:"village", seed }` builds one deterministic
  village in one Command Bus transaction: ground/path/houses/well/trees/sun,
  player, elder/merchant/child NPCs, lantern pickup, 3 bilingual dialogue trees,
  the Lost Lantern quest (`talk → fetch → return` chain), 4 CC0 items, HUD
  widgets, menus and save config. Undo restores the exact prior hash; redo
  reapplies it. `setAdventureConfig` replaces config atomically with snapshot
  inverse; `updateAdventureTemplate` bumps version preserving edits.
- Beginner recipe “talk to NPC, fetch item, return”: create for free in the
  panel → talk to elder (accept) → pick up lantern by the well → return to
  elder; about 3 minutes by hand, far below the 10 minute target. The timed
  proof path is logged in `docs/evidence/stage-24/ui-flow.log` and the Godot
  self-test.
- API: `GET /api/adventure/library`, `GET /api/projects/:id/adventure`,
  `POST /api/projects/:id/adventure/validate-story`; agent tools
  `adventure_build_village`, `adventure_draft_dialogue`, `adventure_build_quest`,
  `adventure_create_items` (Broad confirmation + audit) and
  `adventure_validate_story` (read-only).
- Editor panel: Adventure / ماجراجویی rail with dialogue editor (lines,
  choices, conditions, effects, text speed, camera/timeline hooks, portrait/
  voice stubs), quest stage/objective editor, item/CC0 icon/licence editor,
  inventory layout, NPC prompts/facing/schedule/reputation and accessibility
  settings, plus story validation and fa/en issues.

## Generated Play

`scripts/adventure_runtime.gd` is an autoload generated deterministically from
IR and mapping; it builds the interaction prompt, typewriter dialogue box with
RTL choices, inventory/journal panels, NPC facing, pickups, quest tracker and
save sync. `--adventure-test=1` proves dialogue traversal, quest chain,
inventory use/equip/weight, save roundtrip, accessibility/backlog and bad-choice
guard; `--adventure-demo=1` drives the real Play screenshots (overview,
dialogue, inventory, journal) in fa and en.

## Validation codes

`ADVENTURE_TEMPLATE_VERSION`, `ADVENTURE_PLAYER`, `ADVENTURE_DIALOGUE`,
`ADVENTURE_DIALOGUE_START`, `ADVENTURE_DIALOGUE_NPC`,
`ADVENTURE_DIALOGUE_UNREACHABLE`, `ADVENTURE_CHOICE_TARGET`,
`ADVENTURE_SOFTLOCK`, `ADVENTURE_CONDITION`, `ADVENTURE_EFFECT_TARGET`,
`ADVENTURE_QUEST`, `ADVENTURE_QUEST_STAGE`, `ADVENTURE_QUEST_MISSING_ITEM`,
`ADVENTURE_QUEST_MISSING_NPC`, `ADVENTURE_QUEST_UNREACHABLE`,
`ADVENTURE_ITEM`, `ADVENTURE_ICON_LICENCE`, `ADVENTURE_INVENTORY`,
`ADVENTURE_NPC`, `ADVENTURE_NPC_SCHEDULE`, `ADVENTURE_ACCESSIBILITY`,
`ADVENTURE_CUTSCENE_HOOK`, `ADVENTURE_TRANSLATION`, `ADVENTURE_BUDGET`,
`ADVENTURE_STATE`.

## Known gaps (honest)

- Voice is a recorded asset hook + stub flag with no audio playback yet; audio
  remains an asset hook until a licensed voice pack is installed.
- NPC schedules are stored/validated as HH:MM stub times and do not move NPCs
  by clock yet; reputation is a variable hook surfaced in HUD/dialogue effects.
- Cutscene-lite emits camera-move hooks but full timeline sequencing lands in
  stage 28.
- Dialogue state is saved at line boundaries (inventory, equip, quest id/stage
  and backlog resume), not mid-typewriter Frame-by-frame.
- Inventory navigation flags are config/self-test proven; moz1 has no
  touchscreen and software rendering is measured as a performance floor.
