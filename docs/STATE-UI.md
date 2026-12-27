# STATE-UI.md — variables, HUD, menus, save/load and settings persistence

Stage 17. Product name tentative **Triadia** (no suffix, unconfirmed).

## 1. Variables in IR

`Project.stateUi.variables: Vec<VariableDef>` (skip-default so legacy
canonical hashes stay identical): `id`, ASCII identifier `name`, `kind`
(`number` | `bool` | `text`), typed `default`, `scope` (`global` | `entity`),
`entityId` (validated entity for entity scope), `saveable`, `watched`.
Validation (`VARIABLE_*` fa/en) rejects duplicate/bad names, wrong default
types, bad scope and missing entities. Commands `addVariable`,
`updateVariable`, `removeVariable` (delete confirmation) have exact inverses.

Godot codegen emits `scripts/game_state.gd` (`GameState` autoload) whenever
variables, HUD widgets or card stacks exist: typed defaults, `get_variable`,
`get_number`, `set_variable` with type coercion + `variable_changed(name, old,
new)` signal, `add_variable`, `get_all`/`set_all`. Card stacks use GameState
for `var_cmp`, `set_var`, `add_var`, and the new trigger card
`on_variable_changed { variable, op, value }` subscribes to the signal. HUD
widgets update live on the same signal. The Inspector shows watched variables
(`state.watchTitle`).

## 2. HUD builder

`Project.stateUi.hud.widgets: Vec<HudWidget>`: kind (`text`, `bar`, `counter`,
`minimap_stub`), bound `variable`, fa/en labels, `anchor` (top/bottom ×
left/center/right), `x/y/width/height` in 1280×720 reference pixels, colour,
bar `max`, icon, visible. Validation `HUD_WIDGET_*` enforces unique ids, known
kind/anchor, positive in-range size, positive bar max, labels and binding to an
existing variable (minimap stub exempt). Command `setHudConfig` replaces the
config with exact inverse; UI edits go through it with Diff/Undo.

The editor State panel previews widgets at 16:9, 9:16 and 4:3 aspect ratios
using the same anchor math. Generated `hud.gd` adds `_build_custom_widgets`
(only when widgets exist) with anchored Godot Controls: text/counter labels,
ProgressBar for bars, an honest minimap stub panel (`hud.minimapStub`, fa/en),
updating on `GameState.variable_changed`.

## 3. Menus

`Project.stateUi.menus`: `screens: Vec<MenuScreenDef>` (kind `main` | `pause`
| `settings` | `game_over` | `win`, fa/en title, buttons with id, fa/en label,
action), `showMainOnStart`, `resumeCountdownSecs` (0–10), accent/background
colours. Actions: start_game, resume, restart, open_settings, close_settings,
save_slot_1..3, load_slot_1..3, go_main, quit. `default_menus()` provides the
standard five-screen set and is available one-click in the UI (`Add default
menus`) and via API; validation `MENU_*` enforces one screen per kind, bilingual
titles/buttons, actions and countdown range.

`scripts/menu_system.gd` (`MenuSystem` autoload, process_mode ALWAYS, layer 50
below SettingsMenu layer 60) renders themeable Godot Control screens with
Vazirmatn and RTL layout for fa, `--open-menu=<kind>` and `--start-game=1`
test/user arguments, and prints `TRIADIA_MENU:<kind>:<locale>`. Pause semantics:
Esc toggles the pause screen, `get_tree().paused = true` freezes gameplay and
timers while the menu keeps processing; resume sets paused=false and restores
mouse mode; optional resume countdown runs with a process-always timer.
Win detection polls HUD `has_won()`; card `_card_lose` calls
`MenuSystem.show_game_over()`. Save/load buttons call SaveSystem and show fa/en
result messages. Settings button opens the generated settings menu.

## 4. Save system

`Project.stateUi.save`: enabled, autosave, autosaveIntervalSecs (1–3600),
slots (1–8), saveableEntities (validated node ids; default characters/props/
collectibles), formatVersion (1–99). Validation `SAVE_*` fa/en.

`scripts/save_system.gd` (`SaveSystem` autoload) writes versioned JSON under
`user://saves/slot_<n>.json` (plus slot `auto`):
`{ format: "triadia-save-v1", version, slot, variables, entities, score }`.
Layout uses deterministic sorted-key JSON (`serialize_state`) so save→load
reproduces byte-identical state; entities are sorted by id and capture global
position, rotation, scale and visibility for saveable entities only (transient
physics velocities are excluded by design). Variables and HUD score restore
through GameState/HUD. `parse_save_text` handles: corrupt/truncated JSON
(`SAVE_CORRUPT` fa/en recovery message, never crashes), wrong game format
(`SAVE_BAD_FORMAT`), newer format version (`SAVE_TOO_NEW` fa/en), and legacy
v0-style saves without `format`/`version` migrate to v1 (`variables`/
`entities` defaults). Autosave ticks in `_process`. Helpers `get_save_text`,
`write_save_text`, `delete_slot`, `delete_all_saves`, `settings_path`.

## 5. Settings persistence (separate from saves)

`settings_menu.gd` loads/saves `user://triadia_settings.json` separately from
save slots: `{ version: 1, preset, dynamicResolution, fullscreen, master,
music, sfx, language, keybinds }`. Loaded values apply at boot before the HUD
reads locale (language), keybinds are applied to `InputMap` via generated
`KEYCODES`/`DEFAULT_KEYBINDS`, graphics preset/dynamic resolution/audio/
fullscreen restore, and `set_keybind(action, key)` updates + persists.
Settings language buttons rebuild the menu immediately. `delete_all_saves()`
never deletes the settings file (tested). Settings persistence uses the
existing SettingsMenu autoload; `open_settings()`/`close_settings()` are
public for MenuSystem.

## 6. Commands, API and agent tools

- Commands: `addVariable`, `updateVariable`, `removeVariable` (user delete
  confirmation), `setHudConfig`, `setMenus`, `setSaveConfig`; exact inverses,
  validation atomic, agent actors require Broad confirmation with bilingual
  Diff summaries (variables/HUD/menus/save).
- API: `GET /api/state/library` (kinds, anchors, menu actions, default menus,
  default save config), `POST /api/projects/:id/state/save-roundtrip`
  (IR-level save round-trip/corruption/newer-version check).
- Agent tools (catalogued fa/en, cost, confirmation): `state_create_variable`
  (8, Broad), `state_bind_hud_widget` (10, Broad), `state_build_menus`
  (12, Broad), `state_configure_save` (8, Broad),
  `state_test_save_roundtrip` (4, none).

## 7. UI

New **State & UI / وضعیت و رابط** rail tab (`StatePanel.svelte`, fa RTL/en
LTR): variable CRUD with kind/default/scope/entity/saveable/watch controls;
HUD widget builder with pickers, live multi-aspect preview; menu list editor
with default-menu button, bilingual titles/buttons, action picker, reorder and
remove; save config with autosave/slot/version and saveable entity checklist.
All edits go through the Command Bus with Undo; inspector shows watched
variables.

## 8. Evidence (stage 17)

`docs/evidence/stage-17/README.md`: real UI fa/en screenshots, real exported
Godot 4.8 Linux build captures of main/pause/save-load/win menus and HUD
fa/en, headless Godot runtime test (`save-test.log`: exact save→load,
corrupt/newer/legacy migration, settings separate, 4 HUD widgets, pause tree
true/resume false), exported build log, agent confirmation/audit/undo log and
tests.
