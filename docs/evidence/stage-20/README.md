# Stage 20 evidence — animation state machine and retargeting

All artefacts below were produced from the running editor/server (`app-shell`
with `ui/dist`), the real generated Godot 4.8 project, and the pinned Godot
4.8-stable binary on moz1. No mockups or design renders.

## What was built

- **IR**: `Project.anim` (`AnimConfig`) with clips, retarget profiles, state
  graphs (states, transitions, conditions, 1D/2D blend trees), IK/root-motion/
  additive flags. Canonical serialization omits default `anim` so legacy
  fixtures keep identical hashes.
- **Built-ins**: 7 procedural fallback clips (idle/walk/run/jump/attack/hit/
  death, footstep/hit/death events, trim/loop/root-motion/compression) and 2
  retarget profiles (`mixamo_to_godot` 18 bones, `godot_humanoid` 18 bones).
  Starter graph has 7 states and 20 transitions (speed/grounded/trigger/death
  paths).
- **Validation**: `ANIM_*` fa/en issues (missing clip/asset, bad ranges,
  bone-map and retarget errors, transition binding/targets, no idle, budget)
  and `OVER_BUDGET_ANIMATED` warning; unknown assets/clips are blocked (never a
  silent T-pose).
- **Command Bus**: `setAnimConfig` atomic, validation-gated, exact inverse,
  fa/en preview Diff; agent actors require Broad confirmation; audit records
  actor/tool/token cost. Undo restores exact prior hash.
- **API**: `GET /api/anim/library`, `GET /api/projects/:id/anim`,
  `POST /api/projects/:id/anim/retarget`.
- **Agent tools**: `anim_add_starter` (12), `anim_build_graph` (14),
  `anim_retarget` (6 read-only), `anim_validate` (4 read-only), catalogued in
  `docs/14-agent-tool-catalogue.md`.
- **Codegen**: generated `scripts/anim_runtime.gd` autoload `AnimRuntime` +
  `mapping.json.anim`; deterministic state-machine evaluator with
  `TRIADIA_ANIM_READY/STATE/BLEND/TREE/CLIP/EVENT/IK/RETARGET/TEST_*`
  markers, `--anim-demo` Play sequence, `--anim-test=1` headless self-test.
- **UI**: Animation / انیمیشن rail panel (`AnimationPanel.svelte`) fa/en +
  RTL: state graph with initial/live highlight from Play logs, state editor
  with clip picker, blend-tree editor, transition builder, IK/root-motion
  toggles, timeline scrub preview with preset frame counter and simulated
  speed, clip library/editor (trim/loop/speed/root motion/events/compression),
  retarget profiles with bone-map editor and live test, issues list.
- **Docs**: `docs/ANIMATION.md`, stage 20 catalogue amendment.

## Evidence files

- `ui-flow.log` — real UI flow fa/en: empty panel, one-click starter through
  Command Bus (7 clips, 2 profiles, 7 states, 20 transitions; scene nodes
  identical, hash `37675326->57e1a2f6`), 1D blend tree on walk, preview scrub
  frame `۹` and speed 5.2 → simulated `run`, state speed edit 1→1.5 + exact
  undo, transition add + exact undo, retarget UI results (Mixamo 18/18, Godot
  humanoid 18/18, mismatch `unmapped:Probe` fa/en), clip duration/event edits,
  Play live highlight (`run`, death) and clean stop. Console errors none.
- `agent-path.log` — `setAnimConfig` preview Diff fa/en, unconfirmed agent 409
  `CONFIRMATION_REQUIRED` with hash unchanged, confirmed agent cost 14 audit
  (`actor=agent`, `tool=anim_build_graph`), Undo exact restored hash, audit
  visible. Screens: `anim-agent-audit-fa.png`, `anim-agent-audit-en.png`.
- `retarget-two-rigs.log` — same 18-bone pose retargeted through the HTTP API
  on `mixamo_to_godot` and `godot_humanoid` (both ok, mapped 18), unmapped
  `unmapped:Probe` rejected with missing bone and fa/en fix message.
- `animation-library.json` — `/api/anim/library` real response (7 clips,
  2 profiles, condition/event kinds, preset fps/budgets, starter graph).
- `godot-selftest.log` / `godot-runtime.log` — real Godot 4.8 headless
  `--anim-test=1`, exit 0, zero errors: `TRIADIA_ANIM_READY` (states=7,
  transitions=20, mapped=18), transitions `idle->walk->jump->idle`,
  `idle->attack->idle`, `idle->hit->idle`, `idle->death`, events, blend tree
  diagnostics, IK marker, both retarget profiles ok/18, mismatch reported,
  final=death, TEST_DONE.
- `godot-play-demo.log` — real server Play with `animDemo:true` and
  `weakSimulation:true`: state markers cover `idle->walk->run->walk->idle`,
  `idle->attack->idle`, `idle->hit->idle`, `idle->death` with footstep/hit/hurt
  events; stopped cleanly (`orphan=false`).
- `godot-play-anim-fa.log` + `anim-play-{idle,walk,run,attack,hit,death}-fa.png`
  — real Godot Play under Xvfb OpenGL3 with `--write-movie` (60 frames,
  1280×720, `TRIADIA_LOCALE:fa`, exit 0, zero errors), selected frames copied
  to `screenshots/stage-20-play-*-fa.png`.
- UI screenshots (fa/en): `anim-panel-empty`, `anim-graph`,
  `anim-blend-editor`, `anim-preview-run-fa`, `anim-retarget-mixamo-fa`,
  `anim-retarget-godot-fa`, `anim-retarget-mismatch-fa`, `anim-clips-fa`,
  `anim-play-highlight-{fa,en}`, `anim-play-highlight-death-fa`; copied to
  `screenshots/stage-20-*.png` (22 files).
- `performance.log` — weak host: UI starter roundtrip 3037 ms (SwiftShader/
  software browser), codegen `generatedHash=757bbb05c824` 18 files, headless
  Godot self-test wall 2194 ms exit 0.
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets`
  green (63 test binaries/suites, 0 failed); stage 20: IR `anim_tests` 5/5,
  Command Bus `stage20_tests` 3/3, Codegen `stage20_tests` 3/3 (incl. headless
  Godot self-test), app-shell `stage20_tests` 1/1 HTTP flow; all prior suites
  green.
- `ui-check.log` 0 errors (86 warnings), `ui-test.log` 22/22,
  `ui-build.log` built, `licence.log` 120 crates / 96 npm policy OK + pins
  verified, `console.log` editor errors none.

## Known gaps (honest)

- Generated runtime is a deterministic GDScript state machine + procedural
  built-in poses with `mapping.json`; it is not a native Godot `AnimationTree`
  resource. Imported glTF clips hook `AnimationPlayer` when present; no
  downloaded rigged CC0 character/animation pack is included (no invented
  assets; CC0 registry browser is stage 33).
- Blend trees choose nearest clip threshold and log diagnostics; continuous
  multi-clip blending and a measured foot-slide solver are later polish.
- Foot IK, look-at IK and additive layers are parameterized stubs with markers,
  not full solvers. Skeleton LOD is preset fps/budget stepping.
- Server Play before `--import` logs Godot TTF loader lines; imported Xvfb
  capture and headless runtime are zero-error.
- moz1 is GPU-less software GL, so render timings are software floors.

Next: stage 21.
