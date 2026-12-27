# Stage 19 evidence — combat, health, weapons

Real artifact: Rust `app-shell` at `127.0.0.1:43124` (data dir
`/tmp/opencode/triadia-s19`), slice-based combat arena project, Svelte UI in
headless Chromium (SwiftShader), pinned Godot 4.8-stable headless self-test and
two real exported Godot 4.8 Linux builds (`76,084,856` bytes balanced arena,
`76,088,184` bytes weak arena) captured under Xvfb via `--write-movie` PNG
frames and a windowed `--combat-bench` run.

## What shipped

- IR `Project.combat` (`CombatConfig`, skip-default): health/armor/regeneration/
  respawn rules, four default damage types + resistances (tag/type/multiplier),
  weapon catalogue (pistol, rifle, sword, bow presets + custom weapons with
  damage/crit/fire rate/range/spread/recoil/ammo/reload/projectile/swing arc and
  optional model/sound asset hooks), feedback/accessibility config, death/
  ragdoll stub/loot-drop table/respawn rules, pickups (health/ammo/weapon),
  friendly-fire flag. Bilingual `COMBAT_*` validation; `StarterCombat` one-click.
- Rust damage pipeline `compute_damage` (crit → card intercept → resistance →
  armor pool → health), resistance product, balance sheet
  (`balance_sheet`) with per-weapon × per-target expected hit, burst DPS,
  sustained DPS, hits-to-kill, TTK and bilingual formula; golden fixture
  `combat_slice.*`.
- Command `setCombatConfig` with exact inverse, atomic validation, fa/en Diff
  summary, Broad agent confirmation + audit; API `/api/combat/library`,
  `GET`/`POST /api/projects/:id/combat/balance`; agent tools
  `combat_equip_preset`, `combat_tune_weapon`,
  `combat_configure_health_feedback`, `combat_simulate_dps`.
- Codegen `Combat` autoload (`scripts/combat_runtime.gd`) emitted only when
  combat active: GameState variables `player_health`, `player_armor`,
  `player_ammo`, `player_reserve`, `player_weapon`, `player_dead`; enemy nodes
  are CharacterBody3D on Enemy layer 4 with max_health/armor/damage_type/
  telegraph props; hitscan raycast (layer-correct, walls block), melee swing
  with LOS, projectile/bow moving visuals with per-step segment raycasts;
  ammo/reload/weapon swap; deterministic crit rolls; feedback (preset-scaled
  50/75/100%, accessibility intensity + shake/flash/numbers toggles, camera
  recoil + shake, hit flash material, damage-number Label3D, tracers, sound
  hooks, hitstop stub); death ragdoll tilt/disable, loot table hook/signal,
  player death/respawn; pickups; inventory-lite hook `get_inventory()`; input
  controls mouse/keyboard/gamepad/touch.
- Cards/sentences: `on_damaged` trigger + `mitigate_damage` action compiled
  into CardStacks `notify_damaged` dispatch; sentence template
  `damage_shield`; existing `damage_player`/`heal_player` cards route through
  Combat when active; enemy AI attacks now telegraph (`telegraph_secs`,
  `TRIADIA_AI_TELEGRAPH`) and apply typed damage through Combat.
- Combat rail panel fa/en (`CombatPanel.svelte`): enable starter, health/armor/
  respawn, damage types + resistances, weapon presets/custom weapon editor,
  feedback/accessibility, death/loot table, pickups by entity, live balance
  sheet cards, controls hint. Three.js preview/camera now gains recoil/shake
  methods used in Play/export.
- Docs `docs/COMBAT.md`, `docs/COMMANDS.md`, `docs/CODEGEN.md`,
  `docs/14-agent-tool-catalogue.md`.

## Real artifact results

- UI flow (`ui-flow.log`): combat library 4 presets (pistol/rifle/sword/bow),
  4 kinds, 3 pickup kinds, 3 feedback intensities; arena project created via
  Command Bus with enemy + 3 pickup nodes + 4 HUD widgets + shield card stack
  and baked navmesh; panel fa/en captured; health maxHp 100→120 committed and
  topbar Undo restored exact hash; weapon pistol damage 16→20 committed and
  Undo exact; feedback shakeEnabled true→false committed and Undo exact;
  resistance/loot/pickup rows added and each Undo exact; balance sheet 15 rows
  showing e.g. pistol vs standard `17.8 hit / 53.4 burst / 41.9 sustained /
  6 hits / 1.67 s TTK` (fa/en screenshots); console errors 0.
- Agent path (`agent-path.log`): `combat_tune_weapon` (8),
  `combat_equip_preset` (10), `combat_configure_health_feedback` (8) each
  returned 409 `CONFIRMATION_REQUIRED` bilingual with unchanged hash
  unconfirmed; confirmed ran audit actor=agent + tool + token cost + expected
  IR change (pistol damage 22, default weapon rifle, maxHp 140 + shake false);
  Undo exact for every step; `combat_simulate_dps` read-only hash unchanged
  rows=15 targets player/standard/enemy-1 (pistol standard 17.8/6/1.667,
  armored enemy 8.9/8 hits); invalid config rejected 422 bilingual hash
  unchanged; audit lists all 3 mutating tools.
- Real Godot headless self-test (`combat-headless-test.log`,
  `godot-runtime.log`): exit 0 scriptErrors=false; markers:
  `TRIADIA_COMBAT_TEST_PIPELINE:afterCrit=20.00:afterResist=10.00:
  armorAbsorbed=5.00:healthDamage=5.00` (matches Rust `compute_damage`),
  `TRIADIA_COMBAT_BALANCE:weapon=pistol:target=standard:expectedHit=17.8000:
  burst=53.4000:sustained=41.8824:hits=6:ttk=1.6667` (matches Rust balance
  sheet), all 5 weapon kinds fired and hit/marker
  (`TRIADIA_COMBAT_SHOT`, `MELEE:hits=1`, `PROJECTILE_HIT` for bow + plasma),
  ammo 12→0 and reload back to `ammo=12:reserve=8`, pickup health collected,
  mouse/keyboard/gamepad/touch input markers, on_damaged card interception
  `mitigated=21.500:remaining=153.500`, player death + respawn
  `health=100.00:armor=25.00`, `TRIADIA_COMBAT_TEST_DONE`.
- Exported Linux arena captures (`export-arena.log`, `combat-arena-*.log`,
  `combat-arena-*.png`): balanced export `76,084,856` bytes; fa 18 frames / en
  12 frames exit 0 errors=false; frames show arena/HUD health/armor/ammo/
  weapon widgets, approach, hit flash + damage number `8`/tracer, hit feedback
  with camera shake/recoil markers, enemy death (`TRIADIA_COMBAT_DEATH:
  target=Arena_enemy_enemy1:ragdollStub=true:animSecs=0.40`) and loot hook
  (`TRIADIA_COMBAT_LOOT:drop=loot-health:kind=health:amount=10.0`), late
  frames after enemy disabled.
- Weak-preset combat scene (`export-weak.log`, `weak-bench-weak.log`,
  `combat-weak-fa.log`, `combat-arena-weak-*.png`): weak export `76,088,184`
  bytes with 3 armored enemies + pickups + HUD + shield stack; real windowed
  Godot 4.8 under Xvfb (SwiftShader software GL, weak host) measured
  `TRIADIA_COMBAT_BENCH:preset=weak:fps=9.5:avgFrameMs=105.77:frames=38:
  seconds=4.02:feedbackScale=0.50:weapons=5` while auto-firing/cycling all 5
  weapons with hit feedback; weak export capture frames fa exit 0 errors=false.
- Balance sheet (`balance-sheet.json`): 15 rows (5 weapons × player, standard,
  enemy-1), targets include player hp 100 armor 25 tags player, standard 100 hp
  tags enemy, enemy-1 hp 60 armor 5 tags enemy/armored; formula fa/en recorded;
  armored enemy physical resistance 0.5 reflected (pistol 8.9 expected hit,
  8 hits). Matches Rust `balance_sheet` golden fixture.
- Timings (`performance.log`, weak host): combat library 1.5 ms; balance sheet
  9.2 ms; codegen 79 ms; balanced export 9.1 s; weak export 6.8 s; exported
  capture 5.0–10.1 s per run; weak 4 s bench wall 5.5 s; AI reachability arena
  94.7 ms.
- Tests/policy: `tests.log` (workspace green `TRIADIA_REQUIRE_GODOT=1`: IR
  combat 6 incl. starter/balance/pipeline/bilingual validation/golden/
  proptest; Command Bus stage19 5 incl. exact inverses/atomic rejects/agent
  confirm audit cancel undo/on_damaged stack/random ops proptest; codegen
  stage19 4 incl. deterministic outputs, GameState/cards/props, headless Godot
  self-test matching Rust math, weak bench + accessibility off; app-shell
  stage19 HTTP library/balance/commands/agent/audit/codegen; all prior suites;
  existing golden slice + AI golden fixtures updated for combat-ready camera/
  enemy fields), `ui-check.log` 0 errors, `ui-test.log` 22/22, `ui-build.log`
  OK, `licence.log` 120 crates + 96 npm policy OK, `pins.log` verified.
- Screenshots fa/en (copies in `screenshots/stage-19-*.png`):
  `combat-panel-fa/en`, `combat-weapon-fa`, `combat-feedback-fa`,
  `combat-pickups-fa`, `combat-balance-fa/en`, `combat-mobile-note-fa`,
  `combat-arena-approach/hit/feedback/death/late-fa`,
  `combat-arena-hit/feedback/death-en`, `combat-arena-weak-fa`,
  `combat-arena-weak-hit-fa`.

## Known gaps

- Hitstop is a marker/timer stub; it does not freeze `Engine.time_scale`.
- Ragdoll is a tilt/settle stub, not physics ragdoll; no gore/blood by design.
- Loot drops emit hook/signal and immediately apply the health/ammo/weapon
  effect; spawned ground loot + full inventory UI are stage 24.
- Weapon model/sound asset IDs are validated and recorded; sound streams play
  when assets exist, but no first-person hand rig/weapon model attachment yet.
- Projectile collision is a per-step raycast, not continuous swept-sphere
  physics; friendly fire toggle currently gates Player-layer inclusion (no
  allied NPC layer yet).
- Ammo magazine/reserve mirror current weapon only in GameState; full
  per-weapon inventory persistence is a stage 24 hook.
- Damage numbers use raw digits (locale-neutral) for motion legibility; all
  UI/labels/HUD/validation remain fa/en.
