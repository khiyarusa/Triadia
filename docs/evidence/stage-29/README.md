# Stage 29 evidence — local co-op

All artefacts were produced from the running editor/server (`app-shell` +
`ui/dist`), real Godot 4.8-stable headless/Play/export runs on moz1, and real
Three.js preview captures.

## What was built

- **IR** `Project.coop` (skip-default `CoopConfig`): player slots (P1/P2 node,
  spawn, device keyboard/gamepad/touch halves, gamepad id, per-player keyboard
  bindings, colour, colourblind-safe marker shape, shake toggle, lives,
  respawn delay, camera weight), shared/split camera with leash/min distance/
  split orientation/zoom-with-separation, per-player HUD anchors/score mode,
  revive/shared-inventory/friendly-fire/score rules, disconnect/pause rules,
  audio listener policy, co-op save channel, online flag rejected.
- **Session/save**: `CoopSession` + `triadia-coop-save-v1` snapshot/load with
  corrupt/version rejection; drop-out removes only the leaving player
  (`playersSubsetHash` unchanged), rejoin fresh at spawn; friendly fire
  block; teammate/timer revive; shared/individual score; shared/individual
  inventory.
- **Validation** fa/en: `COOP_TEMPLATE_VERSION`, `COOP_ONLINE_OUT_OF_SCOPE`,
  `COOP_CONFIG`, `COOP_SLOT`, `COOP_ACTOR`, `COOP_SPAWN`, `COOP_INPUT`,
  `COOP_DEVICE_CONFLICT`, `COOP_ACCESSIBILITY`, `COOP_CAMERA`, `COOP_LEASH`,
  `COOP_HUD`, `COOP_RULES`, `COOP_AUDIO`, `COOP_SPLIT_WEAK_WARNING`,
  `COOP_BUDGET`.
- **Template** `coop-showcase-v1`: 11-node arena with ground, three platforms,
  two spawns, two Character players, star, sun/lamp; variants `platformer`
  (shared leash 9 m, teammate revive, shared inventory) and `third_person`
  (horizontal split, follow camera, individual score, weak warning).
- **Commands/agent/API**: `setCoopConfig`, `applyCoopTemplate`,
  `convertSceneToCoop` (clones player Character into P2 with spawn, strips
  duplicate Behavior components), `updateCoopTemplate` + internal restore
  snapshots, preview/Diff/Undo/audit; agent tools `coop_apply_template`
  (16 Broad), `coop_convert_scene` (12 Broad), `coop_assign_devices`
  (8 Broad), `coop_configure_camera_rules` (8 Broad), `coop_validate`
  (4 read-only); endpoints `GET /api/coop/library`,
  `GET /api/projects/:id/coop`, `POST /api/projects/:id/coop/validate`,
  `POST /api/projects/:id/coop/save-roundtrip`.
- **Generated runtime** `scripts/coop_runtime.gd` autoload `CoopRuntime`:
  per-player input (keyboard bindings + two gamepads by device id + touch
  hooks), shared-leash camera framing/zoom without dragging players,
  split-screen SubViewportContainers (2 cameras, shared world), per-player
  HUD labels with shape+colour markers, rules, drop-out/join/unplug/pause,
  save/load, `--coop-test=1` and `--coop-demo=1`; added to project.godot +
  mapping.json.
- **UI/CI/docs**: **دونفره / Co-op** rail panel fa/en RTL with template,
  guidance, slots/keys/devices, camera/HUD, rules/edge cases, convert,
  validate/save; `export_slice` + CI add coop-windows/android builds and
  windows-clean-run `--coop-test=1`; `docs/COOP.md` and stage 29 tool
  amendment in docs/14.

## Evidence files

- `ui-flow.log`, `console.log` — real UI weak slice: template `nodes 16→11`
  slots=2 keyboard/gamepad:1 shared_leash leash 9 HUD top_left/top_right
  markers circle/triangle rules teammate/3s/shared-inventory/friendly-fire
  off/shared score; UI Undo/Redo exact hashes; split mode shows weak guidance
  fa/en and Undo exact back to shared; P2 gamepadId 1→2, lives 3→4,
  independent shake toggle off→on; leash 9→10, orientation vertical, score
  individual synced hud+rules, P2 HUD anchor bottom_right; friendly fire
  on, shared inventory off, revive timer 4 s; UI convert slice scene
  characters=2 slots=2 spawns=2 mode=shared + Undo exact; validate report
  dropout preserved; save test format/channel/players/equal/corrupt rejected;
  console errors none.
- `coop-library.json`, `coop-validation.json` — real API responses (library
  modes/devices/camera/budgets/online=false; validation valid, dropout
  preservation, within weak budget, issues 0).
- `agent-path.log` + `coop-agent-audit-{fa,en}.png` — preview Diff fa/en
  «تنظیمات دونفره عوض می‌شن…» / `Co-op settings change (version 1, 2 player
  slot(s), mode shared, camera shared_leash)`; unconfirmed 409 bilingual hash
  unchanged; confirmed actor=agent tool=`coop_configure_camera_rules` cost=8
  leash 11 revive 3.5; Undo exact; `coop_validate` read-only valid/dropout/
  budget hash unchanged; unconfirmed/confirmed `coop_convert_scene` cost=12
  slots=2 chars=2 mode=split Undo exact; invalid mode 400 `COOP_CONVERT`
  fa/en hash unchanged; audit visible.
- `godot-selftest.log` / `godot-runtime.log` — real Godot 4.8 headless
  `--coop-test=1 --language fa --skip-menu=1` (shared platformer after UI
  edits): READY template `coop-showcase-v1` v1 weak variant=platformer
  mode=shared slots=2 devices=keyboard/gamepad p2Anchor=bottom_right locale=fa
  rtl=true; budget within; camera target 0,2,0 separation 6 distance 10.20
  leash 10 noPlayerDrag=true; two-gamepad test p1Device=0/p2Device=1
  p1X=1.00 p2X=-1.00 axesIndependent=true buttonsIndependent=true ok=true;
  keyboard overlap=0; rules friendlyFireOff=0.0 friendlyFireOn=100.0
  reviveByTeammate=true reviveTimer=true sharedInventory=true sharedScore=true
  individualScore=true ok=true; dropout preserved=true p1Unchanged=true
  hudHidden=true rejoinFresh=true ok=true; edge disconnect=drop_to_single
  unpluggedP2=left p2Pause=false p1Pause=true ok=true; save roundtrip=true
  corruptRejected=true ok=true; access markers circle/triangle
  p2ShakeDisabled=true ok=true; TEST_DONE.
- `godot-selftest-split.log` — real Godot headless `--coop-test=1` on the
  third-person template: split mode viewports=2 cameras=2 orientation=horizontal
  frameCost=2.0 ok=true; camera mode=split ok=true; dropout ok; TEST_DONE.
- `godot-play-{shared-fa,shared-en,split-fa,split-en}.log` +
  `coop-play-{shared-fa,shared-en,split-fa,split-en}.png` — real Xvfb Godot
  OpenGL3 `--write-movie` 72 frames 1280×720 15 fps `--coop-demo=1`: shared
  mode one camera framing both players, split mode two viewports top/bottom
  each following one player, per-player HUD fa RTL/en LTR with ●/▲ markers
  and player names, zero errors, exit 0.
- `coop-perf-{shared-weak,shared-balanced,split-weak,split-balanced}.log` +
  `performance.log` — real-time software llvmpipe 1280×720 45 frames with
  `--perf-overlay=1`: shared weak fps 12 / 83.3 ms / 25 draw calls; shared
  balanced fps 3 / 333.3 ms / 65 draw calls; split weak fps 6 / 166.7 ms /
  32 draw calls; split balanced fps 4 / 250.0 ms / 120 draw calls (moz1
  software floor, not a GPU claim; split costs more draw calls as warned).
- `export-smoke.log` — real Godot 4.8 Linux export 76,032,648 bytes exit 0 +
  exported binary headless `--coop-test=1`: READY + gamepads ok + dropout ok
  + save ok + TEST_DONE, exit 0 zero errors.
- Other perf: UI template apply 3,767 ms software browser; codegen 83 ms
  (shared) / 183 ms (split) 18 files; headless shared self-test 1,150 ms;
  weak Xvfb write-movie 72 frames shared 16.9/14.5 s fa/en, split 18.2/19.7 s
  fa/en; Linux export 23,389 ms / 76.03 MB.
- UI screenshots fa/en: `coop-panel-empty`, `coop-template`,
  `coop-split-warning`, `coop-slots`, `coop-camera`, `coop-rules`,
  `coop-convert`, `coop-validate`, `coop-agent-audit` and Play
  `coop-play-shared/split-fa/en` → `screenshots/stage-29-*.png`.
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green (99 suites ok, 0 failed): IR `coop_tests` 5/5
  incl. proptest dropout/save roundtrip, Command Bus `stage29_tests` 5/5
  incl. proptest undo/redo exact, Codegen `stage29_tests` 3/3 deterministic
  mapping + headless fa shared + headless en split, app-shell
  `stage29_tests` 1/1 HTTP library/template/validate/save/agent/convert/undo,
  UI 26/26 (4 files), all prior suites green.
- `ui-check.log` 0 errors (113 warnings), `ui-test.log` 26/26,
  `ui-build.log` exit 0, `licence.log` scan + pins OK, `console.log` editor
  errors none.

## Playtest notes

- Shared template: P1 keyboard WASD/Space/Shift, P2 gamepad id 1 + arrow
  fallback; shared camera midpoint/leash 9 m (UI edited to 10 m), no player
  dragging; markers P1 circle #4dd4c6, P2 triangle #ffb703.
- Split template: horizontal top/bottom viewports sharing world, each camera
  follows its player; weak preset warns split costs about 2× frames.
- Edge cases: P2 leaves mid-level -> P1 state hash unchanged, P2 node/HUD
  hidden, camera falls back to shared, rejoin fresh at spawn; P2 pause denied
  under host ownership; unplug follows drop_to_single/pause/keep_slot.

## Known gaps (honest)

- `splitOrientation: dynamic` is stored/validated as a stub; runtime uses
  horizontal layout when dynamic is selected.
- Audio listener policy is configured and mapped in runtime constants but not
  yet switched on a live AudioListener3D per mode.
- `pressToJoin` is stored/validated and exposed via runtime join methods, not
  yet tied to a physical join-button prompt overlay.
- Split-screen uses two shared-world SubViewports (double draw); moz1 has no
  GPU so fps numbers are software llvmpipe, not a hardware benchmark.
- No online networking by design; `onlineMultiplayer=true` is rejected.

Next: stage 30.
