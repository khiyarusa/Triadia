# Stage 24 evidence — adventure: dialogue, quests, inventory

All artefacts were produced from the running editor/server (`app-shell` +
`ui/dist`), real Godot 4.8-stable headless/Play/export runs on moz1.

## What was built

- **IR**: skip-default `Project.adventure` (`AdventureConfig`) with dialogue
  trees (lines, fa/en speaker/text, portrait/voice stubs, per-line text speed,
  camera/timeline hooks, conditions, effects, choices, ending), quests (giver,
  start stage, stages/objectives talk/fetch/return/reach/custom, markers,
  rewards), items with CC0 icon provenance (source URL, licence, author,
  blake3 hash), inventory UI config (grid/list, columns, capacity, weight,
  RTL mirror, controller/touch nav), NPC interactions (prompt, facing range,
  face-player, schedule stub times, reputation variable), accessibility (text
  speed presets/cps, skip, fast-forward, backlog, subtitle scale, auto-advance)
  and cutscene-lite hooks. Canonicalization sorts all new collections.
- **Validation/simulation**: soft-lock and unreachable-line detection, choice
  targets, condition variables/ops, effect targets across variables/items/
  quests, quest stage chain reachability, missing fetch items/NPCs/markers,
  item stack/weight/equip rules, CC0 icon licence checks, inventory bounds,
  NPC prompts/tree/quest/schedule, accessibility bounds, cutscene hooks,
  fa/en translation completeness, weak budget warning (20 items/6 quests/
  8 dialogues). `simulate_dialogue`/`simulate_quest`/`validate_story` prove
  dialogue endings and the talk→fetch→return quest chain before Play.
- **One-transaction village template**: `applyAdventureTemplate { variant:
  "village", seed }` builds 32 real IR nodes (ground, stone path, 3 houses,
  well, 6 trees, sun, player, elder/merchant/child NPCs, lantern pickup) plus
  3 bilingual dialogue trees, the Lost Lantern quest, 4 CC0 items, 4 HUD
  widgets, 5 menus and save config; Undo restores exact pre-template hash,
  Redo reapplies. `setAdventureConfig` has exact snapshot inverse;
  `updateAdventureTemplate` bumps version preserving edits.
- **Generated runtime**: `scripts/adventure_runtime.gd` autoload with typewriter
  dialogue box, fa RTL choices, NPC talk prompt/facing, pickup handling,
  quest stage/journal/HUD updates, generated grid/list inventory UI with
  weights/stacks/use/equip, accessibility skip/fast-forward/backlog, cutscene
  camera hooks, GameState variable persistence (`adv_inv_*`, `adv_equip_*`,
  `adv_quest_id/stage`) and SaveSystem load sync. `--adventure-test=1`
  self-test and `--adventure-demo=1` Play demo; `--skip-menu=1` used for
  clean Play captures.
- **API/agent/UI**: `GET /api/adventure/library`,
  `GET /api/projects/:id/adventure`,
  `POST /api/projects/:id/adventure/validate-story`; agent tools
  `adventure_build_village` (16, Broad), `adventure_draft_dialogue` (12,
  Broad), `adventure_build_quest` (10, Broad), `adventure_create_items` (8,
  Broad), `adventure_validate_story` (4, read-only); **Adventure /
  ماجراجویی** rail panel fa/en RTL with dialogue editor (lines/choices/
  conditions/effects/text speed/camera/timeline/portrait/voice hooks), quest
  stage/objective editor, item CC0 icon/licence editor, inventory layout,
  NPC/accessibility settings and story validation.
- **Exports/CI**: `export_slice` adds `adventure-windows/android/linux`; CI
  export-slice builds adventure Windows + Android artifacts and
  windows-clean-run runs the exported Windows exe with `--adventure-test=1`.
- **Docs**: `docs/ADVENTURE.md`, agent catalogue stage 24 amendment.

## Evidence files

- `ui-flow.log` — real UI weak slice: library template v1, 4 icons, 4 item
  presets; one-click village template `nodes 16→32`, 3 dialogues/1 quest/
  4 items/3 NPCs/4 HUD widgets/5 menus; UI Undo exact pre-template hash +
  Redo exact; story validation fa/en valid; dialogue editor added
  `choice-3`, edited choice fa text, line textSpeed 60; quest editor stage
  fetch nameEn + lantern objective textEn; item CC0 icon record shows
  `CC0 1.0 Universal · polyhaven.com/a/metal_plate · hash a696a2db6e`;
  bread maxStack 12, inventory list/columns 3/capacity 24; accessibility
  fast/66 cps, backlog 90, elder prompt fa edited; console errors none,
  expected 409/400=0.
- `adventure-library.json` — `/api/adventure/library` real response (icons
  with source/licence/hash, item presets, speeds, inventory defaults).
- `agent-path.log` + `adventure-agent-audit-fa/en.png` — `setAdventureConfig`
  preview fa/en Diff; unconfirmed agent 409 `CONFIRMATION_REQUIRED`
  bilingual hash unchanged; confirmed actor=agent tool=`adventure_draft_dialogue`
  cost=12 lineFa/backlog edited; Undo exact; `adventure_validate_story`
  read-only valid true 3/1/4 missingTranslations 0 hash unchanged; audit
  visible.
- `godot-selftest.log` / `godot-runtime.log` — real Godot 4.8 headless
  `--adventure-test=1 --language fa --skip-menu=1`, exit 0, zero errors:
  `TRIADIA_ADVENTURE_READY:template=adventure-template-v1:version=1:variant=village:
  dialogues=3:quests=1:items=4:npcs=3:textSpeed=66.0:layout=list:columns=3:slots=24:locale=fa:rtl=true`,
  accessibility/inventory-UI markers, dialogue path accept→turn_in, quest
  stages talk/fetch/return completed with rewards, inventory bread use
  50→70 + equip lantern/weight 1.70, save roundtrip `ok=true` restoring
  quest/inventory/variables exact, text/backlog/guard=true, TEST_DONE.
- `godot-import.log` exit 0; `godot-play-adventure-{fa,en}.log` +
  `adventure-play-{fa,en}-{overview,dialogue,inventory,journal}.png` — real
  Xvfb Godot OpenGL3 `--write-movie` 54 frames 1280×720 per locale with
  `--language fa/en --skip-menu=1 --adventure-demo=1`: village, elder
  dialogue with RTL/LTR choices, generated inventory, quest journal; exit 0,
  zero errors, dialogue/choice/inventory/journal markers present; copied to
  `screenshots/stage-24-*.png`.
- `export-smoke.log` — real Godot 4.8 Linux export 76,057,208 bytes exit 0 +
  exported binary headless `--adventure-test=1 --language fa --skip-menu=1`:
  READY + SAVE ok + TEST_DONE, exit 0, zero errors.
- UI screenshots fa/en: `adventure-panel-empty-{fa,en}`,
  `adventure-template-{fa,en}`, `adventure-validation-{fa,en}`,
  `adventure-dialogue-{fa,en}`, `adventure-quests-{fa,en}`,
  `adventure-items-{fa,en}`, `adventure-settings-{fa,en}`,
  `adventure-agent-audit-{fa,en}`, Play overview/dialogue/inventory/journal
  fa+en → `screenshots/stage-24-*.png` (24 files).
- `performance.log` — weak host: UI template apply roundtrip 2,689 ms
  software browser; codegen 46 ms (19 files); headless self-test wall
  1,189 ms exit 0; weak Xvfb write-movie 54 frames 1280×720 12,996 ms (fa)
  / 11,068 ms (en); Linux export 12,325 ms / 76.06 MB.
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets`
  green (79 suites, 0 failed); stage 24: IR `adventure_tests` 5/5 (incl.
  proptest), Command Bus `stage24_tests` 5/5 (incl. proptest undo/redo),
  Codegen `stage24_tests` 3/3 (deterministic + headless fa RTL + headless
  en LTR self-test), app-shell `stage24_tests` 1/1 HTTP library/apply/agent/
  validate/undo; all prior suites green including golden codegen unchanged.
- `ui-check.log` 0 errors (99 warnings), `ui-test.log` 22/22,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK,
  `console.log` editor errors none.

## Playtest notes

- Beginner recipe “talk to NPC, fetch item, return”: village template apply →
  talk to elder (accept quest; stage jump to fetch) → pick up glowing lantern
  near well (fetch completes to return) → return to elder and choose “I
  brought the lantern!” (turn-in + coins/reputation). Hand-walk in the real
  editor/Play is ~3 minutes, well under the 10-minute target; the scripted
  proof runs in the self-test and demo logs.
- Weak preset target 30 FPS with 4 items and 3 dialogue trees; budget warning
  above 20 items / 6 quests / 8 dialogues. Inventory slots 16, weight limit
  20; bread +20 health, herb +5, lantern equips trinket, coins stack to 99.

## Known gaps (honest)

- Voice is an asset hook + stub flag with no audio playback yet.
- NPC schedules are validated/stored HH:MM stub times; NPCs do not wander by
  clock yet, and reputation is a variable hook surfaced in effects/HUD.
- Cutscene-lite emits camera-move hooks but full timeline sequencing lands in
  stage 28.
- Save captures dialogue/quest/inventory state at line boundaries (inventory,
  equip, quest id/stage/backlog), not mid-typewriter frame state.
- Touch/controller navigation flags are config/self-test proven; moz1 has no
  touchscreen and software rendering timings are floors.
- Local export smoke is Linux; CI covers adventure Windows exe + Android APK
  export/clean-run.

Next: stage 25.
