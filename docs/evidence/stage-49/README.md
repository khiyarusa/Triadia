# Stage 49 evidence — automated playtest bots

Real-artifact evidence from moz1 (2026-12-30): running Svelte UI + app-shell
HTTP server + real Godot 4.8 Play (Xvfb OpenGL3 llvmpipe) + real Linux export.

## Logs

- `ui-flow.log` — Playwright UI flow project `proj-5f0d4738` fa RTL / en LTR:
  Playtest bots panel 2 presets/5 kinds, weak FPS chip; full suite preview
  Diff «تعداد اجراهای ربات از ۰ به ۴ …», Apply hash
  `7234face5d9a→630d524dfd45`, Undo restored exact hash; Run bots 4 results /
  marker map 2 circles / outcome goal_reached with fa summary «ربات goal_seek در
  5.4 ثانیه به هدف رسید…»; injected soft-lock outcome soft_lock with plain
  warning «ربات goal_seek نزدیک (0.6، 8.0) بیشتر از 3 ثانیه بدون پیشرفت…»;
  replay run printed «بازپخش اجرا شد.»; ultra report goal_reached + FPS chip
  (۳ FPS software GL); consoles errors 0.
- `bots-api.log` — GET presets 2/kinds 5/ciSuite 2; POST bots/run reports 4
  readOnly true hash unchanged deterministic=true across two runs; POST
  bots/replay sameOutcome=true sameEndHash=true readOnly=true; POST
  bots/run injectedSoftlock outcome=soft_lock softLock=true stuckPoints=1 with
  fa/en summary; catalogue includes `run_bots`.
- `bot-report-sample.json` — committed bot report sample: preset metadata,
  5 kinds, CI suite reports (fa/en summaries, markers with positions, replay
  files) and read-only limits note.
- `ci-bot-template-run.log` — CI-mode bot run on template games (slice +
  platformer) passed (`stage49_ci_template_bot_suite_green ... ok`).
- `bot-test.log` — real headless Godot `--bot-test=1` fa/en exit 0 driving
  real `Input.action_press` actions: READY runs=4 readOnly=true, four
  `TRIADIA_BOT_REPORT` lines (goal seek timeout with 4 cells, explore/wander/
  fuzzer soft-lock with fpsDips vs budget 16.6ms), and
  `TRIADIA_BOT_TEST:runs=4:expected=4:readOnly=true:projectUnchanged=true:
  ok=true`.
- `godot-play-fa.log`, `godot-play-en.log`, `performance.log` — real Godot
  Play write-movie `--bot-demo=1`: 26 frames 1280×720 10 FPS fa/en exit 0 zero
  script errors, `TRIADIA_BOT_DEMO` auto-inputs markers.
- `export-smoke.log` — real Linux export `build.x86_64` 76,688,272 bytes
  sha256 `4a7e025fd4a9…` unsigned; exported binary headless `--bot-test=1`
  fa/en exit 0 with READY/4×REPORT/TEST ok=true and locale markers.
- `tests.log` — `TRIADIA_GODOT_BIN=… TRIADIA_REQUIRE_GODOT=1 cargo test
  --workspace --all-targets -- --test-threads=1` green incl. IR
  `playtest_bots_tests` 6 (presets/determinism/read-only, injected soft-lock,
  replay end-state, save-load identity, CI template suite, seeded run-twice/
  replay proptest), Command Bus `stage49_tests` 2 (incl undo-all proptest),
  Codegen `stage49_tests` 2 (determinism/mapping, real headless Godot fa/en
  bot-test), app-shell `stage49_tests` 1 (HTTP report/preview/apply/undo/run/
  replay/injected soft-lock/agent catalogue).
- `ui-check.log`, `ui-test.log`, `ui-build.log`, `licence.log` — 0 type
  errors, 26/26 UI tests, build OK, 121 crates / 96 npm + pins OK (no new
  pin/dep).

## Screenshots (`screenshots/stage-49-*.png`, 14)

- `bots-empty-weak-fa.png`, `bots-empty-weak-en.png` — panel empty weak + FPS chip
- `bots-suite-preview-fa.png`, `bots-suite-preview-en.png` — full suite preview
- `bots-report-fa.png`, `bots-report-en.png` — 4-bot report + marker map
- `bots-softlock-fa.png`, `bots-softlock-en.png` — injected soft-lock detection
- `bots-report-ultra-fa.png`, `bots-report-ultra-en.png` — ultra report
- `bot-play-fa-1.png`, `bot-play-fa-2.png`, `bot-play-en-1.png`,
  `bot-play-en-2.png` — real Godot Play bot demo frames (auto inputs)

## Self-review notes

- All copy fa/en under `bot.*`; RTL grid collapses under 520 px; marker map
  and report cards fit the drawer; weak/ultra screenshots include FPS chip.
- Reports are plain-language with map markers and reproducible replay JSON;
  bots never modify the project (API hash unchanged, Godot markers readOnly).
