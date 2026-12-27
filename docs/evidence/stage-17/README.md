# Stage 17 evidence — variables, HUD, menus, save/load, settings persistence

Real artifact: Rust `app-shell` at `127.0.0.1:43121` (data dir
`/tmp/opencode/triadia-s17`), slice project, Svelte UI in headless Chromium
(SwiftShader), pinned Godot 4.8-stable headless and a real exported Godot 4.8
Linux build (`75–76 MB` embedded PCK) captured under Xvfb via `--write-movie`
PNG frames.

## What shipped

- IR `StateUiConfig` (skip-default): variables (number/bool/text, global/
  entity, defaults, saveable, watched), HUD widgets (text/bar/counter/
  minimap_stub, variable binding, anchors/rects/colors/icons/max), menus
  (main/pause/settings/game_over/win, bilingual buttons/actions, main-on-start,
  resume countdown, theme colors) and save config (enabled/autosave/interval/
  slots/saveable entities/format version), with bilingual `VARIABLE_*`,
  `HUD_WIDGET_*`, `MENU_*`, `SAVE_*` validation.
- Commands addVariable/updateVariable/removeVariable (delete confirmation),
  setHudConfig, setMenus, setSaveConfig with exact inverses, agent Broad
  confirmation and Diff summaries; API `/api/state/library` +
  `/api/projects/:id/state/save-roundtrip`; agent tools
  state_create_variable, state_bind_hud_widget, state_build_menus,
  state_configure_save, state_test_save_roundtrip.
- Generated `GameState` autoload + `on_variable_changed` card trigger and
  card var read/write; `hud.gd` custom widgets bound to variables + set_score;
  `MenuSystem` Godot Control menus with theme, RTL fa, pause tree semantics,
  resume countdown, save/load buttons, win/game-over hooks; `SaveSystem`
  versioned sorted-JSON slots/autosave/entity state/migration/corrupt &
  newer-version fa/en errors; `settings_menu.gd` separate persisted settings
  (preset/dynamic/fullscreen/audio/language/keybinds applied to InputMap).
- New State & UI rail panel fa/en: variables CRUD, HUD builder with live
  16:9/9:16/4:3 preview, menu screen/button editor with default menus,
  save config; Inspector watch box for watched variables.
- Docs: `docs/STATE-UI.md`.

## Real artifact results

- UI flow (`ui-flow.log`): state setup preview/commit (3 variables, 4 HUD
  widgets, 5 menu screens, save config) scene nodes identical; State panel
  fa/en; HUD previews 16:9/9:16/4:3; HUD widget x edited -210→-245 + exact
  undo; menu main title edited to «ماجراجویی سکه» + exact undo; save slots
  3→4 + exact undo; inspector watch shows watched variables fa/en; console
  errors none.
- Agent path (`agent-path.log`): previews now show readable fa/en Diff for
  variables (۴ متغیر / 4 variable(s)), HUD (۵ ویجت / 5 widget(s)), menus
  (۵ صفحه / 5 screen(s)); unconfirmed agent tools each 409 bilingual hash
  unchanged, confirmed audit actor=agent with costs 8/10/12/8, undo exact for
  every step; `state_test_save_roundtrip` ok=true equal/corrupt/newer true;
  audit modal fa/en visible.
- Real Godot runtime (`save-test.log`, `godot-runtime.log`): generated project
  headless test exit 0 zero errors —
  `TRIADIA_SAVE_ROUNDTRIP:ok=true/true:exact=true:coins=7.0:name=Amin:bool=true:pos=(3.5, 1.25, -2.0)`,
  corrupt save returns `SAVE_CORRUPT` fa/en recoverable message, newer version
  `SAVE_TOO_NEW`, legacy v0 save migrates (`ok=true coins=4.0`),
  settings file exists with language+keybinds and survives `delete_all_saves`,
  HUD custom widgets=4, pause screen pauses tree (true) and close resumes
  (false); variable-change card action fired (`TRIADIA_CARD_ACTION`).
- Exported Linux build (`export-linux.log`, `export-*.log`,
  `state-menu-*.png`, `state-hud-*.png`): 76,000,784-byte real Godot 4.8
  export; all 8 captures (main/pause-save/win/hud × fa/en) exit 0 zero errors
  with `TRIADIA_MENU:<kind>:<locale>` markers; pause runs save+load demo
  `TRIADIA_SAVE:slot=1:ok=true` + `TRIADIA_MENU_DEMO_SAVE:ok=true`.
- Screenshots fa/en: `state-panel-fa/en`, `state-hud-preview-tall-fa`,
  `state-hud-preview-classic-fa`, `state-hud-edited-fa`, `state-menus-fa/en`,
  `state-save-fa`, `state-inspector-watch-fa/en`, `state-agent-audit-fa/en`,
  `state-menu-main-fa/en`, `state-menu-pause-fa/en`, `state-menu-win-fa/en`,
  `state-hud-fa/en`; copies in `screenshots/stage-17-*.png`.
- Timings (`performance.log`): state commands/codegen/headless runtime test
  and exported capture wall times on weak host; HUD/menu UI remains negligible
  (4 controls + 5 screens; runtime test full cycle well under a second aside
  from Godot startup).

## Known gaps

- Menus are generated from the explicit `StateUiConfig.menus` config; legacy
  projects without menus keep previous output and get menus via the one-click
  **Add default menus** action (documented; no silent change to existing
  projects).
- Minimap widget is an honest labeled stub per stage output; dialogue trees
  and variable-driven custom menu conditions arrive in later stages.
- Settings keybind persistence applies single-key physical keybindings via
  generated keycodes; multi-modifier combos are not in the stage 17 UI.
- Entity save captures transform/visibility (transient physics excluded by
  design); arbitrary per-entity component state persistence is not in v1.
