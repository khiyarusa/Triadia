# COMBAT.md — health, weapons, damage pipeline and hit feedback

Stage 19. Product name tentative **Triadia** (no suffix, unconfirmed).

## 1. Combat IR (`Project.combat`)

`CombatConfig` is skip-default so legacy projects (and the golden slice) emit
no combat files or variables:

- `health: HealthConfig` — `maxHp` (1–100000), `armor` starting armor pool
  (0–100000, absorbs 1:1 before health), `regenPerSec` (0–1000),
  `regenDelaySecs` (0–3600), `respawnSecs` (0–60), `respawnFullHealth`,
  `invulnerabilitySecs` (0–10).
- `damageTypes: Vec<DamageTypeDef>` — default `physical`, `fire`, `ice`,
  `energy` with bilingual names and hex colours; unique ids, fa/en names
  required.
- `resistances: Vec<ResistanceDef>` — `targetTag` (`*` matches all), `damageType`
  and `multiplier` 0–10 (0 immune, >1 weak). Multipliers multiply.
- `weapons: Vec<WeaponDef>` — presets + custom weapons (see §2).
- `defaultWeaponId` — must exist in `weapons` when set.
- `feedback: FeedbackConfig` — hitstop stub, camera shake strength/seconds,
  hit-flash seconds, damage numbers, shake/flash enable toggles and
  `intensity` (`family` | `reduced` | `off`).
- `death: DeathConfig` — `ragdollStub`, `deathAnimSecs` (0–10),
  `respawnEnabled`, and `lootDrops: Vec<LootDropDef>` (`targetTag`,
  `pickupKind`, `amount`, optional `weaponId`, `chance` 0–1).
- `pickups: Vec<PickupDef>` — attached to a valid scene entity:
  `kind` (`health` | `ammo` | `weapon`), `amount`, optional `weaponId`,
  `respawnSecs` 0–600.
- `friendlyFire` — default `false`.

All validation errors are bilingual `COMBAT_*` codes and reject the command
atomically. `starter_combat()` (one-click in the Combat panel / library API)
enables combat with the four tuned presets and default health/feedback.

## 2. Weapon catalogue and rules

| Preset | Kind | Type | Dmg | Crit | Fire rate | Range | Mag / reserve | Reload | Special |
|---|---|---|---|---|---|---|---|---|---|
| `pistol` | hitscan | physical | 16 | 15% ×1.75 | 3.0/s | 40 m | 12 / 48 | 1.1 s | spread 1.2°, recoil 2.2° |
| `rifle` | hitscan | physical | 9 | 10% ×1.6 | 8.0/s | 55 m | 30 / 120 | 1.8 s | spread 2.4°, recoil 1.4°, recovery 20°/s |
| `sword` | melee | physical | 28 | 20% ×2.0 | 1.4/s | 2.4 m | — (unlimited) | 0 s | 100° swing arc, LOS-checked |
| `bow` | bow (stub) | physical | 42 | 25% ×2.0 | 0.85/s | 60 m | 1 / 16 | 0.75 s | projectile 34 m/s, gravity 9.8, spread 0.4°, recoil 0.8° |

Custom weapons support `melee`, `hitscan`, `projectile` and `bow` kinds with
damage/crit/fire-rate/range/spread/recoil/recoil-recovery/ammo/reload/
projectile-speed/gravity/swing-arc and optional CC0 `modelAssetId` /
`soundAssetId` hooks (validated against installed project assets; sound hooks
emit `TRIADIA_COMBAT_SOUND` and play if a real stream is wired).

Firing rules:

- **Hitscan**: ray from player chest along player forward (with deterministic
  spread) up to weapon range. Physics mask is World (1) | Enemy (4); only when
  `friendlyFire` is true is Player (2) added, and the shooter RID is always
  excluded. World geometry blocks shots — no hits through walls.
- **Melee**: hits Enemy-layer entities inside `range` and `swingArcDeg/2`,
  with a World-layer line-of-sight raycast so walls block swings.
- **Projectile / bow**: spawns a real projectile (visual sphere) with velocity
  + gravity; each physics step raycasts the travelled segment against the same
  masks so walls block projectiles; hit enemies take the weapon damage; TTL 4 s.
- **Ammo / reload**: magazine decrements per shot; firing on an empty magazine
  or pressing reload (`Q` / gamepad X) starts `reloadSecs`, then moves rounds
  from reserve into the magazine. Melee has unlimited ammo.
- **Weapon swap**: `Tab` / gamepad Y cycles owned weapons; weapon pickups add
  and equip a weapon. Per-weapon ammo is kept in an inventory dictionary
  (`get_inventory()` hook for stage 24); current weapon/ammo/reserve are also
  mirrored into GameState variables.
- **Controls verified**: mouse left, F key, gamepad right shoulder, and touch
  Fire button / screen touch all fire; reload and weapon-next actions are
  asserted in the runtime self-test and exported Play.

## 3. Damage pipeline (data-driven)

Order of operations (identical in Rust `ir::combat::compute_damage` and
generated `combat_runtime.gd`):

1. **Base + crit** — `afterCrit = base * (crit ? critMultiplier : 1)`.
   Crit roll is deterministic from project id + weapon/target + shot counter
   (`roll_chance`), exact chance validation 0–1.
2. **Card interception** — if an enabled card stack on the target starts with
   `on_damaged` (optional `damage_type` filter and `min_amount`), CardStacks
   `notify_damaged(path, payload)` runs its actions before damage lands. The
   action `mitigate_damage { amount, percent }` reduces the pending payload;
   resulting mitigation is printed as `TRIADIA_COMBAT_INTERCEPT`. Cards can
   also react (dialogue, score, variables, play sound, etc.).
3. **Resistance** — `afterResist = afterCrit * product(resistances matching
   target tags and damage type)`.
4. **Armor pool** — enemy armor (per `EnemyAgent.armor`) and player armor
   (`player_armor`) absorb 1:1: `armorAbsorbed = min(afterResist, armor)`,
   `healthDamage = max(afterResist - armorAbsorbed, 0)`.
5. **Health** — subtracted from `player_health` / enemy `max_health`; player
   health regenerates after `regenDelaySecs` at `regenPerSec`.

GameState variables (auto-generated when combat is active, user variables with
the same names win; HUD can bind them): `player_health`, `player_armor`,
`player_ammo`, `player_reserve`, `player_weapon`, `player_dead`.

- **Player death/respawn**: health `<= 0` prints `TRIADIA_COMBAT_DEATH`, stops
  player physics, and after `respawnSecs` restores health (`respawnFullHealth`
  or 50%), starting armor, respawns at the player spawn/checkpoint and grants
  `invulnerabilitySecs`. When `respawnEnabled` is false the generated menu
  hook (`MenuSystem.show_game_over()`) runs and no respawn happens.
- **Enemy death/loot**: enemy health `<= 0` disables its AI/physics, tilts the
  body over `deathAnimSecs` (`ragdollStub`; otherwise hides immediately),
  prints `TRIADIA_COMBAT_DEATH`, rolls `lootDrops` matching node tags
  (`TRIADIA_COMBAT_LOOT` + `loot_dropped` signal + applies the drop hook for
  stage 24 inventory).
- **Enemy attacks**: AI telegraphs attacks for `EnemyDifficulty.telegraphSecs`
  (`TRIADIA_AI_TELEGRAPH`) before resolving range/cooldown/accuracy/damage;
  damage type comes from `EnemyDifficulty.damageType`; hits route through
  `Combat.apply_damage_to_player(...)` so resistances, armor, cards and
  feedback all apply. Enemy health/armor fields are `EnemyAgent.maxHealth` /
  `armor`.

## 4. Hit feedback and accessibility

- **Feedback budget** scales with graphics preset: weak 50%, balanced 75%,
  ultra 100% (`FEEDBACK_SCALE`); `intensity` multiplies again (`family` 1.0,
  `reduced` 0.55, `off` 0.0 — off disables shake/flash/numbers and hitstop).
- **Camera shake + recoil**: camera `add_shake(strength, secs)` jitters camera
  position; `apply_recoil(pitchDeg, yawDeg, recoveryDeg)` kicks aim and
  recovers over time. Both are disabled when `shakeEnabled` is false.
- **Hit flash**: target mesh gets a family-friendly warm flash tint for
  `flashSecs` when `flashEnabled`; no gore, no blood particles (defaults are
  family-friendly; there is no gore mode in v1).
- **Damage numbers**: billboard `Label3D` numbers rise and fade (`crit`
  shows `!`); disabled by `damageNumbers`.
- **Tracers / projectiles**: hitscan draws a short tracer line; projectile/bow
  spawns a visible sphere.
- **Sound hooks**: every shot/hit emits `TRIADIA_COMBAT_SOUND` with weapon,
  event (`fire`/`hit`) and optional asset id; real audio hook plays when the
  asset id resolves to an installed audio asset.
- **Hitstop stub**: prints `TRIADIA_COMBAT_HITSTOP:ms=...:stub=true` and
  tracks the timer; freezing the whole tree is intentionally left as a
  documented stub so accessibility/consistency tests stay deterministic.

## 5. Pickups

Pickup entities are ordinary scene nodes referenced by IR `PickupDef.nodeId`.
When the player comes within 1.35 m:

- `health` — heals `amount` up to `maxHp`;
- `ammo` — adds `amount` to current weapon reserve (up to 2× starting reserve);
- `weapon` — grants and equips `weaponId` (inventory-lite hook).

The node hides; if `respawnSecs > 0` it reappears and prints
`TRIADIA_COMBAT_PICKUP_RESPAWN`. Markers: `TRIADIA_COMBAT_PICKUP:id=...:kind=...`.

## 6. Balance sheet

`GET /api/projects/:id/combat/balance` (also `ir::combat::balance_sheet`)
builds a DPS / time-to-kill table from the current combat + enemy data:

- Targets: `player` (`maxHp`, `armor`, tag `player`), `standard` (100 hp,
  no armor, tag `enemy`) and every `EnemyAgent` (its `maxHealth`, `armor`,
  node tags + `enemy`).
- `expectedCritMultiplier = 1 + critChance * (critMultiplier - 1)`.
- `expectedHitDamage = damage * expectedCritMultiplier * resistanceMultiplier`.
- `hitsToKill = ceil((targetHp + targetArmor) / expectedHitDamage)` (armor
  pool absorbs 1:1 before health).
- `burstDps = expectedHitDamage * fireRate`.
- `sustainedDps`: same as burst for melee/unlimited weapons; for magazine
  weapons `expectedHitDamage * capacity / (capacity / fireRate + reloadSecs)`.
- `ttkSecs = (hitsToKill - 1) / fireRate` (time between first and killing
  shot) — `∞` if hit damage is 0.

The Combat panel renders this table live (fa/en) and refreshes after edits.
The generated Godot `balance_row()` mirrors the same formula and is asserted
against the Rust table in tests.

## 7. Commands, API and agent tools

- Command `setCombatConfig { combat }` — full combat config replace with exact
  inverse, Diff fa/en summary, atomic bilingual validation; agent actors need
  Broad confirmation.
- API: `GET /api/combat/library` (weapon presets, kinds, damage types,
  health/feedback/death defaults, starter config, ranges, formula fa/en),
  `GET`/`POST /api/projects/:id/combat/balance` (read-only table + hash).
- Agent tools (fa/en names, cost, confirmation): `combat_equip_preset` (10,
  Broad), `combat_tune_weapon` (8, Broad), `combat_configure_health_feedback`
  (8, Broad), `combat_simulate_dps` (4, None/read-only).
- New rail panel **Combat / رزم** fa/en: enable starter, health/armor/respawn
  fields, damage types + resistances table, weapon presets/custom weapon
  editor, feedback/accessibility toggles, death/loot table, pickups by entity,
  live balance sheet table, controls hint. All changes go through the Command
  Bus with undo/redo.

## 8. Runtime evidence hooks

`combat_runtime.gd` supports:

- `--combat-test=1`: deterministic self-test (pipeline, balance row, all
  weapon kinds, reload, pickup proximity, mouse/keyboard/gamepad/touch input
  events, card interception, player death + respawn), prints
  `TRIADIA_COMBAT_TEST_*` markers, then quits.
- `--combat-demo=1`: auto-fires the current weapon for screenshots/frames.
- `--combat-bench=<seconds>`: auto-fires continuously cycling owned weapons,
  keeps targets alive, prints `TRIADIA_COMBAT_BENCH:preset=...:fps=...:
  avgFrameMs=...:frames=...:seconds=...:feedbackScale=...:weapons=...` and
  quits (used for the weak-preset fps capture).

## 9. Known gaps (honest v1 limits)

- Hitstop is a marker/timer stub; it does not freeze `Engine.time_scale`.
- Ragdoll is a tilt/settle stub, not physics-driven ragdoll; no gore/particle
  blood by design.
- Loot drops emit the hook/signal and immediately apply health/ammo/weapon
  effects; spawned ground loot entities + full inventory UI arrive in stage 24.
- Weapon `modelAssetId`/`soundAssetId` hooks are validated and recorded; the
  runtime attaches sound streams when present, but no first-person hand rig or
  weapon model attachment yet.
- Damage numbers are raw digits (locale-neutral) so they stay legible in
  motion; HUD/labels remain fully fa/en.
- Ammo reserve/magazine are mirrored for the current weapon only; full
  per-weapon inventory persistence is a stage 24 hook.
- Projectile collision is a per-step raycast against capsule/box colliders,
  not continuous swept-sphere physics.

## 10. Evidence (stage 19)

`docs/evidence/stage-19/README.md`: real UI Combat panel fa/en screenshots,
balance table fa/en, weapon/health/feedback edits + undo, agent confirmation/
audit/undo path, real Godot 4.8 headless combat self-test log against Rust
math, exported Linux combat arena frames fa/en (hit feedback, damage numbers,
death/ragdoll), balance sheet JSON, weak-preset combat bench fps log,
licence/pins/tests logs.
