# Stage 15 evidence — behavior cards, compilation, recipes and Play proof

Real artifact: Rust `app-shell` at `127.0.0.1:43119` (data dir
`/tmp/opencode/triadia-s15`, DISPLAY via Xvfb :99 for real Play),
Svelte UI in headless Chromium (SwiftShader), pinned Godot 4.8-stable headless
+ Xvfb OpenGL3.

## What shipped

- Typed card model in IR: `BehaviorDef.cards: Vec<CardDef>` (id, cardType,
  typed params, enabled, breakpoint) + stack runtime `enabled/once/
  cooldownSecs/priority`, skip-default so legacy fixtures/hashes stay intact.
- Rust card library (`crates/ir/src/cards.rs`, 38 card types across
  trigger/condition/action roles, typed parameter schemas, icons, fa/en names
  and descriptions) and 10 starter recipes (collect_coin, goal_win, jump_pad,
  damage_hazard, heal_zone, patrol_enemy, timer_door, switch_toggle,
  dialogue_intro, lose_trap) with deterministic `build_recipe_behavior`.
- Validation with fa/en per-card issues: unknown type, id collisions, order,
  missing trigger/action, missing/wrong/out-of-range typed params, missing
  entities/assets, stack length (32) and project budget (200) with warnings,
  cooldown range, per-frame warning, and infinite-loop guards (self-spawn,
  every-frame spawn, sub-0.1s timer spawn). Disabled stacks/cards bypass.
- Commands with exact inverses: insertCardRecipe, addCard, removeCard,
  removeCardFromStack, updateCard, reorderCards, setCardEnabled,
  setCardBreakpoint, setBehaviorRuntime + existing add/set/removeBehaviorCard.
  Agent actors need confirmation for compose/update/remove/recipe; card delete
  always confirms. Diff shows card stack changes fa/en.
- Deterministic GDScript compiler (`codegen::gdscript::card_stacks_script`)
  emitting plain GDScript autoload `CardStacks` (no interpreter), source-line
  `# CARD:<behavior>:<card>` markers, mapping.json.cards, disabled card code
  removal, breakpoints (`TRIADIA_CARD_BREAK`), runtime errors
  (`TRIADIA_CARD_ERROR`), legacy collectible/goal script suppression and
  compatibility groups.
- Play log mapping in `play.rs` maps card error/breakpoint/source-line lines
  to behaviorId/cardId/cardType/target entity with fa/en guidance; UI Play
  panel "Show card in editor" opens Behaviors and highlights the exact row.
- Behaviors panel fa/en: starter recipe grid, target picker, drag/arrow
  reorder, duplicate, confirmed delete, disable, breakpoint toggle, typed
  parameter editors, add card, stack runtime form, JSON export/import, legacy
  section, validation toasts and Play-log highlight.
- Server routes `GET /api/cards/library`, `POST /api/projects/:id/cards/validate`;
  agent tools cards_list_library, cards_validate_stack, cards_insert_recipe,
  cards_compose_stack, cards_remove_stack.
- Docs: `docs/BEHAVIOR-CARDS.md`.

## Real artifact results

- UI flow (`ui-flow.log`): card library 38 types / 10 recipes; slice
  collectibles (3) + goal (1) rebuilt purely with on_area_enter →
  collect_self/win_game cards via preview/commit, scene nodes identical;
  panel fa/en captured; recipe inserted via one click; card param edited through
  typed UI field (value 1→2) + undo; action card added and reordered via
  drag/arrow; breakpoint toggled; delete-card confirmation modal shown and
  cancelled; stack exported to `exported-stack.json`
  (`triadia-card-recipe-v1`, 3 cards) and imported back as new stack; undo
  chain restored exact baseline; invalid-stack validate endpoint returns
  `CARD_PER_FRAME_WARNING` + 2 `CARD_LOOP_RISK` fa/en; console errors none.
- Card Play proof (`card-playthrough.log`): real headless Godot 4.8 run of
  card-rebuilt slice `exit=0`, errors=false, cardActions=2, cardBreaks=1,
  `TRIADIA_PLAYTEST_SCORE:1 star_reached=true`,
  `TRIADIA_PLAYTEST_GOAL:reached=true won=true score=1`, WIN at frame 776
  (12.93 s simulated); real Xvfb Godot Play captures `cards-play-fa/en.png`
  exit 0 zero errors.
- Agent path (`agent-path.log`): compose preview Diff fa/en; unconfirmed
  `cards_compose_stack` 409 bilingual hash unchanged; confirmed actor agent
  cost 16 audit; undo exact; `cards_insert_recipe` unconfirmed 409/confirmed
  cost 12/undo exact; `cards_remove_stack` unconfirmed 409/confirmed cost
  6/undo exact; audit modal fa/en shows all three tools.
- Runtime error mapping (`play-log-mapping.log`): real Play session probe
  `play_animation` missing on card `b-anim-probe:a` produced mapped line
  behaviorId=b-anim-probe cardId=a cardType=play_animation target node path
  with fa/en message; UI clicked Show card in editor and highlighted the exact
  card row (`cards-play-log-fa.png`, `cards-play-highlight-fa/en.png`); Play
  stopped cleanly (`running=false`).
- Tests (`tests.log`): workspace green with TRIADIA_REQUIRE_GODOT=1 — IR
  cards 4 (library/recipes/determinism, rebuilt slice validation + canonical
  roundtrip, typed errors/loop guards/disabled bypass, card count budget);
  Command Bus stage15 4 (all inverses exact, validation/diff, agent
  confirmations/audit, proptest undo/redo); codegen stage15 2 (deterministic
  compile + mapping + exact disabled-card code removal, headless Godot
  playthrough on card-rebuilt slice); app-shell stage15 1 (HTTP library,
  rebuild preview/commit, validate, 422 invalid, codegen mapping/autoload,
  agent preview/confirm/audit/undo for compose/recipe/remove, agent tools,
  play log card mapping); all prior suites green.
- UI check 0 errors (`ui-check.log`), 22/22 vitest (`ui-test.log`), build OK
  (`ui-build.log`), licence 120 crates/96 npm + pins (`licence.log`).
- Library/recipe snapshot `library.json`, exported recipe
  `exported-stack.json`.

## Screenshots (fa/en)

`cards-panel-fa/en`, `cards-recipe-fa`, `cards-edited-fa`, `cards-reorder-fa`,
`cards-breakpoint-fa`, `cards-remove-confirm-fa`, `cards-agent-audit-fa/en`,
`cards-play-fa/en`, `cards-play-log-fa`, `cards-play-highlight-fa/en`;
copies in `screenshots/stage-15-*.png`.

## Known gaps

- Card library v1 compiles a curated set of triggers/conditions/actions;
  sub-stacks/reusable recipes beyond the 10 starter recipes and nested card
  calls are not in v1 (infinite-loop guards cover spawn/timer/self cases).
- Dialogue card is a bilingual HUD message stub (full dialogue trees are stage
  35); breakpoint stub logs a marker and highlights from Play log, it does not
  pause Godot execution.
- Card stacks target one entity per stack; multi-entity scenario wiring uses
  entity refs inside card params.
