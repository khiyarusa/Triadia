# BEHAVIOR-CARDS.md — visual behavior cards, compilation and recipes

Stage 15. Product name tentative **Triadia** (no suffix, unconfirmed).

## 1. Card model in the single IR

A behavior card stack is a `BehaviorDef` in `Project.behaviors` with ordered
cards in `BehaviorDef.cards` (`CardDef { id, cardType, params, enabled,
breakpoint }`) plus stack runtime fields `enabled`, `once`, `cooldownSecs`,
`priority`. Legacy single-kind behaviors (`player_move`, `collectible`,
`goal_win`, …) keep empty `cards` and their old hand-written scripts; all new
fields are skip-default so earlier canonical fixtures stay byte-identical.

Each card type is declared in Rust (`crates/ir/src/cards.rs`) with role
(`trigger` / `condition` / `action`), fa/en name, description, icon and typed
parameters (`number` with min/max, `bool`, `text`, `variable`, `enum`,
`entity_ref`, `asset_ref`). The UI renders inputs from this schema; the agent
library tool returns the same data.

**Stack order & execution semantics**

1. Exactly one enabled **trigger** card, first in the stack.
2. Zero or more **conditions** (all enabled conditions must be true, AND).
3. One or more **actions**; they run in card order.
4. Stacks execute in `priority` descending, then `id` ascending. `on_start`
   runs once when the scene is ready; `on_tick` runs every frame when
   `interval == 0` (warning) or every `interval` seconds; `on_timer` starts at
   `seconds` and repeats unless the stack is `once`; `on_area_enter` connects
   to an Area3D collider or auto-creates a sphere area; `on_input` and
   `on_interact` listen in `_unhandled_input`; `on_signal` listens to the
   generated card signal bus.
5. `enabled: false` on a stack bypasses all of its generated code; disabling a
   card removes exactly that card's generated lines (no dead stubs). `once`
   stops repeats after first firing; `cooldownSecs` enforces a delay between
   firings. `breakpoint` logs `TRIADIA_CARD_BREAK:<behavior>:<card>` so Play
   debugging shows when that card ran.

## 2. Library v1

Triggers: `on_start`, `on_tick`, `on_timer`, `on_area_enter`, `on_input`,
`on_interact`, `on_signal`.

Conditions: `always`, `var_cmp`, `score_gte`, `entity_tag`, `distance_less`,
`health_below`, `is_grounded`, `switch_on`.

Actions: `add_score`, `collect_self`, `damage_player`, `heal_player`,
`launch_player`, `teleport_player`, `respawn_player`, `spawn_entity`,
`start_timer`, `open_door`, `close_door`, `toggle_switch`, `set_switch`,
`show_dialogue`, `win_game`, `lose_game`, `move_entity`, `patrol_entity`,
`set_var`, `add_var`, `play_sound`, `play_animation`, `emit_signal`.

Categories covered include movement (launch/teleport/patrol), collect (score +
collect_self), damage/heal, spawn, timer, door, switch, dialogue stub and
win/lose. Every action maps to real generated Godot code; there is no runtime
interpreter.

## 3. Compilation to plain GDScript

`ir::cards::has_card_stacks` triggers deterministic generation of
`scripts/card_stacks.gd` (autoload `CardStacks`) from the same IR. Each enabled
stack emits explicit `_setup_<id>`, `_run_<id>`, `_on_area_<id>` functions
with literal paths and values from IR; disabled stacks/cards emit nothing.
Generated lines carry `# CARD:<behaviorId>:<cardId>` markers, and
`mapping.json.cards` records every card's `behaviorId`, `cardId`, `cardType`,
`role`, `order`, `enabled`, `breakpoint`, target entity/node path and
`sourceLine` in `card_stacks.gd`. Legacy `collectible.gd`/`goal_trigger.gd`
are not attached to nodes whose behavior uses a card stack; the card script
adds the matching `collectible`/`goal`/`checkpoint` groups for compatibility
with the HUD and existing playthrough driver.

Runtime helper errors use `push_error("TRIADIA_CARD_ERROR:<behavior>:<card>:<reason>")`.
`app-shell/src/play.rs` maps those lines (and `card_stacks.gd:<line>` source
references via `mapping.json.cards`) to `behaviorId`, `cardId`, `cardType` and
target entity in fa/en mapped Play log lines. The Play panel offers **Show card
in editor**, which opens the Behaviors panel and highlights that exact card row.

## 4. Starter recipes (10) and shareable JSON

`GET /api/cards/library` returns the library plus 10 one-click recipes:
`collect_coin`, `goal_win`, `jump_pad`, `damage_hazard`, `heal_zone`,
`patrol_enemy`, `timer_door`, `switch_toggle`, `dialogue_intro`, `lose_trap`.
`Command::InsertCardRecipe { recipeId, targetNodeId, seed }` builds a
deterministic stack via `ir::cards::build_recipe_behavior` (stable UUIDs from
recipe+target+seed) through the Command Bus with preview, Diff and Undo.

The Behaviors panel can export any stack as `triadia-card-recipe-v1` JSON and
import it back as a new stack (fresh ids, target validated by the bus). The
slice collectibles and goal can be rebuilt purely with `on_area_enter` +
`collect_self` / `win_game` cards; `scripts/godot-playthrough.gd` then drives
the real headless Godot game to collect a star and win (evidence: stage 15).

## 5. Validation and loop guards

`validate_cards` (called from `validate_project`) reports specific fa/en
issues per card id: `CARD_UNKNOWN_TYPE`, `CARD_ID`, `CARD_ORDER`,
`CARD_MISSING_TRIGGER`, `CARD_NO_ACTION`, `CARD_PARAM_MISSING`,
`CARD_PARAM_TYPE`, `CARD_PARAM_RANGE`, `CARD_ENTITY_MISSING`,
`CARD_ASSET_MISSING`, `CARD_STACK_TOO_LONG` (>32 cards), `CARD_COOLDOWN_RANGE`,
`CARD_LOOP_RISK` (self-spawn, every-frame spawn, sub-0.1 s timer spawn) and
warnings `CARD_PER_FRAME_WARNING` and `CARD_COUNT_BUDGET` (>200 project cards).
Disabled stacks are bypassed and disabled cards are ignored; invalid stacks are
rejected atomically by the Command Bus (422 with fa/en messages). The TUI also
exposes `POST /api/projects/:id/cards/validate` for draft validation.

## 6. Commands and agent tools

Commands (Command Bus with exact inverses): `insertCardRecipe`, `addCard`,
`removeCard`, `removeCardFromStack`, `updateCard`, `reorderCards`,
`setCardEnabled`, `setCardBreakpoint`, `setBehaviorRuntime`; full-stack
`addBehaviorCard`/`setBehaviorCard` work too. Agent actors need confirmation
for composing/updating/deleting card stacks and recipes (`CONFIRMATION_REQUIRED`
fa/en); card deletion commands are confirmation-worthy for everyone. Preview
Diff lists card stack changes in fa/en.

Agent tools (catalogued with fa/en names, cost, confirmation class):
`cards_list_library` (2, none), `cards_validate_stack` (4, none),
`cards_insert_recipe` (12, Broad), `cards_compose_stack` (16, Broad),
`cards_remove_stack` (6, Delete).

## 7. UI

The Behaviors rail panel (`ui/src/components/BehaviorsPanel.svelte`, fa RTL /
en LTR) has: starter recipe grid + target picker, stack list with drag-and-drop
reorder (plus up/down buttons), duplicate, delete with confirmation, per-card
enable/disable, breakpoint toggle, schema-driven typed parameter editors,
add condition/action card pickers, stack runtime form (enabled/once/cooldown/
priority), JSON export/import, validation/toast messages, Play-log highlight
and the legacy simple-card section for existing projects.

## 8. Evidence (stage 15)

See `docs/evidence/stage-15/README.md`: real UI fa/en screenshots, slice
collectibles+goal rebuilt purely with cards, headless Godot playthrough
(`TRIADIA_PLAYTEST_SCORE:1`, `TRIADIA_PLAYTEST_GOAL: won=true`,
`TRIADIA_PLAYTEST_WIN`, card action/breakpoint logs), real Play screenshot,
agent preview/confirmation/audit/undo, and UI highlight from a real mapped
`TRIADIA_CARD_ERROR` Play log line.
