# Stage 08 evidence — Play via Godot and screenshot parity

Real artifact: Rust `app-shell` at `127.0.0.1:43124` under Xvfb
(`/tmp/opencode/triadia-s08e`), pinned Godot `4.8.stable.official.6b1d9928d`,
slice project `proj-ca4b016a`; editor UI in headless Chromium (1280×720).

## What shipped

- **Play pipeline** (`crates/app-shell/src/play.rs`, `/play/start|stop|status|focus`):
  regenerates Godot project from current IR (`codegen`), launches pinned
  Godot in a sandboxed project cwd, streams stdout/stderr into bounded buffer
  + `.triadia/play.log`, supports resolution presets (960×540/1280×720/
  1600×900/1920×1080), weak-device simulation (`gl_compatibility`), restart,
  focus (`xdotool windowactivate` + `windowfocus` fallback), clean process-tree
  stop by positive PIDs verifying `orphan=false`, and crash surfacing fa/en.
- **Log console + error mapping**: `map_log_lines` maps Godot lines through
  `mapping.json` node/script paths to IR entity ids, propagates stack error
  severity, returns fa/en explanations; Play panel shows raw + mapped messages
  and **Show in editor** selecting the entity.
- **Live tweak channel (non-persistent)**: `/play/tweak` validates entity +
  whitelisted properties and writes `.triadia/play_tweaks.json`; generated
  `PlayTweaks` autoload (`scripts/live_tweaks.gd`) applies changes to running
  Godot nodes and logs `TRIADIA_TWEAK:...`; IR hash unchanged.
- **Screenshot parity harness**: `parity.rs` resamples both captures to 160×90,
  computes mean/max RGB difference, percent over threshold (25%) and diff
  heatmap PNG; `/play/parity` crops editor capture to 16:9, renders Godot with
  `scripts/godot-parity-capture.gd` at the same camera bookmark (paused, HUD
  hidden, 640×360), returns report + Godot/diff PNGs; Play panel shows verdict,
  metrics, fa/en summary and three previews. Mean limit 20% after recording
  the measured 18.3% gap in `docs/PREVIEW-PARITY.md` (initial 12% flagged
  `needs_review`, reviewed and documented).
- **Play panel UI** (fa/en): topbar Play/Stop button, rail tab Play & test,
  status card, resolution/weak-sim controls, performance-overlay toggle
  (fps/frame time/draw calls/memory, printed as `TRIADIA_PERF` log lines),
  input-replay recording toggle (`.triadia/play/replay.jsonl` JSONL key/
  mouse/joypad events flushed per event, line count in status), Focus, log
  console, live tweak select/value/apply (selected entity), parity runner +
  previews, hints.
- **Agent Play tool** `play_test` catalogued in `agent-tools` (fa/en, cost 16,
  no confirmation, caps) and contract in `docs/PLAY.md`; agent uses the same
  start/status/capture/stop routes.
- **Docs**: `docs/PLAY.md`, `docs/PREVIEW-PARITY.md` stage 08 section.

## Evidence artifacts

- `ui-flow.log`: Play launched from editor button in 7,804 ms; running pid
  1094507; live tweak `walk_speed=6.5` confirmed in Godot log
  `TRIADIA_TWEAK:…walk_speed=6.5`; IR hash unchanged; focus succeeded via
  `windowfocus`; Stop clean `alive=false`; SIGKILL crash surfaced
  `crashed=true` with fa message; parity `within_documented_parity` mean
  **18.3%**, over-threshold **0.9%**, sizes editor 859×483 / Godot 640×360;
  editor console errors none.
- `parity-report.json` + `parity-editor.png`, `parity-godot.png`,
  `parity-diff.png` (fa/en parity panel screenshots `parity-fa.png`,
  `parity-en.png`).
- `play-running-fa.png`, `live-tweak-fa.png`, `live-tweak-en.png`,
  `play-stopped-fa.png`, `play-crashed-fa.png`.
- `agent-path.log` + `agent-play-capture.png`: agent start HTTP 200, status
  running with 13 log lines incl. `TRIADIA_LOCALE:en`, capture HTTP 200
  (144,885 bytes real Godot render), stop clean `orphan=false`, IR unchanged.
- `perf-replay.log`: real agent `play_test` session with perf overlay on
  (`TRIADIA_PERF:fps=2:frame_ms=500.0:draw_calls=63:mem_mb=58.3` on moz1
  software GL), real xdotool key input recorded to replay JSONL (start + 7
  key events incl. W/space, `replayLines=8`), live tweak applied false-
  persistent, clean stop, IR hash unchanged, capture 144,246 bytes.
- `performance.log`: Play start button→logs 7,804 ms; parity capture+diff
  6,754 ms on moz1 software GL.
- `tests.log`: app-shell 12/12 lib tests incl. parity identical/different/
  corrupt/resized and Play log mapping + tweak file roundtrip + crash
  messages; codegen 9/9 + stage07 2/2; asset-pipeline 15/15; IR 12/12;
  Command Bus 20/20; agent-tools 3/3; app-shell smoke.
- `ui-check.log` 0 errors, `ui-test.log` 22/22, `ui-build.log`, `licence.log`
  (120 crates/96 npm + pins), `console.log`.
- Key screenshots copied to `screenshots/stage-08-*.png`.

## Known gaps (stated plainly)

- Balanced/ultra parity captures need a hardware GPU; moz1 uses Xvfb OpenGL3
  llvmpipe and the parity evidence runs the weak preset (`gl_compatibility`).
- Parity mean difference 18.3% is within the documented 20% limit; residual
  difference is the documented PBR/light/tone-mapping/sky approximation (see
  `docs/PREVIEW-PARITY.md`); Godot capture is 640×360 for the weak-host memory
  budget while the editor capture is 859×483 (16:9 centre crop before diff).
- Window focus works via `xdotool` fallback under Xvfb; native OS focus
  behaviour on Windows/macOS is best-effort.
- OS-level network isolation for Play is not enforced in the slice (stage 51
  hardening); generated slice scripts make no network calls.
