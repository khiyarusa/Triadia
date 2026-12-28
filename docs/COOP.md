# Local co-op (stage 29)

Stage 29 adds same-device two-player co-op on top of the single IR: player
slots and device assignment, shared-leash or split-screen camera, per-player
HUD/respawn/audio listener policy, revive/shared-inventory/friendly-fire/score
rules, co-op save slots, drop-in/drop-out rules, colourblind-safe markers,
independent shake toggles, weak-preset guidance and third-person/platformer
co-op templates. **Online networking is explicitly out of scope for this
stage** and rejected by validation (`COOP_ONLINE_OUT_OF_SCOPE`).

## Data model (`Project.coop`, skip-default)

- `CoopConfig { templateId, templateVersion, variant, maxPlayers, mode,
  slots[], camera, hud, rules, input, audio, coopSaveChannel,
  onlineMultiplayer }`; canonical JSON omits the field while default.
- `PlayerSlot { id, playerIndex, nameFa, nameEn, nodeId, spawnNodeId, input,
  enabled, joinedDefault, color, markerShape, shakeEnabled,
  respawnDelaySecs, lives, cameraWeight, hudVisible }`.
- `PlayerInputBinding { device, gamepadId 0–3, gamepadEnabled, touchSide,
  deadzone 0–0.9, keyboardBindings[action] }`; devices: `keyboard`,
  `gamepad`, `touch_left`, `touch_right`; actions: `move_forward`,
  `move_back`, `move_left`, `move_right`, `jump`, `run`.
- `CoopCamera { mode shared_leash|split_follow|fixed, splitOrientation
  horizontal|vertical|dynamic, sharedLeashRadius 2–40 m,
  sharedMinDistance 0–leash, smoothing 0.5–30, splitGap 0–0.2,
  zoomWithSeparation }`.
- `CoopHud { perPlayer, p1Anchor/p2Anchor distinct in
  top_left/top_right/bottom_left/bottom_right, scoreMode shared|individual|
  competitive, colorblindMarkers, independentShake, showPlayerNumberText }`.
- `CoopRules { revive, reviveMode instant|teammate|timer, reviveSeconds
  0.5–30, reviveHealth 1–100, sharedInventory, friendlyFire, scoreMode,
  downedTimeoutSecs }`.
- `CoopInputConfig { pressToJoin, joinAction, p1Device, p2Device,
  disconnectBehavior drop_to_single|pause|keep_slot, pauseOwner host|any }`;
  `CoopAudioConfig { listenerPolicy shared_mix|focus_p1|focus_active,
  perPlayerIndicators }`.

## Devices, bindings and press-to-join

Defaults: P1 keyboard `W/S/A/D/Space/Shift`, P2 gamepad id 1 plus distinct
keyboard fallback `Up/Down/Left/Right/Enter/RShift`. Two enabled slots cannot
share the keyboard device, a gamepad id or a touch half
(`COOP_DEVICE_CONFLICT`); default keyboard bindings never overlap. Press-to-
join (`input.pressToJoin`) lets P2 join with the join action; runtime
`join_player` resets only that slot to fresh spawn state.

## Camera modes and leash framing

- **shared_leash**: one Camera3D frames the weighted midpoint of joined
  players. Separation widens camera distance between `base` and
  `base + leash×0.35` when `zoomWithSeparation` is on; the camera never drags
  players (pitfall avoided). Spawn separation beyond `sharedLeashRadius`
  raises `COOP_LEASH` (validated on the platformer template).
- **split_follow**: two SubViewportContainers with SubViewports sharing the
  scene `world_3d`, each with its own Camera3D following one player;
  `splitOrientation` horizontal = top/bottom, vertical = left/right,
  `dynamic` is a stored stub. Split-screen rendering costs roughly double;
  under weak preset validation raises `COOP_SPLIT_WEAK_WARNING` and the UI
  guidance recommends shared camera.
- **fixed**: shared framing helper without separation zoom.
- **Audio listener policy**: stored policy `shared_mix`, `focus_p1` or
  `focus_active`; Godot has one AudioListener3D, runtime maps the policy.

## Per-player HUD, accessibility and respawn

Separate HUD label per player at distinct anchors, showing player number text
plus a colourblind-safe marker shape (`circle` ● / `triangle` ▲) in the slot
colour; validation rejects duplicate colour or shape across slots
(`COOP_ACCESSIBILITY`). Independent shake toggles: triggering shake on a slot
with `shakeEnabled=false` does nothing and never shakes the other camera;
with `independentShake=false` any enabled shake applies to both. Respawn
delay and lives are per slot; revive applies configured `reviveHealth`.

## Rules and session model (`CoopSession` in Rust, CoopRuntime in Godot)

- **Friendly fire**: teammate damage returns 0 unless `friendlyFire=true`.
- **Revive**: `instant` revives on damage; `teammate` needs a living joined
  teammate within 2.8 m; `timer` ticks `reviveSeconds`.
- **Shared inventory**: `shared_inventory=true` adds items to one team bag;
  otherwise items stay in the player's inventory.
- **Score modes**: `shared` keeps one team score mirrored to joined players;
  `individual`/`competitive` add only to the scoring player.
- **Save** (`triadia-coop-save-v1`, channel `coopSaveChannel`): JSON with
  mode, scoreMode, teamScore, sharedItems, per-player joined/nodeId/score/
  health/lives/alive/downed/reviveProgress/inventory/position, and slot
  devices/pauseOwner. Corrupt JSON or wrong format/version is rejected
  bilingually in IR and GDScript.

## Drop-in/drop-out and edge cases

- Leaving mid-level removes only that player; remaining players' state hash
  is unchanged (`dropoutPreservesRemaining=true`), the leaving node/HUD hide,
  and split falls back to shared camera.
- Rejoining creates fresh slot state at its spawn without touching others.
- Device unplugged follows `disconnectBehavior`: `drop_to_single` leaves,
  `pause` requests pause, `keep_slot` blocks that slot's input.
- Pause ownership `host` (P1) denies P2 pause; `any` allows either.
- No online networking: `onlineMultiplayer=true` is a bilingual error.

## Validation codes (fa/en)

`COOP_TEMPLATE_VERSION`, `COOP_ONLINE_OUT_OF_SCOPE`, `COOP_CONFIG`,
`COOP_SLOT`, `COOP_ACTOR`, `COOP_SPAWN`, `COOP_INPUT`,
`COOP_DEVICE_CONFLICT`, `COOP_ACCESSIBILITY`, `COOP_CAMERA`, `COOP_LEASH`,
`COOP_HUD`, `COOP_RULES`, `COOP_AUDIO`, `COOP_SPLIT_WEAK_WARNING`,
`COOP_BUDGET`.

## Budgets and performance

Weak/balanced/ultra budgets: max 2 players, 2 slots, 2 split viewports, 2 HUD
markers, 1 audio listener, 0/1/2 lights per player; split frame cost
multiplier 2.0×/1.8×/1.6×; weak recommends shared camera. Over-budget
produces specific `COOP_BUDGET` warnings. Split vs shared fps/frame captures
are recorded in stage 29 evidence with the real Play overlay (software GL on
moz1 is stated honestly).

## Templates, API, agent and UI

- `coop-showcase-v1` recipes: `platformer` (shared leash 9 m, teammate
  revive, shared inventory) and `third_person` (split horizontal, follow
  camera, individual score, weak warning). Scene: 12-node arena with ground,
  three platforms, two spawns, two Character players, star, lights.
- Commands: `setCoopConfig`, `applyCoopTemplate`, `convertSceneToCoop`
  (clones existing player Character into P2, adds spawn, strips duplicate
  Behavior components), `updateCoopTemplate` and internal restore snapshots.
  Preview/Diff/Undo/audit on every mutation.
- Agent tools: `coop_apply_template` (16, Broad), `coop_convert_scene` (12,
  Broad), `coop_assign_devices` (8, Broad),
  `coop_configure_camera_rules` (8, Broad), `coop_validate` (4, read-only).
- API: `GET /api/coop/library`, `GET /api/projects/:id/coop`,
  `POST /api/projects/:id/coop/validate`,
  `POST /api/projects/:id/coop/save-roundtrip`.
- UI rail **دونفره / Co-op** (fa RTL, en LTR): template, guidance, slot cards
  (device/gamepad/colour/shape/lives/respawn/keys/node/spawn), camera/HUD,
  rules/edge cases, convert, validate + drop-out hash + save round-trip.

## Honest known gaps

- `splitOrientation: dynamic` is stored/validated as a stub; runtime uses
  horizontal layout when dynamic is selected.
- Audio listener policy is configured and mapped to runtime constants but not
  yet applied to a live AudioListener3D switch per mode.
- `pressToJoin` is stored/validated and implemented through runtime join
  methods, not yet bound to a physical join button prompt overlay.
- Split-screen rendering uses two shared-world SubViewports (2 scene draws);
  measured software-GL fps on moz1 is low and stated in evidence.
