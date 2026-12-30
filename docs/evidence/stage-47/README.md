# Stage 47 evidence — profiles, saves and achievements (offline)

Real-artifact evidence from moz1 (2026-12-30): running Svelte UI + app-shell
HTTP server + real Godot 4.8 Play (Xvfb OpenGL3 llvmpipe) + real Linux export.

## Logs

- `ui-flow.log` — Playwright UI flow project `proj-e3212b9d` fa RTL / en LTR:
  Profiles & saves panel 2 presets, telemetry=false, 3 save slot cards;
  starter preset preview fa/en Diff + toast; slot/achievement/weak/ultra
  sections; Apply hash `e597181986bb→68342a910a73`, Undo restored exact hash;
  test unlock toast fa/en with weak FPS chip (۸ FPS); UI profile export 877
  bytes format triadia-profile-v1 telemetry=false and UI import message; family
  two-profile preset ultra 2 profiles / 5 slots; 0 console errors.
- `profiles-api.log` — GET report presets 2/saveVersion 2/saveFormat
  triadia-save-v2/telemetry false/slots 3; agent `add_achievement` unconfirmed
  409 tool/cost12 preview then confirmed audit actor=agent; agent `test_unlock`
  unconfirmed 409 tool/cost8 preview toast then confirmed toast fa/en
  oncePerProfile=true; HTTP export 877 bytes triadia-profile-v1 telemetry false
  with achievement ids, HTTP import ok profile player; catalogue has both tools.
- `corruption-recovery.log` — real headless Godot `--profile-test=1` fa/en:
  `TRIADIA_SAVE` twice (atomic + backupRotation 2), `TRIADIA_LOAD … recovered=
  false`, corrupt primary then `TRIADIA_LOAD … recovered=true:backup=1`,
  `TRIADIA_ACHIEVEMENT_UNLOCK … once`, `TRIADIA_PROFILE_TEST:save=true:backup=
  true:recovery=true:once=true:toast=true:slots=true:export=true:profiles=true:
  ok=true` both languages.
- `godot-play-fa.log`, `godot-play-en.log`, `performance.log` — real Godot
  Play write-movie `--profile-demo=1`: 22 frames 1280×720 10 FPS fa/en exit 0
  zero script errors, `TRIADIA_ACHIEVEMENT_TOAST` in both (fa/en toast UI).
- `export-smoke.log` — real Linux export `build.x86_64` 76,035,848 bytes
  sha256 `ace78d9673c6…` unsigned; exported binary headless
  `--profile-test=1` fa/en exit 0 with READY/LOAD recovered/ACHIEVEMENT/
  PROFILE_TEST `ok=true` and locale markers.
- `tests.log` — `TRIADIA_GODOT_BIN=… TRIADIA_REQUIRE_GODOT=1 cargo test
  --workspace --all-targets -- --test-threads=1` green incl. IR
  `profiles_saves_tests` 7 (presets/privacy, validation, migration/checksum/
  recovery, unlock-once/export identity, save fuzz, achievement trigger fuzz,
  export/import proptest), Command Bus `stage47_tests` 2 (preview/Diff/Undo/
  Redo/invalid, undo-all proptest), Codegen `stage47_tests` 2 (determinism/
  script/mapping, real headless Godot fa/en selftest with recovery markers),
  app-shell `stage47_tests` 1 (HTTP report/preview/422/apply/undo/export/
  import/test-unlock/agent gates).
- `ui-check.log` (0 errors, 174 warnings), `ui-test.log` 26/26, `ui-build.log`
  OK, `licence.log` 121 crates / 96 npm + pins OK (no new pin/dep; no assets
  downloaded, no telemetry).

## Screenshots (`screenshots/stage-47-*.png`, 16)

- `profile-empty-fa.png`, `profile-empty-en.png` — empty panel fa/en
- `profile-starter-fa.png`, `profile-starter-en.png` — starter profile + preview + toast
- `profile-slots-fa.png`, `profile-slots-en.png` — save slots with thumbnails/schema/backups
- `profile-achievements-fa.png`, `profile-achievements-en.png` — achievement editor
- `profile-toast-weak-fa.png`, `profile-toast-weak-en.png` — test unlock toast weak preset + FPS chip
- `profile-family-ultra-fa.png`, `profile-family-ultra-en.png` — two profiles/five slots ultra
- `profile-play-fa-1.png`, `profile-play-fa-2.png`, `profile-play-en-1.png`,
  `profile-play-en-2.png` — real Godot Play frames with achievement toast

## Self-review notes

- All copy fa/en in i18n under `profile.*`; RTL grid collapses under 520 px,
  slots grid to two columns; no overflow.
- Privacy note visible in panel and report/export both say telemetry false; no
  account/network paths exist.
